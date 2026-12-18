use std::collections::HashSet;
use std::convert::Infallible;
use std::path::PathBuf;
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;

use crate::config::{normalize_policy_mode, Config};
use crate::herdr::HerdrError;
use crate::pi_session::SessionSummary;
use crate::skills::{scan_skills, SkillInfo};
use crate::state::{
    unix_ms, write_policy_file, ChatMeta, ChatView, NetworkPolicy, TeamMeta,
};
use crate::Shared;

pub fn router(shared: std::sync::Arc<Shared>) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/styles.css", get(styles))
        .route("/app.js", get(app_js))
        .route("/favicon.svg", get(favicon))
        .route("/api/health", get(health))
        .route("/api/state", get(get_state))
        .route("/api/events", get(events))
        .route("/api/models", get(get_models))
        .route("/api/skills", get(get_skills))
        .route("/api/workspaces", get(get_workspaces))
        .route("/api/chats", post(create_chat))
        .route("/api/teams", post(create_team))
        .route("/api/team/roster", get(team_roster))
        .route("/api/team/message", post(team_message))
        .route("/api/chats/{id}", patch(rename_chat))
        .route("/api/chats/{id}", delete(delete_chat))
        .route("/api/chats/{id}/messages", get(get_messages))
        .route("/api/chats/{id}/messages", post(send_message))
        .route("/api/chats/{id}/pause", post(pause_chat))
        .route("/api/chats/{id}/cancel", post(cancel_chat))
        .route("/api/chats/{id}/keys", post(send_keys_chat))
        .route("/api/chats/{id}/terminal", get(get_terminal))
        .route("/api/chats/{id}/network", get(get_network))
        .route("/api/chats/{id}/network", put(update_network))
        .route("/api/network/log", get(network_log))
        .with_state(shared)
}

struct ApiError {
    status: StatusCode,
    code: String,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            status,
            code: code.into(),
            message: message.into(),
        }
    }

    fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found", message)
    }

    fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "bad_request", message)
    }
}

impl From<HerdrError> for ApiError {
    fn from(err: HerdrError) -> Self {
        let status = match err.code.as_str() {
            "agent_blocked" => StatusCode::CONFLICT,
            "not_found" | "agent_not_found" | "pane_not_found" | "tab_not_found"
            | "workspace_not_found" | "agent_pane_not_found" => StatusCode::NOT_FOUND,
            "herdr_unavailable" | "herdr_disconnected" | "timeout" => {
                StatusCode::SERVICE_UNAVAILABLE
            }
            "agent_name_taken" | "agent_pane_busy" | "invalid_agent_name"
            | "invalid_agent_argument" => StatusCode::CONFLICT,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        Self::new(status, err.code, err.message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(json!({
                "error": {
                    "code": self.code,
                    "message": self.message,
                }
            })),
        )
            .into_response()
    }
}

async fn index() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        include_str!("../web/index.html"),
    )
}

async fn styles() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        include_str!("../web/styles.css"),
    )
}

async fn app_js() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
        include_str!("../web/app.js"),
    )
}

async fn favicon() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "image/svg+xml")],
        include_str!("../web/favicon.svg"),
    )
}

async fn health(State(shared): State<std::sync::Arc<Shared>>) -> Json<Value> {
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    Json(json!({
        "ok": true,
        "connected": view.connected,
        "herdr_version": view.herdr_version,
        "herdr_error": view.error,
        "network_backend": view.network_backend,
        "chats": view.chats.len(),
        "timestamp": unix_ms(),
    }))
}

async fn get_state(State(shared): State<std::sync::Arc<Shared>>) -> Json<Value> {
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    Json(json!(view))
}

async fn events(State(shared): State<std::sync::Arc<Shared>>) -> impl IntoResponse {
    let initial = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    let mut rx = shared.tx.subscribe();
    let (tx, sse_rx) = mpsc::channel::<Result<Event, Infallible>>(64);

    if let Ok(event) = Event::default().event("state").json_data(&initial) {
        let _ = tx.try_send(Ok(event));
    }

    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(view) => {
                    if let Ok(event) = Event::default().event("state").json_data(&view) {
                        if tx.send(Ok(event)).await.is_err() {
                            break;
                        }
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    // The client will refetch state via the connection heartbeat
                    // or next update. Keep the stream alive.
                    continue;
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    Sse::new(ReceiverStream::new(sse_rx)).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}

async fn get_models(State(shared): State<std::sync::Arc<Shared>>) -> Json<Value> {
    Json(load_models_info(&shared.cfg))
}

fn load_models_info(cfg: &Config) -> Value {
    let agent_dir = &cfg.pi_agent_dir;
    let mut default_provider = cfg.default_provider.clone();
    let mut default_model = cfg.default_model.clone();
    if let Ok(text) = std::fs::read_to_string(agent_dir.join("settings.json")) {
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            if let Some(p) = v.get("defaultProvider").and_then(Value::as_str) {
                default_provider = p.to_string();
            }
            if let Some(m) = v.get("defaultModel").and_then(Value::as_str) {
                default_model = m.to_string();
            }
        }
    }
    let mut providers: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    if let Ok(text) = std::fs::read_to_string(agent_dir.join("models.json")) {
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            if let Some(map) = v.get("providers").and_then(Value::as_object) {
                for (provider, provider_cfg) in map {
                    let mut models = Vec::new();
                    if let Some(list) = provider_cfg.get("models").and_then(Value::as_array) {
                        for model in list {
                            let id = model
                                .get("id")
                                .or_else(|| model.get("model"))
                                .and_then(Value::as_str);
                            if let Some(id) = id {
                                let name = model.get("name").and_then(Value::as_str);
                                models.push(json!({"id": id, "name": name}));
                            }
                        }
                    }
                    seen.insert(provider.clone());
                    providers.push(json!({
                        "provider": provider,
                        "base_url": provider_cfg.get("baseUrl").and_then(Value::as_str),
                        "api": provider_cfg.get("api").and_then(Value::as_str),
                        "models": models,
                    }));
                }
            }
        }
    }
    if !seen.contains(&default_provider) {
        providers.push(json!({
            "provider": default_provider,
            "models": if default_model.is_empty() { Vec::<Value>::new() } else { vec![json!({"id": default_model, "name": default_model})] },
        }));
    }
    json!({
        "default_provider": default_provider,
        "default_model": default_model,
        "providers": providers,
        "network_backend": cfg.network_backend,
    })
}

