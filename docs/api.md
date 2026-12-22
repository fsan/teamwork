# HTTP API

Base URL: `http://localhost:3000`. All request/response bodies are JSON unless noted. Error shape:

```json
{ "error": { "code": "agent_blocked", "message": "..." } }
```

## Interactive API docs

- `GET /docs` (aliases: `/api/docs`, `/swagger`) → self-contained interactive API explorer that loads the
  OpenAPI spec, supports endpoint filtering, and can execute requests (including SSE streams) from the
  browser. It needs no external CDN.
- `GET /api/openapi.json` (aliases: `/openapi.json`, `/swagger.json`) → OpenAPI 3.0.3 specification
  for all REST/SSE endpoints.

Common Roost-derived error codes map to HTTP statuses: `agent_blocked`, `agent_not_ready`,
`agent_not_running` → 409, `*_not_found` → 404,
`roost_unavailable`/timeout → 503, name conflicts/invalid arguments → 409, others → 500.

## Health and state

- `GET /api/health` → `{ok, connected, roost_version, chats, roost_error, network_backend, timestamp}`
- `GET /api/state` → `AppView`:
  ```json
  {
    "connected": true, "error": null, "roost_version": "0.1.0",
    "generated_at": 1760000000000, "network_backend": "egress-proxy",
    "workspaces": [{"id":"w1","label":"Demo","number":1,"focused":true,
      "active_tab_id":"w1:t1","chat_count":1,"cwd":"/workspace","agent_status":"idle"}],
    "chats": [{
      "id":"w1:p1","pane_id":"w1:p1","terminal_id":"term1",
      "workspace_id":"w1","workspace_label":"Demo","workspace_number":1,
      "tab_id":"w1:t1","tab_label":"Build helper","title":"Build helper",
      "agent_name":"build-helper","agent_kind":"pi",
      "status":"idle","status_label":"Ready",
      "interactive_ready":true,"launch_pending":false,
      "exit_reason":null,"exit_output":null,"exit_unexpected":false,"restart_blocked":false,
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
  Use this lightweight stream for workspace/agent status monitoring; for conversation content use the
  per-chat stream below (or fetch `/api/chats/{id}/messages` when `message_revision` changes).
- `GET /api/models` → `{default_provider, default_model, default_model_options, providers:[{id,
  name, provider, api, base_url, ..., models:[{id, name, options}]}], network_backend}`. A provider
  may contain multiple model entries with the same upstream `id` and distinct `name`/`options` to
  define reusable configurations of the same model. Provider templates and default selections can be
  seeded from the deploy-mounted `PROVIDERS_CONFIG_FILE` (`config/providers.json`, supporting
  `${VAR}` / `${VAR:-fallback}` placeholders) and managed at runtime through `/api/providers` and
  `/api/settings`.
- `GET /api/skills` → `{skills:[{id, name, description, path}], skills_dir, user_skills_dir, query,
  include_session}`. Library skills are discovered recursively from `USER_SKILLS_DIR`
  (`/data/user-skills`, bind-mounted from the git-ignored `./user-skills`) and the read-only
  built-in `SKILLS_DIR` (`/data/skills`, bind-mounted from `./skills`); user skills take precedence
  on id conflicts, and `path` is the skill directory inside its mount. Optional query parameters:
  `q=<text>` filters/ranks skills (case-insensitive substring and fuzzy subsequence over id, name,
  description), `id=<id|name>` returns a single matching skill, and `include_session=true` also
  returns session-only uploads (with `source: "session"`, `session_only: true`) alongside library
  skills (`source: "library"`). Session-only uploaded skills are not listed by default.
- `POST /api/skills` body `{"name": "my-skill", "description": "When to use it",
  "content": "# Optional markdown body", "overwrite": false}` → creates a user library skill directory
  `USER_SKILLS_DIR/<sanitized-name>/SKILL.md` (`description` required; `content`/`body` optional) and
  returns `{ok, skill:{id, name, description, path}}`. Existing skills return `409` unless
  `overwrite: true` (only `SKILL.md` is replaced; other files in the folder are kept).
- `DELETE /api/skills?id=<id>` → removes a user skill directory from `USER_SKILLS_DIR` and returns
  `{ok, id}`. Only skills currently returned by `GET /api/skills` can be deleted; the path is
  canonicalized and must stay inside `USER_SKILLS_DIR` (otherwise `400`); unknown ids return `404`
  and built-in skills are versioned/read-only and return `400` if targeted. Existing chats keep
  their per-agent runtime copies.

### Settings and templates

- `GET /api/settings` → effective defaults and stored overrides:
  ```json
  {
    "defaults": {
      "provider": "ollama",
      "model": "deepseek-v4.1-flash:1214-cloud",
      "cwd": "/workspace",
      "network_policy": "allowlist",
      "network_allow": []
    },
    "overrides": {
      "default_provider": "ollama",
      "default_model": "deepseek-v4.1-flash:1214-cloud",
      "default_cwd": "/workspace",
      "default_network_policy": "allowlist",
      "default_network_allow": ["github.com"]
    },
    "skills_dir": "/data/skills"
  }
  ```
  `defaults` is the effective value used for new chats/teams (`overrides` when set, otherwise the
  server's `Config`/`.env` defaults); `overrides` contains only the stored app-state fields.
- `PUT /api/settings` body `{"defaults": {"provider": "...", "model": "...", "cwd": "/workspace",
  "network_policy": "allowlist", "network_allow": ["github.com"]}}` (all fields optional; omitted
  fields are unchanged). Empty provider/model/cwd/network_policy strings clear that override so the
  environment default applies again; `cwd` must be absolute; `network_allow` is normalized and
  de-duplicated. Returns the same shape as `GET /api/settings`.
- `GET /api/templates?kind=chat|team` → `{templates:[{id, name, kind, data, created_at,
  updated_at}]}` sorted by most recently updated. `kind` is optional; without it all templates are
  returned.
- `POST /api/templates` body `{"name": "My team", "kind": "team", "data": {...}}`. `name` is
  required (max 80 chars), `kind` must be `"chat"` or `"team"`, and `data` must be a JSON object.
  Saving an existing `(kind, name)` case-insensitively updates its `data` and `updated_at` in place;
  otherwise a new `tpl_<uuid>` is created. Returns `{ok, template}`.
  - Chat template `data` (stored by the UI): `title, cwd, provider, model, agent_name,
    system_prompt, skills, skill_tools, allow_skill_tools, network:{mode, allow}, limits:{max_execution_secs,
    max_input_tokens, max_output_tokens}`.
  - Team template `data`: `name, cwd, provider, model, network, skills, skill_tools, allow_skill_tools,
    limits:{...}, agents:[{title, agent_name, system_prompt, is_master}]`.
- `DELETE /api/templates/{id}` → deletes a template and returns `{ok, id}`; `404` if not found.
- `GET /api/workspaces` → `{workspaces: WorkspaceView[]}`. Each workspace includes `archived: bool`.
- `GET /api/workspaces/{id}/usage?from_ms=&to_ms=&bucket_ms=` → workspace token analytics:
  `{scope:"workspace", scope_id, scope_label, workspace, generated_at, from_ms, to_ms, bucket_ms,
  totals:{tokens,input,output,cache_read,cache_write,requests,agents,used_agents,first_ts,last_ts},
  standalone:{...same totals...}, teams:[{team_id,name,workspace_id,tokens,input,output,cache_read,
  cache_write,requests,agents,used_agents,first_ts,last_ts}], agents:[{chat_id,pane_id,title,
  agent_name,workspace_id,team_id,team_name,team_role,model,status,tokens,input,output,cache_read,
  cache_write,requests,first_ts,last_ts}], series:[{start,end,iso,tokens,input,output,cache_read,
  cache_write,requests}], events:[{ts,iso,chat_id,title,agent_name,team_id,team_name,team_role,...}]}`.
  `teams` and `standalone` partition every workspace agent so team and ungrouped numbers are not
  mixed with workspace totals.
- `GET /api/teams/{id}/usage?from_ms=&to_ms=&bucket_ms=` → same payload shape with
  `scope:"team"`, `team:{id,name,workspace_id,master_agent}`, and only that team's agents in
  `totals`, `agents`, `series`, and `events`.
- `GET /api/chats/{id}/usage?from_ms=&to_ms=&bucket_ms=` → same payload shape with
  `scope:"agent"`, `chat:{...}`, and only that agent's usage in `totals`, `agents`, `series`,
  and `events` (plus `team_id`/`team_name`/`team_role` metadata).
  Usage is parsed from Pi JSONL assistant messages; `bucket_ms` is chosen automatically from the
  requested/observed time span (5m/1h/1d/7d/30d style) and capped to ~400 buckets.

## Workspaces


### Skill template and upload

- `GET /api/skills/template` → downloads `skill-template.zip` containing `my-skill/SKILL.md`
  (`0644`) and `my-skill/scripts/example.sh` (`0755`).
- `POST /api/skills/upload?save=true|false` with `multipart/form-data` field `file` containing a
  `.zip`, `.tar`, or `.tar.gz` archive. Archives may contain one or more skill folders with
  `SKILL.md`, or a root `SKILL.md` (folder name taken from frontmatter `name`). Unsafe paths,
  symlinks, oversized archives, missing `description`, and unknown formats return `400`. Executable
  mode bits from the archive are preserved in the stored copy.
  - `save=true` extracts each skill into `USER_SKILLS_DIR/<folder>` (replacing an existing folder of
    the same name), making it available to future sessions and `GET /api/skills`. Built-in
    `SKILLS_DIR` skills are never modified by uploads.
  - `save=false` extracts each skill into `SESSION_SKILLS_DIR/<upload_id>/<folder>` for the current
    creation only. It is **not** returned by `GET /api/skills`; its id is `<upload_id>/<folder>` and
    is passed in `skills` to `POST /api/chats` or `POST /api/teams` (top-level or per-agent). The
    agent reads it through its per-agent runtime copy under `/data/agent-skills/` (Roost does not
    mount the session or library directories).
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

Closes the Roost workspace via `workspace.close` (retrying with `close_group: true` if Roost reports
`workspace_group_close_required`), then removes all chat metadata for its panes, orphaned team
metadata, policy tokens and archive state. Running panes in that workspace are terminated by Roost.

## Chats and teams

- `GET /api/chats?workspace_id=&team_id=&status=&q=` → `{chats: ChatView[]}`. Filters by workspace,
  team, status (`starting|working|blocked|idle|done|exited`), and case-insensitive search across title,
  agent name, workspace, cwd, model, preview, and id. Without query parameters returns all chats.
- `GET /api/chats/{id}` → `{chat: ChatView}` for a single running chat/agent.
- `GET /api/teams?workspace_id=&q=` → `{teams:[{id, name, workspace_id, created_at, master_agent,
  agents:[{chat_id, pane_id, agent_name, title, role, is_master, status, status_label}]}]}`,
  newest first. Team tokens are never returned.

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
  "skill_tools": ["code-review"],
  "allow_skill_tools": true,
  "network": { "mode": "allowlist", "allow": ["github.com"] },
  "limits": {
    "max_execution_secs": null,
    "max_input_tokens": null,
    "max_output_tokens": null
  }
}
```

