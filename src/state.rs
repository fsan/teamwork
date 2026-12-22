use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::{normalize_allow_entry, Config};
use crate::pi_session::{resolve_session_path, SessionCache, SessionSummary};

pub fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NetworkPolicy {
    #[serde(default = "default_policy_mode")]
    pub mode: String,
    #[serde(default)]
    pub allow: Vec<String>,
}

fn default_policy_mode() -> String {
    "allowlist".to_string()
}

impl Default for NetworkPolicy {
    fn default() -> Self {
        Self {
            mode: default_policy_mode(),
            allow: Vec::new(),
        }
    }
}

impl NetworkPolicy {
    pub fn normalized(mut self) -> Self {
        self.mode = crate::config::normalize_policy_mode(&self.mode);
        let mut dedup = Vec::new();
        for raw in self.allow {
            let entry = normalize_allow_entry(&raw);
            if !entry.is_empty() && !dedup.contains(&entry) {
                dedup.push(entry);
            }
        }
        self.allow = dedup;
        self
    }
}

/// Optional per-agent execution budgets. Every field is disabled when unset or
/// zero, so limits are off by default.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct ExecutionLimits {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "max_time_secs",
        alias = "max_execution_time_secs"
    )]
    pub max_execution_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_input_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<u64>,
}

impl ExecutionLimits {
    pub fn normalized(self) -> Self {
        Self {
            max_execution_secs: self
                .max_execution_secs
                .filter(|v| *v > 0)
                .map(|v| v.min(365 * 24 * 60 * 60)),
            max_input_tokens: self
                .max_input_tokens
                .filter(|v| *v > 0)
                .map(|v| v.min(1_000_000_000)),
            max_output_tokens: self
                .max_output_tokens
                .filter(|v| *v > 0)
                .map(|v| v.min(1_000_000_000)),
        }
    }

