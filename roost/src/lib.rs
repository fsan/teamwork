pub mod cli;
pub mod terminal;

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::terminal::{
    command_from_argv, default_shell, encode_keys, encode_submission, encode_text_for_pane,
    now_ms, process_is_alive, process_start_time, spawn_pane, AgentSession, AgentState,
    PaneIdentity, PaneRuntime, DEFAULT_COLS, DEFAULT_ROWS,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PROTOCOL: u32 = 1;
const SETTLE_MS: u64 = 3000;
const START_TIMEOUT_MS: u64 = 30000;
/// Unexpected agent exits inside this window count toward the crash-loop guard.
const RESTART_WINDOW_MS: u64 = 5 * 60 * 1000;
/// After this many unexpected exits in the window, stop automatic restarts.
const MAX_RECENT_EXITS: usize = 3;

#[derive(Debug, Clone)]
pub struct RpcError {
    pub code: String,
    pub message: String,
}

impl RpcError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
        }
    }
}

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for RpcError {}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pane {
    pub num: u64,
    pub terminal_num: u64,
    pub cwd: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub agent: Option<AgentState>,
    /// Per-pane capability token that lets the agent's Pi extension report its
    /// own status to Roost without granting full control of the control socket.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_token: Option<String>,
    #[serde(skip)]
    pub runtime: Option<Arc<PaneRuntime>>,
}

impl Pane {
    pub fn terminal_id(&self) -> String {
        format!("term{}", self.terminal_num)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tab {
    pub num: u64,
    pub label: String,
    #[serde(default)]
    pub active_pane: usize,
    #[serde(default)]
    pub panes: Vec<Pane>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub num: u64,
    pub label: String,
    #[serde(default)]
    pub active_tab: usize,
    #[serde(default)]
    pub tabs: Vec<Tab>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PersistedState {
    #[serde(default)]
    pub next_workspace: u64,
    #[serde(default)]
    pub next_tab: u64,
    #[serde(default)]
    pub next_pane: u64,
    #[serde(default)]
    pub next_terminal: u64,
    #[serde(default)]
    pub focused_pane: Option<u64>,
    #[serde(default)]
    pub workspaces: Vec<Workspace>,
}

pub struct State {
    pub data: PersistedState,
    pub state_path: PathBuf,
    pub socket_path: PathBuf,
}

impl State {
    pub fn save(&self) {
        save_state_file(&self.state_path, &self.data);
    }
}

pub fn ws_id(num: u64) -> String {
    format!("w{num}")
}

pub fn tab_id(ws_num: u64, tab_num: u64) -> String {
    format!("w{ws_num}:t{tab_num}")
}

pub fn pane_id(ws_num: u64, pane_num: u64) -> String {
    format!("w{ws_num}:p{pane_num}")
}

fn save_state_file(path: &Path, data: &PersistedState) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let Ok(bytes) = serde_json::to_vec_pretty(data) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, &bytes).is_ok() {
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
        let _ = fs::rename(&tmp, path);
    }
}

pub fn load_state_file(path: &Path) -> PersistedState {
    let mut data = fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<PersistedState>(&bytes).ok())
        .unwrap_or_default();
    fix_state(&mut data);
    data
}

fn fix_state(data: &mut PersistedState) {
    data.workspaces.retain(|ws| !ws.tabs.is_empty());
    let mut max_ws = 0u64;
    let mut max_tab = 0u64;
    let mut max_pane = 0u64;
    let mut max_term = 0u64;
    for ws in &mut data.workspaces {
        max_ws = max_ws.max(ws.num);
        if ws.tabs.is_empty() {
            continue;
        }
        if ws.active_tab >= ws.tabs.len() {
            ws.active_tab = 0;
        }
        for tab in &mut ws.tabs {
            max_tab = max_tab.max(tab.num);
            if tab.panes.is_empty() {
                continue;
            }
            if tab.active_pane >= tab.panes.len() {
                tab.active_pane = 0;
            }
            for pane in &tab.panes {
                max_pane = max_pane.max(pane.num);
                max_term = max_term.max(pane.terminal_num);
            }
        }
        ws.tabs.retain(|tab| !tab.panes.is_empty());
    }
    data.workspaces.retain(|ws| !ws.tabs.is_empty());
    data.next_workspace = data.next_workspace.max(max_ws + 1).max(1);
    data.next_tab = data.next_tab.max(max_tab + 1).max(1);
    data.next_pane = data.next_pane.max(max_pane + 1).max(1);
    data.next_terminal = data.next_terminal.max(max_term + 1).max(1);
    let focused_exists = data.focused_pane.and_then(|num| find_pane_by_num(data, num)).is_some();
    if !focused_exists {
        data.focused_pane = first_pane_num(data);
    }
}

fn find_pane_by_num(data: &PersistedState, num: u64) -> Option<(usize, usize, usize)> {
    for (wi, ws) in data.workspaces.iter().enumerate() {
        for (ti, tab) in ws.tabs.iter().enumerate() {
            for (pi, pane) in tab.panes.iter().enumerate() {
                if pane.num == num {
                    return Some((wi, ti, pi));
                }
            }
        }
    }
    None
}

fn first_pane_num(data: &PersistedState) -> Option<u64> {
    data.workspaces
        .iter()
        .flat_map(|ws| ws.tabs.iter())
        .flat_map(|tab| tab.panes.iter())
        .map(|pane| pane.num)
        .next()
}

fn locate_workspace(data: &PersistedState, workspace_id: &str) -> Option<usize> {
    data.workspaces
        .iter()
        .position(|ws| ws_id(ws.num) == workspace_id)
}

fn locate_tab(data: &PersistedState, tab_id_value: &str) -> Option<(usize, usize)> {
    for (wi, ws) in data.workspaces.iter().enumerate() {
        for (ti, tab) in ws.tabs.iter().enumerate() {
            if tab_id(ws.num, tab.num) == tab_id_value {
                return Some((wi, ti));
            }
        }
    }
    None
}

fn locate_pane(data: &PersistedState, pane_id_value: &str) -> Option<(usize, usize, usize)> {
    for (wi, ws) in data.workspaces.iter().enumerate() {
        for (ti, tab) in ws.tabs.iter().enumerate() {
            for (pi, pane) in tab.panes.iter().enumerate() {
                if pane_id(ws.num, pane.num) == pane_id_value
                    || pane.terminal_id() == pane_id_value
                {
                    return Some((wi, ti, pi));
                }
            }
        }
    }
    None
}

fn resolve_agent_target(
    data: &PersistedState,
    target: &str,
) -> Result<(usize, usize, usize), RpcError> {
    if let Some(loc) = locate_pane(data, target) {
        if data.workspaces[loc.0].tabs[loc.1].panes[loc.2]
            .agent
            .is_some()
        {
            return Ok(loc);
        }
        return Err(RpcError::new(
            "agent_not_found",
            format!("agent target {target} not found"),
        ));
    }
    let mut matches = Vec::new();
    for (wi, ws) in data.workspaces.iter().enumerate() {
        for (ti, tab) in ws.tabs.iter().enumerate() {
            for (pi, pane) in tab.panes.iter().enumerate() {
                if let Some(agent) = &pane.agent {
                    if agent.name.as_deref() == Some(target) {
                        matches.push((wi, ti, pi));
                    }
                }
            }
        }
    }
    match matches.len() {
        0 => Err(RpcError::new(
            "agent_not_found",
            format!("agent target {target} not found"),
        )),
        1 => Ok(matches[0]),
        _ => Err(RpcError::new(
            "agent_target_ambiguous",
            format!("agent target {target} is ambiguous"),
        )),
    }
}

fn resolve_pane_target(
    data: &PersistedState,
    target: &str,
) -> Result<(usize, usize, usize), RpcError> {
    locate_pane(data, target).ok_or_else(|| {
        RpcError::new("pane_not_found", format!("pane target {target} not found"))
    })
}

fn is_valid_agent_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some('a'..='z'))
        && name.len() <= 32
        && chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '-' | '_'))
}

fn name_taken(data: &PersistedState, name: &str, except_pane_num: Option<u64>) -> bool {
    data.workspaces.iter().any(|ws| {
        ws.tabs.iter().any(|tab| {
            tab.panes.iter().any(|pane| {
                Some(pane.num) != except_pane_num
                    && pane
                        .agent
                        .as_ref()
                        .and_then(|a| a.name.as_deref())
                        == Some(name)
            })
        })
    })
}

fn validate_resume_argv(argv: &[String]) -> Result<(), String> {
    let Some(command) = argv.first() else {
        return Err("resume_argv must not be empty".into());
    };
    if argv.len() > 64 {
        return Err("resume_argv allows at most 64 arguments".into());
    }
    if argv.iter().map(String::len).sum::<usize>() > 8192 {
        return Err("resume_argv allows at most 8192 bytes".into());
    }
    if argv.iter().any(|arg| arg.chars().any(char::is_control)) {
        return Err("resume_argv must not contain control characters".into());
    }
    if argv.iter().any(|arg| arg.contains('\'')) {
        return Err("resume_argv must not contain apostrophes".into());
    }
    let plain_command = !command.is_empty()
        && !command.starts_with('-')
        && command
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'));
    if !plain_command {
        return Err("resume_argv must start with a plain command name, not a path".into());
    }
    Ok(())
}

#[derive(Debug, Default, Clone)]
struct AgentExitReport {
    status: Option<i32>,
    signal: Option<i32>,
    oom_kill: bool,
    unexpected: Option<bool>,
}

fn exit_report_path(env: &BTreeMap<String, String>) -> Option<PathBuf> {
    if let Some(path) = env
        .get("STORMO_AGENT_EXIT_FILE")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
    {
        return Some(PathBuf::from(path));
    }
    env.get("PI_CODING_AGENT_DIR")
        .map(|dir| dir.trim())
        .filter(|dir| !dir.is_empty())
        .map(|dir| PathBuf::from(dir).join("pi-exit.json"))
}

fn read_agent_exit_report(env: &BTreeMap<String, String>) -> Option<AgentExitReport> {
    let path = exit_report_path(env)?;
    let text = fs::read_to_string(path).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    Some(AgentExitReport {
        status: value.get("status").and_then(Value::as_i64).map(|n| n as i32),
        signal: value
            .get("signal")
            .and_then(Value::as_i64)
            .filter(|n| *n > 0)
            .map(|n| n as i32),
        oom_kill: value
            .get("oom_kill")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        unexpected: value.get("unexpected").and_then(Value::as_bool),
    })
}

fn signal_name(signal: i32) -> &'static str {
    match signal {
        1 => "SIGHUP",
        2 => "SIGINT",
        3 => "SIGQUIT",
        4 => "SIGILL",
        6 => "SIGABRT",
        7 => "SIGBUS",
        8 => "SIGFPE",
        9 => "SIGKILL",
        11 => "SIGSEGV",
        13 => "SIGPIPE",
        14 => "SIGALRM",
        15 => "SIGTERM",
        24 => "SIGXCPU",
        25 => "SIGXFSZ",
        _ => "signal",
    }
}

fn describe_agent_exit(report: Option<&AgentExitReport>) -> (String, bool) {
    let Some(report) = report else {
        return ("agent process exited unexpectedly".into(), true);
    };
    if let Some(signal) = report.signal {
        let name = signal_name(signal);
        let reason = if report.oom_kill {
            format!("killed by {name} (OOM kill)")
        } else if name == "signal" {
            format!("killed by signal {signal}")
        } else {
            format!("killed by {name} (signal {signal})")
        };
        return (reason, true);
    }
    if let Some(status) = report.status {
        if status == 0 {
            return ("exited with status 0".into(), false);
        }
        let reason = if report.oom_kill {
            format!("killed by OOM (exit status {status})")
        } else {
            format!("exited with status {status}")
        };
        let unexpected = report.unexpected.unwrap_or(true);
        return (reason, unexpected);
    }
    ("agent process exited unexpectedly".into(), true)
}

