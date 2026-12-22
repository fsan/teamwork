use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use clap::{Args, Parser, Subcommand};
use serde_json::{json, Value};

use crate::run_server;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone)]
pub struct CliError {
    pub code: String,
    pub message: String,
}

impl CliError {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
        }
    }
}

#[derive(Parser, Debug)]
#[command(
    name = "roost",
    version,
    about = "Roost terminal workspace and agent coordinator for Stormo"
)]
pub struct Cli {
    /// Unix socket path (defaults to $ROOST_SOCKET_PATH or /run/roost/roost.sock)
    #[arg(long, global = true)]
    pub socket: Option<PathBuf>,
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Run or control the Roost server
    Server(ServerArgs),
    /// Check that the Roost server is reachable
    Status,
    /// Alias for status
    Ping,
    /// Print the full session snapshot
    Snapshot,
    Workspace(WorkspaceCmd),
    Tab(TabCmd),
    Pane(PaneCmd),
    Agent(AgentCmd),
}

#[derive(Args, Debug)]
pub struct ServerArgs {
    /// Directory for session.json (defaults to $ROOST_STATE_DIR or /data/roost/state)
    #[arg(long)]
    pub state_dir: Option<PathBuf>,
    #[command(subcommand)]
    pub command: Option<ServerSub>,
}

#[derive(Subcommand, Debug)]
pub enum ServerSub {
    /// Ask the running server to exit
    Stop,
}

#[derive(Args, Debug)]
pub struct WorkspaceCmd {
    #[command(subcommand)]
    pub command: WorkspaceSub,
}

#[derive(Subcommand, Debug)]
pub enum WorkspaceSub {
    List,
    Create {
        #[arg(long)]
        cwd: Option<String>,
        #[arg(long)]
        label: Option<String>,
        #[arg(long)]
        no_focus: bool,
    },
    Get {
        workspace_id: String,
    },
    Rename {
        workspace_id: String,
        label: String,
    },
    Focus {
        workspace_id: String,
    },
    Close {
        workspace_id: String,
        #[arg(long)]
        group: bool,
    },
}

#[derive(Args, Debug)]
pub struct TabCmd {
    #[command(subcommand)]
    pub command: TabSub,
}

#[derive(Subcommand, Debug)]
pub enum TabSub {
    List {
        #[arg(long)]
        workspace: Option<String>,
    },
    Create {
        #[arg(long)]
        workspace: Option<String>,
        #[arg(long)]
        cwd: Option<String>,
        #[arg(long)]
        label: Option<String>,
        #[arg(long)]
        no_focus: bool,
    },
    Get {
        tab_id: String,
    },
    Rename {
        tab_id: String,
        label: String,
    },
    Focus {
        tab_id: String,
    },
    Close {
        tab_id: String,
    },
}

#[derive(Args, Debug)]
pub struct PaneCmd {
    #[command(subcommand)]
    pub command: PaneSub,
}

#[derive(Subcommand, Debug)]
pub enum PaneSub {
    List {
        #[arg(long)]
        workspace: Option<String>,
        #[arg(long)]
        tab: Option<String>,
    },
    Get {
        pane_id: String,
    },
    Current {
        #[arg(long)]
        current: bool,
        #[arg(long)]
        pane: Option<String>,
    },
    Split {
        #[arg(long)]
        current: bool,
        #[arg(long)]
        pane: Option<String>,
        #[arg(long, default_value = "right")]
        direction: String,
        #[arg(long)]
        cwd: Option<String>,
        #[arg(long)]
        no_focus: bool,
    },
    Run {
        pane_id: String,
        command: String,
    },
    Read {
        pane_id: String,
        #[arg(long, default_value = "recent")]
        source: String,
        #[arg(long)]
        lines: Option<u32>,
        #[arg(long, default_value = "text")]
        format: String,
    },
    SendKeys {
        pane_id: String,
        #[arg(required = true)]
        keys: Vec<String>,
    },
    SendText {
        pane_id: String,
        text: String,
    },
    WaitOutput {
        pane_id: String,
        #[arg(long = "match")]
        match_text: Option<String>,
        #[arg(long)]
        regex: Option<String>,
        #[arg(long)]
        timeout: Option<u64>,
    },
    Focus {
        pane_id: String,
    },
    Close {
        pane_id: String,
    },
}

