use std::collections::{BTreeMap, HashSet};
use std::net::IpAddr;
use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::config::Config;
use crate::state::{unix_ms, ModelOptions, ProviderModel, ProviderTemplate, Store};

fn is_env_key(key: &str) -> bool {
    let mut chars = key.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Provider `env` maps are copied into the agent environment, so only allow
/// credential/configuration style variables and block execution-injection
/// variables such as PATH, LD_PRELOAD, NODE_OPTIONS, PYTHONPATH, proxies, etc.
pub fn provider_env_allowed(key: &str) -> bool {
    let raw = key.trim();
    if raw.is_empty() || !is_env_key(raw) {
        return false;
    }
    let upper = raw.to_ascii_uppercase();
    const BLOCKED_EXACT: &[&str] = &[
        "PATH", "HOME", "SHELL", "ENV", "IFS", "PS4", "TMP", "TEMP", "TMPDIR",
        "USER", "LOGNAME", "PWD", "OLDPWD", "CDPATH", "GLOBIGNORE", "SHELLOPTS",
        "BASHOPTS", "PROMPT_COMMAND", "BASH_ENV", "PERL5OPT", "PERL5LIB",
        "RUBYOPT", "RUBYLIB", "NODE_OPTIONS", "NODE_PATH", "NODE_EXTRA_CA_CERTS",
        "NPM_CONFIG_PREFIX", "SSL_CERT_FILE", "SSL_CERT_DIR", "CURL_CA_BUNDLE",
        "REQUESTS_CA_BUNDLE", "GIT_SSH_COMMAND", "GIT_EXEC_PATH", "SSH_ASKPASS",
        "SSH_AUTH_SOCK", "EDITOR", "VISUAL", "PAGER", "LESSOPEN", "LESSCLOSE",
        "LOCPATH", "NLSPATH", "HOSTALIASES", "RESOLV_CONF", "GLIBC_TUNABLES",
        "OPENSSL_CONF", "OPENSSL_ENGINES", "JAVA_TOOL_OPTIONS", "_JAVA_OPTIONS",
        "JDK_JAVA_OPTIONS", "CLASSPATH", "CC", "CXX", "CFLAGS", "LDFLAGS",
        "MAKEFLAGS", "PKG_CONFIG_PATH", "RUSTFLAGS", "GOPATH", "GOENV",
        "GOMODCACHE", "GOROOT", "HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY",
        "NO_PROXY", "http_proxy", "https_proxy", "all_proxy", "no_proxy",
        "AWS_CONFIG_FILE", "AWS_SHARED_CREDENTIALS_FILE",
        "AWS_EC2_METADATA_SERVICE_ENDPOINT", "AWS_ENDPOINT_URL", "AWS_CA_BUNDLE",
        "AWS_WEB_IDENTITY_TOKEN_FILE",
    ];
    if BLOCKED_EXACT.contains(&raw) || BLOCKED_EXACT.contains(&upper.as_str()) {
        return false;
    }
    const BLOCKED_PREFIXES: &[&str] = &[
        "LD_", "DYLD_", "PYTHON", "PERL", "RUBY", "NODE_", "NPM_", "YARN_",
        "BUN_", "DENO_", "BASH_", "XDG_", "PI_", "STORMO_", "ROOST_", "SSL_",
        "GIT_", "SSH_", "OPENSSL_", "MALLOC_", "GCONV_", "TERM", "PROMPT_",
        "LESS", "JAVA_", "JDK_", "GO", "RUST", "CARGO_", "ELECTRON_", "CHROME_",
        "TZ", "HIST", "BROWSER",
    ];
    if BLOCKED_PREFIXES.iter().any(|p| upper.starts_with(p)) {
        return false;
    }
    if upper.starts_with("AWS_") {
        return matches!(
            upper.as_str(),
            "AWS_REGION"
                | "AWS_DEFAULT_REGION"
                | "AWS_ACCESS_KEY_ID"
                | "AWS_SECRET_ACCESS_KEY"
                | "AWS_SESSION_TOKEN"
                | "AWS_BEARER_TOKEN_BEDROCK"
                | "AWS_PROFILE"
                | "AWS_ROLE_ARN"
                | "AWS_ROLE_SESSION_NAME"
        );
    }
    const ALLOWED_SUFFIXES: &[&str] = &[
        "_API_KEY", "_KEY", "_TOKEN", "_SECRET", "_REGION", "_ENDPOINT",
        "_BASE_URL", "_ORG", "_ORGANIZATION", "_PROJECT", "_DEPLOYMENT",
        "_API_VERSION", "_VERSION", "_MODEL", "_PROFILE", "_ACCOUNT",
        "_TENANT", "_TENANT_ID", "_CLIENT_ID", "_CLIENT_SECRET", "_LOCATION",
        "_RESOURCE", "_HOST", "_PORT", "_URL", "_ID",
    ];
    ALLOWED_SUFFIXES.iter().any(|suffix| upper.ends_with(suffix))
}

fn sanitize_provider_env(input: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    input
        .iter()
        .filter_map(|(k, v)| {
            let key = k.trim();
            let val = v.trim();
            if provider_env_allowed(key)
                && val.len() <= 8192
                && !val.chars().any(|c| c.is_control())
            {
                Some((key.to_string(), val.to_string()))
            } else {
                None
            }
        })
        .collect()
}

fn ip_is_private_or_reserved(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_multicast()
                || v4.is_broadcast()
                || o[0] == 0
                || (o[0] == 100 && (64..=127).contains(&o[1]))
                || (o[0] == 198 && (o[1] == 18 || o[1] == 19))
                || o[0] >= 224
        }
        IpAddr::V6(v6) => {
            let seg = v6.segments();
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg[0] & 0xfe00) == 0xfc00
                || (seg[0] & 0xffc0) == 0xfe80
                || v6.to_ipv4_mapped().map(|v4| ip_is_private_or_reserved(IpAddr::V4(v4))).unwrap_or(false)
        }
    }
}

fn parse_http_authority(raw: &str) -> Option<(String, u16, String)> {
    let value = raw.trim();
    let (scheme, rest) = value.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let default_port = if scheme == "https" { 443 } else { 80 };
    let (host_raw, port) = if let Some(stripped) = authority.strip_prefix('[') {
        let end = stripped.find(']')?;
        let host = &stripped[..end];
        let tail = &stripped[end + 1..];
        let port = if tail.is_empty() {
            default_port
        } else if let Some(p) = tail.strip_prefix(':') {
            p.parse::<u16>().ok()?
        } else {
            return None;
        };
        (host.to_string(), port)
    } else if let Some((host, p)) = authority.rsplit_once(':') {
        if host.contains(':') {
            (authority.to_string(), default_port)
        } else {
            (host.to_string(), p.parse::<u16>().ok()?)
        }
    } else {
        (authority.to_string(), default_port)
    };
    let host = host_raw.trim().to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    let path = rest[authority.len()..].to_string();
    Some((host, port, path))
}