    pub fn is_off(&self) -> bool {
        self.max_execution_secs.is_none()
            && self.max_input_tokens.is_none()
            && self.max_output_tokens.is_none()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LimitHit {
    /// "execution_time", "input_tokens", or "output_tokens"
    pub kind: String,
    pub limit: u64,
    pub observed: u64,
    pub triggered_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct ModelOptions {
    /// Pi thinking level: off | minimal | low | medium | high | xhigh | max
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_level: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supports_images: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sampling_params: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compat: Option<Value>,
    /// Advanced fields merged directly into the Pi model entry
    /// (for example inputLimits, thinkingLevelMap, headers).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra: Option<Value>,
}

pub fn normalize_thinking_level(raw: &str) -> Option<String> {
    let value = raw.trim().to_ascii_lowercase();
    if matches!(
        value.as_str(),
        "off" | "minimal" | "low" | "medium" | "high" | "xhigh" | "max"
    ) {
        Some(value)
    } else {
        None
    }
}

impl ModelOptions {
    pub fn normalized(self) -> Self {
        let mut sampling_params = self.sampling_params.filter(|v| v.is_object());
        let mut compat = self.compat.filter(|v| v.is_object());
        let mut extra = self.extra.filter(|v| v.is_object());
        // The UI folds `compat` and `sampling_params` into the advanced JSON
        // field. Lift those keys back into their typed fields so the same
        // configuration round-trips to an equal value and can be matched to its
        // named model preset.
        if let Some(map) = extra.as_mut().and_then(Value::as_object_mut) {
            if compat.is_none() {
                if let Some(value) = map.get("compat").filter(|v| v.is_object()).cloned() {
                    map.remove("compat");
                    compat = Some(value);
                }
            }
            if sampling_params.is_none() {
                if let Some(value) = map.get("samplingParams").filter(|v| v.is_object()).cloned() {
                    map.remove("samplingParams");
                    sampling_params = Some(value);
                }
            }
            if map.is_empty() {
                extra = None;
            }
        }
        Self {
            thinking_level: self
                .thinking_level
                .as_deref()
                .and_then(normalize_thinking_level),
            context_window: self
                .context_window
                .filter(|v| *v > 0)
                .map(|v| v.min(20_000_000)),
            max_tokens: self
                .max_tokens
                .filter(|v| *v > 0)
                .map(|v| v.min(2_000_000)),
            reasoning: self.reasoning,
            supports_images: self.supports_images,
            temperature: self
                .temperature
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(0.0, 2.0)),
            top_p: self
                .top_p
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(0.0, 1.0)),
            sampling_params,
            compat,
            extra,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.thinking_level.is_none()
            && self.context_window.is_none()
            && self.max_tokens.is_none()
            && self.reasoning.is_none()
            && self.supports_images.is_none()
            && self.temperature.is_none()
            && self.top_p.is_none()
            && self.sampling_params.is_none()
            && self.compat.is_none()
            && self.extra.is_none()
    }

    pub fn without_thinking(&self) -> Self {
        let mut out = self.clone();
        out.thinking_level = None;
        out
    }

    /// Model-level options (everything except thinking_level) are equal?
    pub fn model_level_eq(&self, other: &Self) -> bool {
        self.without_thinking() == other.without_thinking()
    }

    /// Overlay this options object on top of a template/base options object.
    /// Only fields explicitly set here replace base values.
    pub fn merge_over(&self, base: &Self) -> Self {
        Self {
            thinking_level: self.thinking_level.clone().or_else(|| base.thinking_level.clone()),
            context_window: self.context_window.or(base.context_window),
            max_tokens: self.max_tokens.or(base.max_tokens),
            reasoning: self.reasoning.or(base.reasoning),
            supports_images: self.supports_images.or(base.supports_images),
            temperature: self.temperature.or(base.temperature),
            top_p: self.top_p.or(base.top_p),
            sampling_params: self.sampling_params.clone().or_else(|| base.sampling_params.clone()),
            compat: self.compat.clone().or_else(|| base.compat.clone()),
            extra: self.extra.clone().or_else(|| base.extra.clone()),
        }
        .normalized()
    }

    pub fn fingerprint(&self) -> String {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        let serialized = serde_json::to_string(&self.without_thinking()).unwrap_or_default();
        serialized.hash(&mut hasher);
        format!("{:x}", hasher.finish())
    }

    pub fn to_model_entry(&self, id: &str, name: Option<&str>) -> Value {
        let mut entry = serde_json::Map::new();
        entry.insert("id".into(), Value::String(id.to_string()));
        if let Some(name) = name.map(str::trim).filter(|s| !s.is_empty()) {
            entry.insert("name".into(), Value::String(name.to_string()));
        }
        if let Some(extra) = self.extra.as_ref().and_then(Value::as_object) {
            for (key, value) in extra {
                entry.insert(key.clone(), value.clone());
            }
        }
        if let Some(ctx) = self.context_window {
            entry.insert("contextWindow".into(), Value::from(ctx));
        }
        if let Some(max_tokens) = self.max_tokens {
            entry.insert("maxTokens".into(), Value::from(max_tokens));
        }
        if let Some(reasoning) = self.reasoning {
            entry.insert("reasoning".into(), Value::Bool(reasoning));
        }
        if let Some(images) = self.supports_images {
            entry.insert(
                "input".into(),
                if images {
                    serde_json::json!(["text", "image"])
                } else {
                    serde_json::json!(["text"])
                },
            );
        }
        let mut sampling = serde_json::Map::new();
        if let Some(params) = self.sampling_params.as_ref().and_then(Value::as_object) {
            for (key, value) in params {
                sampling.insert(key.clone(), value.clone());
            }
        }
        if let Some(temperature) = self.temperature {
            sampling.insert("temperature".into(), Value::from(temperature));
        }
        if let Some(top_p) = self.top_p {
            sampling.insert("top_p".into(), Value::from(top_p));
        }
        if !sampling.is_empty() {
            entry.insert("samplingParams".into(), Value::Object(sampling));
        }
        if let Some(compat) = self.compat.clone() {
            entry.insert("compat".into(), compat);
        }
        Value::Object(entry)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProviderModel {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "ModelOptions::is_empty")]
    pub options: ModelOptions,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProviderTemplate {
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// Pi provider ID (for example ollama, openai or amazon-bedrock).
    #[serde(default)]
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth_header: Option<bool>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compat: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via_relay: Option<bool>,
    #[serde(default)]
    pub models: Vec<ProviderModel>,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_network_policy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_network_allow: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "ModelOptions::is_empty")]
    pub default_model_options: ModelOptions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentTemplate {
    pub id: String,
    pub name: String,
    /// "chat" or "team"
    pub kind: String,
    pub data: Value,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttachmentFile {
    pub name: String,
    /// Path inside the Roost/app shared filesystem (usually /workspace/...).
    pub path: String,
    pub mime: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttachmentGroup {
    pub id: String,
    #[serde(default)]
    pub files: Vec<AttachmentFile>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMeta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_name: Option<String>,
    #[serde(default)]
    pub network: NetworkPolicy,
    #[serde(default)]
    pub created_at: u64,
    pub token: String,
    /// Per-agent capability token used to authenticate the Pi extension's
    /// narrow Roost status-reporting RPCs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roost_agent_token: Option<String>,
    /// Per-member team authorization token. Each team member gets a distinct
    /// token so the server can derive caller identity without trusting `from`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_member_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_role: Option<String>,
    #[serde(default)]
    pub skills: Vec<String>,
    /// Subset of `skills` whose bundled binaries/scripts may execute. Kept in
    /// sync with `allow_skill_tools` for older clients; when empty, all
    /// selected skills are read-only.
    #[serde(default)]
    pub skill_tools: Vec<String>,
    #[serde(default)]
    pub allow_skill_tools: bool,
    /// Configured provider/model/cwd and system prompt (used to prefill and persist settings edits).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "ModelOptions::is_empty")]
    pub model_options: ModelOptions,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_prompt: Option<String>,
    #[serde(default)]
    pub attachment_groups: Vec<AttachmentGroup>,
    /// Persistent restore intent for Roost agent restoration: "active",
    /// "interrupted" (restore) or "canceled" (do not restore).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore_state: Option<String>,
    /// True when an external stop interrupted an active run and Stormo should
    /// automatically send "Continue" once the restored agent is ready.
    #[serde(default, skip_serializing_if = "is_false")]
    pub resume_pending: bool,
    /// Crash context captured when an exited agent is scheduled for automatic
    /// restart, so the resumed agent can be told what killed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume_reason: Option<String>,
    /// Optional execution budgets (all disabled by default).
    #[serde(default)]
    pub limits: ExecutionLimits,
    /// Accumulated active execution time in milliseconds (while working/starting).
    #[serde(default)]
    pub execution_ms: u64,
    /// Start of the currently open active execution interval, in unix ms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_since: Option<u64>,
    /// Set when a configured limit stopped this agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit_hit: Option<LimitHit>,
    /// Agent name of the team leader that dynamically spawned this agent.
    /// Manual team members and the initial roster leave this unset; only
    /// manager-spawned agents can be paused, stopped, resumed, or removed by
    /// the leader's agent-management tools.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spawned_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamMeta {
    pub id: String,
    pub name: String,
    pub token: String,
    pub workspace_id: String,
    #[serde(default)]
    pub created_at: u64,
    /// Limits inherited by every agent in this team (disabled by default).
    #[serde(default)]
    pub limits: ExecutionLimits,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "ModelOptions::is_empty")]
    pub model_options: ModelOptions,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default)]
    pub network: NetworkPolicy,
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default)]
    pub skill_tools: Vec<String>,
    #[serde(default)]
    pub allow_skill_tools: bool,
    /// When the team-management skill is enabled this caps how many extra
    /// agents the master/leader may spawn and manage at the same time.
    #[serde(default)]
    pub max_spawned_agents: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Store {
    #[serde(default)]
    pub chats: HashMap<String, ChatMeta>,
    #[serde(default)]
    pub teams: HashMap<String, TeamMeta>,
    #[serde(default)]
    pub archived_workspaces: Vec<String>,
    /// Persistent per-workspace filesystem sandbox roots (canonical cwd of the
    /// workspace), keyed by Roost workspace id.
    #[serde(default)]
    pub workspace_roots: HashMap<String, String>,
    #[serde(default)]
    pub templates: Vec<AgentTemplate>,
    #[serde(default)]
    pub settings: AppSettings,
    #[serde(default)]
    pub providers: Vec<ProviderTemplate>,
    #[serde(default)]
    pub providers_initialized: bool,
}

