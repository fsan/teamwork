# HTTP API

Base URL: `http://localhost:3000`. All request/response bodies are JSON unless noted. Error shape:

```json
{ "error": { "code": "agent_blocked", "message": "..." } }
```

Common Herdr-derived error codes map to HTTP statuses: `agent_blocked` → 409, `*_not_found` → 404,
`herdr_unavailable`/timeout → 503, name conflicts/invalid arguments → 409, others → 500.

## Health and state

- `GET /api/health` → `{ok, connected, herdr_version, chats, herdr_error, network_backend, timestamp}`
- `GET /api/state` → `AppView`:
  ```json
  {
    "connected": true, "error": null, "herdr_version": "0.9.5",
    "generated_at": 1760000000000, "network_backend": "egress-proxy",
    "workspaces": [{"id":"w1","label":"Demo","number":1,"focused":true,
      "active_tab_id":"w1:t1","chat_count":1,"cwd":"/workspace","agent_status":"idle"}],
    "chats": [{
      "id":"w1:p1","pane_id":"w1:p1","terminal_id":"term_...",
      "workspace_id":"w1","workspace_label":"Demo","workspace_number":1,
      "tab_id":"w1:t1","tab_label":"Build helper","title":"Build helper",
      "agent_name":"build-helper","agent_kind":"pi",
      "status":"idle","status_label":"Ready",
      "interactive_ready":true,"launch_pending":false,
      "cwd":"/workspace","focused":true,
      "session_path":"/data/pi-agent/sessions/...jsonl","session_id":"...",
      "model":"ollama/deepseek...",
      "message_revision":"7667:2","message_count":2,
      "preview":"fresh stack works","last_activity":"2026-...Z",
      "last_activity_ms":1760000000000,"created_at":1760000000000,
      "has_session":true,
      "network":{"mode":"allowlist","allow":["example.com"]}
    }]
  }
  ```
- `GET /api/events` → SSE (`text/event-stream`); events named `state` with the full `AppView` JSON.
  An initial event is sent immediately; subsequent events are sent when the polled view changes.
- `GET /api/models` → `{default_provider, default_model, providers:[{provider, api, base_url,
  models:[{id, name}]}], network_backend}`.
- `GET /api/skills` → `{skills:[{id, name, description, path}], skills_dir}`. Library skills are
  discovered recursively from `SKILLS_DIR` (`/data/skills`, bind-mounted from `./skills`); `path` is the skill
  directory inside the shared mount.
- `GET /api/workspaces` → `{workspaces: WorkspaceView[]}`. Each workspace includes `archived: bool`.
- `GET /api/workspaces/{id}/usage?from_ms=&to_ms=&bucket_ms=` → workspace token analytics:
  `{workspace, generated_at, from_ms, to_ms, bucket_ms, totals:{tokens,input,output,cache_read,
  cache_write,requests,agents,used_agents,first_ts,last_ts}, agents:[{chat_id,title,agent_name,
  model,status,tokens,input,output,cache_read,cache_write,requests,first_ts,last_ts}],
  series:[{start,end,iso,tokens,input,output,cache_read,cache_write,requests}], events:[...]}`.
  Usage is parsed from Pi JSONL assistant messages; `bucket_ms` is chosen automatically from the
  requested/observed time span (5m/1h/1d/7d/30d style) and capped to ~400 buckets.

## Workspaces


### Skill template and upload

- `GET /api/skills/template` → downloads `skill-template.zip` containing `my-skill/SKILL.md` and
  `my-skill/scripts/example.sh`.