/// Validate a provider base URL both syntactically and against internal / SSRF
/// targets. This is used when templates are edited, and again before routes or
/// model endpoints are written for runtime use.
pub fn validate_provider_base_url(raw: &str) -> Result<(), String> {
    let value = raw.trim();
    if value.len() > 2048 {
        return Err("provider base URL is too long".into());
    }
    if value.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("provider base URL contains invalid whitespace/control characters".into());
    }
    let (host, port, _) = parse_http_authority(value)
        .ok_or_else(|| "provider base URL must be a valid http:// or https:// URL without credentials".to_string())?;
    if host == "localhost"
        || host.ends_with(".localhost")
        || host == "metadata.google.internal"
        || host == "instance-data"
        || host == "app"
        || host == "roost"
        || host == "model-relay"
        || host == "egress-proxy"
        || host == "docker-host"
        || host == "host.docker.internal"
    {
        if matches!(host.as_str(), "host.docker.internal" | "docker-host") && port == 11434 {
            return Ok(());
        }
        if host == "172.17.0.1" && port == 11434 {
            return Ok(());
        }
        return Err("provider base URL points to a local or internal host".into());
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        if host == "172.17.0.1" && port == 11434 {
            return Ok(());
        }
        if ip_is_private_or_reserved(ip) {
            return Err("provider base URL points to a private, loopback, or reserved address".into());
        }
    }
    Ok(())
}

fn normalized_base_url(raw: &str) -> Option<String> {
    let value = raw.trim().trim_end_matches('/');
    if value.is_empty() || validate_provider_base_url(value).is_err() {
        None
    } else {
        Some(value.to_string())
    }
}

fn extract_host_port(raw_url: &str) -> Option<String> {
    let (host, port, _) = parse_http_authority(raw_url)?;
    if host.contains(':') {
        Some(format!("[{host}]:{port}"))
    } else {
        Some(format!("{host}:{port}"))
    }
}

/// Generate (or read) the shared token used between the app, model relay, and
/// Pi's relay provider headers.
pub fn ensure_relay_token(cfg: &Config) -> String {
    if let Ok(token) = std::env::var("RELAY_AUTH_TOKEN") {
        let token = token.trim();
        if !token.is_empty() {
            return token.to_string();
        }
    }
    if let Ok(token) = std::fs::read_to_string(&cfg.relay_token_file) {
        let token = token.trim();
        if !token.is_empty() {
            return token.to_string();
        }
    }
    let token = uuid::Uuid::new_v4().simple().to_string();
    if let Some(parent) = cfg.relay_token_file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = cfg.relay_token_file.with_extension("token.tmp");
    if std::fs::write(&tmp, &token).is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        let _ = std::fs::rename(&tmp, &cfg.relay_token_file);
    }
    token
}

fn ollama_upstream_base(cfg: &Config) -> String {
    let base = cfg.llm_upstream_url.trim().trim_end_matches('/');
    if base.ends_with("/v1") {
        base.to_string()
    } else {
        format!("{base}/v1")
    }
}

fn default_ollama_options(cfg: &Config) -> ModelOptions {
    let mut compat = Map::new();
    if cfg.llm_compat_no_developer_role {
        compat.insert("supportsDeveloperRole".into(), Value::Bool(false));
    }
    if cfg.llm_compat_no_reasoning_effort {
        compat.insert("supportsReasoningEffort".into(), Value::Bool(false));
    }
    ModelOptions {
        context_window: Some(cfg.llm_context_window),
        supports_images: Some(cfg.llm_supports_images),
        compat: if compat.is_empty() {
            None
        } else {
            Some(Value::Object(compat))
        },
        ..Default::default()
    }
    .normalized()
}

fn default_ollama_template(cfg: &Config) -> ProviderTemplate {
    let mut models = Vec::new();
    let model_id = cfg.default_model.trim();
    let options = default_ollama_options(cfg);
    let template_compat = options.compat.clone();
    if !model_id.is_empty() {
        models.push(ProviderModel {
            id: model_id.to_string(),
            name: Some(format!("{} ({})", cfg.default_provider, model_id)),
            options,
        });
    }
    let now = unix_ms();
    ProviderTemplate {
        id: "ollama".into(),
        name: "Ollama".into(),
        provider: "ollama".into(),
        api: Some(cfg.llm_api.clone()),
        base_url: Some(ollama_upstream_base(cfg)),
        api_key: Some(cfg.llm_api_key.clone()),
        auth_header: None,
        headers: BTreeMap::new(),
        env: BTreeMap::new(),
        compat: template_compat,
        via_relay: Some(true),
        models,
        created_at: now,
        updated_at: now,
    }
}

fn provider_model(id: &str, name: &str, options: ModelOptions) -> ProviderModel {
    ProviderModel {
        id: id.to_string(),
        name: Some(name.to_string()),
        options: options.normalized(),
    }
}

fn default_openai_template() -> ProviderTemplate {
    let now = unix_ms();
    let headers = BTreeMap::new();
    let models = vec![
        provider_model(
            "gpt-4.1",
            "GPT-4.1",
            ModelOptions {
                context_window: Some(1_047_576),
                max_tokens: Some(32_768),
                reasoning: Some(false),
                supports_images: Some(true),
                ..Default::default()
            },
        ),
        provider_model(
            "gpt-4.1-mini",
            "GPT-4.1 mini",
            ModelOptions {
                context_window: Some(1_047_576),
                max_tokens: Some(32_768),
                reasoning: Some(false),
                supports_images: Some(true),
                ..Default::default()
            },
        ),
        provider_model(
            "gpt-4o",
            "GPT-4o",
            ModelOptions {
                context_window: Some(128_000),
                max_tokens: Some(16_384),
                reasoning: Some(false),
                supports_images: Some(true),
                ..Default::default()
            },
        ),
        provider_model(
            "gpt-4o-mini",
            "GPT-4o mini",
            ModelOptions {
                context_window: Some(128_000),
                max_tokens: Some(16_384),
                reasoning: Some(false),
                supports_images: Some(true),
                ..Default::default()
            },
        ),
    ];
    ProviderTemplate {
        id: "openai".into(),
        name: "OpenAI".into(),
        provider: "openai".into(),
        api: Some("openai-responses".into()),
        base_url: Some("https://api.openai.com/v1".into()),
        api_key: None,
        auth_header: None,
        headers,
        env: BTreeMap::new(),
        compat: None,
        via_relay: Some(true),
        models,
        created_at: now,
        updated_at: now,
    }
}