async fn get_workspaces(State(shared): State<std::sync::Arc<Shared>>) -> Json<Value> {
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    Json(json!({"workspaces": view.workspaces}))
}

async fn get_skills(State(shared): State<std::sync::Arc<Shared>>) -> Json<Value> {
    let skills = scan_skills(&shared.cfg.skills_dir);
    Json(json!({
        "skills": skills,
        "skills_dir": shared.cfg.skills_dir.to_string_lossy(),
    }))
}

/// Resolve the requested skill selection against the shared skill library.
/// - `None` (omitted) means all available skills (skills enabled by default).
/// - `Some([])` explicitly disables skills for the agent.
/// - `Some(ids)` restricts the agent to exactly those skill ids/names.
fn resolve_skill_selection(
    cfg: &Config,
    selection: Option<Vec<String>>,
) -> Result<Vec<SkillInfo>, ApiError> {
    let available = scan_skills(&cfg.skills_dir);
    match selection {
        None => Ok(available),
        Some(selected) => {
            let mut out: Vec<SkillInfo> = Vec::new();
            for raw in selected {
                let key = raw.trim();
                if key.is_empty() {
                    continue;
                }
                let found = available
                    .iter()
                    .find(|s| s.id == key || s.name == key)
                    .ok_or_else(|| {
                        ApiError::bad_request(format!(
                            "unknown skill \"{key}\" (available: {})",
                            available
                                .iter()
                                .map(|s| s.id.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ))
                    })?;
                if !out.iter().any(|s| s.id == found.id) {
                    out.push(found.clone());
                }
            }
            Ok(out)
        }
    }
}

fn apply_skill_args(args: &mut Vec<String>, skills: &[SkillInfo]) {
    // Disable ambient/project skill discovery so an agent only gets exactly the
    // skills selected for it, then load each selected skill explicitly.
    args.push("--no-skills".into());
    for skill in skills {
        args.push("--skill".into());
        args.push(skill.path.clone());
    }
}

#[derive(Debug, Deserialize, Default)]
struct CreateChatRequest {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    agent_name: Option<String>,
    #[serde(default)]
    workspace_id: Option<String>,
    #[serde(default)]
    workspace_label: Option<String>,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    system_prompt: Option<String>,
    #[serde(default)]
    skills: Option<Vec<String>>,
    #[serde(default)]
    network: Option<NetworkPolicy>,
    #[serde(default)]
    network_policy: Option<String>,
    #[serde(default)]
    network_allow: Option<Vec<String>>,
}

async fn create_chat(
    State(shared): State<std::sync::Arc<Shared>>,
    Json(req): Json<CreateChatRequest>,
) -> Result<Json<Value>, ApiError> {
    let cfg = shared.cfg.clone();
    let title_raw = req
        .title
        .or(req.name)
        .unwrap_or_default();
    let title: String = title_raw
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(80)
        .collect();
    let title = if title.is_empty() {
        "New agent".to_string()
    } else {
        title
    };

    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    if !view.connected {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "herdr_unavailable",
            view.error.unwrap_or_else(|| "Herdr is not connected".into()),
        ));
    }
    let used_names: HashSet<String> = view
        .chats
        .iter()
        .filter_map(|c| c.agent_name.clone())
        .collect();
    let agent_name = make_unique_agent_name(
        req.agent_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&title),
        &used_names,
    );

    let network = if let Some(net) = req.network {
        net.normalized()
    } else {
        NetworkPolicy {
            mode: normalize_policy_mode(
                req.network_policy
                    .as_deref()
                    .unwrap_or(&cfg.default_network_policy),
            ),
            allow: req
                .network_allow
                .unwrap_or_else(|| cfg.network_default_allow.clone()),
        }
        .normalized()
    };
    let selected_skills = resolve_skill_selection(&cfg, req.skills.clone())?;
    let skill_ids: Vec<String> = selected_skills.iter().map(|s| s.id.clone()).collect();
    let token = uuid::Uuid::new_v4().simple().to_string();
    let proxy_url = cfg.proxy_url_for_token(&token);

    let mut env_map = serde_json::Map::new();
    let mut set_env = |k: &str, v: &str| {
        env_map.insert(k.to_string(), Value::String(v.to_string()));
    };
    set_env("PI_CODING_AGENT_DIR", &cfg.pi_agent_dir.to_string_lossy());
    set_env("PI_SKIP_VERSION_CHECK", "1");
    set_env("NODE_USE_ENV_PROXY", "1");
    for key in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "all_proxy"] {
        set_env(key, &proxy_url);
    }
    let no_proxy = "localhost,127.0.0.1,::1,model-relay,egress-proxy,app";
    for key in ["NO_PROXY", "no_proxy"] {
        set_env(key, no_proxy);
    }

    let provider = req
        .provider
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| cfg.default_provider.clone());
    let model = req
        .model
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| cfg.default_model.clone());
    if !provider.trim().is_empty() {
        set_env("PI_PROVIDER", provider.trim());
    }
    if !model.trim().is_empty() {
        set_env("PI_MODEL", model.trim());
    }
    let env_json = Value::Object(env_map);

    let cwd_req = req.cwd.clone().unwrap_or_default().trim().to_string();
    let tab_label = title.clone();
    let existing_ws = req
        .workspace_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty() && *id != "__new__")
        .and_then(|id| view.workspaces.iter().find(|w| w.id == id).cloned());

    let (pane_id, workspace_id, tab_id, created_new_workspace) = if let Some(ws) = existing_ws {
        let cwd = if !cwd_req.is_empty() {
            cwd_req
        } else {
            ws.cwd
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| cfg.default_cwd.clone())
        };
        let cwd = ensure_absolute_cwd(&cwd, &cfg.default_cwd);
        let result = shared
            .herdr
            .create_tab(&ws.id, &cwd, &tab_label, env_json)
            .await?;
        let pane_id = extract_string(&result, &["root_pane", "pane_id"])
            .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "herdr_bad_response", "tab.create returned no pane id"))?;
        let tab_id = extract_string(&result, &["tab", "tab_id"])
            .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "herdr_bad_response", "tab.create returned no tab id"))?;
        (pane_id, ws.id, tab_id, false)
    } else {
        let cwd = if !cwd_req.is_empty() {
            cwd_req
        } else {
            cfg.default_cwd.clone()
        };
        let cwd = ensure_absolute_cwd(&cwd, &cfg.default_cwd);
        let workspace_label = req
            .workspace_label
            .clone()
            .map(|s| s.trim().chars().filter(|c| !c.is_control()).take(80).collect::<String>())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                PathBuf::from(&cwd)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| title.clone())
            });
        let result = shared
            .herdr
            .create_workspace(&cwd, &workspace_label, env_json)
            .await?;
        let pane_id = extract_string(&result, &["root_pane", "pane_id"])
            .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "herdr_bad_response", "workspace.create returned no pane id"))?;
        let workspace_id = extract_string(&result, &["workspace", "workspace_id"])
            .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "herdr_bad_response", "workspace.create returned no workspace id"))?;
        let tab_id = extract_string(&result, &["tab", "tab_id"])
            .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "herdr_bad_response", "workspace.create returned no tab id"))?;
        // Rename the auto-created tab to the chat title.
        let _ = shared.herdr.rename_tab(&tab_id, &tab_label).await;
        (pane_id, workspace_id, tab_id, true)
    };

    {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        store.chats.insert(
            pane_id.clone(),
            ChatMeta {
                title: Some(title.clone()),
                agent_name: Some(agent_name.clone()),
                network: network.clone(),
                created_at: unix_ms(),
                token,
                team_id: None,
                team_role: None,
                skills: skill_ids.clone(),
            },
        );
        store.save(&shared.cfg.data_dir.join("state.json"));
        write_policy_file(&shared.cfg, &store);
    }

    let mut args: Vec<String> = Vec::new();
    let safe_title: String = title.chars().filter(|c| !c.is_control()).take(80).collect();
    if !safe_title.is_empty() {
        args.push("--name".into());
        args.push(safe_title);
    }
    if !model.trim().is_empty() {
        if !provider.trim().is_empty() {
            args.push("--provider".into());
            args.push(provider.trim().to_string());
        }
        args.push("--model".into());
        args.push(model.trim().to_string());
    }
    if let Some(prompt) = req
        .system_prompt
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        // Keep the typed shell command comfortably below terminal line limits.
        let prompt: String = prompt
            .chars()
            .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
            .take(2000)
            .collect();
        if !prompt.is_empty() {
            args.push("--append-system-prompt".into());
            args.push(prompt);
        }
    }
    apply_skill_args(&mut args, &selected_skills);

    match shared
        .herdr
        .start_agent(&agent_name, "pi", &pane_id, args)
        .await
    {
        Ok(_) => Ok(Json(json!({
            "ok": true,
            "chat_id": pane_id,
            "workspace_id": workspace_id,
            "tab_id": tab_id,
            "agent_name": agent_name,
            "title": title,
            "created_workspace": created_new_workspace,
            "network": network,
            "skills": skill_ids,
        }))),
        Err(err) => {
            let _ = shared.herdr.close_tab(&tab_id).await;
            let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
            store.chats.remove(&pane_id);
            store.save(&shared.cfg.data_dir.join("state.json"));
            write_policy_file(&shared.cfg, &store);
            Err(ApiError::from(err))
        }
    }
}

