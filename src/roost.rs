use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

#[derive(Debug, Clone)]
pub struct RoostError {
    pub code: String,
    pub message: String,
}

impl std::fmt::Display for RoostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for RoostError {}

#[derive(Debug, Clone)]
pub struct RoostClient {
    socket_path: PathBuf,
    auth_token: String,
    next_id: std::sync::Arc<AtomicU64>,
    timeout: Duration,
}

fn roost_token_path(socket_path: &std::path::Path) -> PathBuf {
    socket_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("/run/roost"))
        .join("roost.token")
}

fn load_or_create_roost_token(socket_path: &std::path::Path) -> String {
    if let Ok(token) = std::env::var("ROOST_AUTH_TOKEN") {
        let token = token.trim();
        if !token.is_empty() {
            return token.to_string();
        }
    }
    let path = roost_token_path(socket_path);
    if let Ok(token) = std::fs::read_to_string(&path) {
        let token = token.trim();
        if !token.is_empty() {
            return token.to_string();
        }
    }
    let token = uuid::Uuid::new_v4().simple().to_string();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("token.tmp");
    if std::fs::write(&tmp, &token).is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        let _ = std::fs::rename(&tmp, &path);
    }
    token
}

impl RoostClient {
    pub fn new(socket_path: PathBuf) -> Self {
        let auth_token = load_or_create_roost_token(&socket_path);
        Self {
            socket_path,
            auth_token,
            next_id: std::sync::Arc::new(AtomicU64::new(1)),
            timeout: Duration::from_secs(35),
        }
    }

    fn request_id(&self, method: &str) -> String {
        let n = self.next_id.fetch_add(1, Ordering::Relaxed);
        format!("web:{}:{}", method, n)
    }

    pub async fn request(&self, method: &str, params: Value) -> Result<Value, RoostError> {
        match tokio::time::timeout(self.timeout, self.request_inner(method, params)).await {
            Ok(result) => result,
            Err(_) => Err(RoostError {
                code: "timeout".into(),
                message: format!("roost request {method} timed out"),
            }),
        }
    }

