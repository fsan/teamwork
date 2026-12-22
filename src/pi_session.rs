use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallView {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageAttachmentView {
    pub mime_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

pub const ALLOWED_IMAGE_MIMES: &[&str] = &[
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "image/bmp",
    "image/avif",
];

pub fn normalize_image_mime(raw: &str) -> Option<String> {
    let lower = raw.trim().to_ascii_lowercase();
    let mime = if lower == "image/jpg" { "image/jpeg".to_string() } else { lower };
    if ALLOWED_IMAGE_MIMES.contains(&mime.as_str()) {
        Some(mime)
    } else {
        None
    }
}

pub fn mime_from_image_extension(path: &str) -> Option<&'static str> {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        "avif" => Some("image/avif"),
        _ => None,
    }
}

pub fn extension_for_image_mime(mime: &str) -> &'static str {
    match normalize_image_mime(mime).as_deref() {
        Some("image/png") => "png",
        Some("image/jpeg") => "jpg",
        Some("image/gif") => "gif",
        Some("image/webp") => "webp",
        Some("image/bmp") => "bmp",
        Some("image/avif") => "avif",
        _ => "img",
    }
}

fn image_from_data_url(url: &str) -> Option<ImageAttachmentView> {
    let rest = url.strip_prefix("data:")?;
    let (meta, data) = rest.split_once(',')?;
    if !meta.to_ascii_lowercase().contains(";base64") {
        return None;
    }
    let mime_raw = meta.split(';').next().unwrap_or("");
    let mime_type = normalize_image_mime(mime_raw)?;
    if data.is_empty() || data.len() > 24_000_000 {
        return None;
    }
    Some(ImageAttachmentView {
        mime_type,
        data: Some(data.to_string()),
        url: None,
        name: None,
    })
}