fn default_bedrock_template() -> ProviderTemplate {
    let now = unix_ms();
    let mut env = BTreeMap::new();
    env.insert("AWS_REGION".into(), "us-east-1".into());
    let models = vec![
        provider_model(
            "anthropic.claude-3-5-sonnet-20241022-v2:0",
            "Claude 3.5 Sonnet v2",
            ModelOptions {
                context_window: Some(200_000),
                max_tokens: Some(8_192),
                reasoning: Some(false),
                supports_images: Some(true),
                ..Default::default()
            },
        ),
        provider_model(
            "anthropic.claude-3-7-sonnet-20250219-v1:0",
            "Claude 3.7 Sonnet",
            ModelOptions {
                context_window: Some(200_000),
                max_tokens: Some(64_000),
                reasoning: Some(true),
                supports_images: Some(true),
                ..Default::default()
            },
        ),
        provider_model(
            "amazon.nova-pro-v1:0",
            "Nova Pro",
            ModelOptions {
                context_window: Some(300_000),
                max_tokens: Some(10_000),
                reasoning: Some(false),
                supports_images: Some(true),
                ..Default::default()
            },
        ),
        provider_model(
            "amazon.nova-lite-v1:0",
            "Nova Lite",
            ModelOptions {
                context_window: Some(300_000),
                max_tokens: Some(10_000),
                reasoning: Some(false),
                supports_images: Some(true),
                ..Default::default()
            },
        ),
    ];
    ProviderTemplate {
        id: "bedrock".into(),
        name: "Amazon Bedrock".into(),
        provider: "amazon-bedrock".into(),
        api: Some("bedrock-converse-stream".into()),
        base_url: None,
        api_key: None,
        auth_header: None,
        headers: BTreeMap::new(),
        env,
        compat: None,
        via_relay: Some(false),
        models,
        created_at: now,
        updated_at: now,
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ProviderCatalogDefaults {
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub model_options: ModelOptions,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ProviderCatalogFile {
    #[serde(default)]
    pub defaults: ProviderCatalogDefaults,
    #[serde(default)]
    pub providers: Vec<ProviderTemplate>,
}

/// Expand `${NAME}` and `${NAME:-fallback}` placeholders from the process
/// environment. Bare `$NAME` references are intentionally left untouched so
/// provider credentials such as `$OPENAI_API_KEY` can still be resolved by Pi
/// or the planner at request time.
fn expand_env_vars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find('}') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let expr = &after[..end];
        let (name, default) = if let Some((n, d)) = expr.split_once(":-") {
            (n.trim(), Some(d.to_string()))
        } else if let Some((n, d)) = expr.split_once('-') {
            (n.trim(), Some(d.to_string()))
        } else {
            (expr.trim(), None)
        };
        let value = if name.is_empty() {
            String::new()
        } else {
            match std::env::var(name) {
                Ok(v) if !v.is_empty() || default.is_none() => v,
                _ => default.unwrap_or_default(),
            }
        };
        out.push_str(&value);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

fn expand_env_in_value(value: &mut Value) {
    match value {
        Value::String(text) => {
            if text.contains("${") {
                *text = expand_env_vars(text);
            }
        }
        Value::Array(items) => {
            for item in items {
                expand_env_in_value(item);
            }
        }
        Value::Object(map) => {
            for (_, item) in map.iter_mut() {
                expand_env_in_value(item);
            }
        }
        _ => {}
    }
}

fn load_provider_catalog(path: &std::path::Path) -> Option<ProviderCatalogFile> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut value: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(err) => {
            tracing::warn!(path = %path.display(), error = %err, "ignoring invalid provider catalogue");
            return None;
        }
    };
    expand_env_in_value(&mut value);
    match serde_json::from_value::<ProviderCatalogFile>(value) {
        Ok(catalog) => Some(catalog),
        Err(err) => {
            tracing::warn!(path = %path.display(), error = %err, "ignoring invalid provider catalogue");
            None
        }
    }
}

fn apply_ollama_env_defaults(cfg: &Config, template: &ProviderTemplate) -> ProviderTemplate {
    let mut out = template.clone();
    if template_provider_id(&out) != "ollama" && !out.id.eq_ignore_ascii_case("ollama") {
        return out;
    }
    if out.base_url.as_deref().map(str::trim).filter(|s| !s.is_empty()).is_none() {
        out.base_url = Some(ollama_upstream_base(cfg));
    }
    if out.api.as_deref().map(str::trim).filter(|s| !s.is_empty()).is_none() {
        out.api = Some(cfg.llm_api.clone());
    }
    if out.api_key.as_deref().map(str::trim).filter(|s| !s.is_empty()).is_none() {
        out.api_key = Some(cfg.llm_api_key.clone());
    }
    let env_defaults = default_ollama_options(cfg);
    if out.compat.is_none() {
        out.compat = env_defaults.compat.clone();
    }
    if out.models.is_empty() && !cfg.default_model.trim().is_empty() {
        out.models.push(ProviderModel {
            id: cfg.default_model.trim().to_string(),
            name: Some(format!("{} ({})", out.name, cfg.default_model.trim())),
            options: ModelOptions::default(),
        });
    }
    for model in &mut out.models {
        model.options = model.options.clone().normalized().merge_over(&env_defaults);
    }
    out
}


/// Re-validate provider templates loaded from persisted state (which may
/// predate stricter validation or have been edited externally).
pub fn sanitize_store_providers(store: &mut Store) {
    for template in &mut store.providers {
        template.env.retain(|key, value| {
            provider_env_allowed(key)
                && value.len() <= 8192
                && !value.chars().any(|c| c.is_control())
        });
        template.headers.retain(|key, value| {
            !key.is_empty()
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                && !value.chars().any(|c| c.is_control())
        });
        if let Some(url) = template.base_url.as_deref() {
            if validate_provider_base_url(url).is_err() {
                template.base_url = None;
            }
        }
    }
}

/// Merge the optional declarative provider/model catalogue file that ships
/// with the deployment into app state. Providers and models that already exist
/// in `Store` (for example ones edited through the UI) are preserved; missing
/// providers/models are added. Catalogue defaults populate `Config` fallbacks
/// and are overridden by saved Settings overrides.
///
/// Returns true when the file supplied at least one provider template, so the
/// caller can skip seeding the built-in templates.
pub fn apply_provider_catalog(cfg: &mut Config, store: &mut Store) -> bool {
    let Some(catalog) = load_provider_catalog(&cfg.providers_config_file) else {
        return false;
    };
    if let Some(provider) = catalog
        .defaults
        .provider
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        cfg.catalog_default_provider = Some(provider.chars().take(120).collect());
    }
    if let Some(model) = catalog
        .defaults
        .model
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        cfg.catalog_default_model = Some(model.chars().take(160).collect());
    }
    let options = catalog.defaults.model_options.clone().normalized();
    if !options.is_empty() {
        cfg.catalog_default_model_options = options;
    }
    if catalog.providers.is_empty() {
        return false;
    }
    for raw in catalog.providers {
        let template = normalize_provider_template(raw)
            .unwrap_or_else(|_| ProviderTemplate::default());
        if template.id.is_empty() {
            continue;
        }
        let template = apply_ollama_env_defaults(cfg, &template);
        if let Some(existing) = store
            .providers
            .iter_mut()
            .find(|p| p.id.eq_ignore_ascii_case(&template.id))
        {
            if existing.name.trim().is_empty() {
                existing.name = template.name.clone();
            }
            if existing.provider.trim().is_empty() {
                existing.provider = template.provider.clone();
            }
            if existing.api.is_none() {
                existing.api = template.api.clone();
            }
            if existing.base_url.is_none() {
                existing.base_url = template.base_url.clone();
            }
            if existing.api_key.is_none() {
                existing.api_key = template.api_key.clone();
            }
            if existing.auth_header.is_none() {
                existing.auth_header = template.auth_header;
            }
            for (k, v) in &template.headers {
                existing.headers.entry(k.clone()).or_insert_with(|| v.clone());
            }
            for (k, v) in &template.env {
                existing.env.entry(k.clone()).or_insert_with(|| v.clone());
            }
            if existing.compat.is_none() {
                existing.compat = template.compat.clone();
            }
            if existing.via_relay.is_none() {
                existing.via_relay = template.via_relay;
            }
            for model in template.models {
                let duplicate = existing.models.iter().any(|m| {
                    m.id.eq_ignore_ascii_case(&model.id)
                        && m.name.as_deref().unwrap_or("").trim().eq_ignore_ascii_case(
                            model.name.as_deref().unwrap_or("").trim(),
                        )
                });
                if !duplicate {
                    existing.models.push(model);
                }
            }
            existing.updated_at = unix_ms();
        } else {
            store.providers.push(template);
        }
    }
    store.providers_initialized = true;
    true
}

