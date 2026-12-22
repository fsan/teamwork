use std::collections::{BTreeMap, HashSet};
use std::convert::Infallible;
use std::path::{Path as FsPath, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;

use axum::extract::{DefaultBodyLimit, Multipart, Path, Query, Request, State};
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;

use crate::config::{normalize_allow_entry, normalize_policy_mode, Config};
use crate::roost::RoostError;
use crate::pi_session::{
    extension_for_image_mime, mime_from_image_extension, normalize_image_mime, ImageAttachmentView,
    SessionSummary,
};
use crate::skill_tools::{
    agent_resume_script_path, agent_runtime_dir, patch_resume_script_cwd,
    remove_agent_skills, set_restore_state, write_agent_skill_policy, write_resume_script,
    PreparedAgentSkills,
};
use crate::skill_upload::{build_template_zip, create_library_skill, store_uploaded_skills};
use crate::skills::{scan_skills, search_skills, SkillInfo};
use crate::providers;
use crate::sandbox::{self, AgentSandbox};
use crate::state::{
    continue_prompt, format_crash_context, unix_ms, user_recovery_prompt, write_policy_file,
    AgentTemplate, AppView, AttachmentFile, AttachmentGroup, ChatMeta, ChatView, ExecutionLimits,
    LimitHit, ModelOptions, NetworkPolicy, ProviderModel, ProviderTemplate, Store, TeamMeta,
    WorkspaceView,
};
use crate::usage::{iso8601_from_ms, parse_usage_events, UsageEvent};
use crate::Shared;

const TEAM_MANAGEMENT_SKILL_ID: &str = "team-management";
const MAX_TEAM_MEMBERS: usize = 16;

pub fn router(shared: std::sync::Arc<Shared>) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/styles.css", get(styles))
        .route("/app.js", get(app_js))
        .route("/favicon.svg", get(favicon))
        .route("/logo.svg", get(logo))
        .route("/docs", get(api_docs))
        .route("/api/docs", get(api_docs))
        .route("/swagger", get(api_docs))
        .route("/api/openapi.json", get(openapi_json))
        .route("/openapi.json", get(openapi_json))
        .route("/swagger.json", get(openapi_json))
        .route("/api/health", get(health))
        .route("/api/state", get(get_state))
        .route("/api/events", get(events))
        .route("/api/models", get(get_models))
        .route("/api/settings", get(get_settings).put(update_settings))
        .route("/api/providers", get(get_providers).post(create_provider))
        .route("/api/providers/{id}", put(update_provider).delete(delete_provider))
        .route("/api/templates", get(get_templates).post(create_template))
        .route("/api/templates/{id}", delete(delete_template))
        .route("/api/skills", get(get_skills).post(create_skill).delete(delete_skill))
        .route("/api/skills/template", get(skill_template))
        .route("/api/skills/upload", post(upload_skill))
        .route("/api/workspaces", get(get_workspaces))
        .route("/api/workspaces/{id}/usage", get(workspace_usage))
        .route("/api/workspaces/{id}/export", get(export_workspace))
        .route("/api/workspaces/{id}/archive", post(archive_workspace))
        .route("/api/workspaces/{id}", delete(delete_workspace))
        .route("/api/chats", get(list_chats).post(create_chat))
        .route("/api/teams", get(list_teams).post(create_team))
        .route("/api/teams/plan", post(plan_team))
        .route("/api/teams/{id}", get(get_team_detail).patch(update_team))
        .route("/api/teams/{id}/usage", get(team_usage))
        .route("/api/teams/{id}/pause", post(pause_team))
        .route("/api/teams/{id}/resume", post(resume_team))
        .route("/api/teams/{id}/agents", post(add_team_agent))
        .route("/api/teams/{id}/agents/{chat_id}", delete(remove_team_agent))
        .route("/api/team/roster", get(team_roster))
        .route("/api/team/message", post(team_message))
        .route("/api/team/agents", post(team_spawn_agent))
        .route("/api/team/agents/{target}/action", post(team_agent_action))
        .route("/api/chats/{id}", get(get_chat_detail).patch(update_chat))
        .route("/api/chats/{id}", delete(delete_chat))
        .route("/api/chats/{id}/usage", get(chat_usage))
        .route("/api/chats/{id}/events", get(chat_events))
        .route("/api/chats/{id}/messages", get(get_messages))
        .route("/api/chats/{id}/messages", post(send_message))
        .route("/api/chats/{id}/pause", post(pause_chat))
        .route("/api/chats/{id}/resume", post(resume_chat))
        .route("/api/chats/{id}/cancel", post(cancel_chat))
        .route("/api/chats/{id}/keys", post(send_keys_chat))
        .route("/api/chats/{id}/terminal", get(get_terminal))
        .route("/api/chats/{id}/attachments/{group}/{index}", get(get_attachment))
        .route("/api/chats/{id}/files", get(list_chat_files))
        .route("/api/chats/{id}/files/content", get(view_chat_file))
        .route("/api/chats/{id}/files/download", get(download_chat_file))
        .route("/api/chats/{id}/files/archive", get(download_chat_files_archive))
        .route("/api/chats/{id}/workspace-image", get(get_workspace_image))
        .route("/api/chats/{id}/network", get(get_network))
        .route("/api/chats/{id}/network", put(update_network))
        .route("/api/network/log", get(network_log))
        .layer(DefaultBodyLimit::max(25 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(
            shared.clone(),
            security_guard,
        ))
        .with_state(shared)
}

fn request_host_only(raw: &str) -> String {
    let value = raw.trim();
    let host_part = if let Some(rest) = value.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else if let Some((host, port)) = value.rsplit_once(':') {
        if !host.contains(':') && port.chars().all(|c| c.is_ascii_digit()) {
            host
        } else {
            value
        }
    } else {
        value
    };
    host_part
        .trim()
        .trim_matches(|c| c == '[' || c == ']')
        .trim_end_matches('.')
        .to_ascii_lowercase()
}

fn host_is_allowed(raw_host: &str, cfg: &Config) -> bool {
    let host = request_host_only(raw_host);
    if host.is_empty() {
        return false;
    }
    if cfg.allowed_hosts.iter().any(|allowed| allowed == &host) {
        return true;
    }
    match host.parse::<std::net::IpAddr>() {
        Ok(ip) => !ip.is_unspecified(),
        Err(_) => false,
    }
}

fn origin_matches_host(origin: &str, host_header: &str) -> bool {
    let origin = origin.trim();
    if origin.eq_ignore_ascii_case("null") {
        return false;
    }
    let rest = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
        .or_else(|| origin.strip_prefix("HTTP://"))
        .or_else(|| origin.strip_prefix("HTTPS://"));
    let Some(rest) = rest else {
        return false;
    };
    if rest.contains('@') {
        return false;
    }
    let authority = rest.split('/').next().unwrap_or("").trim();
    !authority.is_empty()
        && authority.eq_ignore_ascii_case(host_header.trim().trim_end_matches('/'))
}

async fn security_guard(
    State(shared): State<std::sync::Arc<Shared>>,
    req: Request,
    next: Next,
) -> Response {
    let cfg = &shared.cfg;
    let headers = req.headers();
    let host_header = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let Some(host_header) = host_header else {
        return ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_host",
            "Host header is required",
        )
        .into_response();
    };
    if !host_is_allowed(host_header, cfg) {
        return ApiError::new(
            StatusCode::FORBIDDEN,
            "host_not_allowed",
            "Host header is not allowed (set STORMO_ALLOWED_HOSTS for custom hostnames)",
        )
        .into_response();
    }
    if let Some(origin) = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
    {
        if !origin_matches_host(origin, host_header) {
            return ApiError::new(
                StatusCode::FORBIDDEN,
                "cross_origin_rejected",
                "cross-origin requests are not allowed",
            )
            .into_response();
        }
    }
    if let Some(site) = headers
        .get("sec-fetch-site")
        .and_then(|value| value.to_str().ok())
    {
        let site = site.trim().to_ascii_lowercase();
        if site != "same-origin" && site != "none" {
            return ApiError::new(
                StatusCode::FORBIDDEN,
                "cross_site_rejected",
                "cross-site requests are not allowed",
            )
            .into_response();
        }
    }
    let is_api = req.uri().path().starts_with("/api/");
    let method = req.method().clone();
    let mut response = next.run(req).await;
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::X_FRAME_OPTIONS,
        header::HeaderValue::from_static("DENY"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        header::HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        "permissions-policy",
        header::HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        header::HeaderValue::from_static(
            "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
        ),
    );
    if is_api || method != Method::GET {
        headers.insert(
            header::CACHE_CONTROL,
            header::HeaderValue::from_static("no-store"),
        );
    }
    response
}

fn try_admit(shared: &Shared) -> Result<tokio::sync::OwnedSemaphorePermit, ApiError> {
    shared.admission.clone().try_acquire_owned().map_err(|_| {
        ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "server_busy",
            "too many concurrent operations; retry shortly",
        )
    })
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

impl From<RoostError> for ApiError {
    fn from(err: RoostError) -> Self {
        let status = match err.code.as_str() {
            "agent_blocked" | "agent_not_running" | "agent_not_ready" => StatusCode::CONFLICT,
            "not_found" | "agent_not_found" | "pane_not_found" | "tab_not_found"
            | "workspace_not_found" | "agent_pane_not_found" => StatusCode::NOT_FOUND,
            "roost_unavailable" | "roost_disconnected" | "timeout" => {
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

fn persist_store(shared: &Shared, store: &Store) {
    store.save(&shared.cfg.data_dir.join("state.json"));
    providers::sync_pi_models(&shared.cfg, store);
    write_policy_file(&shared.cfg, store);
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

async fn logo() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "image/svg+xml")],
        include_str!("../web/logo.svg"),
    )
}

async fn api_docs() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        include_str!("../web/docs.html"),
    )
}

async fn openapi_json() -> Json<Value> {
    Json(crate::openapi::spec())
}

async fn health(State(shared): State<std::sync::Arc<Shared>>) -> Json<Value> {
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    Json(json!({
        "ok": true,
        "connected": view.connected,
        "roost_version": view.roost_version,
        "roost_error": view.error,
        "network_backend": view.network_backend,
        "chats": view.chats.len(),
        "timestamp": unix_ms(),
    }))
}

async fn get_state(State(shared): State<std::sync::Arc<Shared>>) -> Json<Value> {
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    Json(json!(view))
}

async fn events(State(shared): State<std::sync::Arc<Shared>>) -> Response {
    let Ok(sse_permit) = shared.sse_slots.clone().try_acquire_owned() else {
        return ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "too_many_sse_connections",
            "too many event streams are already open",
        )
        .into_response();
    };
    let initial = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    let mut rx = shared.tx.subscribe();
    let (tx, sse_rx) = mpsc::channel::<Result<Event, Infallible>>(64);

    if let Ok(event) = Event::default().event("state").json_data(&initial) {
        let _ = tx.try_send(Ok(event));
    }

    tokio::spawn(async move {
        let _sse_permit = sse_permit;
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

    Sse::new(ReceiverStream::new(sse_rx))
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
        .into_response()
}

#[derive(Debug, Clone)]
struct EffectiveDefaults {
    provider: String,
    model: String,
    model_options: ModelOptions,
    cwd: String,
    network_policy: String,
    network_allow: Vec<String>,
}

fn effective_defaults(cfg: &Config, store: &Store) -> EffectiveDefaults {
    let s = &store.settings;
    let provider = s
        .default_provider
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .or_else(|| cfg.catalog_default_provider.as_deref())
        .unwrap_or(&cfg.default_provider)
        .to_string();
    let model = s
        .default_model
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .or_else(|| cfg.catalog_default_model.as_deref())
        .unwrap_or(&cfg.default_model)
        .to_string();
    let cwd = s
        .default_cwd
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| ensure_absolute_cwd(v, &cfg.default_cwd))
        .unwrap_or_else(|| cfg.default_cwd.clone());
    let network_policy = normalize_policy_mode(
        s.default_network_policy
            .as_deref()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or(&cfg.default_network_policy),
    );
    let raw_allow = s
        .default_network_allow
        .clone()
        .unwrap_or_else(|| cfg.network_default_allow.clone());
    let mut network_allow = Vec::new();
    for raw in raw_allow {
        let entry = normalize_allow_entry(&raw);
        if !entry.is_empty() && !network_allow.contains(&entry) {
            network_allow.push(entry);
        }
    }
    let model_options = if !s.default_model_options.is_empty() {
        s.default_model_options.clone().normalized()
    } else if !cfg.catalog_default_model_options.is_empty() {
        cfg.catalog_default_model_options.clone().normalized()
    } else {
        ModelOptions::default()
    };
    EffectiveDefaults {
        provider,
        model,
        model_options,
        cwd,
        network_policy,
        network_allow,
    }
}

async fn get_models(State(shared): State<std::sync::Arc<Shared>>) -> Json<Value> {
    let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    let d = effective_defaults(&shared.cfg, &store);
    let templates: Vec<Value> = store
        .providers
        .iter()
        .map(providers::redacted_template)
        .collect();
    Json(json!({
        "default_provider": d.provider,
        "default_model": d.model,
        "default_model_options": d.model_options.clone(),
        "providers": templates,
        "network_backend": shared.cfg.network_backend,
    }))
}

async fn get_providers(State(shared): State<std::sync::Arc<Shared>>) -> Json<Value> {
    let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    Json(providers::providers_payload(&store))
}

#[derive(Debug, Deserialize, Default)]
struct ProviderInput {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    api: Option<String>,
    #[serde(default)]
    base_url: Option<String>,
    #[serde(default)]
    api_key: Option<String>,
    #[serde(default)]
    auth_header: Option<bool>,
    #[serde(default)]
    headers: Option<BTreeMap<String, String>>,
    #[serde(default)]
    env: Option<BTreeMap<String, String>>,
    #[serde(default)]
    compat: Option<Value>,
    #[serde(default)]
    via_relay: Option<bool>,
    #[serde(default)]
    models: Option<Vec<ProviderModel>>,
}

fn normalize_provider_input(
    input: ProviderInput,
    id: String,
    existing: Option<&ProviderTemplate>,
) -> Result<ProviderTemplate, ApiError> {
    let base = existing.cloned().unwrap_or_default();
    let models = match input.models {
        Some(list) => list,
        None => base.models.clone(),
    };
    // API responses redact secrets. An empty api_key or an empty env value on
    // update means "keep the existing secret" rather than wiping it.
    let api_key = match input.api_key {
        Some(value) if !value.trim().is_empty() => Some(value),
        _ => base.api_key.clone(),
    };
    let env = match input.env {
        Some(map) => {
            let mut merged = BTreeMap::new();
            for (key, value) in map {
                if value.trim().is_empty() {
                    if let Some(existing) = base.env.get(&key) {
                        merged.insert(key, existing.clone());
                    }
                } else {
                    merged.insert(key, value);
                }
            }
            merged
        }
        None => base.env.clone(),
    };
    let headers = match input.headers {
        Some(map) => {
            let mut merged = BTreeMap::new();
            for (key, value) in map {
                if value.trim().is_empty() {
                    if let Some(existing) = base.headers.get(&key) {
                        merged.insert(key, existing.clone());
                    }
                } else {
                    merged.insert(key, value);
                }
            }
            merged
        }
        None => base.headers.clone(),
    };
    let template = ProviderTemplate {
        id,
        name: input.name.unwrap_or(base.name),
        provider: input.provider.unwrap_or(base.provider),
        api: input.api.or(base.api),
        base_url: input.base_url.or(base.base_url),
        api_key,
        auth_header: input.auth_header.or(base.auth_header),
        headers,
        env,
        compat: input.compat.or(base.compat),
        via_relay: input.via_relay.or(base.via_relay),
        models,
        created_at: base.created_at,
        updated_at: base.updated_at,
    };
    providers::normalize_provider_template(template)
        .map_err(|e| ApiError::bad_request(e))
}

fn check_provider_unique(
    store: &Store,
    template: &ProviderTemplate,
) -> Result<(), ApiError> {
    let provider_id = providers::template_provider_id(template);
    let duplicate = store.providers.iter().any(|p| {
        !p.id.eq_ignore_ascii_case(&template.id)
            && providers::template_provider_id(p).eq_ignore_ascii_case(&provider_id)
    });
    if duplicate {
        return Err(ApiError::bad_request(format!(
            "another provider template already uses provider ID \"{provider_id}\""
        )));
    }
    Ok(())
}

async fn create_provider(
    State(shared): State<std::sync::Arc<Shared>>,
    Json(input): Json<ProviderInput>,
) -> Result<Json<Value>, ApiError> {
    let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    let id = input
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("prov_{}", uuid::Uuid::new_v4().simple().to_string().chars().take(10).collect::<String>()));
    if store
        .providers
        .iter()
        .any(|p| p.id.eq_ignore_ascii_case(&id))
    {
        return Err(ApiError::bad_request(format!(
            "provider template \"{id}\" already exists"
        )));
    }
    let template = normalize_provider_input(input, id, None)?;
    check_provider_unique(&store, &template)?;
    store.providers.push(template.clone());
    persist_store(&shared, &store);
    Ok(Json(json!({
        "ok": true,
        "provider": providers::redacted_template(&template),
        "providers": providers::providers_payload(&store)["providers"].clone(),
    })))
}

async fn update_provider(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Json(input): Json<ProviderInput>,
) -> Result<Json<Value>, ApiError> {
    let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    let existing = store
        .providers
        .iter()
        .find(|p| p.id == id)
        .cloned()
        .ok_or_else(|| ApiError::not_found(format!("provider template not found: {id}")))?;
    let template = normalize_provider_input(input, id.clone(), Some(&existing))?;
    check_provider_unique(&store, &template)?;
    if let Some(slot) = store.providers.iter_mut().find(|p| p.id == id) {
        *slot = template.clone();
    }
    persist_store(&shared, &store);
    Ok(Json(json!({
        "ok": true,
        "provider": providers::redacted_template(&template),
        "providers": providers::providers_payload(&store)["providers"].clone(),
    })))
}

async fn delete_provider(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    let before = store.providers.len();
    store.providers.retain(|p| p.id != id);
    if store.providers.len() == before {
        return Err(ApiError::not_found(format!(
            "provider template not found: {id}"
        )));
    }
    if store
        .settings
        .default_provider
        .as_deref()
        .map(|p| p.eq_ignore_ascii_case(&id))
        .unwrap_or(false)
    {
        store.settings.default_provider = None;
    }
    persist_store(&shared, &store);
    Ok(Json(json!({
        "ok": true,
        "id": id,
        "providers": providers::providers_payload(&store)["providers"].clone(),
    })))
}

async fn get_workspaces(State(shared): State<std::sync::Arc<Shared>>) -> Json<Value> {
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    Json(json!({"workspaces": view.workspaces}))
}

#[derive(Debug, Deserialize, Default)]
struct ChatsQuery {
    #[serde(default)]
    workspace_id: Option<String>,
    #[serde(default)]
    team_id: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    q: Option<String>,
}

async fn list_chats(
    State(shared): State<std::sync::Arc<Shared>>,
    Query(query): Query<ChatsQuery>,
) -> Json<Value> {
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    let q = query.q.unwrap_or_default().trim().to_ascii_lowercase();
    let chats: Vec<ChatView> = view
        .chats
        .iter()
        .filter(|c| {
            query
                .workspace_id
                .as_deref()
                .map(|w| c.workspace_id == w)
                .unwrap_or(true)
                && query
                    .team_id
                    .as_deref()
                    .map(|t| c.team_id.as_deref() == Some(t))
                    .unwrap_or(true)
                && query
                    .status
                    .as_deref()
                    .map(|s| c.status.eq_ignore_ascii_case(s))
                    .unwrap_or(true)
                && (q.is_empty() || {
                    let haystack = format!(
                        "{} {} {} {} {} {} {}",
                        c.id,
                        c.title,
                        c.agent_name.clone().unwrap_or_default(),
                        c.workspace_label,
                        c.cwd.clone().unwrap_or_default(),
                        c.model.clone().unwrap_or_default(),
                        c.preview
                    )
                    .to_ascii_lowercase();
                    q.split_whitespace().all(|token| haystack.contains(token))
                })
        })
        .cloned()
        .collect();
    Json(json!({"chats": chats}))
}

async fn get_chat_detail(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let chat = get_chat(&shared, &id)?;
    Ok(Json(json!({"chat": chat})))
}

fn find_workspace(view: &crate::state::AppView, id: &str) -> Result<WorkspaceView, ApiError> {
    view.workspaces
        .iter()
        .find(|w| w.id == id)
        .cloned()
        .ok_or_else(|| ApiError::not_found(format!("workspace {id} not found")))
}

#[derive(Debug, Deserialize, Default)]
struct UsageQuery {
    #[serde(default)]
    from_ms: Option<u64>,
    #[serde(default)]
    to_ms: Option<u64>,
    #[serde(default)]
    bucket_ms: Option<u64>,
}

fn choose_usage_bucket_ms(span_ms: u64) -> u64 {
    let hour = 3_600_000u64;
    let day = 86_400_000u64;
    if span_ms <= 6 * hour {
        5 * 60_000
    } else if span_ms <= 2 * day {
        hour
    } else if span_ms <= 60 * day {
        day
    } else if span_ms <= 365 * day {
        7 * day
    } else {
        30 * day
    }
}

#[derive(Debug, Clone, Default)]
struct UsageAggregate {
    tokens: u64,
    input: u64,
    output: u64,
    cache_read: u64,
    cache_write: u64,
    requests: u64,
    agents: u64,
    used_agents: u64,
    first_ts: Option<u64>,
    last_ts: Option<u64>,
}

impl UsageAggregate {
    fn record_event(&mut self, ev: &UsageEvent) {
        self.tokens += ev.tokens;
        self.input += ev.input;
        self.output += ev.output;
        self.cache_read += ev.cache_read;
        self.cache_write += ev.cache_write;
        self.requests += 1;
        self.first_ts = Some(self.first_ts.map(|v| v.min(ev.ts)).unwrap_or(ev.ts));
        self.last_ts = Some(self.last_ts.map(|v| v.max(ev.ts)).unwrap_or(ev.ts));
    }

    fn record_agent(&mut self, events: &[UsageEvent]) {
        self.agents += 1;
        if !events.is_empty() {
            self.used_agents += 1;
        }
        for ev in events {
            self.record_event(ev);
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "tokens": self.tokens,
            "input": self.input,
            "output": self.output,
            "cache_read": self.cache_read,
            "cache_write": self.cache_write,
            "requests": self.requests,
            "agents": self.agents,
            "used_agents": self.used_agents,
            "first_ts": self.first_ts,
            "last_ts": self.last_ts,
        })
    }
}

fn usage_team_names(
    shared: &Shared,
    workspace_id: &str,
    chats: &[ChatView],
) -> BTreeMap<String, String> {
    let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    let mut teams: BTreeMap<String, String> = store
        .teams
        .values()
        .filter(|t| t.workspace_id == workspace_id)
        .map(|t| (t.id.clone(), t.name.clone()))
        .collect();
    for chat in chats {
        if let Some(team_id) = &chat.team_id {
            teams
                .entry(team_id.clone())
                .or_insert_with(|| chat.team_name.clone().unwrap_or_else(|| team_id.clone()));
        }
    }
    teams
}

#[allow(clippy::too_many_arguments)]
fn build_usage_payload(
    scope: &str,
    scope_id: &str,
    scope_label: &str,
    ws: &WorkspaceView,
    chats: Vec<ChatView>,
    team_names: &BTreeMap<String, String>,
    visible_team_ids: Option<&[String]>,
    team_meta: Option<Value>,
    chat_meta: Option<Value>,
    q: &UsageQuery,
) -> Value {
    let mut totals = UsageAggregate::default();
    let mut standalone = UsageAggregate::default();
    let mut team_aggs: BTreeMap<String, UsageAggregate> = BTreeMap::new();
    let mut agents: Vec<Value> = Vec::new();
    let mut all_events: Vec<(
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        UsageEvent,
    )> = Vec::new();

    for chat in &chats {
        let mut events = chat
            .session_path
            .as_deref()
            .map(|p| parse_usage_events(std::path::Path::new(p)))
            .unwrap_or_default();
        events.retain(|e| {
            q.from_ms.map(|f| e.ts >= f).unwrap_or(true)
                && q.to_ms.map(|t| e.ts <= t).unwrap_or(true)
        });
        let team_id = chat.team_id.clone();
        let team_name = team_id
            .as_deref()
            .and_then(|tid| team_names.get(tid))
            .cloned()
            .or_else(|| chat.team_name.clone());
        let team_role = chat.team_role.clone();
        let mut agent_agg = UsageAggregate::default();
        agent_agg.record_agent(&events);
        totals.record_agent(&events);
        match &team_id {
            Some(tid) => team_aggs
                .entry(tid.clone())
                .or_default()
                .record_agent(&events),
            None => standalone.record_agent(&events),
        }
        let agent_name = chat
            .agent_name
            .clone()
            .unwrap_or_else(|| chat.id.clone());
        for ev in &events {
            all_events.push((
                chat.id.clone(),
                chat.title.clone(),
                agent_name.clone(),
                team_id.clone(),
                team_name.clone(),
                team_role.clone(),
                ev.clone(),
            ));
        }
        agents.push(json!({
            "chat_id": chat.id,
            "pane_id": chat.pane_id,
            "title": chat.title,
            "agent_name": chat.agent_name,
            "workspace_id": chat.workspace_id,
            "workspace_label": chat.workspace_label,
            "team_id": team_id,
            "team_name": team_name,
            "team_role": team_role,
            "model": chat.model,
            "status": chat.status,
            "has_session": chat.has_session,
            "session_path": chat.session_path,
            "tokens": agent_agg.tokens,
            "input": agent_agg.input,
            "output": agent_agg.output,
            "cache_read": agent_agg.cache_read,
            "cache_write": agent_agg.cache_write,
            "requests": agent_agg.requests,
            "first_ts": agent_agg.first_ts,
            "last_ts": agent_agg.last_ts,
        }));
    }
    agents.sort_by(|a, b| {
        let at = a.get("tokens").and_then(Value::as_u64).unwrap_or(0);
        let bt = b.get("tokens").and_then(Value::as_u64).unwrap_or(0);
        bt.cmp(&at).then_with(|| {
            a.get("title").and_then(Value::as_str).unwrap_or("")
                .cmp(b.get("title").and_then(Value::as_str).unwrap_or(""))
        })
    });

    let mut teams_json: Vec<Value> = visible_team_ids
        .unwrap_or(&[])
        .iter()
        .map(|team_id| {
            let name = team_names
                .get(team_id)
                .cloned()
                .unwrap_or_else(|| team_id.clone());
            let agg = team_aggs.get(team_id).cloned().unwrap_or_default();
            let mut row = agg.to_json();
            if let Value::Object(ref mut map) = row {
                map.insert("team_id".into(), json!(team_id));
                map.insert("name".into(), json!(name));
                map.insert("workspace_id".into(), json!(ws.id));
            }
            row
        })
        .collect();
    teams_json.sort_by(|a, b| {
        let at = a.get("tokens").and_then(Value::as_u64).unwrap_or(0);
        let bt = b.get("tokens").and_then(Value::as_u64).unwrap_or(0);
        bt.cmp(&at).then_with(|| {
            a.get("name").and_then(Value::as_str).unwrap_or("")
                .cmp(b.get("name").and_then(Value::as_str).unwrap_or(""))
        })
    });

    let min_ts = totals.first_ts;
    let max_ts = totals.last_ts;
    let now = unix_ms();
    let start = q.from_ms.unwrap_or(min_ts.unwrap_or(0));
    let end = q.to_ms.unwrap_or_else(|| {
        if q.from_ms.is_some() {
            now.max(max_ts.unwrap_or(0))
        } else {
            max_ts.unwrap_or(now)
        }
    });
    let mut bucket_ms = q
        .bucket_ms
        .filter(|b| *b >= 1000)
        .unwrap_or_else(|| choose_usage_bucket_ms(end.saturating_sub(start)));
    if bucket_ms < 1000 {
        bucket_ms = 1000;
    }
    while end.saturating_sub(start) / bucket_ms > 400 {
        bucket_ms = bucket_ms.saturating_mul(2);
    }

    let mut series: Vec<Value> = Vec::new();
    if !all_events.is_empty() {
        let range_start = q.from_ms.unwrap_or(min_ts.unwrap_or(start));
        let range_end = q.to_ms.unwrap_or(if q.from_ms.is_some() {
            end
        } else {
            max_ts.unwrap_or(end)
        });
        let first_bucket = (range_start / bucket_ms) * bucket_ms;
        let last_bucket = (range_end / bucket_ms) * bucket_ms;
        let mut buckets: BTreeMap<u64, [u64; 6]> = BTreeMap::new();
        let mut t = first_bucket;
        loop {
            buckets.insert(t, [0; 6]);
            if t >= last_bucket || buckets.len() > 600 {
                break;
            }
            match t.checked_add(bucket_ms) {
                Some(next) if next > t => t = next,
                _ => break,
            }
        }
        for (_, _, _, _, _, _, ev) in &all_events {
            let b = (ev.ts / bucket_ms) * bucket_ms;
            let entry = buckets.entry(b).or_insert([0; 6]);
            entry[0] += ev.tokens;
            entry[1] += ev.input;
            entry[2] += ev.output;
            entry[3] += ev.cache_read;
            entry[4] += ev.cache_write;
            entry[5] += 1;
        }
        for (t, vals) in buckets {
            series.push(json!({
                "start": t,
                "end": t + bucket_ms,
                "iso": iso8601_from_ms(t),
                "tokens": vals[0],
                "input": vals[1],
                "output": vals[2],
                "cache_read": vals[3],
                "cache_write": vals[4],
                "requests": vals[5],
            }));
        }
    }

    all_events.sort_by_key(|(_, _, _, _, _, _, ev)| ev.ts);
    let events_json: Vec<Value> = all_events
        .iter()
        .map(|(chat_id, title, agent, team_id, team_name, team_role, ev)| {
            json!({
                "ts": ev.ts,
                "iso": iso8601_from_ms(ev.ts),
                "chat_id": chat_id,
                "title": title,
                "agent_name": agent,
                "team_id": team_id,
                "team_name": team_name,
                "team_role": team_role,
                "tokens": ev.tokens,
                "input": ev.input,
                "output": ev.output,
                "cache_read": ev.cache_read,
                "cache_write": ev.cache_write,
            })
        })
        .collect();

    let mut payload: serde_json::Map<String, Value> = serde_json::Map::new();
    payload.insert("scope".into(), json!(scope));
    payload.insert("scope_id".into(), json!(scope_id));
    payload.insert("scope_label".into(), json!(scope_label));
    payload.insert("workspace".into(), json!(ws));
    if let Some(team) = team_meta {
        payload.insert("team".into(), team);
    }
    if let Some(chat) = chat_meta {
        payload.insert("chat".into(), chat);
    }
    payload.insert("generated_at".into(), json!(now));
    payload.insert("from_ms".into(), json!(q.from_ms));
    payload.insert("to_ms".into(), json!(q.to_ms));
    payload.insert("bucket_ms".into(), json!(bucket_ms));
    payload.insert("totals".into(), totals.to_json());
    if scope == "workspace" {
        payload.insert("standalone".into(), standalone.to_json());
    }
    payload.insert("teams".into(), json!(teams_json));
    payload.insert("agents".into(), json!(agents));
    payload.insert("series".into(), json!(series));
    payload.insert("events".into(), json!(events_json));
    Value::Object(payload)
}