fn capture_exit_output(runtime: Option<&PaneRuntime>) -> Option<String> {
    let runtime = runtime?;
    let (text, _) = {
        let terminal = runtime.terminal.lock().ok()?;
        terminal.read("visible", Some(12), "text", true)
    };
    let keywords = [
        "error",
        "panic",
        "killed",
        "fatal",
        "exception",
        "traceback",
        "out of memory",
        "oom",
        "segmentation",
        "sigkill",
        "sigsegv",
        "sigterm",
        "aborted",
        "failed",
        "denied",
    ];
    let useful: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| {
            if line.is_empty() {
                return false;
            }
            // Skip box-drawing separators and the pane shell prompt.
            if line.chars().all(|ch| !ch.is_alphanumeric()) {
                return false;
            }
            if line.starts_with("root@") && line.ends_with('#') {
                return false;
            }
            let lower = line.to_ascii_lowercase();
            keywords.iter().any(|keyword| lower.contains(keyword))
        })
        .collect();
    if useful.is_empty() {
        return None;
    }
    let joined = useful.join("\n");
    let chars: Vec<char> = joined.chars().collect();
    let start = chars.len().saturating_sub(2000);
    Some(chars[start..].iter().collect())
}

fn mark_agent_process_exited(
    agent: &mut AgentState,
    runtime: Option<&PaneRuntime>,
    env: &BTreeMap<String, String>,
    now: u64,
) -> bool {
    if agent.process_exited {
        return false;
    }
    let report = read_agent_exit_report(env);
    let (reason, unexpected) = describe_agent_exit(report.as_ref());
    let output = capture_exit_output(runtime);
    let previous_status = agent.status.clone();
    let previous_message = agent.message.clone();
    agent.process_exited = true;
    agent.launch_pending = false;
    agent.interactive_ready = false;
    agent.exit_reason = Some(reason.clone());
    agent.exit_output = output;
    agent.exit_unexpected = unexpected;
    if unexpected {
        agent.recent_exits_ms.push(now);
        agent
            .recent_exits_ms
            .retain(|ts| now.saturating_sub(*ts) <= RESTART_WINDOW_MS);
        if agent.recent_exits_ms.len() >= MAX_RECENT_EXITS {
            agent.auto_restart_blocked = true;
        }
    }
    let message = if unexpected && agent.auto_restart_blocked {
        format!(
            "agent process stopped repeatedly ({}); {} unexpected exits within {} minutes — unable to continue automatically",
            reason,
            agent.recent_exits_ms.len(),
            RESTART_WINDOW_MS / 60_000
        )
    } else if unexpected {
        format!("agent process stopped unexpectedly: {reason}")
    } else {
        format!("agent process exited: {reason}")
    };
    agent.status = "exited".into();
    agent.message = Some(message);
    if previous_status != agent.status || previous_message != agent.message {
        agent.state_seq = agent.state_seq.saturating_add(1);
    }
    true
}

fn agent_process_alive(agent: &AgentState, runtime: Option<&PaneRuntime>) -> bool {
    if agent.process_exited {
        return false;
    }
    if let Some(pid) = agent.agent_pid {
        return process_is_alive(pid, agent.agent_pid_start_time);
    }
    match runtime {
        Some(runtime) => runtime.agent_process_running(),
        // Without a runtime (e.g. while restoring) we cannot conclude death.
        None => true,
    }
}

fn reconcile_agent_at(
    agent: &mut AgentState,
    runtime: Option<&PaneRuntime>,
    env: &BTreeMap<String, String>,
    now: u64,
) -> bool {
    let mut changed = false;
    if agent.launch_pending && now >= agent.launch_started_ms.saturating_add(SETTLE_MS) {
        if agent.status == "blocked" {
            agent.launch_pending = false;
            agent.interactive_ready = true;
            changed = true;
        } else if agent.reported_state
            || agent.process_started
            || now >= agent.launch_started_ms.saturating_add(START_TIMEOUT_MS)
        {
            agent.launch_pending = false;
            agent.interactive_ready = true;
            if !agent.reported_state && agent.status == "unknown" {
                agent.status = "idle".into();
            }
            changed = true;
        }
    }
    // Once the agent process has reported itself, keep checking that the
    // actual process is still alive. Pi can be killed (e.g. OOM SIGKILL) while
    // the pane shell stays alive, which would otherwise leave it "working"
    // forever because the killed process never sends an idle/done report.
    if !agent.process_exited {
        let should_check = agent.process_started
            || agent.agent_pid.is_some()
            || !agent.launch_pending;
        if should_check && !agent_process_alive(agent, runtime) {
            changed |= mark_agent_process_exited(agent, runtime, env, now);
        }
    }
    changed
}

fn reconcile_all(data: &mut PersistedState, now: u64) -> bool {
    let mut changed = false;
    for ws in &mut data.workspaces {
        for tab in &mut ws.tabs {
            for pane in &mut tab.panes {
                let runtime = pane.runtime.clone();
                let env = pane.env.clone();
                if let Some(agent) = pane.agent.as_mut() {
                    changed |= reconcile_agent_at(agent, runtime.as_deref(), &env, now);
                }
            }
        }
    }
    changed
}

fn parse_agent_token(params: &Value) -> Option<String> {
    get_str(params, "agent_token")
        .map(str::trim)
        .filter(|v| {
            !v.is_empty()
                && v.len() <= 128
                && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
        .map(str::to_string)
}

fn parse_env(value: Option<&Value>) -> Result<BTreeMap<String, String>, RpcError> {
    let mut out = BTreeMap::new();
    let Some(value) = value else {
        return Ok(out);
    };
    if value.is_null() {
        return Ok(out);
    }
    let Some(obj) = value.as_object() else {
        return Err(RpcError::new("invalid_env", "env must be an object"));
    };
    for (key, val) in obj {
        let mut chars = key.chars();
        let valid_key = matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid_key {
            return Err(RpcError::new(
                "invalid_env",
                format!("invalid environment variable name {key}"),
            ));
        }
        let Some(val) = val.as_str() else {
            return Err(RpcError::new(
                "invalid_env",
                format!("environment variable {key} must be a string"),
            ));
        };
        if val
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t')
        {
            return Err(RpcError::new(
                "invalid_env",
                format!("environment variable {key} contains control characters"),
            ));
        }
        out.insert(key.clone(), val.to_string());
    }
    Ok(out)
}

fn expand_tilde(raw: &str) -> String {
    if raw == "~" {
        return std::env::var("HOME").unwrap_or_else(|_| "/root".into());
    }
    if let Some(rest) = raw.strip_prefix("~/") {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/root".into());
        return format!("{}/{}", home.trim_end_matches('/'), rest);
    }
    raw.to_string()
}

fn resolve_cwd(raw: Option<&Value>, fallback: Option<&str>) -> Result<String, RpcError> {
    let supplied = raw.and_then(Value::as_str).map(str::trim).unwrap_or("");
    let chosen = if supplied.is_empty() {
        fallback.unwrap_or("").to_string()
    } else {
        expand_tilde(supplied)
    };
    let chosen = if chosen.trim().is_empty() {
        std::env::current_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "/".into())
    } else if chosen.starts_with('/') {
        chosen
    } else {
        std::env::current_dir()
            .map(|p| p.join(&chosen).to_string_lossy().to_string())
            .unwrap_or(chosen)
    };
    if !Path::new(&chosen).is_dir() {
        return Err(RpcError::new(
            "invalid_cwd",
            format!("cwd does not exist or is not a directory: {chosen}"),
        ));
    }
    Ok(chosen)
}

fn restore_cwd(saved: &str) -> String {
    if Path::new(saved).is_dir() {
        saved.to_string()
    } else {
        std::env::current_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "/".into())
    }
}

fn sanitize_label(raw: Option<&str>, fallback: impl FnOnce() -> String) -> String {
    let label: String = raw
        .unwrap_or("")
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect();
    if label.is_empty() {
        fallback()
    } else {
        label
    }
}

fn default_label_for_cwd(cwd: &str) -> String {
    Path::new(cwd)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| "workspace".into())
}

fn get_str<'a>(params: &'a Value, key: &str) -> Option<&'a str> {
    params.get(key).and_then(Value::as_str)
}

fn require_str(params: &Value, key: &str) -> Result<String, RpcError> {
    get_str(params, key)
        .map(str::to_string)
        .ok_or_else(|| RpcError::new("invalid_params", format!("missing string parameter {key}")))
}

fn get_bool(params: &Value, key: &str) -> Option<bool> {
    params.get(key).and_then(Value::as_bool)
}

fn get_u32(params: &Value, key: &str) -> Option<u32> {
    params
        .get(key)
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
}

fn pane_revision(pane: &Pane) -> u64 {
    pane.runtime
        .as_ref()
        .and_then(|rt| rt.terminal.lock().ok().map(|t| t.revision()))
        .unwrap_or(0)
}

fn pane_info_json(
    ws: &Workspace,
    tab: &Tab,
    pane: &Pane,
    focused_pane: Option<u64>,
) -> Value {
    let status = pane
        .agent
        .as_ref()
        .map(|a| a.status.clone())
        .unwrap_or_else(|| "unknown".into());
    let agent_kind = pane.agent.as_ref().map(|a| a.kind.clone());
    json!({
        "pane_id": pane_id(ws.num, pane.num),
        "terminal_id": pane.terminal_id(),
        "workspace_id": ws_id(ws.num),
        "tab_id": tab_id(ws.num, tab.num),
        "focused": Some(pane.num) == focused_pane,
        "cwd": pane.cwd,
        "foreground_cwd": pane.cwd,
        "agent": agent_kind,
        "agent_status": status,
        "title": pane.title,
        "revision": pane_revision(pane),
    })
}

fn agent_info_json(
    ws: &Workspace,
    tab: &Tab,
    pane: &Pane,
    agent: &AgentState,
    focused_pane: Option<u64>,
) -> Value {
    json!({
        "pane_id": pane_id(ws.num, pane.num),
        "terminal_id": pane.terminal_id(),
        "workspace_id": ws_id(ws.num),
        "tab_id": tab_id(ws.num, tab.num),
        "name": agent.name,
        "agent": agent.kind,
        "agent_status": agent.status,
        "title": agent.title,
        "display_agent": agent.display_agent,
        "interactive_ready": agent.interactive_ready,
        "launch_pending": agent.launch_pending,
        "focused": Some(pane.num) == focused_pane,
        "cwd": pane.cwd,
        "foreground_cwd": pane.cwd,
        "agent_session": agent.session,
        "state_labels": agent.state_labels,
        "message": agent.message,
        "state_change_seq": agent.state_seq,
        "process_started": agent.process_started,
        "process_exited": agent.process_exited,
        "agent_pid": agent.agent_pid,
        "exit_reason": agent.exit_reason,
        "exit_output": agent.exit_output,
        "exit_unexpected": agent.exit_unexpected,
        "restart_blocked": agent.auto_restart_blocked,
        "recent_exit_count": agent.recent_exits_ms.len(),
        "revision": pane_revision(pane),
    })
}

fn aggregate_status(statuses: &[&str]) -> &'static str {
    let mut blocked = false;
    let mut working = false;
    let mut exited = false;
    let mut idle = false;
    let mut done = false;
    for status in statuses {
        match *status {
            "blocked" => blocked = true,
            "working" => working = true,
            "exited" => exited = true,
            "idle" => idle = true,
            "done" => done = true,
            _ => {}
        }
    }
    if blocked {
        "blocked"
    } else if working {
        "working"
    } else if exited {
        "exited"
    } else if idle {
        "idle"
    } else if done {
        "done"
    } else {
        "unknown"
    }
}

fn workspace_info_json(ws: &Workspace, focused_pane: Option<u64>) -> Value {
    let focused = ws
        .tabs
        .iter()
        .any(|t| t.panes.iter().any(|p| Some(p.num) == focused_pane));
    let active_tab_id = ws
        .tabs
        .get(ws.active_tab)
        .or_else(|| ws.tabs.first())
        .map(|t| tab_id(ws.num, t.num))
        .unwrap_or_default();
    let pane_count: usize = ws.tabs.iter().map(|t| t.panes.len()).sum();
    let statuses: Vec<&str> = ws
        .tabs
        .iter()
        .flat_map(|t| t.panes.iter())
        .filter_map(|p| p.agent.as_ref().map(|a| a.status.as_str()))
        .collect();
    json!({
        "workspace_id": ws_id(ws.num),
        "number": ws.num,
        "label": ws.label,
        "focused": focused,
        "active_tab_id": active_tab_id,
        "agent_status": aggregate_status(&statuses),
        "pane_count": pane_count,
        "tab_count": ws.tabs.len(),
    })
}

