#!/bin/sh
set -eu

export HOME=/root
export PI_CODING_AGENT_DIR=/data/pi-agent
export PI_SKIP_VERSION_CHECK=1
export PI_OFFLINE=1
export NODE_USE_ENV_PROXY=1
export ROOST_SOCKET_PATH=/run/roost/roost.sock
export ROOST_STATE_DIR=/data/roost/state
export XDG_CONFIG_HOME=/data/roost/config
export XDG_STATE_HOME=/data/roost/state

mkdir -p /data/pi-agent /data/roost/config /data/roost/state /run/roost /workspace

# Generate Pi provider configuration from container environment on each start.
python3 - <<'PY'
import json, os

provider = os.environ.get("LLM_PROVIDER", "ollama")
model = os.environ.get("LLM_MODEL", "")
api = os.environ.get("LLM_API", "openai-completions")
base_url = os.environ.get("LLM_BASE_URL", "http://model-relay:18999/v1")
api_key = os.environ.get("LLM_API_KEY", "ollama")
try:
    context = int(os.environ.get("LLM_CONTEXT_WINDOW", "262144"))
except ValueError:
    context = 262144
supports_images = os.environ.get("LLM_SUPPORTS_IMAGES", "1") != "0"
models = []
if model:
    models.append({
        "id": model,
        "name": f"{provider} ({model})",
        "contextWindow": context,
        "input": ["text", "image"] if supports_images else ["text"],
    })
compat = {}
if os.environ.get("LLM_COMPAT_NO_DEVELOPER_ROLE", "1") == "1":
    compat["supportsDeveloperRole"] = False
if os.environ.get("LLM_COMPAT_NO_REASONING_EFFORT", "1") == "1":
    compat["supportsReasoningEffort"] = False
provider_cfg = {
    "baseUrl": base_url,
    "api": api,
    "apiKey": api_key,
    "models": models,
}
if compat:
    provider_cfg["compat"] = compat
models_path = "/data/pi-agent/models.json"
if not os.path.exists(models_path):
    # Stormo's app owns models.json and rewrites it from provider templates.
    # Only seed the legacy single-provider file if the app has not written one.
    with open(models_path, "w", encoding="utf-8") as fh:
        json.dump({"providers": {provider: provider_cfg}}, fh, indent=2)
skills_dirs = [
    d
    for d in (
        os.environ.get("SKILLS_DIR", "/data/skills"),
        os.environ.get("USER_SKILLS_DIR", "/data/user-skills"),
    )
    if os.path.isdir(d)
]
settings = {
    "defaultProvider": provider,
    "defaultModel": model,
    "defaultProjectTrust": "always",
    "enableInstallTelemetry": False,
    "lastChangelogVersion": "1.10.0",
}
if skills_dirs:
    settings["skills"] = skills_dirs
with open("/data/pi-agent/settings.json", "w", encoding="utf-8") as fh:
    json.dump(settings, fh, indent=2)
PY

# Install the Roost Pi state extension (reports state, session path, and the
# Stormo per-chat resume command through the socket API).
mkdir -p "$PI_CODING_AGENT_DIR/extensions"
rm -f "$PI_CODING_AGENT_DIR/extensions/herdr-agent-state.ts"
cp /usr/local/share/roost-agent-state.ts "$PI_CODING_AGENT_DIR/extensions/roost-agent-state.ts"

# Install the Stormo team extension (registers team_message / team_roster
# tools and appends team context when STORMO_TEAM_TOKEN is present).
cp /usr/local/share/stormo-team.ts "$PI_CODING_AGENT_DIR/extensions/stormo-team.ts"
cp /usr/local/share/stormo-skill-tools.ts "$PI_CODING_AGENT_DIR/extensions/stormo-skill-tools.ts"

# Pi runs inside Roost's PTY panes. The server stays in the foreground.
exec /usr/local/bin/roost server --socket "$ROOST_SOCKET_PATH" --state-dir "$ROOST_STATE_DIR"