async fn workspace_usage(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Query(q): Query<UsageQuery>,
) -> Result<Json<Value>, ApiError> {
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    let ws = find_workspace(&view, &id)?;
    let chats: Vec<ChatView> = view
        .chats
        .iter()
        .filter(|c| c.workspace_id == id)
        .cloned()
        .collect();
    let team_names = usage_team_names(&shared, &id, &chats);
    let team_ids: Vec<String> = team_names.keys().cloned().collect();
    Ok(Json(build_usage_payload(
        "workspace",
        &ws.id,
        &ws.label,
        &ws,
        chats,
        &team_names,
        Some(&team_ids),
        None,
        None,
        &q,
    )))
}

async fn team_usage(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Query(q): Query<UsageQuery>,
) -> Result<Json<Value>, ApiError> {
    let team = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        store
            .teams
            .get(&id)
            .cloned()
            .ok_or_else(|| ApiError::not_found(format!("team {id} not found")))?
    };
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    let ws = find_workspace(&view, &team.workspace_id)?;
    let chats: Vec<ChatView> = view
        .chats
        .iter()
        .filter(|c| {
            c.workspace_id == team.workspace_id && c.team_id.as_deref() == Some(id.as_str())
        })
        .cloned()
        .collect();
    let team_names = usage_team_names(&shared, &team.workspace_id, &chats);
    let master_agent = chats
        .iter()
        .find(|c| c.team_role.as_deref() == Some("master"))
        .and_then(|c| c.agent_name.clone());
    let team_meta = json!({
        "id": team.id.clone(),
        "name": team.name.clone(),
        "workspace_id": team.workspace_id.clone(),
        "master_agent": master_agent,
    });
    let visible = vec![team.id.clone()];
    Ok(Json(build_usage_payload(
        "team",
        &team.id,
        &team.name,
        &ws,
        chats,
        &team_names,
        Some(&visible),
        Some(team_meta),
        None,
        &q,
    )))
}

async fn chat_usage(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Query(q): Query<UsageQuery>,
) -> Result<Json<Value>, ApiError> {
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    let chat = view
        .find_chat(&id)
        .cloned()
        .ok_or_else(|| ApiError::not_found(format!("chat {id} not found")))?;
    let ws = find_workspace(&view, &chat.workspace_id)?;
    let chats = vec![chat.clone()];
    let team_names = usage_team_names(&shared, &chat.workspace_id, &chats);
    let team_name = chat
        .team_id
        .as_deref()
        .and_then(|tid| team_names.get(tid))
        .cloned()
        .or_else(|| chat.team_name.clone());
    let chat_meta = json!({
        "chat_id": chat.id.clone(),
        "pane_id": chat.pane_id.clone(),
        "title": chat.title.clone(),
        "agent_name": chat.agent_name.clone(),
        "workspace_id": chat.workspace_id.clone(),
        "workspace_label": chat.workspace_label.clone(),
        "team_id": chat.team_id.clone(),
        "team_name": team_name,
        "team_role": chat.team_role.clone(),
        "model": chat.model.clone(),
        "status": chat.status.clone(),
    });
    Ok(Json(build_usage_payload(
        "agent",
        &chat.id,
        &chat.title,
        &ws,
        chats,
        &team_names,
        None,
        None,
        Some(chat_meta),
        &q,
    )))
}

fn safe_filename_part(raw: &str) -> String {
    sandbox::safe_upload_key(raw)
}

fn md_message_heading(role: &str, ts_ms: Option<u64>, ts_iso: Option<&str>, extra: &str) -> String {
    let when = ts_ms
        .map(iso8601_from_ms)
        .or_else(|| ts_iso.map(ToOwned::to_owned))
        .unwrap_or_default();
    let label = match role {
        "user" => "👤 User",
        "assistant" => "🤖 Assistant",
        "tool" => "🔧 Tool",
        "system" => "⚙ System",
        _ => "Message",
    };
    let suffix = if when.is_empty() && extra.is_empty() {
        String::new()
    } else if when.is_empty() {
        format!(" — {extra}")
    } else if extra.is_empty() {
        format!(" — {when}")
    } else {
        format!(" — {when} · {extra}")
    };
    format!("### {label}{suffix}\n\n")
}

fn render_markdown_transcript(chat: &ChatView, messages: &[crate::pi_session::ChatMessage]) -> String {
    let mut out = String::new();
    let agent_name = chat.agent_name.clone().unwrap_or_else(|| chat.id.clone());
    out.push_str(&format!("## {} (`{}`)\n\n", chat.title, agent_name));
    out.push_str(&format!("- Chat ID: `{}`\n", chat.id));
    out.push_str(&format!("- Status: {}\n", chat.status_label));
    if let Some(model) = &chat.model {
        out.push_str(&format!("- Model: `{model}`\n"));
    }
    if let Some(cwd) = &chat.cwd {
        out.push_str(&format!("- Working directory: `{cwd}`\n"));
    }
    if !chat.skills.is_empty() {
        out.push_str(&format!("- Skills: {}\n", chat.skills.join(", ")));
        out.push_str(&format!(
            "- Skill tool execution: {}\n",
            if chat.skill_tools.is_empty() {
                "blocked".to_string()
            } else {
                format!("allowed for {}", chat.skill_tools.join(", "))
            }
        ));
    }
    out.push_str(&format!(
        "- Network: {} (allow: {})\n",
        chat.network.mode,
        if chat.network.allow.is_empty() {
            "—".to_string()
        } else {
            chat.network.allow.join(", ")
        }
    ));
    if let Some(session) = &chat.session_path {
        out.push_str(&format!("- Session file: `{session}`\n"));
    }
    out.push_str("\n");
    if messages.is_empty() {
        out.push_str("_No messages recorded._\n\n");
        return out;
    }
    for msg in messages {
        if msg.role == "user" {
            out.push_str(&md_message_heading(
                "user",
                msg.timestamp_ms,
                msg.timestamp.as_deref(),
                "",
            ));
            if !msg.text.trim().is_empty() {
                out.push_str(msg.text.trim());
                out.push_str("\n\n");
            }
        } else if msg.role == "assistant" {
            let mut extra_parts = Vec::new();
            if let Some(model) = &msg.model {
                extra_parts.push(model.clone());
            }
            if let Some(usage) = &msg.usage {
                extra_parts.push(usage.clone());
            }
            out.push_str(&md_message_heading(
                "assistant",
                msg.timestamp_ms,
                msg.timestamp.as_deref(),
                &extra_parts.join(" · "),
            ));
            if let Some(thinking) = msg.thinking.as_deref().filter(|t| !t.trim().is_empty()) {
                out.push_str("<details>\n<summary>Thinking</summary>\n\n");
                out.push_str(thinking.trim());
                out.push_str("\n\n</details>\n\n");
            }
            for tc in &msg.tool_calls {
                out.push_str(&format!(
                    "**Tool call `{}`**\n\n```json\n{}\n```\n\n",
                    tc.name, tc.arguments
                ));
            }
            if !msg.text.trim().is_empty() {
                out.push_str(msg.text.trim());
                out.push_str("\n\n");
            }
            if let Some(err) = msg.error_message.as_deref().filter(|s| !s.trim().is_empty()) {
                out.push_str(&format!("> **Error:** {}\n\n", err.trim()));
            } else if msg.stop_reason.as_deref() == Some("aborted") {
                out.push_str("> _Run cancelled / interrupted._\n\n");
            }
        } else if msg.role == "tool" {
            let name = msg.tool_name.clone().unwrap_or_else(|| "tool".into());
            out.push_str(&md_message_heading(
                "tool",
                msg.timestamp_ms,
                msg.timestamp.as_deref(),
                if msg.is_error { "error" } else { "" },
            ));
            out.push_str(&format!(
                "**{}**\n\n```text\n{}\n```\n\n",
                name,
                msg.text.trim_end()
            ));
        } else if msg.role == "system" {
            out.push_str(&md_message_heading(
                "system",
                msg.timestamp_ms,
                msg.timestamp.as_deref(),
                "",
            ));
            out.push_str(msg.text.trim());
            out.push_str("\n\n");
        }
    }
    out
}

#[derive(Debug, Deserialize, Default)]
struct ExportQuery {
    #[serde(default)]
    format: Option<String>,
}

async fn export_workspace(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Query(q): Query<ExportQuery>,
) -> Result<Response, ApiError> {
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    let ws = find_workspace(&view, &id)?;
    let chats: Vec<ChatView> = view
        .chats
        .iter()
        .filter(|c| c.workspace_id == id)
        .cloned()
        .collect();
    let format = q.format.unwrap_or_else(|| "md".into()).to_ascii_lowercase();
    let base_name = format!(
        "{}-{}",
        safe_filename_part(&ws.label),
        safe_filename_part(&ws.id)
    );
    if format == "json" {
        let agents: Vec<Value> = chats
            .iter()
            .map(|chat| {
                let (summary, messages) = chat
                    .session_path
                    .as_deref()
                    .map(|p| shared.cache.messages(std::path::Path::new(p)))
                    .unwrap_or_default();
                json!({
                    "chat_id": chat.id,
                    "pane_id": chat.pane_id,
                    "title": chat.title,
                    "agent_name": chat.agent_name,
                    "agent_kind": chat.agent_kind,
                    "status": chat.status,
                    "status_label": chat.status_label,
                    "model": chat.model,
                    "cwd": chat.cwd,
                    "skills": chat.skills,
                    "network": chat.network,
                    "session_path": chat.session_path,
                    "session_id": chat.session_id,
                    "created_at": chat.created_at,
                    "summary": summary,
                    "messages": messages,
                })
            })
            .collect();
        let payload = json!({
            "workspace": ws,
            "exported_at": unix_ms(),
            "exported_at_iso": iso8601_from_ms(unix_ms()),
            "agent_count": chats.len(),
            "agents": agents,
        });
        let body = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".into());
        let headers = [
            (
                header::CONTENT_TYPE,
                "application/json; charset=utf-8".to_string(),
            ),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{base_name}-conversations.json\""),
            ),
        ];
        return Ok((headers, body).into_response());
    }

    let mut out = String::new();
    out.push_str(&format!("# Workspace: {}\n\n", ws.label));
    out.push_str(&format!("- Workspace ID: `{}`\n", ws.id));
    out.push_str(&format!("- Exported: {}\n", iso8601_from_ms(unix_ms())));
    if let Some(cwd) = &ws.cwd {
        out.push_str(&format!("- Working directory: `{cwd}`\n"));
    }
    out.push_str(&format!("- Agents: {}\n\n", chats.len()));
    out.push_str("---\n\n");
    if chats.is_empty() {
        out.push_str("_No agents in this workspace._\n");
    }
    for chat in &chats {
        let (_summary, messages) = chat
            .session_path
            .as_deref()
            .map(|p| shared.cache.messages(std::path::Path::new(p)))
            .unwrap_or_default();
        out.push_str(&render_markdown_transcript(chat, &messages));
        out.push_str("---\n\n");
    }
    let headers = [
        (
            header::CONTENT_TYPE,
            "text/markdown; charset=utf-8".to_string(),
        ),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{base_name}-conversations.md\""),
        ),
    ];
    Ok((headers, out).into_response())
}

#[derive(Debug, Deserialize, Default)]
struct ArchiveWorkspaceRequest {
    #[serde(default)]
    archived: Option<bool>,
}

async fn archive_workspace(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Json(req): Json<ArchiveWorkspaceRequest>,
) -> Result<Json<Value>, ApiError> {
    {
        let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
        find_workspace(&view, &id)?;
    }
    let archived = req.archived.unwrap_or(true);
    {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        if archived {
            if !store.archived_workspaces.iter().any(|w| w == &id) {
                store.archived_workspaces.push(id.clone());
            }
        } else {
            store.archived_workspaces.retain(|w| w != &id);
        }
        store.save(&shared.cfg.data_dir.join("state.json"));
    }
    Ok(Json(json!({"ok": true, "workspace_id": id, "archived": archived})))
}

async fn delete_workspace(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    find_workspace(&view, &id)?;
    let chats: Vec<ChatView> = view
        .chats
        .iter()
        .filter(|c| c.workspace_id == id)
        .cloned()
        .collect();
    let close_result = match shared.roost.close_workspace(&id).await {
        Ok(v) => v,
        Err(err) => {
            if err.code == "workspace_not_found" || err.code == "not_found" {
                Value::Null
            } else {
                return Err(ApiError::from(err));
            }
        }
    };
    for chat in &chats {
        if let Some(name) = chat.agent_name.as_deref() {
            remove_agent_skills(&shared.cfg.agent_skills_dir, name);
            sandbox::remove_agent_state(&shared.cfg, name);
        }
        remove_chat_upload_dirs(&shared.cfg, chat.agent_name.as_deref(), &chat.id);
    }
    {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        let mut touched_teams: HashSet<String> = HashSet::new();
        for chat in &chats {
            if let Some(meta) = store.chats.remove(&chat.id) {
                if let Some(team_id) = meta.team_id {
                    touched_teams.insert(team_id);
                }
            }
        }
        for team_id in touched_teams {
            let still_used = store
                .chats
                .values()
                .any(|m| m.team_id.as_deref() == Some(&team_id));
            if !still_used {
                store.teams.remove(&team_id);
            }
        }
        store.archived_workspaces.retain(|w| w != &id);
        store.workspace_roots.remove(&id);
        persist_store(&shared, &store);
    }
    Ok(Json(json!({
        "ok": true,
        "workspace_id": id,
        "closed_chats": chats.len(),
        "result": close_result,
    })))
}

#[derive(Debug, Deserialize, Default)]
struct SkillsQuery {
    #[serde(default)]
    q: Option<String>,
    #[serde(default)]
    include_session: Option<bool>,
    #[serde(default)]
    id: Option<String>,
}

/// Combined skill library: user-uploaded skills take precedence over the
/// versioned built-in skills when both expose the same id.
fn scan_library_skills(cfg: &Config) -> Vec<SkillInfo> {
    let mut skills = scan_skills(&cfg.user_skills_dir);
    for skill in scan_skills(&cfg.skills_dir) {
        if !skills.iter().any(|s| s.id == skill.id) {
            skills.push(skill);
        }
    }
    skills.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    skills
}

async fn get_skills(
    State(shared): State<std::sync::Arc<Shared>>,
    Query(query): Query<SkillsQuery>,
) -> Json<Value> {
    let include_session = query.include_session.unwrap_or(false);
    let query_text = query.q.unwrap_or_default();
    let want_id = query.id.unwrap_or_default().trim().to_string();

    let library = scan_library_skills(&shared.cfg);
    let session = if include_session {
        scan_skills(&shared.cfg.session_skills_dir)
    } else {
        Vec::new()
    };

    let mut items: Vec<Value> = Vec::new();
    let library_filtered = if !query_text.trim().is_empty() {
        search_skills(&library, &query_text)
    } else {
        library
    };
    for skill in library_filtered {
        if !want_id.is_empty() && skill.id != want_id && skill.name != want_id {
            continue;
        }
        let mut value = json!(skill);
        if include_session {
            value["source"] = json!("library");
        }
        items.push(value);
    }
    let session_filtered = if !query_text.trim().is_empty() {
        search_skills(&session, &query_text)
    } else {
        session
    };
    for skill in session_filtered {
        if !want_id.is_empty() && skill.id != want_id && skill.name != want_id {
            continue;
        }
        items.push(json!({
            "id": skill.id,
            "name": skill.name,
            "description": skill.description,
            "path": skill.path,
            "source": "session",
            "session_only": true,
        }));
    }
    let mut response = json!({
        "skills": items,
        "skills_dir": shared.cfg.skills_dir.to_string_lossy(),
        "user_skills_dir": shared.cfg.user_skills_dir.to_string_lossy(),
        "query": query_text,
        "include_session": include_session,
    });
    if include_session {
        response["session_skills_dir"] = json!(shared.cfg.session_skills_dir.to_string_lossy());
    }
    Json(response)
}

#[derive(Debug, Deserialize)]
struct CreateSkillRequest {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    overwrite: Option<bool>,
}

async fn create_skill(
    State(shared): State<std::sync::Arc<Shared>>,
    Json(req): Json<CreateSkillRequest>,
) -> Result<Json<Value>, ApiError> {
    let raw_name = req
        .name
        .or(req.id)
        .unwrap_or_default();
    let description = req.description.as_deref().unwrap_or("");
    let content = req.content.as_deref().or(req.body.as_deref());
    let overwrite = req.overwrite.unwrap_or(false);
    match create_library_skill(
        &shared.cfg.user_skills_dir,
        &raw_name,
        description,
        content,
        overwrite,
    ) {
        Ok(skill) => Ok(Json(json!({"ok": true, "skill": skill}))),
        Err(message) => {
            let lower = message.to_ascii_lowercase();
            let status = if lower.contains("already exists") {
                StatusCode::CONFLICT
            } else {
                StatusCode::BAD_REQUEST
            };
            let code = if status == StatusCode::CONFLICT {
                "skill_exists"
            } else {
                "invalid_skill"
            };
            Err(ApiError::new(status, code, message))
        }
    }
}

fn settings_json(cfg: &Config, store: &Store) -> Value {
    let d = effective_defaults(cfg, store);
    json!({
        "defaults": {
            "provider": d.provider,
            "model": d.model,
            "model_options": d.model_options.clone(),
            "cwd": d.cwd,
            "network_policy": d.network_policy,
            "network_allow": d.network_allow,
        },
        "overrides": store.settings,
        "skills_dir": cfg.skills_dir.to_string_lossy(),
        "user_skills_dir": cfg.user_skills_dir.to_string_lossy(),
    })
}

async fn get_settings(State(shared): State<std::sync::Arc<Shared>>) -> Json<Value> {
    let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    Json(settings_json(&shared.cfg, &store))
}

#[derive(Debug, Deserialize, Default)]
struct SettingsDefaultsInput {
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    model_options: Option<ModelOptions>,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    network_policy: Option<String>,
    #[serde(default)]
    network_allow: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, Default)]
struct SettingsUpdateRequest {
    #[serde(default)]
    defaults: Option<SettingsDefaultsInput>,
}

async fn update_settings(
    State(shared): State<std::sync::Arc<Shared>>,
    Json(req): Json<SettingsUpdateRequest>,
) -> Result<Json<Value>, ApiError> {
    let cfg = shared.cfg.clone();
    if let Some(input) = req.defaults {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(provider) = input.provider {
            let trimmed = provider.trim();
            store.settings.default_provider = if trimmed.is_empty() { None } else { Some(trimmed.chars().take(120).collect()) };
        }
        if let Some(model) = input.model {
            let trimmed = model.trim();
            store.settings.default_model = if trimmed.is_empty() { None } else { Some(trimmed.chars().take(160).collect()) };
        }
        if let Some(options) = input.model_options {
            store.settings.default_model_options = options.normalized();
        }
        if let Some(cwd) = input.cwd {
            let trimmed = cwd.trim();
            if trimmed.is_empty() {
                store.settings.default_cwd = None;
            } else {
                if !trimmed.starts_with('/') {
                    return Err(ApiError::bad_request("default working directory must be an absolute path inside the container"));
                }
                let app_root = workspace_root(&cfg).to_string_lossy().to_string();
                let cwd = resolve_cwd_in_root(trimmed, &cfg.default_cwd, &app_root, false)?;
                store.settings.default_cwd = Some(cwd.chars().take(400).collect());
            }
        }
        if let Some(policy) = input.network_policy {
            let trimmed = policy.trim();
            store.settings.default_network_policy = if trimmed.is_empty() {
                None
            } else {
                Some(normalize_policy_mode(trimmed))
            };
        }
        if let Some(allow) = input.network_allow {
            let mut normalized = Vec::new();
            for raw in allow {
                let entry = normalize_allow_entry(&raw);
                if !entry.is_empty() && !normalized.contains(&entry) {
                    normalized.push(entry);
                }
            }
            store.settings.default_network_allow = Some(normalized);
        }
        persist_store(&shared, &store);
        return Ok(Json(settings_json(&cfg, &store)));
    }
    let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    Ok(Json(settings_json(&cfg, &store)))
}

#[derive(Debug, Deserialize, Default)]
struct TemplatesQuery {
    #[serde(default)]
    kind: Option<String>,
}

fn template_kind(raw: Option<&str>) -> Result<String, ApiError> {
    let kind = raw.unwrap_or("").trim().to_ascii_lowercase();
    match kind.as_str() {
        "chat" | "team" => Ok(kind),
        _ => Err(ApiError::bad_request("template kind must be 'chat' or 'team'")),
    }
}

async fn get_templates(
    State(shared): State<std::sync::Arc<Shared>>,
    Query(q): Query<TemplatesQuery>,
) -> Result<Json<Value>, ApiError> {
    let filter = match q.kind.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(k) => Some(template_kind(Some(k))?),
        None => None,
    };
    let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    let mut templates: Vec<AgentTemplate> = store
        .templates
        .iter()
        .filter(|t| filter.as_deref().map(|k| t.kind == k).unwrap_or(true))
        .cloned()
        .collect();
    templates.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(Json(json!({"templates": templates})))
}

#[derive(Debug, Deserialize)]
struct CreateTemplateRequest {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    data: Option<Value>,
}

async fn create_template(
    State(shared): State<std::sync::Arc<Shared>>,
    Json(req): Json<CreateTemplateRequest>,
) -> Result<Json<Value>, ApiError> {
    let cfg = shared.cfg.clone();
    let name_raw = req.name.unwrap_or_default();
    let name: String = name_raw
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(80)
        .collect();
    if name.is_empty() {
        return Err(ApiError::bad_request("template name is required"));
    }
    let kind = template_kind(req.kind.as_deref())?;
    let data = req
        .data
        .filter(|v| v.is_object())
        .ok_or_else(|| ApiError::bad_request("template data must be a JSON object"))?;
    let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    let now = unix_ms();
    let existing_idx = store.templates.iter().position(|t| {
        t.kind == kind && t.name.eq_ignore_ascii_case(&name)
    });
    let template = if let Some(idx) = existing_idx {
        let tpl = &mut store.templates[idx];
        tpl.name = name;
        tpl.data = data;
        tpl.updated_at = now;
        tpl.clone()
    } else {
        let tpl = AgentTemplate {
            id: format!("tpl_{}", uuid::Uuid::new_v4().simple()),
            name,
            kind,
            data,
            created_at: now,
            updated_at: now,
        };
        store.templates.push(tpl.clone());
        tpl
    };
    store.save(&cfg.data_dir.join("state.json"));
    Ok(Json(json!({"ok": true, "template": template})))
}

async fn delete_template(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    let before = store.templates.len();
    store.templates.retain(|t| t.id != id);
    if store.templates.len() == before {
        return Err(ApiError::not_found(format!("template not found: {id}")));
    }
    store.save(&shared.cfg.data_dir.join("state.json"));
    Ok(Json(json!({"ok": true, "id": id})))
}

#[derive(Debug, Deserialize, Default)]
struct SkillDeleteQuery {
    #[serde(default)]
    id: Option<String>,
}

async fn delete_skill(
    State(shared): State<std::sync::Arc<Shared>>,
    Query(q): Query<SkillDeleteQuery>,
) -> Result<Json<Value>, ApiError> {
    let id = q.id.unwrap_or_default().trim().to_string();
    if id.is_empty() {
        return Err(ApiError::bad_request("query parameter 'id' is required"));
    }
    let skills = scan_skills(&shared.cfg.user_skills_dir);
    let found = skills
        .iter()
        .find(|s| s.id == id || s.name == id)
        .ok_or_else(|| {
            if scan_skills(&shared.cfg.skills_dir)
                .iter()
                .any(|s| s.id == id || s.name == id)
            {
                ApiError::bad_request(
                    "built-in skills are versioned and cannot be deleted; remove the override from the user skills directory instead",
                )
            } else {
                ApiError::not_found(format!("skill not found in user library: {id}"))
            }
        })?;
    let root = std::fs::canonicalize(&shared.cfg.user_skills_dir)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "user_skills_dir_error", e.to_string()))?;
    let target = std::fs::canonicalize(&found.path)
        .map_err(|e| ApiError::not_found(format!("skill directory not found: {e}")))?;
    if target == root || !target.starts_with(&root) {
        return Err(ApiError::bad_request("refusing to delete a skill outside the user library"));
    }
    std::fs::remove_dir_all(&target)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "skill_delete_failed", e.to_string()))?;
    Ok(Json(json!({"ok": true, "id": found.id})))
}

async fn skill_template() -> Result<Response, ApiError> {
    let bytes = build_template_zip()
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "template_error", e))?;
    let headers = [
        (header::CONTENT_TYPE, "application/zip".to_string()),
        (
            header::CONTENT_DISPOSITION,
            "attachment; filename=\"skill-template.zip\"".to_string(),
        ),
    ];
    Ok((headers, bytes).into_response())
}

#[derive(Debug, Deserialize, Default)]
struct UploadSkillQuery {
    #[serde(default)]
    save: Option<bool>,
}

async fn upload_skill(
    State(shared): State<std::sync::Arc<Shared>>,
    Query(q): Query<UploadSkillQuery>,
    mut multipart: Multipart,
) -> Result<Json<Value>, ApiError> {
    let _permit = try_admit(&shared)?;
    let mut filename: Option<String> = None;
    let mut data: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::bad_request(format!("invalid multipart upload: {e}")))?
    {
        let name = field.name().map(str::to_string);
        let is_file = name.as_deref() == Some("file")
            || (data.is_none() && field.file_name().is_some());
        if !is_file {
            continue;
        }
        let fname = field
            .file_name()
            .map(str::to_string)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "skill-upload.zip".to_string());
        let bytes = field
            .bytes()
            .await
            .map_err(|e| ApiError::bad_request(format!("failed to read uploaded archive: {e}")))?;
        if bytes.len() > 20 * 1024 * 1024 {
            return Err(ApiError::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "payload_too_large",
                "skill archive is larger than 20 MB",
            ));
        }
        filename = Some(fname);
        data = Some(bytes.to_vec());
        break;
    }
    let bytes = data.ok_or_else(|| {
        ApiError::bad_request("multipart field 'file' is required (a .zip, .tar, or .tar.gz archive)")
    })?;
    let filename = filename.unwrap_or_else(|| "skill-upload.zip".to_string());
    let save = q.save.unwrap_or(false);
    let uploaded = store_uploaded_skills(
        &shared.cfg.user_skills_dir,
        &shared.cfg.session_skills_dir,
        &bytes,
        &filename,
        save,
    )
    .map_err(ApiError::bad_request)?;
    Ok(Json(json!({
        "ok": true,
        "saved": save,
        "filename": filename,
        "skills": uploaded,
    })))
}

/// Resolve the requested skill selection against the shared skill library.
/// - `None` (omitted) means no skills are added by default.
/// - `Some([])` also disables skills for the agent.
/// - `Some(ids)` restricts the agent to exactly those skill ids/names.
fn resolve_skill_selection(
    cfg: &Config,
    selection: Option<Vec<String>>,
) -> Result<Vec<SkillInfo>, ApiError> {
    let mut available = scan_library_skills(cfg);
    for skill in scan_skills(&cfg.session_skills_dir) {
        if !available.iter().any(|s| s.id == skill.id) {
            available.push(skill);
        }
    }
    match selection {
        None => Ok(Vec::new()),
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
        args.push(cli_safe_arg(&skill.path));
    }
}

