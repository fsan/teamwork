#![recursion_limit = "512"]

mod api;
mod config;
mod roost;
mod llm;
mod openapi;
mod pi_session;
mod providers;
mod sandbox;
mod skill_tools;
mod skill_upload;
mod skills;
mod state;
mod usage;

use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use tokio::sync::{broadcast, Semaphore};
use tracing::{info, warn};

use crate::config::Config;
use crate::roost::RoostClient;
use crate::pi_session::SessionCache;
use crate::skill_tools::{agent_resume_script_path, patch_resume_script_env, set_restore_state};
use crate::state::{
    build_view_observed, continue_prompt, format_crash_context, unix_ms, write_policy_file,
    AppView, ChatView, ExecutionLimits, LimitHit, Store,
};

pub struct Shared {
    pub cfg: Config,
    pub roost: RoostClient,
    pub store: Mutex<Store>,
    pub cache: SessionCache,
    pub view: RwLock<AppView>,
    pub tx: broadcast::Sender<AppView>,
    pub admission: Arc<Semaphore>,
    pub sse_slots: Arc<Semaphore>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "stormo=info,tower_http=info".into()),
        )
        .init();

    let mut cfg = Config::from_env();
    let _ = std::fs::create_dir_all(&cfg.data_dir);
    if let Some(parent) = cfg.policy_file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let store_path = cfg.data_dir.join("state.json");
    let mut store = Store::load(&store_path);
    providers::sanitize_store_providers(&mut store);
    // Migrate existing resume scripts to per-agent Roost/team tokens so
    // restored agents keep working after the token split.
    for meta in store.chats.values() {
        let Some(name) = meta
            .agent_name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
        else {
            continue;
        };
        let script = agent_resume_script_path(&cfg.agent_skills_dir, name);
        if !script.exists() {
            continue;
        }
        if let Some(token) = meta.roost_agent_token.as_deref() {
            let _ = patch_resume_script_env(
                &cfg.agent_skills_dir,
                name,
                "STORMO_ROOST_AGENT_TOKEN",
                token,
            );
        }
        if let Some(token) = meta.team_member_token.as_deref() {
            let _ = patch_resume_script_env(
                &cfg.agent_skills_dir,
                name,
                "STORMO_TEAM_TOKEN",
                token,
            );
        }
    }
    let catalog_loaded = providers::apply_provider_catalog(&mut cfg, &mut store);
    if !catalog_loaded {
        providers::seed_default_providers(&mut store, &cfg);
    }
    store.save(&store_path);
    providers::sync_pi_models(&cfg, &store);
    write_policy_file(&cfg, &store);

    let roost = RoostClient::new(cfg.roost_socket.clone());
    let (tx, _rx) = broadcast::channel::<AppView>(64);
    let admission = Arc::new(Semaphore::new(cfg.max_concurrent_requests.max(1)));
    let sse_slots = Arc::new(Semaphore::new(cfg.max_sse_connections.max(1)));
    let shared = Arc::new(Shared {
        cfg: cfg.clone(),
        roost,
        store: Mutex::new(store),
        cache: SessionCache::new(),
        view: RwLock::new(AppView::disconnected(
            &cfg,
            "Connecting to Roost...".to_string(),
        )),
        tx,
        admission,
        sse_slots,
    });

    // Poll Roost and Pi session files, pushing state changes to SSE clients.
    {
        let shared = Arc::clone(&shared);
        tokio::spawn(async move {
            poll_loop(shared).await;
        });
    }

    let app = api::router(Arc::clone(&shared));
    let listener = tokio::net::TcpListener::bind(&cfg.bind_addr).await?;
    info!(address = %cfg.bind_addr, "Stormo listening");
    info!(roost_socket = %cfg.roost_socket.display(), "Roost socket");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn poll_loop(shared: Arc<Shared>) {
    let store_path = shared.cfg.data_dir.join("state.json");
    let mut observed: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut restart_cutoff_ms = unix_ms();
    let mut resume_attempts: std::collections::HashMap<String, (u64, u32)> =
        std::collections::HashMap::new();
    loop {
        // Roost keeps a freshly started agent in `launch_pending` until a targeted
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
            let _ = shared.roost.get_agent(&pane_id).await;
        }

        let next_view = match shared.roost.snapshot().await {
            Ok(snapshot) => {
                let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
                let (view, store_changed) = build_view_observed(
                    snapshot,
                    &mut store,
                    &shared.cache,
                    &shared.cfg,
                    &mut observed,
                    restart_cutoff_ms,
                );
                if store_changed {
                    store.save(&store_path);
                    write_policy_file(&shared.cfg, &store);
                }
                view
            }
            Err(err) => {
                observed.clear();
                restart_cutoff_ms = unix_ms();
                AppView::disconnected(&shared.cfg, err.to_string())
            }
        };

        enforce_execution_limits(&shared, &next_view).await;
        auto_resume_pending(&shared, &next_view, &mut resume_attempts).await;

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
        && a.roost_version == b.roost_version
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
                meta.resume_pending = false;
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
            .roost
            .send_keys(chat_id, vec!["esc".into()])
            .await;
    }
    if !to_interrupt.is_empty() {
        tokio::time::sleep(Duration::from_millis(250)).await;
        for chat_id in &to_interrupt {
            let _ = shared
                .roost
                .send_keys(chat_id, vec!["ctrl+c".into()])
                .await;
        }
    }
}

