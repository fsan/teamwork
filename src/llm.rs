use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::config::Config;
use crate::state::ModelOptions;

struct HttpUrl {
    host: String,
    port: u16,
    path: String,
}

fn parse_http_url(raw: &str) -> Result<HttpUrl, String> {
    let trimmed = raw.trim();
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("LLM_BASE_URL contains invalid whitespace/control characters".to_string());
    }
    let rest = if let Some(rest) = trimmed.strip_prefix("http://") {
        rest
    } else if trimmed.starts_with("https://") {
        return Err(
            "LLM_BASE_URL must use plain http:// (point it at the internal model-relay, e.g. http://model-relay:18999/v1)"
                .to_string(),
        );
    } else {
        return Err("LLM_BASE_URL must start with http://".to_string());
    };
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if authority.is_empty() {
        return Err("LLM_BASE_URL has no host".to_string());
    }
    let (host, port) = if let Some(stripped) = authority.strip_prefix('[') {
        // Bracketed IPv6 literal: [::1]:8080
        let end = stripped
            .find(']')
            .ok_or_else(|| "invalid bracketed IPv6 host in LLM_BASE_URL".to_string())?;
        let host = stripped[..end].to_string();
        let rest = &stripped[end + 1..];
        let port = if let Some(port_raw) = rest.strip_prefix(':') {
            port_raw
                .parse::<u16>()
                .map_err(|_| "invalid port in LLM_BASE_URL".to_string())?
        } else if rest.is_empty() {
            80
        } else {
            return Err("invalid host in LLM_BASE_URL".to_string());
        };
        (host, port)
    } else if let Some((host, port_raw)) = authority.rsplit_once(':') {
        let port = port_raw
            .parse::<u16>()
            .map_err(|_| "invalid port in LLM_BASE_URL".to_string())?;
        (host.to_string(), port)
    } else {
        (authority.to_string(), 80)
    };
    if host.is_empty() {
        return Err("LLM_BASE_URL has no host".to_string());
    }
    Ok(HttpUrl {
        host,
        port,
        path: path.to_string(),
    })
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn decode_chunked(mut input: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    loop {
        let line_end = input
            .windows(2)
            .position(|w| w == b"\r\n")
            .ok_or_else(|| "truncated chunked response".to_string())?;
        let line = std::str::from_utf8(&input[..line_end])
            .map_err(|_| "invalid chunk size line".to_string())?;
        let size_text = line.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_text, 16)
            .map_err(|_| format!("invalid chunk size: {size_text}"))?;
        input = &input[line_end + 2..];
        if size == 0 {
            return Ok(out);
        }
        if input.len() < size + 2 {
            return Err("truncated chunked body".to_string());
        }
        out.extend_from_slice(&input[..size]);
        input = &input[size + 2..];
    }
}

fn value_to_text(v: &Value) -> Option<String> {
    if let Some(s) = v.as_str() {
        return Some(s.to_string());
    }
    if let Some(arr) = v.as_array() {
        let mut out = String::new();
        for item in arr {
            if let Some(s) = item.as_str() {
                out.push_str(s);
            } else if let Some(s) = item.get("text").and_then(Value::as_str) {
                out.push_str(s);
            }
        }
        if !out.is_empty() {
            return Some(out);
        }
    }
    None
}

/// Calls an OpenAI-compatible `/chat/completions` endpoint over plain HTTP.
/// Agents and this server talk to the internal `model-relay`, which forwards
/// to the actual upstream LLM (including TLS if needed).
fn relay_endpoint(cfg: &Config, base_url: &str) -> bool {
    let relay = cfg.model_relay_url.trim().trim_end_matches('/');
    !relay.is_empty() && base_url.trim_start().starts_with(relay)
}

