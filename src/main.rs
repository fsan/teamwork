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
use crate::state::{build_view, write_policy_file, AppView, Store};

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