#[derive(Debug, Deserialize, Default)]
struct TeamAgentRequest {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    agent_name: Option<String>,
    #[serde(default)]
    system_prompt: Option<String>,
    #[serde(default)]
    is_master: Option<bool>,
    #[serde(default)]
    master: Option<bool>,
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    skills: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, Default)]
struct CreateTeamRequest {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    workspace_id: Option<String>,
    #[serde(default)]
    workspace_label: Option<String>,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    network: Option<NetworkPolicy>,
    #[serde(default)]
    network_policy: Option<String>,
    #[serde(default)]
    network_allow: Option<Vec<String>>,
    #[serde(default)]
    skills: Option<Vec<String>>,
    #[serde(default)]
    agents: Vec<TeamAgentRequest>,
}

#[derive(Debug, Clone)]
struct PlannedTeamAgent {
    title: String,
    agent_name: String,
    role: String,
    provider: String,
    model: String,
    system_prompt: String,
    skills: Vec<SkillInfo>,
    token: String,
    network: NetworkPolicy,
}

fn sanitize_team_text(raw: &str, max_chars: usize, keep_newlines: bool) -> String {
    raw.chars()
        .filter(|c| {
            if keep_newlines {
                !c.is_control() || *c == '\n' || *c == '\t'
            } else {
                !c.is_control()
            }
        })
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_string()
}

