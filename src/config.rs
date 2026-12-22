use std::env;
use std::path::PathBuf;

use crate::state::ModelOptions;

#[derive(Debug, Clone)]
pub struct Config {
    pub bind_addr: String,
    pub roost_socket: PathBuf,
    pub pi_agent_dir: PathBuf,
    pub agent_state_dir: PathBuf,
    pub sandbox_enabled: bool,
    pub skills_dir: PathBuf,
    pub user_skills_dir: PathBuf,
    pub session_skills_dir: PathBuf,
    pub agent_skills_dir: PathBuf,
    pub data_dir: PathBuf,
    pub policy_file: PathBuf,
    pub default_cwd: String,
    pub default_provider: String,
    pub default_model: String,
    /// Optional declarative provider/model catalogue mounted with the deploy.
    pub providers_config_file: PathBuf,
    /// Defaults declared in the catalogue file (overridden by Settings and
    /// used as a fallback over the environment defaults).
    pub catalog_default_provider: Option<String>,
    pub catalog_default_model: Option<String>,
    pub catalog_default_model_options: ModelOptions,
    pub egress_proxy_host: String,
    pub egress_proxy_port: u16,
    pub default_network_policy: String,
    pub network_default_allow: Vec<String>,
    pub network_backend: String,
    pub max_terminal_lines: u32,
    pub llm_base_url: String,
    pub llm_upstream_url: String,
    pub llm_api: String,
    pub llm_api_key: String,
    pub llm_context_window: u64,
    pub llm_supports_images: bool,
    pub llm_compat_no_developer_role: bool,
    pub llm_compat_no_reasoning_effort: bool,
    pub model_relay_url: String,
    pub relay_routes_file: PathBuf,
    pub llm_plan_timeout_secs: u64,
    /// Maximum number of chats/agents allowed to exist at once.
    pub max_chats: usize,
    /// Maximum number of teams allowed to exist at once.
    pub max_teams: usize,
    /// Maximum concurrent expensive API operations (chat/team/skill creation).
    pub max_concurrent_requests: usize,
    /// Maximum concurrent SSE state streams.
    pub max_sse_connections: usize,
    /// Hostnames allowed in Host/Origin headers (IP literals are also allowed).
    pub allowed_hosts: Vec<String>,
    /// Shared secret used to authenticate the internal model relay.
    pub relay_token_file: PathBuf,
}