fn tab_info_json(ws: &Workspace, tab: &Tab, focused_pane: Option<u64>) -> Value {
    let focused = tab
        .panes
        .iter()
        .any(|p| Some(p.num) == focused_pane);
    let statuses: Vec<&str> = tab
        .panes
        .iter()
        .filter_map(|p| p.agent.as_ref().map(|a| a.status.as_str()))
        .collect();
    json!({
        "tab_id": tab_id(ws.num, tab.num),
        "workspace_id": ws_id(ws.num),
        "number": tab.num,
        "label": tab.label,
        "focused": focused,
        "agent_status": aggregate_status(&statuses),
        "pane_count": tab.panes.len(),
    })
}

fn pane_info_at(data: &PersistedState, loc: (usize, usize, usize)) -> Option<Value> {
    let ws = data.workspaces.get(loc.0)?;
    let tab = ws.tabs.get(loc.1)?;
    let pane = tab.panes.get(loc.2)?;
    Some(pane_info_json(ws, tab, pane, data.focused_pane))
}

fn agent_info_at(data: &PersistedState, loc: (usize, usize, usize)) -> Option<Value> {
    let ws = data.workspaces.get(loc.0)?;
    let tab = ws.tabs.get(loc.1)?;
    let pane = tab.panes.get(loc.2)?;
    let agent = pane.agent.as_ref()?;
    Some(agent_info_json(ws, tab, pane, agent, data.focused_pane))
}

fn snapshot_value(state: &mut State) -> Value {
    let now = now_ms();
    if reconcile_all(&mut state.data, now) {
        state.save();
    }
    let data = &state.data;
    let focused = data.focused_pane;
    let mut workspaces = Vec::new();
    let mut tabs = Vec::new();
    let mut panes = Vec::new();
    let mut agents = Vec::new();
    for ws in &data.workspaces {
        workspaces.push(workspace_info_json(ws, focused));
        for tab in &ws.tabs {
            tabs.push(tab_info_json(ws, tab, focused));
            for pane in &tab.panes {
                panes.push(pane_info_json(ws, tab, pane, focused));
                if let Some(agent) = &pane.agent {
                    agents.push(agent_info_json(ws, tab, pane, agent, focused));
                }
            }
        }
    }
    let focus_loc = focused.and_then(|num| find_pane_by_num(data, num));
    let focused_workspace_id = focus_loc.map(|(wi, _, _)| ws_id(data.workspaces[wi].num));
    let focused_tab_id = focus_loc.map(|(wi, ti, _)| {
        let ws = &data.workspaces[wi];
        tab_id(ws.num, ws.tabs[ti].num)
    });
    let focused_pane_id = focus_loc.map(|(wi, ti, pi)| {
        let ws = &data.workspaces[wi];
        pane_id(ws.num, ws.tabs[ti].panes[pi].num)
    });
    json!({
        "version": VERSION,
        "protocol": PROTOCOL,
        "focused_workspace_id": focused_workspace_id,
        "focused_tab_id": focused_tab_id,
        "focused_pane_id": focused_pane_id,
        "workspaces": workspaces,
        "tabs": tabs,
        "panes": panes,
        "agents": agents,
    })
}

fn ensure_focus_valid(data: &mut PersistedState) {
    for ws in &mut data.workspaces {
        ws.tabs.retain(|tab| !tab.panes.is_empty());
        if !ws.tabs.is_empty() {
            ws.active_tab = ws.active_tab.min(ws.tabs.len() - 1);
        }
        for tab in &mut ws.tabs {
            tab.active_pane = tab.active_pane.min(tab.panes.len().saturating_sub(1));
        }
    }
    data.workspaces.retain(|ws| !ws.tabs.is_empty());
    if data
        .focused_pane
        .and_then(|num| find_pane_by_num(data, num))
        .is_none()
    {
        data.focused_pane = first_pane_num(data);
    }
}

fn spawn_runtime(
    socket_path: &Path,
    ws_num: u64,
    tab_num: u64,
    pane_num: u64,
    cwd: &str,
    env: &BTreeMap<String, String>,
) -> Result<Arc<PaneRuntime>, RpcError> {
    let identity = PaneIdentity {
        socket_path: socket_path.to_string_lossy().to_string(),
        workspace_id: ws_id(ws_num),
        tab_id: tab_id(ws_num, tab_num),
        pane_id: pane_id(ws_num, pane_num),
    };
    let shell = default_shell();
    spawn_pane(
        &shell,
        DEFAULT_ROWS,
        DEFAULT_COLS,
        Path::new(cwd),
        env,
        &identity,
    )
    .map_err(|err| RpcError::new("pane_spawn_failed", err))
}

fn collect_runtime(runtime: Option<Arc<PaneRuntime>>) -> Option<Arc<PaneRuntime>> {
    runtime
}

fn shutdown_runtimes(runtimes: Vec<Arc<PaneRuntime>>) {
    for runtime in runtimes {
        runtime.shutdown();
    }
}

fn restore_runtimes(state: &mut State) -> anyhow::Result<()> {
    let now = now_ms();
    let socket_path = state.socket_path.clone();
    let mut launches: Vec<(Arc<PaneRuntime>, Vec<String>)> = Vec::new();
    let ws_len = state.data.workspaces.len();
    for wi in 0..ws_len {
        let tabs_len = state.data.workspaces[wi].tabs.len();
        for ti in 0..tabs_len {
            let panes_len = state.data.workspaces[wi].tabs[ti].panes.len();
            for pi in 0..panes_len {
                let ws_num = state.data.workspaces[wi].num;
                let tab_num = state.data.workspaces[wi].tabs[ti].num;
                let (pane_num, cwd, env, needs_spawn) = {
                    let pane = &state.data.workspaces[wi].tabs[ti].panes[pi];
                    (
                        pane.num,
                        restore_cwd(&pane.cwd),
                        pane.env.clone(),
                        pane.runtime.is_none(),
                    )
                };
                if !needs_spawn {
                    continue;
                }
                let runtime = match spawn_runtime(&socket_path, ws_num, tab_num, pane_num, &cwd, &env)
                {
                    Ok(runtime) => runtime,
                    Err(err) => {
                        eprintln!(
                            "roost: failed to restore pane {}/{}: {}",
                            ws_id(ws_num),
                            pane_id(ws_num, pane_num),
                            err
                        );
                        continue;
                    }
                };
                let mut clear_agent = false;
                {
                    let pane = &mut state.data.workspaces[wi].tabs[ti].panes[pi];
                    pane.runtime = Some(Arc::clone(&runtime));
                    if let Some(agent) = pane.agent.as_mut() {
                        agent.launch_pending = true;
                        agent.interactive_ready = false;
                        agent.launch_started_ms = now;
                        agent.reported_state = false;
                        agent.process_started = false;
                        agent.process_exited = false;
                        agent.agent_pid = None;
                        agent.agent_pid_start_time = None;
                        agent.status = "unknown".into();
                        if let Some(argv) = agent.resume_argv.clone() {
                            launches.push((Arc::clone(&runtime), argv));
                        } else {
                            clear_agent = true;
                        }
                    }
                    if clear_agent {
                        pane.agent = None;
                    }
                }
            }
        }
    }
    for (runtime, argv) in launches {
        let command = command_from_argv(&argv);
        let bytes = encode_submission(false, &command);
        if let Err(err) = runtime.write_bytes(&bytes) {
            eprintln!("roost: failed to start restored agent: {err}");
        }
    }
    Ok(())
}

fn normalize_reported_agent(value: Option<&str>) -> Option<String> {
    let raw = value.unwrap_or("pi").trim();
    if raw.is_empty() {
        return None;
    }
    let raw = raw.to_ascii_lowercase();
    let label = raw.rsplit(':').next().unwrap_or(&raw).trim().to_string();
    if label.is_empty() || !label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return None;
    }
    Some(label)
}

fn parse_resume_argv(params: &Value) -> Result<Option<Vec<String>>, RpcError> {
    let Some(value) = params.get("resume_argv") else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let Some(items) = value.as_array() else {
        return Err(RpcError::new(
            "invalid_resume_argv",
            "resume_argv must be an array of strings",
        ));
    };
    let mut argv = Vec::with_capacity(items.len());
    for item in items {
        let Some(text) = item.as_str() else {
            return Err(RpcError::new(
                "invalid_resume_argv",
                "resume_argv must be an array of strings",
            ));
        };
        argv.push(text.to_string());
    }
    validate_resume_argv(&argv).map_err(|err| RpcError::new("invalid_resume_argv", err))?;
    Ok(Some(argv))
}

fn parse_session_report(params: &Value, agent_label: &str) -> Option<AgentSession> {
    let source = get_str(params, "source")
        .unwrap_or("")
        .trim()
        .to_string();
    let source = if source.is_empty() {
        format!("roost:{agent_label}")
    } else {
        source
    };
    let path = get_str(params, "agent_session_path")
        .map(str::trim)
        .filter(|value| {
            !value.is_empty()
                && value.starts_with('/')
                && value.len() <= 4096
                && !value.chars().any(char::is_control)
        });
    if let Some(path) = path {
        return Some(AgentSession {
            kind: "path".into(),
            value: path.to_string(),
            source,
            agent: agent_label.to_string(),
        });
    }
    let id = get_str(params, "agent_session_id")
        .map(str::trim)
        .filter(|value| {
            !value.is_empty() && value.len() <= 512 && !value.chars().any(char::is_control)
        });
    id.map(|id| AgentSession {
        kind: "id".into(),
        value: id.to_string(),
        source,
        agent: agent_label.to_string(),
    })
}

fn parse_state_report(value: Option<&str>) -> Result<String, RpcError> {
    let Some(raw) = value else {
        return Err(RpcError::new(
            "invalid_agent_state",
            "state report requires a state",
        ));
    };
    let state = raw.trim().to_ascii_lowercase();
    match state.as_str() {
        "idle" | "working" | "blocked" | "done" | "exited" | "unknown" => Ok(state),
        _ => Err(RpcError::new(
            "invalid_agent_state",
            format!("unsupported agent state {raw}"),
        )),
    }
}

fn parse_agent_pid(params: &Value) -> Option<u32> {
    let pid = params.get("agent_pid").and_then(Value::as_u64)?;
    if pid <= 1 || pid > u32::MAX as u64 {
        return None;
    }
    Some(pid as u32)
}

fn read_pane_value(
    data: &PersistedState,
    loc: (usize, usize, usize),
    params: &Value,
) -> Result<Value, RpcError> {
    let ws = data
        .workspaces
        .get(loc.0)
        .ok_or_else(|| RpcError::new("pane_not_found", "pane not found"))?;
    let tab = ws
        .tabs
        .get(loc.1)
        .ok_or_else(|| RpcError::new("pane_not_found", "pane not found"))?;
    let pane = tab
        .panes
        .get(loc.2)
        .ok_or_else(|| RpcError::new("pane_not_found", "pane not found"))?;
    let runtime = pane
        .runtime
        .as_ref()
        .ok_or_else(|| RpcError::new("pane_unavailable", "pane has no live terminal"))?;
    let source = match get_str(params, "source").unwrap_or("recent") {
        "visible" => "visible",
        "recent" => "recent",
        "recent-unwrapped" | "recent_unwrapped" => "recent_unwrapped",
        "detection" => "detection",
        other => {
            return Err(RpcError::new(
                "invalid_source",
                format!("unsupported read source {other}"),
            ))
        }
    };
    let format = match get_str(params, "format").unwrap_or("text") {
        "ansi" => "ansi",
        "text" => "text",
        other => {
            return Err(RpcError::new(
                "invalid_format",
                format!("unsupported read format {other}"),
            ))
        }
    };
    let strip_ansi = get_bool(params, "strip_ansi").unwrap_or(true);
    let lines = get_u32(params, "lines");
    let (text, truncated, revision) = {
        let terminal = runtime
            .terminal
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let (text, truncated) = terminal.read(source, lines, format, strip_ansi);
        (text, truncated, terminal.revision())
    };
    Ok(json!({
        "read": {
            "pane_id": pane_id(ws.num, pane.num),
            "workspace_id": ws_id(ws.num),
            "tab_id": tab_id(ws.num, tab.num),
            "source": source,
            "format": format,
            "text": text,
            "revision": revision,
            "truncated": truncated,
        }
    }))
}