pub async fn chat_completion(
    cfg: &Config,
    base_url: &str,
    api_key: &str,
    provider: &str,
    model: &str,
    options: &ModelOptions,
    system_prompt: &str,
    user_prompt: &str,
) -> Result<String, String> {
    let model = model.trim();
    if model.is_empty() {
        return Err("no LLM model configured (set a model in Settings or LLM_MODEL)".to_string());
    }
    let base = base_url.trim().trim_end_matches('/');
    let url = parse_http_url(&format!("{base}/chat/completions"))?;
    let mut payload = json!({
        "model": model,
        "messages": [
            {"role": "system", "content": system_prompt},
            {"role": "user", "content": user_prompt}
        ],
        "stream": false
    });
    if let Some(map) = payload.as_object_mut() {
        if let Some(params) = options.sampling_params.as_ref().and_then(Value::as_object) {
            for (key, value) in params {
                map.insert(key.clone(), value.clone());
            }
        }
        map.insert(
            "temperature".into(),
            Value::from(options.temperature.unwrap_or(0.2)),
        );
        if let Some(top_p) = options.top_p {
            map.insert("top_p".into(), Value::from(top_p));
        }
        if let Some(max_tokens) = options.max_tokens {
            map.insert("max_tokens".into(), Value::from(max_tokens));
        }
    }
    let body = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
    let host_header = if url.port == 80 {
        url.host.clone()
    } else {
        format!("{}:{}", url.host, url.port)
    };
    let api_key = api_key.trim().replace(['\r', '\n'], "");
    let mut request = format!(
        "POST {} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nAccept: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
        url.path,
        host_header,
        body.len()
    );
    if !api_key.is_empty() {
        request.push_str(&format!("Authorization: Bearer {api_key}\r\n"));
    }
    if relay_endpoint(cfg, base) {
        let token = crate::providers::ensure_relay_token(cfg);
        let token = token.replace(['\r', '\n'], "");
        if !token.is_empty() {
            request.push_str(&format!("X-Stormo-Relay-Token: {token}\r\n"));
        }
    }
    request.push_str("\r\n");

    let provider_hint = provider.trim();
    let timeout = Duration::from_secs(cfg.llm_plan_timeout_secs.max(5));
    let response_bytes = tokio::time::timeout(timeout, async {
        let mut stream = TcpStream::connect((url.host.as_str(), url.port))
            .await
            .map_err(|e| format!("cannot connect to LLM endpoint {base}: {e}"))?;
        stream
            .write_all(request.as_bytes())
            .await
            .map_err(|e| format!("failed to write LLM request: {e}"))?;
        stream
            .write_all(&body)
            .await
            .map_err(|e| format!("failed to write LLM request body: {e}"))?;
        stream
            .flush()
            .await
            .map_err(|e| format!("failed to flush LLM request: {e}"))?;
        let mut buf = Vec::new();
        stream
            .read_to_end(&mut buf)
            .await
            .map_err(|e| format!("failed to read LLM response: {e}"))?;
        Ok::<Vec<u8>, String>(buf)
    })
    .await
    .map_err(|_| {
        format!(
            "LLM request timed out after {}s",
            cfg.llm_plan_timeout_secs.max(5)
        )
    })??;

    let header_end = find_header_end(&response_bytes)
        .ok_or_else(|| "LLM endpoint returned an incomplete HTTP response".to_string())?;
    let head = String::from_utf8_lossy(&response_bytes[..header_end]);
    let mut lines = head.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| format!("invalid HTTP status from LLM endpoint: {status_line}"))?;
    let mut chunked = false;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("transfer-encoding")
                && value.to_ascii_lowercase().contains("chunked")
            {
                chunked = true;
            }
        }
    }
    let raw_body = &response_bytes[header_end + 4..];
    let body_bytes = if chunked {
        decode_chunked(raw_body)?
    } else {
        raw_body.to_vec()
    };
    let text = String::from_utf8_lossy(&body_bytes);
    let parsed: Value = serde_json::from_str(&text).unwrap_or_else(|_| json!({ "raw": text }));
    if !(200..300).contains(&status) {
        let detail = parsed
            .pointer("/error/message")
            .and_then(value_to_text)
            .or_else(|| parsed.get("error").and_then(value_to_text))
            .or_else(|| parsed.get("raw").and_then(value_to_text))
            .unwrap_or_else(|| body_bytes.iter().take(300).map(|b| *b as char).collect());
        return Err(format!(
            "LLM endpoint returned HTTP {status}{}: {detail}",
            if provider_hint.is_empty() {
                String::new()
            } else {
                format!(" (provider {provider_hint})")
            }
        ));
    }
    if let Some(err) = parsed.get("error") {
        let detail = err
            .get("message")
            .and_then(value_to_text)
            .or_else(|| value_to_text(err))
            .unwrap_or_else(|| err.to_string());
        return Err(format!("LLM error: {detail}"));
    }
    let content = parsed
        .pointer("/choices/0/message/content")
        .and_then(value_to_text)
        .or_else(|| parsed.pointer("/choices/0/text").and_then(value_to_text))
        .or_else(|| parsed.pointer("/message/content").and_then(value_to_text))
        .unwrap_or_default();
    if content.trim().is_empty() {
        return Err("LLM returned an empty response".to_string());
    }
    Ok(content)
}