const AGENT_SYSTEM_PROMPT_FILE: &str = ".stormo-system-prompt.md";

fn cli_safe_arg(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).collect()
}

/// Pi reads `--append-system-prompt` arguments as file contents when the value
/// is an existing path. Store the prompt inside the per-agent runtime
/// directory (mounted read-only into Roost) instead of passing it on the
/// terminal command line: that preserves formatting and avoids control
/// characters or long prompts breaking Roost's shell encoding.
fn write_agent_system_prompt(
    agent_skills_dir: &PathBuf,
    agent_name: &str,
    system_prompt: &str,
) -> Result<Option<String>, String> {
    let dir = agent_runtime_dir(agent_skills_dir, agent_name);
    let path = dir.join(AGENT_SYSTEM_PROMPT_FILE);
    if system_prompt.trim().is_empty() {
        if path.exists() {
            let _ = std::fs::remove_file(&path);
        }
        return Ok(None);
    }
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("cannot create agent runtime dir '{}': {e}", dir.display()))?;
    std::fs::write(&path, system_prompt)
        .map_err(|e| format!("cannot write agent system prompt '{}': {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(Some(cli_safe_arg(&path.to_string_lossy())))
}

fn build_pi_args(
    title: &str,
    provider: &str,
    model: &str,
    model_options: &ModelOptions,
    system_prompt_path: Option<&str>,
    skills: &[SkillInfo],
    session_id: &str,
) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    if !title.is_empty() {
        args.push("--name".into());
        args.push(cli_safe_arg(title));
    }
    if !model.trim().is_empty() {
        if !provider.trim().is_empty() {
            args.push("--provider".into());
            args.push(cli_safe_arg(provider.trim()));
        }
        args.push("--model".into());
        args.push(cli_safe_arg(model.trim()));
    }
    if let Some(level) = model_options.thinking_level.as_deref() {
        if !level.trim().is_empty() {
            args.push("--thinking".into());
            args.push(cli_safe_arg(level.trim()));
        }
    }
    if let Some(path) = system_prompt_path {
        let path = cli_safe_arg(path);
        if !path.trim().is_empty() {
            args.push("--append-system-prompt".into());
            args.push(path);
        }
    }
    apply_skill_args(&mut args, skills);
    if !session_id.trim().is_empty() {
        args.push("--session-id".into());
        args.push(cli_safe_arg(session_id.trim()));
    }
    args
}

fn set_chat_restore_state(shared: &Shared, chat_id: &str, state: &str) {
    let agent_name = {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        let mut name = None;
        if let Some(meta) = store.chats.get_mut(chat_id) {
            meta.restore_state = Some(state.to_string());
            meta.resume_pending = false;
            meta.resume_reason = None;
            name = meta.agent_name.clone();
            store.save(&shared.cfg.data_dir.join("state.json"));
        }
        name
    };
    if let Some(name) = agent_name {
        let _ = set_restore_state(&shared.cfg.agent_skills_dir, &name, state);
    }
}

fn chat_crash_context(chat: &ChatView) -> Option<String> {
    if !chat.exit_unexpected {
        return None;
    }
    Some(format_crash_context(
        chat.exit_reason.as_deref(),
        chat.exit_output.as_deref(),
    ))
}

async fn roost_agent_crash_context(shared: &Arc<Shared>, pane_id: &str) -> Option<String> {
    let value = shared.roost.get_agent(pane_id).await.ok()?;
    let agent = value.get("agent")?;
    let unexpected = agent
        .get("exit_unexpected")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !unexpected {
        return None;
    }
    Some(format_crash_context(
        agent.get("exit_reason").and_then(Value::as_str),
        agent.get("exit_output").and_then(Value::as_str),
    ))
}

async fn wait_agent_ready_after_restart(
    shared: &Arc<Shared>,
    pane_id: &str,
) -> Result<(), ApiError> {
    let started = tokio::time::Instant::now();
    loop {
        let value = shared.roost.get_agent(pane_id).await?;
        let agent = value.get("agent").cloned().unwrap_or(Value::Null);
        let status = agent
            .get("agent_status")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let launch_pending = agent
            .get("launch_pending")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let interactive_ready = agent
            .get("interactive_ready")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let exited = agent
            .get("process_exited")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            || status == "exited";
        if exited {
            let reason = agent
                .get("exit_reason")
                .and_then(Value::as_str)
                .unwrap_or("agent process exited");
            return Err(ApiError::new(
                StatusCode::BAD_GATEWAY,
                "agent_restart_failed",
                format!("agent process exited again while restarting: {reason}"),
            ));
        }
        if interactive_ready
            && !launch_pending
            && !matches!(status.as_str(), "starting" | "unknown" | "")
        {
            return Ok(());
        }
        if started.elapsed() >= Duration::from_secs(20) {
            return Err(ApiError::new(
                StatusCode::GATEWAY_TIMEOUT,
                "agent_restart_timeout",
                format!(
                    "timed out waiting for restarted agent to become ready (status: {status})"
                ),
            ));
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
}

/// Relaunch a stopped agent in its existing pane and wait until the fresh Pi
/// process is interactive. Marks the restore state active first so `resume.sh`
/// cannot exit early and so the poller does not race an automatic resume.
async fn ensure_agent_restarted(shared: &Arc<Shared>, chat: &ChatView) -> Result<(), ApiError> {
    set_chat_restore_state(shared, &chat.id, "active");
    shared.roost.restart_agent(&chat.pane_id).await?;
    wait_agent_ready_after_restart(shared, &chat.pane_id).await
}

async fn resume_chat_impl(shared: &Arc<Shared>, chat: &ChatView) -> Result<Value, ApiError> {
    ensure_chat_not_limited(shared, &chat.id)?;
    if chat.status == "exited" {
        let context = chat_crash_context(chat);
        ensure_agent_restarted(shared, chat).await?;
        let prompt = continue_prompt(context.as_deref());
        let result = shared.roost.prompt_agent(&chat.pane_id, &prompt).await?;
        set_chat_restore_state(shared, &chat.id, "active");
        return Ok(result);
    }
    match shared.roost.prompt_agent(&chat.pane_id, "Continue").await {
        Ok(result) => {
            set_chat_restore_state(shared, &chat.id, "active");
            Ok(result)
        }
        Err(err) if err.code == "agent_not_running" => {
            // The cached view can briefly lag behind a fresh exit; recover the
            // same way as if the chat had already been observed as exited.
            let context = roost_agent_crash_context(shared, &chat.pane_id).await;
            ensure_agent_restarted(shared, chat).await?;
            let prompt = continue_prompt(context.as_deref());
            let result = shared.roost.prompt_agent(&chat.pane_id, &prompt).await?;
            set_chat_restore_state(shared, &chat.id, "active");
            Ok(result)
        }
        Err(err) => Err(ApiError::from(err)),
    }
}

/// Keep only tool-enabled skill ids that are still selected, preserving the
/// selected-skill order.
fn filter_skill_tools(selected_skill_ids: &[String], tool_ids: &[String]) -> Vec<String> {
    selected_skill_ids
        .iter()
        .filter(|id| {
            tool_ids
                .iter()
                .any(|raw| raw.trim().eq_ignore_ascii_case(id))
        })
        .cloned()
        .collect()
}

/// Resolve requested per-skill tool ids/names against selected skills.
fn resolve_skill_tools(selected: &[SkillInfo], tool_ids: &[String]) -> Vec<String> {
    selected
        .iter()
        .filter(|skill| {
            tool_ids.iter().any(|raw| {
                let raw = raw.trim();
                raw.eq_ignore_ascii_case(&skill.id) || raw.eq_ignore_ascii_case(&skill.name)
            })
        })
        .map(|skill| skill.id.clone())
        .collect()
}

/// Compute the per-skill tool allowlist for a creation request. `skill_tools`
/// takes precedence; the legacy boolean enables tools for all selected skills.
fn create_skill_tools(
    selected: &[SkillInfo],
    skill_tools: Option<&[String]>,
    allow_skill_tools: Option<bool>,
) -> Vec<String> {
    if let Some(list) = skill_tools {
        resolve_skill_tools(selected, list)
    } else if allow_skill_tools == Some(true) {
        selected.iter().map(|skill| skill.id.clone()).collect()
    } else {
        Vec::new()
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
    model_options: Option<ModelOptions>,
    #[serde(default)]
    system_prompt: Option<String>,
    #[serde(default)]
    skills: Option<Vec<String>>,
    #[serde(default)]
    skill_tools: Option<Vec<String>>,
    #[serde(default)]
    allow_skill_tools: Option<bool>,
    #[serde(default)]
    network: Option<NetworkPolicy>,
    #[serde(default)]
    network_policy: Option<String>,
    #[serde(default)]
    network_allow: Option<Vec<String>>,
    #[serde(default)]
    limits: Option<ExecutionLimits>,
}

async fn create_chat(
    State(shared): State<std::sync::Arc<Shared>>,
    Json(req): Json<CreateChatRequest>,
) -> Result<Json<Value>, ApiError> {
    let _permit = try_admit(&shared)?;
    let current_chats = shared
        .view
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .chats
        .len();
    if current_chats >= shared.cfg.max_chats {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "chat_limit_reached",
            format!(
                "maximum number of chats ({}) reached; delete a chat before creating another",
                shared.cfg.max_chats
            ),
        ));
    }
    let cfg = shared.cfg.clone();
    let defaults = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        effective_defaults(&cfg, &store)
    };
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
            "roost_unavailable",
            view.error.unwrap_or_else(|| "Roost is not connected".into()),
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
                    .unwrap_or(&defaults.network_policy),
            ),
            allow: req
                .network_allow
                .unwrap_or_else(|| defaults.network_allow.clone()),
        }
        .normalized()
    };
    let selected_skills = resolve_skill_selection(&cfg, req.skills.clone())?;
    let skill_ids: Vec<String> = selected_skills.iter().map(|s| s.id.clone()).collect();
    let skill_tools = create_skill_tools(
        &selected_skills,
        req.skill_tools.as_deref(),
        req.allow_skill_tools,
    );
    let allow_skill_tools = !skill_tools.is_empty();
    let limits = req.limits.unwrap_or_default().normalized();
    let mut prepared_skills = PreparedAgentSkills::prepare(
        &cfg.agent_skills_dir,
        &agent_name,
        &selected_skills,
        &skill_tools,
    )
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "skill_runtime_error", e))?;
    let token = uuid::Uuid::new_v4().simple().to_string();
    let roost_agent_token = uuid::Uuid::new_v4().simple().to_string();
    let proxy_url = cfg.proxy_url_for_token(&token);

    let provider_raw = req
        .provider
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| defaults.provider.clone());
    let model = req
        .model
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| defaults.model.clone());
    let requested_model_options = req
        .model_options
        .clone()
        .unwrap_or_else(|| defaults.model_options.clone());
    let resolved = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        providers::resolve_provider(&cfg, &store, &provider_raw, &model, &requested_model_options)
    };
    let provider = resolved.template_id.clone();
    let model = resolved.model.clone();
    let model_options = resolved.options.clone();

    let cwd_req = req.cwd.clone().unwrap_or_default().trim().to_string();
    let tab_label = title.clone();
    let existing_ws = req
        .workspace_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty() && *id != "__new__")
        .and_then(|id| view.workspaces.iter().find(|w| w.id == id).cloned());
    let app_root = workspace_root(&cfg).to_string_lossy().to_string();
    let existing_root = existing_ws.as_ref().map(|ws| {
        let stored_root = {
            let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
            store.workspace_roots.get(&ws.id).cloned()
        };
        let workspace_cwd = ws
            .cwd
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&defaults.cwd);
        effective_workspace_root(&cfg, stored_root.as_deref(), workspace_cwd, &app_root)
            .unwrap_or_else(|| sandbox::canonical_root(&cfg, workspace_cwd))
    });
    let sandbox_root = if let Some(root) = &existing_root {
        resolve_cwd_in_root(root, root, &app_root, false)?
    } else {
        app_root.clone()
    };
    let raw_cwd = if let Some(ws) = &existing_ws {
        if !cwd_req.is_empty() {
            cwd_req.clone()
        } else {
            ws.cwd
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| defaults.cwd.clone())
        }
    } else if !cwd_req.is_empty() {
        cwd_req.clone()
    } else {
        defaults.cwd.clone()
    };
    let raw_cwd = ensure_absolute_cwd(&raw_cwd, &defaults.cwd);
    let chat_cwd = validate_cwd_in_sandbox(&sandbox_root, &raw_cwd)?;
    let sandbox_root = if existing_ws.is_some() {
        sandbox_root
    } else {
        chat_cwd.clone()
    };
    let agent_sandbox = sandbox::prepare_agent(&cfg, &agent_name, &sandbox_root)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "sandbox_setup_error", e))?;

    let mut env_map = serde_json::Map::new();
    let mut set_env = |k: &str, v: &str| {
        env_map.insert(k.to_string(), Value::String(v.to_string()));
    };
    for (k, v) in &resolved.env {
        set_env(k, v);
    }
    for (key, value) in agent_sandbox.env_pairs(&agent_name) {
        set_env(key, &value);
    }
    set_env("PI_SKIP_VERSION_CHECK", "1");
    set_env("NODE_USE_ENV_PROXY", "1");
    for key in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "all_proxy"] {
        set_env(key, &proxy_url);
    }
    let no_proxy = "localhost,127.0.0.1,::1,model-relay,egress-proxy,app";
    for key in ["NO_PROXY", "no_proxy"] {
        set_env(key, no_proxy);
    }
    set_env("STORMO_SKILL_TOOLS_ALLOWED", if allow_skill_tools { "1" } else { "0" });
    set_env("STORMO_ROOST_AGENT_TOKEN", &roost_agent_token);
    let blocked_skill_dirs = prepared_skills.blocked_dirs();
    set_env("STORMO_BLOCKED_SKILL_DIRS", &blocked_skill_dirs.join(":"));
    write_agent_skill_policy(
        &cfg.agent_skills_dir,
        &agent_name,
        allow_skill_tools,
        &blocked_skill_dirs,
    )
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "skill_runtime_error", e))?;

    if !resolved.provider_key.trim().is_empty() {
        set_env("PI_PROVIDER", resolved.provider_key.trim());
    }
    if !model.trim().is_empty() {
        set_env("PI_MODEL", model.trim());
    }

    let safe_title: String = title.chars().filter(|c| !c.is_control()).take(80).collect();
    let system_prompt = req
        .system_prompt
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|prompt| {
            // Keep the typed shell command comfortably below terminal line limits.
            let prompt: String = prompt
                .chars()
                .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
                .take(2000)
                .collect();
            prompt
        })
        .unwrap_or_default();
    let session_id = uuid::Uuid::new_v4().to_string();
    let resume_script = agent_resume_script_path(&cfg.agent_skills_dir, &agent_name);
    set_env("STORMO_RESUME_SCRIPT", &resume_script.to_string_lossy());
    let system_prompt_path = write_agent_system_prompt(
        &cfg.agent_skills_dir,
        &agent_name,
        &system_prompt,
    )
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "system_prompt_error", e))?;
    let env_json = Value::Object(env_map);
    let args = build_pi_args(
        &safe_title,
        &resolved.provider_key,
        &model,
        &model_options,
        system_prompt_path.as_deref(),
        prepared_skills.skills(),
        &session_id,
    );

    write_resume_script(
        &cfg.agent_skills_dir,
        &agent_name,
        &chat_cwd,
        &env_json,
        &args,
    )
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "resume_script_error", e))?;

    let (pane_id, workspace_id, tab_id, created_new_workspace) = if let Some(ws) = existing_ws {
        let result = shared
            .roost
            .create_tab(&ws.id, &chat_cwd, &tab_label, env_json, &roost_agent_token)
            .await?;
        let pane_id = extract_string(&result, &["root_pane", "pane_id"])
            .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "roost_bad_response", "tab.create returned no pane id"))?;
        let tab_id = extract_string(&result, &["tab", "tab_id"])
            .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "roost_bad_response", "tab.create returned no tab id"))?;
        (pane_id, ws.id, tab_id, false)
    } else {
        let workspace_label = req
            .workspace_label
            .clone()
            .map(|s| s.trim().chars().filter(|c| !c.is_control()).take(80).collect::<String>())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                PathBuf::from(&chat_cwd)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| title.clone())
            });
        let result = shared
            .roost
            .create_workspace(&chat_cwd, &workspace_label, env_json, &roost_agent_token)
            .await?;
        let pane_id = extract_string(&result, &["root_pane", "pane_id"])
            .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "roost_bad_response", "workspace.create returned no pane id"))?;
        let workspace_id = extract_string(&result, &["workspace", "workspace_id"])
            .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "roost_bad_response", "workspace.create returned no workspace id"))?;
        let tab_id = extract_string(&result, &["tab", "tab_id"])
            .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "roost_bad_response", "workspace.create returned no tab id"))?;
        // Rename the auto-created tab to the chat title.
        let _ = shared.roost.rename_tab(&tab_id, &tab_label).await;
        (pane_id, workspace_id, tab_id, true)
    };

    {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        // Always record the root for a newly created workspace. Roost may
        // reuse workspace ids (for example `w1` after a server restart), so a
        // stale entry from a previous workspace must not win.
        store
            .workspace_roots
            .insert(workspace_id.clone(), sandbox_root.clone());
        store.chats.insert(
            pane_id.clone(),
            ChatMeta {
                title: Some(title.clone()),
                agent_name: Some(agent_name.clone()),
                network: network.clone(),
                created_at: unix_ms(),
                token,
                roost_agent_token: Some(roost_agent_token.clone()),
                team_member_token: None,
                team_id: None,
                team_role: None,
                skills: skill_ids.clone(),
                skill_tools: skill_tools.clone(),
                allow_skill_tools,
                provider: if provider.trim().is_empty() { None } else { Some(provider.trim().to_string()) },
                model: if model.trim().is_empty() { None } else { Some(model.trim().to_string()) },
                model_options: model_options.clone(),
                cwd: Some(chat_cwd.clone()),
                system_prompt: if system_prompt.trim().is_empty() { None } else { Some(system_prompt.clone()) },
                attachment_groups: Vec::new(),
                restore_state: Some("active".into()),
                resume_pending: false,
                resume_reason: None,
                limits: limits.clone(),
                execution_ms: 0,
                active_since: None,
                limit_hit: None,
                spawned_by: None,
            },
        );
        persist_store(&shared, &store);
    }

    match shared
        .roost
        .start_agent(&agent_name, "pi", &pane_id, args)
        .await
    {
        Ok(_) => {
            prepared_skills.disarm();
            Ok(Json(json!({
                "ok": true,
                "chat_id": pane_id,
                "workspace_id": workspace_id,
                "tab_id": tab_id,
                "agent_name": agent_name,
                "title": title,
                "created_workspace": created_new_workspace,
                "network": network,
                "skills": skill_ids,
                "skill_tools": skill_tools,
                "allow_skill_tools": allow_skill_tools,
                "limits": limits,
            })))
        }
        Err(err) => {
            let _ = shared.roost.close_tab(&tab_id).await;
            sandbox::remove_agent_state(&cfg, &agent_name);
            let _ = std::fs::remove_dir_all(sandbox::upload_dir(&cfg, &agent_name));
            let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
            store.chats.remove(&pane_id);
            persist_store(&shared, &store);
            Err(ApiError::from(err))
        }
    }
}

#[derive(Debug, Deserialize, Default)]
struct PlanTeamRequest {
    #[serde(default)]
    task: Option<String>,
    #[serde(default)]
    max_agents: Option<u32>,
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    model_options: Option<ModelOptions>,
    #[serde(default)]
    network: Option<NetworkPolicy>,
}

fn balanced_json_end(s: &str) -> Option<usize> {
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    for (idx, ch) in s.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(idx + ch.len_utf8());
                }
            }
            _ => {}
        }
    }
    None
}

fn extract_json_object(raw: &str) -> Option<Value> {
    let trimmed = raw.trim();
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        if value.is_object() {
            return Some(value);
        }
    }
    let mut search = trimmed;
    while let Some(start) = search.find('{') {
        let candidate = &search[start..];
        if let Some(end) = balanced_json_end(candidate) {
            if let Ok(value) = serde_json::from_str::<Value>(&candidate[..end]) {
                if value.is_object() {
                    return Some(value);
                }
            }
        }
        search = &candidate[1..];
    }
    None
}

fn plan_skill_ids(value: Option<&Value>, catalog: &[SkillInfo]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let Some(items) = value.and_then(Value::as_array) else {
        return out;
    };
    for item in items {
        let raw = item
            .as_str()
            .or_else(|| item.get("id").and_then(Value::as_str))
            .or_else(|| item.get("name").and_then(Value::as_str))
            .unwrap_or("")
            .trim();
        if raw.is_empty() {
            continue;
        }
        let found = catalog.iter().find(|skill| {
            skill.id.eq_ignore_ascii_case(raw) || skill.name.eq_ignore_ascii_case(raw)
        });
        if let Some(skill) = found {
            if !out.contains(&skill.id) {
                out.push(skill.id.clone());
            }
        }
    }
    out
}