fn extract_images(content: Option<&Value>) -> Vec<ImageAttachmentView> {
    let Some(blocks) = content.and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut images = Vec::new();
    for block in blocks {
        let block_type = block.get("type").and_then(Value::as_str).unwrap_or("");
        match block_type {
            "image" => {
                let mime = block
                    .get("mimeType")
                    .or_else(|| block.get("mime_type"))
                    .and_then(Value::as_str)
                    .and_then(normalize_image_mime);
                let data = block
                    .get("data")
                    .and_then(Value::as_str)
                    .filter(|d| !d.is_empty() && d.len() <= 24_000_000);
                if let (Some(mime_type), Some(data)) = (mime, data) {
                    images.push(ImageAttachmentView {
                        mime_type,
                        data: Some(data.to_string()),
                        url: None,
                        name: block.get("name").and_then(Value::as_str).map(ToOwned::to_owned),
                    });
                }
            }
            "image_url" => {
                let url = block
                    .get("image_url")
                    .and_then(|v| v.get("url").or(Some(v)))
                    .or_else(|| block.get("url"))
                    .and_then(Value::as_str);
                if let Some(url) = url {
                    if url.starts_with("data:") {
                        if let Some(mut img) = image_from_data_url(url) {
                            img.name = block.get("name").and_then(Value::as_str).map(ToOwned::to_owned);
                            images.push(img);
                        }
                    } else if url.starts_with("https://") || url.starts_with("http://") || url.starts_with("/api/") {
                        let mime_type = block
                            .get("mimeType")
                            .or_else(|| block.get("mime_type"))
                            .and_then(Value::as_str)
                            .and_then(normalize_image_mime)
                            .unwrap_or_else(|| "image/png".to_string());
                        images.push(ImageAttachmentView {
                            mime_type,
                            data: None,
                            url: Some(url.to_string()),
                            name: block.get("name").and_then(Value::as_str).map(ToOwned::to_owned),
                        });
                    }
                }
            }
            _ => {}
        }
    }
    images
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    /// user | assistant | tool | system
    pub role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp_ms: Option<u64>,
    #[serde(default)]
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thinking: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolCallView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<ImageAttachmentView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_error: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SessionSummary {
    pub exists: bool,
    pub revision: String,
    pub message_count: usize,
    pub preview: String,
    pub last_activity: Option<String>,
    pub last_activity_ms: Option<u64>,
    pub model: Option<String>,
    pub session_id: Option<String>,
    pub cwd: Option<String>,
    pub title: Option<String>,
    pub input_tokens: u64,
    pub output_tokens: u64,
    /// True when the last message is a finished assistant response.
    pub turn_completed: bool,
    /// True when the last turn looks interrupted or left unfinished (for
    /// example a pending tool call or an `aborted` assistant message).
    pub turn_interrupted: bool,
}

#[derive(Debug, Clone, Default)]
struct SessionMeta {
    session_id: Option<String>,
    cwd: Option<String>,
    model: Option<String>,
    title: Option<String>,
}

struct CachedSession {
    offset: u64,
    partial: Vec<u8>,
    messages: Vec<ChatMessage>,
    meta: SessionMeta,
    last_revision: String,
    exists: bool,
    input_tokens: u64,
    output_tokens: u64,
}

impl Default for CachedSession {
    fn default() -> Self {
        Self {
            offset: 0,
            partial: Vec::new(),
            messages: Vec::new(),
            meta: SessionMeta::default(),
            last_revision: "0".into(),
            exists: false,
            input_tokens: 0,
            output_tokens: 0,
        }
    }
}

pub struct SessionCache {
    files: Mutex<HashMap<PathBuf, CachedSession>>,
}

impl SessionCache {
    pub fn new() -> Self {
        Self {
            files: Mutex::new(HashMap::new()),
        }
    }

    pub fn refresh(&self, path: &Path) -> SessionSummary {
        let mut files = self.files.lock().unwrap_or_else(|e| e.into_inner());
        let entry = files.entry(path.to_path_buf()).or_default();
        refresh_entry(path, entry);
        summarize(path, entry)
    }

    pub fn messages(&self, path: &Path) -> (SessionSummary, Vec<ChatMessage>) {
        self.messages_since(path, 0)
    }

    /// Refresh the cached session and return only messages at `offset` or later.
    /// The summary's `message_count` is always the total number of messages.
    pub fn messages_since(&self, path: &Path, offset: usize) -> (SessionSummary, Vec<ChatMessage>) {
        let mut files = self.files.lock().unwrap_or_else(|e| e.into_inner());
        let entry = files.entry(path.to_path_buf()).or_default();
        refresh_entry(path, entry);
        let messages = if offset < entry.messages.len() {
            entry.messages[offset..].to_vec()
        } else {
            Vec::new()
        };
        let summary = summarize(path, entry);
        (summary, messages)
    }
}

fn summarize(path: &Path, entry: &CachedSession) -> SessionSummary {
    let mut preview = String::new();
    let mut last_activity = None;
    let mut last_activity_ms = None;
    for msg in entry.messages.iter().rev() {
        if last_activity.is_none() {
            last_activity = msg.timestamp.clone();
            last_activity_ms = msg.timestamp_ms;
        }
        if preview.is_empty() && !msg.text.trim().is_empty() && msg.role != "system" {
            preview = compact_preview(&msg.text, 140);
        }
        if !preview.is_empty() && last_activity.is_some() {
            break;
        }
    }
    if last_activity.is_none() && last_activity_ms.is_none() {
        if let Ok(meta) = std::fs::metadata(path) {
            if let Ok(modified) = meta.modified() {
                if let Ok(dur) = modified.duration_since(UNIX_EPOCH) {
                    last_activity_ms = Some(dur.as_millis() as u64);
                }
            }
        }
    }
    let (turn_completed, turn_interrupted) = match entry.messages.last() {
        Some(msg) if msg.role == "assistant" => match msg.stop_reason.as_deref() {
            Some("stop") => (true, false),
            Some("aborted") | Some("toolUse") => (false, true),
            _ => (false, false),
        },
        Some(msg) if msg.role == "user" || msg.role == "tool" => (false, true),
        _ => (false, false),
    };
    SessionSummary {
        exists: entry.exists,
        revision: entry.last_revision.clone(),
        message_count: entry.messages.len(),
        preview,
        last_activity,
        last_activity_ms,
        model: entry.meta.model.clone(),
        session_id: entry.meta.session_id.clone(),
        cwd: entry.meta.cwd.clone(),
        title: entry.meta.title.clone(),
        input_tokens: entry.input_tokens,
        output_tokens: entry.output_tokens,
        turn_completed,
        turn_interrupted,
    }
}

fn compact_preview(text: &str, max_chars: usize) -> String {
    let single = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if single.chars().count() <= max_chars {
        single
    } else {
        let mut out: String = single.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn refresh_entry(path: &Path, entry: &mut CachedSession) {
    let metadata = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(_) => {
            // File may not have been created yet (Pi reports the planned path
            // on session_start). Keep previously parsed content if any.
            entry.exists = false;
            entry.last_revision = format!("missing:{}", entry.messages.len());
            return;
        }
    };
    entry.exists = true;
    let file_len = metadata.len();
    if file_len < entry.offset {
        // Truncated or replaced; parse from scratch.
        entry.offset = 0;
        entry.partial.clear();
        entry.messages.clear();
        entry.meta = SessionMeta::default();
        entry.input_tokens = 0;
        entry.output_tokens = 0;
    }
    if file_len > entry.offset {
        let mut file = match File::open(path) {
            Ok(f) => f,
            Err(_) => return,
        };
        if file.seek(SeekFrom::Start(entry.offset)).is_err() {
            return;
        }
        let mut chunk = Vec::new();
        if file.read_to_end(&mut chunk).is_err() {
            return;
        }
        entry.offset += chunk.len() as u64;
        entry.partial.extend_from_slice(&chunk);
        let mut consumed = 0usize;
        while let Some(rel_pos) = entry.partial[consumed..].iter().position(|&b| b == b'\n') {
            let end = consumed + rel_pos;
            let mut line = &entry.partial[consumed..end];
            if line.last() == Some(&b'\r') {
                line = &line[..line.len() - 1];
            }
            if !line.is_empty() {
                if let Ok(value) = serde_json::from_slice::<Value>(line) {
                    ingest_line(&value, entry);
                }
            }
            consumed = end + 1;
        }
        if consumed > 0 {
            entry.partial.drain(..consumed);
        }
        // Guard against a pathological unterminated line.
        if entry.partial.len() > 16 * 1024 * 1024 {
            entry.partial.clear();
        }
    }
    entry.last_revision = format!("{}:{}", entry.offset, entry.messages.len());
}

fn ingest_line(value: &Value, entry: &mut CachedSession) {
    let entry_type = value.get("type").and_then(Value::as_str).unwrap_or("");
    match entry_type {
        "session" => {
            entry.meta.session_id = value
                .get("id")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            entry.meta.cwd = value
                .get("cwd")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
        }
        "session_info" => {
            if let Some(name) = value
                .get("name")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                entry.meta.title = Some(name.to_string());
            }
        }
        "model_change" => {
            let provider = value.get("provider").and_then(Value::as_str);
            let model = value.get("modelId").and_then(Value::as_str);
            entry.meta.model = format_model(provider, model);
        }
        "message" => {
            let Some(msg) = value.get("message") else {
                return;
            };
            let role = msg
                .get("role")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            let line_ts = value
                .get("timestamp")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            let msg_ts_ms = msg.get("timestamp").and_then(Value::as_u64);
            let id = value
                .get("id")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| format!("msg-{}", entry.messages.len()));

            match role {
                "system" => {}
                "user" => {
                    let text = extract_content_text(msg.get("content"));
                    let text = if text.trim().is_empty() {
                        // Some user messages may only carry non-text blocks.
                        extract_non_text_summary(msg.get("content"))
                    } else {
                        text
                    };
                    entry.messages.push(ChatMessage {
                        id,
                        role: "user".into(),
                        timestamp: line_ts,
                        timestamp_ms: msg_ts_ms,
                        text,
                        thinking: None,
                        tool_calls: Vec::new(),
                        images: extract_images(msg.get("content")),
                        tool_call_id: None,
                        tool_name: None,
                        is_error: false,
                        model: None,
                        usage: None,
                        stop_reason: None,
                        error_message: None,
                    });
                }
                "assistant" => {
                    let (text, thinking, tool_calls) = extract_assistant_content(msg.get("content"));
                    let provider = msg.get("provider").and_then(Value::as_str);
                    let model = msg.get("model").and_then(Value::as_str);
                    let model = format_model(provider, model).or_else(|| entry.meta.model.clone());
                    if let Some(m) = model.clone() {
                        entry.meta.model = Some(m);
                    }
                    let usage = format_usage(msg.get("usage"));
                    if let Some(raw_usage) = msg.get("usage").and_then(Value::as_object) {
                        entry.input_tokens = entry.input_tokens.saturating_add(
                            raw_usage
                                .get("input")
                                .or_else(|| raw_usage.get("inputTokens"))
                                .and_then(Value::as_u64)
                                .unwrap_or(0),
                        );
                        entry.output_tokens = entry.output_tokens.saturating_add(
                            raw_usage
                                .get("output")
                                .or_else(|| raw_usage.get("outputTokens"))
                                .and_then(Value::as_u64)
                                .unwrap_or(0),
                        );
                    }
                    let stop_reason = msg
                        .get("stopReason")
                        .and_then(Value::as_str)
                        .map(ToOwned::to_owned);
                    let error_message = msg
                        .get("errorMessage")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToOwned::to_owned);
                    if text.trim().is_empty()
                        && thinking.as_deref().unwrap_or("").trim().is_empty()
                        && tool_calls.is_empty()
                        && stop_reason.as_deref() == Some("aborted")
                    {
                        // Still show aborted/no-content assistant messages.
                    }
                    entry.messages.push(ChatMessage {
                        id,
                        role: "assistant".into(),
                        timestamp: line_ts,
                        timestamp_ms: msg_ts_ms,
                        text,
                        thinking,
                        tool_calls,
                        images: extract_images(msg.get("content")),
                        tool_call_id: None,
                        tool_name: None,
                        is_error: false,
                        model,
                        usage,
                        stop_reason,
                        error_message,
                    });
                }
                "toolResult" => {
                    let text = extract_content_text(msg.get("content"));
                    let text = if text.trim().is_empty() {
                        extract_non_text_summary(msg.get("content"))
                    } else {
                        text
                    };
                    entry.messages.push(ChatMessage {
                        id,
                        role: "tool".into(),
                        timestamp: line_ts,
                        timestamp_ms: msg_ts_ms,
                        text,
                        thinking: None,
                        tool_calls: Vec::new(),
                        images: extract_images(msg.get("content")),
                        tool_call_id: msg
                            .get("toolCallId")
                            .and_then(Value::as_str)
                            .map(ToOwned::to_owned),
                        tool_name: msg
                            .get("toolName")
                            .and_then(Value::as_str)
                            .map(ToOwned::to_owned),
                        is_error: msg
                            .get("isError")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                        model: None,
                        usage: None,
                        stop_reason: None,
                        error_message: None,
                    });
                }
                other => {
                    let text = extract_content_text(msg.get("content"));
                    if !text.trim().is_empty() {
                        entry.messages.push(ChatMessage {
                            id,
                            role: other.to_string(),
                            timestamp: line_ts,
                            timestamp_ms: msg_ts_ms,
                            text,
                            thinking: None,
                            tool_calls: Vec::new(),
                            images: extract_images(msg.get("content")),
                            tool_call_id: None,
                            tool_name: None,
                            is_error: false,
                            model: None,
                            usage: None,
                            stop_reason: None,
                            error_message: None,
                        });
                    }
                }
            }
        }
        "compaction" => {
            let text = value
                .get("summary")
                .and_then(Value::as_str)
                .unwrap_or("Conversation compacted")
                .to_string();
            entry.messages.push(ChatMessage {
                id: format!("compaction-{}", entry.messages.len()),
                role: "system".into(),
                timestamp: value
                    .get("timestamp")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned),
                timestamp_ms: None,
                text,
                thinking: None,
                tool_calls: Vec::new(),
                images: Vec::new(),
                tool_call_id: None,
                tool_name: None,
                is_error: false,
                model: None,
                usage: None,
                stop_reason: None,
                error_message: None,
            });
        }
        _ => {}
    }
}