- `title` falls back to `name`, then `"New agent"`, max 80 chars.
- Omit/empty `workspace_id` (or `"__new__"`) to create a new workspace; otherwise a tab is added to
  the existing workspace. `cwd` must be absolute or is resolved under `/workspace`.
- `agent_name` is slugified (`[a-z0-9-]`), made unique against existing agents.
- `provider`/`model`/`cwd` and the network policy default to the effective app **Settings**
  (`GET /api/settings`), falling back to the server's `Config`/`.env`; `system_prompt` is appended
  to Pi's prompt.
- `skills`: omitted or `[]` adds **no** skills (`--no-skills`); a non-empty list of library
  ids/names or uploaded session skill ids (`<upload_id>/<folder>`) restricts the agent to exactly
  those skills. Unknown ids return `400`.
- `skill_tools` (array of selected skill ids, default `[]`): per-skill tool policy. Only listed
  skills keep executable bits and may run bundled binaries/scripts; all other selected skills are
  copied read-only and their runtime directories are blocked by the `stormo-skill-tools` Pi
  extension. The legacy boolean `allow_skill_tools` is still accepted (`true` enables tools for all
  selected skills) and returned as `true` when at least one skill has tools enabled. See
  [Skill tool execution policy](#skill-tool-execution-policy).
- `network` may be omitted; then `network_policy`/`network_allow` or server defaults are used.
- `limits` is optional and off by default: `max_execution_secs` (active execution time while
  working/starting; idle, paused, and blocked time do not count), `max_input_tokens`, and
  `max_output_tokens` (cumulative Pi usage records). Null, omitted, or `0` disables a field.
  When a limit is reached the app interrupts the agent, marks `limit_hit` (`{kind, limit,
  observed, triggered_at}`), sets `restore_state: "canceled"`, and rejects further messages,
  resumes, and team messages with `409 limit_reached`.
- Returns `{ok, chat_id, workspace_id, tab_id, agent_name, title, created_workspace, network,
  skills, skill_tools, allow_skill_tools, limits}`. `chat_id` is the Roost pane id. Chat objects from
  `/api/state` also include `skills`, `skill_tools`, `allow_skill_tools`, `limits`, `execution_ms`,
  `input_tokens`, `output_tokens`, and `limit_hit`.

### `POST /api/teams/plan`

Draft a team configuration using the configured LLM (via the internal `model-relay`). This does not
create any Roost workspace, tab, or agent; it returns an editable proposal for the UI wizard, which
fills the New team modal so the user can review/adapt and then submit `POST /api/teams`.

Body:

```json
{
  "task": "Build a responsive landing page and test it on mobile",
  "max_agents": 4,
  "provider": "ollama",
  "model": "deepseek-v4.1-flash:1214-cloud",
  "network": {"mode": "allowlist", "allow": ["github.com"]}
}
```

- `task` is required (max 4000 chars). `max_agents` defaults to `4` and is clamped to 2–16.
- `provider`/`model`/`network` are optional; omitted values come from effective **Settings**.
- The planner sees the library + session skill catalogue and may only select those skill ids. It is
  prompted to follow least-privilege permissions (prefer `network.mode: "none"`; only allow needed
  hosts; `skill_tools: []` unless a specifically selected skill needs its bundled executables).
- The response is normalized and validated server-side (2–`max_agents` agents, exactly one master,
  unique `agent_name` slugs, known skill ids, normalized network hosts):
  ```json
  {
    "ok": true,
    "provider": "ollama",
    "model": "deepseek-v4.1-flash:1214-cloud",
    "max_agents": 4,
    "proposal": {
      "name": "Landing page team",
      "summary": "A lead coordinates design, implementation and mobile checks.",
      "network": {"mode": "allowlist", "allow": ["github.com", "npmjs.org"]},
      "skills": ["code-review"],
      "skill_tools": [],
      "allow_skill_tools": false,
      "agents": [
        {"title": "Lead", "agent_name": "lead", "is_master": true, "role": "master",
         "system_prompt": "Coordinate the work..."},
        {"title": "Frontend", "agent_name": "frontend", "is_master": false, "role": "member",
         "system_prompt": "Own UI files..."}
      ]
    }
  }
  ```
- Returns `400` when `task` is empty or no model is configured; `502` (`team_plan_failed` /
  `team_plan_invalid`) if the LLM endpoint fails or does not return usable JSON.
- The app calls `LLM_BASE_URL` (default `http://model-relay:18999/v1`) `/chat/completions` with
  `LLM_API_KEY`; `LLM_PLAN_TIMEOUT_SECS` (default `90`) bounds the request.

### `POST /api/teams`

Create a multi-agent session in one workspace. Body:

```json
{
  "name": "Ship landing page",
  "workspace_id": null,
  "workspace_label": "Landing page",
  "cwd": "/workspace",
  "prompt": "Build a responsive landing page and test it on mobile",
  "provider": "ollama",
  "model": "deepseek-v4.1-flash:1214-cloud",
  "network": {"mode": "allowlist", "allow": ["github.com"]},
  "skills": ["code-review", "plan-first"],
  "skill_tools": ["code-review"],
  "allow_skill_tools": true,
  "max_spawned_agents": 4,
  "limits": {
    "max_execution_secs": null,
    "max_input_tokens": null,
    "max_output_tokens": null
  },
  "agents": [
    {"title": "Lead", "agent_name": "lead", "is_master": true,
     "system_prompt": "Coordinate the team and own final delivery."},
    {"title": "Frontend", "agent_name": "frontend",
     "system_prompt": "Own UI files and report results to the master.",
     "skills": ["code-review"],
     "skill_tools": ["code-review"],
     "allow_skill_tools": true}
  ]
}
```

- 2–16 agents required; exactly one `is_master: true` (if none, the first agent becomes master; more
  than one returns 400).
- Each agent can override `provider`/`model`; otherwise team defaults are used.
- `provider`/`model`/`cwd` and network defaults come from effective **Settings** unless provided
  on the request.
- `skills` at the top level applies to all agents (same semantics as `POST /api/chats`: omitted/`[]`
  means no skills); an agent's own `skills` array overrides it for that agent. The response includes
  `skills` per agent.
- `skill_tools` at the top level applies to all agents (default `[]`); an agent's own `skill_tools`
  overrides it for that agent. The legacy boolean `allow_skill_tools` enables tools for all selected
  skills when `skill_tools` is not provided. Each agent gets its own runtime skill copy under
  `/data/agent-skills/<agent-name>/` with per-skill permissions and policy. Responses include
  `skill_tools` and the derived `allow_skill_tools` per agent.
- `max_spawned_agents` (0–16, default `0`) enables the built-in `team-management` skill for the
  master/leader when greater than zero. The app ensures the skill is in the master's skill set and
  also adds it to the team skill defaults. The leader can then spawn and manage up to that many live
  extra agents via the agent-authenticated team-management endpoints below. Removing a spawned agent
  frees a slot; the team-wide 16-member cap still applies.
- `limits` is optional and off by default; when set it applies to **each agent** in the team
  (same fields and enforcement semantics as `POST /api/chats`). Newly added team agents inherit
  the team's limits.
- `prompt` is optional (max 4000 chars) and stores the team-wizard task description with the
  team settings so it is returned by `GET /api/teams/{id}` and can be reused when editing or
  duplicating the team.
- Agents get the same network policy (unique proxy token per chat), per-agent `system_prompt`, and
  team env vars. The response returns `{ok, team_id, name, workspace_id, created_workspace,
  master_agent, agents:[{chat_id, pane_id, tab_id, agent_name, title, role, is_master}],
  prompt, network, limits}`.
- Team membership/role is included on `GET /api/state` chat objects as `team_id`, `team_name`,
  `team_role` (`"master"` or `"member"`).

### `POST /api/teams/{id}/agents`

Add a member to an existing team, including one that is already running. The app creates a new
tab/pane in the team's workspace, prepares the agent's skill runtime copy, starts Pi with the team's
shared token and network policy, and persists a `ChatMeta` with `team_id`/`team_role: "member"`.
The new agent receives an updated team roster in its context; existing members can call
`team_roster` to see it immediately.

Body (same shape as an agent in `POST /api/teams`; `title` is required):

```json
{
  "title": "Reviewer",
  "agent_name": "reviewer",
  "system_prompt": "Review changes and report issues to the master.",
  "provider": "ollama",
  "model": "deepseek-v4.1-flash:1214-cloud",
  "skills": ["code-review"],
  "skill_tools": [],
  "allow_skill_tools": false
}
```

- A team can have at most 16 members; adding beyond that returns `400`.
- Added agents always join as `member` (sending `is_master`/`master: true` returns `400`).
- `provider`/`model` default to effective **Settings**; `skills` follow `POST /api/chats` semantics
  (omitted/`[]` means no skills). `cwd` and the network policy are inherited from the team and its
  existing members. Execution limits are inherited from the team's `TeamMeta.limits`.
- Returns `{ok, team_id, team_name, chat_id, pane_id, tab_id, agent_name, title, role, is_master,
  skills, skill_tools, allow_skill_tools, agent:{...same fields...}}`.

### `DELETE /api/teams/{id}/agents/{chat_id}`

Remove an agent from a running team. Closes its Roost tab/pane, removes its runtime skill copy and
upload scratch data, and deletes its `ChatMeta`, while the other team members keep running.

- If the removed agent was the master, the oldest remaining member is promoted to `master` and the
  response reports it.
- The last remaining agent cannot be removed (`400`); close the chat/team instead.
- Returns `{ok, team_id, team_name, removed_chat_id, promoted, promoted_chat_id,
  promoted_agent_name}` where `promoted` is `{chat_id, pane_id, agent_name, is_master, role}` or
  `null`.
- `DELETE /api/chats/{id}` on a team member performs the same cleanup and master promotion.

### Team coordination endpoints (agent-authenticated)

These endpoints use the shared team token injected as `STORMO_TEAM_TOKEN`; clients send it in
`X-Team-Token`. They are normally called by the `stormo-team.ts` Pi extension.

- `GET /api/team/roster` → `{ok, team_id, team_name, master_agent, management:{enabled, skill,
  max_spawned_agents, spawned_count, remaining_spawns}, agents:[{agent_name, title, role, is_master,
  pane_id, spawned_by, status, status_label}]}`. `spawned_by` is set only for agents created through
  the leader management API.
- `POST /api/team/agents` body `{"from":"lead","title":"Reviewer","agent_name":"reviewer",
  "system_prompt":"...","provider?":"...","model?":"...","skills?":[...],"skill_tools?":[...],"allow_skill_tools?":false}`
  — spawn a new team member as the current master/leader (requires the `team-management` skill and
  `max_spawned_agents > 0`). Omitted `skills`/`skill_tools`/`allow_skill_tools` inherit the team defaults; the new
  agent inherits the team workspace, network policy, limits, and cwd, and starts in a new tab. Returns
  `{ok, team_id, team_name, chat_id, pane_id, tab_id, agent_name, title, role, is_master,
  spawned_by, skills, skill_tools, allow_skill_tools, limits, max_spawned_agents, spawned_count,
  remaining_spawns, agent:{...}}`. Non-master callers get `403 team_manager_only`; disabled
  management gets `403 team_management_disabled`; the cap returns `409 spawn_limit_reached`.
- `POST /api/team/agents/{target}/action` body `{"from":"lead","action":"interrupt|pause|stop|resume|remove"}`
  — manage one agent created by the leader (`target` is agent name, title, or chat/pane id). Only
  agents with `spawned_by` set can be targeted (`403 agent_not_manager_spawned` otherwise), and the
  current master cannot target itself. `interrupt` sends `Esc`; `pause` sends `Esc` and marks the
  agent paused (`restore_state: "interrupted"`); `stop` sends `Esc` + `Ctrl+C` and marks it canceled;
  `resume` sends `Continue` and marks it active; `remove` closes its tab/pane and deletes it (freeing
  a spawn slot) using the same cleanup/response as `DELETE /api/teams/{id}/agents/{chat_id}`.
- `POST /api/team/message` body `{"from":"lead","to":"helper","text":"..."}`:
  - `to`: teammate `agent_name` (or title/pane id), `"master"`, or `"*"` for all other members.
  - Delivers `[Team message from <from>]\n<text>` via Roost `agent.prompt` to each target.
  - Returns `{ok, team_id, team_name, from, to, delivered:[{to, pane_id, ok, error?, code?}]}`.
    401 for missing/unknown token, 403 for unknown sender, 404 for unknown target.

### Skill tool execution policy

- Runtime skill copies are stored under `AGENT_SKILLS_DIR/<agent-name>/<skill>/`
  (`/data/agent-skills/...`), mounted read-only in the `roost` container. The library (`./skills` ->
  `/data/skills`) and session volume (`session-skills` -> `/data/session-skills`) are only mounted in
  `app`, so agents cannot reach original files with execute bits.
- Per selected skill: if its id is in `skill_tools`, executable files are `0755`, non-executable
  data stays `0644`, and ELF/`#!` files are made executable even if the archive lost Unix modes.
  Otherwise regular files are `0644` (no execute/setuid/setgid/sticky bits) and directories stay
  `0755` for traversal/reading `SKILL.md`; that skill's runtime directory is added to
  `blocked_dirs`.
- The `stormo-skill-tools.ts` extension adds a policy note whenever any selected skill has tools
  disabled and blocks `bash` tool calls that execute, copy, or modify files in disabled skill
  directories (plus the protected library/session roots). Skills enabled via `skill_tools` remain
  runnable, and reading instructions/normal project commands remain allowed.
- The app writes `.stormo-skill-policy.json` in the agent runtime directory and the extension reads
  it live on each turn/tool call, so editing `skill_tools` or skills applies to an existing
  agent after resuming without restarting Pi.
- Deleting a chat/workspace removes its `/data/agent-skills/<agent-name>/` runtime directory.
- **SELinux / stronger isolation:** SELinux is not used here: it is a host-level MAC system,
  unavailable/unsupported in typical Docker Desktop setups, and labels cannot be chosen dynamically
  per chat inside a single shared `roost` container. The permission stripping, read-only mount,
  hidden originals, and Pi bash guard are practical app-level controls, but a determined root agent
  could still copy a binary to `/workspace` and chmod it, or inspect another agent's runtime copy.
  For untrusted/hostile skills use a real execution boundary. See
  `docs/network-policy.md#sandboxing-skill-code-open-shell-seccomp-noexec-landlock` for a comparison
  of OpenShell, seccomp, noexec, Landlock, and per-agent containers.

### Other chat actions

- `PATCH /api/chats/{id}` body `{title?, agent_name?, provider?, model?, cwd?, system_prompt?, skills?, skill_tools?, allow_skill_tools?, network?, limits?}`
  → updates the chat's name or settings (title renames the Roost tab; network/limits/title apply live,
  skills refresh the runtime copy, and provider/model/cwd/system_prompt are stored for the chat and
  future restores). Also available as `Edit settings` in the chat/team context menu.