#[derive(Args, Debug)]
pub struct AgentCmd {
    #[command(subcommand)]
    pub command: AgentSub,
}

#[derive(Subcommand, Debug)]
pub enum AgentSub {
    List,
    Get {
        target: String,
    },
    Start {
        name: String,
        #[arg(long, default_value = "pi")]
        kind: String,
        #[arg(long)]
        pane: String,
        #[arg(last = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    Prompt {
        target: String,
        text: String,
        #[arg(long)]
        wait: bool,
        #[arg(long = "until")]
        until: Vec<String>,
        #[arg(long)]
        timeout: Option<u64>,
    },
    Read {
        target: String,
        #[arg(long, default_value = "recent")]
        source: String,
        #[arg(long)]
        lines: Option<u32>,
        #[arg(long, default_value = "text")]
        format: String,
    },
    Restart {
        target: String,
    },
    SendKeys {
        target: String,
        #[arg(required = true)]
        keys: Vec<String>,
    },
    Wait {
        target: String,
        #[arg(long = "until")]
        until: Vec<String>,
        #[arg(long)]
        timeout: Option<u64>,
    },
    Rename {
        target: String,
        name: String,
    },
}

struct Client {
    socket: PathBuf,
    auth_token: String,
}

fn resolve_auth_token(socket: &std::path::Path) -> String {
    if let Ok(token) = std::env::var("ROOST_AUTH_TOKEN") {
        let token = token.trim();
        if !token.is_empty() {
            return token.to_string();
        }
    }
    let path = std::env::var("ROOST_AUTH_TOKEN_FILE")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            socket
                .parent()
                .unwrap_or_else(|| std::path::Path::new("/run/roost"))
                .join("roost.token")
        });
    std::fs::read_to_string(path)
        .map(|token| token.trim().to_string())
        .unwrap_or_default()
}

impl Client {
    fn request(&self, method: &str, params: Value) -> Result<Value, CliError> {
        use std::io::{BufRead, BufReader, Write};
        use std::os::unix::net::UnixStream;

        let mut stream = UnixStream::connect(&self.socket).map_err(|err| {
            CliError::new(
                "roost_unavailable",
                format!(
                    "cannot connect to roost socket {}: {err}",
                    self.socket.display()
                ),
            )
        })?;
        let id = format!("cli:{}:{}", method, NEXT_ID.fetch_add(1, Ordering::Relaxed));
        let request = json!({ "id": id, "method": method, "params": params, "auth": self.auth_token });
        let line = serde_json::to_string(&request)
            .map_err(|err| CliError::new("encode_error", err.to_string()))?;
        stream
            .write_all(line.as_bytes())
            .and_then(|_| stream.write_all(b"\n"))
            .and_then(|_| stream.flush())
            .map_err(|err| CliError::new("roost_write_failed", err.to_string()))?;
        let mut reader = BufReader::new(stream);
        let mut buf = String::new();
        loop {
            buf.clear();
            let n = reader
                .read_line(&mut buf)
                .map_err(|err| CliError::new("roost_read_failed", err.to_string()))?;
            if n == 0 {
                return Err(CliError::new(
                    "roost_disconnected",
                    format!("roost closed the connection during {method}"),
                ));
            }
            let trimmed = buf.trim();
            if trimmed.is_empty() {
                continue;
            }
            let value: Value = serde_json::from_str(trimmed).map_err(|err| {
                CliError::new("roost_bad_json", format!("invalid JSON from server: {err}"))
            })?;
            if value.get("id").and_then(Value::as_str) != Some(id.as_str()) {
                continue;
            }
            if let Some(err) = value.get("error") {
                let code = err
                    .get("code")
                    .and_then(Value::as_str)
                    .unwrap_or("roost_error");
                let message = err
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("roost request failed");
                return Err(CliError::new(code, message));
            }
            return Ok(value.get("result").cloned().unwrap_or(Value::Null));
        }
    }
}