- `POST /api/skills/upload?save=true|false` with `multipart/form-data` field `file` containing a
  `.zip`, `.tar`, or `.tar.gz` archive. Archives may contain one or more skill folders with
  `SKILL.md`, or a root `SKILL.md` (folder name taken from frontmatter `name`). Unsafe paths,
  symlinks, oversized archives, missing `description`, and unknown formats return `400`.
  - `save=true` extracts each skill into `SKILLS_DIR/<folder>` (replacing an existing folder of the
    same name), making it available to future sessions and `GET /api/skills`.
  - `save=false` extracts each skill into `SESSION_SKILLS_DIR/<upload_id>/<folder>` for the current
    creation only. It is **not** returned by `GET /api/skills`; its id is `<upload_id>/<folder>` and
    is passed in `skills` to `POST /api/chats` or `POST /api/teams` (top-level or per-agent). The
    folder stays readable to Herdr at the same path for the agent's lifetime.
  - Response: `{ok:true, saved:bool, filename, skills:[{id, name, description, path, saved}]}`.

### `GET /api/workspaces/{id}/export?format=md|json`

Downloads all agent conversations in the workspace.

- `format=md` (default) returns `text/markdown` with a section per agent (metadata + full user,
  assistant, thinking, tool-call and tool-result transcript).
- `format=json` returns `application/json` with workspace info and per-agent metadata, session
  summary and structured messages.
- Both set `Content-Disposition: attachment; filename="..."`.

### `POST /api/workspaces/{id}/archive`

Body `{"archived": true}` or `{"archived": false}`. Persists the archive flag in app state; the next
state snapshot marks the workspace `archived: true`, and the sidebar moves it into the collapsible
"Archived workspaces" section. Archived workspaces keep their running agents.

### `DELETE /api/workspaces/{id}`

Closes the Herdr workspace via `workspace.close` (retrying with `close_group: true` if Herdr reports
`workspace_group_close_required`), then removes all chat metadata for its panes, orphaned team
metadata, policy tokens and archive state. Running panes in that workspace are terminated by Herdr.

## Chats

### `POST /api/chats`

```json
{
  "title": "Build helper",
  "name": "optional alias",
  "agent_name": "build-helper",
  "workspace_id": "w1",
  "workspace_label": "New workspace name",
  "cwd": "/workspace",
  "provider": "ollama",
  "model": "deepseek-v4.1-flash:1214-cloud",
  "system_prompt": "You are terse.",
  "skills": ["code-review", "plan-first"],
  "network": { "mode": "allowlist", "allow": ["github.com"] }
}
```

- `title` falls back to `name`, then `"New agent"`, max 80 chars.
- Omit/empty `workspace_id` (or `"__new__"`) to create a new workspace; otherwise a tab is added to
  the existing workspace. `cwd` must be absolute or is resolved under `/workspace`.
- `agent_name` is slugified (`[a-z0-9-]`), made unique against existing agents.
- `provider`/`model` default to server config; `system_prompt` is appended to Pi's prompt.
- `skills`: omit to load **all** discovered library skills; `[]` disables skills (`--no-skills`); a
  non-empty list of library ids/names or uploaded session skill ids (`<upload_id>/<folder>`)
  restricts the agent to exactly those skills. Unknown ids return `400`.
- `network` may be omitted; then `network_policy`/`network_allow` or server defaults are used.
- Returns `{ok, chat_id, workspace_id, tab_id, agent_name, title, created_workspace, network,
  skills}`. `chat_id` is the Herdr pane id. Chat objects from `/api/state` also include `skills`
  (selected skill ids).

### `POST /api/teams`

Create a multi-agent session in one workspace. Body:

```json
{
  "name": "Ship landing page",
  "workspace_id": null,
  "workspace_label": "Landing page",
  "cwd": "/workspace",
  "provider": "ollama",
  "model": "deepseek-v4.1-flash:1214-cloud",
  "network": {"mode": "allowlist", "allow": ["github.com"]},
  "skills": ["code-review", "plan-first"],
  "agents": [
    {"title": "Lead", "agent_name": "lead", "is_master": true,
     "system_prompt": "Coordinate the team and own final delivery."},
    {"title": "Frontend", "agent_name": "frontend",
     "system_prompt": "Own UI files and report results to the master.",
     "skills": ["code-review"]}
  ]
}
```

- 2–16 agents required; exactly one `is_master: true` (if none, the first agent becomes master; more
  than one returns 400).