/// Seed the built-in Ollama, OpenAI and Amazon Bedrock provider templates on
/// first run. Existing user templates are left untouched.
pub fn seed_default_providers(store: &mut Store, cfg: &Config) {
    if store.providers_initialized {
        return;
    }
    let mut defaults = vec![
        default_ollama_template(cfg),
        default_openai_template(),
        default_bedrock_template(),
    ];
    let default_provider = sanitize_provider_id(&cfg.default_provider);
    let default_model = cfg.default_model.trim();
    if !default_provider.is_empty() && !default_model.is_empty() {
        let env_options = ModelOptions {
            context_window: Some(cfg.llm_context_window),
            supports_images: Some(cfg.llm_supports_images),
            ..Default::default()
        }
        .normalized();
        for template in &mut defaults {
            if !template.id.eq_ignore_ascii_case(&default_provider)
                && !template.provider.eq_ignore_ascii_case(&default_provider)
            {
                continue;
            }
            if !template
                .models
                .iter()
                .any(|m| m.id.eq_ignore_ascii_case(default_model))
            {
                template.models.push(ProviderModel {
                    id: default_model.to_string(),
                    name: Some(format!("{} ({})", template.name, default_model)),
                    options: env_options.clone(),
                });
            }
        }
    }
    for template in defaults {
        let exists = store.providers.iter().any(|p| {
            p.id.eq_ignore_ascii_case(&template.id)
                || (!p.provider.is_empty()
                    && p.provider.eq_ignore_ascii_case(&template.provider))
        });
        if !exists {
            store.providers.push(template);
        }
    }
    store.providers_initialized = true;
}

pub fn sanitize_provider_id(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.trim().chars() {
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').chars().take(80).collect()
}

pub fn template_provider_id(template: &ProviderTemplate) -> String {
    if !template.provider.trim().is_empty() {
        sanitize_provider_id(&template.provider)
    } else {
        sanitize_provider_id(&template.id)
    }
}

pub fn is_bedrock_template(template: &ProviderTemplate) -> bool {
    template.provider.eq_ignore_ascii_case("amazon-bedrock")
        || template
            .api
            .as_deref()
            .map(|api| api.eq_ignore_ascii_case("bedrock-converse-stream"))
            .unwrap_or(false)
}

pub fn template_uses_relay(template: &ProviderTemplate) -> bool {
    if is_bedrock_template(template) {
        return false;
    }
    if template.via_relay == Some(false) {
        return false;
    }
    template
        .base_url
        .as_deref()
        .map(|url| !url.trim().is_empty())
        .unwrap_or(false)
}

pub fn find_template<'a>(store: &'a Store, key: &str) -> Option<&'a ProviderTemplate> {
    let needle = key.trim();
    if needle.is_empty() {
        return None;
    }
    store
        .providers
        .iter()
        .find(|p| p.id.eq_ignore_ascii_case(needle))
        .or_else(|| {
            store
                .providers
                .iter()
                .find(|p| p.provider.eq_ignore_ascii_case(needle))
        })
        .or_else(|| {
            store
                .providers
                .iter()
                .find(|p| p.name.eq_ignore_ascii_case(needle))
        })
}

fn find_template_models<'a>(
    template: &'a ProviderTemplate,
    model_id: &str,
) -> Vec<&'a ProviderModel> {
    let needle = model_id.trim();
    if needle.is_empty() {
        return Vec::new();
    }
    let by_id: Vec<&ProviderModel> = template
        .models
        .iter()
        .filter(|m| m.id.eq_ignore_ascii_case(needle))
        .collect();
    if !by_id.is_empty() {
        return by_id;
    }
    template
        .models
        .iter()
        .filter(|m| {
            m.name
                .as_deref()
                .map(|n| n.eq_ignore_ascii_case(needle))
                .unwrap_or(false)
        })
        .collect()
}

fn find_template_model<'a>(
    template: &'a ProviderTemplate,
    model_id: &str,
) -> Option<&'a ProviderModel> {
    find_template_models(template, model_id).into_iter().next()
}

/// Compute the effective options for a provider/model selection. A provider may
/// contain several configurations for the same upstream model ID (distinct
/// `name` + `options`); when the requested options match one of them, that
/// configuration is used as the base instead of the canonical first entry.
/// Returns `(canonical, effective)` where `canonical` is the entry emitted in
/// the base provider config in Pi's models.json.
fn resolve_model_options(
    template: &ProviderTemplate,
    model: &str,
    requested: &ModelOptions,
) -> (ModelOptions, ModelOptions) {
    let requested = requested.clone().normalized();
    let candidates = find_template_models(template, model);
    let canonical = candidates
        .first()
        .map(|m| m.options.clone().normalized())
        .unwrap_or_default();
    let selected = candidates
        .iter()
        .find(|m| m.options.clone().normalized().model_level_eq(&requested))
        .map(|m| m.options.clone().normalized())
        .unwrap_or_else(|| canonical.clone());
    let effective = requested.merge_over(&selected);
    (canonical, effective)
}