fn build_team_context(
    team_name: &str,
    me: &str,
    title: &str,
    role: &str,
    master_name: &str,
    roster: &str,
) -> String {
    let role_line = if role == "master" {
        "You are the MASTER (main) agent of this team. Break work down, delegate concrete tasks to teammates with `team_message`, review their results, and synthesize the final answer for the user."
    } else {
        "You are a team member. Focus on the tasks assigned to your role, report concrete results and blockers to the master (or relevant teammates), and ask the master when priorities are unclear."
    };
    format!(
        "## Herdr Chat team\nYou are \"{title}\" (agent name: {me}) on the team \"{team_name}\".\nRole: {role}. The main/master agent is \"{master_name}\".\n\nTeam members:\n{roster}\n\nCoordination:\n- Use the `team_message` tool to message a teammate by agent name, use to=\"master\" for the main agent, or to=\"*\" to broadcast.\n- Use `team_roster` to list members, roles, and current statuses.\n- Messages from teammates arrive in your conversation as user messages beginning with \"[Team message from ...]\".\n- If the team tools are unavailable, POST JSON {{\"from\":\"{me}\",\"to\":\"<agent-name|master|*>\",\"text\":\"...\"}} to $HERDR_APP_URL/api/team/message with header \"X-Team-Token: $HERDR_TEAM_TOKEN\".\n- Keep messages concise and actionable. Do not impersonate other agents.\n\n{role_line}"
    )
}

fn build_team_agent_env(
    cfg: &Config,
    agent: &PlannedTeamAgent,
    team_id: &str,
    team_token: &str,
    master_name: &str,
    context: &str,
) -> Value {
    let proxy_url = cfg.proxy_url_for_token(&agent.token);
    let mut env_map = serde_json::Map::new();
    let mut set_env = |k: &str, v: &str| {
        env_map.insert(k.to_string(), Value::String(v.to_string()));
    };
    set_env("PI_CODING_AGENT_DIR", &cfg.pi_agent_dir.to_string_lossy());
    set_env("PI_SKIP_VERSION_CHECK", "1");
    set_env("PI_OFFLINE", "1");
    set_env("NODE_USE_ENV_PROXY", "1");
    for key in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "all_proxy"] {
        set_env(key, &proxy_url);
    }
    let no_proxy = "localhost,127.0.0.1,::1,model-relay,egress-proxy,app";
    for key in ["NO_PROXY", "no_proxy"] {
        set_env(key, no_proxy);
    }
    if !agent.provider.trim().is_empty() {
        set_env("PI_PROVIDER", agent.provider.trim());
    }
    if !agent.model.trim().is_empty() {
        set_env("PI_MODEL", agent.model.trim());
    }
    set_env("HERDR_APP_URL", "http://app:3000");
    set_env("HERDR_TEAM_ID", team_id);
    set_env("HERDR_TEAM_TOKEN", team_token);
    set_env("HERDR_AGENT_NAME", &agent.agent_name);
    set_env("HERDR_MASTER_AGENT", master_name);
    set_env("HERDR_TEAM_CONTEXT", context);
    Value::Object(env_map)
}

fn collect_team_tabs(result: &Value, what: &str) -> Result<(String, String), ApiError> {
    let pane_id = extract_string(result, &["root_pane", "pane_id"])
        .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "herdr_bad_response", format!("{what} returned no pane id")))?;
    let tab_id = extract_string(result, &["tab", "tab_id"])
        .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "herdr_bad_response", format!("{what} returned no tab id")))?;
    Ok((pane_id, tab_id))
}