fn plan_network(value: Option<&Value>, fallback: &NetworkPolicy) -> NetworkPolicy {
    let Some(obj) = value.and_then(Value::as_object) else {
        return fallback.clone().normalized();
    };
    let mode = obj
        .get("mode")
        .or_else(|| obj.get("policy"))
        .and_then(Value::as_str)
        .map(normalize_policy_mode)
        .unwrap_or_else(|| fallback.mode.clone());
    let allow_raw = obj
        .get("allow")
        .or_else(|| obj.get("hosts"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut allow: Vec<String> = Vec::new();
    for item in allow_raw.iter().take(40) {
        if let Some(raw) = item.as_str() {
            let entry = normalize_allow_entry(raw);
            if !entry.is_empty() && !allow.contains(&entry) {
                allow.push(entry);
            }
        }
    }
    let mut net = NetworkPolicy { mode, allow }.normalized();
    if net.mode == "none" {
        net.allow.clear();
    }
    net
}

fn plan_agent_is_master(value: &Value) -> bool {
    let flag = value
        .get("is_master")
        .or_else(|| value.get("master"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if flag {
        return true;
    }
    value
        .get("role")
        .or_else(|| value.get("team_role"))
        .and_then(Value::as_str)
        .map(|r| matches!(r.trim().to_ascii_lowercase().as_str(), "master" | "main" | "lead"))
        .unwrap_or(false)
}

const TEAM_PLANNER_SYSTEM_PROMPT: &str = r#"You design multi-agent coding teams for Stormo, a web UI that runs Pi coding agents in shared workspaces.

Return ONLY one JSON object, with no markdown fences and no commentary. Use exactly this shape:
{
  "name": "short team / session name",
  "summary": "one or two sentences explaining the team design",
  "network": {"mode": "allowlist", "allow": ["host.example.com"]},
  "skills": ["skill-id"],
  "skill_tools": ["skill-id"],
  "agents": [
    {
      "title": "short human title (max 80 chars)",
      "agent_name": "lowercase-slug (max 32 chars)",
      "is_master": true,
      "system_prompt": "concrete role, ownership boundaries, and how to coordinate"
    }
  ]
}

Rules:
- Create at least 2 and at most the requested maximum number of agents. Prefer the smallest useful team; do not pad with unnecessary agents.
- Exactly one agent must have "is_master": true. The master coordinates, delegates via team_message, reviews results, and owns final delivery.
- Every agent needs a distinct title and distinct lowercase slug. Give each a focused, concrete system_prompt (what files/work they own, what to report, and boundaries).
- Permissions must follow least privilege. "network.mode" is "none", "allowlist", or "unrestricted". Prefer "none" unless the task needs the internet; use "allowlist" with only the needed hostnames when possible. Never use "unrestricted" unless clearly required.
- "skills" must contain only ids from the provided Available skills list (or be empty). Do not invent skill ids.
- "skill_tools" must be a subset of the selected "skills" ids and lists only the skills whose bundled binaries/scripts must execute for this task. Leave it [] unless a selected skill clearly requires running its bundled tools; skills not listed are read-only. Never invent skill ids or include unselected skills.
- Keep system_prompt instructions aligned with the chosen permissions (for example, tell agents not to rely on internet access when network mode is "none")."#;

async fn plan_team(
    State(shared): State<std::sync::Arc<Shared>>,
    Json(req): Json<PlanTeamRequest>,
) -> Result<Json<Value>, ApiError> {
    let _permit = try_admit(&shared)?;
    let task = sanitize_team_text(req.task.as_deref().unwrap_or(""), 4000, true);
    if task.trim().is_empty() {
        return Err(ApiError::bad_request("describe the task to plan a team"));
    }
    let max_agents = req.max_agents.unwrap_or(4).clamp(2, 16) as usize;
    let cfg = shared.cfg.clone();
    let defaults = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        effective_defaults(&cfg, &store)
    };
    let provider = req
        .provider
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| defaults.provider.clone());
    let model = req
        .model
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| defaults.model.clone());
    if model.trim().is_empty() {
        return Err(ApiError::bad_request(
            "no LLM model configured for team planning (set a model in Settings or LLM_MODEL)",
        ));
    }
    let requested_model_options = req
        .model_options
        .clone()
        .unwrap_or_else(|| defaults.model_options.clone());
    let (resolved, planner_endpoint) = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        let resolved = providers::resolve_provider(
            &cfg,
            &store,
            &provider,
            &model,
            &requested_model_options,
        );
        let endpoint =
            providers::planner_endpoint(&cfg, &store, &provider).map_err(ApiError::bad_request)?;
        (resolved, endpoint)
    };
    let provider = resolved.template_id.clone();
    let model = resolved.model.clone();
    let model_options = resolved.options.clone();
    let fallback_network = if let Some(net) = req.network.clone() {
        net.normalized()
    } else {
        NetworkPolicy {
            mode: defaults.network_policy.clone(),
            allow: defaults.network_allow.clone(),
        }
        .normalized()
    };

    let mut catalog = scan_library_skills(&cfg);
    for skill in scan_skills(&cfg.session_skills_dir) {
        if !catalog.iter().any(|s| s.id == skill.id) {
            catalog.push(skill);
        }
    }
    let catalog_text = if catalog.is_empty() {
        "(none)".to_string()
    } else {
        catalog
            .iter()
            .map(|skill| {
                let desc: String = skill.description.chars().take(180).collect();
                format!("- id: {} | name: {} | {}", skill.id, skill.name, desc)
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let task_excerpt: String = task.chars().take(1200).collect();
    let user_prompt = format!(
        "Design a team for this task:\n\n{}\n\nMaximum number of agents: {}\nDefault internet policy: {} (allow: {}). Prefer least privilege.\n\nAvailable skills (use only these ids, or []):\n{}\n\nReturn the JSON object now.",
        task_excerpt,
        max_agents,
        fallback_network.mode,
        if fallback_network.allow.is_empty() {
            "none".to_string()
        } else {
            fallback_network.allow.join(", ")
        },
        catalog_text
    );

    let raw = crate::llm::chat_completion(
        &cfg,
        &planner_endpoint.0,
        &planner_endpoint.1,
        &provider,
        &model,
        &model_options,
        TEAM_PLANNER_SYSTEM_PROMPT,
        &user_prompt,
    )
    .await
    .map_err(|err| ApiError::new(StatusCode::BAD_GATEWAY, "team_plan_failed", err))?;
    let proposal = extract_json_object(&raw).ok_or_else(|| {
        ApiError::new(
            StatusCode::BAD_GATEWAY,
            "team_plan_invalid",
            "team planner did not return a valid JSON object",
        )
    })?;

    let team_name = {
        let raw_name = proposal
            .get("name")
            .or_else(|| proposal.get("title"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let cleaned = sanitize_team_text(raw_name, 80, false);
        if !cleaned.is_empty() {
            cleaned
        } else {
            let snippet: String = task
                .lines()
                .next()
                .unwrap_or("Agent team")
                .trim()
                .chars()
                .take(60)
                .collect();
            if snippet.is_empty() {
                "Agent team".to_string()
            } else {
                format!("Team: {snippet}")
            }
        }
    };
    let network = plan_network(proposal.get("network"), &fallback_network);
    let skill_ids = plan_skill_ids(proposal.get("skills"), &catalog);
    let skill_tools = if proposal.get("skill_tools").is_some() {
        let parsed = plan_skill_ids(proposal.get("skill_tools"), &catalog);
        filter_skill_tools(&skill_ids, &parsed)
    } else if proposal.get("allow_skill_tools").and_then(Value::as_bool) == Some(true) {
        skill_ids.clone()
    } else {
        Vec::new()
    };
    let allow_skill_tools = !skill_tools.is_empty();
    let summary = sanitize_team_text(
        proposal.get("summary").and_then(Value::as_str).unwrap_or(""),
        600,
        false,
    );

    let raw_agents: Vec<Value> = proposal
        .get("agents")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(Value::is_object)
        .take(max_agents)
        .collect();
    if raw_agents.is_empty() {
        return Err(ApiError::new(
            StatusCode::BAD_GATEWAY,
            "team_plan_invalid",
            "team planner returned no agents",
        ));
    }
    let master_idx = raw_agents
        .iter()
        .position(plan_agent_is_master)
        .unwrap_or(0);
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    let mut reserved_names: HashSet<String> = view
        .chats
        .iter()
        .filter_map(|c| c.agent_name.clone())
        .collect();
    let mut agents: Vec<Value> = Vec::new();
    for (idx, agent) in raw_agents.iter().enumerate() {
        let title_raw = agent
            .get("title")
            .or_else(|| agent.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let mut title = sanitize_team_text(title_raw, 80, false);
        if title.is_empty() {
            title = format!("Agent {}", idx + 1);
        }
        let name_raw = agent
            .get("agent_name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(title.as_str());
        let agent_name = make_unique_agent_name(name_raw, &reserved_names);
        reserved_names.insert(agent_name.clone());
        let is_master = idx == master_idx;
        let prompt_raw = agent
            .get("system_prompt")
            .or_else(|| agent.get("prompt"))
            .or_else(|| agent.get("instructions"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let mut system_prompt = sanitize_team_text(prompt_raw, 2000, true);
        if system_prompt.is_empty() {
            system_prompt = if is_master {
                "You are the master/main agent. Break the user request into tasks, delegate to teammates using team_message, review their results, and deliver the final answer.".to_string()
            } else {
                "You are a team member. Focus on the tasks assigned to your role, report concrete results and blockers to the master using team_message, and ask when priorities are unclear.".to_string()
            };
        }
        agents.push(json!({
            "title": title,
            "agent_name": agent_name,
            "is_master": is_master,
            "role": if is_master { "master" } else { "member" },
            "system_prompt": system_prompt,
        }));
    }
    if agents.len() < 2 {
        let title = "Helper".to_string();
        let agent_name = make_unique_agent_name("helper", &reserved_names);
        reserved_names.insert(agent_name.clone());
        agents.push(json!({
            "title": title,
            "agent_name": agent_name,
            "is_master": false,
            "role": "member",
            "system_prompt": "You are a team member. Focus on the tasks assigned to your role, report concrete results and blockers to the master using team_message, and ask when priorities are unclear.",
        }));
    }

    let summary = if summary.is_empty() {
        format!("Planned {} agent(s) for this task.", agents.len())
    } else {
        summary
    };
    Ok(Json(json!({
        "ok": true,
        "provider": provider,
        "model": model,
        "model_options": model_options,
        "max_agents": max_agents,
        "proposal": {
            "name": team_name,
            "summary": summary,
            "network": network,
            "skills": skill_ids,
            "skill_tools": skill_tools,
            "allow_skill_tools": allow_skill_tools,
            "agents": agents,
        }
    })))
}

#[derive(Debug, Clone, Deserialize, Default)]
struct TeamAgentRequest {
    #[serde(default)]
    chat_id: Option<String>,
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
    model_options: Option<ModelOptions>,
    #[serde(default)]
    skills: Option<Vec<String>>,
    #[serde(default)]
    skill_tools: Option<Vec<String>>,
    #[serde(default)]
    allow_skill_tools: Option<bool>,
}

fn is_management_skill_id(id: &str) -> bool {
    id == TEAM_MANAGEMENT_SKILL_ID || id.rsplit('/').next() == Some(TEAM_MANAGEMENT_SKILL_ID)
}

fn ensure_management_skill(cfg: &Config, skills: &mut Vec<SkillInfo>) -> Result<(), ApiError> {
    if skills
        .iter()
        .any(|s| is_management_skill_id(&s.id) || s.name == TEAM_MANAGEMENT_SKILL_ID)
    {
        return Ok(());
    }
    let resolved = resolve_skill_selection(cfg, Some(vec![TEAM_MANAGEMENT_SKILL_ID.to_string()]))?;
    for skill in resolved {
        if !skills.iter().any(|s| s.id == skill.id) {
            skills.push(skill);
        }
    }
    Ok(())
}

fn team_management_enabled(team: &TeamMeta, master_skills: &[String]) -> bool {
    team.max_spawned_agents > 0
        && master_skills.iter().any(|id| is_management_skill_id(id))
}

fn team_spawned_count(store: &Store, team_id: &str) -> usize {
    store
        .chats
        .values()
        .filter(|m| {
            m.team_id.as_deref() == Some(team_id) && m.spawned_by.is_some()
        })
        .count()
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
    prompt: Option<String>,
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    model_options: Option<ModelOptions>,
    #[serde(default)]
    network: Option<NetworkPolicy>,
    #[serde(default)]
    network_policy: Option<String>,
    #[serde(default)]
    network_allow: Option<Vec<String>>,
    #[serde(default)]
    skills: Option<Vec<String>>,
    #[serde(default)]
    skill_tools: Option<Vec<String>>,
    #[serde(default)]
    allow_skill_tools: Option<bool>,
    #[serde(default)]
    limits: Option<ExecutionLimits>,
    #[serde(default)]
    max_spawned_agents: Option<u32>,
    #[serde(default)]
    agents: Vec<TeamAgentRequest>,
}

#[derive(Debug, Clone)]
struct PlannedTeamAgent {
    title: String,
    agent_name: String,
    role: String,
    provider: String,
    provider_key: String,
    model: String,
    model_options: ModelOptions,
    env: BTreeMap<String, String>,
    system_prompt: String,
    skills: Vec<SkillInfo>,
    skill_tools: Vec<String>,
    allow_skill_tools: bool,
    token: String,
    team_member_token: String,
    roost_agent_token: String,
    network: NetworkPolicy,
    session_id: String,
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
        "## Stormo team\nYou are \"{title}\" (agent name: {me}) on the team \"{team_name}\".\nRole: {role}. The main/master agent is \"{master_name}\".\n\nTeam members:\n{roster}\n\nCoordination:\n- Use the `team_message` tool to message a teammate by agent name, use to=\"master\" for the main agent, or to=\"*\" to broadcast.\n- Use `team_roster` to list the current members, roles, statuses, and any agent-management budget (members can be added or removed while the team runs).\n- Only the master/leader can use `team_spawn_agent` / `team_manage_agent`, and only when the team-management skill is enabled with a configured spawn limit. The leader may manage only agents it spawned.\n- Messages from teammates arrive in your conversation as user messages beginning with \"[Team message from ...]\".\n- If the team tools are unavailable, POST JSON {{\"from\":\"{me}\",\"to\":\"<agent-name|master|*>\",\"text\":\"...\"}} to $STORMO_APP_URL/api/team/message with header \"X-Team-Token: $STORMO_TEAM_TOKEN\".\n- Keep messages concise and actionable. Do not impersonate other agents.\n\n{role_line}"
    )
}

fn build_team_agent_env(
    cfg: &Config,
    agent: &PlannedTeamAgent,
    agent_sandbox: &AgentSandbox,
    team_id: &str,
    master_name: &str,
    context: &str,
    blocked_skill_dirs: &[String],
) -> Value {
    let proxy_url = cfg.proxy_url_for_token(&agent.token);
    let mut env_map = serde_json::Map::new();
    let mut set_env = |k: &str, v: &str| {
        env_map.insert(k.to_string(), Value::String(v.to_string()));
    };
    for (k, v) in &agent.env {
        set_env(k, v);
    }
    for (key, value) in agent_sandbox.env_pairs(&agent.agent_name) {
        set_env(key, &value);
    }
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
    if !agent.provider_key.trim().is_empty() {
        set_env("PI_PROVIDER", agent.provider_key.trim());
    }
    if !agent.model.trim().is_empty() {
        set_env("PI_MODEL", agent.model.trim());
    }
    set_env("STORMO_APP_URL", "http://app:3000");
    set_env("STORMO_TEAM_ID", team_id);
    set_env("STORMO_TEAM_TOKEN", &agent.team_member_token);
    set_env("STORMO_ROOST_AGENT_TOKEN", &agent.roost_agent_token);
    set_env("STORMO_AGENT_NAME", &agent.agent_name);
    set_env("STORMO_MASTER_AGENT", master_name);
    set_env("STORMO_TEAM_CONTEXT", context);
    set_env(
        "STORMO_SKILL_TOOLS_ALLOWED",
        if agent.allow_skill_tools { "1" } else { "0" },
    );
    set_env("STORMO_BLOCKED_SKILL_DIRS", &blocked_skill_dirs.join(":"));
    let resume_script = agent_resume_script_path(&cfg.agent_skills_dir, &agent.agent_name);
    set_env("STORMO_RESUME_SCRIPT", &resume_script.to_string_lossy());
    Value::Object(env_map)
}

fn collect_team_tabs(result: &Value, what: &str) -> Result<(String, String), ApiError> {
    let pane_id = extract_string(result, &["root_pane", "pane_id"])
        .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "roost_bad_response", format!("{what} returned no pane id")))?;
    let tab_id = extract_string(result, &["tab", "tab_id"])
        .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "roost_bad_response", format!("{what} returned no tab id")))?;
    Ok((pane_id, tab_id))
}

#[derive(Debug, Deserialize, Default)]
struct TeamsQuery {
    #[serde(default)]
    workspace_id: Option<String>,
    #[serde(default)]
    q: Option<String>,
}

async fn list_teams(
    State(shared): State<std::sync::Arc<Shared>>,
    Query(query): Query<TeamsQuery>,
) -> Json<Value> {
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    let q = query.q.unwrap_or_default().trim().to_ascii_lowercase();
    let (teams_snapshot, spawned_by_by_chat): (
        Vec<TeamMeta>,
        std::collections::HashMap<String, Option<String>>,
    ) = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        (
            store.teams.values().cloned().collect(),
            store
                .chats
                .iter()
                .map(|(id, meta)| (id.clone(), meta.spawned_by.clone()))
                .collect(),
        )
    };
    let mut teams: Vec<Value> = Vec::new();
    for team in teams_snapshot {
        if let Some(ws) = query.workspace_id.as_deref() {
            if team.workspace_id != ws {
                continue;
            }
        }
        let members = team_members(&shared, &team.id);
        let master = members
            .iter()
            .find(|m| m.role == "master")
            .map(|m| m.agent_name.clone());
        let agents: Vec<Value> = members
            .iter()
            .map(|m| {
                let chat = m
                    .live_pane_id
                    .as_deref()
                    .and_then(|pane_id| view.find_chat(pane_id));
                let spawned_by = spawned_by_by_chat
                    .get(&m.pane_id)
                    .cloned()
                    .flatten();
                json!({
                    "chat_id": m.pane_id,
                    "pane_id": m.pane_id,
                    "agent_name": m.agent_name,
                    "title": m.title,
                    "role": m.role,
                    "is_master": m.role == "master",
                    "spawned_by": spawned_by,
                    "status": chat.map(|c| c.status.clone()).unwrap_or_else(|| "unknown".into()),
                    "status_label": chat.map(|c| c.status_label.clone()).unwrap_or_else(|| "Unknown".into()),
                })
            })
            .collect();
        if !q.is_empty() {
            let haystack = format!(
                "{} {} {}",
                team.id,
                team.name,
                members
                    .iter()
                    .map(|m| format!("{} {}", m.agent_name, m.title))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
            .to_ascii_lowercase();
            if !q.split_whitespace().all(|token| haystack.contains(token)) {
                continue;
            }
        }
        teams.push(json!({
            "id": team.id,
            "name": team.name,
            "workspace_id": team.workspace_id,
            "created_at": team.created_at,
            "limits": team.limits.clone().normalized(),
            "max_spawned_agents": team.max_spawned_agents,
            "master_agent": master,
            "agents": agents,
        }));
    }
    teams.sort_by(|a, b| {
        b.get("created_at")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            .cmp(&a.get("created_at").and_then(Value::as_u64).unwrap_or(0))
    });
    Json(json!({"teams": teams}))
}

async fn create_team(
    State(shared): State<std::sync::Arc<Shared>>,
    Json(req): Json<CreateTeamRequest>,
) -> Result<Json<Value>, ApiError> {
    let _permit = try_admit(&shared)?;
    let current_teams = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        store.teams.len()
    };
    if current_teams >= shared.cfg.max_teams {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "team_limit_reached",
            format!(
                "maximum number of teams ({}) reached; delete a team before creating another",
                shared.cfg.max_teams
            ),
        ));
    }
    let cfg = shared.cfg.clone();
    let defaults = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        effective_defaults(&cfg, &store)
    };
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    if !view.connected {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "roost_unavailable",
            view.error.unwrap_or_else(|| "Roost is not connected".into()),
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
    let limits = req.limits.clone().unwrap_or_default().normalized();
    let max_spawned_agents = req.max_spawned_agents.unwrap_or(0);
    if max_spawned_agents as usize > MAX_TEAM_MEMBERS {
        return Err(ApiError::bad_request(format!(
            "max_spawned_agents cannot exceed {MAX_TEAM_MEMBERS}"
        )));
    }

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
    let team_prompt = req
        .prompt
        .as_deref()
        .map(|p| sanitize_team_text(p, 4000, true))
        .filter(|p| !p.is_empty());
    let network = if let Some(net) = req.network.clone() {
        net.normalized()
    } else {
        NetworkPolicy {
            mode: normalize_policy_mode(
                req.network_policy
                    .as_deref()
                    .unwrap_or(&defaults.network_policy),
            ),
            allow: req
                .network_allow
                .clone()
                .unwrap_or_else(|| defaults.network_allow.clone()),
        }
        .normalized()
    };
    let default_provider = req
        .provider
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| defaults.provider.clone());
    let default_model = req
        .model
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| defaults.model.clone());
    let team_model_options = req
        .model_options
        .clone()
        .unwrap_or_else(|| defaults.model_options.clone())
        .normalized();

    let team_skill_ids: Vec<String> = match req.skills.clone() {
        Some(selection) => {
            let mut resolved = resolve_skill_selection(&cfg, Some(selection))?;
            if max_spawned_agents > 0 {
                ensure_management_skill(&cfg, &mut resolved)?;
            }
            resolved.iter().map(|s| s.id.clone()).collect()
        }
        None if max_spawned_agents > 0 => {
            let mut resolved = Vec::new();
            ensure_management_skill(&cfg, &mut resolved)?;
            resolved.iter().map(|s| s.id.clone()).collect()
        }
        None => Vec::new(),
    };
    let team_skill_tools = if let Some(list) = req.skill_tools.as_deref() {
        filter_skill_tools(&team_skill_ids, list)
    } else if req.allow_skill_tools == Some(true) {
        team_skill_ids.clone()
    } else {
        Vec::new()
    };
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
        let requested_options = a
            .model_options
            .clone()
            .unwrap_or_else(|| team_model_options.clone());
        let resolved = {
            let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
            providers::resolve_provider(&cfg, &store, &provider, &model, &requested_options)
        };
        let system_prompt = a
            .system_prompt
            .as_deref()
            .map(|p| sanitize_team_text(p, 2000, true))
            .unwrap_or_default();
        let selection = a.skills.clone().or_else(|| req.skills.clone());
        let mut skills = resolve_skill_selection(&cfg, selection)?;
        if idx == master_idx && max_spawned_agents > 0 {
            ensure_management_skill(&cfg, &mut skills)?;
        }
        let skill_tools = if let Some(list) = a.skill_tools.as_deref() {
            resolve_skill_tools(&skills, list)
        } else if let Some(flag) = a.allow_skill_tools {
            if flag {
                skills.iter().map(|s| s.id.clone()).collect()
            } else {
                Vec::new()
            }
        } else if let Some(list) = req.skill_tools.as_deref() {
            resolve_skill_tools(&skills, list)
        } else if req.allow_skill_tools == Some(true) {
            skills.iter().map(|s| s.id.clone()).collect()
        } else {
            Vec::new()
        };
        let allow_skill_tools = !skill_tools.is_empty();
        planned.push(PlannedTeamAgent {
            title,
            agent_name,
            role: if idx == master_idx { "master".into() } else { "member".into() },
            provider: resolved.template_id,
            provider_key: resolved.provider_key,
            model: resolved.model,
            model_options: resolved.options,
            env: resolved.env,
            system_prompt,
            skills,
            skill_tools,
            allow_skill_tools,
            token: uuid::Uuid::new_v4().simple().to_string(),
            team_member_token: uuid::Uuid::new_v4().simple().to_string(),
            roost_agent_token: uuid::Uuid::new_v4().simple().to_string(),
            network: network.clone(),
            session_id: uuid::Uuid::new_v4().to_string(),
        });
    }
    let mut prepared_agents: Vec<PreparedAgentSkills> = Vec::new();
    for agent in &planned {
        let prepared = PreparedAgentSkills::prepare(
            &cfg.agent_skills_dir,
            &agent.agent_name,
            &agent.skills,
            &agent.skill_tools,
        )
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "skill_runtime_error", e))?;
        prepared_agents.push(prepared);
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
    let app_root = workspace_root(&cfg).to_string_lossy().to_string();
    let existing_root = existing_ws.as_ref().map(|ws| {
        let stored_root = {
            let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
            store.workspace_roots.get(&ws.id).cloned()
        };
        let workspace_cwd = ws
            .cwd
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&defaults.cwd);
        effective_workspace_root(&cfg, stored_root.as_deref(), workspace_cwd, &app_root)
            .unwrap_or_else(|| sandbox::canonical_root(&cfg, workspace_cwd))
    });
    let sandbox_root = if let Some(root) = &existing_root {
        resolve_cwd_in_root(root, root, &app_root, false)?
    } else {
        app_root.clone()
    };
    let raw_cwd = if !cwd_req.is_empty() {
        cwd_req.clone()
    } else if let Some(ws) = &existing_ws {
        ws.cwd
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| defaults.cwd.clone())
    } else {
        defaults.cwd.clone()
    };
    let raw_cwd = ensure_absolute_cwd(&raw_cwd, &defaults.cwd);
    let cwd = validate_cwd_in_sandbox(&sandbox_root, &raw_cwd)?;
    let sandbox_root = if existing_ws.is_some() {
        sandbox_root
    } else {
        cwd.clone()
    };
    let workspace_label = req
        .workspace_label
        .clone()
        .map(|s| sanitize_team_text(&s, 80, false))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| team_name.clone());

    let mut sandboxes: Vec<AgentSandbox> = Vec::new();
    for idx in 0..planned.len() {
        let sb = sandbox::prepare_agent(&cfg, &planned[idx].agent_name, &sandbox_root)
            .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "sandbox_setup_error", e))?;
        sandboxes.push(sb);
    }

    let agent_envs: Vec<Value> = (0..planned.len())
        .map(|idx| {
            let agent = &planned[idx];
            let ctx = build_team_context(
                &team_name,
                &agent.agent_name,
                &agent.title,
                &agent.role,
                &master_name,
                &roster,
            );
            let blocked = prepared_agents[idx].blocked_dirs();
            build_team_agent_env(
                &cfg,
                agent,
                &sandboxes[idx],
                &team_id,
                &master_name,
                &ctx,
                &blocked,
            )
        })
        .collect();

    for idx in 0..planned.len() {
        let agent = &planned[idx];
        let blocked = prepared_agents[idx].blocked_dirs();
        write_agent_skill_policy(
            &cfg.agent_skills_dir,
            &agent.agent_name,
            agent.allow_skill_tools,
            &blocked,
        )
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "skill_runtime_error", e))?;
    }
    let agent_args: Vec<Vec<String>> = planned
        .iter()
        .map(|agent| -> Result<Vec<String>, String> {
            let system_prompt_path = write_agent_system_prompt(
                &cfg.agent_skills_dir,
                &agent.agent_name,
                &agent.system_prompt,
            )?;
            Ok(build_pi_args(
                &agent.title,
                &agent.provider_key,
                &agent.model,
                &agent.model_options,
                system_prompt_path.as_deref(),
                agent.skills.as_slice(),
                &agent.session_id,
            ))
        })
        .collect::<Result<Vec<_>, String>>()
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "system_prompt_error", e))?;
    for idx in 0..planned.len() {
        write_resume_script(
            &cfg.agent_skills_dir,
            &planned[idx].agent_name,
            &cwd,
            &agent_envs[idx],
            &agent_args[idx],
        )
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "resume_script_error", e))?;
    }

    let mut created_tabs: Vec<(String, String)> = Vec::new(); // (pane_id, tab_id)
    let mut created_workspace = false;
    let mut workspace_id = String::new();

    let creation_result: Result<(), ApiError> = async {
        if let Some(ws) = existing_ws {
            workspace_id = ws.id.clone();
            for idx in 0..planned.len() {
                let env = agent_envs[idx].clone();
                let result = shared
                    .roost
                    .create_tab(
                        &workspace_id,
                        &cwd,
                        &planned[idx].title,
                        env,
                        &planned[idx].roost_agent_token,
                    )
                    .await?;
                let (pane_id, tab_id) = collect_team_tabs(&result, "tab.create")?;
                created_tabs.push((pane_id, tab_id));
            }
        } else {
            created_workspace = true;
            let env0 = agent_envs[0].clone();
            let result = shared
                .roost
                .create_workspace(
                    &cwd,
                    &workspace_label,
                    env0,
                    &planned[0].roost_agent_token,
                )
                .await?;
            let (pane_id, tab_id) = collect_team_tabs(&result, "workspace.create")?;
            workspace_id = extract_string(&result, &["workspace", "workspace_id"])
                .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "roost_bad_response", "workspace.create returned no workspace id"))?;
            let _ = shared.roost.rename_tab(&tab_id, &planned[0].title).await;
            created_tabs.push((pane_id, tab_id));
            for idx in 1..planned.len() {
                let env = agent_envs[idx].clone();
                let result = shared
                    .roost
                    .create_tab(
                        &workspace_id,
                        &cwd,
                        &planned[idx].title,
                        env,
                        &planned[idx].roost_agent_token,
                    )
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
            let _ = shared.roost.close_tab(tab_id).await;
        }
        for agent in &planned {
            sandbox::remove_agent_state(&cfg, &agent.agent_name);
            let _ = std::fs::remove_dir_all(sandbox::upload_dir(&cfg, &agent.agent_name));
        }
        return Err(err);
    }

    {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        // Always record the root for a newly created workspace. Roost may
        // reuse workspace ids (for example `w1` after a server restart), so a
        // stale entry from a previous workspace must not win.
        store
            .workspace_roots
            .insert(workspace_id.clone(), sandbox_root.clone());
        store.teams.insert(
            team_id.clone(),
            TeamMeta {
                id: team_id.clone(),
                name: team_name.clone(),
                token: team_token.clone(),
                workspace_id: workspace_id.clone(),
                created_at: unix_ms(),
                limits: limits.clone(),
                provider: if default_provider.trim().is_empty() { None } else { Some(default_provider.trim().to_string()) },
                model: if default_model.trim().is_empty() { None } else { Some(default_model.trim().to_string()) },
                model_options: team_model_options.clone(),
                cwd: Some(cwd.clone()),
                prompt: team_prompt.clone(),
                network: network.clone(),
                skills: team_skill_ids.clone(),
                skill_tools: team_skill_tools.clone(),
                allow_skill_tools: !team_skill_tools.is_empty(),
                max_spawned_agents,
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
                    roost_agent_token: Some(agent.roost_agent_token.clone()),
                    team_member_token: Some(agent.team_member_token.clone()),
                    team_id: Some(team_id.clone()),
                    team_role: Some(agent.role.clone()),
                    skills: agent.skills.iter().map(|s| s.id.clone()).collect(),
                    skill_tools: agent.skill_tools.clone(),
                    allow_skill_tools: agent.allow_skill_tools,
                    provider: if agent.provider.trim().is_empty() { None } else { Some(agent.provider.trim().to_string()) },
                    model: if agent.model.trim().is_empty() { None } else { Some(agent.model.trim().to_string()) },
                    model_options: agent.model_options.clone(),
                    cwd: Some(cwd.clone()),
                    system_prompt: if agent.system_prompt.trim().is_empty() { None } else { Some(agent.system_prompt.clone()) },
                    attachment_groups: Vec::new(),
                    restore_state: Some("active".into()),
                    resume_pending: false,
                    resume_reason: None,
                    limits: limits.clone(),
                    execution_ms: 0,
                    active_since: None,
                    limit_hit: None,
                    spawned_by: None,
                },
            );
        }
        persist_store(&shared, &store);
    }

    let mut started: Vec<Value> = Vec::new();
    for (idx, (pane_id, tab_id)) in created_tabs.iter().enumerate() {
        let agent = &planned[idx];
        let args = agent_args[idx].clone();
        match shared.roost.start_agent(&agent.agent_name, "pi", pane_id, args).await {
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
                    "skill_tools": agent.skill_tools.clone(),
                    "allow_skill_tools": agent.allow_skill_tools,
                }));
            }
            Err(err) => {
                for (_, tid) in &created_tabs {
                    let _ = shared.roost.close_tab(tid).await;
                }
                for agent in &planned {
                    sandbox::remove_agent_state(&cfg, &agent.agent_name);
                    let _ = std::fs::remove_dir_all(sandbox::upload_dir(&cfg, &agent.agent_name));
                }
                let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
                for (pid, _) in &created_tabs {
                    store.chats.remove(pid);
                }
                store.teams.remove(&team_id);
                persist_store(&shared, &store);
                return Err(ApiError::from(err));
            }
        }
    }

    for prepared in &mut prepared_agents {
        prepared.disarm();
    }

    Ok(Json(json!({
        "ok": true,
        "team_id": team_id,
        "name": team_name,
        "workspace_id": workspace_id,
        "created_workspace": created_workspace,
        "master_agent": master_name,
        "agents": started,
        "prompt": team_prompt,
        "network": network,
        "skills": team_skill_ids,
        "skill_tools": team_skill_tools,
        "limits": limits,
        "max_spawned_agents": max_spawned_agents,
        "management": {
            "enabled": max_spawned_agents > 0,
            "skill": TEAM_MANAGEMENT_SKILL_ID,
            "max_spawned_agents": max_spawned_agents,
            "spawned_count": 0,
            "remaining_spawns": max_spawned_agents,
        },
    })))
}

fn refresh_agent_skills_runtime(
    cfg: &Config,
    agent_name: &str,
    skill_ids: &[String],
    skill_tools: &[String],
) -> Result<(), String> {
    let resolved = resolve_skill_selection(cfg, Some(skill_ids.to_vec()))
        .map_err(|e| e.message)?;
    let filtered_tools = resolve_skill_tools(&resolved, skill_tools);
    let dir = agent_runtime_dir(&cfg.agent_skills_dir, agent_name);
    let saved_resume = std::fs::read(dir.join("resume.sh")).ok();
    let saved_state = std::fs::read(dir.join(".stormo-restore")).ok();
    let saved_prompt = std::fs::read(dir.join(AGENT_SYSTEM_PROMPT_FILE)).ok();
    let mut prepared = PreparedAgentSkills::prepare(
        &cfg.agent_skills_dir,
        agent_name,
        &resolved,
        &filtered_tools,
    )?;
    let blocked = prepared.blocked_dirs();
    prepared.disarm();
    let _ = std::fs::create_dir_all(&dir);
    if let Some(content) = saved_resume {
        let _ = std::fs::write(dir.join("resume.sh"), content);
    }
    if let Some(content) = saved_state {
        let _ = std::fs::write(dir.join(".stormo-restore"), content);
    }
    if let Some(content) = saved_prompt {
        let _ = std::fs::write(dir.join(AGENT_SYSTEM_PROMPT_FILE), content);
    }
    write_agent_skill_policy(
        &cfg.agent_skills_dir,
        agent_name,
        !filtered_tools.is_empty(),
        &blocked,
    )?;
    Ok(())
}