- `DELETE /api/chats/{id}` → closes Roost tab (and its pane) and removes metadata/token.
- `GET /api/chats/{id}/messages` →
  `{chat_id, chat, messages, message_revision, message_count, summary, session_path, has_session,
  status, status_label, title}`. `chat` is the current `ChatView`; `message_revision` changes when
  the Pi session file changes. Message shape:
  ```json
  {
    "id": "f2d3fd23", "role": "assistant",
    "timestamp": "2026-12-18T13:34:06.411Z", "timestamp_ms": 1766064846411,
    "text": "Hello", "thinking": "optional", 
    "tool_calls": [{"id":"...","name":"bash","arguments":"{...}"}],
    "images": [{"mime_type":"image/png", "url":"/api/chats/.../attachments/.../0", "name":"red.png"}],
    "tool_call_id": "optional", "tool_name": "optional", "is_error": false,
    "model": "ollama/model", "usage": "↑1246 ↓121 · 1623 tok",
    "stop_reason": "stop"
  }
  ```
  Roles: `user`, `assistant`, `tool`, `system`. Tool messages include the tool name, error flag, and
  output in `text`. `images` is omitted when empty; each entry has `mime_type` plus either
  `data` (base64 image block from Pi's session, e.g. a `read` tool result) or `url` (user upload
  served by the attachment endpoint). User attachment markers embedded in the prompt are removed
  from `text` and replaced with attachment `images`.