- Each agent can override `provider`/`model`; otherwise team defaults are used.
- `skills` at the top level applies to all agents (same semantics as `POST /api/chats`); an agent's
  own `skills` array overrides it for that agent. The response includes `skills` per agent.
- Agents get the same network policy (unique proxy token per chat), per-agent `system_prompt`, and
  team env vars. The response returns `{ok, team_id, name, workspace_id, created_workspace,
  master_agent, agents:[{chat_id, pane_id, tab_id, agent_name, title, role, is_master}]}`.
- Team membership/role is included on `GET /api/state` chat objects as `team_id`, `team_name`,
  `team_role` (`"master"` or `"member"`).

### Team coordination endpoints (agent-authenticated)

These endpoints use the shared team token injected as `HERDR_TEAM_TOKEN`; clients send it in
`X-Team-Token`. They are normally called by the `herdr-chat-team.ts` Pi extension.

- `GET /api/team/roster` → `{ok, team_id, team_name, master_agent, agents:[{agent_name, title,
  role, is_master, pane_id, status, status_label}]}`.
- `POST /api/team/message` body `{"from":"lead","to":"helper","text":"..."}`:
  - `to`: teammate `agent_name` (or title/pane id), `"master"`, or `"*"` for all other members.
  - Delivers `[Team message from <from>]\n<text>` via Herdr `agent.prompt` to each target.
  - Returns `{ok, team_id, team_name, from, to, delivered:[{to, pane_id, ok, error?, code?}]}`.
    401 for missing/unknown token, 403 for unknown sender, 404 for unknown target.

### Other chat actions

- `PATCH /api/chats/{id}` body `{title}` → renames Herdr tab and metadata.
- `DELETE /api/chats/{id}` → closes Herdr tab (and its pane) and removes metadata/token.
- `GET /api/chats/{id}/messages` →
  `{chat_id, messages, summary, session_path, has_session, status, status_label, title}`.
  Message shape:
  ```json
  {
    "id": "f2d3fd23", "role": "assistant",
    "timestamp": "2026-12-18T13:34:06.411Z", "timestamp_ms": 1766064846411,
    "text": "Hello", "thinking": "optional", 
    "tool_calls": [{"id":"...","name":"bash","arguments":"{...}"}],
    "tool_call_id": "optional", "tool_name": "optional", "is_error": false,
    "model": "ollama/model", "usage": "↑1246 ↓121 · 1623 tok",
    "stop_reason": "stop"
  }
  ```
  Roles: `user`, `assistant`, `tool`, `system`. Tool messages include the tool name, error flag, and
  output in `text`.
- `POST /api/chats/{id}/messages` body `{text}` → calls Herdr `agent.prompt`. May return 409
  `agent_blocked` if Pi is waiting for input.
- `POST /api/chats/{id}/pause` → `agent.send_keys ["esc"]`.
- `POST /api/chats/{id}/cancel` → `agent.send_keys ["esc"]`, 250 ms wait, `agent.send_keys
  ["ctrl+c"]`.
- `POST /api/chats/{id}/keys` body `{keys: ["enter"]}` → `agent.send_keys`; max 16 keys, each ≤64
  chars, no control characters.
- `GET /api/chats/{id}/terminal?lines=120&source=recent_unwrapped` → `{ok, chat_id, text, lines,
  source}`. `source` ∈ `visible`, `recent`, `recent_unwrapped` (default), `detection`.

## Network policy

- `GET /api/chats/{id}/network` → `{ok?, backend, network:{mode, allow}, proxy_host, proxy_port,
  access_log:[{ts, host, port, allowed, reason, policy, agent, chat_id, token}]}`. The log is
  filtered to that chat's token, newest first.
- `PUT /api/chats/{id}/network` body `{"mode":"allowlist","allow":["github.com"]}` → normalizes,
  persists, rewrites `policies.json`, returns `{ok, chat_id, network}`. Modes: `none`, `allowlist`,
  `unrestricted`.
- `GET /api/network/log?chat_id=w1:p1&limit=100` → `{backend, access_log}`. Without `chat_id`, returns
  recent entries across chats. `limit` is clamped to 1..500.