fn team_detail_json(shared: &Shared, team: &TeamMeta) -> Value {
    let cfg = &shared.cfg;
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    let defaults = effective_defaults(cfg, &store);
    let mut members: Vec<(String, ChatMeta)> = store
        .chats
        .iter()
        .filter(|(_, m)| m.team_id.as_deref() == Some(team.id.as_str()))
        .map(|(id, m)| (id.clone(), m.clone()))
        .collect();
    members.sort_by(|a, b| {
        let a_master = a.1.team_role.as_deref() == Some("master");
        let b_master = b.1.team_role.as_deref() == Some("master");
        b_master
            .cmp(&a_master)
            .then_with(|| a.1.created_at.cmp(&b.1.created_at))
    });
    let first = members.first();
    let provider = team
        .provider
        .clone()
        .or_else(|| first.and_then(|(_, m)| m.provider.clone()))
        .unwrap_or_else(|| defaults.provider.clone());
    let model = team
        .model
        .clone()
        .or_else(|| first.and_then(|(_, m)| m.model.clone()))
        .unwrap_or_else(|| defaults.model.clone());
    let model_options = if !team.model_options.is_empty() {
        team.model_options.clone().normalized()
    } else {
        first
            .map(|(_, m)| m.model_options.clone().normalized())
            .unwrap_or_else(|| defaults.model_options.clone())
    };
    let cwd = team
        .cwd
        .clone()
        .or_else(|| {
            view.workspaces
                .iter()
                .find(|w| w.id == team.workspace_id)
                .and_then(|w| w.cwd.clone())
        })
        .unwrap_or_else(|| defaults.cwd.clone());
    let network = first
        .map(|(_, m)| m.network.clone().normalized())
        .unwrap_or_else(|| team.network.clone().normalized());
    let skills = if !team.skills.is_empty() {
        team.skills.clone()
    } else {
        first.map(|(_, m)| m.skills.clone()).unwrap_or_default()
    };
    let skill_tools = if !team.skill_tools.is_empty() {
        team.skill_tools.clone()
    } else if team.allow_skill_tools {
        skills.clone()
    } else if team.skills.is_empty() {
        first.map(|(_, m)| m.skill_tools.clone()).unwrap_or_default()
    } else {
        Vec::new()
    };
    let master_agent = members
        .iter()
        .find(|(_, m)| m.team_role.as_deref() == Some("master"))
        .and_then(|(_, m)| m.agent_name.clone());
    let master_skills: Vec<String> = members
        .iter()
        .find(|(_, m)| m.team_role.as_deref() == Some("master"))
        .map(|(_, m)| m.skills.clone())
        .unwrap_or_default();
    let management_enabled = team_management_enabled(team, &master_skills);
    let spawned_count = members.iter().filter(|(_, m)| m.spawned_by.is_some()).count();
    let remaining_spawns = (team.max_spawned_agents as usize).saturating_sub(spawned_count);
    let agents: Vec<Value> = members
        .iter()
        .map(|(chat_id, meta)| {
            let chat = view.find_chat(chat_id);
            json!({
                "chat_id": chat_id,
                "pane_id": chat_id,
                "agent_name": meta.agent_name.clone().unwrap_or_else(|| chat_id.clone()),
                "title": meta.title.clone().unwrap_or_else(|| chat_id.clone()),
                "role": meta.team_role.clone().unwrap_or_else(|| "member".into()),
                "is_master": meta.team_role.as_deref() == Some("master"),
                "provider": meta.provider.clone().unwrap_or_else(|| provider.clone()),
                "model": meta.model.clone().or_else(|| chat.and_then(|c| c.model.clone())).unwrap_or_else(|| model.clone()),
                "model_options": meta.model_options.clone().normalized(),
                "system_prompt": meta.system_prompt.clone().unwrap_or_default(),
                "skills": meta.skills.clone(),
                "skill_tools": meta.skill_tools.clone(),
                "allow_skill_tools": meta.allow_skill_tools,
                "spawned_by": meta.spawned_by.clone(),
                "status": chat.map(|c| c.status.clone()).unwrap_or_else(|| "unknown".into()),
                "status_label": chat.map(|c| c.status_label.clone()).unwrap_or_else(|| "Unknown".into()),
            })
        })
        .collect();
    json!({
        "id": team.id,
        "name": team.name,
        "workspace_id": team.workspace_id,
        "created_at": team.created_at,
        "provider": provider,
        "model": model,
        "model_options": model_options,
        "cwd": cwd,
        "prompt": team.prompt,
        "network": network,
        "skills": skills,
        "skill_tools": skill_tools,
        "allow_skill_tools": team.allow_skill_tools,
        "limits": team.limits.clone().normalized(),
        "max_spawned_agents": team.max_spawned_agents,
        "management": {
            "enabled": management_enabled,
            "skill": TEAM_MANAGEMENT_SKILL_ID,
            "max_spawned_agents": team.max_spawned_agents,
            "spawned_count": spawned_count,
            "remaining_spawns": remaining_spawns,
        },
        "master_agent": master_agent,
        "agents": agents,
    })
}

async fn get_team_detail(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let team = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        store
            .teams
            .get(&id)
            .cloned()
            .ok_or_else(|| ApiError::not_found(format!("team {id} not found")))?
    };
    Ok(Json(json!({"team": team_detail_json(&shared, &team)})))
}

async fn update_team(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(team_id): Path<String>,
    Json(req): Json<CreateTeamRequest>,
) -> Result<Json<Value>, ApiError> {
    let cfg = shared.cfg.clone();
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    let (team, current_members) = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        let team = store
            .teams
            .get(&team_id)
            .cloned()
            .ok_or_else(|| ApiError::not_found(format!("team {team_id} not found")))?;
        let mut members: Vec<(String, ChatMeta)> = store
            .chats
            .iter()
            .filter(|(_, m)| m.team_id.as_deref() == Some(team_id.as_str()))
            .map(|(id, m)| (id.clone(), m.clone()))
            .collect();
        members.sort_by_key(|(_, m)| m.created_at);
        (team, members)
    };
    let new_name = match req.name.clone().or_else(|| req.title.clone()) {
        Some(raw) => {
            let cleaned = sanitize_team_text(&raw, 80, false);
            if cleaned.is_empty() {
                return Err(ApiError::bad_request("team name cannot be empty"));
            }
            Some(cleaned)
        }
        None => None,
    };
    let current_network = current_members
        .first()
        .map(|(_, m)| m.network.clone())
        .unwrap_or_else(|| team.network.clone());
    let new_network = if let Some(net) = req.network.clone() {
        Some(net.normalized())
    } else if req.network_policy.is_some() || req.network_allow.is_some() {
        let mode = req
            .network_policy
            .as_deref()
            .map(normalize_policy_mode)
            .unwrap_or_else(|| current_network.mode.clone());
        let allow = req
            .network_allow
            .clone()
            .unwrap_or_else(|| current_network.allow.clone());
        Some(NetworkPolicy { mode, allow }.normalized())
    } else {
        None
    };
    let new_limits = req.limits.clone().map(ExecutionLimits::normalized);
    let provider_update: Option<Option<String>> = req.provider.as_ref().map(|p| {
        let t = p.trim();
        if t.is_empty() {
            None
        } else {
            Some(t.chars().take(120).collect())
        }
    });
    let model_update: Option<Option<String>> = req.model.as_ref().map(|m| {
        let t = m.trim();
        if t.is_empty() {
            None
        } else {
            Some(t.chars().take(160).collect())
        }
    });
    let model_options_update: Option<ModelOptions> =
        req.model_options.clone().map(ModelOptions::normalized);
    let cwd_update: Option<Option<String>> = match req.cwd.as_ref() {
        Some(raw) => {
            let t = raw.trim();
            if t.is_empty() {
                Some(None)
            } else {
                let app_root = workspace_root(&cfg).to_string_lossy().to_string();
                let stored_root = {
                    let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
                    store.workspace_roots.get(&team.workspace_id).cloned()
                };
                let workspace_root_path = stored_root.unwrap_or_else(|| {
                    sandbox::canonical_root(&cfg, team.cwd.as_deref().unwrap_or(&cfg.default_cwd))
                });
                let workspace_root_path =
                    resolve_cwd_in_root(&workspace_root_path, &workspace_root_path, &app_root, false)
                        .unwrap_or_else(|_| app_root.clone());
                let cwd = validate_cwd_in_sandbox(&workspace_root_path, t)?;
                Some(Some(cwd.chars().take(400).collect()))
            }
        }
        None => None,
    };
    let prompt_update: Option<Option<String>> = req.prompt.as_ref().map(|raw| {
        let cleaned = sanitize_team_text(raw, 4000, true);
        if cleaned.is_empty() {
            None
        } else {
            Some(cleaned)
        }
    });
    let max_spawned_update = match req.max_spawned_agents {
        Some(value) if value as usize > MAX_TEAM_MEMBERS => {
            return Err(ApiError::bad_request(format!(
                "max_spawned_agents cannot exceed {MAX_TEAM_MEMBERS}"
            )))
        }
        other => other,
    };
    let effective_max_spawned = max_spawned_update.unwrap_or(team.max_spawned_agents);
    let mut team_skills_update: Option<Vec<String>> = match req.skills.clone() {
        Some(selection) => Some(
            resolve_skill_selection(&cfg, Some(selection))?
                .iter()
                .map(|s| s.id.clone())
                .collect(),
        ),
        None => None,
    };
    if effective_max_spawned > 0 {
        if let Some(skills) = &mut team_skills_update {
            if !skills.iter().any(|id| is_management_skill_id(id)) {
                skills.push(TEAM_MANAGEMENT_SKILL_ID.to_string());
            }
        }
    }
    let effective_team_skills = team_skills_update.clone().unwrap_or_else(|| {
        if !team.skills.is_empty() {
            team.skills.clone()
        } else {
            current_members
                .first()
                .map(|(_, m)| m.skills.clone())
                .unwrap_or_default()
        }
    });
    let team_skill_tools_update: Option<Vec<String>> = if let Some(list) = req.skill_tools.as_ref() {
        Some(filter_skill_tools(&effective_team_skills, list))
    } else if let Some(flag) = req.allow_skill_tools {
        Some(if flag {
            effective_team_skills.clone()
        } else {
            Vec::new()
        })
    } else {
        None
    };

    // Per-agent updates keyed by chat id. Agents without a chat_id are matched
    // against existing members by agent name/title so older clients still work.
    let find_member = |key: Option<&str>| -> Option<String> {
        let raw = key?.trim();
        if raw.is_empty() {
            return None;
        }
        current_members
            .iter()
            .find(|(id, m)| {
                id.as_str() == raw
                    || m.agent_name.as_deref() == Some(raw)
                    || m.title.as_deref() == Some(raw)
            })
            .map(|(id, _)| id.clone())
    };
    let mut title_renames: Vec<(String, String)> = Vec::new();
    let mut agent_map: std::collections::HashMap<String, TeamAgentRequest> =
        std::collections::HashMap::new();
    let mut chosen_master: Option<String> = None;
    for agent in &req.agents {
        let matched = agent
            .chat_id
            .clone()
            .filter(|id| current_members.iter().any(|(cid, _)| cid == id))
            .or_else(|| find_member(agent.agent_name.as_deref()))
            .or_else(|| find_member(agent.title.as_deref()));
        let Some(chat_id) = matched else {
            continue;
        };
        if agent.is_master.unwrap_or(false) || agent.master.unwrap_or(false) {
            if chosen_master.is_none() {
                chosen_master = Some(chat_id.clone());
            }
        }
        if let Some(raw_title) = &agent.title {
            let title = sanitize_team_text(raw_title, 80, false);
            if !title.is_empty() {
                title_renames.push((chat_id.clone(), title));
            }
        }
        agent_map.insert(chat_id, agent.clone());
    }
    for (chat_id, title) in &title_renames {
        if let Some(chat) = view.find_chat(chat_id) {
            shared.roost.rename_tab(&chat.tab_id, title).await?;
        }
    }

    let mut runtime_updates: Vec<(String, Vec<String>, Vec<String>)> = Vec::new();
    let mut prompt_file_updates: Vec<(String, String)> = Vec::new();
    let mut cwd_resume_updates: Vec<String> = Vec::new();
    {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        let member_ids: HashSet<String> = store
            .chats
            .iter()
            .filter(|(_, m)| m.team_id.as_deref() == Some(team_id.as_str()))
            .map(|(id, _)| id.clone())
            .collect();
        if let Some(meta) = store.teams.get_mut(&team_id) {
            if let Some(name) = new_name {
                meta.name = name;
            }
            if let Some(provider) = provider_update.clone() {
                meta.provider = provider;
            }
            if let Some(model) = model_update.clone() {
                meta.model = model;
            }
            if let Some(options) = &model_options_update {
                meta.model_options = options.clone();
            }
            if let Some(cwd) = cwd_update.clone() {
                meta.cwd = cwd;
            }
            if let Some(prompt) = prompt_update.clone() {
                meta.prompt = prompt;
            }
            if let Some(net) = &new_network {
                meta.network = net.clone();
            }
            if let Some(limits) = &new_limits {
                meta.limits = limits.clone();
            }
            if let Some(skills) = &team_skills_update {
                meta.skills = skills.clone();
            }
            if effective_max_spawned > 0 && !meta.skills.iter().any(|id| is_management_skill_id(id)) {
                meta.skills.push(TEAM_MANAGEMENT_SKILL_ID.to_string());
            }
            if let Some(tools) = &team_skill_tools_update {
                meta.skill_tools = filter_skill_tools(&meta.skills, tools);
            } else if team_skills_update.is_some() {
                meta.skill_tools = filter_skill_tools(&meta.skills, &meta.skill_tools);
            }
            meta.allow_skill_tools = !meta.skill_tools.is_empty();
            if let Some(max_agents) = max_spawned_update {
                meta.max_spawned_agents = max_agents;
            }
        }
        for chat_id in &member_ids {
            let Some(meta) = store.chats.get_mut(chat_id) else {
                continue;
            };
            if let Some(provider) = provider_update.clone() {
                meta.provider = provider;
            }
            if let Some(model) = model_update.clone() {
                meta.model = model;
            }
            if let Some(options) = &model_options_update {
                meta.model_options = options.clone();
            }
            if let Some(cwd) = cwd_update.clone() {
                meta.cwd = cwd;
                if let Some(agent_name) = meta.agent_name.clone() {
                    cwd_resume_updates.push(agent_name);
                }
            }
            if let Some(net) = &new_network {
                meta.network = net.clone();
            }
            if let Some(limits) = &new_limits {
                meta.limits = limits.clone();
            }
            let mut skills_changed = false;
            let mut tools_changed = false;
            if let Some(skills) = &team_skills_update {
                meta.skills = skills.clone();
                skills_changed = true;
            }
            if let Some(update) = agent_map.get(chat_id) {
                if let Some(raw_title) = &update.title {
                    let title = sanitize_team_text(raw_title, 80, false);
                    if !title.is_empty() {
                        meta.title = Some(title);
                    }
                }
                if let Some(raw_name) = &update.agent_name {
                    let name = sanitize_team_text(raw_name, 32, false);
                    if !name.is_empty() {
                        meta.agent_name = Some(name);
                    }
                }
                if let Some(prompt) = &update.system_prompt {
                    let cleaned = sanitize_team_text(prompt, 2000, true);
                    meta.system_prompt = if cleaned.is_empty() { None } else { Some(cleaned) };
                    if let Some(agent_name) = meta.agent_name.clone() {
                        prompt_file_updates.push((
                            agent_name,
                            meta.system_prompt.clone().unwrap_or_default(),
                        ));
                    }
                }
                if let Some(provider) = &update.provider {
                    let t = provider.trim();
                    meta.provider = if t.is_empty() {
                        None
                    } else {
                        Some(t.chars().take(120).collect())
                    };
                }
                if let Some(model) = &update.model {
                    let t = model.trim();
                    meta.model = if t.is_empty() {
                        None
                    } else {
                        Some(t.chars().take(160).collect())
                    };
                }
                if let Some(options) = &update.model_options {
                    meta.model_options = options.clone().normalized();
                }
                if let Some(selection) = update.skills.clone() {
                    let resolved = resolve_skill_selection(&cfg, Some(selection))?;
                    meta.skills = resolved.iter().map(|s| s.id.clone()).collect();
                    skills_changed = true;
                }
            }
            if let Some(master_id) = &chosen_master {
                meta.team_role = Some(if chat_id == master_id {
                    "master".to_string()
                } else {
                    "member".to_string()
                });
            }
            if effective_max_spawned > 0
                && meta.team_role.as_deref() == Some("master")
                && !meta.skills.iter().any(|id| is_management_skill_id(id))
            {
                meta.skills.push(TEAM_MANAGEMENT_SKILL_ID.to_string());
                skills_changed = true;
            }
            let agent_update = agent_map.get(chat_id);
            if let Some(list) = agent_update.and_then(|u| u.skill_tools.as_deref()) {
                let next = filter_skill_tools(&meta.skills, list);
                if next != meta.skill_tools {
                    meta.skill_tools = next;
                    tools_changed = true;
                }
            } else if let Some(flag) = agent_update.and_then(|u| u.allow_skill_tools) {
                let next = if flag { meta.skills.clone() } else { Vec::new() };
                if next != meta.skill_tools {
                    meta.skill_tools = next;
                    tools_changed = true;
                }
            } else if let Some(team_tools) = &team_skill_tools_update {
                let next = filter_skill_tools(&meta.skills, team_tools);
                if next != meta.skill_tools {
                    meta.skill_tools = next;
                    tools_changed = true;
                }
            } else if team_skills_update.is_some() || skills_changed {
                let next = filter_skill_tools(&meta.skills, &meta.skill_tools);
                if next != meta.skill_tools {
                    meta.skill_tools = next;
                    tools_changed = true;
                }
            }
            let allow_changed = meta.allow_skill_tools != !meta.skill_tools.is_empty();
            meta.allow_skill_tools = !meta.skill_tools.is_empty();
            if skills_changed || tools_changed || allow_changed {
                if let Some(agent_name) = meta.agent_name.clone() {
                    runtime_updates.push((
                        agent_name,
                        meta.skills.clone(),
                        meta.skill_tools.clone(),
                    ));
                }
            }
        }
        persist_store(&shared, &store);
    }
    for (agent_name, prompt) in prompt_file_updates {
        let _ = write_agent_system_prompt(&cfg.agent_skills_dir, &agent_name, &prompt);
    }
    if let Some(cwd_update) = &cwd_update {
        for agent_name in &cwd_resume_updates {
            let _ = patch_resume_script_cwd(
                &cfg.agent_skills_dir,
                agent_name,
                cwd_update.as_deref().unwrap_or(""),
            );
        }
    }
    for (agent_name, skills, skill_tools) in runtime_updates {
        let _ = refresh_agent_skills_runtime(&cfg, &agent_name, &skills, &skill_tools);
    }
    let updated = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        store.teams.get(&team_id).cloned()
    };
    let detail = updated
        .map(|t| team_detail_json(&shared, &t))
        .unwrap_or(Value::Null);
    Ok(Json(json!({"ok": true, "team_id": team_id, "team": detail})))
}

/// Add a new member to an existing, possibly running, team.
///
/// The new agent gets its own tab/pane in the team workspace, the team's shared
/// token and network policy, and a fresh team context containing the updated
/// roster. Existing members can discover the new member immediately via
/// `team_roster` / `team_message`.
#[derive(Debug, Clone, Default)]
struct TeamAgentCreateOptions {
    /// Set for agents created through the leader's team-management skill.
    spawned_by: Option<String>,
    /// When true (leader spawns), omitted skills/tool policy inherit the team
    /// defaults instead of meaning "no skills" / false.
    inherit_team_defaults: bool,
}

async fn add_team_agent_internal(
    shared: &std::sync::Arc<Shared>,
    team: TeamMeta,
    req: TeamAgentRequest,
    opts: TeamAgentCreateOptions,
) -> Result<Value, ApiError> {
    let _permit = try_admit(shared)?;
    let team_member_count = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        store
            .chats
            .values()
            .filter(|m| m.team_id.as_deref() == Some(team.id.as_str()))
            .count()
    };
    if team_member_count >= MAX_TEAM_MEMBERS {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "team_member_limit_reached",
            format!("a team can have at most {MAX_TEAM_MEMBERS} members"),
        ));
    }
    let cfg = shared.cfg.clone();
    let defaults = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        effective_defaults(&cfg, &store)
    };
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    if !view.connected {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "roost_unavailable",
            view.error.unwrap_or_else(|| "Roost is not connected".into()),
        ));
    }

    let team_id = team.id.clone();
    let team_network = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        let mut metas: Vec<&ChatMeta> = store
            .chats
            .values()
            .filter(|m| m.team_id.as_deref() == Some(team_id.as_str()))
            .collect();
        metas.sort_by_key(|m| {
            (
                if m.team_role.as_deref() == Some("master") { 0 } else { 1 },
                m.created_at,
            )
        });
        metas.first().map(|m| m.network.clone())
    };
    let members = team_members(shared, &team_id);
    let live_member_count = members
        .iter()
        .filter(|m| m.live_pane_id.is_some())
        .count();
    if live_member_count >= MAX_TEAM_MEMBERS {
        return Err(ApiError::bad_request(format!(
            "a team can have at most {MAX_TEAM_MEMBERS} agents"
        )));
    }
    let network = team_network
        .map(NetworkPolicy::normalized)
        .unwrap_or_else(|| {
            NetworkPolicy {
                mode: defaults.network_policy.clone(),
                allow: defaults.network_allow.clone(),
            }
            .normalized()
        });

    let title_raw = req
        .title
        .clone()
        .or_else(|| req.name.clone())
        .unwrap_or_default();
    let mut title = sanitize_team_text(&title_raw, 80, false);
    if title.is_empty() {
        title = format!("Agent {}", live_member_count + 1);
    }
    let name_raw = req
        .agent_name
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| title.clone());
    let mut used_names: HashSet<String> = view
        .chats
        .iter()
        .filter_map(|c| c.agent_name.clone())
        .collect();
    {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        for meta in store.chats.values() {
            if let Some(name) = &meta.agent_name {
                used_names.insert(name.clone());
            }
        }
    }
    let agent_name = make_unique_agent_name(&name_raw, &used_names);
    let provider = req
        .provider
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| team.provider.clone().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| defaults.provider.clone());
    let model = req
        .model
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| team.model.clone().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| defaults.model.clone());
    let requested_options = req
        .model_options
        .clone()
        .or_else(|| {
            if team.model_options.is_empty() {
                None
            } else {
                Some(team.model_options.clone())
            }
        })
        .unwrap_or_else(|| defaults.model_options.clone());
    let resolved = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        providers::resolve_provider(&cfg, &store, &provider, &model, &requested_options)
    };
    let mut system_prompt = req
        .system_prompt
        .as_deref()
        .map(|p| sanitize_team_text(p, 2000, true))
        .unwrap_or_default();
    if system_prompt.is_empty() && opts.inherit_team_defaults {
        system_prompt = "You are a team member. Focus on the tasks assigned to your role, report concrete results and blockers to the master using team_message, and ask when priorities are unclear.".to_string();
    }
    let skills = match req.skills.clone() {
        Some(selection) => resolve_skill_selection(&cfg, Some(selection))?,
        None if opts.inherit_team_defaults => {
            resolve_skill_selection(&cfg, Some(team.skills.clone()))?
        }
        None => Vec::new(),
    };
    let skill_tools = if let Some(list) = req.skill_tools.as_deref() {
        resolve_skill_tools(&skills, list)
    } else if let Some(flag) = req.allow_skill_tools {
        if flag {
            skills.iter().map(|s| s.id.clone()).collect()
        } else {
            Vec::new()
        }
    } else if opts.inherit_team_defaults {
        let inherited = if team.skill_tools.is_empty() && team.allow_skill_tools {
            team.skills.as_slice()
        } else {
            team.skill_tools.as_slice()
        };
        resolve_skill_tools(&skills, inherited)
    } else {
        Vec::new()
    };
    let allow_skill_tools = !skill_tools.is_empty();
    let master_name = members
        .iter()
        .find(|m| m.role == "master" && m.live_pane_id.is_some())
        .or_else(|| members.iter().find(|m| m.role == "master"))
        .map(|m| m.agent_name.clone());
    let (role, master_name) = match master_name {
        Some(name) => ("member".to_string(), name),
        None => ("master".to_string(), agent_name.clone()),
    };
    let planned = PlannedTeamAgent {
        title: title.clone(),
        agent_name: agent_name.clone(),
        role: role.clone(),
        provider: resolved.template_id,
        provider_key: resolved.provider_key,
        model: resolved.model,
        model_options: resolved.options,
        env: resolved.env,
        system_prompt,
        skills,
        skill_tools,
        allow_skill_tools,
        token: uuid::Uuid::new_v4().simple().to_string(),
        team_member_token: uuid::Uuid::new_v4().simple().to_string(),
        roost_agent_token: uuid::Uuid::new_v4().simple().to_string(),
        network,
        session_id: uuid::Uuid::new_v4().to_string(),
    };

    let mut prepared = PreparedAgentSkills::prepare(
        &cfg.agent_skills_dir,
        &planned.agent_name,
        &planned.skills,
        &planned.skill_tools,
    )
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "skill_runtime_error", e))?;

    let mut roster_entries: Vec<(String, String, String)> = members
        .iter()
        .filter(|m| m.live_pane_id.is_some())
        .map(|m| (m.agent_name.clone(), m.role.clone(), m.title.clone()))
        .collect();
    roster_entries.push((planned.agent_name.clone(), planned.role.clone(), planned.title.clone()));
    roster_entries.sort_by(|a, b| {
        let a_master = if a.1 == "master" { 0 } else { 1 };
        let b_master = if b.1 == "master" { 0 } else { 1 };
        a_master.cmp(&b_master).then_with(|| a.2.cmp(&b.2))
    });
    let roster = roster_entries
        .iter()
        .map(|(name, role, title)| format!("- {name} ({role}) — {title}"))
        .collect::<Vec<_>>()
        .join("\n");
    let ctx = build_team_context(
        &team.name,
        &planned.agent_name,
        &planned.title,
        &planned.role,
        &master_name,
        &roster,
    );
    let blocked = prepared.blocked_dirs();
    write_agent_skill_policy(
        &cfg.agent_skills_dir,
        &planned.agent_name,
        planned.allow_skill_tools,
        &blocked,
    )
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "skill_runtime_error", e))?;
    let stored_root = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        store.workspace_roots.get(&team.workspace_id).cloned()
    };
    let cwd = team
        .cwd
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| stored_root.clone())
        .or_else(|| {
            view.workspaces
                .iter()
                .find(|w| w.id == team.workspace_id)
                .and_then(|w| w.cwd.clone())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_else(|| defaults.cwd.clone());
    let cwd = ensure_absolute_cwd(&cwd, &defaults.cwd);
    let app_root = workspace_root(&cfg).to_string_lossy().to_string();
    let sandbox_root = effective_workspace_root(&cfg, stored_root.as_deref(), &cwd, &app_root)
        .unwrap_or_else(|| sandbox::canonical_root(&cfg, team.cwd.as_deref().unwrap_or(&cwd)));
    let sandbox_root = resolve_cwd_in_root(&sandbox_root, &sandbox_root, &app_root, false)?;
    let cwd = validate_cwd_in_sandbox(&sandbox_root, &cwd)?;
    let agent_sandbox = sandbox::prepare_agent(&cfg, &planned.agent_name, &sandbox_root)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "sandbox_setup_error", e))?;
    let env = build_team_agent_env(
        &cfg,
        &planned,
        &agent_sandbox,
        &team_id,
        &master_name,
        &ctx,
        &blocked,
    );
    let system_prompt_path = write_agent_system_prompt(
        &cfg.agent_skills_dir,
        &planned.agent_name,
        &planned.system_prompt,
    )
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "system_prompt_error", e))?;
    let args = build_pi_args(
        &planned.title,
        &planned.provider_key,
        &planned.model,
        &planned.model_options,
        system_prompt_path.as_deref(),
        prepared.skills(),
        &planned.session_id,
    );
    write_resume_script(
        &cfg.agent_skills_dir,
        &planned.agent_name,
        &cwd,
        &env,
        &args,
    )
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "resume_script_error", e))?;

    let result = shared
        .roost
        .create_tab(
            &team.workspace_id,
            &cwd,
            &planned.title,
            env,
            &planned.roost_agent_token,
        )
        .await?;
    let (pane_id, tab_id) = collect_team_tabs(&result, "tab.create")?;

    {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        store
            .workspace_roots
            .insert(team.workspace_id.clone(), sandbox_root.clone());
        store.chats.insert(
            pane_id.clone(),
            ChatMeta {
                title: Some(planned.title.clone()),
                agent_name: Some(planned.agent_name.clone()),
                network: planned.network.clone(),
                created_at: unix_ms(),
                token: planned.token.clone(),
                roost_agent_token: Some(planned.roost_agent_token.clone()),
                team_member_token: Some(planned.team_member_token.clone()),
                team_id: Some(team_id.clone()),
                team_role: Some(planned.role.clone()),
                skills: planned.skills.iter().map(|s| s.id.clone()).collect(),
                skill_tools: planned.skill_tools.clone(),
                allow_skill_tools: planned.allow_skill_tools,
                provider: if planned.provider.trim().is_empty() { None } else { Some(planned.provider.trim().to_string()) },
                model: if planned.model.trim().is_empty() { None } else { Some(planned.model.trim().to_string()) },
                model_options: planned.model_options.clone(),
                cwd: Some(cwd.clone()),
                system_prompt: if planned.system_prompt.trim().is_empty() { None } else { Some(planned.system_prompt.clone()) },
                attachment_groups: Vec::new(),
                restore_state: Some("active".into()),
                resume_pending: false,
                resume_reason: None,
                limits: team.limits.clone().normalized(),
                execution_ms: 0,
                active_since: None,
                limit_hit: None,
                spawned_by: opts.spawned_by.clone(),
            },
        );
        persist_store(shared, &store);
    }

    match shared
        .roost
        .start_agent(&planned.agent_name, "pi", &pane_id, args)
        .await
    {
        Ok(_) => {
            prepared.disarm();
            let skills: Vec<String> = planned.skills.iter().map(|s| s.id.clone()).collect();
            let is_master = planned.role == "master";
            Ok(json!({
                "ok": true,
                "team_id": team_id,
                "team_name": team.name,
                "chat_id": pane_id,
                "pane_id": pane_id,
                "tab_id": tab_id,
                "agent_name": planned.agent_name,
                "title": planned.title,
                "role": planned.role,
                "is_master": is_master,
                "spawned_by": opts.spawned_by.clone(),
                "skills": skills,
                "skill_tools": planned.skill_tools.clone(),
                "allow_skill_tools": planned.allow_skill_tools,
                "limits": team.limits.clone().normalized(),
                "agent": {
                    "chat_id": pane_id,
                    "pane_id": pane_id,
                    "tab_id": tab_id,
                    "agent_name": planned.agent_name,
                    "title": planned.title,
                    "role": planned.role,
                    "is_master": is_master,
                    "spawned_by": opts.spawned_by,
                    "skills": skills,
                    "skill_tools": planned.skill_tools.clone(),
                    "allow_skill_tools": planned.allow_skill_tools,
                }
            }))
        }
        Err(err) => {
            let _ = shared.roost.close_tab(&tab_id).await;
            sandbox::remove_agent_state(&cfg, &planned.agent_name);
            let _ = std::fs::remove_dir_all(sandbox::upload_dir(&cfg, &planned.agent_name));
            let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
            store.chats.remove(&pane_id);
            persist_store(shared, &store);
            Err(ApiError::from(err))
        }
    }
}