impl Store {
    pub fn load(path: &Path) -> Self {
        let mut store: Self = match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        };
        // Migrate legacy all-or-nothing skill-tool flags into per-skill ids.
        for meta in store.chats.values_mut() {
            if meta.allow_skill_tools && meta.skill_tools.is_empty() {
                meta.skill_tools = meta.skills.clone();
            }
            meta.skill_tools
                .retain(|id| meta.skills.iter().any(|skill| skill == id));
            if meta.roost_agent_token.is_none() {
                meta.roost_agent_token = Some(uuid::Uuid::new_v4().simple().to_string());
            }
            if meta.team_id.is_some() && meta.team_member_token.is_none() {
                meta.team_member_token = Some(uuid::Uuid::new_v4().simple().to_string());
            }
        }
        for team in store.teams.values_mut() {
            if team.allow_skill_tools && team.skill_tools.is_empty() {
                team.skill_tools = team.skills.clone();
            }
            team.skill_tools
                .retain(|id| team.skills.iter().any(|skill| skill == id));
        }
        store
    }

    pub fn save(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, json).is_ok() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(
                        &tmp,
                        std::fs::Permissions::from_mode(0o600),
                    );
                }
                let _ = std::fs::rename(&tmp, path);
            }
        }
    }

    pub fn ensure_chat(&mut self, pane_id: &str, cfg: &Config) -> bool {
        if self.chats.contains_key(pane_id) {
            return false;
        }
        let meta = ChatMeta {
            title: None,
            agent_name: None,
            network: NetworkPolicy {
                mode: cfg.default_network_policy.clone(),
                allow: cfg.network_default_allow.clone(),
            },
            created_at: unix_ms(),
            token: uuid::Uuid::new_v4().simple().to_string(),
            roost_agent_token: Some(uuid::Uuid::new_v4().simple().to_string()),
            team_member_token: None,
            team_id: None,
            team_role: None,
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
        };
        self.chats.insert(pane_id.to_string(), meta);
        true
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct WorkspaceView {
    pub id: String,
    pub label: String,
    pub number: usize,
    pub focused: bool,
    pub active_tab_id: String,
    pub chat_count: usize,
    pub cwd: Option<String>,
    pub agent_status: String,
    pub archived: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ChatView {
    pub id: String,
    pub pane_id: String,
    pub terminal_id: String,
    pub workspace_id: String,
    pub workspace_label: String,
    pub workspace_number: usize,
    pub tab_id: String,
    pub tab_label: String,
    pub title: String,
    pub agent_name: Option<String>,
    pub agent_kind: Option<String>,
    pub status: String,
    pub status_label: String,
    pub interactive_ready: bool,
    pub exit_reason: Option<String>,
    pub exit_output: Option<String>,
    pub exit_unexpected: bool,
    pub restart_blocked: bool,
    pub launch_pending: bool,
    pub cwd: Option<String>,
    pub focused: bool,
    pub session_path: Option<String>,
    pub session_id: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub model_options: ModelOptions,
    pub system_prompt: Option<String>,
    pub message_revision: String,
    pub message_count: usize,
    pub preview: String,
    pub last_activity: Option<String>,
    pub last_activity_ms: Option<u64>,
    pub created_at: u64,
    pub network: NetworkPolicy,
    pub has_session: bool,
    pub team_id: Option<String>,
    pub team_name: Option<String>,
    pub team_role: Option<String>,
    pub skills: Vec<String>,
    pub skill_tools: Vec<String>,
    pub allow_skill_tools: bool,
    pub restore_state: Option<String>,
    pub limits: ExecutionLimits,
    pub execution_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_since: Option<u64>,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub limit_hit: Option<LimitHit>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AppView {
    pub connected: bool,
    pub error: Option<String>,
    pub roost_version: Option<String>,
    pub generated_at: u64,
    pub workspaces: Vec<WorkspaceView>,
    pub chats: Vec<ChatView>,
    pub network_backend: String,
}

impl AppView {
    pub fn disconnected(cfg: &Config, error: String) -> Self {
        Self {
            connected: false,
            error: Some(error),
            roost_version: None,
            generated_at: unix_ms(),
            workspaces: Vec::new(),
            chats: Vec::new(),
            network_backend: cfg.network_backend.clone(),
        }
    }

    pub fn find_chat(&self, id: &str) -> Option<&ChatView> {
        self.chats.iter().find(|c| c.id == id)
    }
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct SnapshotRaw {
    version: Option<String>,
    workspaces: Vec<WorkspaceRaw>,
    tabs: Vec<TabRaw>,
    panes: Vec<PaneRaw>,
    agents: Vec<AgentRaw>,
}

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(default)]
struct WorkspaceRaw {
    workspace_id: String,
    number: usize,
    label: String,
    focused: bool,
    active_tab_id: String,
    agent_status: String,
    pane_count: usize,
    tab_count: usize,
}

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(default)]
struct TabRaw {
    tab_id: String,
    workspace_id: String,
    number: usize,
    label: String,
    focused: bool,
    agent_status: String,
}

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(default)]
struct PaneRaw {
    pane_id: String,
    terminal_id: String,
    workspace_id: String,
    tab_id: String,
    focused: bool,
    cwd: Option<String>,
    foreground_cwd: Option<String>,
    agent: Option<String>,
    agent_status: String,
}

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(default)]
struct AgentRaw {
    pane_id: String,
    terminal_id: String,
    workspace_id: String,
    tab_id: String,
    name: Option<String>,
    agent: Option<String>,
    agent_status: String,
    title: Option<String>,
    display_agent: Option<String>,
    interactive_ready: bool,
    launch_pending: bool,
    focused: bool,
    cwd: Option<String>,
    foreground_cwd: Option<String>,
    agent_session: Option<AgentSessionRaw>,
    state_labels: HashMap<String, String>,
    process_exited: bool,
    exit_reason: Option<String>,
    exit_output: Option<String>,
    exit_unexpected: bool,
    restart_blocked: bool,
}

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(default)]
struct AgentSessionRaw {
    kind: String,
    value: String,
    source: String,
    agent: String,
}