fn handle_workspace_create(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    let cwd = resolve_cwd(params.get("cwd"), None)?;
    let env = parse_env(params.get("env"))?;
    let agent_token = parse_agent_token(params);
    let focus = get_bool(params, "focus").unwrap_or(true);
    let label = sanitize_label(get_str(params, "label"), || default_label_for_cwd(&cwd));
    let ws_num = state.data.next_workspace.max(1);
    let tab_num = state.data.next_tab.max(1);
    let pane_num = state.data.next_pane.max(1);
    let terminal_num = state.data.next_terminal.max(1);
    let runtime = spawn_runtime(&state.socket_path, ws_num, tab_num, pane_num, &cwd, &env)?;
    state.data.next_workspace = ws_num + 1;
    state.data.next_tab = tab_num + 1;
    state.data.next_pane = pane_num + 1;
    state.data.next_terminal = terminal_num + 1;
    let pane = Pane {
        num: pane_num,
        terminal_num,
        cwd,
        title: None,
        env,
        agent: None,
        agent_token,
        runtime: Some(runtime),
    };
    let tab = Tab {
        num: tab_num,
        label: label.clone(),
        active_pane: 0,
        panes: vec![pane],
    };
    let ws = Workspace {
        num: ws_num,
        label,
        active_tab: 0,
        tabs: vec![tab],
    };
    state.data.workspaces.push(ws);
    let wi = state.data.workspaces.len() - 1;
    if focus || state.data.focused_pane.is_none() {
        state.data.focused_pane = Some(pane_num);
    }
    state.save();
    let data = &state.data;
    let ws = &data.workspaces[wi];
    Ok(json!({
        "workspace": workspace_info_json(ws, data.focused_pane),
        "tab": tab_info_json(ws, &ws.tabs[0], data.focused_pane),
        "root_pane": pane_info_json(ws, &ws.tabs[0], &ws.tabs[0].panes[0], data.focused_pane),
    }))
}

fn handle_tab_create(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    let workspace_id = get_str(params, "workspace_id")
        .or_else(|| get_str(params, "workspace"))
        .ok_or_else(|| RpcError::new("invalid_params", "tab.create requires workspace_id"))?;
    let wi = locate_workspace(&state.data, workspace_id).ok_or_else(|| {
        RpcError::new(
            "workspace_not_found",
            format!("workspace {workspace_id} not found"),
        )
    })?;
    let agent_token = parse_agent_token(params);
    let fallback_cwd = state.data.workspaces[wi]
        .tabs
        .first()
        .and_then(|tab| tab.panes.first())
        .map(|pane| pane.cwd.clone());
    let cwd = resolve_cwd(params.get("cwd"), fallback_cwd.as_deref())?;
    let env = parse_env(params.get("env"))?;
    let focus = get_bool(params, "focus").unwrap_or(true);
    let ws_num = state.data.workspaces[wi].num;
    let tab_num = state.data.next_tab.max(1);
    let pane_num = state.data.next_pane.max(1);
    let terminal_num = state.data.next_terminal.max(1);
    let label = sanitize_label(get_str(params, "label"), || format!("tab {tab_num}"));
    let runtime = spawn_runtime(&state.socket_path, ws_num, tab_num, pane_num, &cwd, &env)?;
    state.data.next_tab = tab_num + 1;
    state.data.next_pane = pane_num + 1;
    state.data.next_terminal = terminal_num + 1;
    let pane = Pane {
        num: pane_num,
        terminal_num,
        cwd,
        title: None,
        env,
        agent: None,
        agent_token,
        runtime: Some(runtime),
    };
    let tab = Tab {
        num: tab_num,
        label,
        active_pane: 0,
        panes: vec![pane],
    };
    let ws = &mut state.data.workspaces[wi];
    ws.tabs.push(tab);
    let ti = ws.tabs.len() - 1;
    if focus {
        ws.active_tab = ti;
    }
    if focus || state.data.focused_pane.is_none() {
        state.data.focused_pane = Some(pane_num);
    }
    state.save();
    let data = &state.data;
    let ws = &data.workspaces[wi];
    let tab = &ws.tabs[ti];
    Ok(json!({
        "tab": tab_info_json(ws, tab, data.focused_pane),
        "root_pane": pane_info_json(ws, tab, &tab.panes[0], data.focused_pane),
    }))
}

fn handle_workspace_list(state: &State) -> Value {
    let data = &state.data;
    let workspaces: Vec<Value> = data
        .workspaces
        .iter()
        .map(|ws| workspace_info_json(ws, data.focused_pane))
        .collect();
    json!({ "workspaces": workspaces })
}

fn handle_workspace_get(state: &State, params: &Value) -> Result<Value, RpcError> {
    let workspace_id = require_str(params, "workspace_id")?;
    let wi = locate_workspace(&state.data, &workspace_id).ok_or_else(|| {
        RpcError::new(
            "workspace_not_found",
            format!("workspace {workspace_id} not found"),
        )
    })?;
    let ws = &state.data.workspaces[wi];
    Ok(json!({ "workspace": workspace_info_json(ws, state.data.focused_pane) }))
}

fn handle_workspace_rename(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    let workspace_id = require_str(params, "workspace_id")?;
    let label = sanitize_label(get_str(params, "label"), || "workspace".into());
    let wi = locate_workspace(&state.data, &workspace_id).ok_or_else(|| {
        RpcError::new(
            "workspace_not_found",
            format!("workspace {workspace_id} not found"),
        )
    })?;
    state.data.workspaces[wi].label = label;
    state.save();
    let ws = &state.data.workspaces[wi];
    Ok(json!({ "workspace": workspace_info_json(ws, state.data.focused_pane) }))
}

fn handle_workspace_focus(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    let workspace_id = require_str(params, "workspace_id")?;
    let wi = locate_workspace(&state.data, &workspace_id).ok_or_else(|| {
        RpcError::new(
            "workspace_not_found",
            format!("workspace {workspace_id} not found"),
        )
    })?;
    let focused_pane = {
        let ws = &mut state.data.workspaces[wi];
        let tab_idx = if ws.active_tab < ws.tabs.len() { ws.active_tab } else { 0 };
        let tab = &mut ws.tabs[tab_idx];
        let pane_idx = if tab.active_pane < tab.panes.len() { tab.active_pane } else { 0 };
        tab.panes.get(pane_idx).map(|pane| pane.num)
    };
    if let Some(pane) = focused_pane {
        state.data.focused_pane = Some(pane);
    }
    state.save();
    let ws = &state.data.workspaces[wi];
    Ok(json!({ "workspace": workspace_info_json(ws, state.data.focused_pane) }))
}

fn handle_workspace_close(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    let workspace_id = require_str(params, "workspace_id")?;
    let wi = locate_workspace(&state.data, &workspace_id).ok_or_else(|| {
        RpcError::new(
            "workspace_not_found",
            format!("workspace {workspace_id} not found"),
        )
    })?;
    let ws = state.data.workspaces.remove(wi);
    let mut runtimes = Vec::new();
    for tab in ws.tabs {
        for pane in tab.panes {
            if let Some(runtime) = collect_runtime(pane.runtime) {
                runtimes.push(runtime);
            }
        }
    }
    ensure_focus_valid(&mut state.data);
    state.save();
    shutdown_runtimes(runtimes);
    Ok(json!({}))
}

fn handle_tab_list(state: &State, params: &Value) -> Result<Value, RpcError> {
    let filter_ws = match get_str(params, "workspace_id") {
        Some(id) => Some(locate_workspace(&state.data, id).ok_or_else(|| {
            RpcError::new(
                "workspace_not_found",
                format!("workspace {id} not found"),
            )
        })?),
        None => None,
    };
    let mut tabs = Vec::new();
    for (wi, ws) in state.data.workspaces.iter().enumerate() {
        if let Some(filter) = filter_ws {
            if filter != wi {
                continue;
            }
        }
        for tab in &ws.tabs {
            tabs.push(tab_info_json(ws, tab, state.data.focused_pane));
        }
    }
    Ok(json!({ "tabs": tabs }))
}

fn handle_tab_get(state: &State, params: &Value) -> Result<Value, RpcError> {
    let tab_id_value = require_str(params, "tab_id")?;
    let (wi, ti) = locate_tab(&state.data, &tab_id_value).ok_or_else(|| {
        RpcError::new("tab_not_found", format!("tab {tab_id_value} not found"))
    })?;
    let ws = &state.data.workspaces[wi];
    let tab = &ws.tabs[ti];
    Ok(json!({ "tab": tab_info_json(ws, tab, state.data.focused_pane) }))
}

fn handle_tab_rename(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    let tab_id_value = require_str(params, "tab_id")?;
    let label = sanitize_label(get_str(params, "label"), || "tab".into());
    let (wi, ti) = locate_tab(&state.data, &tab_id_value).ok_or_else(|| {
        RpcError::new("tab_not_found", format!("tab {tab_id_value} not found"))
    })?;
    state.data.workspaces[wi].tabs[ti].label = label;
    state.save();
    let ws = &state.data.workspaces[wi];
    let tab = &ws.tabs[ti];
    Ok(json!({ "tab": tab_info_json(ws, tab, state.data.focused_pane) }))
}

fn handle_tab_focus(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    let tab_id_value = require_str(params, "tab_id")?;
    let (wi, ti) = locate_tab(&state.data, &tab_id_value).ok_or_else(|| {
        RpcError::new("tab_not_found", format!("tab {tab_id_value} not found"))
    })?;
    let pane_num = {
        let ws = &mut state.data.workspaces[wi];
        ws.active_tab = ti;
        let tab = &mut ws.tabs[ti];
        let pane_idx = if tab.active_pane < tab.panes.len() { tab.active_pane } else { 0 };
        tab.panes.get(pane_idx).map(|pane| pane.num)
    };
    if let Some(pane) = pane_num {
        state.data.focused_pane = Some(pane);
    }
    state.save();
    let ws = &state.data.workspaces[wi];
    let tab = &ws.tabs[ti];
    Ok(json!({ "tab": tab_info_json(ws, tab, state.data.focused_pane) }))
}

fn handle_tab_close(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    let tab_id_value = require_str(params, "tab_id")?;
    let (wi, ti) = locate_tab(&state.data, &tab_id_value).ok_or_else(|| {
        RpcError::new("tab_not_found", format!("tab {tab_id_value} not found"))
    })?;
    let ws = &mut state.data.workspaces[wi];
    let tab = ws.tabs.remove(ti);
    if ws.tabs.is_empty() {
        state.data.workspaces.remove(wi);
    } else if ws.active_tab >= ws.tabs.len() {
        ws.active_tab = ws.tabs.len() - 1;
    }
    let mut runtimes = Vec::new();
    for pane in tab.panes {
        if let Some(runtime) = collect_runtime(pane.runtime) {
            runtimes.push(runtime);
        }
    }
    ensure_focus_valid(&mut state.data);
    state.save();
    shutdown_runtimes(runtimes);
    Ok(json!({}))
}