- `POST /api/chats/{id}/messages` body `{text, attachments?}` → calls Roost `agent.prompt`. May
  return 409 `agent_blocked` if Pi is waiting for input. If the chat is `exited`, Stormo first
  relaunches the agent in its pane and prefixes the prompt with the exit cause and guidance to
  avoid repeating it, followed by the user's message. `text` may be empty when `attachments` is
  non-empty. Each attachment is `{filename, mime_type, data_base64}`; up to 8 images per message,
  max 10 MB decoded each, MIME restricted to PNG/JPEG/GIF/WebP/BMP/AVIF (sniffed and validated). Files
  are stored under `/workspace/.stormo-uploads/<chat>/` and the prompt includes their absolute
  paths for Pi's `read` tool plus an internal HTML marker. Response adds `attachments: <count>`.
  Invalid base64/MIME returns `400`; oversized returns `413`.
- `GET /api/chats/{id}/attachments/{group}/{index}` → streams the stored image with its
  `Content-Type` and `Cache-Control: private, max-age=3600`.
- `GET /api/chats/{id}/files?path=` → lists files and folders in the session's workspace
  directory (its `cwd`, constrained to `/workspace`). Paths are relative to that directory; entries
  include `name`, `path`, `is_dir`, `size`, and `modified_ms`. Path traversal and symlink escapes
  are rejected after canonicalization.