fn parse_snapshot(value: Value) -> SnapshotRaw {
    serde_json::from_value(value).unwrap_or_default()
}

/// Build the UI view from a Roost session snapshot and update app metadata for
/// newly discovered agents. Returns (view, store_changed).
#[allow(dead_code)]
pub fn build_view(
    snapshot_value: Value,
    store: &mut Store,
    cache: &SessionCache,
    cfg: &Config,
) -> (AppView, bool) {
    let mut observed = HashSet::new();
    build_view_observed(snapshot_value, store, cache, cfg, &mut observed, 0)
}

fn reconcile_workspace_root(
    cfg: &Config,
    app_root: &str,
    candidate: &str,
    workspace_cwds: &[String],
) -> String {
    let canonical_candidate = crate::sandbox::canonical_root(cfg, candidate);
    if !crate::sandbox::path_within(app_root, &canonical_candidate) {
        return app_root.to_string();
    }
    let contains_any = workspace_cwds
        .iter()
        .any(|cwd| crate::sandbox::path_within(&canonical_candidate, cwd));
    if !workspace_cwds.is_empty() && !contains_any {
        if let Some(cwd) = workspace_cwds
            .iter()
            .find(|cwd| crate::sandbox::path_within(app_root, cwd))
        {
            return crate::sandbox::canonical_root(cfg, cwd);
        }
    }
    canonical_candidate
}