async fn create_team(
    State(shared): State<std::sync::Arc<Shared>>,
    Json(req): Json<CreateTeamRequest>,
) -> Result<Json<Value>, ApiError> {
    let cfg = shared.cfg.clone();
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    if !view.connected {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "herdr_unavailable",
            view.error.unwrap_or_else(|| "Herdr is not connected".into()),
        ));
    }
    if req.agents.len() < 2 {
        return Err(ApiError::bad_request("a team needs at least two agents"));
    }
    if req.agents.len() > 16 {
        return Err(ApiError::bad_request("a team can have at most sixteen agents"));
    }
    let mut master_flags: Vec<bool> = req
        .agents
        .iter()
        .map(|a| a.is_master.unwrap_or(false) || a.master.unwrap_or(false))
        .collect();
    let master_count = master_flags.iter().filter(|v| **v).count();
    if master_count > 1 {
        return Err(ApiError::bad_request("exactly one agent can be the master"));
    }
    if master_count == 0 {
        master_flags[0] = true;
    }
    let master_idx = master_flags.iter().position(|v| *v).unwrap_or(0);

    let team_name = {
        let raw = req
            .name
            .clone()
            .or_else(|| req.title.clone())
            .unwrap_or_default();
        let cleaned = sanitize_team_text(&raw, 80, false);
        if cleaned.is_empty() {
            "Agent team".to_string()
        } else {
            cleaned
        }
    };
    let network = if let Some(net) = req.network.clone() {
        net.normalized()
    } else {
        NetworkPolicy {
            mode: normalize_policy_mode(
                req.network_policy
                    .as_deref()
                    .unwrap_or(&cfg.default_network_policy),
            ),
            allow: req
                .network_allow
                .clone()
                .unwrap_or_else(|| cfg.network_default_allow.clone()),
        }
        .normalized()
    };
    let default_provider = req
        .provider
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| cfg.default_provider.clone());
    let default_model = req
        .model
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| cfg.default_model.clone());

    let used_names: HashSet<String> = view
        .chats
        .iter()
        .filter_map(|c| c.agent_name.clone())
        .collect();
    let mut reserved_names = used_names;
    let mut planned: Vec<PlannedTeamAgent> = Vec::new();
    for (idx, a) in req.agents.iter().enumerate() {
        let title_raw = a
            .title
            .clone()
            .or_else(|| a.name.clone())
            .unwrap_or_default();
        let mut title = sanitize_team_text(&title_raw, 80, false);
        if title.is_empty() {
            title = format!("Agent {}", idx + 1);
        }
        let name_raw = a
            .agent_name
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| title.clone());
        let agent_name = make_unique_agent_name(&name_raw, &reserved_names);
        reserved_names.insert(agent_name.clone());
        let provider = a
            .provider
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| default_provider.clone());
        let model = a
            .model
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| default_model.clone());
        let system_prompt = a
            .system_prompt
            .as_deref()
            .map(|p| sanitize_team_text(p, 2000, true))
            .unwrap_or_default();
        let selection = a.skills.clone().or_else(|| req.skills.clone());
        let skills = resolve_skill_selection(&cfg, selection)?;
        planned.push(PlannedTeamAgent {
            title,
            agent_name,
            role: if idx == master_idx { "master".into() } else { "member".into() },
            provider,
            model,
            system_prompt,
            skills,
            token: uuid::Uuid::new_v4().simple().to_string(),
            network: network.clone(),
        });
    }
    let master_name = planned[master_idx].agent_name.clone();
    let roster = planned
        .iter()
        .map(|a| {
            format!(
                "- {} ({}) — {}",
                a.agent_name,
                if a.role == "master" { "master" } else { "member" },
                a.title
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let team_id = uuid::Uuid::new_v4().simple().to_string();
    let team_token = uuid::Uuid::new_v4().simple().to_string();

    let cwd_req = req.cwd.clone().unwrap_or_default().trim().to_string();
    let existing_ws = req
        .workspace_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty() && *id != "__new__")
        .and_then(|id| view.workspaces.iter().find(|w| w.id == id).cloned());
    let cwd = if !cwd_req.is_empty() {
        ensure_absolute_cwd(&cwd_req, &cfg.default_cwd)
    } else if let Some(ws) = &existing_ws {
        ws.cwd
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| cfg.default_cwd.clone())
    } else {
        cfg.default_cwd.clone()
    };
    let workspace_label = req
        .workspace_label
        .clone()
        .map(|s| sanitize_team_text(&s, 80, false))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| team_name.clone());

    let env_for = |idx: usize| -> Value {
        let agent = &planned[idx];
        let ctx = build_team_context(
            &team_name,
            &agent.agent_name,
            &agent.title,
            &agent.role,
            &master_name,
            &roster,
        );
        build_team_agent_env(
            &cfg,
            agent,
            &team_id,
            &team_token,
            &master_name,
            &ctx,
        )
    };

    let mut created_tabs: Vec<(String, String)> = Vec::new(); // (pane_id, tab_id)
    let mut created_workspace = false;
    let mut workspace_id = String::new();

    let creation_result: Result<(), ApiError> = async {
        if let Some(ws) = existing_ws {
            workspace_id = ws.id.clone();
            for idx in 0..planned.len() {
                let env = env_for(idx);
                let result = shared
                    .herdr
                    .create_tab(&workspace_id, &cwd, &planned[idx].title, env)
                    .await?;
                let (pane_id, tab_id) = collect_team_tabs(&result, "tab.create")?;
                created_tabs.push((pane_id, tab_id));
            }
        } else {
            created_workspace = true;
            let env0 = env_for(0);
            let result = shared
                .herdr
                .create_workspace(&cwd, &workspace_label, env0)
                .await?;
            let (pane_id, tab_id) = collect_team_tabs(&result, "workspace.create")?;
            workspace_id = extract_string(&result, &["workspace", "workspace_id"])
                .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "herdr_bad_response", "workspace.create returned no workspace id"))?;
            let _ = shared.herdr.rename_tab(&tab_id, &planned[0].title).await;
            created_tabs.push((pane_id, tab_id));
            for idx in 1..planned.len() {
                let env = env_for(idx);
                let result = shared
                    .herdr
                    .create_tab(&workspace_id, &cwd, &planned[idx].title, env)
                    .await?;
                let (pane_id, tab_id) = collect_team_tabs(&result, "tab.create")?;
                created_tabs.push((pane_id, tab_id));
            }
        }
        Ok(())
    }
    .await;
    if let Err(err) = creation_result {
        for (_, tab_id) in &created_tabs {
            let _ = shared.herdr.close_tab(tab_id).await;
        }
        return Err(err);
    }

    {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        store.teams.insert(
            team_id.clone(),
            TeamMeta {
                id: team_id.clone(),
                name: team_name.clone(),
                token: team_token.clone(),
                workspace_id: workspace_id.clone(),
                created_at: unix_ms(),
            },
        );
        for (idx, (pane_id, _)) in created_tabs.iter().enumerate() {
            let agent = &planned[idx];
            store.chats.insert(
                pane_id.clone(),
                ChatMeta {
                    title: Some(agent.title.clone()),
                    agent_name: Some(agent.agent_name.clone()),
                    network: agent.network.clone(),
                    created_at: unix_ms(),
                    token: agent.token.clone(),
                    team_id: Some(team_id.clone()),
                    team_role: Some(agent.role.clone()),
                    skills: agent.skills.iter().map(|s| s.id.clone()).collect(),
                },
            );
        }
        store.save(&shared.cfg.data_dir.join("state.json"));
        write_policy_file(&shared.cfg, &store);
    }

    let mut started: Vec<Value> = Vec::new();
    for (idx, (pane_id, tab_id)) in created_tabs.iter().enumerate() {
        let agent = &planned[idx];
        let mut args: Vec<String> = Vec::new();
        if !agent.title.is_empty() {
            args.push("--name".into());
            args.push(agent.title.clone());
        }
        if !agent.model.trim().is_empty() {
            if !agent.provider.trim().is_empty() {
                args.push("--provider".into());
                args.push(agent.provider.trim().to_string());
            }
            args.push("--model".into());
            args.push(agent.model.trim().to_string());
        }
        if !agent.system_prompt.is_empty() {
            args.push("--append-system-prompt".into());
            args.push(agent.system_prompt.clone());
        }
        apply_skill_args(&mut args, &agent.skills);
        match shared.herdr.start_agent(&agent.agent_name, "pi", pane_id, args).await {
            Ok(_) => {
                started.push(json!({
                    "chat_id": pane_id,
                    "pane_id": pane_id,
                    "tab_id": tab_id,
                    "agent_name": agent.agent_name,
                    "title": agent.title,
                    "role": agent.role,
                    "is_master": agent.role == "master",
                    "skills": agent.skills.iter().map(|s| s.id.clone()).collect::<Vec<_>>(),
                }));
            }
            Err(err) => {
                for (_, tid) in &created_tabs {
                    let _ = shared.herdr.close_tab(tid).await;
                }
                let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
                for (pid, _) in &created_tabs {
                    store.chats.remove(pid);
                }
                store.teams.remove(&team_id);
                store.save(&shared.cfg.data_dir.join("state.json"));
                write_policy_file(&shared.cfg, &store);
                return Err(ApiError::from(err));
            }
        }
    }

    Ok(Json(json!({
        "ok": true,
        "team_id": team_id,
        "name": team_name,
        "workspace_id": workspace_id,
        "created_workspace": created_workspace,
        "master_agent": master_name,
        "agents": started,
        "network": network,
    })))
}

