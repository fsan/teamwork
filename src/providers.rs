use std::collections::{BTreeMap, HashSet};
use serde::Deserialize;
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
        assert!(hosts.contains(&"api.openai.com".to_string()));
        assert!(hosts.contains(&"bedrock-runtime.*.amazonaws.com".to_string()));
        assert!(hosts.contains(&"host.docker.internal".to_string()));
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
}