    async fn request_inner(&self, method: &str, params: Value) -> Result<Value, RoostError> {
        let id = self.request_id(method);
        let line = serde_json::to_string(&json!({
            "id": id,
            "method": method,
            "params": params,
            "auth": self.auth_token,
        }))
        .map_err(|e| RoostError {
            code: "encode_error".into(),
            message: e.to_string(),
        })?;

        let stream = UnixStream::connect(&self.socket_path)
            .await
            .map_err(|e| RoostError {
                code: "roost_unavailable".into(),
                message: format!("cannot connect to roost socket {}: {e}", self.socket_path.display()),
            })?;
        let (read_half, mut write_half) = stream.into_split();
        write_half
            .write_all(line.as_bytes())
            .await
            .map_err(|e| RoostError {
                code: "roost_write_failed".into(),
                message: e.to_string(),
            })?;
        write_half.write_all(b"\n").await.map_err(|e| RoostError {
            code: "roost_write_failed".into(),
            message: e.to_string(),
        })?;
        write_half.flush().await.map_err(|e| RoostError {
            code: "roost_write_failed".into(),
            message: e.to_string(),
        })?;

        let mut reader = BufReader::new(read_half);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            let n = reader.read_until(b'\n', &mut buf).await.map_err(|e| RoostError {
                code: "roost_read_failed".into(),
                message: e.to_string(),
            })?;
            if n == 0 {
                return Err(RoostError {
                    code: "roost_disconnected".into(),
                    message: format!("roost closed the connection during {method}"),
                });
            }
            while matches!(buf.last(), Some(b'\n' | b'\r')) {
                buf.pop();
            }
            if buf.is_empty() {
                continue;
            }
            let value: Value = serde_json::from_slice(&buf).map_err(|e| RoostError {
                code: "roost_bad_json".into(),
                message: format!("invalid JSON from roost: {e}"),
            })?;
            // Ordinary requests only receive a response for our id. Ignore
            // unrelated records if a server ever sends any.
            if value.get("id").and_then(Value::as_str) != Some(id.as_str()) {
                if let Some(err) = value.get("error") {
                    // No id or mismatched id: only surface when there is no id.
                    if value.get("id").is_none() {
                        return Err(error_from_value(err));
                    }
                }
                continue;
            }
            if let Some(err) = value.get("error") {
                return Err(error_from_value(err));
            }
            return Ok(value.get("result").cloned().unwrap_or(Value::Null));
        }
    }

    pub async fn snapshot(&self) -> Result<Value, RoostError> {
        let result = self.request("session.snapshot", json!({})).await?;
        Ok(result
            .get("snapshot")
            .cloned()
            .unwrap_or_else(|| json!({})))
    }

    pub async fn ping(&self) -> Result<Value, RoostError> {
        self.request("ping", json!({})).await
    }

    pub async fn create_workspace(
        &self,
        cwd: &str,
        label: &str,
        env: Value,
        agent_token: &str,
    ) -> Result<Value, RoostError> {
        self.request(
            "workspace.create",
            json!({
                "cwd": cwd,
                "label": label,
                "focus": false,
                "env": env,
                "agent_token": agent_token,
            }),
        )
        .await
    }

    pub async fn create_tab(
        &self,
        workspace_id: &str,
        cwd: &str,
        label: &str,
        env: Value,
        agent_token: &str,
    ) -> Result<Value, RoostError> {
        self.request(
            "tab.create",
            json!({
                "workspace_id": workspace_id,
                "cwd": cwd,
                "label": label,
                "focus": false,
                "env": env,
                "agent_token": agent_token,
            }),
        )
        .await
    }

    pub async fn start_agent(
        &self,
        name: &str,
        kind: &str,
        pane_id: &str,
        args: Vec<String>,
    ) -> Result<Value, RoostError> {
        self.request(
            "agent.start",
            json!({
                "name": name,
                "kind": kind,
                "pane_id": pane_id,
                "args": args,
                "timeout_ms": 30000,
            }),
        )
        .await
    }

    pub async fn get_agent(&self, target: &str) -> Result<Value, RoostError> {
        self.request("agent.get", json!({ "target": target })).await
    }

    pub async fn prompt_agent(&self, target: &str, text: &str) -> Result<Value, RoostError> {
        self.request(
            "agent.prompt",
            json!({
                "target": target,
                "text": text,
            }),
        )
        .await
    }

    pub async fn restart_agent(&self, target: &str) -> Result<Value, RoostError> {
        self.request("agent.restart", json!({ "target": target })).await
    }

    pub async fn send_keys(&self, target: &str, keys: Vec<String>) -> Result<Value, RoostError> {
        self.request(
            "agent.send_keys",
            json!({
                "target": target,
                "keys": keys,
            }),
        )
        .await
    }

    pub async fn read_agent(
        &self,
        target: &str,
        lines: u32,
        source: &str,
    ) -> Result<Value, RoostError> {
        self.request(
            "agent.read",
            json!({
                "target": target,
                "source": source,
                "lines": lines,
                "format": "text",
                "strip_ansi": true,
            }),
        )
        .await
    }

    pub async fn read_pane(
        &self,
        pane_id: &str,
        lines: u32,
        source: &str,
    ) -> Result<Value, RoostError> {
        self.request(
            "pane.read",
            json!({
                "pane_id": pane_id,
                "source": source,
                "lines": lines,
                "format": "text",
                "strip_ansi": true,
            }),
        )
        .await
    }

    pub async fn close_tab(&self, tab_id: &str) -> Result<Value, RoostError> {
        self.request("tab.close", json!({ "tab_id": tab_id })).await
    }

    pub async fn close_workspace(&self, workspace_id: &str) -> Result<Value, RoostError> {
        let result = self
            .request("workspace.close", json!({ "workspace_id": workspace_id }))
            .await;
        match result {
            Err(err) if err.code == "workspace_group_close_required" => {
                self.request(
                    "workspace.close",
                    json!({ "workspace_id": workspace_id, "close_group": true }),
                )
                .await
            }
            other => other,
        }
    }

    pub async fn close_pane(&self, pane_id: &str) -> Result<Value, RoostError> {
        self.request("pane.close", json!({ "pane_id": pane_id })).await
    }

    pub async fn rename_tab(&self, tab_id: &str, label: &str) -> Result<Value, RoostError> {
        self.request(
            "tab.rename",
            json!({ "tab_id": tab_id, "label": label }),
        )
        .await
    }

    pub async fn rename_agent(&self, target: &str, name: &str) -> Result<Value, RoostError> {
        self.request(
            "agent.rename",
            json!({ "target": target, "name": name }),
        )
        .await
    }
}

fn error_from_value(err: &Value) -> RoostError {
    RoostError {
        code: err
            .get("code")
            .and_then(Value::as_str)
            .unwrap_or("roost_error")
            .to_string(),
        message: err
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("roost request failed")
            .to_string(),
    }
}