fn authenticate_team(shared: &Shared, headers: &HeaderMap) -> Result<TeamMeta, ApiError> {
    let token = headers
        .get("x-team-token")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "team_auth_required", "missing X-Team-Token header"))?;
    let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    store
        .teams
        .values()
        .find(|t| t.token == token)
        .cloned()
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "team_auth_invalid", "unknown team token"))
}

#[derive(Debug, Clone)]
struct TeamMemberInfo {
    pane_id: String,
    agent_name: String,
    title: String,
    role: String,
}

fn team_members(shared: &Shared, team_id: &str) -> Vec<TeamMemberInfo> {
    let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    let mut members: Vec<TeamMemberInfo> = store
        .chats
        .iter()
        .filter(|(_, m)| m.team_id.as_deref() == Some(team_id))
        .map(|(pane_id, m)| TeamMemberInfo {
            pane_id: pane_id.clone(),
            agent_name: m.agent_name.clone().unwrap_or_else(|| pane_id.clone()),
            title: m.title.clone().unwrap_or_else(|| pane_id.clone()),
            role: m.team_role.clone().unwrap_or_else(|| "member".into()),
        })
        .collect();
    members.sort_by(|a, b| {
        let a_master = a.role == "master";
        let b_master = b.role == "master";
        b_master.cmp(&a_master).then_with(|| a.title.cmp(&b.title))
    });
    members
}

async fn team_roster(
    State(shared): State<std::sync::Arc<Shared>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let team = authenticate_team(&shared, &headers)?;
    let members = team_members(&shared, &team.id);
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    let agents: Vec<Value> = members
        .iter()
        .map(|m| {
            let chat = view.find_chat(&m.pane_id);
            json!({
                "agent_name": m.agent_name,
                "title": m.title,
                "role": m.role,
                "is_master": m.role == "master",
                "pane_id": m.pane_id,
                "status": chat.map(|c| c.status.clone()).unwrap_or_else(|| "unknown".into()),
                "status_label": chat.map(|c| c.status_label.clone()).unwrap_or_else(|| "Unknown".into()),
            })
        })
        .collect();
    let master = members
        .iter()
        .find(|m| m.role == "master")
        .map(|m| m.agent_name.clone());
    Ok(Json(json!({
        "ok": true,
        "team_id": team.id,
        "team_name": team.name,
        "master_agent": master,
        "agents": agents,
    })))
}

#[derive(Debug, Deserialize)]
struct TeamMessageRequest {
    #[serde(default)]
    from: Option<String>,
    to: String,
    text: String,
}