/// Same as [`build_view`], with a caller-owned set of chats already observed in
/// the current Roost connection epoch so first observations after a restart or
/// reconnect can be checked for interrupted runs.
pub fn build_view_observed(
    snapshot_value: Value,
    store: &mut Store,
    cache: &SessionCache,
    cfg: &Config,
    observed: &mut HashSet<String>,
    restart_cutoff_ms: u64,
) -> (AppView, bool) {
    let snapshot: SnapshotRaw = parse_snapshot(snapshot_value);
    let mut store_changed = false;

    let workspace_by_id: HashMap<String, WorkspaceRaw> = snapshot
        .workspaces
        .iter()
        .cloned()
        .map(|w| (w.workspace_id.clone(), w))
        .collect();
    let tab_by_id: HashMap<String, TabRaw> = snapshot
        .tabs
        .iter()
        .cloned()
        .map(|t| (t.tab_id.clone(), t))
        .collect();
    let pane_by_id: HashMap<String, PaneRaw> = snapshot
        .panes
        .iter()
        .cloned()
        .map(|p| (p.pane_id.clone(), p))
        .collect();

    let now = unix_ms();
    // Keep a stable sandbox root per workspace (its working directory at
    // creation) so later `cd`s or foreground cwd changes cannot widen it.
    {
        let app_root = crate::sandbox::canonical_root(cfg, &cfg.default_cwd);
        let live_workspace_ids: HashSet<String> = snapshot
            .workspaces
            .iter()
            .map(|w| w.workspace_id.clone())
            .collect();
        let before = store.workspace_roots.len();
        store
            .workspace_roots
            .retain(|id, _| live_workspace_ids.contains(id));
        if store.workspace_roots.len() != before {
            store_changed = true;
        }
        for w in &snapshot.workspaces {
            let existing = store.workspace_roots.get(&w.workspace_id).cloned();
            let workspace_cwds: Vec<String> = snapshot
                .agents
                .iter()
                .filter(|a| a.workspace_id == w.workspace_id)
                .filter_map(|a| {
                    store
                        .chats
                        .get(&a.pane_id)
                        .and_then(|m| m.cwd.clone())
                        .filter(|s| !s.trim().is_empty())
                        .or_else(|| a.foreground_cwd.clone().filter(|s| !s.trim().is_empty()))
                        .or_else(|| a.cwd.clone().filter(|s| !s.trim().is_empty()))
                        .or_else(|| {
                            snapshot
                                .panes
                                .iter()
                                .find(|p| p.workspace_id == w.workspace_id)
                                .and_then(|p| {
                                    p.foreground_cwd
                                        .clone()
                                        .or_else(|| p.cwd.clone())
                                })
                                .filter(|s| !s.trim().is_empty())
                        })
                })
                .collect();
            let candidate = existing.unwrap_or_else(|| {
                workspace_cwds
                    .first()
                    .map(|cwd| crate::sandbox::canonical_root(cfg, cwd))
                    .unwrap_or_else(|| {
                        let cwd = snapshot
                            .panes
                            .iter()
                            .find(|p| p.workspace_id == w.workspace_id)
                            .and_then(|p| p.cwd.clone().filter(|s| !s.trim().is_empty()))
                            .unwrap_or_else(|| cfg.default_cwd.clone());
                        crate::sandbox::canonical_root(cfg, &cwd)
                    })
            });
            // A workspace root must stay inside the mounted workspace tree,
            // and it must still contain this workspace's chats. Discard
            // stale/out-of-tree roots (for example `/workspace_new`) and
            // re-anchor roots left behind by a reused Roost workspace id.
            let root = reconcile_workspace_root(cfg, &app_root, &candidate, &workspace_cwds);
            if store.workspace_roots.get(&w.workspace_id) != Some(&root) {
                store.workspace_roots.insert(w.workspace_id.clone(), root.clone());
                for agent in snapshot
                    .agents
                    .iter()
                    .filter(|a| a.workspace_id == w.workspace_id)
                {
                    if let Some(name) = agent.name.as_deref().filter(|s| !s.trim().is_empty()) {
                        let _ = crate::skill_tools::patch_resume_script_env(
                            &cfg.agent_skills_dir,
                            name,
                            "STORMO_SANDBOX_ROOT",
                            &root,
                        );
                    }
                }
                store_changed = true;
            }
        }
    }
    // Roost can restore or recreate panes under different public pane ids
    // while preserving agent names. Re-attach team chat metadata to the live
    // pane id so team membership and messaging never keep targeting a pane
    // that no longer exists.
    {
        let live_panes: HashSet<&str> = snapshot
            .agents
            .iter()
            .map(|a| a.pane_id.as_str())
            .filter(|id| !id.is_empty())
            .collect();
        let mut remaps: Vec<(String, String, ChatMeta)> = Vec::new();
        for (old_pane_id, meta) in &store.chats {
            if live_panes.contains(old_pane_id.as_str()) || pane_by_id.contains_key(old_pane_id) {
                continue;
            }
            let Some(team_id) = meta.team_id.as_deref() else {
                continue;
            };
            let Some(agent_name) = meta
                .agent_name
                .as_deref()
                .filter(|name| !name.trim().is_empty())
            else {
                continue;
            };
            let Some(team) = store.teams.get(team_id) else {
                continue;
            };
            let Some(agent) = snapshot.agents.iter().find(|agent| {
                agent.name.as_deref() == Some(agent_name)
                    && agent.workspace_id == team.workspace_id
                    && !agent.pane_id.is_empty()
            }) else {
                continue;
            };
            remaps.push((old_pane_id.clone(), agent.pane_id.clone(), meta.clone()));
        }
        for (old_pane_id, new_pane_id, meta) in remaps {
            let can_replace = match store.chats.get(&new_pane_id) {
                None => true,
                Some(existing) => existing.team_id.is_none() && existing.agent_name.is_none(),
            };
            if !can_replace {
                continue;
            }
            store.chats.remove(&old_pane_id);
            store.chats.insert(new_pane_id, meta);
            store_changed = true;
        }
    }

    let mut chats: Vec<(usize, usize, usize, ChatView)> = Vec::new();
    for agent in &snapshot.agents {
        if agent.pane_id.is_empty() {
            continue;
        }
        if store.ensure_chat(&agent.pane_id, cfg) {
            store_changed = true;
        }
        let mut meta = store
            .chats
            .get(&agent.pane_id)
            .cloned()
            .unwrap_or_else(|| ChatMeta {
                title: None,
                agent_name: None,
                network: NetworkPolicy {
                    mode: cfg.default_network_policy.clone(),
                    allow: cfg.network_default_allow.clone(),
                },
                created_at: now,
                token: uuid::Uuid::new_v4().simple().to_string(),
                roost_agent_token: Some(uuid::Uuid::new_v4().simple().to_string()),
                team_member_token: None,
                team_id: None,
                team_role: None,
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
            });
        let team_name = meta
            .team_id
            .as_deref()
            .and_then(|id| store.teams.get(id))
            .map(|t| t.name.clone());
        let workspace = workspace_by_id.get(&agent.workspace_id);
        let tab = tab_by_id.get(&agent.tab_id);
        let pane = pane_by_id.get(&agent.pane_id);
        let workspace_label = workspace
            .map(|w| w.label.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Workspace".into());
        let tab_label = tab
            .map(|t| t.label.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_default();
        let agent_name = agent.name.clone();
        let title = choose_title(
            meta.title.as_deref(),
            tab,
            agent_name.as_deref(),
            agent
                .display_agent
                .as_deref()
                .or(agent.title.as_deref()),
            agent
                .agent
                .as_deref()
                .unwrap_or("Pi agent"),
        );
        let workspace_root = store.workspace_roots.get(&agent.workspace_id).cloned();
        let raw_cwd = meta
            .cwd
            .clone()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| agent.foreground_cwd.clone())
            .or_else(|| agent.cwd.clone())
            .or_else(|| pane.and_then(|p| p.foreground_cwd.clone()))
            .or_else(|| pane.and_then(|p| p.cwd.clone()));
        let cwd = raw_cwd
            .filter(|candidate| {
                workspace_root
                    .as_deref()
                    .map(|root| crate::sandbox::path_within(root, candidate))
                    .unwrap_or(true)
            })
            .or(workspace_root);

        let reported_path = agent
            .agent_session
            .as_ref()
            .filter(|s| s.kind == "path")
            .map(|s| s.value.as_str());
        let reported_id = agent
            .agent_session
            .as_ref()
            .filter(|s| s.kind == "id")
            .map(|s| s.value.as_str());
        let session_lookup_agent = meta
            .agent_name
            .clone()
            .or_else(|| agent.name.clone());
        let session_base = session_lookup_agent
            .as_deref()
            .filter(|n| !n.trim().is_empty())
            .map(|n| crate::sandbox::agent_pi_dir(cfg, n))
            .unwrap_or_else(|| cfg.pi_agent_dir.clone());
        let session_path = resolve_session_path(&session_base, reported_path, reported_id).or_else(
            || {
                if session_base != cfg.pi_agent_dir {
                    resolve_session_path(&cfg.pi_agent_dir, reported_path, reported_id)
                } else {
                    None
                }
            },
        );
        let session_path_string = session_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string());
        let summary = session_path
            .as_ref()
            .map(|path| cache.refresh(path))
            .unwrap_or_default();

        let status = normalize_status(&agent.agent_status, agent.launch_pending);
        let mut status_label = status_label(&status, &agent.state_labels);
        if status == "exited" && agent.restart_blocked {
            status_label = "Unable to continue".into();
        }
        let persisted_before = (
            meta.execution_ms,
            meta.active_since,
            meta.restore_state.clone(),
            meta.resume_pending,
            meta.resume_reason.clone(),
        );
        // A process that exited unexpectedly (SIGKILL/OOM/non-zero) is restarted
        // automatically from its saved resume command, unless it is already in
        // a crash-loop backoff set by Roost or was explicitly canceled/limited.
        if status == "exited" && agent.exit_unexpected {
            let canceled = meta.limit_hit.is_some()
                || meta.restore_state.as_deref() == Some("canceled");
            if !canceled {
                let context = format_crash_context(
                    agent.exit_reason.as_deref(),
                    agent.exit_output.as_deref(),
                );
                if meta.restore_state.as_deref() != Some("interrupted")
                    && !meta.resume_pending
                {
                    meta.restore_state = Some("interrupted".into());
                    if agent.restart_blocked {
                        meta.resume_pending = false;
                        meta.resume_reason = None;
                    } else {
                        meta.resume_pending = true;
                        meta.resume_reason = Some(context);
                    }
                    if let Some(name) = meta.agent_name.as_deref() {
                        let _ = crate::skill_tools::set_restore_state(
                            &cfg.agent_skills_dir,
                            name,
                            "interrupted",
                        );
                    }
                } else if meta.resume_pending && !agent.restart_blocked {
                    // Refresh the kill reason if a restart died again before
                    // the poller could send its prompt.
                    meta.resume_reason = Some(context);
                }
            }
        }
        // A launch-pending pane is still being restored, so keep waiting until
        // it is ready before deciding whether its previous run was interrupted.
        let first_observation = if agent.launch_pending {
            observed.remove(&agent.pane_id);
            false
        } else {
            observed.insert(agent.pane_id.clone())
        };
        // Only chats that existed before this Roost connection epoch can have
        // been interrupted by an external restart. Chats created while
        // connected are starting fresh and must not be auto-resumed.
        if first_observation
            && meta.created_at < restart_cutoff_ms
            && !matches!(status.as_str(), "working" | "starting")
        {
            let finished = summary.exists && summary.turn_completed;
            let empty_session = summary.exists && summary.message_count == 0;
            let canceled = meta.limit_hit.is_some()
                || meta.restore_state.as_deref() == Some("canceled");
            let already_paused = meta.restore_state.as_deref() == Some("interrupted");
            // Ignore an interval opened while this epoch was restoring the
            // pane (`starting`); only a run that began before the cutoff
            // proves the previous run was active when the stack stopped.
            let was_running = meta
                .active_since
                .is_some_and(|since| since < restart_cutoff_ms);
            let session_interrupted = summary.exists && summary.turn_interrupted;
            let stopped = !finished
                && !empty_session
                && (was_running
                    || (meta.restore_state.as_deref() == Some("active")
                        && session_interrupted));
            if stopped && !canceled && !already_paused {
                meta.restore_state = Some("interrupted".into());
                meta.resume_pending = true;
                if let Some(name) = meta.agent_name.as_deref() {
                    let _ = crate::skill_tools::set_restore_state(
                        &cfg.agent_skills_dir,
                        name,
                        "interrupted",
                    );
                }
            }
            // Close any interval left open across the stop without counting
            // the downtime as active execution time.
            if let Some(since) = meta.active_since.take() {
                let end = summary
                    .last_activity_ms
                    .unwrap_or(since)
                    .max(since)
                    .min(now);
                meta.execution_ms = meta.execution_ms.saturating_add(end.saturating_sub(since));
            }
        }
        track_execution_time(&mut meta, &status, now);
        if (
            meta.execution_ms,
            meta.active_since,
            meta.restore_state.clone(),
            meta.resume_pending,
            meta.resume_reason.clone(),
        ) != persisted_before
        {
            if let Some(stored) = store.chats.get_mut(&agent.pane_id) {
                stored.execution_ms = meta.execution_ms;
                stored.active_since = meta.active_since;
                stored.restore_state = meta.restore_state.clone();
                stored.resume_pending = meta.resume_pending;
                stored.resume_reason = meta.resume_reason.clone();
            }
            store_changed = true;
        }
        let execution_ms = meta.execution_ms;
        let model = meta
            .model
            .clone()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| summary.model.clone())
            .or_else(|| {
                agent
                    .state_labels
                    .get("model")
                    .cloned()
            });
        let has_session = summary.exists;

        let chat = ChatView {
            id: agent.pane_id.clone(),
            pane_id: agent.pane_id.clone(),
            terminal_id: if agent.terminal_id.is_empty() {
                pane.map(|p| p.terminal_id.clone()).unwrap_or_default()
            } else {
                agent.terminal_id.clone()
            },
            workspace_id: agent.workspace_id.clone(),
            workspace_label,
            workspace_number: workspace.map(|w| w.number).unwrap_or(usize::MAX),
            tab_id: agent.tab_id.clone(),
            tab_label,
            title,
            agent_name,
            agent_kind: agent.agent.clone(),
            status,
            status_label,
            interactive_ready: agent.interactive_ready,
            launch_pending: agent.launch_pending,
            exit_reason: agent.exit_reason.clone(),
            exit_output: agent.exit_output.clone(),
            exit_unexpected: agent.exit_unexpected,
            restart_blocked: agent.restart_blocked,
            cwd,
            focused: agent.focused,
            session_path: session_path_string.clone(),
            session_id: summary
                .session_id
                .clone()
                .or_else(|| reported_id.map(ToOwned::to_owned)),
            model,
            provider: meta.provider.clone(),
            model_options: meta.model_options.clone().normalized(),
            system_prompt: meta.system_prompt.clone(),
            message_revision: session_summary_revision(&summary, session_path_string.as_deref()),
            message_count: summary.message_count,
            preview: summary.preview.clone(),
            last_activity: summary.last_activity.clone(),
            last_activity_ms: summary.last_activity_ms,
            created_at: meta.created_at,
            network: meta.network.normalized(),
            has_session,
            team_id: meta.team_id.clone(),
            team_name,
            team_role: meta.team_role.clone(),
            skills: meta.skills.clone(),
            skill_tools: meta.skill_tools.clone(),
            allow_skill_tools: meta.allow_skill_tools,
            restore_state: meta.restore_state.clone(),
            limits: meta.limits.clone().normalized(),
            execution_ms,
            active_since: meta.active_since,
            input_tokens: summary.input_tokens,
            output_tokens: summary.output_tokens,
            limit_hit: meta.limit_hit.clone(),
        };
        let tab_number = tab.map(|t| t.number).unwrap_or(usize::MAX);
        let pane_order = pane_order_key(&agent.pane_id);
        chats.push((chat.workspace_number, tab_number, pane_order, chat));
    }
    chats.sort_by(|a, b| {
        (a.0, a.1, a.2)
            .cmp(&(b.0, b.1, b.2))
            .then_with(|| a.3.title.cmp(&b.3.title))
    });
    let chats: Vec<ChatView> = chats.into_iter().map(|(_, _, _, c)| c).collect();
    let live_chat_ids: HashSet<&str> = chats.iter().map(|c| c.id.as_str()).collect();
    observed.retain(|id| live_chat_ids.contains(id.as_str()));

    let live_workspace_ids: std::collections::HashSet<String> = snapshot
        .workspaces
        .iter()
        .map(|w| w.workspace_id.clone())
        .collect();
    let archived_before = store.archived_workspaces.len();
    store
        .archived_workspaces
        .retain(|id| live_workspace_ids.contains(id));
    if store.archived_workspaces.len() != archived_before {
        store_changed = true;
    }
    let archived_set: std::collections::HashSet<String> =
        store.archived_workspaces.iter().cloned().collect();
    let mut workspaces: Vec<WorkspaceView> = snapshot
        .workspaces
        .iter()
        .map(|w| {
            let chat_count = chats
                .iter()
                .filter(|c| c.workspace_id == w.workspace_id)
                .count();
            let cwd = store
                .workspace_roots
                .get(&w.workspace_id)
                .cloned()
                .or_else(|| {
                    snapshot
                        .panes
                        .iter()
                        .find(|p| p.workspace_id == w.workspace_id)
                        .and_then(|p| p.foreground_cwd.clone().or_else(|| p.cwd.clone()))
                });
            WorkspaceView {
                id: w.workspace_id.clone(),
                label: w.label.clone(),
                number: w.number,
                focused: w.focused,
                active_tab_id: w.active_tab_id.clone(),
                chat_count,
                cwd,
                agent_status: w.agent_status.clone(),
                archived: archived_set.contains(&w.workspace_id),
            }
        })
        .collect();
    workspaces.sort_by_key(|w| w.number);

    (
        AppView {
            connected: true,
            error: None,
            roost_version: snapshot.version,
            generated_at: unix_ms(),
            workspaces,
            chats,
            network_backend: cfg.network_backend.clone(),
        },
        store_changed,
    )
}