fn handle_pane_list(state: &State, params: &Value) -> Result<Value, RpcError> {
    let filter_ws = match get_str(params, "workspace_id") {
        Some(id) => Some(locate_workspace(&state.data, id).ok_or_else(|| {
            RpcError::new(
                "workspace_not_found",
                format!("workspace {id} not found"),
            )
        })?),
        None => None,
    };
    let filter_tab = match get_str(params, "tab_id") {
        Some(id) => Some(locate_tab(&state.data, id).ok_or_else(|| {
            RpcError::new("tab_not_found", format!("tab {id} not found"))
        })?),
        None => None,
    };
    let mut panes = Vec::new();
    for (wi, ws) in state.data.workspaces.iter().enumerate() {
        if let Some(filter) = filter_ws {
            if filter != wi {
                continue;
            }
        }
        for (ti, tab) in ws.tabs.iter().enumerate() {
            if let Some((fwi, fti)) = filter_tab {
                if fwi != wi || fti != ti {
                    continue;
                }
            }
            for pane in &tab.panes {
                panes.push(pane_info_json(ws, tab, pane, state.data.focused_pane));
            }
        }
    }
    Ok(json!({ "panes": panes }))
}

fn handle_pane_get(state: &State, params: &Value) -> Result<Value, RpcError> {
    let target = require_str(params, "pane_id")?;
    let loc = resolve_pane_target(&state.data, &target)?;
    let pane = pane_info_at(&state.data, loc)
        .ok_or_else(|| RpcError::new("pane_not_found", format!("pane {target} not found")))?;
    Ok(json!({ "pane": pane }))
}

fn handle_pane_current(state: &State, params: &Value) -> Result<Value, RpcError> {
    let target = get_str(params, "pane_id")
        .or_else(|| get_str(params, "caller_pane_id"))
        .or_else(|| get_str(params, "target"));
    let loc = if let Some(target) = target {
        resolve_pane_target(&state.data, target)?
    } else {
        state
            .data
            .focused_pane
            .and_then(|num| find_pane_by_num(&state.data, num))
            .ok_or_else(|| RpcError::new("pane_not_found", "no focused pane"))?
    };
    let pane = pane_info_at(&state.data, loc)
        .ok_or_else(|| RpcError::new("pane_not_found", "pane not found"))?;
    Ok(json!({ "pane": pane }))
}

fn handle_pane_split(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    if let Some(direction) = get_str(params, "direction") {
        if !matches!(direction, "right" | "down" | "left" | "up") {
            return Err(RpcError::new(
                "invalid_params",
                format!("unsupported split direction {direction}"),
            ));
        }
    }
    let target = get_str(params, "pane_id")
        .or_else(|| get_str(params, "caller_pane_id"))
        .or_else(|| get_str(params, "target"));
    let (wi, ti, parent_pi) = if let Some(target) = target {
        resolve_pane_target(&state.data, target)?
    } else {
        state
            .data
            .focused_pane
            .and_then(|num| find_pane_by_num(&state.data, num))
            .ok_or_else(|| RpcError::new("pane_not_found", "no focused pane"))?
    };
    let parent_cwd = state.data.workspaces[wi].tabs[ti].panes[parent_pi]
        .cwd
        .clone();
    let cwd = resolve_cwd(params.get("cwd"), Some(&parent_cwd))?;
    let env = parse_env(params.get("env"))?;
    let agent_token = parse_agent_token(params);
    let focus = get_bool(params, "focus").unwrap_or(true);
    let ws_num = state.data.workspaces[wi].num;
    let tab_num = state.data.workspaces[wi].tabs[ti].num;
    let pane_num = state.data.next_pane.max(1);
    let terminal_num = state.data.next_terminal.max(1);
    let runtime = spawn_runtime(&state.socket_path, ws_num, tab_num, pane_num, &cwd, &env)?;
    state.data.next_pane = pane_num + 1;
    state.data.next_terminal = terminal_num + 1;
    let pane = Pane {
        num: pane_num,
        terminal_num,
        cwd,
        title: None,
        env,
        agent: None,
        agent_token,
        runtime: Some(runtime),
    };
    let ws = &mut state.data.workspaces[wi];
    let tab = &mut ws.tabs[ti];
    tab.panes.push(pane);
    let new_pi = tab.panes.len() - 1;
    if focus {
        tab.active_pane = new_pi;
        ws.active_tab = ti;
    }
    if focus || state.data.focused_pane.is_none() {
        state.data.focused_pane = Some(pane_num);
    }
    state.save();
    let pane = pane_info_at(&state.data, (wi, ti, new_pi))
        .ok_or_else(|| RpcError::new("pane_not_found", "new pane not found"))?;
    Ok(json!({ "pane": pane }))
}

fn handle_pane_focus(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    let target = require_str(params, "pane_id")?;
    let (wi, ti, pi) = resolve_pane_target(&state.data, &target)?;
    let pane_num = state.data.workspaces[wi].tabs[ti].panes[pi].num;
    state.data.workspaces[wi].active_tab = ti;
    state.data.workspaces[wi].tabs[ti].active_pane = pi;
    state.data.focused_pane = Some(pane_num);
    state.save();
    let pane = pane_info_at(&state.data, (wi, ti, pi))
        .ok_or_else(|| RpcError::new("pane_not_found", "pane not found"))?;
    Ok(json!({ "pane": pane }))
}

fn handle_pane_close(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    let target = require_str(params, "pane_id")?;
    let (wi, ti, pi) = resolve_pane_target(&state.data, &target)?;
    let mut runtimes = Vec::new();
    let tab_empty = {
        let ws = &mut state.data.workspaces[wi];
        let tab = &mut ws.tabs[ti];
        let pane = tab.panes.remove(pi);
        if let Some(runtime) = collect_runtime(pane.runtime) {
            runtimes.push(runtime);
        }
        if tab.active_pane >= tab.panes.len() && !tab.panes.is_empty() {
            tab.active_pane = tab.panes.len() - 1;
        }
        tab.panes.is_empty()
    };
    if tab_empty {
        let ws = &mut state.data.workspaces[wi];
        ws.tabs.remove(ti);
        if ws.tabs.is_empty() {
            state.data.workspaces.remove(wi);
        } else if ws.active_tab >= ws.tabs.len() {
            ws.active_tab = ws.tabs.len() - 1;
        }
    }
    ensure_focus_valid(&mut state.data);
    state.save();
    shutdown_runtimes(runtimes);
    Ok(json!({}))
}

fn handle_pane_read(state: &State, params: &Value) -> Result<Value, RpcError> {
    let target = require_str(params, "pane_id")?;
    let loc = resolve_pane_target(&state.data, &target)?;
    read_pane_value(&state.data, loc, params)
}

fn handle_pane_run(state: &State, params: &Value) -> Result<Value, RpcError> {
    let target = require_str(params, "pane_id")?;
    let loc = resolve_pane_target(&state.data, &target)?;
    let command = require_str(params, "command")?;
    if command.is_empty() {
        return Err(RpcError::new("invalid_params", "command must not be empty"));
    }
    let (runtime, bracketed) = {
        let pane = &state.data.workspaces[loc.0].tabs[loc.1].panes[loc.2];
        let runtime = pane
            .runtime
            .as_ref()
            .ok_or_else(|| RpcError::new("pane_unavailable", "pane has no live terminal"))?;
        let bracketed = runtime
            .terminal
            .lock()
            .map(|terminal| terminal.bracketed_paste())
            .unwrap_or(false);
        (Arc::clone(runtime), bracketed)
    };
    let bytes = encode_submission(bracketed, &command);
    runtime
        .write_bytes(&bytes)
        .map_err(|err| RpcError::new("pane_write_failed", err))?;
    let pid = {
        let ws = &state.data.workspaces[loc.0];
        let pane = &ws.tabs[loc.1].panes[loc.2];
        pane_id(ws.num, pane.num)
    };
    Ok(json!({ "pane_id": pid, "queued": true }))
}

fn handle_pane_send_text(state: &State, params: &Value) -> Result<Value, RpcError> {
    let target = require_str(params, "pane_id")?;
    let loc = resolve_pane_target(&state.data, &target)?;
    let text = require_str(params, "text")?;
    let runtime = state.data.workspaces[loc.0].tabs[loc.1].panes[loc.2]
        .runtime
        .as_ref()
        .ok_or_else(|| RpcError::new("pane_unavailable", "pane has no live terminal"))?;
    runtime
        .write_bytes(text.as_bytes())
        .map_err(|err| RpcError::new("pane_write_failed", err))?;
    Ok(json!({}))
}

fn parse_keys(params: &Value) -> Result<Vec<String>, RpcError> {
    let items = params
        .get("keys")
        .and_then(Value::as_array)
        .ok_or_else(|| RpcError::new("invalid_params", "keys must be an array of strings"))?;
    if items.is_empty() {
        return Err(RpcError::new("invalid_keys", "keys must not be empty"));
    }
    if items.len() > 32 {
        return Err(RpcError::new("invalid_keys", "too many keys"));
    }
    let mut keys = Vec::with_capacity(items.len());
    for item in items {
        let Some(key) = item.as_str() else {
            return Err(RpcError::new("invalid_keys", "keys must be strings"));
        };
        if key.len() > 64 || key.chars().any(char::is_control) {
            return Err(RpcError::new("invalid_keys", format!("invalid key {key:?}")));
        }
        keys.push(key.to_string());
    }
    if let Err(err) = encode_keys(&keys) {
        return Err(RpcError::new("invalid_keys", err));
    }
    Ok(keys)
}

fn handle_pane_send_keys(state: &State, params: &Value) -> Result<Value, RpcError> {
    let target = require_str(params, "pane_id")?;
    let loc = resolve_pane_target(&state.data, &target)?;
    let keys = parse_keys(params)?;
    let bytes = encode_keys(&keys).map_err(|err| RpcError::new("invalid_keys", err))?;
    let runtime = state.data.workspaces[loc.0].tabs[loc.1].panes[loc.2]
        .runtime
        .as_ref()
        .ok_or_else(|| RpcError::new("pane_unavailable", "pane has no live terminal"))?;
    runtime
        .write_bytes(&bytes)
        .map_err(|err| RpcError::new("pane_write_failed", err))?;
    Ok(json!({}))
}

fn handle_pane_send_input(state: &State, params: &Value) -> Result<Value, RpcError> {
    let target = require_str(params, "pane_id")?;
    let loc = resolve_pane_target(&state.data, &target)?;
    let text = get_str(params, "text").unwrap_or("");
    let keys = match params.get("keys") {
        Some(Value::Null) | None => vec!["Enter".to_string()],
        Some(_) => parse_keys(params)?,
    };
    let runtime = state.data.workspaces[loc.0].tabs[loc.1].panes[loc.2]
        .runtime
        .as_ref()
        .ok_or_else(|| RpcError::new("pane_unavailable", "pane has no live terminal"))?;
    let bracketed = runtime
        .terminal
        .lock()
        .map(|terminal| terminal.bracketed_paste())
        .unwrap_or(false);
    let mut bytes = if text.is_empty() {
        Vec::new()
    } else {
        encode_text_for_pane(bracketed, text)
    };
    if !keys.is_empty() {
        bytes.extend_from_slice(
            &encode_keys(&keys).map_err(|err| RpcError::new("invalid_keys", err))?,
        );
    }
    if bytes.is_empty() {
        return Err(RpcError::new(
            "invalid_params",
            "pane.send_input requires text or keys",
        ));
    }
    runtime
        .write_bytes(&bytes)
        .map_err(|err| RpcError::new("pane_write_failed", err))?;
    Ok(json!({}))
}

fn handle_pane_report_metadata(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    let target = require_str(params, "pane_id")?;
    let loc = resolve_pane_target(&state.data, &target)?;
    let pane = &mut state.data.workspaces[loc.0].tabs[loc.1].panes[loc.2];
    if let Some(title) = get_str(params, "title") {
        let title: String = title.chars().filter(|c| !c.is_control()).take(120).collect();
        pane.title = if title.is_empty() { None } else { Some(title) };
    }
    if let Some(agent) = pane.agent.as_mut() {
        if let Some(title) = get_str(params, "title") {
            let title: String = title.chars().filter(|c| !c.is_control()).take(120).collect();
            agent.title = if title.is_empty() { None } else { Some(title) };
        }
        if let Some(display) = get_str(params, "display_agent") {
            let display: String = display.chars().filter(|c| !c.is_control()).take(120).collect();
            agent.display_agent = if display.is_empty() { None } else { Some(display) };
        }
        if let Some(labels) = params.get("state_labels").and_then(Value::as_object) {
            for (key, value) in labels {
                if let Some(value) = value.as_str() {
                    agent
                        .state_labels
                        .insert(key.clone(), value.to_string());
                }
            }
        }
    }
    state.save();
    Ok(json!({}))
}

