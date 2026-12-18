use std::collections::{BTreeMap, HashSet};
use serde_json::{json, Map, Value};

use crate::config::Config;
use crate::state::{unix_ms, ModelOptions, ProviderModel, ProviderTemplate, Store};

fn normalized_base_url(raw: &str) -> Option<String> {
    let value = raw.trim().trim_end_matches('/');
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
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

fn find_template_model<'a>(
    template: &'a ProviderTemplate,
    model_id: &str,
) -> Option<&'a ProviderModel> {
    let needle = model_id.trim();
    if needle.is_empty() {
        return None;
    }
    template
        .models
        .iter()
        .find(|m| m.id.eq_ignore_ascii_case(needle))
        .or_else(|| {
            template
                .models
                .iter()
                .find(|m| m.name.as_deref().map(|n| n.eq_ignore_ascii_case(needle)).unwrap_or(false))
        })
}

pub fn template_model_options(template: &ProviderTemplate, model: &str) -> ModelOptions {
    find_template_model(template, model)
        .map(|m| m.options.clone().normalized())
        .unwrap_or_default()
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
    let base_options = template_model_options(template, &model);
    let effective = requested_options
        .clone()
        .normalized()
        .merge_over(&base_options);
    let provider_id = template_provider_id(template);
    let provider_key = if !effective.model_level_eq(&base_options)
        && alias_api_key(template).is_some()
    {
        alias_provider_key(template, &model, &effective)
    } else {
        provider_id.clone()
    };
    ResolvedProvider {
        template_id: template.id.clone(),
        provider_key,
        model,
        options: effective,
        env: template.env.clone(),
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
        .filter(|s| !s.is_empty())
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
    if template_uses_relay(template) {
        let relay = cfg.model_relay_url.trim().trim_end_matches('/');
        config.insert(
            "baseUrl".into(),
            Value::String(format!("{relay}/r/{}", template.id)),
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
    if !template.headers.is_empty() {
        let headers: Map<String, Value> = template
            .headers
            .iter()
            .map(|(k, v)| (k.clone(), Value::String(v.clone())))
            .collect();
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
        if template_uses_relay(template) {
            if let Some(base) = template.base_url.as_deref().and_then(normalized_base_url) {
                routes.insert(template.id.clone(), Value::String(base));
            }
        }
        let mut models: Vec<Value> = template
            .models
            .iter()
            .filter(|m| !m.id.trim().is_empty())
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
        let base_options = template_model_options(template, model);
        let effective = chat
            .model_options
            .clone()
            .normalized()
            .merge_over(&base_options);
        if effective.model_level_eq(&base_options) {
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
            let _ = std::fs::rename(&tmp, &cfg.relay_routes_file);
        }
    }
}

fn extract_host(raw_url: &str) -> Option<String> {
    let trimmed = raw_url.trim();
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))?;
    let authority = rest.split('/').next().unwrap_or(rest);
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    if authority.starts_with('[') {
        let end = authority.find(']')?;
        return Some(authority[..=end].to_ascii_lowercase());
    }
    let host = authority.split(':').next().unwrap_or(authority);
    let host = host.trim().to_ascii_lowercase();
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

/// Hostnames model traffic needs; the egress proxy always permits these.
pub fn model_hosts(store: &Store) -> Vec<String> {
    let mut hosts: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut push = |host: String| {
        if !host.is_empty() && seen.insert(host.clone()) {
            hosts.push(host);
        }
    };
    for template in &store.providers {
        if let Some(host) = template
            .base_url
            .as_deref()
            .and_then(extract_host)
        {
            push(host);
        }
        if is_bedrock_template(template) {
            push("bedrock-runtime.*.amazonaws.com".into());
            push("bedrock.*.amazonaws.com".into());
        }
    }
    hosts
}

pub fn providers_payload(store: &Store) -> Value {
    let templates: Vec<Value> = store
        .providers
        .iter()
        .map(|p| serde_json::to_value(p).unwrap_or(Value::Null))
        .collect();
    json!({ "providers": templates })
}

/// Resolve an OpenAI-compatible planner endpoint. The app container can reach
/// the model-relay over the internal network, so relay-routed templates are
/// called through `http://model-relay:.../r/<template-id>`.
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
    if template_uses_relay(template) {
        let relay = cfg.model_relay_url.trim().trim_end_matches('/');
        return Ok((format!("{relay}/r/{}", template.id), api_key));
    }
    let base = template
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "provider template has no base URL".to_string())?;
    if !base.starts_with("http://") {
        return Err(
            "the team planner needs a relay-routed template or a plain http:// base URL"
                .to_string(),
        );
    }
    Ok((base.trim_end_matches('/').to_string(), api_key))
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
    template.api_key = template
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(500).collect());
    template.headers = template
        .headers
        .into_iter()
        .filter_map(|(k, v)| {
            let key = k.trim().to_string();
            let val = v.trim().to_string();
            if key.is_empty() {
                None
            } else {
                Some((key, val))
            }
        })
        .collect();
    template.env = template
        .env
        .into_iter()
        .filter_map(|(k, v)| {
            let key = k.trim().to_string();
            if key.is_empty() {
                None
            } else {
                Some((key, v.trim().to_string()))
            }
        })
        .collect();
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
        if model.id.is_empty() || !seen.insert(model.id.to_ascii_lowercase()) {
            continue;
        }
        model.name = model
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(160).collect());
        model.options = model.options.normalized();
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
        assert!(hosts.contains(&"api.openai.com".to_string()));
        assert!(hosts.contains(&"bedrock-runtime.*.amazonaws.com".to_string()));
        assert!(hosts.contains(&"host.docker.internal".to_string()));
    }
}