/// Count time spent actively executing (working or starting). Pauses, waiting
/// for input, and idle time do not consume the budget. Returns true when the
/// persisted tracking fields changed.
pub fn track_execution_time(meta: &mut ChatMeta, status: &str, now: u64) -> bool {
    let active = matches!(status, "working" | "starting");
    match (active, meta.active_since) {
        (true, None) => {
            meta.active_since = Some(now);
            true
        }
        (false, Some(since)) => {
            meta.execution_ms = meta.execution_ms.saturating_add(now.saturating_sub(since));
            meta.active_since = None;
            true
        }
        _ => false,
    }
}

fn session_summary_revision(summary: &SessionSummary, path: Option<&str>) -> String {
    if path.is_none() {
        "none".into()
    } else if !summary.exists {
        format!("pending:{}", summary.revision)
    } else {
        summary.revision.clone()
    }
}

fn pane_order_key(pane_id: &str) -> usize {
    pane_id
        .rsplit(':')
        .next()
        .and_then(|s| s.strip_prefix('p'))
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(usize::MAX)
}

fn choose_title(
    meta_title: Option<&str>,
    tab: Option<&TabRaw>,
    agent_name: Option<&str>,
    display: Option<&str>,
    kind: &str,
) -> String {
    if let Some(title) = meta_title.map(str::trim).filter(|s| !s.is_empty()) {
        return title.to_string();
    }
    if let Some(agent_name) = agent_name.map(str::trim).filter(|s| !s.is_empty()) {
        return agent_name.to_string();
    }
    if let Some(tab) = tab {
        let label = tab.label.trim();
        if !label.is_empty() && label.parse::<usize>().is_err() {
            return label.to_string();
        }
    }
    if let Some(display) = display.map(str::trim).filter(|s| !s.is_empty()) {
        return display.to_string();
    }
    format!("{} agent", kind)
}