fn format_model(provider: Option<&str>, model: Option<&str>) -> Option<String> {
    match (provider.filter(|s| !s.is_empty()), model.filter(|s| !s.is_empty())) {
        (Some(p), Some(m)) => Some(format!("{p}/{m}")),
        (None, Some(m)) => Some(m.to_string()),
        (Some(p), None) => Some(p.to_string()),
        _ => None,
    }
}

fn format_usage(usage: Option<&Value>) -> Option<String> {
    let usage = usage?;
    let input = usage.get("input").and_then(Value::as_u64);
    let output = usage.get("output").and_then(Value::as_u64);
    let total = usage.get("totalTokens").and_then(Value::as_u64);
    match (input, output, total) {
        (Some(i), Some(o), Some(t)) => Some(format!("↑{i} ↓{o} · {t} tok")),
        (Some(i), Some(o), None) => Some(format!("↑{i} ↓{o} tok")),
        (Some(t), None, None) | (None, None, Some(t)) => Some(format!("{t} tok")),
        _ => None,
    }
}

fn extract_content_text(content: Option<&Value>) -> String {
    let Some(content) = content else {
        return String::new();
    };
    if let Some(text) = content.as_str() {
        return text.to_string();
    }
    let Some(blocks) = content.as_array() else {
        return String::new();
    };
    let mut parts = Vec::new();
    for block in blocks {
        let block_type = block.get("type").and_then(Value::as_str).unwrap_or("");
        match block_type {
            "text" | "input_text" | "output_text" => {
                if let Some(text) = block.get("text").and_then(Value::as_str) {
                    parts.push(text.to_string());
                }
            }
            _ => {}
        }
    }
    parts.join("\n")
}