async fn add_team_agent(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(team_id): Path<String>,
    Json(req): Json<TeamAgentRequest>,
) -> Result<Json<Value>, ApiError> {
    if req.is_master.unwrap_or(false) || req.master.unwrap_or(false) {
        return Err(ApiError::bad_request(
            "added agents join as team members; a team can only have one master",
        ));
    }
    let team = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        store
            .teams
            .get(&team_id)
            .cloned()
            .ok_or_else(|| ApiError::not_found(format!("team {team_id} not found")))?
    };
    let value = add_team_agent_internal(
        &shared,
        team,
        req,
        TeamAgentCreateOptions::default(),
    )
    .await?;
    Ok(Json(value))
}

/// Verify the caller is the current team master and that the team-management
/// skill + spawn limit are enabled. Identity comes from the caller's per-member
/// token (derived server-side), never from the client-supplied `from` field.
fn authenticate_team_manager(
    shared: &Shared,
    team: &TeamMeta,
    caller_pane_id: &str,
    caller: &ChatMeta,
    from: Option<&str>,
) -> Result<(TeamMemberInfo, usize), ApiError> {
    if let Some(from_raw) = from.map(str::trim).filter(|v| !v.is_empty()) {
        let caller_name = caller.agent_name.as_deref().unwrap_or("");
        if !from_raw.eq_ignore_ascii_case(caller_name) && from_raw != caller_pane_id {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "team_identity_mismatch",
                "from does not match the authenticated team member",
            ));
        }
    }
    let members = team_members(shared, &team.id);
    let sender = members
        .iter()
        .find(|m| {
            m.pane_id == caller_pane_id
                || caller
                    .agent_name
                    .as_deref()
                    .is_some_and(|name| m.agent_name.eq_ignore_ascii_case(name))
        })
        .cloned()
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::FORBIDDEN,
                "team_sender_unknown",
                "authenticated member is not part of this team",
            )
        })?;
    if sender.role != "master" {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "team_manager_only",
            "only the team master/leader can spawn or manage agents",
        ));
    }
    let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    let master_skills = store
        .chats
        .get(&sender.pane_id)
        .map(|m| m.skills.clone())
        .unwrap_or_default();
    if !team_management_enabled(team, &master_skills) {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "team_management_disabled",
            "enable the team-management skill and configure max_spawned_agents for this team",
        ));
    }
    let spawned = team_spawned_count(&store, &team.id);
    Ok((sender, spawned))
}

#[derive(Debug, Deserialize, Default)]
struct TeamSpawnRequest {
    #[serde(default)]
    from: Option<String>,
    #[serde(flatten)]
    agent: TeamAgentRequest,
}

/// Spawn an extra member on behalf of the team master (agent-authenticated).
async fn team_spawn_agent(
    State(shared): State<std::sync::Arc<Shared>>,
    headers: HeaderMap,
    Json(req): Json<TeamSpawnRequest>,
) -> Result<Json<Value>, ApiError> {
    let (team, caller_pane_id, caller) = authenticate_team(&shared, &headers)?;
    if req.agent.is_master.unwrap_or(false) || req.agent.master.unwrap_or(false) {
        return Err(ApiError::bad_request(
            "spawned agents join as team members; a team can only have one master",
        ));
    }
    let (sender, spawned_before) = authenticate_team_manager(
        &shared,
        &team,
        &caller_pane_id,
        &caller,
        req.from.as_deref(),
    )?;
    if spawned_before >= team.max_spawned_agents as usize {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "spawn_limit_reached",
            format!(
                "leader has already spawned {spawned_before} of {} allowed agents",
                team.max_spawned_agents
            ),
        ));
    }
    let spawned_by = sender.agent_name.clone();
    let max_spawned_agents = team.max_spawned_agents;
    let team_id = team.id.clone();
    let mut value = add_team_agent_internal(
        &shared,
        team,
        req.agent,
        TeamAgentCreateOptions {
            spawned_by: Some(spawned_by.clone()),
            inherit_team_defaults: true,
        },
    )
    .await?;
    let spawned_count = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        team_spawned_count(&store, &team_id)
    };
    if let Some(obj) = value.as_object_mut() {
        obj.insert("spawned_by".into(), json!(spawned_by));
        obj.insert("max_spawned_agents".into(), json!(max_spawned_agents));
        obj.insert("spawned_count".into(), json!(spawned_count));
        obj.insert(
            "remaining_spawns".into(),
            json!((max_spawned_agents as usize).saturating_sub(spawned_count)),
        );
    }
    Ok(Json(value))
}

#[derive(Debug, Deserialize, Default)]
struct TeamAgentActionRequest {
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    action: String,
}

/// Interrupt, pause, stop, resume, or remove an agent that the leader spawned.
async fn team_agent_action(
    State(shared): State<std::sync::Arc<Shared>>,
    headers: HeaderMap,
    Path(target): Path<String>,
    Json(req): Json<TeamAgentActionRequest>,
) -> Result<Json<Value>, ApiError> {
    let (team, caller_pane_id, caller) = authenticate_team(&shared, &headers)?;
    let (sender, _) = authenticate_team_manager(
        &shared,
        &team,
        &caller_pane_id,
        &caller,
        req.from.as_deref(),
    )?;
    let members = team_members(&shared, &team.id);
    let target_member = members
        .iter()
        .find(|m| {
            m.agent_name.eq_ignore_ascii_case(target.trim())
                || m.title.eq_ignore_ascii_case(target.trim())
                || m.pane_id == target.trim()
        })
        .cloned()
        .ok_or_else(|| ApiError::not_found(format!("team member {target} not found")))?;
    if target_member.pane_id == sender.pane_id || target_member.role == "master" {
        return Err(ApiError::bad_request(
            "the team master cannot manage itself with the agent-management tool",
        ));
    }
    let target_meta = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        store.chats.get(&target_member.pane_id).cloned()
    };
    let spawned_by = target_meta.as_ref().and_then(|m| m.spawned_by.clone());
    if spawned_by.is_none() {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "agent_not_manager_spawned",
            "the leader can only manage agents it spawned through team_spawn_agent",
        ));
    }
    let action = req.action.trim().to_ascii_lowercase();
    let store_pane_id = target_member.pane_id.clone();
    let live_pane_id = target_member.live_pane_id.clone();
    if live_pane_id.is_none() && action != "remove" && action != "delete" {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "agent_not_running",
            format!("team member {} is not currently running", target_member.agent_name),
        ));
    }
    let pane_id = live_pane_id
        .clone()
        .unwrap_or_else(|| store_pane_id.clone());
    match action.as_str() {
        "interrupt" => {
            let result = shared
                .roost
                .send_keys(&pane_id, vec!["esc".into()])
                .await?;
            Ok(Json(json!({
                "ok": true,
                "action": "interrupt",
                "team_id": team.id,
                "team_name": team.name,
                "chat_id": pane_id,
                "agent_name": target_member.agent_name,
                "title": target_member.title,
                "result": result,
            })))
        }
        "pause" => {
            let result = shared
                .roost
                .send_keys(&pane_id, vec!["esc".into()])
                .await?;
            set_chat_restore_state(&shared, &pane_id, "interrupted");
            Ok(Json(json!({
                "ok": true,
                "action": "pause",
                "team_id": team.id,
                "team_name": team.name,
                "chat_id": pane_id,
                "agent_name": target_member.agent_name,
                "title": target_member.title,
                "result": result,
            })))
        }
        "stop" | "cancel" => {
            let first = shared
                .roost
                .send_keys(&pane_id, vec!["esc".into()])
                .await?;
            tokio::time::sleep(Duration::from_millis(250)).await;
            let second = shared
                .roost
                .send_keys(&pane_id, vec!["ctrl+c".into()])
                .await
                .unwrap_or(Value::Null);
            set_chat_restore_state(&shared, &pane_id, "canceled");
            Ok(Json(json!({
                "ok": true,
                "action": "stop",
                "team_id": team.id,
                "team_name": team.name,
                "chat_id": pane_id,
                "agent_name": target_member.agent_name,
                "title": target_member.title,
                "result": first,
                "clear_result": second,
            })))
        }
        "resume" | "start" => {
            let chat = {
                let view = shared.view.read().unwrap_or_else(|e| e.into_inner());
                view.find_chat(&pane_id).cloned()
            }
            .ok_or_else(|| ApiError::not_found(format!("chat {pane_id} not found")))?;
            let result = resume_chat_impl(&shared, &chat).await?;
            Ok(Json(json!({
                "ok": true,
                "action": "resume",
                "team_id": team.id,
                "team_name": team.name,
                "chat_id": pane_id,
                "agent_name": target_member.agent_name,
                "title": target_member.title,
                "result": result,
            })))
        }
        "remove" | "delete" => {
            let mut value = remove_team_agent_impl(&shared, &team.id, &store_pane_id).await?;
            if let Some(obj) = value.as_object_mut() {
                obj.insert("action".into(), json!("remove"));
                obj.insert("removed_agent_name".into(), json!(target_member.agent_name));
                obj.insert("removed_title".into(), json!(target_member.title));
            }
            Ok(Json(value))
        }
        _ => Err(ApiError::bad_request(
            "action must be interrupt, pause, stop, resume, or remove",
        )),
    }
}

/// Remove an agent from a running team, closing its tab/pane while keeping the
/// rest of the team running. If the master is removed, another member is
/// promoted automatically.
async fn remove_team_agent(
    State(shared): State<std::sync::Arc<Shared>>,
    Path((team_id, chat_id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    remove_team_agent_impl(&shared, &team_id, &chat_id)
        .await
        .map(Json)
}

async fn remove_team_agent_impl(
    shared: &std::sync::Arc<Shared>,
    team_id: &str,
    chat_id: &str,
) -> Result<Value, ApiError> {
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    if !view.connected {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "roost_unavailable",
            view.error.unwrap_or_else(|| "Roost is not connected".into()),
        ));
    }
    let team = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        store
            .teams
            .get(team_id)
            .cloned()
            .ok_or_else(|| ApiError::not_found(format!("team {team_id} not found")))?
    };
    let (member_count, is_member) = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        let count = store
            .chats
            .values()
            .filter(|m| m.team_id.as_deref() == Some(team_id))
            .count();
        let is_member = store
            .chats
            .get(chat_id)
            .map(|m| m.team_id.as_deref() == Some(team_id))
            .unwrap_or(false);
        (count, is_member)
    };
    if !is_member {
        return Err(ApiError::not_found(format!(
            "agent {chat_id} is not part of team {team_id}"
        )));
    }
    if member_count <= 1 {
        return Err(ApiError::bad_request(
            "cannot remove the last agent from a team; close the chat instead",
        ));
    }
    let view_chat = view.find_chat(chat_id).cloned();
    if let Some(view_chat) = &view_chat {
        let result = shared.roost.close_tab(&view_chat.tab_id).await;
        if let Err(err) = result {
            if err.code != "tab_not_found" && err.code != "not_found" {
                return Err(ApiError::from(err));
            }
        }
    }
    let removed_agent_name = if let Some(name) = view_chat.as_ref().and_then(|c| c.agent_name.as_deref()) {
        remove_agent_skills(&shared.cfg.agent_skills_dir, name);
        sandbox::remove_agent_state(&shared.cfg, name);
        Some(name.to_string())
    } else {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        let name = store
            .chats
            .get(chat_id)
            .and_then(|m| m.agent_name.clone());
        if let Some(name) = &name {
            remove_agent_skills(&shared.cfg.agent_skills_dir, name);
            sandbox::remove_agent_state(&shared.cfg, name);
        }
        name
    };
    remove_chat_upload_dirs(&shared.cfg, removed_agent_name.as_deref(), chat_id);

    let promoted = {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        let removed = store.chats.remove(chat_id);
        let was_master = removed
            .as_ref()
            .and_then(|m| m.team_role.as_deref())
            == Some("master");
        let still_used = store
            .chats
            .values()
            .any(|m| m.team_id.as_deref() == Some(team_id));
        let promoted = if still_used && was_master {
            promote_team_master(&mut store, team_id, chat_id)
        } else {
            None
        };
        if !still_used {
            store.teams.remove(team_id);
        }
        persist_store(shared, &store);
        promoted
    };

    let (promoted_chat_id, promoted_agent_name) = match &promoted {
        Some((pid, name)) => (Some(pid.clone()), Some(name.clone())),
        None => (None, None),
    };
    Ok(json!({
        "ok": true,
        "team_id": team_id,
        "team_name": team.name,
        "removed_chat_id": chat_id,
        "promoted": promoted.as_ref().map(|(pid, name)| json!({
            "chat_id": pid,
            "pane_id": pid,
            "agent_name": name,
            "is_master": true,
            "role": "master",
        })),
        "promoted_chat_id": promoted_chat_id,
        "promoted_agent_name": promoted_agent_name,
    }))
}

fn constant_time_token_eq(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let a = a.as_bytes();
    let b = b.as_bytes();
    let mut diff = a.len() ^ b.len();
    let n = a.len().max(b.len());
    for i in 0..n {
        let av = a.get(i).copied().unwrap_or(0);
        let bv = b.get(i).copied().unwrap_or(0);
        diff |= (av ^ bv) as usize;
    }
    diff == 0
}

fn authenticate_team(
    shared: &Shared,
    headers: &HeaderMap,
) -> Result<(TeamMeta, String, ChatMeta), ApiError> {
    let token = headers
        .get("x-team-token")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::UNAUTHORIZED,
                "team_auth_required",
                "missing X-Team-Token header",
            )
        })?;
    let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    let (caller_pane_id, caller) = store
        .chats
        .iter()
        .find(|(_, meta)| {
            meta.team_member_token
                .as_deref()
                .map(|expected| constant_time_token_eq(expected, token))
                .unwrap_or(false)
        })
        .map(|(id, meta)| (id.clone(), meta.clone()))
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::UNAUTHORIZED,
                "team_auth_invalid",
                "unknown team token",
            )
        })?;
    let team_id = caller.team_id.clone().ok_or_else(|| {
        ApiError::new(
            StatusCode::UNAUTHORIZED,
            "team_auth_invalid",
            "token is not associated with a team",
        )
    })?;
    let team = store.teams.get(&team_id).cloned().ok_or_else(|| {
        ApiError::new(StatusCode::UNAUTHORIZED, "team_auth_invalid", "team not found")
    })?;
    Ok((team, caller_pane_id, caller))
}

#[derive(Debug, Clone)]
struct TeamMemberInfo {
    /// Pane id stored in state.json for this member.
    pane_id: String,
    /// Current live pane id in Roost when the member is running. This can
    /// differ from `pane_id` after a Roost restore/recreate remaps panes.
    live_pane_id: Option<String>,
    agent_name: String,
    title: String,
    role: String,
}

fn live_pane_for_member(
    view: &AppView,
    team_id: &str,
    pane_id: &str,
    agent_name: &str,
    title: &str,
) -> Option<String> {
    if view.find_chat(pane_id).is_some() {
        return Some(pane_id.to_string());
    }
    let team_matches = |chat: &ChatView| {
        chat.team_id
            .as_deref()
            .map_or(true, |chat_team| chat_team == team_id)
    };
    if let Some(chat) = view.chats.iter().filter(|c| team_matches(c)).find(|c| {
        c.agent_name
            .as_deref()
            .is_some_and(|name| name.eq_ignore_ascii_case(agent_name))
    }) {
        return Some(chat.pane_id.clone());
    }
    if !title.trim().is_empty() {
        let mut matches = view
            .chats
            .iter()
            .filter(|c| team_matches(c) && c.title.eq_ignore_ascii_case(title));
        if let Some(chat) = matches.next() {
            if matches.next().is_none() {
                return Some(chat.pane_id.clone());
            }
        }
    }
    None
}

fn team_members(shared: &Shared, team_id: &str) -> Vec<TeamMemberInfo> {
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    let mut members: Vec<TeamMemberInfo> = store
        .chats
        .iter()
        .filter(|(_, m)| m.team_id.as_deref() == Some(team_id))
        .map(|(pane_id, m)| {
            let agent_name = m.agent_name.clone().unwrap_or_else(|| pane_id.clone());
            let title = m.title.clone().unwrap_or_else(|| pane_id.clone());
            let live_pane_id = if view.find_chat(pane_id).is_some() {
                Some(pane_id.clone())
            } else {
                live_pane_for_member(&view, team_id, pane_id, &agent_name, &title)
            };
            TeamMemberInfo {
                pane_id: pane_id.clone(),
                live_pane_id,
                agent_name,
                title,
                role: m.team_role.clone().unwrap_or_else(|| "member".into()),
            }
        })
        .collect();
    // Never map two stored members onto the same live pane (for example a
    // dead member whose name was later reused by a newly spawned agent).
    let mut claimed: HashSet<String> = members
        .iter()
        .filter(|m| m.live_pane_id.as_deref() == Some(m.pane_id.as_str()))
        .map(|m| m.pane_id.clone())
        .collect();
    for m in members.iter_mut().filter(|m| m.live_pane_id.is_some()) {
        if m.live_pane_id.as_deref() == Some(m.pane_id.as_str()) {
            continue;
        }
        let claim = m
            .live_pane_id
            .as_ref()
            .is_some_and(|pane| claimed.insert(pane.clone()));
        if !claim {
            m.live_pane_id = None;
        }
    }
    members.sort_by(|a, b| {
        let a_master = a.role == "master";
        let b_master = b.role == "master";
        b_master.cmp(&a_master).then_with(|| a.title.cmp(&b.title))
    });
    members
}

/// Promote the oldest remaining member to master after the previous master was
/// removed. Returns (pane_id, agent_name) for the promoted member.
fn promote_team_master(
    store: &mut Store,
    team_id: &str,
    exclude_chat_id: &str,
) -> Option<(String, String)> {
    let mut candidates: Vec<(u64, String, String, String, Option<String>)> = store
        .chats
        .iter()
        .filter(|(pid, m)| {
            pid.as_str() != exclude_chat_id && m.team_id.as_deref() == Some(team_id)
        })
        .map(|(pid, m)| {
            (
                m.created_at,
                m.title.clone().unwrap_or_default(),
                m.agent_name.clone().unwrap_or_else(|| pid.clone()),
                pid.clone(),
                m.team_role.clone(),
            )
        })
        .collect();
    if let Some(existing) = candidates
        .iter()
        .find(|c| c.4.as_deref() == Some("master"))
    {
        return Some((existing.3.clone(), existing.2.clone()));
    }
    candidates.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.3.cmp(&b.3))
    });
    let (_, _, agent_name, pane_id, _) = candidates.into_iter().next()?;
    if let Some(meta) = store.chats.get_mut(&pane_id) {
        meta.team_role = Some("master".to_string());
    }
    Some((pane_id, agent_name))
}

async fn team_roster(
    State(shared): State<std::sync::Arc<Shared>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let (team, _caller_pane_id, _caller) = authenticate_team(&shared, &headers)?;
    let members = team_members(&shared, &team.id);
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    let (spawned_metas, master_skills, spawned_count) = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        let mut spawned_metas = std::collections::HashMap::new();
        for (pane_id, meta) in &store.chats {
            if meta.team_id.as_deref() == Some(team.id.as_str()) {
                spawned_metas.insert(pane_id.clone(), meta.spawned_by.clone());
            }
        }
        let master_skills = members
            .iter()
            .find(|m| m.role == "master")
            .and_then(|m| store.chats.get(&m.pane_id))
            .map(|m| m.skills.clone())
            .unwrap_or_default();
        let spawned_count = team_spawned_count(&store, &team.id);
        (spawned_metas, master_skills, spawned_count)
    };
    let management_enabled = team_management_enabled(&team, &master_skills);
    let agents: Vec<Value> = members
        .iter()
        .filter(|m| m.live_pane_id.is_some())
        .map(|m| {
            let live_pane_id = m.live_pane_id.as_deref().unwrap_or(&m.pane_id);
            let chat = view.find_chat(live_pane_id);
            json!({
                "agent_name": m.agent_name,
                "title": m.title,
                "role": m.role,
                "is_master": m.role == "master",
                "pane_id": live_pane_id,
                "spawned_by": spawned_metas.get(&m.pane_id).cloned().flatten(),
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
        "management": {
            "enabled": management_enabled,
            "skill": TEAM_MANAGEMENT_SKILL_ID,
            "max_spawned_agents": team.max_spawned_agents,
            "spawned_count": spawned_count,
            "remaining_spawns": (team.max_spawned_agents as usize).saturating_sub(spawned_count),
        },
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
    let (team, caller_pane_id, caller) = authenticate_team(&shared, &headers)?;
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    let members = team_members(&shared, &team.id);
    let caller_name = caller.agent_name.as_deref().unwrap_or("");
    if let Some(from_raw) = req.from.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        if !from_raw.eq_ignore_ascii_case(caller_name) && from_raw != caller_pane_id {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "team_identity_mismatch",
                "from does not match the authenticated team member",
            ));
        }
    }
    let sender = members
        .iter()
        .find(|m| {
            m.pane_id == caller_pane_id
                || (!caller_name.is_empty() && m.agent_name.eq_ignore_ascii_case(caller_name))
        })
        .cloned()
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::FORBIDDEN,
                "team_sender_unknown",
                "authenticated member is not part of this team",
            )
        })?;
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
    let sender_live_pane = sender
        .live_pane_id
        .clone()
        .unwrap_or_else(|| sender.pane_id.clone());
    let targets: Vec<TeamMemberInfo> = if target_raw == "*" {
        let mut seen: HashSet<String> = HashSet::from([sender_live_pane.clone()]);
        members
            .iter()
            .filter(|m| {
                m.live_pane_id
                    .as_deref()
                    .is_some_and(|pane_id| seen.insert(pane_id.to_string()))
            })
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
                    || m.live_pane_id.as_deref() == Some(target_raw)
            })
            .cloned()
            .collect()
    };
    if targets.is_empty() {
        return Err(ApiError::not_found(format!("team member {target_raw} not found")));
    }
    let mut delivered: Vec<Value> = Vec::new();
    for target in targets {
        let Some(live_pane_id) = target.live_pane_id.clone() else {
            delivered.push(json!({
                "to": target.agent_name,
                "pane_id": target.pane_id,
                "ok": false,
                "code": "agent_not_running",
                "error": format!("team member {} is not currently running", target.agent_name),
            }));
            continue;
        };
        if live_pane_id == sender_live_pane {
            delivered.push(json!({
                "to": target.agent_name,
                "pane_id": live_pane_id,
                "ok": false,
                "error": "cannot send a team message to yourself",
            }));
            continue;
        }
        let formatted = format!("[Team message from {}]\n{}", sender.agent_name, text);
        let target_hit = {
            let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
            store
                .chats
                .get(&target.pane_id)
                .and_then(|m| m.limit_hit.clone())
        };
        if let Some(hit) = target_hit {
            delivered.push(json!({
                "to": target.agent_name,
                "pane_id": live_pane_id,
                "ok": false,
                "code": "limit_reached",
                "error": limit_reached_error(&hit).message,
            }));
            continue;
        }
        let mut result = shared.roost.prompt_agent(&live_pane_id, &formatted).await;
        if let Err(err) = &result {
            if err.code == "agent_not_found" {
                let live_chat_name = view
                    .find_chat(&live_pane_id)
                    .and_then(|chat| chat.agent_name.clone());
                let fallback_name = live_chat_name.or_else(|| {
                    if target.agent_name.is_empty() {
                        None
                    } else {
                        Some(target.agent_name.clone())
                    }
                });
                if let Some(name) = fallback_name.filter(|name| name != &live_pane_id) {
                    result = shared.roost.prompt_agent(&name, &formatted).await;
                }
            }
        }
        match result {
            Ok(_) => delivered.push(json!({
                "to": target.agent_name,
                "pane_id": live_pane_id,
                "ok": true,
            })),
            Err(err) => delivered.push(json!({
                "to": target.agent_name,
                "pane_id": live_pane_id,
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

#[derive(Debug, Deserialize, Default)]
struct UpdateChatRequest {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    agent_name: Option<String>,
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    model_options: Option<ModelOptions>,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    system_prompt: Option<String>,
    #[serde(default)]
    skills: Option<Vec<String>>,
    #[serde(default)]
    skill_tools: Option<Vec<String>>,
    #[serde(default)]
    allow_skill_tools: Option<bool>,
    #[serde(default)]
    network: Option<NetworkPolicy>,
    #[serde(default)]
    network_policy: Option<String>,
    #[serde(default)]
    network_allow: Option<Vec<String>>,
    #[serde(default)]
    limits: Option<ExecutionLimits>,
}

async fn update_chat(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Json(req): Json<UpdateChatRequest>,
) -> Result<Json<Value>, ApiError> {
    let cfg = shared.cfg.clone();
    let chat = get_chat(&shared, &id)?;
    let current_meta = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        store
            .chats
            .get(&id)
            .cloned()
            .ok_or_else(|| ApiError::not_found("chat metadata not found"))?
    };

    let new_title = match &req.title {
        Some(raw) => {
            let title: String = raw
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
            shared.roost.rename_tab(&chat.tab_id, &title).await?;
            Some(title)
        }
        None => None,
    };

    let new_network = if let Some(net) = req.network.clone() {
        Some(net.normalized())
    } else if req.network_policy.is_some() || req.network_allow.is_some() {
        let mode = req
            .network_policy
            .as_deref()
            .map(normalize_policy_mode)
            .unwrap_or_else(|| current_meta.network.mode.clone());
        let allow = req
            .network_allow
            .clone()
            .unwrap_or_else(|| current_meta.network.allow.clone());
        Some(NetworkPolicy { mode, allow }.normalized())
    } else {
        None
    };

    let new_skills: Vec<String> = match req.skills.clone() {
        Some(selection) => resolve_skill_selection(&cfg, Some(selection))?
            .iter()
            .map(|s| s.id.clone())
            .collect(),
        None => current_meta.skills.clone(),
    };
    let new_skill_tools: Vec<String> = if let Some(list) = req.skill_tools.as_deref() {
        filter_skill_tools(&new_skills, list)
    } else if let Some(flag) = req.allow_skill_tools {
        if flag {
            new_skills.clone()
        } else {
            Vec::new()
        }
    } else {
        filter_skill_tools(&new_skills, &current_meta.skill_tools)
    };
    let new_allow_skill_tools = !new_skill_tools.is_empty();
    if req.skills.is_some()
        || req.skill_tools.is_some()
        || req.allow_skill_tools.is_some()
    {
        let agent_name = current_meta
            .agent_name
            .clone()
            .or_else(|| chat.agent_name.clone())
            .unwrap_or_else(|| id.clone());
        refresh_agent_skills_runtime(
            &cfg,
            &agent_name,
            &new_skills,
            &new_skill_tools,
        )
        .map_err(|e| {
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "skill_runtime_error",
                e,
            )
        })?;
    }

    let new_cwd: Option<Option<String>> = match req.cwd.as_ref() {
        Some(raw) => {
            let t = raw.trim();
            if t.is_empty() {
                Some(None)
            } else {
                let app_root = workspace_root(&cfg).to_string_lossy().to_string();
                let stored_root = {
                    let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
                    store.workspace_roots.get(&chat.workspace_id).cloned()
                };
                let workspace_root_path = stored_root.unwrap_or_else(|| {
                    sandbox::canonical_root(&cfg, chat.cwd.as_deref().unwrap_or(&cfg.default_cwd))
                });
                let workspace_root_path =
                    resolve_cwd_in_root(&workspace_root_path, &workspace_root_path, &app_root, false)
                        .unwrap_or_else(|_| app_root.clone());
                let cwd = validate_cwd_in_sandbox(&workspace_root_path, t)?;
                Some(Some(cwd.chars().take(400).collect()))
            }
        }
        None => None,
    };

    let mut updated_title = new_title.clone();
    let mut prompt_file_update: Option<(String, String)> = None;
    {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        let Some(meta) = store.chats.get_mut(&id) else {
            return Err(ApiError::not_found("chat metadata not found"));
        };
        if let Some(title) = new_title {
            meta.title = Some(title);
        }
        if let Some(raw_name) = &req.agent_name {
            let name = sanitize_team_text(raw_name, 32, false);
            if !name.is_empty() {
                meta.agent_name = Some(name);
            }
        }
        if let Some(provider) = &req.provider {
            let t = provider.trim();
            meta.provider = if t.is_empty() {
                None
            } else {
                Some(t.chars().take(120).collect())
            };
        }
        if let Some(model) = &req.model {
            let t = model.trim();
            meta.model = if t.is_empty() {
                None
            } else {
                Some(t.chars().take(160).collect())
            };
        }
        if let Some(options) = &req.model_options {
            meta.model_options = options.clone().normalized();
        }
        if let Some(cwd) = new_cwd.clone() {
            meta.cwd = cwd;
        }
        if let Some(prompt) = &req.system_prompt {
            let cleaned: String = prompt
                .chars()
                .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
                .take(2000)
                .collect();
            let trimmed = cleaned.trim();
            meta.system_prompt = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            };
            if let Some(agent_name) = meta.agent_name.clone() {
                prompt_file_update = Some((
                    agent_name,
                    meta.system_prompt.clone().unwrap_or_default(),
                ));
            }
        }
        meta.skills = new_skills;
        meta.skill_tools = new_skill_tools;
        meta.allow_skill_tools = new_allow_skill_tools;
        if let Some(net) = new_network {
            meta.network = net;
        }
        if let Some(limits) = req.limits {
            meta.limits = limits.normalized();
        }
        if updated_title.is_none() {
            updated_title = meta.title.clone();
        }
        persist_store(&shared, &store);
    }
    if let Some((agent_name, prompt)) = prompt_file_update {
        write_agent_system_prompt(&cfg.agent_skills_dir, &agent_name, &prompt)
            .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "system_prompt_error", e))?;
    }
    if let Some(cwd_update) = &new_cwd {
        let agent_name = current_meta
            .agent_name
            .clone()
            .or_else(|| chat.agent_name.clone())
            .unwrap_or_else(|| id.clone());
        let _ = patch_resume_script_cwd(
            &cfg.agent_skills_dir,
            &agent_name,
            cwd_update.as_deref().unwrap_or(""),
        );
    }
    Ok(Json(json!({
        "ok": true,
        "chat_id": id,
        "title": updated_title,
    })))
}