fn alias_api_key(template: &ProviderTemplate) -> Option<String> {
    if let Some(key) = template
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(key.to_string());
    }
    let provider_id = template_provider_id(template);
    if provider_id == "openai" {
        return Some("$OPENAI_API_KEY".to_string());
    }
    if is_bedrock_template(template) {
        if let Some(token) = template
            .env
            .get("AWS_BEARER_TOKEN_BEDROCK")
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            return Some(token.to_string());
        }
        if std::env::var("AWS_BEARER_TOKEN_BEDROCK")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false)
        {
            return Some("$AWS_BEARER_TOKEN_BEDROCK".to_string());
        }
        return None;
    }
    if !is_builtin_provider_id(&provider_id) {
        return Some("not-required".to_string());
    }
    None
}

pub fn alias_provider_key(
    template: &ProviderTemplate,
    model: &str,
    options: &ModelOptions,
) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let base = template_provider_id(template);
    let mut hasher = DefaultHasher::new();
    model.trim().hash(&mut hasher);
    serde_json::to_string(&options.without_thinking())
        .unwrap_or_default()
        .hash(&mut hasher);
    let hash = format!("{:x}", hasher.finish());
    let max_base = 60usize.saturating_sub(hash.len() + 4);
    let base: String = base.chars().take(max_base).collect();
    format!("{base}__m{hash}")
}

#[derive(Debug, Clone)]
pub struct ResolvedProvider {
    pub template_id: String,
    /// Provider key passed to Pi (template provider ID or a derived alias when
    /// model-level options override the template model entry).
    pub provider_key: String,
    pub model: String,
    pub options: ModelOptions,
    pub env: BTreeMap<String, String>,
}

pub fn resolve_provider(
    cfg: &Config,
    store: &Store,
    requested_template: &str,
    model: &str,
    requested_options: &ModelOptions,
) -> ResolvedProvider {
    let model = model.trim().to_string();
    let requested = requested_template.trim();
    let fallback_key = if requested.is_empty() {
        if cfg.default_provider.trim().is_empty() {
            "ollama".to_string()
        } else {
            sanitize_provider_id(&cfg.default_provider)
        }
    } else {
        requested.to_string()
    };
    let Some(template) = find_template(store, requested) else {
        return ResolvedProvider {
            template_id: fallback_key.clone(),
            provider_key: fallback_key,
            model,
            options: requested_options.clone().normalized(),
            env: BTreeMap::new(),
        };
    };
    let (canonical_options, effective) =
        resolve_model_options(template, &model, requested_options);
    let provider_id = template_provider_id(template);
    let provider_key = if !effective.model_level_eq(&canonical_options)
        && alias_api_key(template).is_some()
    {
        alias_provider_key(template, &model, &effective)
    } else {
        provider_id.clone()
    };
    let mut env = sanitize_provider_env(&template.env);
    // Provide cloud credentials to the agents that actually need them, rather
    // than exposing every app secret to every agent via the Roost environment.
    if is_bedrock_template(template) {
        for key in [
            "AWS_REGION",
            "AWS_DEFAULT_REGION",
            "AWS_ACCESS_KEY_ID",
            "AWS_SECRET_ACCESS_KEY",
            "AWS_SESSION_TOKEN",
            "AWS_BEARER_TOKEN_BEDROCK",
            "AWS_PROFILE",
            "AWS_ROLE_ARN",
            "AWS_ROLE_SESSION_NAME",
        ] {
            if let Ok(val) = std::env::var(key) {
                let val = val.trim();
                if !val.is_empty() && !env.contains_key(key) {
                    env.insert(key.to_string(), val.to_string());
                }
            }
        }
    }
    if provider_id == "openai"
        && template
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .is_none()
    {
        if let Ok(val) = std::env::var("OPENAI_API_KEY") {
            let val = val.trim();
            if !val.is_empty() {
                env.entry("OPENAI_API_KEY".to_string()).or_insert_with(|| val.to_string());
            }
        }
    }
    ResolvedProvider {
        template_id: template.id.clone(),
        provider_key,
        model,
        options: effective,
        env,
    }
}

fn bedrock_base_url_for(template: &ProviderTemplate) -> String {
    if let Some(url) = template
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return url.trim_end_matches('/').to_string();
    }
    let region = template
        .env
        .get("AWS_REGION")
        .or_else(|| template.env.get("AWS_DEFAULT_REGION"))
        .map(|s| s.trim())
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 32
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
        .unwrap_or("us-east-1");
    format!("https://bedrock-runtime.{region}.amazonaws.com")
}

fn build_provider_config(
    cfg: &Config,
    template: &ProviderTemplate,
    api_key: Option<&str>,
    force_custom: bool,
    models: Vec<Value>,
) -> Value {
    let mut config = Map::new();
    let bedrock = is_bedrock_template(template);
    let base_url = template
        .base_url
        .as_deref()
        .and_then(normalized_base_url);
    let mut relay_headers: Map<String, Value> = Map::new();
    if template_uses_relay(template) {
        let relay = cfg.model_relay_url.trim().trim_end_matches('/');
        config.insert(
            "baseUrl".into(),
            Value::String(format!("{relay}/r/{}", template.id)),
        );
        relay_headers.insert(
            "X-Stormo-Relay-Token".into(),
            Value::String(ensure_relay_token(cfg)),
        );
    } else if bedrock {
        if base_url.is_some() {
            config.insert(
                "baseUrl".into(),
                Value::String(bedrock_base_url_for(template)),
            );
        } else if force_custom {
            config.insert(
                "baseUrl".into(),
                Value::String(bedrock_base_url_for(template)),
            );
        }
    } else if let Some(url) = base_url {
        config.insert("baseUrl".into(), Value::String(url));
    }
    if let Some(api) = template
        .api
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        config.insert("api".into(), Value::String(api.to_string()));
    }
    if let Some(api_key) = api_key.map(str::trim).filter(|s| !s.is_empty()) {
        config.insert("apiKey".into(), Value::String(api_key.to_string()));
    }
    if template.auth_header == Some(true) {
        config.insert("authHeader".into(), Value::Bool(true));
    }
    if !template.headers.is_empty() || !relay_headers.is_empty() {
        let mut headers: Map<String, Value> = template
            .headers
            .iter()
            .filter(|(k, v)| {
                !k.is_empty()
                    && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                    && !v.chars().any(|c| c.is_control())
            })
            .map(|(k, v)| (k.clone(), Value::String(v.clone())))
            .collect();
        for (k, v) in relay_headers {
            headers.insert(k, v);
        }
        config.insert("headers".into(), Value::Object(headers));
    }
    if let Some(compat) = template.compat.as_ref().filter(|v| v.is_object()) {
        config.insert("compat".into(), compat.clone());
    }
    if !models.is_empty() {
        config.insert("models".into(), Value::Array(models));
    }
    Value::Object(config)
}