pub const AUTO_RESUME_PREFIX: &str = "[Stormo auto-resume]\n";
pub const RECOVERY_PREFIX: &str = "[Stormo recovery]\n";

/// Build the crash-context block injected into recovery prompts.
pub fn format_crash_context(exit_reason: Option<&str>, exit_output: Option<&str>) -> String {
    let reason = exit_reason
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("agent process stopped unexpectedly");
    let mut context = reason.to_string();
    if let Some(output) = exit_output.map(str::trim).filter(|value| !value.is_empty()) {
        let chars: Vec<char> = output.chars().collect();
        let start = chars.len().saturating_sub(2000);
        let tail: String = chars[start..].iter().collect();
        context.push_str("\n\nRecent terminal output (tail):\n");
        context.push_str(&tail);
    }
    context
}

/// Prompt for automatic/manual resume of an interrupted or crashed agent.
pub fn continue_prompt(crash_context: Option<&str>) -> String {
    let Some(context) = crash_context.map(str::trim).filter(|value| !value.is_empty()) else {
        return "Continue".to_string();
    };
    format!(
        "{AUTO_RESUME_PREFIX}Your previous process stopped unexpectedly: {context}\n\nAvoid repeating the cause of the failure. Continue the task from where you left off."
    )
}

/// Prompt when the user sends a message to a stopped agent: restart the agent,
/// tell it why the previous process stopped, and include the user's guidance
/// for it to read before continuing.
pub fn user_recovery_prompt(crash_context: Option<&str>, user_prompt: &str) -> String {
    let Some(context) = crash_context.map(str::trim).filter(|value| !value.is_empty()) else {
        return user_prompt.to_string();
    };
    format!(
        "{RECOVERY_PREFIX}Your previous process stopped unexpectedly: {context}\n\nAvoid repeating the cause of the failure.\n\nUser message:\n{user_prompt}"
    )
}