async fn delete_chat(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let chat = get_chat(&shared, &id)?;
    let result = match shared.roost.close_tab(&chat.tab_id).await {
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
    if let Some(name) = chat.agent_name.as_deref() {
        remove_agent_skills(&shared.cfg.agent_skills_dir, name);
        sandbox::remove_agent_state(&shared.cfg, name);
    }
    remove_chat_upload_dirs(&shared.cfg, chat.agent_name.as_deref(), &id);
    {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        let removed = store.chats.remove(&id);
        let removed_team = removed.as_ref().and_then(|m| m.team_id.clone());
        let was_master = removed
            .as_ref()
            .and_then(|m| m.team_role.as_deref())
            == Some("master");
        if let Some(team_id) = removed_team {
            let still_used = store.chats.values().any(|m| m.team_id.as_deref() == Some(team_id.as_str()));
            if !still_used {
                store.teams.remove(&team_id);
            } else if was_master {
                promote_team_master(&mut store, &team_id, &id);
            }
        }
        persist_store(&shared, &store);
    }
    Ok(Json(json!({"ok": true, "result": result})))
}

fn messages_payload(shared: &Shared, chat: &ChatView, id: &str, offset: usize) -> Value {
    let (summary, mut messages) = if let Some(path) = chat.session_path.as_deref() {
        shared.cache.messages_since(&PathBuf::from(path), offset)
    } else {
        (SessionSummary::default(), Vec::new())
    };
    let has_attachment_refs = messages.iter().any(|m| {
        m.role == "user"
            && (m.text.contains("<!-- stormo-attachments:")
                || m.text.contains("<!-- roost-chat-attachments:"))
    });
    if has_attachment_refs {
        let groups = {
            let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
            store
                .chats
                .get(id)
                .map(|m| m.attachment_groups.clone())
                .unwrap_or_default()
        };
        enrich_messages_with_attachments(&mut messages, id, &groups);
    }
    json!({
        "chat_id": id,
        "messages": messages,
        "offset": offset,
        "message_revision": chat.message_revision,
        "message_count": summary.message_count,
        "summary": summary,
        "session_path": chat.session_path,
        "has_session": chat.has_session,
        "status": chat.status,
        "status_label": chat.status_label,
        "title": chat.title,
    })
}

#[derive(Debug, Deserialize, Default)]
struct MessagesQuery {
    #[serde(default)]
    offset: Option<usize>,
}

async fn get_messages(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Query(query): Query<MessagesQuery>,
) -> Result<Json<Value>, ApiError> {
    let chat = get_chat(&shared, &id)?;
    let offset = query.offset.unwrap_or(0);
    Ok(Json(messages_payload(&shared, &chat, &id, offset)))
}

/// Per-chat SSE stream for monitoring a conversation.
///
/// Events:
/// - `snapshot`: initial message payload (same shape as `GET /api/chats/{id}/messages`).
/// - `chat`: chat metadata/status changed, payload `{chat_id, chat}`.
/// - `messages`: conversation changed, payload same as `GET /api/chats/{id}/messages`.
///   The SSE event id is the chat's `message_revision`.
/// - `deleted`: the chat disappeared (workspace/chat closed).
async fn chat_events(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let Ok(sse_permit) = shared.sse_slots.clone().try_acquire_owned() else {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "too_many_sse_connections",
            "too many event streams are already open",
        ));
    };
    let initial_chat = get_chat(&shared, &id)?;
    let initial_payload = messages_payload(&shared, &initial_chat, &id, 0);
    let mut rx = shared.tx.subscribe();
    let (tx, sse_rx) = mpsc::channel::<Result<Event, Infallible>>(64);

    if let Ok(event) = Event::default()
        .event("snapshot")
        .id(initial_chat.message_revision.clone())
        .json_data(&initial_payload)
    {
        let _ = tx.try_send(Ok(event));
    }

    tokio::spawn(async move {
        let _sse_permit = sse_permit;
        let mut last_chat = initial_chat;
        loop {
            let view = match rx.recv().await {
                Ok(view) => view,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    // Resync from the latest snapshot so a fast conversation does not
                    // miss its final revision after lagging.
                    shared.view.read().unwrap_or_else(|e| e.into_inner()).clone()
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            };
            if !view.connected {
                if let Ok(event) = Event::default().event("state").json_data(json!({
                    "chat_id": id,
                    "connected": false,
                    "error": view.error,
                })) {
                    if tx.send(Ok(event)).await.is_err() {
                        break;
                    }
                }
                continue;
            }
            let Some(chat) = view.find_chat(&id).cloned() else {
                if let Ok(event) = Event::default()
                    .event("deleted")
                    .json_data(json!({"chat_id": id, "deleted": true}))
                {
                    let _ = tx.send(Ok(event)).await;
                }
                break;
            };
            if chat == last_chat {
                continue;
            }
            let messages_changed = chat.message_revision != last_chat.message_revision
                || chat.session_path != last_chat.session_path
                || chat.has_session != last_chat.has_session;
            if let Ok(event) = Event::default()
                .event("chat")
                .json_data(json!({"chat_id": id, "chat": chat}))
            {
                if tx.send(Ok(event)).await.is_err() {
                    break;
                }
            }
            if messages_changed {
                let payload = messages_payload(&shared, &chat, &id, 0);
                if let Ok(event) = Event::default()
                    .event("messages")
                    .id(chat.message_revision.clone())
                    .json_data(&payload)
                {
                    if tx.send(Ok(event)).await.is_err() {
                        break;
                    }
                }
            }
            last_chat = chat;
        }
    });

    Ok(Sse::new(ReceiverStream::new(sse_rx))
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(15))))
}

#[derive(Debug, Deserialize, Default)]
struct IncomingAttachment {
    #[serde(default)]
    filename: Option<String>,
    #[serde(default)]
    mime_type: Option<String>,
    #[serde(default)]
    data_base64: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct SendMessageRequest {
    #[serde(default)]
    text: String,
    #[serde(default)]
    attachments: Vec<IncomingAttachment>,
}

const MAX_IMAGE_ATTACHMENTS: usize = 8;
const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;

fn sniff_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        return Some("image/png");
    }
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some("image/jpeg");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("image/gif");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    if bytes.starts_with(b"BM") {
        return Some("image/bmp");
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" && (&bytes[8..12] == b"avif" || &bytes[8..12] == b"avis") {
        return Some("image/avif");
    }
    None
}

fn decode_base64_image(raw: &str) -> Result<Vec<u8>, ApiError> {
    let trimmed = raw.trim();
    let payload = if let Some(rest) = trimmed.strip_prefix("data:") {
        rest.split_once(',')
            .map(|(_, data)| data)
            .ok_or_else(|| ApiError::bad_request("invalid data URL attachment"))?
    } else {
        trimmed
    };
    base64::engine::general_purpose::STANDARD
        .decode(payload)
        .map_err(|_| ApiError::bad_request("attachment is not valid base64 image data"))
}

fn workspace_root(cfg: &Config) -> PathBuf {
    PathBuf::from(&cfg.default_cwd)
}

fn chat_upload_dir(cfg: &Config, key: &str) -> PathBuf {
    workspace_root(cfg)
        .join(".stormo-uploads")
        .join(sandbox::safe_upload_key(key))
}

fn remove_chat_upload_dirs(cfg: &Config, agent_name: Option<&str>, chat_id: &str) {
    let mut keys: Vec<String> = Vec::new();
    keys.push(chat_id.to_string());
    if let Some(name) = agent_name.filter(|n| !n.trim().is_empty()) {
        keys.push(name.to_string());
    }
    for key in keys {
        let _ = std::fs::remove_dir_all(chat_upload_dir(cfg, &key));
    }
}

fn image_response(bytes: Vec<u8>, mime: &str) -> Response {
    let mut headers = HeaderMap::new();
    if let Ok(value) = header::HeaderValue::from_str(mime) {
        headers.insert(header::CONTENT_TYPE, value);
    }
    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("private, max-age=3600"),
    );
    (headers, bytes).into_response()
}

fn attachment_image_url(chat_id: &str, group_id: &str, index: usize) -> String {
    format!(
        "/api/chats/{}/attachments/{}/{}",
        chat_id.replace('%', "%25"),
        group_id,
        index
    )
}

fn enrich_messages_with_attachments(
    messages: &mut [crate::pi_session::ChatMessage],
    chat_id: &str,
    groups: &[AttachmentGroup],
) {
    const PREFIXES: [&str; 2] = [
        "<!-- stormo-attachments:",
        "<!-- roost-chat-attachments:",
    ];
    for msg in messages.iter_mut() {
        if msg.role != "user" {
            continue;
        }
        let Some((start, prefix_len)) = PREFIXES
            .iter()
            .find_map(|prefix| msg.text.find(prefix).map(|start| (start, prefix.len())))
        else {
            continue;
        };
        let after_prefix = start + prefix_len;
        let Some(rel_end) = msg.text[after_prefix..].find("-->") else {
            continue;
        };
        let group_id = msg.text[after_prefix..after_prefix + rel_end].trim().to_string();
        let end = after_prefix + rel_end + 3;
        let before = msg.text[..start].trim_end();
        let after = msg.text[end..].trim_start();
        msg.text = if after.is_empty() {
            before.to_string()
        } else if before.is_empty() {
            after.to_string()
        } else {
            format!("{before}\n{after}")
        };
        if let Some(group) = groups.iter().find(|g| g.id == group_id) {
            for (idx, file) in group.files.iter().enumerate() {
                msg.images.push(ImageAttachmentView {
                    mime_type: file.mime.clone(),
                    data: None,
                    url: Some(attachment_image_url(chat_id, &group.id, idx)),
                    name: Some(file.name.clone()),
                });
            }
        }
    }
}

async fn send_message(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Json(req): Json<SendMessageRequest>,
) -> Result<Json<Value>, ApiError> {
    let text = req.text.trim_end().to_string();
    if text.trim().is_empty() && req.attachments.is_empty() {
        return Err(ApiError::bad_request("message cannot be empty"));
    }
    if req.attachments.len() > MAX_IMAGE_ATTACHMENTS {
        return Err(ApiError::bad_request(format!(
            "too many image attachments (max {MAX_IMAGE_ATTACHMENTS})"
        )));
    }
    let chat = get_chat(&shared, &id)?;
    ensure_chat_not_limited(&shared, &id)?;
    if chat.agent_name.is_none() && chat.agent_kind.is_none() {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "agent_not_running",
            "No agent is running in this chat",
        ));
    }

    let cfg = shared.cfg.clone();
    let group_id = uuid::Uuid::new_v4().simple().to_string()[..12].to_string();
    let upload_key = chat
        .agent_name
        .clone()
        .filter(|name| !name.trim().is_empty())
        .or_else(|| {
            let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
            store
                .chats
                .get(&id)
                .and_then(|m| m.agent_name.clone())
                .filter(|name| !name.trim().is_empty())
        })
        .unwrap_or_else(|| id.clone());
    let upload_dir = chat_upload_dir(&cfg, &upload_key);
    let mut group_files: Vec<AttachmentFile> = Vec::new();
    let mut written_paths: Vec<PathBuf> = Vec::new();
    if !req.attachments.is_empty() {
        std::fs::create_dir_all(&upload_dir).map_err(|e| {
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "attachment_write_failed",
                format!("failed to create attachment directory: {e}"),
            )
        })?;
    }
    for (idx, att) in req.attachments.iter().enumerate() {
        let raw = att
            .data_base64
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ApiError::bad_request("attachment data_base64 is required"))?;
        let bytes = decode_base64_image(raw)?;
        if bytes.is_empty() {
            return Err(ApiError::bad_request("attachment image is empty"));
        }
        if bytes.len() > MAX_IMAGE_BYTES {
            return Err(ApiError::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "payload_too_large",
                format!("attachment image is larger than {} MB", MAX_IMAGE_BYTES / (1024 * 1024)),
            ));
        }
        let declared_mime = match att.mime_type.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(m) => Some(
                normalize_image_mime(m)
                    .ok_or_else(|| ApiError::bad_request("unsupported attachment image type (jpeg, png, gif, webp, bmp, avif allowed)"))?,
            ),
            None => None,
        };
        let sniffed = sniff_image_mime(&bytes);
        let mime = match (sniffed, declared_mime) {
            (Some(s), _) => s.to_string(),
            (None, Some(d)) => d,
            (None, None) => {
                return Err(ApiError::bad_request(
                    "unsupported attachment image type (jpeg, png, gif, webp, bmp, avif allowed)",
                ))
            }
        };
        let ext = extension_for_image_mime(&mime);
        let safe_chat = sandbox::safe_upload_key(&upload_key);
        let stored_name = format!("{group_id}-{idx}.{ext}");
        let abs_path = upload_dir.join(&stored_name);
        std::fs::write(&abs_path, &bytes).map_err(|e| {
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "attachment_write_failed",
                format!("failed to write attachment: {e}"),
            )
        })?;
        written_paths.push(abs_path);
        let original_name = att
            .filename
            .as_deref()
            .map(|n| n.chars().filter(|c| !c.is_control()).collect::<String>())
            .map(|n| n.trim().chars().take(160).collect::<String>())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| format!("image-{}.{}", idx + 1, ext));
        let rel_path = format!(
            "{}/.stormo-uploads/{}/{}",
            cfg.default_cwd.trim_end_matches('/'),
            safe_chat,
            stored_name
        );
        group_files.push(AttachmentFile {
            name: original_name,
            path: rel_path,
            mime,
        });
    }

    let mut prompt = text.trim_end().to_string();
    if !group_files.is_empty() {
        if !prompt.is_empty() {
            prompt.push_str("\n\n");
        }
        prompt.push_str("[Attached image(s) — use the read tool to view these local files:]\n");
        for file in &group_files {
            prompt.push_str(&format!("- {} ({})\n", file.path, file.mime));
        }
        prompt.push_str(&format!("<!-- stormo-attachments:{} -->", group_id));
    }

    let exited = chat.status == "exited";
    if exited {
        let context = chat_crash_context(&chat);
        prompt = user_recovery_prompt(context.as_deref(), &prompt);
    }
    let result = async {
        if exited {
            ensure_agent_restarted(&shared, &chat).await?;
            return shared
                .roost
                .prompt_agent(&chat.pane_id, &prompt)
                .await
                .map_err(ApiError::from);
        }
        match shared.roost.prompt_agent(&chat.pane_id, &prompt).await {
            Ok(value) => Ok(value),
            Err(err) if err.code == "agent_not_running" => {
                let context = roost_agent_crash_context(&shared, &chat.pane_id).await;
                let resumed_prompt = user_recovery_prompt(context.as_deref(), &prompt);
                ensure_agent_restarted(&shared, &chat).await?;
                shared
                    .roost
                    .prompt_agent(&chat.pane_id, &resumed_prompt)
                    .await
                    .map_err(ApiError::from)
            }
            Err(err) => Err(ApiError::from(err)),
        }
    }
    .await;
    let result = match result {
        Ok(v) => v,
        Err(err) => {
            for path in written_paths {
                let _ = std::fs::remove_file(path);
            }
            return Err(err);
        }
    };

    if !group_files.is_empty() {
        let mut store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(meta) = store.chats.get_mut(&id) {
            meta.attachment_groups.push(AttachmentGroup {
                id: group_id,
                files: group_files.clone(),
            });
        }
        store.save(&cfg.data_dir.join("state.json"));
    }
    set_chat_restore_state(&shared, &id, "active");
    Ok(Json(json!({
        "ok": true,
        "result": result,
        "attachments": group_files.len(),
    })))
}

async fn get_attachment(
    State(shared): State<std::sync::Arc<Shared>>,
    Path((id, group, index)): Path<(String, String, usize)>,
) -> Result<Response, ApiError> {
    let groups = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        store
            .chats
            .get(&id)
            .map(|m| m.attachment_groups.clone())
            .unwrap_or_default()
    };
    let group = groups
        .iter()
        .find(|g| g.id == group)
        .ok_or_else(|| ApiError::not_found("attachment group not found"))?;
    let file = group
        .files
        .get(index)
        .ok_or_else(|| ApiError::not_found("attachment not found"))?;
    let root = std::fs::canonicalize(workspace_root(&shared.cfg))
        .unwrap_or_else(|_| workspace_root(&shared.cfg));
    let path = std::fs::canonicalize(&file.path)
        .map_err(|_| ApiError::not_found("attachment file not found"))?;
    if !path.starts_with(&root) {
        return Err(ApiError::bad_request("attachment path is outside the workspace"));
    }
    let bytes = std::fs::read(&path)
        .map_err(|_| ApiError::not_found("attachment file not found"))?;
    Ok(image_response(bytes, &file.mime))
}

#[derive(Debug, Deserialize, Default)]
struct WorkspaceImageQuery {
    #[serde(default)]
    path: Option<String>,
}

async fn get_workspace_image(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Query(q): Query<WorkspaceImageQuery>,
) -> Result<Response, ApiError> {
    let _chat = get_chat(&shared, &id)?;
    let requested = q.path.unwrap_or_default().trim().to_string();
    if requested.is_empty() || requested.contains('\0') {
        return Err(ApiError::bad_request("query parameter 'path' is required"));
    }
    let root = std::fs::canonicalize(workspace_root(&shared.cfg))
        .unwrap_or_else(|_| workspace_root(&shared.cfg));
    let candidate = if requested.starts_with('/') {
        PathBuf::from(&requested)
    } else {
        root.join(&requested)
    };
    let canonical = std::fs::canonicalize(&candidate)
        .map_err(|_| ApiError::not_found("image file not found"))?;
    if !canonical.starts_with(&root) {
        return Err(ApiError::bad_request("path is outside the workspace"));
    }
    let meta = std::fs::metadata(&canonical)
        .map_err(|_| ApiError::not_found("image file not found"))?;
    if !meta.is_file() {
        return Err(ApiError::bad_request("path is not a regular file"));
    }
    if meta.len() > 25 * 1024 * 1024 {
        return Err(ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "payload_too_large",
            "image is larger than 25 MB",
        ));
    }
    let bytes = std::fs::read(&canonical)
        .map_err(|_| ApiError::not_found("image file not found"))?;
    let ext_mime = canonical
        .to_str()
        .and_then(mime_from_image_extension);
    let mime = sniff_image_mime(&bytes)
        .or(ext_mime)
        .ok_or_else(|| ApiError::bad_request("unsupported image file type"))?;
    Ok(image_response(bytes, mime))
}

const MAX_WORKSPACE_DOWNLOAD_BYTES: u64 = 200 * 1024 * 1024;
const MAX_WORKSPACE_VIEW_BYTES: u64 = 50 * 1024 * 1024;
const MAX_WORKSPACE_ARCHIVE_FILES: usize = 2000;
const MAX_WORKSPACE_ARCHIVE_BYTES: u64 = 200 * 1024 * 1024;
const MAX_WORKSPACE_LIST_ENTRIES: usize = 2000;

#[derive(Debug, Deserialize, Default)]
struct WorkspaceFileQuery {
    #[serde(default)]
    path: Option<String>,
}

/// Resolve the session workspace root (always the app workspace) and the
/// session's working directory, constrained to stay inside the workspace.
fn resolve_chat_workspace(
    cfg: &Config,
    chat: &ChatView,
) -> Result<(PathBuf, PathBuf), ApiError> {
    let root_raw = workspace_root(cfg);
    let root = std::fs::canonicalize(&root_raw).unwrap_or(root_raw);
    let mut base = root.clone();
    if let Some(cwd) = chat
        .cwd
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let candidate = if cwd.starts_with('/') {
            PathBuf::from(cwd)
        } else {
            root.join(cwd)
        };
        let canonical = std::fs::canonicalize(&candidate).map_err(|_| {
            ApiError::not_found(format!("session working directory '{cwd}' was not found"))
        })?;
        if !canonical.starts_with(&root) {
            return Err(ApiError::bad_request(format!(
                "session working directory '{cwd}' is outside the workspace root"
            )));
        }
        if !canonical.is_dir() {
            return Err(ApiError::bad_request(format!(
                "session working directory '{cwd}' is not a directory"
            )));
        }
        base = canonical;
    }
    Ok((root, base))
}

fn sanitize_relative_workspace_path(raw: &str) -> Result<PathBuf, ApiError> {
    if raw.contains('\0') {
        return Err(ApiError::bad_request("invalid path"));
    }
    let mut clean = PathBuf::new();
    for part in raw.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(ApiError::bad_request("path is outside the session workspace"));
        }
        clean.push(part);
    }
    Ok(clean)
}

fn resolve_session_workspace_path(
    base: &FsPath,
    requested: &str,
) -> Result<(PathBuf, PathBuf), ApiError> {
    let rel = sanitize_relative_workspace_path(requested)?;
    let candidate = if rel.as_os_str().is_empty() {
        base.to_path_buf()
    } else {
        base.join(&rel)
    };
    let canonical = std::fs::canonicalize(&candidate)
        .map_err(|_| ApiError::not_found("file or directory not found"))?;
    if !canonical.starts_with(base) {
        return Err(ApiError::bad_request("path is outside the session workspace"));
    }
    let rel_canonical = canonical
        .strip_prefix(base)
        .map(FsPath::to_path_buf)
        .unwrap_or_default();
    Ok((canonical, rel_canonical))
}

fn relative_path_string(path: &FsPath) -> String {
    path.components()
        .filter_map(|c| match c {
            std::path::Component::Normal(part) => Some(part.to_string_lossy().to_string()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn header_value(raw: &str) -> Option<header::HeaderValue> {
    header::HeaderValue::from_str(raw).ok()
}

fn content_disposition(disposition: &str, filename: &str) -> String {
    let fallback: String = filename
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let fallback = if fallback.trim_matches('_').is_empty() {
        "download".to_string()
    } else {
        fallback
    };
    let mut encoded = String::new();
    for byte in filename.as_bytes() {
        let c = *byte as char;
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '~') {
            encoded.push(c);
        } else {
            encoded.push_str(&format!("%{:02X}", byte));
        }
    }
    format!(
        "{}; filename=\"{}\"; filename*=UTF-8''{}",
        disposition, fallback, encoded
    )
}

fn modified_ms(meta: &std::fs::Metadata) -> Option<u64> {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
}

async fn list_chat_files(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Query(q): Query<WorkspaceFileQuery>,
) -> Result<Json<Value>, ApiError> {
    let chat = get_chat(&shared, &id)?;
    let (_root, base) = resolve_chat_workspace(&shared.cfg, &chat)?;
    let requested = q.path.unwrap_or_default();
    let (dir, rel_dir) = resolve_session_workspace_path(&base, &requested)?;
    let dir_meta = std::fs::metadata(&dir)
        .map_err(|_| ApiError::not_found("directory not found"))?;
    if !dir_meta.is_dir() {
        return Err(ApiError::bad_request("path is not a directory"));
    }

    let mut entries: Vec<Value> = Vec::new();
    let mut truncated = false;
    let read_dir = std::fs::read_dir(&dir)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "files_read_failed", format!("failed to read directory: {e}")))?;
    for item in read_dir {
        if entries.len() >= MAX_WORKSPACE_LIST_ENTRIES {
            truncated = true;
            break;
        }
        let Ok(entry) = item else { continue };
        let name = entry.file_name().to_string_lossy().to_string();
        if name.is_empty() || name == "." || name == ".." {
            continue;
        }
        let path = entry.path();
        let Ok(canonical) = std::fs::canonicalize(&path) else {
            continue;
        };
        if !canonical.starts_with(&base) {
            continue;
        }
        let Ok(meta) = std::fs::metadata(&canonical) else {
            continue;
        };
        let is_dir = meta.is_dir();
        if !is_dir && !meta.is_file() {
            continue;
        }
        let rel = if rel_dir.as_os_str().is_empty() {
            PathBuf::from(&name)
        } else {
            rel_dir.join(&name)
        };
        entries.push(json!({
            "name": name,
            "path": relative_path_string(&rel),
            "is_dir": is_dir,
            "size": if is_dir { 0 } else { meta.len() },
            "modified_ms": modified_ms(&meta),
        }));
    }
    entries.sort_by(|a, b| {
        let a_dir = a.get("is_dir").and_then(Value::as_bool).unwrap_or(false);
        let b_dir = b.get("is_dir").and_then(Value::as_bool).unwrap_or(false);
        b_dir
            .cmp(&a_dir)
            .then_with(|| {
                let an = a.get("name").and_then(Value::as_str).unwrap_or("").to_lowercase();
                let bn = b.get("name").and_then(Value::as_str).unwrap_or("").to_lowercase();
                an.cmp(&bn)
            })
    });

    let rel_dir_string = relative_path_string(&rel_dir);
    let parent = if rel_dir.as_os_str().is_empty() {
        None
    } else {
        let mut parent_rel = rel_dir.clone();
        parent_rel.pop();
        Some(relative_path_string(&parent_rel))
    };
    Ok(Json(json!({
        "chat_id": chat.id,
        "cwd": chat.cwd,
        "root": base.to_string_lossy(),
        "path": rel_dir_string,
        "parent": parent,
        "entries": entries,
        "truncated": truncated,
    })))
}

fn inline_text_extension(path: &str) -> bool {
    let ext = FsPath::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "md" | "markdown"
            | "txt"
            | "json"
            | "yaml"
            | "yml"
            | "toml"
            | "xml"
            | "csv"
            | "tsv"
            | "log"
            | "js"
            | "mjs"
            | "ts"
            | "jsx"
            | "tsx"
            | "css"
            | "html"
            | "htm"
            | "rs"
            | "py"
            | "go"
            | "java"
            | "c"
            | "cpp"
            | "h"
            | "hpp"
            | "sh"
            | "sql"
            | "ini"
            | "conf"
            | "env"
    )
}

fn inline_file_mime(path: &str) -> &'static str {
    if let Some(mime) = mime_from_image_extension(path) {
        return mime;
    }
    if inline_text_extension(path) {
        return "text/plain; charset=utf-8";
    }
    "application/octet-stream"
}

async fn view_chat_file(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Query(q): Query<WorkspaceFileQuery>,
) -> Result<Response, ApiError> {
    let chat = get_chat(&shared, &id)?;
    let (_root, base) = resolve_chat_workspace(&shared.cfg, &chat)?;
    let requested = q.path.unwrap_or_default();
    if requested.trim().is_empty() {
        return Err(ApiError::bad_request("query parameter 'path' is required"));
    }
    let (file, _rel) = resolve_session_workspace_path(&base, &requested)?;
    let meta = std::fs::metadata(&file)
        .map_err(|_| ApiError::not_found("file not found"))?;
    if !meta.is_file() {
        return Err(ApiError::bad_request("path is not a regular file"));
    }
    if meta.len() > MAX_WORKSPACE_VIEW_BYTES {
        return Err(ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "payload_too_large",
            "file is larger than 50 MB",
        ));
    }
    let bytes = tokio::fs::read(&file)
        .await
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "file_read_failed", format!("failed to read file: {e}")))?;
    let filename = file
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
    let mime = inline_file_mime(&filename);
    let mut headers = HeaderMap::new();
    if let Some(value) = header_value(mime) {
        headers.insert(header::CONTENT_TYPE, value);
    }
    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    if let Some(value) = header_value(&content_disposition("inline", &filename)) {
        headers.insert(header::CONTENT_DISPOSITION, value);
    }
    Ok((headers, bytes).into_response())
}

async fn download_chat_file(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Query(q): Query<WorkspaceFileQuery>,
) -> Result<Response, ApiError> {
    let chat = get_chat(&shared, &id)?;
    let (_root, base) = resolve_chat_workspace(&shared.cfg, &chat)?;
    let requested = q.path.unwrap_or_default();
    if requested.trim().is_empty() {
        return Err(ApiError::bad_request("query parameter 'path' is required"));
    }
    let (file, _rel) = resolve_session_workspace_path(&base, &requested)?;
    let meta = std::fs::metadata(&file)
        .map_err(|_| ApiError::not_found("file not found"))?;
    if !meta.is_file() {
        return Err(ApiError::bad_request("path is not a regular file"));
    }
    if meta.len() > MAX_WORKSPACE_DOWNLOAD_BYTES {
        return Err(ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "payload_too_large",
            "file is larger than 200 MB",
        ));
    }
    let bytes = tokio::fs::read(&file)
        .await
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "file_read_failed", format!("failed to read file: {e}")))?;
    let filename = file
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "download".to_string());
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/octet-stream"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    if let Some(value) = header_value(&content_disposition("attachment", &filename)) {
        headers.insert(header::CONTENT_DISPOSITION, value);
    }
    Ok((headers, bytes).into_response())
}