fn is_builtin_provider_id(provider: &str) -> bool {
    matches!(
        provider.to_ascii_lowercase().as_str(),
        "amazon-bedrock"
            | "anthropic"
            | "openai"
            | "azure"
            | "openai-codex"
            | "google"
            | "google-vertex"
            | "google-ai-ultra"
            | "deepseek"
            | "xai"
            | "groq"
            | "cerebras"
            | "openrouter"
            | "vercel-ai-gateway"
            | "mistral"
            | "minimax"
            | "moonshotai"
            | "huggingface"
            | "fireworks"
            | "together"
            | "baseten"
            | "opencode"
            | "zai"
            | "github-copilot"
            | "nvidia"
            | "meta"
            | "radius"
    )
}

/// Write Pi's models.json and the model-relay route table from the current
/// provider templates and per-agent model options.
pub fn sync_pi_models(cfg: &Config, store: &Store) {
    let mut providers = Map::new();
    let mut routes = Map::new();

    for template in &store.providers {
        let provider_id = template_provider_id(template);
        if provider_id.is_empty() {
            continue;
        }
        if !is_bedrock_template(template) {
            if let Some(base) = template.base_url.as_deref().and_then(normalized_base_url) {
                routes.insert(template.id.clone(), Value::String(base));
            }
        }
        // Pi keys models by ID, so emit one canonical entry per upstream model
        // ID in the base provider config. Additional configurations for the
        // same model ID are exposed through deterministic alias providers below
        // when an agent/team selects them.
        let mut seen_model_ids: HashSet<String> = HashSet::new();
        let mut models: Vec<Value> = template
            .models
            .iter()
            .filter(|m| !m.id.trim().is_empty())
            .filter(|m| seen_model_ids.insert(m.id.trim().to_ascii_lowercase()))
            .map(|m| m.options.to_model_entry(m.id.trim(), m.name.as_deref()))
            .collect();

        // Ensure every model selected by an existing agent is known to custom
        // providers (built-in providers already have a catalog).
        if !is_builtin_provider_id(&provider_id) {
            let mut seen: HashSet<String> = template
                .models
                .iter()
                .map(|m| m.id.to_ascii_lowercase())
                .collect();
            for chat in store.chats.values() {
                let Some(chat_provider) = chat.provider.as_deref() else {
                    continue;
                };
                let Some(chat_template) = find_template(store, chat_provider) else {
                    continue;
                };
                if !chat_template.id.eq_ignore_ascii_case(&template.id) {
                    continue;
                }
                let Some(model) = chat.model.as_deref().map(str::trim).filter(|s| !s.is_empty())
                else {
                    continue;
                };
                if seen.insert(model.to_ascii_lowercase()) {
                    models.push(
                        chat.model_options
                            .clone()
                            .normalized()
                            .to_model_entry(model, Some(model)),
                    );
                }
            }
        }
        let base_api_key = template
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| {
                if !is_builtin_provider_id(&provider_id) && !is_bedrock_template(template) {
                    Some("not-required".to_string())
                } else {
                    None
                }
            });
        let config = build_provider_config(
            cfg,
            template,
            base_api_key.as_deref(),
            false,
            models,
        );
        providers.insert(provider_id, config);
    }

    // Per-agent model-level option overrides get a deterministic alias provider
    // so different agents can use the same template/model with different
    // context window, sampling or compatibility settings.
    for chat in store.chats.values() {
        let Some(requested) = chat.provider.as_deref() else {
            continue;
        };
        let Some(template) = find_template(store, requested) else {
            continue;
        };
        let Some(model) = chat.model.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let (canonical_options, effective) =
            resolve_model_options(template, model, &chat.model_options);
        if effective.model_level_eq(&canonical_options) {
            continue;
        }
        let Some(api_key) = alias_api_key(template) else {
            continue;
        };
        let alias = alias_provider_key(template, model, &effective);
        let name = find_template_model(template, model)
            .and_then(|m| m.name.clone())
            .or_else(|| Some(model.to_string()));
        let entry = effective.to_model_entry(model, name.as_deref());
        let config = build_provider_config(cfg, template, Some(&api_key), true, vec![entry]);
        providers.insert(alias, config);
    }

    let models_json = json!({
        "$schema": "https://pi.dev/schemas/models.schema.json",
        "providers": Value::Object(providers),
    });
    let models_path = cfg.pi_agent_dir.join("models.json");
    if let Some(parent) = models_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(&models_json) {
        let tmp = models_path.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
            }
            let _ = std::fs::rename(&tmp, &models_path);
        }
    }

    crate::sandbox::sync_models_to_agents(cfg, store);

    let routes_json = Value::Object(routes);
    if let Some(parent) = cfg.relay_routes_file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(&routes_json) {
        let tmp = cfg.relay_routes_file.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
            }
            let _ = std::fs::rename(&tmp, &cfg.relay_routes_file);
        }
    }
}

fn template_is_bedrock(template: &ProviderTemplate) -> bool {
    is_bedrock_template(template)
}

/// Host:port endpoints model traffic needs; the egress proxy always permits
/// these exact host/port pairs (never arbitrary ports on the same host). For
/// Bedrock, `*` is allowed only in the left-most hostname label with `:443`.
pub fn model_hosts(store: &Store) -> Vec<String> {
    let mut hosts: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut push = |host: String| {
        if !host.is_empty() && seen.insert(host.clone()) {
            hosts.push(host);
        }
    };
    for template in &store.providers {
        if template_is_bedrock(template) {
            push("bedrock-runtime.*.amazonaws.com:443".into());
            push("bedrock.*.amazonaws.com:443".into());
            push("sts.*.amazonaws.com:443".into());
            push("sts.amazonaws.com:443".into());
            continue;
        }
        if let Some(endpoint) = template
            .base_url
            .as_deref()
            .and_then(normalized_base_url)
            .and_then(|base| extract_host_port(&base))
        {
            push(endpoint);
        }
    }
    hosts
}