async fn team_message(
    State(shared): State<std::sync::Arc<Shared>>,
    headers: HeaderMap,
    Json(req): Json<TeamMessageRequest>,
) -> Result<Json<Value>, ApiError> {
    let team = authenticate_team(&shared, &headers)?;
    let members = team_members(&shared, &team.id);
    let from_raw = req.from.as_deref().unwrap_or("").trim();
    if from_raw.is_empty() {
        return Err(ApiError::bad_request("from is required"));
    }
    let sender = members
        .iter()
        .find(|m| m.agent_name.eq_ignore_ascii_case(from_raw) || m.pane_id == from_raw)
        .cloned()
        .ok_or_else(|| ApiError::new(StatusCode::FORBIDDEN, "team_sender_unknown", format!("{from_raw} is not a member of this team")))?;
    let text = req.text.trim();
    if text.is_empty() {
        return Err(ApiError::bad_request("message text cannot be empty"));
    }
    let text: String = text
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .take(8000)
        .collect();
    let target_raw = req.to.trim();
    let targets: Vec<TeamMemberInfo> = if target_raw == "*" {
        members
            .iter()
            .filter(|m| m.pane_id != sender.pane_id)
            .cloned()
            .collect()
    } else if target_raw.eq_ignore_ascii_case("master") {
        members
            .iter()
            .filter(|m| m.role == "master")
            .cloned()
            .collect()
    } else {
        members
            .iter()
            .filter(|m| {
                m.agent_name.eq_ignore_ascii_case(target_raw)
                    || m.title.eq_ignore_ascii_case(target_raw)
                    || m.pane_id == target_raw
            })
            .cloned()
            .collect()
    };
    if targets.is_empty() {
        return Err(ApiError::not_found(format!("team member {target_raw} not found")));
    }
    let mut delivered: Vec<Value> = Vec::new();
    for target in targets {
        if target.pane_id == sender.pane_id {
            delivered.push(json!({
                "to": target.agent_name,
                "pane_id": target.pane_id,
                "ok": false,
                "error": "cannot send a team message to yourself",
            }));
            continue;
        }
        let formatted = format!("[Team message from {}]\n{}", sender.agent_name, text);
        match shared.herdr.prompt_agent(&target.pane_id, &formatted).await {
            Ok(_) => delivered.push(json!({
                "to": target.agent_name,
                "pane_id": target.pane_id,
                "ok": true,
            })),
            Err(err) => delivered.push(json!({
                "to": target.agent_name,
                "pane_id": target.pane_id,
                "ok": false,
                "error": err.message,
                "code": err.code,
            })),
        }
    }
    Ok(Json(json!({
        "ok": true,
        "team_id": team.id,
        "team_name": team.name,
        "from": sender.agent_name,
        "to": target_raw,
        "delivered": delivered,
    })))
}

#[derive(Debug, Deserialize)]
struct RenameChatRequest {
    title: String,
}

async fn rename_chat(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Json(req): Json<RenameChatRequest>,
) -> Result<Json<Value>, ApiError> {
    let title: String = req
        .title
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(80)
        .collect();
    if title.is_empty() {
        return Err(ApiError::bad_request("title cannot be empty"));
    }
    let chat = get_chat(&shared, &id)?;
    shared.herdr.rename_tab(&chat.tab_id, &title).await?;
    {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(meta) = store.chats.get_mut(&id) {
            meta.title = Some(title.clone());
        }
        store.save(&shared.cfg.data_dir.join("state.json"));
        write_policy_file(&shared.cfg, &store);
    }
    Ok(Json(json!({"ok": true, "title": title})))
}

async fn delete_chat(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let chat = get_chat(&shared, &id)?;
    let result = match shared.herdr.close_tab(&chat.tab_id).await {
        Ok(v) => v,
        Err(err) => {
            // If the tab is already gone, still clean up app metadata.
            if err.code == "tab_not_found" || err.code == "not_found" {
                Value::Null
            } else {
                return Err(ApiError::from(err));
            }
        }
    };
    {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        let removed_team = store.chats.remove(&id).and_then(|m| m.team_id);
        if let Some(team_id) = removed_team {
            let still_used = store.chats.values().any(|m| m.team_id.as_deref() == Some(team_id.as_str()));
            if !still_used {
                store.teams.remove(&team_id);
            }
        }
        store.save(&shared.cfg.data_dir.join("state.json"));
        write_policy_file(&shared.cfg, &store);
    }
    Ok(Json(json!({"ok": true, "result": result})))
}

async fn get_messages(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let chat = get_chat(&shared, &id)?;
    let (summary, messages) = if let Some(path) = chat.session_path.as_deref() {
        shared.cache.messages(&PathBuf::from(path))
    } else {
        (SessionSummary::default(), Vec::new())
    };
    Ok(Json(json!({
        "chat_id": id,
        "messages": messages,
        "summary": summary,
        "session_path": chat.session_path,
        "has_session": chat.has_session,
        "status": chat.status,
        "status_label": chat.status_label,
        "title": chat.title,
    })))
}

#[derive(Debug, Deserialize)]
struct SendMessageRequest {
    text: String,
}

async fn send_message(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Json(req): Json<SendMessageRequest>,
) -> Result<Json<Value>, ApiError> {
    let text = req.text.trim_end();
    if text.trim().is_empty() {
        return Err(ApiError::bad_request("message cannot be empty"));
    }
    let chat = get_chat(&shared, &id)?;
    if chat.agent_name.is_none() && chat.agent_kind.is_none() {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "agent_not_running",
            "No agent is running in this chat",
        ));
    }
    let result = shared.herdr.prompt_agent(&chat.pane_id, text).await?;
    Ok(Json(json!({"ok": true, "result": result})))
}

async fn pause_chat(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let chat = get_chat(&shared, &id)?;
    let result = shared
        .herdr
        .send_keys(&chat.pane_id, vec!["esc".into()])
        .await?;
    Ok(Json(json!({"ok": true, "action": "pause", "result": result})))
}

async fn cancel_chat(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let chat = get_chat(&shared, &id)?;
    let first = shared
        .herdr
        .send_keys(&chat.pane_id, vec!["esc".into()])
        .await?;
    tokio::time::sleep(Duration::from_millis(250)).await;
    let second = shared
        .herdr
        .send_keys(&chat.pane_id, vec!["ctrl+c".into()])
        .await
        .unwrap_or(Value::Null);
    Ok(Json(json!({
        "ok": true,
        "action": "cancel",
        "result": first,
        "clear_result": second,
    })))
}

#[derive(Debug, Deserialize)]
struct KeysRequest {
    keys: Vec<String>,
}

async fn send_keys_chat(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Json(req): Json<KeysRequest>,
) -> Result<Json<Value>, ApiError> {
    if req.keys.is_empty() {
        return Err(ApiError::bad_request("keys cannot be empty"));
    }
    if req.keys.len() > 16 || req.keys.iter().any(|k| k.len() > 64 || k.chars().any(char::is_control)) {
        return Err(ApiError::bad_request("invalid keys"));
    }
    let chat = get_chat(&shared, &id)?;
    let result = shared.herdr.send_keys(&chat.pane_id, req.keys).await?;
    Ok(Json(json!({"ok": true, "result": result})))
}