fn report_agent(
    state: &mut State,
    params: &Value,
    with_state: bool,
) -> Result<Value, RpcError> {
    let target = require_str(params, "pane_id")?;
    let loc = locate_pane(&state.data, &target).ok_or_else(|| {
        RpcError::new("pane_not_found", format!("pane {target} not found"))
    })?;
    let agent_label = normalize_reported_agent(get_str(params, "agent"))
        .ok_or_else(|| RpcError::new("invalid_agent", "invalid reported agent label"))?;
    let resume_argv = parse_resume_argv(params)?;
    let session = parse_session_report(params, &agent_label);
    let agent_pid = parse_agent_pid(params);
    let state_update = if with_state {
        Some(parse_state_report(get_str(params, "state"))?)
    } else {
        None
    };
    let message = get_str(params, "message")
        .map(|message| message.chars().filter(|c| !c.is_control() || *c == '\n' || *c == '\t').take(2000).collect::<String>())
        .filter(|message| !message.is_empty());
    let now = now_ms();
    {
        let pane = &mut state.data.workspaces[loc.0].tabs[loc.1].panes[loc.2];
        let runtime = pane.runtime.clone();
        let pane_env = pane.env.clone();
        let agent = pane.agent.get_or_insert_with(|| AgentState {
            kind: agent_label.clone(),
            status: "unknown".into(),
            ..AgentState::default()
        });
        if agent.kind.is_empty() {
            agent.kind = agent_label.clone();
        }
        if let Some(session) = session {
            agent.session = Some(session);
        }
        if let Some(argv) = resume_argv {
            agent.resume_argv = Some(argv);
        }
        if let Some(pid) = agent_pid {
            agent.agent_pid = Some(pid);
            agent.agent_pid_start_time = process_start_time(pid);
        }
        let was_exited = agent.process_exited;
        agent.process_started = true;
        agent.process_exited = false;
        agent.exit_reason = None;
        agent.exit_output = None;
        agent.exit_unexpected = false;
        agent.auto_restart_blocked = false;
        let has_state_update = state_update.is_some();
        if was_exited && !has_state_update && agent.status == "exited" {
            // A fresh process reported a session without a state yet; clear
            // the exited latch but wait for an explicit state report (or the
            // launch settle timeout) before calling it ready.
            agent.status = "unknown".into();
            agent.message = None;
            agent.interactive_ready = false;
            agent.state_seq = agent.state_seq.saturating_add(1);
        }
        if let Some(state_update) = state_update {
            let previous_status = agent.status.clone();
            let previous_message = agent.message.clone();
            agent.status = state_update;
            agent.message = message;
            agent.reported_state = true;
            if agent.status != previous_status || agent.message != previous_message {
                agent.state_seq = agent.state_seq.saturating_add(1);
            }
            if !agent.launch_pending {
                agent.interactive_ready = true;
            }
        }
        reconcile_agent_at(agent, runtime.as_deref(), &pane_env, now);
    }
    state.save();
    Ok(json!({}))
}

fn handle_agent_list(state: &mut State) -> Value {
    let now = now_ms();
    if reconcile_all(&mut state.data, now) {
        state.save();
    }
    let data = &state.data;
    let mut agents = Vec::new();
    for (wi, ws) in data.workspaces.iter().enumerate() {
        for (ti, tab) in ws.tabs.iter().enumerate() {
            for (pi, pane) in tab.panes.iter().enumerate() {
                if let Some(agent) = &pane.agent {
                    let _ = (wi, ti, pi);
                    agents.push(agent_info_json(ws, tab, pane, agent, data.focused_pane));
                }
            }
        }
    }
    json!({ "agents": agents })
}

fn handle_agent_get(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    let target = require_str(params, "target")?;
    let now = now_ms();
    if reconcile_all(&mut state.data, now) {
        state.save();
    }
    let loc = resolve_agent_target(&state.data, &target)?;
    let agent = agent_info_at(&state.data, loc)
        .ok_or_else(|| RpcError::new("agent_not_found", format!("agent target {target} not found")))?;
    Ok(json!({ "agent": agent }))
}

fn handle_agent_start(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    let name = require_str(params, "name")?;
    if !is_valid_agent_name(&name) {
        return Err(RpcError::new(
            "invalid_agent_name",
            "agent name must start with a lowercase letter and contain only lowercase letters, digits, '-' or '_' (1-32 characters)",
        ));
    }
    let kind = require_str(params, "kind")?;
    let kind = kind.trim().to_ascii_lowercase();
    if kind.is_empty()
        || !kind
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(RpcError::new(
            "unsupported_agent_kind",
            format!("unsupported interactive agent kind {kind}"),
        ));
    }
    if let Some(timeout_ms) = params.get("timeout_ms").and_then(Value::as_u64) {
        if timeout_ms <= SETTLE_MS || timeout_ms > 300_000 {
            return Err(RpcError::new(
                "invalid_agent_timeout",
                "agent start timeout must be greater than 3000ms and at most 300000ms",
            ));
        }
    }
    let args: Vec<String> = match params.get("args") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let Some(arg) = item.as_str() else {
                    return Err(RpcError::new(
                        "invalid_agent_argument",
                        "agent arguments must be strings",
                    ));
                };
                if arg.chars().any(char::is_control) {
                    return Err(RpcError::new(
                        "invalid_agent_argument",
                        "agent arguments cannot be encoded safely for the target shell",
                    ));
                }
                out.push(arg.to_string());
            }
            out
        }
        Some(_) => {
            return Err(RpcError::new(
                "invalid_agent_argument",
                "agent arguments must be an array of strings",
            ))
        }
    };
    let pane_target = require_str(params, "pane_id")?;
    let loc = locate_pane(&state.data, &pane_target).ok_or_else(|| {
        RpcError::new(
            "agent_pane_not_found",
            format!("agent target pane {pane_target} not found"),
        )
    })?;
    let pane = &state.data.workspaces[loc.0].tabs[loc.1].panes[loc.2];
    if pane.agent.is_some() {
        return Err(RpcError::new(
            "agent_pane_busy",
            format!("agent target pane {pane_target} is not an available shell"),
        ));
    }
    let runtime = pane.runtime.as_ref().ok_or_else(|| {
        RpcError::new(
            "agent_pane_unavailable",
            format!("agent target pane {pane_target} has no live terminal"),
        )
    })?;
    if !runtime.is_alive() {
        return Err(RpcError::new(
            "agent_pane_unavailable",
            format!("agent target pane {pane_target} has no live terminal"),
        ));
    }
    if name_taken(&state.data, &name, None) {
        return Err(RpcError::new(
            "agent_name_taken",
            format!("agent name {name} is already used"),
        ));
    }
    let executable = if kind == "pi" { "pi".to_string() } else { kind.clone() };
    let mut argv = vec![executable];
    argv.extend(args);
    let command = command_from_argv(&argv);
    let bracketed = runtime
        .terminal
        .lock()
        .map(|terminal| terminal.bracketed_paste())
        .unwrap_or(false);
    let bytes = encode_submission(bracketed, &command);
    runtime
        .write_bytes(&bytes)
        .map_err(|err| RpcError::new("agent_start_input_failed", err))?;
    let pane = &mut state.data.workspaces[loc.0].tabs[loc.1].panes[loc.2];
    pane.agent = Some(AgentState {
        name: Some(name),
        kind,
        status: "unknown".into(),
        message: None,
        interactive_ready: false,
        launch_pending: true,
        launch_started_ms: now_ms(),
        reported_state: false,
        title: None,
        display_agent: None,
        state_labels: BTreeMap::new(),
        session: None,
        resume_argv: None,
        state_seq: 0,
        process_started: false,
        process_exited: false,
        agent_pid: None,
        agent_pid_start_time: None,
        exit_reason: None,
        exit_output: None,
        exit_unexpected: false,
        auto_restart_blocked: false,
        recent_exits_ms: Vec::new(),
    });
    state.save();
    let agent = agent_info_at(&state.data, loc)
        .ok_or_else(|| RpcError::new("agent_not_found", "agent not found after start"))?;
    Ok(json!({ "agent": agent, "argv": argv }))
}

fn handle_agent_prompt(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    let target = require_str(params, "target")?;
    let text = require_str(params, "text")?;
    if text.is_empty() {
        return Err(RpcError::new(
            "empty_agent_prompt",
            "agent prompt must not be empty",
        ));
    }
    let now = now_ms();
    if reconcile_all(&mut state.data, now) {
        state.save();
    }
    let loc = resolve_agent_target(&state.data, &target)?;
    let (runtime, bracketed) = {
        let pane = &state.data.workspaces[loc.0].tabs[loc.1].panes[loc.2];
        let agent = pane.agent.as_ref().unwrap();
        if agent.process_exited || agent.status == "exited" {
            return Err(RpcError::new(
                "agent_not_running",
                format!("agent {target} is not running; its process exited"),
            ));
        }
        if agent.is_blocked() {
            return Err(RpcError::new(
                "agent_blocked",
                format!("agent {target} is blocked and requires interactive input"),
            ));
        }
        if agent.launch_pending {
            return Err(RpcError::new(
                "agent_not_ready",
                format!("agent {target} is still starting"),
            ));
        }
        let runtime = pane.runtime.as_ref().ok_or_else(|| {
            RpcError::new("agent_not_found", format!("agent target {target} not found"))
        })?;
        if !agent_process_alive(agent, Some(runtime)) {
            return Err(RpcError::new(
                "agent_not_running",
                format!("agent {target} is not running; its process exited"),
            ));
        }
        let bracketed = runtime
            .terminal
            .lock()
            .map(|terminal| terminal.bracketed_paste())
            .unwrap_or(false);
        (Arc::clone(runtime), bracketed)
    };
    let bytes = encode_submission(bracketed, &text);
    runtime
        .write_bytes(&bytes)
        .map_err(|err| RpcError::new("agent_prompt_failed", err))?;
    let agent = agent_info_at(&state.data, loc)
        .ok_or_else(|| RpcError::new("agent_not_found", format!("agent target {target} not found")))?;
    Ok(json!({ "agent": agent }))
}

fn handle_agent_restart(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    let target = require_str(params, "target")?;
    let now = now_ms();
    if reconcile_all(&mut state.data, now) {
        state.save();
    }
    let loc = resolve_agent_target(&state.data, &target)?;
    let (runtime, bytes, argv) = {
        let pane = &state.data.workspaces[loc.0].tabs[loc.1].panes[loc.2];
        let agent = pane.agent.as_ref().ok_or_else(|| {
            RpcError::new("agent_not_found", format!("agent target {target} not found"))
        })?;
        if agent.launch_pending {
            return Err(RpcError::new(
                "agent_not_ready",
                format!("agent {target} is still starting"),
            ));
        }
        if !agent.process_exited && agent.status != "exited" {
            let running = agent_process_alive(agent, pane.runtime.as_deref());
            if running {
                return Err(RpcError::new(
                    "agent_already_running",
                    format!("agent {target} is still running"),
                ));
            }
        }
        let argv = agent.resume_argv.clone().ok_or_else(|| {
            RpcError::new(
                "agent_not_resumable",
                format!("agent {target} has no resume command"),
            )
        })?;
        let runtime = pane.runtime.as_ref().ok_or_else(|| {
            RpcError::new(
                "agent_pane_unavailable",
                format!("agent {target} has no live terminal pane"),
            )
        })?;
        if !runtime.is_alive() {
            return Err(RpcError::new(
                "agent_pane_unavailable",
                format!("agent {target} pane terminal is not alive"),
            ));
        }
        let bracketed = runtime
            .terminal
            .lock()
            .map(|terminal| terminal.bracketed_paste())
            .unwrap_or(false);
        let bytes = encode_submission(bracketed, &command_from_argv(&argv));
        (Arc::clone(runtime), bytes, argv)
    };
    runtime
        .write_bytes(&bytes)
        .map_err(|err| RpcError::new("agent_restart_failed", err))?;
    {
        let pane = &mut state.data.workspaces[loc.0].tabs[loc.1].panes[loc.2];
        let agent = pane.agent.as_mut().ok_or_else(|| {
            RpcError::new("agent_not_found", format!("agent target {target} not found"))
        })?;
        agent.launch_pending = true;
        agent.launch_started_ms = now;
        agent.interactive_ready = false;
        agent.reported_state = false;
        agent.process_started = false;
        agent.process_exited = false;
        agent.agent_pid = None;
        agent.agent_pid_start_time = None;
        agent.status = "unknown".into();
        agent.message = None;
        agent.exit_reason = None;
        agent.exit_output = None;
        agent.exit_unexpected = false;
        agent.state_seq = agent.state_seq.saturating_add(1);
    }
    state.save();
    let agent = agent_info_at(&state.data, loc)
        .ok_or_else(|| RpcError::new("agent_not_found", format!("agent target {target} not found")))?;
    Ok(json!({ "agent": agent, "argv": argv }))
}