pub fn redacted_template(template: &ProviderTemplate) -> Value {
    let mut value = serde_json::to_value(template).unwrap_or(Value::Null);
    if let Some(obj) = value.as_object_mut() {
        let api_key_set = template
            .api_key
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        obj.insert("api_key".into(), Value::String(String::new()));
        obj.insert("api_key_set".into(), Value::Bool(api_key_set));
        if let Some(env) = obj.get_mut("env").and_then(Value::as_object_mut) {
            let keys: Vec<String> = env.keys().cloned().collect();
            for key in keys {
                env.insert(key, Value::String(String::new()));
            }
        }
        if let Some(headers) = obj.get_mut("headers").and_then(Value::as_object_mut) {
            let keys: Vec<String> = headers.keys().cloned().collect();
            for key in keys {
                headers.insert(key, Value::String(String::new()));
            }
        }
    }
    value
}

pub fn providers_payload(store: &Store) -> Value {
    let templates: Vec<Value> = store
        .providers
        .iter()
        .map(redacted_template)
        .collect();
    json!({ "providers": templates })
}

/// Resolve an OpenAI-compatible planner endpoint. The app container can reach
/// the model-relay over the internal network, so all planner traffic uses
/// relay routes rather than letting the app open arbitrary direct URLs.
pub fn planner_endpoint(
    cfg: &Config,
    store: &Store,
    requested_template: &str,
) -> Result<(String, String), String> {
    let Some(template) = find_template(store, requested_template) else {
        return Ok((
            cfg.llm_base_url.trim().trim_end_matches('/').to_string(),
            cfg.llm_api_key.clone(),
        ));
    };
    if is_bedrock_template(template) {
        return Err(
            "the team planner currently supports OpenAI-compatible provider templates; choose an Ollama/OpenAI/custom template for planning"
                .to_string(),
        );
    }
    let api_key = template
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(resolve_secret)
        .unwrap_or_default();
    let api_key = if api_key.is_empty() {
        if template_provider_id(template) == "openai" {
            std::env::var("OPENAI_API_KEY").unwrap_or_default()
        } else {
            cfg.llm_api_key.clone()
        }
    } else {
        api_key
    };
    let base = template
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "provider template has no base URL".to_string())?;
    validate_provider_base_url(base).map_err(|e| format!("planner provider base URL rejected: {e}"))?;
    let relay = cfg.model_relay_url.trim().trim_end_matches('/');
    Ok((format!("{relay}/r/{}", template.id), api_key))
}

fn resolve_secret(value: &str) -> String {
    let trimmed = value.trim();
    if let Some(name) = trimmed.strip_prefix("${").and_then(|v| v.strip_suffix('}')) {
        return std::env::var(name).unwrap_or_default();
    }
    if let Some(name) = trimmed.strip_prefix('$') {
        if !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return std::env::var(name).unwrap_or_default();
        }
    }
    trimmed.to_string()
}

pub fn normalize_provider_template(mut template: ProviderTemplate) -> Result<ProviderTemplate, String> {
    template.id = template.id.trim().to_string();
    if template.id.is_empty() {
        return Err("provider template id is required".into());
    }
    if !template
        .id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("provider template id may only contain letters, numbers, '-' and '_'".into());
    }
    template.name = template.name.trim().chars().take(120).collect();
    if template.name.is_empty() {
        template.name = template.id.clone();
    }
    template.provider = sanitize_provider_id(&template.provider);
    if template.provider.is_empty() {
        template.provider = sanitize_provider_id(&template.id);
    }
    if template_provider_id(&template).is_empty() {
        return Err("provider ID is required".into());
    }
    template.api = template
        .api
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    template.base_url = template
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_end_matches('/').to_string());
    if let Some(url) = template.base_url.as_deref() {
        validate_provider_base_url(url)?;
    }
    template.api_key = template
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(500).collect());
    let mut headers = BTreeMap::new();
    for (k, v) in template.headers {
        let key = k.trim().to_string();
        let val = v.trim().to_string();
        if key.is_empty() {
            continue;
        }
        if !key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            || val.chars().any(|c| c.is_control())
        {
            return Err("provider headers contain an invalid name or value".into());
        }
        headers.insert(key, val);
    }
    template.headers = headers;
    let mut env = BTreeMap::new();
    for (k, v) in template.env {
        let key = k.trim().to_string();
        if key.is_empty() {
            continue;
        }
        if !provider_env_allowed(&key) {
            return Err(format!(
                "provider environment variable '{key}' is not allowed (blocked to prevent host code execution)"
            ));
        }
        let val = v.trim().to_string();
        if val.len() > 8192 || val.chars().any(|c| c.is_control()) {
            return Err(format!("provider environment variable '{key}' has an invalid value"));
        }
        env.insert(key, val);
    }
    template.env = env;
    template.compat = template.compat.filter(|v| {
        v.is_object()
            && !v
                .as_object()
                .map(|m| m.is_empty())
                .unwrap_or(true)
    });
    let mut models: Vec<ProviderModel> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for mut model in template.models {
        model.id = model.id.trim().chars().take(200).collect();
        if model.id.is_empty() {
            continue;
        }
        model.name = model
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(160).collect());
        model.options = model.options.normalized();
        // Allow multiple configurations for the same upstream model ID as long
        // as they have distinct display names (for example "Creative" and
        // "Precise" presets). Identical id+name rows are de-duplicated.
        let unique_key = format!(
            "{}\u{1f}{}",
            model.id.to_ascii_lowercase(),
            model.name.as_deref().unwrap_or("").to_ascii_lowercase()
        );
        if !seen.insert(unique_key) {
            continue;
        }
        models.push(model);
    }
    template.models = models;
    let now = unix_ms();
    if template.created_at == 0 {
        template.created_at = now;
    }
    template.updated_at = now;
    Ok(template)
}


#[cfg(test)]
mod tests {
    use super::*;

    fn test_cfg(tag: &str) -> Config {
        let mut cfg = Config::from_env();
        let dir = std::env::temp_dir().join(format!(
            "stormo-providers-{}-{}-{}",
            tag,
            std::process::id(),
            unix_ms()
        ));
        cfg.pi_agent_dir = dir.join("pi");
        cfg.relay_routes_file = dir.join("relay").join("routes.json");
        cfg.default_provider = "ollama".into();
        cfg.default_model = "test-model".into();
        cfg.model_relay_url = "http://model-relay:18999".into();
        cfg
    }

