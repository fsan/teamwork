#!/bin/sh
set -eu

export HOME=/root
export PI_CODING_AGENT_DIR=/data/pi-agent
export PI_SKIP_VERSION_CHECK=1
export PI_OFFLINE=1
export NODE_USE_ENV_PROXY=1
export HERDR_SOCKET_PATH=/run/herdr/herdr.sock
export XDG_CONFIG_HOME=/data/herdr/config
export XDG_STATE_HOME=/data/herdr/state
export HERDR_CONFIG_PATH=/data/herdr/config/herdr/config.toml

mkdir -p /data/pi-agent /data/herdr/config/herdr /data/herdr/state /run/herdr /workspace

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

cat > "$HERDR_CONFIG_PATH" <<'EOF'
[update]
manifest_check = false
EOF

# Install Herdr's official Pi integration so agents report state and session
# paths back through the socket API (used by the web UI for conversations).
herdr integration install pi >/dev/null 2>&1 || true

# Install the Stormo team extension (registers team_message / team_roster
# tools and appends team context when STORMO_TEAM_TOKEN is present).
mkdir -p "$PI_CODING_AGENT_DIR/extensions"
cp /usr/local/share/stormo-team.ts "$PI_CODING_AGENT_DIR/extensions/stormo-team.ts"
cp /usr/local/share/stormo-skill-tools.ts "$PI_CODING_AGENT_DIR/extensions/stormo-skill-tools.ts"

# Teach Herdr's Pi integration to report Stormo's per-chat resume command so a
# Herdr restart restores each interrupted chat with its proxy/team/skill env,
# model, system prompt, skills, and exact Pi session. Canceled chats have a
# resume script that exits without starting Pi, so they are not restored.
python3 - <<'PY'
from pathlib import Path

path = Path("/data/pi-agent/extensions/herdr-agent-state.ts")
if not path.is_file():
    raise SystemExit(0)
text = path.read_text(encoding="utf-8")
if "STORMO_RESUME_SCRIPT" not in text:
    old_send_request = """async function sendRequest(request: unknown): Promise<void> {
  if (await sendRequestAttempt(request, 500)) {
    return;
  }
  await sendRequestAttempt(request, 1500);
}"""
    new_send_request = """async function sendRequest(request: unknown): Promise<boolean> {
  if (await sendRequestAttempt(request, 500)) {
    return true;
  }
  return await sendRequestAttempt(request, 1500);
}

let paneHeld = false;

function resumeArgvField(): Record<string, unknown> {
  if (!paneHeld) {
    return {};
  }
  const script = process.env.STORMO_RESUME_SCRIPT;
  if (!script) {
    return {};
  }
  return { resume_argv: ["sh", script] };
}"""
    old_session_ref = """function withSessionRef(params: Record<string, unknown>): Record<string, unknown> {
  if (currentAgentSessionPath) {
    return { ...params, agent_session_path: currentAgentSessionPath };
  }
  if (currentAgentSessionId) {
    return { ...params, agent_session_id: currentAgentSessionId };
  }
  return params;
}"""
    new_session_ref = """function withSessionRef(params: Record<string, unknown>): Record<string, unknown> {
  const resume = resumeArgvField();
  if (currentAgentSessionPath) {
    return { ...params, agent_session_path: currentAgentSessionPath, ...resume };
  }
  if (currentAgentSessionId) {
    return { ...params, agent_session_id: currentAgentSessionId, ...resume };
  }
  return { ...params, ...resume };
}"""
    old_report = """      session_start_source: sessionStartSource,
      ...sessionRef,
    },"""
    new_report = """      session_start_source: sessionStartSource,
      ...sessionRef,
      ...resumeArgvField(),
    },"""
    old_session_start = """    agentActive = ctx?.isIdle?.() === false;
    publishState(true);
  });"""
    new_session_start = """    agentActive = ctx?.isIdle?.() === false;
    publishState(true);
    // Process detection can overwrite early reports; refresh once it settles.
    for (const delay of [1200, 3500]) {
      setTimeout(() => {
        if (paneHeld) {
          publishState(true);
        }
      }, delay);
    }
  });"""
    old_send_state = """function sendState(state: AgentState, message?: string, seq = nextReportSeq()): Promise<void> {
  return sendRequest({
    id: `${source}:${Date.now()}:${Math.random().toString(36).slice(2)}`,
    method: "pane.report_agent",
    params: withSessionRef({
      pane_id: paneId,
      source,
      agent: "pi",
      state,
      message,
      seq,
    }),
  });
}"""
    new_send_state = """async function sendState(state: AgentState, message?: string, seq = nextReportSeq()): Promise<void> {
  const params = {
    pane_id: paneId,
    source,
    agent: "pi",
    state,
    message,
    seq,
  };
  const delivered = await sendRequest({
    id: `${source}:${Date.now()}:${Math.random().toString(36).slice(2)}`,
    method: "pane.report_agent",
    params: withSessionRef(params),
  });
  if (!delivered) {
    return;
  }
  // Herdr only accepts resume_argv from a reporter that already holds the
  // pane. The first state report establishes that ownership; immediately
  // follow it with the resume command so a server restart restores the chat.
  if (!paneHeld) {
    paneHeld = true;
    if (process.env.STORMO_RESUME_SCRIPT) {
      await sendRequest({
        id: `${source}:resume:${Date.now()}:${Math.random().toString(36).slice(2)}`,
        method: "pane.report_agent",
        params: withSessionRef({ ...params, seq: nextReportSeq() }),
      });
    }
  }
}"""
    replacements = [
        (old_send_request, new_send_request),
        (old_session_ref, new_session_ref),
        (old_report, new_report),
        (old_session_start, new_session_start),
        (old_send_state, new_send_state),
    ]
    if all(old in text for old, _ in replacements):
        for old, new in replacements:
            text = text.replace(old, new, 1)
        path.write_text(text, encoding="utf-8")
    else:
        print("warning: could not patch Herdr Pi integration for Stormo resume args", flush=True)
PY

# Pi runs inside Herdr's PTY panes. The server stays in the foreground.
exec herdr server