#[derive(Debug, Deserialize, Default)]
struct TerminalQuery {
    #[serde(default)]
    lines: Option<u32>,
    #[serde(default)]
    source: Option<String>,
}

async fn get_terminal(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Query(query): Query<TerminalQuery>,
) -> Result<Json<Value>, ApiError> {
    let chat = get_chat(&shared, &id)?;
    let lines = query
        .lines
        .unwrap_or(120)
        .clamp(1, shared.cfg.max_terminal_lines);
    let source = match query.source.as_deref() {
        Some("visible") => "visible",
        Some("recent") => "recent",
        Some("detection") => "detection",
        _ => "recent_unwrapped",
    };
    let result = shared.herdr.read_pane(&chat.pane_id, lines, source).await?;
    let text = result
        .get("read")
        .and_then(|r| r.get("text"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Ok(Json(json!({
        "ok": true,
        "chat_id": id,
        "text": text,
        "lines": lines,
        "source": source,
    })))
}

async fn get_network(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let chat = get_chat(&shared, &id)?;
    let (network, token) = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        match store.chats.get(&id) {
            Some(meta) => (meta.network.clone().normalized(), meta.token.clone()),
            None => (chat.network.clone(), String::new()),
        }
    };
    let log = read_access_log(&shared.cfg, Some(&token), 80);
    Ok(Json(json!({
        "chat_id": id,
        "network": network,
        "access_log": log,
        "backend": shared.cfg.network_backend,
        "proxy_host": shared.cfg.egress_proxy_host,
        "proxy_port": shared.cfg.egress_proxy_port,
    })))
}

async fn update_network(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Json(payload): Json<NetworkPolicy>,
) -> Result<Json<Value>, ApiError> {
    let chat = get_chat(&shared, &id)?;
    let _ = chat;
    let network = payload.normalized();
    {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        let Some(meta) = store.chats.get_mut(&id) else {
            return Err(ApiError::not_found("chat metadata not found"));
        };
        meta.network = network.clone();
        store.save(&shared.cfg.data_dir.join("state.json"));
        write_policy_file(&shared.cfg, &store);
    }
    Ok(Json(json!({
        "ok": true,
        "chat_id": id,
        "network": network,
    })))
}

#[derive(Debug, Deserialize, Default)]
struct LogQuery {
    #[serde(default)]
    limit: Option<usize>,
    #[serde(default)]
    chat_id: Option<String>,
}

async fn network_log(
    State(shared): State<std::sync::Arc<Shared>>,
    Query(query): Query<LogQuery>,
) -> Json<Value> {
    let limit = query.limit.unwrap_or(100).clamp(1, 500);
    let token = query.chat_id.as_deref().and_then(|id| {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        store.chats.get(id).map(|m| m.token.clone())
    });
    let log = read_access_log(&shared.cfg, token.as_deref(), limit);
    Json(json!({
        "backend": shared.cfg.network_backend,
        "access_log": log,
    }))
}

fn get_chat(shared: &Shared, id: &str) -> Result<ChatView, ApiError> {
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    if !view.connected {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "herdr_unavailable",
            view.error.unwrap_or_else(|| "Herdr is not connected".into()),
        ));
    }
    view.find_chat(id)
        .cloned()
        .ok_or_else(|| ApiError::not_found(format!("chat {id} not found")))
}

fn extract_string(value: &Value, path: &[&str]) -> Option<String> {
    let mut current = value;
    for key in path {
        current = current.get(*key)?;
    }
    current.as_str().map(ToOwned::to_owned)
}

fn ensure_absolute_cwd(cwd: &str, default_cwd: &str) -> String {
    if cwd.starts_with('/') {
        cwd.to_string()
    } else {
        default_cwd.to_string()
    }
}

fn make_unique_agent_name(raw: &str, used: &HashSet<String>) -> String {
    let mut slug = String::new();
    let mut last_dash = false;
    for ch in raw.to_ascii_lowercase().chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            slug.push(ch);
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        slug.push_str("agent");
    }
    if !slug.as_bytes()[0].is_ascii_lowercase() {
        slug.insert_str(0, "a");
    }
    slug.truncate(32);
    while slug.ends_with('-') {
        slug.pop();
    }
    let mut candidate = slug.clone();
    let mut n = 2u32;
    while used.contains(&candidate) {
        let suffix = format!("-{n}");
        let max_base = 32usize.saturating_sub(suffix.len());
        let mut base: String = slug.chars().take(max_base).collect();
        while base.ends_with('-') {
            base.pop();
        }
        candidate = format!("{base}{suffix}");
        n += 1;
    }
    candidate
}

fn read_access_log(cfg: &Config, token: Option<&str>, limit: usize) -> Vec<Value> {
    use std::io::{Read, Seek, SeekFrom};
    let path = cfg.access_log_path();
    let Ok(mut file) = std::fs::File::open(&path) else {
        return Vec::new();
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(256 * 1024);
    let _ = file.seek(SeekFrom::Start(start));
    let mut text = String::new();
    let _ = file.read_to_string(&mut text);
    if start > 0 {
        if let Some(pos) = text.find('\n') {
            text = text[pos + 1..].to_string();
        }
    }
    let mut entries: Vec<Value> = Vec::new();
    for line in text.lines().rev() {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if let Some(token) = token {
            if value.get("token").and_then(Value::as_str) != Some(token) {
                continue;
            }
        }
        entries.push(value);
        if entries.len() >= limit {
            break;
        }
    }
    entries
}
