#![recursion_limit = "512"]

mod api;
mod config;
mod herdr;
mod llm;
mod openapi;
mod pi_session;
mod skill_tools;
mod skill_upload;
mod skills;
mod state;
mod usage;

use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use tokio::sync::broadcast;
use tracing::info;

use crate::config::Config;
use crate::herdr::HerdrClient;
use crate::pi_session::SessionCache;
use crate::skill_tools::set_restore_state;
use crate::state::{
    build_view, unix_ms, write_policy_file, AppView, ChatView, ExecutionLimits, LimitHit, Store,
};

pub struct Shared {
    pub cfg: Config,
    pub herdr: HerdrClient,
    pub store: Mutex<Store>,
    pub cache: SessionCache,
    pub view: RwLock<AppView>,
    pub tx: broadcast::Sender<AppView>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "stormo=info,tower_http=info".into()),
        )
        .init();

    let cfg = Config::from_env();
    let _ = std::fs::create_dir_all(&cfg.data_dir);
    if let Some(parent) = cfg.policy_file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let store_path = cfg.data_dir.join("state.json");
    let store = Store::load(&store_path);
    write_policy_file(&cfg, &store);

    let herdr = HerdrClient::new(cfg.herdr_socket.clone());
    let (tx, _rx) = broadcast::channel::<AppView>(64);
    let shared = Arc::new(Shared {
        cfg: cfg.clone(),
        herdr,
        store: Mutex::new(store),
        cache: SessionCache::new(),
        view: RwLock::new(AppView::disconnected(
            &cfg,
            "Connecting to Herdr...".to_string(),
        )),
        tx,
    });

    // Poll Herdr and Pi session files, pushing state changes to SSE clients.
    {
        let shared = Arc::clone(&shared);
        tokio::spawn(async move {
            poll_loop(shared).await;
        });
    }

    let app = api::router(Arc::clone(&shared));
    let listener = tokio::net::TcpListener::bind(&cfg.bind_addr).await?;
    info!(address = %cfg.bind_addr, "Stormo listening");
    info!(herdr_socket = %cfg.herdr_socket.display(), "Herdr socket");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn poll_loop(shared: Arc<Shared>) {
    let store_path = shared.cfg.data_dir.join("state.json");
    loop {
        // Herdr keeps a freshly started agent in `launch_pending` until a targeted
        // `agent.get` reconciles it (the CLI does this on `agent start`, raw API
        // callers must do it themselves). Poll those panes so the UI advances.
        let pending: Vec<String> = {
            let current = shared.view.read().unwrap_or_else(|e| e.into_inner());
            current
                .chats
                .iter()
                .filter(|c| c.launch_pending)
                .map(|c| c.pane_id.clone())
                .collect()
        };
        for pane_id in pending {
            let _ = shared.herdr.get_agent(&pane_id).await;
        }

        let next_view = match shared.herdr.snapshot().await {
            Ok(snapshot) => {
                let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
                let (view, store_changed) =
                    build_view(snapshot, &mut store, &shared.cache, &shared.cfg);
                if store_changed {
                    store.save(&store_path);
                    write_policy_file(&shared.cfg, &store);
                }
                view
            }
            Err(err) => AppView::disconnected(&shared.cfg, err.to_string()),
        };

        enforce_execution_limits(&shared, &next_view).await;

        let changed = {
            let mut current = shared.view.write().unwrap_or_else(|e| e.into_inner());
            let same = views_equal(&current, &next_view);
            *current = next_view.clone();
            !same
        };
        if changed {
            let _ = shared.tx.send(next_view);
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
}

fn views_equal(a: &AppView, b: &AppView) -> bool {
    a.connected == b.connected
        && a.error == b.error
        && a.herdr_version == b.herdr_version
        && a.network_backend == b.network_backend
        && a.workspaces == b.workspaces
        && a.chats == b.chats
}

fn exceeded_limit(limits: &ExecutionLimits, chat: &ChatView, now: u64) -> Option<LimitHit> {
    let limits = limits.clone().normalized();
    let execution_ms = chat.execution_ms.saturating_add(
        chat.active_since
            .map(|since| now.saturating_sub(since))
            .unwrap_or(0),
    );
    if let Some(secs) = limits.max_execution_secs {
        let limit_ms = secs.saturating_mul(1000);
        if execution_ms >= limit_ms {
            return Some(LimitHit {
                kind: "execution_time".into(),
                limit: secs,
                observed: execution_ms.saturating_add(999) / 1000,
                triggered_at: now,
            });
        }
    }
    if let Some(max) = limits.max_input_tokens {
        if chat.input_tokens >= max {
            return Some(LimitHit {
                kind: "input_tokens".into(),
                limit: max,
                observed: chat.input_tokens,
                triggered_at: now,
            });
        }
    }
    if let Some(max) = limits.max_output_tokens {
        if chat.output_tokens >= max {
            return Some(LimitHit {
                kind: "output_tokens".into(),
                limit: max,
                observed: chat.output_tokens,
                triggered_at: now,
            });
        }
    }
    None
}

async fn enforce_execution_limits(shared: &Arc<Shared>, view: &AppView) {
    if !view.connected {
        return;
    }
    let now = unix_ms();
    let mut hits: Vec<(String, String, LimitHit, bool)> = Vec::new();
    {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        let mut changed = false;
        for chat in &view.chats {
            if chat.limit_hit.is_some() {
                continue;
            }
            let Some(hit) = exceeded_limit(&chat.limits, chat, now) else {
                continue;
            };
            if let Some(meta) = store.chats.get_mut(&chat.id) {
                if meta.limit_hit.is_some() {
                    continue;
                }
                meta.limit_hit = Some(hit.clone());
                meta.restore_state = Some("canceled".into());
                if let Some(since) = meta.active_since.take() {
                    meta.execution_ms = meta
                        .execution_ms
                        .saturating_add(now.saturating_sub(since));
                }
                let needs_interrupt = matches!(
                    chat.status.as_str(),
                    "working" | "starting" | "blocked"
                );
                hits.push((
                    chat.id.clone(),
                    chat.agent_name.clone().unwrap_or_default(),
                    hit,
                    needs_interrupt,
                ));
                changed = true;
            }
        }
        if !changed {
            return;
        }
        let path = shared.cfg.data_dir.join("state.json");
        store.save(&path);
    }

    let mut to_interrupt: Vec<String> = Vec::new();
    for (chat_id, agent_name, hit, needs_interrupt) in &hits {
        info!(
            chat_id = %chat_id,
            kind = %hit.kind,
            limit = hit.limit,
            observed = hit.observed,
            "execution limit reached; stopping agent"
        );
        if !agent_name.is_empty() {
            let _ = set_restore_state(&shared.cfg.agent_skills_dir, agent_name, "canceled");
        }
        if *needs_interrupt {
            to_interrupt.push(chat_id.clone());
        }
    }
    for chat_id in &to_interrupt {
        let _ = shared
            .herdr
            .send_keys(chat_id, vec!["esc".into()])
            .await;
    }
    if !to_interrupt.is_empty() {
        tokio::time::sleep(Duration::from_millis(250)).await;
        for chat_id in &to_interrupt {
            let _ = shared
                .herdr
                .send_keys(chat_id, vec!["ctrl+c".into()])
                .await;
        }
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