struct ArchiveFile {
    abs: PathBuf,
    rel: String,
}

fn collect_archive_files(
    dir: &FsPath,
    prefix: &str,
    files: &mut Vec<ArchiveFile>,
    total_bytes: &mut u64,
) -> Result<(), ApiError> {
    let read_dir = std::fs::read_dir(dir).map_err(|e| {
        ApiError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "files_read_failed",
            format!("failed to read directory: {e}"),
        )
    })?;
    for item in read_dir {
        let Ok(entry) = item else { continue };
        let name = entry.file_name().to_string_lossy().to_string();
        if name.is_empty() || name == "." || name == ".." {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        let file_type = meta.file_type();
        if file_type.is_symlink() {
            continue;
        }
        let rel = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        if file_type.is_dir() {
            collect_archive_files(&path, &rel, files, total_bytes)?;
        } else if file_type.is_file() {
            if files.len() >= MAX_WORKSPACE_ARCHIVE_FILES {
                return Err(ApiError::new(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "payload_too_large",
                    format!("folder contains more than {MAX_WORKSPACE_ARCHIVE_FILES} files"),
                ));
            }
            *total_bytes = total_bytes.saturating_add(meta.len());
            if *total_bytes > MAX_WORKSPACE_ARCHIVE_BYTES {
                return Err(ApiError::new(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "payload_too_large",
                    "folder is larger than 200 MB",
                ));
            }
            files.push(ArchiveFile { abs: path, rel });
        }
    }
    Ok(())
}

fn build_workspace_archive(files: &[ArchiveFile]) -> Result<Vec<u8>, String> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for file in files {
            writer
                .start_file(file.rel.as_str(), options)
                .map_err(|e| format!("failed to build archive: {e}"))?;
            let mut reader = std::fs::File::open(&file.abs)
                .map_err(|e| format!("failed to open {}: {e}", file.rel))?;
            std::io::copy(&mut reader, &mut writer)
                .map_err(|e| format!("failed to archive {}: {e}", file.rel))?;
        }
        writer
            .finish()
            .map_err(|e| format!("failed to finish archive: {e}"))?;
    }
    Ok(cursor.into_inner())
}

async fn download_chat_files_archive(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
    Query(q): Query<WorkspaceFileQuery>,
) -> Result<Response, ApiError> {
    let chat = get_chat(&shared, &id)?;
    let (_root, base) = resolve_chat_workspace(&shared.cfg, &chat)?;
    let requested = q.path.unwrap_or_default();
    let (dir, rel_dir) = resolve_session_workspace_path(&base, &requested)?;
    let meta = std::fs::metadata(&dir)
        .map_err(|_| ApiError::not_found("directory not found"))?;
    if !meta.is_dir() {
        return Err(ApiError::bad_request("path is not a directory"));
    }
    let mut files = Vec::new();
    let mut total_bytes = 0u64;
    collect_archive_files(&dir, "", &mut files, &mut total_bytes)?;
    files.sort_by(|a, b| a.rel.cmp(&b.rel));
    let zip_bytes = tokio::task::spawn_blocking(move || build_workspace_archive(&files))
        .await
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "archive_failed", format!("failed to build archive: {e}")))?
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "archive_failed", e))?;

    let folder_name = if rel_dir.as_os_str().is_empty() {
        format!("{}-files", safe_filename_part(&chat.title))
    } else {
        dir.file_name()
            .map(|n| safe_filename_part(&n.to_string_lossy()))
            .unwrap_or_else(|| "files".to_string())
    };
    let filename = format!("{folder_name}.zip");
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/zip"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    if let Some(value) = header_value(&content_disposition("attachment", &filename)) {
        headers.insert(header::CONTENT_DISPOSITION, value);
    }
    Ok((headers, zip_bytes).into_response())
}

async fn pause_chat(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let chat = get_chat(&shared, &id)?;
    let result = shared
        .roost
        .send_keys(&chat.pane_id, vec!["esc".into()])
        .await?;
    set_chat_restore_state(&shared, &id, "interrupted");
    Ok(Json(json!({"ok": true, "action": "pause", "result": result})))
}

async fn resume_chat(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let chat = get_chat(&shared, &id)?;
    let result = resume_chat_impl(&shared, &chat).await?;
    Ok(Json(json!({"ok": true, "action": "resume", "result": result})))
}

fn limit_reached_error(hit: &LimitHit) -> ApiError {
    let what = match hit.kind.as_str() {
        "execution_time" => format!("max execution time ({}s)", hit.limit),
        "input_tokens" => format!("max input tokens ({})", hit.limit),
        "output_tokens" => format!("max output tokens ({})", hit.limit),
        other => format!("{other} limit ({})", hit.limit),
    };
    ApiError::new(
        StatusCode::CONFLICT,
        "limit_reached",
        format!("agent stopped: {what} reached (observed {})", hit.observed),
    )
}

fn ensure_chat_not_limited(shared: &Shared, id: &str) -> Result<(), ApiError> {
    let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(hit) = store.chats.get(id).and_then(|m| m.limit_hit.as_ref()) {
        return Err(limit_reached_error(hit));
    }
    Ok(())
}

fn get_team_chats(shared: &Shared, team_id: &str) -> Result<Vec<ChatView>, ApiError> {
    let view = shared.view.read().unwrap_or_else(|e| e.into_inner()).clone();
    if !view.connected {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "roost_unavailable",
            view.error.unwrap_or_else(|| "Roost is not connected".into()),
        ));
    }
    let chats: Vec<ChatView> = view
        .chats
        .iter()
        .filter(|c| c.team_id.as_deref() == Some(team_id))
        .cloned()
        .collect();
    if chats.is_empty() {
        return Err(ApiError::not_found(format!("team {team_id} not found")));
    }
    Ok(chats)
}

async fn pause_team(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let chats = get_team_chats(&shared, &id)?;
    let mut results = Vec::new();
    let mut first_error: Option<RoostError> = None;
    let mut failed = 0usize;
    for chat in &chats {
        match shared
            .roost
            .send_keys(&chat.pane_id, vec!["esc".into()])
            .await
        {
            Ok(result) => {
                set_chat_restore_state(&shared, &chat.id, "interrupted");
                results.push(json!({"chat_id": chat.id, "ok": true, "result": result}));
            }
            Err(err) => {
                failed += 1;
                results.push(json!({"chat_id": chat.id, "ok": false, "error": err.to_string()}));
                if first_error.is_none() {
                    first_error = Some(err);
                }
            }
        }
    }
    if failed == chats.len() {
        if let Some(err) = first_error {
            return Err(ApiError::from(err));
        }
    }
    Ok(Json(json!({
        "ok": failed == 0,
        "action": "pause",
        "team_id": id,
        "agents": results,
    })))
}

async fn resume_team(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let chats = get_team_chats(&shared, &id)?;
    let paused: Vec<ChatView> = chats
        .iter()
        .filter(|c| {
            c.limit_hit.is_none()
                && c.restore_state.as_deref() != Some("canceled")
                && (c.restore_state.as_deref() == Some("interrupted")
                    || ((c.has_session || c.status == "exited")
                        && !matches!(c.status.as_str(), "working" | "starting")))
        })
        .cloned()
        .collect();
    if paused.is_empty() {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "nothing_paused",
            format!("team {id} has no paused agents to resume"),
        ));
    }
    let mut results = Vec::new();
    let mut first_error: Option<ApiError> = None;
    let mut failed = 0usize;
    for chat in &paused {
        match resume_chat_impl(&shared, chat).await {
            Ok(result) => {
                results.push(json!({"chat_id": chat.id, "ok": true, "result": result}));
            }
            Err(err) => {
                failed += 1;
                results.push(json!({
                    "chat_id": chat.id,
                    "ok": false,
                    "code": err.code,
                    "error": err.message,
                }));
                if first_error.is_none() {
                    first_error = Some(err);
                }
            }
        }
    }
    if failed == paused.len() {
        if let Some(err) = first_error {
            return Err(err);
        }
    }
    Ok(Json(json!({
        "ok": failed == 0,
        "action": "resume",
        "team_id": id,
        "agents": results,
    })))
}

async fn cancel_chat(
    State(shared): State<std::sync::Arc<Shared>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let chat = get_chat(&shared, &id)?;
    let first = shared
        .roost
        .send_keys(&chat.pane_id, vec!["esc".into()])
        .await?;
    tokio::time::sleep(Duration::from_millis(250)).await;
    let second = shared
        .roost
        .send_keys(&chat.pane_id, vec!["ctrl+c".into()])
        .await
        .unwrap_or(Value::Null);
    set_chat_restore_state(&shared, &id, "canceled");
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
    let result = shared.roost.send_keys(&chat.pane_id, req.keys).await?;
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
    let result = shared.roost.read_pane(&chat.pane_id, lines, source).await?;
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
    let network = {
        let store = shared.store.lock().unwrap_or_else(|e| e.into_inner());
        match store.chats.get(&id) {
            Some(meta) => meta.network.clone().normalized(),
            None => chat.network.clone(),
        }
    };
    let log = read_access_log(&shared.cfg, Some(&id), 80);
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
        persist_store(&shared, &store);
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
    let chat_id = query.chat_id.as_deref();
    let log = read_access_log(&shared.cfg, chat_id, limit);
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
            "roost_unavailable",
            view.error.unwrap_or_else(|| "Roost is not connected".into()),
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
    let cwd = cwd.trim();
    if cwd.is_empty() {
        default_cwd.to_string()
    } else if cwd.starts_with('/') {
        cwd.to_string()
    } else {
        let base = default_cwd.trim_end_matches('/');
        format!("{base}/{cwd}")
    }
}

/// Normalize `raw` into a directory inside `root`, creating it when requested.
/// Rejects paths outside the workspace root (including `..` and symlink escapes)
/// and guarantees the returned path is an existing canonical directory.
fn resolve_cwd_in_root(
    raw: &str,
    fallback: &str,
    root: &str,
    create: bool,
) -> Result<String, ApiError> {
    use std::path::Component;

    let root_path = std::fs::canonicalize(root).unwrap_or_else(|_| PathBuf::from(root));
    let raw = raw.trim();
    let candidate = if raw.is_empty() {
        PathBuf::from(fallback)
    } else if raw.starts_with('/') {
        PathBuf::from(raw)
    } else {
        root_path.join(raw)
    };

    let mut normalized = PathBuf::new();
    for component in candidate.components() {
        match component {
            Component::Prefix(prefix) => normalized.push(prefix.as_os_str()),
            Component::RootDir => normalized.push(Component::RootDir.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() {
                    return Err(ApiError::bad_request(format!(
                        "working directory '{raw}' is outside the workspace root '{}'",
                        root_path.display()
                    )));
                }
            }
            Component::Normal(part) => normalized.push(part),
        }
    }

    if !normalized.starts_with(&root_path) {
        return Err(ApiError::bad_request(format!(
            "working directory '{}' must be inside the workspace root '{}'",
            if raw.is_empty() { fallback } else { raw },
            root_path.display()
        )));
    }

    // Reject symlinked ancestors that resolve outside the workspace root before
    // creating anything underneath them.
    let mut ancestor = normalized.as_path();
    while !ancestor.exists() {
        match ancestor.parent() {
            Some(parent) if parent != ancestor => ancestor = parent,
            _ => break,
        }
    }
    if ancestor.exists() {
        let ancestor_canonical = std::fs::canonicalize(ancestor).map_err(|e| {
            ApiError::bad_request(format!(
                "cannot resolve working directory ancestor '{}': {e}",
                ancestor.display()
            ))
        })?;
        if !ancestor_canonical.starts_with(&root_path) {
            return Err(ApiError::bad_request(format!(
                "working directory '{}' resolves outside the workspace root '{}'",
                normalized.display(),
                root_path.display()
            )));
        }
    }

    if normalized.exists() {
        let canonical = std::fs::canonicalize(&normalized).map_err(|e| {
            ApiError::bad_request(format!(
                "cannot resolve working directory '{}': {e}",
                normalized.display()
            ))
        })?;
        if !canonical.starts_with(&root_path) {
            return Err(ApiError::bad_request(format!(
                "working directory '{}' resolves outside the workspace root '{}'",
                canonical.display(),
                root_path.display()
            )));
        }
        if !canonical.is_dir() {
            return Err(ApiError::bad_request(format!(
                "working directory '{}' is not a directory",
                canonical.display()
            )));
        }
        return Ok(canonical.to_string_lossy().to_string());
    }

    if !create {
        return Err(ApiError::bad_request(format!(
            "working directory '{}' does not exist",
            normalized.display()
        )));
    }
    std::fs::create_dir_all(&normalized).map_err(|e| {
        ApiError::bad_request(format!(
            "cannot create working directory '{}': {e}",
            normalized.display()
        ))
    })?;
    let canonical = std::fs::canonicalize(&normalized).map_err(|e| {
        ApiError::bad_request(format!(
            "cannot resolve working directory '{}': {e}",
            normalized.display()
        ))
    })?;
    if !canonical.starts_with(&root_path) {
        return Err(ApiError::bad_request(format!(
            "working directory '{}' resolves outside the workspace root '{}'",
            canonical.display(),
            root_path.display()
        )));
    }
    Ok(canonical.to_string_lossy().to_string())
}

fn validate_cwd_in_sandbox(root: &str, cwd: &str) -> Result<String, ApiError> {
    resolve_cwd_in_root(cwd, cwd, root, true)
}

/// Choose the sandbox root for an existing workspace. The stored root is
/// normally authoritative (so later `cd`s cannot widen the sandbox), but if it
/// no longer contains the workspace's persisted cwd it is stale — typically a
/// reused Roost workspace id left over from a previous server session. In that
/// case re-anchor to the workspace cwd instead of sandboxing new agents to the
/// wrong directory.
fn effective_workspace_root(
    cfg: &Config,
    stored_root: Option<&str>,
    workspace_cwd: &str,
    app_root: &str,
) -> Option<String> {
    let stored = stored_root
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let workspace_cwd = workspace_cwd.trim();
    if workspace_cwd.is_empty() {
        return stored;
    }
    let canonical_cwd = sandbox::canonical_root(cfg, workspace_cwd);
    if !sandbox::path_within(app_root, &canonical_cwd) {
        return stored;
    }
    match stored {
        Some(root) if sandbox::path_within(&root, &canonical_cwd) => Some(root),
        _ => Some(canonical_cwd),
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

fn read_access_log(cfg: &Config, chat_id: Option<&str>, limit: usize) -> Vec<Value> {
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
        let Ok(mut value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if let Some(chat_id) = chat_id {
            if value.get("chat_id").and_then(Value::as_str) != Some(chat_id) {
                continue;
            }
        }
        if let Some(obj) = value.as_object_mut() {
            if obj.contains_key("token") {
                obj.insert("token".into(), Value::String("***".into()));
            }
        }
        entries.push(value);
        if entries.len() >= limit {
            break;
        }
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn team_chat(team: &str, role: &str, agent: &str, created_at: u64) -> ChatMeta {
        ChatMeta {
            title: Some(agent.to_string()),
            agent_name: Some(agent.to_string()),
            network: NetworkPolicy::default(),
            created_at,
            token: format!("tok-{agent}"),
            roost_agent_token: None,
            team_member_token: None,
            team_id: Some(team.to_string()),
            team_role: Some(role.to_string()),
            skills: Vec::new(),
            skill_tools: Vec::new(),
            allow_skill_tools: false,
            provider: None,
            model: None,
            model_options: ModelOptions::default(),
            cwd: None,
            system_prompt: None,
            attachment_groups: Vec::new(),
            restore_state: None,
            resume_pending: false,
            resume_reason: None,
            limits: ExecutionLimits::default(),
            execution_ms: 0,
            active_since: None,
            limit_hit: None,
            spawned_by: None,
        }
    }

    fn usage_test_chat(
        id: &str,
        team_id: Option<&str>,
        team_role: Option<&str>,
        session_path: &str,
    ) -> ChatView {
        ChatView {
            id: id.to_string(),
            pane_id: id.to_string(),
            terminal_id: format!("term-{id}"),
            workspace_id: "w1".into(),
            workspace_label: "Workspace".into(),
            workspace_number: 1,
            tab_id: format!("tab-{id}"),
            tab_label: id.to_string(),
            title: id.to_string(),
            agent_name: Some(id.to_string()),
            agent_kind: None,
            status: "idle".into(),
            status_label: "Idle".into(),
            interactive_ready: true,
            launch_pending: false,
            exit_reason: None,
            exit_output: None,
            exit_unexpected: false,
            restart_blocked: false,
            cwd: None,
            focused: false,
            session_path: Some(session_path.to_string()),
            session_id: None,
            model: None,
            provider: None,
            model_options: ModelOptions::default(),
            system_prompt: None,
            message_revision: String::new(),
            message_count: 0,
            preview: String::new(),
            last_activity: None,
            last_activity_ms: None,
            created_at: 0,
            network: NetworkPolicy::default(),
            has_session: true,
            team_id: team_id.map(ToOwned::to_owned),
            team_name: team_id.map(|_| "Alpha".to_string()),
            team_role: team_role.map(ToOwned::to_owned),
            skills: Vec::new(),
            skill_tools: Vec::new(),
            allow_skill_tools: false,
            restore_state: None,
            limits: ExecutionLimits::default(),
            execution_ms: 0,
            active_since: None,
            input_tokens: 0,
            output_tokens: 0,
            limit_hit: None,
        }
    }

    fn write_usage_fixture(name: &str) -> String {
        let path = std::env::temp_dir().join(format!(
            "stormo-usage-{}-{}-{}.jsonl",
            name,
            std::process::id(),
            unix_ms()
        ));
        let line = serde_json::json!({
            "type": "message",
            "message": {
                "role": "assistant",
                "timestamp": 1000u64,
                "usage": {
                    "input": 10,
                    "output": 5,
                    "cacheRead": 2,
                    "cacheWrite": 1,
                    "totalTokens": 18
                }
            }
        });
        std::fs::write(&path, format!("{line}\n")).unwrap();
        path.to_string_lossy().to_string()
    }

    #[test]
    fn usage_payload_keeps_workspace_team_and_agent_scopes_separate() {
        let a = write_usage_fixture("a");
        let b = write_usage_fixture("b");
        let c = write_usage_fixture("c");
        let ws = WorkspaceView {
            id: "w1".into(),
            label: "Workspace".into(),
            number: 1,
            focused: false,
            active_tab_id: "tab-a".into(),
            chat_count: 3,
            cwd: None,
            agent_status: "idle".into(),
            archived: false,
        };
        let chats = vec![
            usage_test_chat("a", Some("t1"), Some("master"), &a),
            usage_test_chat("b", Some("t1"), Some("member"), &b),
            usage_test_chat("c", None, None, &c),
        ];
        let team_names: BTreeMap<String, String> =
            [("t1".to_string(), "Alpha".to_string())].into_iter().collect();
        let q = UsageQuery::default();

        let workspace_payload = build_usage_payload(
            "workspace",
            "w1",
            "Workspace",
            &ws,
            chats.clone(),
            &team_names,
            Some(&["t1".to_string()]),
            None,
            None,
            &q,
        );
        assert_eq!(workspace_payload["scope"], "workspace");
        assert_eq!(workspace_payload["totals"]["tokens"], 54);
        assert_eq!(workspace_payload["teams"][0]["tokens"], 36);
        assert_eq!(workspace_payload["standalone"]["tokens"], 18);
        assert_eq!(workspace_payload["agents"].as_array().unwrap().len(), 3);

        let team_payload = build_usage_payload(
            "team",
            "t1",
            "Alpha",
            &ws,
            chats[..2].to_vec(),
            &team_names,
            Some(&["t1".to_string()]),
            None,
            None,
            &q,
        );
        assert_eq!(team_payload["scope"], "team");
        assert_eq!(team_payload["totals"]["tokens"], 36);
        assert_eq!(team_payload["agents"].as_array().unwrap().len(), 2);
        assert_eq!(team_payload["events"].as_array().unwrap().len(), 2);

        let agent_payload = build_usage_payload(
            "agent",
            "c",
            "c",
            &ws,
            vec![chats[2].clone()],
            &team_names,
            None,
            None,
            None,
            &q,
        );
        assert_eq!(agent_payload["scope"], "agent");
        assert_eq!(agent_payload["totals"]["tokens"], 18);
        assert_eq!(agent_payload["agents"].as_array().unwrap().len(), 1);
        assert_eq!(agent_payload["events"].as_array().unwrap().len(), 1);
        assert_eq!(agent_payload["teams"].as_array().unwrap().len(), 0);

        let _ = std::fs::remove_file(a);
        let _ = std::fs::remove_file(b);
        let _ = std::fs::remove_file(c);
    }

    #[test]
    fn team_member_resolution_maps_stale_pane_id_to_live_agent() {
        let mut live = usage_test_chat("w1:p9", Some("t1"), Some("member"), "");
        live.id = "w1:p9".into();
        live.pane_id = "w1:p9".into();
        live.agent_name = Some("member-4-2".into());
        live.title = "Member 4".into();
        let view = AppView {
            connected: true,
            error: None,
            roost_version: None,
            generated_at: 0,
            workspaces: Vec::new(),
            chats: vec![live],
            network_backend: "none".into(),
        };
        assert_eq!(
            live_pane_for_member(&view, "t1", "w1:pW", "member-4-2", "Member 4"),
            Some("w1:p9".into())
        );
        assert_eq!(
            live_pane_for_member(&view, "t1", "w1:p9", "member-4-2", "Member 4"),
            Some("w1:p9".into())
        );
        assert_eq!(
            live_pane_for_member(&view, "t2", "w1:pW", "member-4-2", "Member 4"),
            None
        );
        assert_eq!(
            live_pane_for_member(&view, "t1", "w1:pW", "missing", "Missing"),
            None
        );
    }

    #[test]
    fn workspace_cwd_resolution_stays_inside_root_and_creates_dirs() {
        let base = std::env::temp_dir().join(format!(
            "stormo-cwd-test-{}-{}",
            std::process::id(),
            unix_ms()
        ));
        let root = base.join("workspace");
        std::fs::create_dir_all(&root).unwrap();
        let root_str = root.to_string_lossy().to_string();
        let fallback = root_str.clone();

        let created = match resolve_cwd_in_root("new-project", &fallback, &root_str, true) {
            Ok(path) => path,
            Err(err) => panic!("expected workspace cwd to resolve: {}", err.message),
        };
        assert_eq!(
            PathBuf::from(&created),
            std::fs::canonicalize(root.join("new-project")).unwrap()
        );
        assert!(root.join("new-project").is_dir());

        assert!(resolve_cwd_in_root("/workspace_new", &fallback, &root_str, true).is_err());
        assert!(resolve_cwd_in_root("../escape", &fallback, &root_str, true).is_err());
        assert!(!base.join("escape").exists());

        #[cfg(unix)]
        {
            let outside = base.join("outside");
            std::fs::create_dir_all(&outside).unwrap();
            std::os::unix::fs::symlink(&outside, root.join("link-out")).unwrap();
            assert!(resolve_cwd_in_root("link-out/sub", &fallback, &root_str, true).is_err());
            assert!(!outside.join("sub").exists());
        }

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn stale_workspace_root_is_reanchored_to_workspace_cwd() {
        let base = std::env::temp_dir().join(format!(
            "stormo-root-test-{}-{}",
            std::process::id(),
            unix_ms()
        ));
        let app_root_dir = base.join("workspace");
        let old_dir = app_root_dir.join("old-workspace");
        let new_dir = app_root_dir.join("new-workspace");
        std::fs::create_dir_all(&old_dir).unwrap();
        std::fs::create_dir_all(&new_dir).unwrap();
        let app_root = std::fs::canonicalize(&app_root_dir)
            .unwrap()
            .to_string_lossy()
            .to_string();
        let old = std::fs::canonicalize(&old_dir)
            .unwrap()
            .to_string_lossy()
            .to_string();
        let new = std::fs::canonicalize(&new_dir)
            .unwrap()
            .to_string_lossy()
            .to_string();
        let mut cfg = Config::from_env();
        cfg.default_cwd = app_root.clone();

        // A root from a reused Roost workspace id that does not contain the
        // workspace's persisted cwd is stale and must be re-anchored.
        assert_eq!(
            effective_workspace_root(&cfg, Some(&old), &new, &app_root),
            Some(new.clone())
        );
        // An ancestor root still containing the workspace cwd is preserved.
        assert_eq!(
            effective_workspace_root(&cfg, Some(&app_root), &new, &app_root),
            Some(app_root.clone())
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn multiline_system_prompt_uses_runtime_file_and_args_stay_shell_safe() {
        let root = std::env::temp_dir().join(format!(
            "stormo-prompt-test-{}-{}",
            std::process::id(),
            unix_ms()
        ));
        let prompt = "First line\nSecond\tline\u{0007}";
        let path = write_agent_system_prompt(&root, "agent-test", prompt)
            .unwrap()
            .expect("prompt path");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), prompt);
        assert!(!path.chars().any(char::is_control));

        let args = build_pi_args(
            "Title\nbad",
            "p",
            "m",
            &ModelOptions::default(),
            Some(&path),
            &[],
            "session",
        );
        assert!(args.iter().all(|arg| !arg.chars().any(char::is_control)));
        let flag_idx = args
            .iter()
            .position(|arg| arg == "--append-system-prompt")
            .unwrap();
        assert_eq!(args[flag_idx + 1], path);

        assert!(write_agent_system_prompt(&root, "agent-test", " ")
            .unwrap()
            .is_none());
        assert!(!PathBuf::from(&path).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn team_management_requires_skill_and_positive_limit() {
        let team = TeamMeta {
            id: "t1".into(),
            name: "Team".into(),
            token: "tok".into(),
            workspace_id: "w1".into(),
            created_at: 0,
            limits: ExecutionLimits::default(),
            provider: None,
            model: None,
            model_options: ModelOptions::default(),
            cwd: None,
            prompt: None,
            network: NetworkPolicy::default(),
            skills: vec![TEAM_MANAGEMENT_SKILL_ID.into()],
            skill_tools: Vec::new(),
            allow_skill_tools: false,
            max_spawned_agents: 2,
        };
        assert!(is_management_skill_id("team-management"));
        assert!(is_management_skill_id("session/team-management"));
        assert!(!is_management_skill_id("roost"));
        assert!(team_management_enabled(&team, &["team-management".into()]));
        assert!(!team_management_enabled(&team, &["code-review".into()]));
        let mut no_limit = team.clone();
        no_limit.max_spawned_agents = 0;
        assert!(!team_management_enabled(&no_limit, &["team-management".into()]));
    }

    #[test]
    fn spawned_count_only_counts_live_team_spawned_agents() {
        let mut store = Store::default();
        let lead = team_chat("t1", "master", "lead", 100);
        let mut spawned = team_chat("t1", "member", "helper", 200);
        spawned.spawned_by = Some("lead".into());
        let manual = team_chat("t1", "member", "reviewer", 300);
        let mut other_team = team_chat("t2", "member", "outsider", 400);
        other_team.spawned_by = Some("other-lead".into());
        store.chats.insert("p1".into(), lead);
        store.chats.insert("p2".into(), spawned);
        store.chats.insert("p3".into(), manual);
        store.chats.insert("p4".into(), other_team);
        assert_eq!(team_spawned_count(&store, "t1"), 1);
        assert_eq!(team_spawned_count(&store, "t2"), 1);
        let mut lead_spawned = team_chat("t1", "master", "lead", 100);
        lead_spawned.spawned_by = Some("someone".into());
        store.chats.insert("p1".into(), lead_spawned);
        assert_eq!(team_spawned_count(&store, "t1"), 2);
    }

    #[test]
    fn promotes_oldest_remaining_member_when_master_is_removed() {
        let mut store = Store::default();
        store.chats.insert("p1".into(), team_chat("t1", "master", "lead", 100));
        store.chats.insert("p2".into(), team_chat("t1", "member", "helper", 300));
        store.chats.insert("p3".into(), team_chat("t1", "member", "reviewer", 200));
        store.chats.insert("p4".into(), team_chat("t2", "master", "other", 50));

        let promoted = promote_team_master(&mut store, "t1", "p1");
        assert_eq!(promoted, Some(("p3".into(), "reviewer".into())));
        assert_eq!(store.chats["p3"].team_role.as_deref(), Some("master"));
        assert_eq!(store.chats["p2"].team_role.as_deref(), Some("member"));
        assert_eq!(store.chats["p4"].team_role.as_deref(), Some("master"));
    }

    #[test]
    fn keeps_existing_master_when_present() {
        let mut store = Store::default();
        store.chats.insert("p1".into(), team_chat("t1", "member", "lead", 100));
        store.chats.insert("p2".into(), team_chat("t1", "master", "helper", 300));

        let promoted = promote_team_master(&mut store, "t1", "p1");
        assert_eq!(promoted, Some(("p2".into(), "helper".into())));
        assert_eq!(store.chats["p1"].team_role.as_deref(), Some("member"));
        assert_eq!(store.chats["p2"].team_role.as_deref(), Some("master"));
    }
}