- `GET /api/chats/{id}/files/content?path=...` → serves a regular file inline for viewing in a
  new tab (`Content-Disposition: inline`). Raster images use their image MIME type; common text and
  source extensions are served as `text/plain; charset=utf-8`; everything else is
  `application/octet-stream`. Size cap 50 MB (`413`).
- `GET /api/chats/{id}/files/download?path=...` → downloads a regular file as an attachment
  (`Content-Disposition: attachment`, no-store). Size cap 200 MB (`413`).
- `GET /api/chats/{id}/files/archive?path=...` → zips a folder (default: session workspace root)
  and returns it as an attachment. Symlinks are skipped; capped at 2000 files / 200 MB (`413`).
- `GET /api/chats/{id}/workspace-image?path=/workspace/file.png` → serves an image from inside the
  workspace root for markdown image rendering. The path is canonicalized and must remain under the
  workspace (`400` otherwise); missing/non-image files return `404`/`400`; size cap 25 MB (`413`).
- `POST /api/chats/{id}/pause` → `agent.send_keys ["esc"]`, marks the chat interrupted.
- `POST /api/chats/{id}/resume` → sends `Continue` and marks the chat active again. For an
  `exited` chat it first relaunches the agent and includes the crash cause in the prompt.
  Agents whose active run was interrupted by an external stop/restart are detected on
  startup, marked `restore_state: "interrupted"`, and automatically resumed via
  `agent.prompt "Continue"` once Roost restores the pane; killed/exited agents are relaunched
  and resumed automatically with their exit cause. Manual resume remains available if the
  automatic attempt cannot complete or was paused after repeated crashes.