fn normalize_status(status: &str, launch_pending: bool) -> String {
    if launch_pending {
        return "starting".into();
    }
    match status {
        "idle" | "working" | "blocked" | "done" | "exited" | "unknown" => status.to_string(),
        _ => "unknown".into(),
    }
}

fn status_label(status: &str, labels: &HashMap<String, String>) -> String {
    if let Some(label) = labels.get(status) {
        if !label.trim().is_empty() {
            return label.clone();
        }
    }
    match status {
        "idle" => "Ready",
        "working" => "Working",
        "blocked" => "Needs input",
        "done" => "Done",
        "exited" => "Exited",
        "starting" => "Starting",
        _ => "Unknown",
    }
    .to_string()
}

#[derive(Debug, Serialize)]
pub struct PolicyFile {
    pub version: u32,
    pub updated_at: u64,
    pub tokens: HashMap<String, PolicyToken>,
    pub always_allow: Vec<String>,
    /// Hosts required for model API traffic; allowed for every chat policy.
    #[serde(default)]
    pub model_hosts: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct PolicyToken {
    pub chat_id: String,
    pub agent: Option<String>,
    pub policy: String,
    pub allow: Vec<String>,
    pub updated_at: u64,
}

pub fn write_policy_file(cfg: &Config, store: &Store) {
    let mut tokens = HashMap::new();
    for (chat_id, meta) in &store.chats {
        let network = meta.network.clone().normalized();
        tokens.insert(
            meta.token.clone(),
            PolicyToken {
                chat_id: chat_id.clone(),
                agent: meta.agent_name.clone(),
                policy: network.mode,
                allow: network.allow,
                updated_at: unix_ms(),
            },
        );
    }
    let file = PolicyFile {
        version: 1,
        updated_at: unix_ms(),
        tokens,
        always_allow: cfg.network_default_allow.clone(),
        model_hosts: crate::providers::model_hosts(store),
    };
    if let Some(parent) = cfg.policy_file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&file) {
        let tmp = cfg.policy_file.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
            }
            let _ = std::fs::rename(&tmp, &cfg.policy_file);
        }
    }
}