fn extract_non_text_summary(content: Option<&Value>) -> String {
    let Some(blocks) = content.and_then(Value::as_array) else {
        return String::new();
    };
    let mut parts = Vec::new();
    for block in blocks {
        let block_type = block.get("type").and_then(Value::as_str).unwrap_or("content");
        match block_type {
            "image" | "image_url" => parts.push("[image attachment]".to_string()),
            other => parts.push(format!("[{other} attachment]")),
        }
    }
    parts.join("\n")
}

fn extract_assistant_content(
    content: Option<&Value>,
) -> (String, Option<String>, Vec<ToolCallView>) {
    let Some(content) = content else {
        return (String::new(), None, Vec::new());
    };
    if let Some(text) = content.as_str() {
        return (text.to_string(), None, Vec::new());
    }
    let Some(blocks) = content.as_array() else {
        return (String::new(), None, Vec::new());
    };
    let mut texts = Vec::new();
    let mut thinkings = Vec::new();
    let mut tool_calls = Vec::new();
    for block in blocks {
        let block_type = block.get("type").and_then(Value::as_str).unwrap_or("");
        match block_type {
            "text" | "output_text" => {
                if let Some(text) = block.get("text").and_then(Value::as_str) {
                    if !text.is_empty() {
                        texts.push(text.to_string());
                    }
                }
            }
            "thinking" | "reasoning" => {
                if let Some(text) = block
                    .get("thinking")
                    .or_else(|| block.get("text"))
                    .and_then(Value::as_str)
                {
                    if !text.is_empty() {
                        thinkings.push(text.to_string());
                    }
                }
            }
            "toolCall" | "tool_call" | "tool_use" => {
                let id = block
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let name = block
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("tool")
                    .to_string();
                let arguments = match block.get("arguments").or_else(|| block.get("input")) {
                    Some(Value::String(s)) => s.clone(),
                    Some(v) => serde_json::to_string_pretty(v).unwrap_or_else(|_| v.to_string()),
                    None => String::new(),
                };
                tool_calls.push(ToolCallView {
                    id,
                    name,
                    arguments,
                });
            }
            _ => {}
        }
    }
    let thinking = if thinkings.is_empty() {
        None
    } else {
        Some(thinkings.join("\n\n"))
    };
    (texts.join("\n\n"), thinking, tool_calls)
}