- `GET /api/teams/{id}` → `{team:{id, name, workspace_id, provider, model, cwd, prompt, network,
  skills, skill_tools, allow_skill_tools, limits, max_spawned_agents, management:{enabled, skill,
  max_spawned_agents, spawned_count, remaining_spawns}, master_agent, agents:[{chat_id, pane_id,
  agent_name, title, role, is_master, spawned_by, provider, model, system_prompt, skills,
  skill_tools, allow_skill_tools, status, status_label}]}}` —
  full team configuration used to prefill `New team from this configuration` and `Edit settings`.
- `PATCH /api/teams/{id}` body `{name?, provider?, model?, cwd?, prompt?, network?, skills?,
  skill_tools?, allow_skill_tools?, max_spawned_agents?, limits?, agents?:[{chat_id?, title?,
  agent_name?, system_prompt?, is_master?, provider?, model?, skills?, skill_tools?,
  allow_skill_tools?}]}` → updates team
  settings and existing member settings/roles, returning `{ok, team_id, team}`. An empty `prompt`
  clears the saved task description. Member rows are matched by `chat_id` (preferred), `agent_name`,
  or `title`. Setting `max_spawned_agents` above zero ensures the master has the `team-management`
  skill; zero disables leader agent management.
- `POST /api/teams/{id}/pause` → pauses every agent in the team (`Esc`).
- `POST /api/teams/{id}/resume` → resumes the team's paused/stopped agents
  (`restore_state: "interrupted"`, idle agents with a session, or `exited` agents, which are
  relaunched with their exit cause first). Active team agents interrupted by an external
  restart are also resumed automatically.
- `GET /api/chats/{id}/events` → per-chat SSE (`text/event-stream`) for real-time conversation
  monitoring. Events:
  - `snapshot` (initial): same JSON payload as `GET /api/chats/{id}/messages`; SSE `id:` is
    `message_revision`.
  - `chat`: chat metadata/status changed (including renames, pause/blocked transitions, network or
    skill changes); payload `{chat_id, chat}`.
  - `messages`: the conversation changed (new/updated messages); payload matches
    `GET /api/chats/{id}/messages`, SSE `id:` is the new `message_revision`.
  - `state`: Roost disconnected (`{chat_id, connected:false, error}`); stream stays open and will
    emit `chat`/`messages` after reconnect.
  - `deleted`: the chat/workspace was closed/removed; the stream ends.
  Keep-alive comments are sent every 15 s. SSE is used instead of WebSockets because monitoring is
  server→client one-way, works over plain HTTP/proxies, and automatically reconnects; clients can
  send messages with ordinary `POST` requests. On reconnect, use the initial `snapshot` (or compare
  `message_revision`/message ids) to resynchronize.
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