fn handle_agent_send_keys(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    let target = require_str(params, "target")?;
    let keys = parse_keys(params)?;
    let bytes = encode_keys(&keys).map_err(|err| RpcError::new("invalid_keys", err))?;
    let now = now_ms();
    if reconcile_all(&mut state.data, now) {
        state.save();
    }
    let loc = resolve_agent_target(&state.data, &target)?;
    let pane = &state.data.workspaces[loc.0].tabs[loc.1].panes[loc.2];
    let agent = pane.agent.as_ref().unwrap();
    if agent.process_exited || agent.status == "exited" {
        return Err(RpcError::new(
            "agent_not_running",
            format!("agent {target} is not running; its process exited"),
        ));
    }
    let runtime = pane
        .runtime
        .as_ref()
        .ok_or_else(|| RpcError::new("agent_not_found", format!("agent target {target} not found")))?;
    if !agent_process_alive(agent, Some(runtime)) {
        return Err(RpcError::new(
            "agent_not_running",
            format!("agent {target} is not running; its process exited"),
        ));
    }
    runtime
        .write_bytes(&bytes)
        .map_err(|err| RpcError::new("agent_input_failed", err))?;
    let agent = agent_info_at(&state.data, loc)
        .ok_or_else(|| RpcError::new("agent_not_found", format!("agent target {target} not found")))?;
    state.save();
    Ok(json!({ "agent": agent }))
}

fn handle_agent_read(state: &State, params: &Value) -> Result<Value, RpcError> {
    let target = require_str(params, "target")?;
    let loc = resolve_agent_target(&state.data, &target)?;
    read_pane_value(&state.data, loc, params)
}

fn handle_agent_rename(state: &mut State, params: &Value) -> Result<Value, RpcError> {
    let target = require_str(params, "target")?;
    let name = require_str(params, "name")?;
    if !is_valid_agent_name(&name) {
        return Err(RpcError::new(
            "invalid_agent_name",
            "agent name must start with a lowercase letter and contain only lowercase letters, digits, '-' or '_' (1-32 characters)",
        ));
    }
    let loc = resolve_agent_target(&state.data, &target)?;
    let pane_num = state.data.workspaces[loc.0].tabs[loc.1].panes[loc.2].num;
    if name_taken(&state.data, &name, Some(pane_num)) {
        return Err(RpcError::new(
            "agent_name_taken",
            format!("agent name {name} is already used"),
        ));
    }
    {
        let pane = &mut state.data.workspaces[loc.0].tabs[loc.1].panes[loc.2];
        if let Some(agent) = pane.agent.as_mut() {
            if agent.launch_pending {
                return Err(RpcError::new(
                    "agent_launch_pending",
                    "agent name cannot change while startup is pending",
                ));
            }
            agent.name = Some(name);
        }
    }
    state.save();
    let agent = agent_info_at(&state.data, loc)
        .ok_or_else(|| RpcError::new("agent_not_found", format!("agent target {target} not found")))?;
    Ok(json!({ "agent": agent }))
}

fn handle_request_locked(
    state: &mut State,
    method: &str,
    params: Value,
) -> Result<Value, RpcError> {
    let params = if params.is_null() { json!({}) } else { params };
    if !params.is_object() {
        return Err(RpcError::new(
            "invalid_params",
            "params must be a JSON object",
        ));
    }
    match method {
        "ping" => Ok(json!({
            "version": VERSION,
            "protocol": PROTOCOL,
            "pid": std::process::id(),
        })),
        "session.snapshot" => Ok(json!({ "snapshot": snapshot_value(state) })),
        "session.save" => {
            state.save();
            Ok(json!({}))
        }
        "server.stop" => {
            state.save();
            Ok(json!({}))
        }
        "workspace.create" => handle_workspace_create(state, &params),
        "workspace.list" => Ok(handle_workspace_list(state)),
        "workspace.get" => handle_workspace_get(state, &params),
        "workspace.rename" => handle_workspace_rename(state, &params),
        "workspace.focus" => handle_workspace_focus(state, &params),
        "workspace.close" => handle_workspace_close(state, &params),
        "tab.create" => handle_tab_create(state, &params),
        "tab.list" => handle_tab_list(state, &params),
        "tab.get" => handle_tab_get(state, &params),
        "tab.rename" => handle_tab_rename(state, &params),
        "tab.focus" => handle_tab_focus(state, &params),
        "tab.close" => handle_tab_close(state, &params),
        "pane.list" => handle_pane_list(state, &params),
        "pane.get" => handle_pane_get(state, &params),
        "pane.current" => handle_pane_current(state, &params),
        "pane.split" => handle_pane_split(state, &params),
        "pane.focus" => handle_pane_focus(state, &params),
        "pane.close" => handle_pane_close(state, &params),
        "pane.read" => handle_pane_read(state, &params),
        "pane.run" => handle_pane_run(state, &params),
        "pane.send_text" => handle_pane_send_text(state, &params),
        "pane.send_keys" => handle_pane_send_keys(state, &params),
        "pane.send_input" => handle_pane_send_input(state, &params),
        "pane.report_metadata" => handle_pane_report_metadata(state, &params),
        "pane.report_agent" => report_agent(state, &params, true),
        "pane.report_agent_session" => report_agent(state, &params, false),
        "agent.list" => Ok(handle_agent_list(state)),
        "agent.get" => handle_agent_get(state, &params),
        "agent.start" => handle_agent_start(state, &params),
        "agent.prompt" => handle_agent_prompt(state, &params),
        "agent.restart" => handle_agent_restart(state, &params),
        "agent.send_keys" => handle_agent_send_keys(state, &params),
        "agent.read" => handle_agent_read(state, &params),
        "agent.rename" => handle_agent_rename(state, &params),
        other => Err(RpcError::new(
            "unknown_method",
            format!("unknown method {other}"),
        )),
    }
}

fn wait_agent(shared: &Shared, params: Value) -> Result<Value, RpcError> {
    let target = require_str(&params, "target")?;
    let mut until: Vec<String> = match params.get("until") {
        None | Some(Value::Null) => vec!["idle".into(), "done".into(), "blocked".into(), "exited".into()],
        Some(Value::Array(items)) => {
            let mut out = Vec::new();
            for item in items {
                let Some(value) = item.as_str() else {
                    return Err(RpcError::new(
                        "invalid_params",
                        "until must contain state names",
                    ));
                };
                let state = value.trim().to_ascii_lowercase();
                if state == "settled" {
                    out.extend(["idle".to_string(), "done".into(), "blocked".into(), "exited".into()]);
                } else if matches!(
                    state.as_str(),
                    "idle" | "working" | "blocked" | "done" | "exited" | "unknown"
                ) {
                    out.push(state);
                } else {
                    return Err(RpcError::new(
                        "invalid_params",
                        format!("unsupported wait state {value}"),
                    ));
                }
            }
            if out.is_empty() {
                vec!["idle".into(), "done".into(), "blocked".into(), "exited".into()]
            } else {
                out
            }
        }
        Some(Value::String(value)) => {
            let state = value.trim().to_ascii_lowercase();
            if matches!(
                state.as_str(),
                "idle" | "working" | "blocked" | "done" | "exited" | "unknown"
            ) {
                vec![state]
            } else {
                return Err(RpcError::new(
                    "invalid_params",
                    format!("unsupported wait state {value}"),
                ));
            }
        }
        Some(_) => {
            return Err(RpcError::new(
                "invalid_params",
                "until must be an array of state names",
            ))
        }
    };
    if until.is_empty() {
        until = vec!["idle".into(), "done".into(), "blocked".into()];
    }
    let timeout_ms = params
        .get("timeout_ms")
        .and_then(Value::as_u64)
        .unwrap_or(30_000)
        .clamp(1, 3_600_000);
    let started = Instant::now();
    loop {
        {
            let mut state = shared.lock().unwrap_or_else(|e| e.into_inner());
            let now = now_ms();
            if reconcile_all(&mut state.data, now) {
                state.save();
            }
            let loc = resolve_agent_target(&state.data, &target)?;
            let status = state.data.workspaces[loc.0].tabs[loc.1].panes[loc.2]
                .agent
                .as_ref()
                .map(|agent| agent.status.clone())
                .unwrap_or_else(|| "unknown".into());
            if until.iter().any(|expected| expected == &status) {
                let agent = agent_info_at(&state.data, loc).ok_or_else(|| {
                    RpcError::new("agent_not_found", format!("agent target {target} not found"))
                })?;
                return Ok(json!({ "agent": agent }));
            }
        }
        let elapsed = started.elapsed();
        if elapsed >= Duration::from_millis(timeout_ms) {
            return Err(RpcError::new(
                "timeout",
                format!("timed out waiting for agent {target}"),
            ));
        }
        let remaining = Duration::from_millis(timeout_ms).saturating_sub(elapsed);
        thread::sleep(remaining.min(Duration::from_millis(50)));
    }
}