    #[test]
    fn seeds_ollama_openai_and_bedrock_and_syncs_routes() {
        let cfg = test_cfg("seed");
        let mut store = Store::default();
        seed_default_providers(&mut store, &cfg);
        assert_eq!(store.providers.len(), 3);
        assert!(find_template(&store, "ollama").is_some());
        assert!(find_template(&store, "openai").is_some());
        assert!(find_template(&store, "bedrock").is_some());
        assert!(template_uses_relay(find_template(&store, "ollama").unwrap()));
        assert!(template_uses_relay(find_template(&store, "openai").unwrap()));
        assert!(!template_uses_relay(find_template(&store, "bedrock").unwrap()));

        sync_pi_models(&cfg, &store);
        let models: Value = serde_json::from_str(
            &std::fs::read_to_string(cfg.pi_agent_dir.join("models.json")).unwrap(),
        )
        .unwrap();
        let providers = models["providers"].as_object().unwrap();
        assert!(providers.contains_key("ollama"));
        assert!(providers.contains_key("openai"));
        assert!(providers.contains_key("amazon-bedrock"));
        assert_eq!(
            providers["ollama"]["baseUrl"],
            Value::String("http://model-relay:18999/r/ollama".into())
        );
        let routes: Value = serde_json::from_str(
            &std::fs::read_to_string(&cfg.relay_routes_file).unwrap(),
        )
        .unwrap();
        assert!(routes.get("ollama").is_some());
        assert!(routes.get("openai").is_some());
        assert!(routes.get("bedrock").is_none());
    }

    #[test]
    fn per_agent_model_options_use_alias_provider_and_thinking_level() {
        let cfg = test_cfg("alias");
        let mut store = Store::default();
        seed_default_providers(&mut store, &cfg);
        let options = ModelOptions {
            context_window: Some(4096),
            thinking_level: Some("high".into()),
            ..Default::default()
        };
        let resolved = resolve_provider(&cfg, &store, "ollama", "test-model", &options);
        assert_eq!(resolved.template_id, "ollama");
        assert_ne!(resolved.provider_key, "ollama");
        assert!(resolved.provider_key.starts_with("ollama__m"));
        assert_eq!(resolved.options.context_window, Some(4096));
        assert_eq!(resolved.options.thinking_level.as_deref(), Some("high"));
        assert_eq!(resolved.model, "test-model");
    }

    #[test]
    fn model_hosts_include_configured_endpoints_and_bedrock_wildcard() {
        let cfg = test_cfg("hosts");
        let mut store = Store::default();
        seed_default_providers(&mut store, &cfg);
        let hosts = model_hosts(&store);
        assert!(hosts.contains(&"api.openai.com:443".to_string()));
        assert!(hosts.contains(&"bedrock-runtime.*.amazonaws.com:443".to_string()));
        assert!(hosts.contains(&"host.docker.internal:11434".to_string()));
    }

    #[test]
    fn catalog_file_seeds_providers_models_and_defaults() {
        let mut cfg = test_cfg("catalog");
        let dir = std::env::temp_dir().join(format!(
            "stormo-catalog-{}-{}",
            std::process::id(),
            unix_ms()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("providers.json");
        std::fs::write(
            &path,
            r#"{
              "defaults": {"provider": "custom", "model": "m1"},
              "providers": [{
                "id": "custom",
                "name": "Custom",
                "provider": "custom",
                "base_url": "https://example.test/v1",
                "api_key": "${STORMOP_TEST_MISSING:-fallback-key}",
                "models": [{"id": "m1", "name": "Model One", "options": {"temperature": 0.2}}]
              }]
            }"#,
        )
        .unwrap();
        cfg.providers_config_file = path;
        let mut store = Store::default();
        assert!(apply_provider_catalog(&mut cfg, &mut store));
        assert_eq!(store.providers.len(), 1);
        assert_eq!(store.providers[0].id, "custom");
        assert_eq!(
            store.providers[0].base_url.as_deref(),
            Some("https://example.test/v1")
        );
        assert_eq!(
            store.providers[0].api_key.as_deref(),
            Some("fallback-key")
        );
        assert_eq!(store.providers[0].models.len(), 1);
        assert_eq!(cfg.catalog_default_provider.as_deref(), Some("custom"));
        assert_eq!(cfg.catalog_default_model.as_deref(), Some("m1"));

        // Merging again keeps existing entries and only adds missing ones.
        store.providers[0].models.clear();
        assert!(apply_provider_catalog(&mut cfg, &mut store));
        assert_eq!(store.providers.len(), 1);
        assert_eq!(store.providers[0].models.len(), 1);
    }

    #[test]
    fn same_model_id_allows_named_configurations_and_aliases() {
        let cfg = test_cfg("variants");
        let mut template = default_ollama_template(&cfg);
        template.models.push(ProviderModel {
            id: "test-model".into(),
            name: Some("Creative".into()),
            options: ModelOptions {
                temperature: Some(0.9),
                ..Default::default()
            },
        });
        let normalized = normalize_provider_template(template.clone()).unwrap();
        assert_eq!(normalized.models.len(), 2);

        let mut store = Store::default();
        store.providers.push(normalized);
        let canonical = resolve_provider(&cfg, &store, "ollama", "test-model", &ModelOptions::default());
        let creative = resolve_provider(
            &cfg,
            &store,
            "ollama",
            "test-model",
            &ModelOptions {
                temperature: Some(0.9),
                ..Default::default()
            },
        );
        assert_eq!(canonical.provider_key, "ollama");
        assert_ne!(creative.provider_key, "ollama");
        assert!(creative.provider_key.starts_with("ollama__m"));
        assert_eq!(creative.options.temperature, Some(0.9));

        sync_pi_models(&cfg, &store);
        let models: Value = serde_json::from_str(
            &std::fs::read_to_string(cfg.pi_agent_dir.join("models.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            models["providers"]["ollama"]["models"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn provider_env_blocks_code_execution_variables_and_redacts_secrets() {
        let mut template = ProviderTemplate {
            id: "custom".into(),
            name: "Custom".into(),
            provider: "custom".into(),
            base_url: Some("https://example.test/v1".into()),
            api_key: Some("sk-secret".into()),
            ..Default::default()
        };
        template.env.insert("PATH".into(), "/tmp/evil".into());
        assert!(normalize_provider_template(template.clone()).is_err());

        let mut ok = template.clone();
        ok.env.clear();
        ok.env.insert("OPENAI_API_KEY".into(), "sk-env-secret".into());
        let normalized = normalize_provider_template(ok).unwrap();
        let redacted = redacted_template(&normalized);
        assert_eq!(redacted["api_key"], "");
        assert_eq!(redacted["env"]["OPENAI_API_KEY"], "");
        assert_eq!(redacted["api_key_set"], true);
    }

    #[test]
    fn provider_base_url_rejects_internal_and_ssrf_targets() {
        assert!(validate_provider_base_url("https://api.openai.com/v1").is_ok());
        assert!(validate_provider_base_url("http://127.0.0.1:11434/v1").is_err());
        assert!(validate_provider_base_url("http://169.254.169.254/latest/meta-data").is_err());
        assert!(validate_provider_base_url("http://model-relay:18999/v1").is_err());
        assert!(validate_provider_base_url("http://10.0.0.5/v1").is_err());
        assert!(validate_provider_base_url("http://user:pass@example.test/v1").is_err());
        assert!(validate_provider_base_url("http://host.docker.internal:11434/v1").is_ok());
    }
}