/// Resolve a session path from Roost's reported session reference. Roost's Pi
/// integration always reports an absolute path, but fall back to a scan by id.
pub fn resolve_session_path(
    agent_dir: &Path,
    reported_path: Option<&str>,
    session_id: Option<&str>,
) -> Option<PathBuf> {
    if let Some(path) = reported_path.filter(|p| !p.is_empty()) {
        // Roost reports an absolute path supplied by the agent extension. Never
        // trust it directly: the canonical path must be a .jsonl file inside
        // this agent's own Pi state directory (symlinks are resolved first).
        if let (Ok(base), Ok(candidate)) = (
            std::fs::canonicalize(agent_dir),
            std::fs::canonicalize(path),
        ) {
            if candidate != base
                && candidate.starts_with(&base)
                && candidate.is_file()
                && candidate
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("jsonl"))
                    .unwrap_or(false)
            {
                return Some(candidate);
            }
        }
    }
    let id = session_id.filter(|s| {
        !s.is_empty()
            && s.len() <= 160
            && !s.chars().any(|c| c.is_control())
            && !s.contains('/')
            && !s.contains('\\')
            && !s.contains("..")
    })?;
    let sessions_dir = agent_dir.join("sessions");
    find_by_session_id(&sessions_dir, id)
}

fn find_by_session_id(dir: &Path, id: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_by_session_id(&path, id) {
                return Some(found);
            }
        } else if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            if name.ends_with(".jsonl") && name.contains(id) {
                let modified = entry
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .unwrap_or(UNIX_EPOCH);
                if best.as_ref().map(|(t, _)| modified > *t).unwrap_or(true) {
                    best = Some((modified, path));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}