impl Config {
    pub fn from_env() -> Self {
        let data_dir = PathBuf::from(env_or("DATA_DIR", "/data/app"));
        let policy_file = PathBuf::from(env_or("POLICY_FILE", "/data/policy/policies.json"));
        let egress_proxy_host = env_or("EGRESS_PROXY_HOST", "egress-proxy");
        let egress_proxy_port = env_or("EGRESS_PROXY_PORT", "8888")
            .parse()
            .unwrap_or(8888);
        let default_network_policy =
            normalize_policy_mode(&env_or("DEFAULT_NETWORK_POLICY", "allowlist"));
        let network_default_allow = parse_allow_list(&env_or("NETWORK_DEFAULT_ALLOW", ""));
        let max_terminal_lines = env_or("MAX_TERMINAL_LINES", "240")
            .parse()
            .unwrap_or(240);
        let llm_plan_timeout_secs = env_or("LLM_PLAN_TIMEOUT_SECS", "90")
            .parse()
            .unwrap_or(90);
        let max_chats = env_or("MAX_CHATS", "32").parse().unwrap_or(32).clamp(1, 256);
        let max_teams = env_or("MAX_TEAMS", "16").parse().unwrap_or(16).clamp(1, 128);
        let max_concurrent_requests = env_or("MAX_CONCURRENT_REQUESTS", "16")
            .parse()
            .unwrap_or(16)
            .clamp(1, 128);
        let max_sse_connections = env_or("MAX_SSE_CONNECTIONS", "64")
            .parse()
            .unwrap_or(64)
            .clamp(1, 512);
        let allowed_hosts = parse_host_list(&env_or(
            "STORMO_ALLOWED_HOSTS",
            "localhost,127.0.0.1,::1,app",
        ));
        let relay_token_file = PathBuf::from(env_or(
            "RELAY_TOKEN_FILE",
            "/data/relay/relay.token",
        ));

        Self {
            bind_addr: env_or("BIND_ADDR", "0.0.0.0:3000"),
            roost_socket: PathBuf::from(env_or("ROOST_SOCKET", "/run/roost/roost.sock")),
            pi_agent_dir: PathBuf::from(env_or("PI_AGENT_DIR", "/data/pi-agent")),
            agent_state_dir: PathBuf::from(env_or("AGENT_STATE_DIR", "/data/agent-state")),
            sandbox_enabled: env_or("AGENT_SANDBOX", "1") != "0",
            skills_dir: PathBuf::from(env_or("SKILLS_DIR", "/data/skills")),
            user_skills_dir: PathBuf::from(env_or("USER_SKILLS_DIR", "/data/user-skills")),
            session_skills_dir: PathBuf::from(env_or("SESSION_SKILLS_DIR", "/data/session-skills")),
            agent_skills_dir: PathBuf::from(env_or("AGENT_SKILLS_DIR", "/data/agent-skills")),
            data_dir,
            policy_file,
            default_cwd: env_or("DEFAULT_CWD", "/workspace"),
            default_provider: env_or("PI_PROVIDER", "ollama"),
            default_model: env_or("PI_MODEL", ""),
            providers_config_file: PathBuf::from(env_or(
                "PROVIDERS_CONFIG_FILE",
                "/config/providers.json",
            )),
            catalog_default_provider: None,
            catalog_default_model: None,
            catalog_default_model_options: ModelOptions::default(),
            egress_proxy_host,
            egress_proxy_port,
            default_network_policy,
            network_default_allow,
            network_backend: env_or("NETWORK_BACKEND", "egress-proxy"),
            max_terminal_lines,
            llm_base_url: env_or("LLM_BASE_URL", "http://model-relay:18999/v1"),
            llm_upstream_url: env_or("LLM_UPSTREAM_URL", "http://host.docker.internal:11434"),
            llm_api: env_or("LLM_API", "openai-completions"),
            llm_api_key: env_or("LLM_API_KEY", "ollama"),
            llm_context_window: env_or("LLM_CONTEXT_WINDOW", "262144")
                .parse()
                .unwrap_or(262144),
            llm_supports_images: env_or("LLM_SUPPORTS_IMAGES", "1") != "0",
            llm_compat_no_developer_role: env_or("LLM_COMPAT_NO_DEVELOPER_ROLE", "1") != "0",
            llm_compat_no_reasoning_effort: env_or("LLM_COMPAT_NO_REASONING_EFFORT", "1") != "0",
            model_relay_url: env_or("MODEL_RELAY_URL", "http://model-relay:18999"),
            relay_routes_file: PathBuf::from(env_or(
                "RELAY_ROUTES_FILE",
                "/data/relay/routes.json",
            )),
            llm_plan_timeout_secs,
            max_chats,
            max_teams,
            max_concurrent_requests,
            max_sse_connections,
            allowed_hosts,
            relay_token_file,
        }
    }

    pub fn proxy_url_for_token(&self, token: &str) -> String {
        format!(
            "http://{}:{}@{}:{}",
            token, token, self.egress_proxy_host, self.egress_proxy_port
        )
    }

    pub fn access_log_path(&self) -> PathBuf {
        self.policy_file
            .parent()
            .unwrap_or_else(|| std::path::Path::new("/data/policy"))
            .join("access.log.jsonl")
    }
}

fn env_or(key: &str, default: &str) -> String {
    match env::var(key) {
        Ok(v) if !v.trim().is_empty() => v,
        _ => default.to_string(),
    }
}

pub fn normalize_policy_mode(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "none" | "deny" | "offline" | "blocked" => "none".to_string(),
        "unrestricted" | "full" | "allow" | "open" => "unrestricted".to_string(),
        _ => "allowlist".to_string(),
    }
}

pub fn parse_host_list(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in input.split(|c| c == ',' || c == '\n' || c == ';' || c == ' ') {
        let host = raw.trim().trim_matches(|c| c == '[' || c == ']').to_ascii_lowercase();
        if !host.is_empty() && !out.contains(&host) {
            out.push(host);
        }
    }
    out
}

pub fn parse_allow_list(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in input.split(|c| c == ',' || c == '\n' || c == ';') {
        let entry = normalize_allow_entry(raw);
        if !entry.is_empty() && !out.contains(&entry) {
            out.push(entry);
        }
    }
    out
}

pub fn normalize_allow_entry(raw: &str) -> String {
    let mut s = raw.trim().to_ascii_lowercase();
    if s.is_empty() {
        return s;
    }
    if let Some(pos) = s.find("://") {
        s = s[pos + 3..].to_string();
    }
    if let Some(pos) = s.find('/') {
        s.truncate(pos);
    }
    if let Some(pos) = s.rfind('@') {
        s = s[pos + 1..].to_string();
    }
    // Strip port unless it is a bracketed IPv6 address.
    if !s.starts_with('[') {
        if let Some(pos) = s.rfind(':') {
            if s[pos + 1..].chars().all(|c| c.is_ascii_digit()) {
                s.truncate(pos);
            }
        }
    }
    while s.starts_with('.') {
        s.remove(0);
    }
    if let Some(rest) = s.strip_prefix("*.") {
        s = rest.to_string();
    }
    s
}