async fn auto_resume_pending(
    shared: &Arc<Shared>,
    view: &AppView,
    attempts: &mut std::collections::HashMap<String, (u64, u32)>,
) {
    if !view.connected {
        return;
    }
    let pending: Vec<(String, String, Option<String>)> = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        store
            .chats
            .iter()
            .filter(|(_, meta)| meta.resume_pending)
            .map(|(id, meta)| {
                (
                    id.clone(),
                    meta.agent_name.clone().unwrap_or_default(),
                    meta.resume_reason.clone(),
                )
            })
            .collect()
    };
    if pending.is_empty() {
        attempts.clear();
        return;
    }
    let now = unix_ms();
    let store_path = shared.cfg.data_dir.join("state.json");
    for (chat_id, agent_name, stored_reason) in pending {
        let Some(chat) = view.find_chat(&chat_id) else {
            continue;
        };
        if chat.limit_hit.is_some() || chat.restore_state.as_deref() == Some("canceled") {
            let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(meta) = store.chats.get_mut(&chat_id) {
                meta.resume_pending = false;
                meta.resume_reason = None;
                store.save(&store_path);
            }
            continue;
        }
        // An exited agent stays in a live pane shell; relaunch its resume
        // command first, then wait for the fresh process to report ready.
        if chat.status == "exited" {
            if chat.restart_blocked {
                warn!(
                    chat_id = %chat_id,
                    reason = ?chat.exit_reason,
                    "agent kept exiting repeatedly; automatic restart stopped"
                );
                attempts.remove(&chat_id);
                let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(meta) = store.chats.get_mut(&chat_id) {
                    meta.resume_pending = false;
                    meta.resume_reason = None;
                    store.save(&store_path);
                }
                continue;
            }
            let live_context = if chat.exit_unexpected {
                Some(format_crash_context(
                    chat.exit_reason.as_deref(),
                    chat.exit_output.as_deref(),
                ))
            } else {
                None
            };
            if let Some(context) = live_context {
                let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(meta) = store.chats.get_mut(&chat_id) {
                    meta.resume_reason = Some(context);
                    store.save(&store_path);
                }
            }
            let attempt = attempts.entry(chat_id.clone()).or_insert((0, 0));
            let delay = ((attempt.1 as u64 + 1) * 1000).min(5000);
            if now.saturating_sub(attempt.0) < delay {
                continue;
            }
            attempt.0 = now;
            attempt.1 = attempt.1.saturating_add(1);
            match shared.roost.restart_agent(&chat.pane_id).await {
                Ok(_) => {
                    info!(
                        chat_id = %chat_id,
                        reason = ?chat.exit_reason,
                        "automatically restarting exited agent"
                    );
                    if !agent_name.is_empty() {
                        let _ = set_restore_state(
                            &shared.cfg.agent_skills_dir,
                            &agent_name,
                            "interrupted",
                        );
                    }
                }
                Err(err) if err.code == "agent_not_resumable" || err.code == "agent_not_found" => {
                    warn!(
                        chat_id = %chat_id,
                        error = %err,
                        "agent cannot be resumed automatically"
                    );
                    attempts.remove(&chat_id);
                    let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(meta) = store.chats.get_mut(&chat_id) {
                        meta.resume_pending = false;
                        meta.resume_reason = None;
                        store.save(&store_path);
                    }
                }
                Err(err) => {
                    warn!(
                        chat_id = %chat_id,
                        error = %err,
                        "automatic restart attempt failed; will retry"
                    );
                }
            }
            continue;
        }
        // Wait until Roost has restored and initialized the pane.
        if chat.launch_pending
            || !chat.interactive_ready
            || matches!(chat.status.as_str(), "working" | "starting")
        {
            continue;
        }
        if chat.status == "blocked" {
            warn!(chat_id = %chat_id, "agent is waiting for input; skipping automatic resume");
            attempts.remove(&chat_id);
            let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(meta) = store.chats.get_mut(&chat_id) {
                meta.resume_pending = false;
                meta.resume_reason = None;
                store.save(&store_path);
            }
            continue;
        }
        let attempt = attempts.entry(chat_id.clone()).or_insert((0, 0));
        let delay = ((attempt.1 as u64 + 1) * 1000).min(5000);
        if now.saturating_sub(attempt.0) < delay {
            continue;
        }
        attempt.0 = now;
        attempt.1 = attempt.1.saturating_add(1);
        let context = stored_reason.or_else(|| {
            if chat.exit_unexpected {
                Some(format_crash_context(
                    chat.exit_reason.as_deref(),
                    chat.exit_output.as_deref(),
                ))
            } else {
                None
            }
        });
        let prompt = continue_prompt(context.as_deref());
        match shared.roost.prompt_agent(&chat.pane_id, &prompt).await {
            Ok(_) => {
                info!(chat_id = %chat_id, "automatically resumed agent");
                attempts.remove(&chat_id);
                {
                    let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(meta) = store.chats.get_mut(&chat_id) {
                        meta.restore_state = Some("active".into());
                        meta.resume_pending = false;
                        meta.resume_reason = None;
                        store.save(&store_path);
                    }
                }
                if !agent_name.is_empty() {
                    let _ = set_restore_state(&shared.cfg.agent_skills_dir, &agent_name, "active");
                }
            }
            Err(err) => {
                warn!(
                    chat_id = %chat_id,
                    error = %err,
                    "automatic resume attempt failed; will retry"
                );
            }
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