fn wait_for_output(shared: &Shared, params: Value) -> Result<Value, RpcError> {
    let target = require_str(&params, "pane_id")?;
    let needle = get_str(&params, "match").map(str::to_string);
    let regex_text = get_str(&params, "regex").map(str::to_string);
    if needle.is_none() && regex_text.is_none() {
        return Err(RpcError::new(
            "invalid_params",
            "pane.wait_for_output requires match or regex",
        ));
    }
    let regex = match regex_text.as_deref() {
        Some(pattern) => Some(
            Regex::new(pattern)
                .map_err(|err| RpcError::new("invalid_regex", format!("invalid regex: {err}")))?,
        ),
        None => None,
    };
    let timeout_ms = params
        .get("timeout_ms")
        .and_then(Value::as_u64)
        .unwrap_or(30_000)
        .clamp(1, 3_600_000);
    let started = Instant::now();
    loop {
        {
            let state = shared.lock().unwrap_or_else(|e| e.into_inner());
            let loc = resolve_pane_target(&state.data, &target)?;
            let pane = &state.data.workspaces[loc.0].tabs[loc.1].panes[loc.2];
            let runtime = pane.runtime.as_ref().ok_or_else(|| {
                RpcError::new("pane_unavailable", "pane has no live terminal")
            })?;
            let (text, revision) = {
                let terminal = runtime
                    .terminal
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                let (text, _) = terminal.read("recent", None, "text", true);
                (text, terminal.revision())
            };
            let matched_line = if let Some(pattern) = &regex {
                text.lines()
                    .find(|line| pattern.is_match(line))
                    .map(str::to_string)
            } else if let Some(needle) = &needle {
                if text.contains(needle) {
                    Some(
                        text.lines()
                            .find(|line| line.contains(needle))
                            .unwrap_or(needle.as_str())
                            .to_string(),
                    )
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(line) = matched_line {
                let pid = {
                    let ws = &state.data.workspaces[loc.0];
                    let pane = &ws.tabs[loc.1].panes[loc.2];
                    pane_id(ws.num, pane.num)
                };
                return Ok(json!({
                    "pane_id": pid,
                    "matched_line": line,
                    "revision": revision,
                }));
            }
        }
        let elapsed = started.elapsed();
        if elapsed >= Duration::from_millis(timeout_ms) {
            return Err(RpcError::new(
                "timeout",
                format!("timed out waiting for pane {target} output"),
            ));
        }
        let remaining = Duration::from_millis(timeout_ms).saturating_sub(elapsed);
        thread::sleep(remaining.min(Duration::from_millis(100)));
    }
}

pub type Shared = Arc<Mutex<State>>;

const MAX_RPC_LINE_BYTES: usize = 1024 * 1024;
const MAX_CONNECTIONS: usize = 64;

fn token_matches(supplied: &str, expected: &str) -> bool {
    if supplied.is_empty() || expected.is_empty() {
        return false;
    }
    let a = supplied.as_bytes();
    let b = expected.as_bytes();
    let mut diff = a.len() ^ b.len();
    let n = a.len().max(b.len());
    for i in 0..n {
        let av = a.get(i).copied().unwrap_or(0);
        let bv = b.get(i).copied().unwrap_or(0);
        diff |= (av ^ bv) as usize;
    }
    diff == 0
}

fn admin_token_path(socket_path: &Path) -> PathBuf {
    if let Ok(path) = std::env::var("ROOST_AUTH_TOKEN_FILE") {
        if !path.trim().is_empty() {
            return PathBuf::from(path.trim());
        }
    }
    socket_path
        .parent()
        .unwrap_or_else(|| Path::new("/run/roost"))
        .join("roost.token")
}

fn load_admin_token(socket_path: &Path) -> Option<String> {
    if let Ok(token) = std::env::var("ROOST_AUTH_TOKEN") {
        let token = token.trim();
        if !token.is_empty() {
            return Some(token.to_string());
        }
    }
    let token = fs::read_to_string(admin_token_path(socket_path)).ok()?;
    let token = token.trim().to_string();
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

fn restricted_agent_method(method: &str) -> bool {
    matches!(
        method,
        "pane.report_agent" | "pane.report_agent_session" | "pane.report_metadata"
    )
}

/// Admin clients (the Stormo app and local CLI with token file access) may call
/// any RPC. Agents may only report status for the pane whose per-pane token
/// they hold, which prevents the sandboxed Pi extension from controlling other
/// panes, creating workspaces, or stopping the server.
fn authorize_connection_request(
    shared: &Shared,
    socket_path: &Path,
    supplied: &str,
    method: &str,
    params: &Value,
) -> bool {
    if let Some(admin) = load_admin_token(socket_path) {
        if token_matches(supplied, &admin) {
            return true;
        }
    }
    if !restricted_agent_method(method) || supplied.is_empty() {
        return false;
    }
    let Some(pane_id) = params.get("pane_id").and_then(Value::as_str) else {
        return false;
    };
    let state = shared.lock().unwrap_or_else(|e| e.into_inner());
    let Some(loc) = locate_pane(&state.data, pane_id) else {
        return false;
    };
    let expected = state.data.workspaces[loc.0].tabs[loc.1].panes[loc.2]
        .agent_token
        .as_deref()
        .unwrap_or("");
    token_matches(supplied, expected)
}

fn read_limited_line(reader: &mut BufReader<UnixStream>, max: usize) -> std::io::Result<Option<Vec<u8>>> {
    use std::io::BufRead;
    let mut out = Vec::new();
    loop {
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            if out.is_empty() {
                return Ok(None);
            }
            return Ok(Some(out));
        }
        if let Some(pos) = buf.iter().position(|b| *b == b'\n') {
            if out.len() + pos > max {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "request too large",
                ));
            }
            out.extend_from_slice(&buf[..pos]);
            reader.consume(pos + 1);
            return Ok(Some(out));
        }
        if out.len() + buf.len() > max {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "request too large",
            ));
        }
        let n = buf.len();
        out.extend_from_slice(buf);
        reader.consume(n);
    }
}

pub fn handle_request(shared: &Shared, method: &str, params: Value) -> Result<Value, RpcError> {
    match method {
        "agent.wait" => wait_agent(shared, params),
        "pane.wait_for_output" => wait_for_output(shared, params),
        _ => {
            let mut state = shared.lock().unwrap_or_else(|e| e.into_inner());
            handle_request_locked(&mut state, method, params)
        }
    }
}

fn handle_connection(shared: Shared, stream: UnixStream, socket_path: PathBuf) {
    // Prevent local clients from holding connections open indefinitely and
    // exhausting the connection cap / blocking legitimate admin RPCs.
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(15)));
    let Ok(read_stream) = stream.try_clone() else {
        return;
    };
    let mut writer = stream;
    let mut reader = BufReader::new(read_stream);
    loop {
        let line = match read_limited_line(&mut reader, MAX_RPC_LINE_BYTES) {
            Ok(Some(line)) => line,
            Ok(None) => break,
            Err(_) => break,
        };
        let Ok(line) = String::from_utf8(line) else {
            let response = json!({
                "id": Value::Null,
                "error": { "code": "invalid_request", "message": "request is not valid UTF-8" },
            });
            let _ = writeln!(writer, "{response}");
            let _ = writer.flush();
            break;
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(trimmed) {
            Ok(value) => value,
            Err(err) => {
                let response = json!({
                    "id": Value::Null,
                    "error": { "code": "invalid_request", "message": format!("invalid JSON: {err}") },
                });
                let _ = writeln!(writer, "{response}");
                let _ = writer.flush();
                continue;
            }
        };
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
        let supplied_auth = request
            .get("auth")
            .and_then(Value::as_str)
            .unwrap_or("");
        let response = if method.is_empty() {
            json!({
                "id": id,
                "error": { "code": "invalid_request", "message": "missing method" },
            })
        } else if !authorize_connection_request(
            &shared,
            &socket_path,
            supplied_auth,
            &method,
            &params,
        ) {
            let _ = writeln!(writer, "{response}", response = json!({
                "id": id,
                "error": { "code": "unauthorized", "message": "Roost authentication failed: missing or invalid token" },
            }));
            let _ = writer.flush();
            break;
        } else {
            match handle_request(&shared, &method, params) {
                Ok(result) => json!({ "id": id, "result": result }),
                Err(err) => json!({
                    "id": id,
                    "error": { "code": err.code, "message": err.message },
                }),
            }
        };
        if writeln!(writer, "{response}").is_err() {
            break;
        }
        if writer.flush().is_err() {
            break;
        }
        if method == "server.stop" {
            std::process::exit(0);
        }
    }
}

pub fn run_server(socket_path: &Path, state_dir: &Path) -> anyhow::Result<()> {
    use anyhow::Context;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fs::create_dir_all(state_dir)
        .with_context(|| format!("cannot create state directory {}", state_dir.display()))?;
    if let Some(parent) = socket_path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("cannot create socket directory {}", parent.display()))?;
    }
    if socket_path.exists() {
        let _ = fs::remove_file(socket_path);
    }
    let listener = UnixListener::bind(socket_path)
        .with_context(|| format!("cannot bind socket {}", socket_path.display()))?;
    let _ = fs::set_permissions(socket_path, fs::Permissions::from_mode(0o660));

    let state_path = state_dir.join("session.json");
    let data = load_state_file(&state_path);
    let mut state = State {
        data,
        state_path,
        socket_path: socket_path.to_path_buf(),
    };
    restore_runtimes(&mut state)?;
    state.save();

    let shared: Shared = Arc::new(Mutex::new(state));
    let active_connections = Arc::new(AtomicUsize::new(0));
    let socket_path_owned = socket_path.to_path_buf();
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let count = active_connections.fetch_add(1, Ordering::SeqCst);
                if count >= MAX_CONNECTIONS {
                    active_connections.fetch_sub(1, Ordering::SeqCst);
                    drop(stream);
                    continue;
                }
                let shared = Arc::clone(&shared);
                let conn_count = Arc::clone(&active_connections);
                let token_socket = socket_path_owned.clone();
                let _ = thread::Builder::new()
                    .name("roost-conn".into())
                    .spawn(move || {
                        handle_connection(shared, stream, token_socket);
                        conn_count.fetch_sub(1, Ordering::SeqCst);
                    });
            }
            Err(err) => {
                if err.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                eprintln!("roost: accept failed: {err}");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_agent(status: &str) -> AgentState {
        AgentState {
            kind: "pi".into(),
            status: status.into(),
            ..AgentState::default()
        }
    }

    #[test]
    fn reconcile_marks_dead_reported_process_exited() {
        let mut agent = test_agent("working");
        agent.process_started = true;
        agent.agent_pid = Some(u32::MAX);
        let changed = reconcile_agent_at(&mut agent, None, &BTreeMap::new(), now_ms());
        assert!(changed);
        assert_eq!(agent.status, "exited");
        assert!(agent.process_exited);
        assert_eq!(
            agent.message.as_deref(),
            Some("agent process stopped unexpectedly: agent process exited unexpectedly")
        );
        // Latching is idempotent: no further state_seq churn.
        let seq = agent.state_seq;
        assert!(!reconcile_agent_at(&mut agent, None, &BTreeMap::new(), now_ms()));
        assert_eq!(agent.state_seq, seq);
    }

    #[test]
    fn exit_report_captures_oom_and_blocks_after_repeated_exits() {
        let path = std::env::temp_dir().join(format!(
            "roost-exit-{}-{}.json",
            std::process::id(),
            now_ms()
        ));
        fs::write(
            &path,
            r#"{"status":137,"signal":9,"oom_kill":true,"unexpected":true}"#,
        )
        .unwrap();
        let mut env = BTreeMap::new();
        env.insert(
            "STORMO_AGENT_EXIT_FILE".into(),
            path.to_string_lossy().to_string(),
        );
        let mut agent = test_agent("working");
        agent.process_started = true;
        agent.agent_pid = Some(u32::MAX);
        assert!(reconcile_agent_at(&mut agent, None, &env, 1_000));
        assert_eq!(agent.status, "exited");
        assert_eq!(
            agent.exit_reason.as_deref(),
            Some("killed by SIGKILL (OOM kill)")
        );
        assert!(agent.exit_unexpected);
        assert!(!agent.auto_restart_blocked);
        for now in [2_000, 3_000] {
            agent.process_exited = false;
            agent.status = "working".into();
            agent.agent_pid = Some(u32::MAX);
            agent.agent_pid_start_time = None;
            assert!(reconcile_agent_at(&mut agent, None, &env, now));
        }
        assert!(agent.auto_restart_blocked);
        assert_eq!(agent.recent_exits_ms.len(), 3);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn reconcile_keeps_live_reported_process_working() {
        let pid = std::process::id();
        let mut agent = test_agent("working");
        agent.process_started = true;
        agent.agent_pid = Some(pid);
        agent.agent_pid_start_time = process_start_time(pid);
        assert!(!reconcile_agent_at(&mut agent, None, &BTreeMap::new(), now_ms()));
        assert_eq!(agent.status, "working");
        assert!(!agent.process_exited);
    }

    #[test]
    fn reconcile_settles_launch_once_agent_reports() {
        let now = now_ms();
        let mut agent = test_agent("unknown");
        agent.launch_pending = true;
        agent.launch_started_ms = now.saturating_sub(SETTLE_MS + 10);
        agent.reported_state = true;
        agent.status = "idle".into();
        assert!(reconcile_agent_at(&mut agent, None, &BTreeMap::new(), now));
        assert!(!agent.launch_pending);
        assert!(agent.interactive_ready);
    }

    #[test]
    fn aggregate_prioritizes_exited_over_idle_and_done() {
        assert_eq!(aggregate_status(&["idle", "exited", "done"]), "exited");
        assert_eq!(aggregate_status(&["working", "exited"]), "working");
        assert_eq!(aggregate_status(&["blocked", "exited"]), "blocked");
    }

    #[test]
    fn state_report_accepts_exited() {
        assert_eq!(parse_state_report(Some("EXITED")).unwrap(), "exited");
        assert!(parse_state_report(Some("bogus")).is_err());
    }
}