fn env_pane_id() -> Option<String> {
    std::env::var("ROOST_PANE_ID")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn resolve_socket(cli: &Cli) -> PathBuf {
    cli.socket.clone().unwrap_or_else(|| {
        std::env::var("ROOST_SOCKET_PATH")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/run/roost/roost.sock"))
    })
}

fn resolve_state_dir(args: &ServerArgs) -> PathBuf {
    args.state_dir.clone().unwrap_or_else(|| {
        std::env::var("ROOST_STATE_DIR")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/data/roost/state"))
    })
}

pub fn run(cli: Cli) -> Result<Option<Value>, CliError> {
    let socket = resolve_socket(&cli);
    let auth_token = resolve_auth_token(&socket);
    let client = Client {
        socket: socket.clone(),
        auth_token,
    };
    match cli.command {
        Commands::Server(args) => match args.command {
            Some(ServerSub::Stop) => {
                let result = client.request("server.stop", json!({}))?;
                Ok(Some(result))
            }
            None => {
                let state_dir = resolve_state_dir(&args);
                run_server(&socket, &state_dir).map_err(|err| {
                    CliError::new("server_error", format!("{err:#}"))
                })?;
                Ok(None)
            }
        },
        Commands::Status | Commands::Ping => Ok(Some(client.request("ping", json!({}))?)),
        Commands::Snapshot => {
            let result = client.request("session.snapshot", json!({}))?;
            Ok(Some(result.get("snapshot").cloned().unwrap_or(result)))
        }
        Commands::Workspace(cmd) => match cmd.command {
            WorkspaceSub::List => Ok(Some(client.request("workspace.list", json!({}))?)),
            WorkspaceSub::Create {
                cwd,
                label,
                no_focus,
            } => {
                let mut params = json!({
                    "focus": !no_focus,
                });
                if let Some(cwd) = cwd {
                    params["cwd"] = json!(cwd);
                }
                if let Some(label) = label {
                    params["label"] = json!(label);
                }
                Ok(Some(client.request("workspace.create", params)?))
            }
            WorkspaceSub::Get { workspace_id } => Ok(Some(
                client.request("workspace.get", json!({ "workspace_id": workspace_id }))?,
            )),
            WorkspaceSub::Rename {
                workspace_id,
                label,
            } => Ok(Some(client.request(
                "workspace.rename",
                json!({ "workspace_id": workspace_id, "label": label }),
            )?)),
            WorkspaceSub::Focus { workspace_id } => Ok(Some(client.request(
                "workspace.focus",
                json!({ "workspace_id": workspace_id }),
            )?)),
            WorkspaceSub::Close {
                workspace_id,
                group,
            } => Ok(Some(client.request(
                "workspace.close",
                json!({ "workspace_id": workspace_id, "close_group": group }),
            )?)),
        },
        Commands::Tab(cmd) => match cmd.command {
            TabSub::List { workspace } => {
                let mut params = json!({});
                if let Some(workspace) = workspace {
                    params["workspace_id"] = json!(workspace);
                }
                Ok(Some(client.request("tab.list", params)?))
            }
            TabSub::Create {
                workspace,
                cwd,
                label,
                no_focus,
            } => {
                let workspace = workspace
                    .or_else(|| std::env::var("ROOST_WORKSPACE_ID").ok())
                    .filter(|value| !value.trim().is_empty())
                    .ok_or_else(|| {
                        CliError::new(
                            "invalid_params",
                            "tab create requires --workspace or ROOST_WORKSPACE_ID",
                        )
                    })?;
                let mut params = json!({ "workspace_id": workspace, "focus": !no_focus });
                if let Some(cwd) = cwd {
                    params["cwd"] = json!(cwd);
                }
                if let Some(label) = label {
                    params["label"] = json!(label);
                }
                Ok(Some(client.request("tab.create", params)?))
            }
            TabSub::Get { tab_id } => Ok(Some(
                client.request("tab.get", json!({ "tab_id": tab_id }))?,
            )),
            TabSub::Rename { tab_id, label } => Ok(Some(client.request(
                "tab.rename",
                json!({ "tab_id": tab_id, "label": label }),
            )?)),
            TabSub::Focus { tab_id } => Ok(Some(client.request(
                "tab.focus",
                json!({ "tab_id": tab_id }),
            )?)),
            TabSub::Close { tab_id } => Ok(Some(
                client.request("tab.close", json!({ "tab_id": tab_id }))?,
            )),
        },
        Commands::Pane(cmd) => match cmd.command {
            PaneSub::List { workspace, tab } => {
                let mut params = json!({});
                if let Some(workspace) = workspace {
                    params["workspace_id"] = json!(workspace);
                }
                if let Some(tab) = tab {
                    params["tab_id"] = json!(tab);
                }
                Ok(Some(client.request("pane.list", params)?))
            }
            PaneSub::Get { pane_id } => Ok(Some(
                client.request("pane.get", json!({ "pane_id": pane_id }))?,
            )),
            PaneSub::Current { current, pane } => {
                let target = if current {
                    Some(env_pane_id().ok_or_else(|| {
                        CliError::new(
                            "not_in_roost_pane",
                            "--current requires ROOST_PANE_ID in the environment",
                        )
                    })?)
                } else {
                    pane
                };
                let mut params = json!({});
                if let Some(target) = target {
                    params["pane_id"] = json!(target);
                }
                Ok(Some(client.request("pane.current", params)?))
            }
            PaneSub::Split {
                current,
                pane,
                direction,
                cwd,
                no_focus,
            } => {
                let target = if current {
                    Some(env_pane_id().ok_or_else(|| {
                        CliError::new(
                            "not_in_roost_pane",
                            "--current requires ROOST_PANE_ID in the environment",
                        )
                    })?)
                } else {
                    pane
                };
                let mut params = json!({
                    "direction": direction,
                    "focus": !no_focus,
                });
                if let Some(target) = target {
                    params["pane_id"] = json!(target);
                }
                if let Some(cwd) = cwd {
                    params["cwd"] = json!(cwd);
                }
                Ok(Some(client.request("pane.split", params)?))
            }
            PaneSub::Run { pane_id, command } => Ok(Some(client.request(
                "pane.run",
                json!({ "pane_id": pane_id, "command": command }),
            )?)),
            PaneSub::Read {
                pane_id,
                source,
                lines,
                format,
            } => {
                let mut params = json!({
                    "pane_id": pane_id,
                    "source": source,
                    "format": format,
                    "strip_ansi": format != "ansi",
                });
                if let Some(lines) = lines {
                    params["lines"] = json!(lines);
                }
                Ok(Some(client.request("pane.read", params)?))
            }
            PaneSub::SendKeys { pane_id, keys } => Ok(Some(client.request(
                "pane.send_keys",
                json!({ "pane_id": pane_id, "keys": keys }),
            )?)),
            PaneSub::SendText { pane_id, text } => Ok(Some(client.request(
                "pane.send_text",
                json!({ "pane_id": pane_id, "text": text }),
            )?)),
            PaneSub::WaitOutput {
                pane_id,
                match_text,
                regex,
                timeout,
            } => {
                let mut params = json!({ "pane_id": pane_id });
                if let Some(match_text) = match_text {
                    params["match"] = json!(match_text);
                }
                if let Some(regex) = regex {
                    params["regex"] = json!(regex);
                }
                if let Some(timeout) = timeout {
                    params["timeout_ms"] = json!(timeout);
                }
                Ok(Some(client.request("pane.wait_for_output", params)?))
            }
            PaneSub::Focus { pane_id } => Ok(Some(client.request(
                "pane.focus",
                json!({ "pane_id": pane_id }),
            )?)),
            PaneSub::Close { pane_id } => Ok(Some(
                client.request("pane.close", json!({ "pane_id": pane_id }))?,
            )),
        },
        Commands::Agent(cmd) => match cmd.command {
            AgentSub::List => Ok(Some(client.request("agent.list", json!({}))?)),
            AgentSub::Get { target } => Ok(Some(
                client.request("agent.get", json!({ "target": target }))?,
            )),
            AgentSub::Start {
                name,
                kind,
                pane,
                args,
            } => {
                let start = client.request(
                    "agent.start",
                    json!({
                        "name": name,
                        "kind": kind,
                        "pane_id": pane,
                        "args": args,
                        "timeout_ms": 30000,
                    }),
                )?;
                let target = start
                    .get("agent")
                    .and_then(|agent| agent.get("pane_id"))
                    .and_then(Value::as_str)
                    .unwrap_or(&name)
                    .to_string();
                let started = Instant::now();
                loop {
                    let got = client.request("agent.get", json!({ "target": target }))?;
                    let agent = got.get("agent").cloned().unwrap_or(Value::Null);
                    let pending = agent
                        .get("launch_pending")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    if !pending {
                        return Ok(Some(json!({ "agent": agent })));
                    }
                    if started.elapsed() >= Duration::from_secs(30) {
                        return Err(CliError::new(
                            "timeout",
                            format!("timed out waiting for agent {name} to become ready"),
                        ));
                    }
                    thread::sleep(Duration::from_millis(100));
                }
            }
            AgentSub::Prompt {
                target,
                text,
                wait,
                until,
                timeout,
            } => {
                let before = client
                    .request("agent.get", json!({ "target": target }))
                    .ok()
                    .and_then(|value| value.get("agent").cloned());
                let before_status = before
                    .as_ref()
                    .and_then(|agent| agent.get("agent_status"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let before_seq = before
                    .as_ref()
                    .and_then(|agent| agent.get("state_change_seq"))
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let was_working = before_status == "working";
                let result = client.request(
                    "agent.prompt",
                    json!({ "target": target, "text": text }),
                )?;
                if !(wait || !until.is_empty()) {
                    return Ok(Some(result));
                }
                if !until.is_empty() {
                    let mut params = json!({ "target": target, "until": until });
                    if let Some(timeout) = timeout {
                        params["timeout_ms"] = json!(timeout);
                    }
                    return Ok(Some(client.request("agent.wait", params)?));
                }
                let total_timeout = timeout.unwrap_or(120_000);
                let deadline = Instant::now() + Duration::from_millis(total_timeout);
                if !was_working {
                    let gate = Instant::now() + Duration::from_secs(5);
                    loop {
                        let got = client.request("agent.get", json!({ "target": target }))?;
                        let agent = got.get("agent").cloned().unwrap_or(Value::Null);
                        let status = agent
                            .get("agent_status")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let seq = agent
                            .get("state_change_seq")
                            .and_then(Value::as_u64)
                            .unwrap_or(before_seq);
                        if status == "exited" {
                            return Err(CliError::new(
                                "agent_not_running",
                                format!("agent {target} process exited before it started working"),
                            ));
                        }
                        if matches!(status, "working" | "blocked") && seq != before_seq {
                            break;
                        }
                        if matches!(status, "idle" | "done")
                            && seq >= before_seq.saturating_add(2)
                        {
                            return Ok(Some(json!({ "agent": agent })));
                        }
                        if Instant::now() >= gate {
                            return Err(CliError::new(
                                "agent_prompt_stalled",
                                format!(
                                    "agent {target} did not start working after the prompt was submitted"
                                ),
                            ));
                        }
                        thread::sleep(Duration::from_millis(50));
                    }
                }
                let remaining = deadline
                    .saturating_duration_since(Instant::now())
                    .as_millis() as u64;
                if remaining == 0 {
                    return Err(CliError::new(
                        "timeout",
                        format!("timed out waiting for agent {target} to settle"),
                    ));
                }
                Ok(Some(
                    client.request(
                        "agent.wait",
                        json!({ "target": target, "timeout_ms": remaining.max(1) }),
                    )?,
                ))
            }
            AgentSub::Read {
                target,
                source,
                lines,
                format,
            } => {
                let mut params = json!({
                    "target": target,
                    "source": source,
                    "format": format,
                    "strip_ansi": format != "ansi",
                });
                if let Some(lines) = lines {
                    params["lines"] = json!(lines);
                }
                Ok(Some(client.request("agent.read", params)?))
            }
            AgentSub::Restart { target } => Ok(Some(client.request(
                "agent.restart",
                json!({ "target": target }),
            )?)),
            AgentSub::SendKeys { target, keys } => Ok(Some(client.request(
                "agent.send_keys",
                json!({ "target": target, "keys": keys }),
            )?)),
            AgentSub::Wait {
                target,
                until,
                timeout,
            } => {
                let mut params = json!({ "target": target });
                if !until.is_empty() {
                    params["until"] = json!(until);
                }
                if let Some(timeout) = timeout {
                    params["timeout_ms"] = json!(timeout);
                }
                Ok(Some(client.request("agent.wait", params)?))
            }
            AgentSub::Rename { target, name } => Ok(Some(client.request(
                "agent.rename",
                json!({ "target": target, "name": name }),
            )?)),
        },
    }
}

pub fn print_error(err: &CliError) {
    let payload = json!({
        "error": {
            "code": err.code,
            "message": err.message,
        }
    });
    eprintln!("{payload}");
}
