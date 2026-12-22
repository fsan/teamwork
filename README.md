# Stormo

> **Stormo** is Italian for a flock of starlings — a murmuration.

A Rust web application that gives you a Telegram/WhatsApp-Web style chat UI over **Roost**, an
in-house terminal multiplexer and agent coordinator (crate in `roost/`) managing multiple
[Pi coding agent](https://github.com/earendil-works/pi-coding-agent) sessions.

Create agents, chat with them, watch their tool use and streamed responses, interrupt or cancel a
run, send raw keys when an agent is blocked, inspect its live terminal, rename/close chats, and
control **each agent's internet access independently** through an allowlist-enforcing egress proxy.

You can also create **multi-agent teams**: one session with several Pi agents in togglable panes,
per-agent system prompts, a designated **master/main agent**, and built-in `team_message` /
`team_roster` tools so agents can coordinate with each other. In the sidebar, each team is a parent
item with its agents nested underneath; clicking the team item shows all panes and expands the team,
while clicking a nested agent targets that member. Team panes can be shown/hidden, double-clicked to
focus one pane, restored to the original layout, reordered by drag-and-drop, and arranged with
selectable layout presets (auto grid, lead left, lead top, stacked); the layout is remembered per
team in the browser. Agents get deterministic, cached SVG bird avatars with
different breeds (owl, cardinal, blue jay, parrot, penguin, robin, starling, eagle, and more),
per-agent colors and clothing accessories (glasses, hats, scarves, bowties, bandanas, headphones,
and a tie for the team lead). The application logo is an SVG flock of starlings.

Creation modals support **saved agent and team templates**, **settings** (defaults for new agents
and skill-library management), and **image attachments** (PNG, JPEG, GIF, WebP, BMP, AVIF) that
both the user and agents can view in the conversation. Each agent chat can switch between properly
rendered **Markdown** (headings, lists, task lists, code blocks, blockquotes, tables, links, inline
images, bold/italic/strikethrough) and **plain text**; the toggle is in the chat header and in each
team pane header, and the choice is remembered per agent in browser localStorage. Pi's **skills** are supported out of the box:
skills live in `./skills/` (mounted at `/data/skills` in the app), can be downloaded as a template or
uploaded as `.zip`/`.tar`/`.tar.gz`, and the creation UI offers a fuzzy-searchable, folder-style
picker that starts with **no skills selected**. Each agent/team also has a flag controlling whether
bundled skill binaries/scripts may execute.

Everything runs with Docker Compose:

| Service | Purpose |
| --- | --- |
| `app` | Rust (Axum) web server + API + static chat UI. Port **3000** on the host. |
| `roost` | Roost server and the Pi agent PTYs it manages. Talks to `app` over a Unix socket. |
| `egress-proxy` | Token-authenticated HTTP/HTTPS proxy enforcing per-chat internet policies. |
| `model-relay` | Forwards Pi's model API calls to your LLM endpoint (Ollama by default). |

```
 Browser ──HTTP/SSE──▶ app ──Roost socket API──▶ roost (Pi agents in PTY panes)
                        │                                │
                        │ writes policies.json           ├─ model calls ─▶ model-relay ─▶ Ollama/LLM
                        ▼                                └─ internet via authenticated proxy
                  egress-proxy ◀──────────────────────────────┘
                        │  allow / deny per chat token, logs every decision
                        ▼
                   (public internet, or nowhere)
```

The `roost` container sits on an **internal** Docker network: agents have no direct route or DNS to
the internet. Their `HTTP_PROXY`/`HTTPS_PROXY` point at `egress-proxy` with a per-chat token, so the
proxy is the only way out and every request is evaluated against that chat's policy.

## Quick start

Requirements: Docker with Compose v2 (`docker compose`), `make`, and an OpenAI-compatible LLM
endpoint reachable from the Docker host (Ollama is the default).

```bash
cp .env.example .env        # optional — edit LLM settings for your environment
make build                  # build all four images
make serve                  # start the stack in the background
```

Open **http://localhost:3000**.

`make serve` builds if needed and runs `docker compose up -d`. Other targets:

```bash
make ps       # service status
make logs     # follow logs
make restart  # restart the stack
make down     # stop and remove containers (volumes are kept)
make clean    # stop and remove containers, volumes and local images
```

`make clear`/`make clean` deletes Docker volumes (chats, teams, settings, sessions, skills, agent
state), but **not** host bind-mounted files: `./workspace`, `./skills`, `./user-skills`, and
`./config` survive. Old workspace folders in `./workspace` therefore remain on disk after a clear;
agents no longer see sibling folders once each workspace has its own cwd folder (see the sandbox
notes below), but remove old `./workspace/...` folders manually if you want an empty host workspace.

### Connecting a model

By default `model-relay` forwards to `http://host.docker.internal:11434` (a local Ollama). If that
hostname/port is unreachable it automatically falls back to the Docker host gateway
(`docker-host`, mapped via `extra_hosts: docker-host:host-gateway`, and `172.17.0.1:11434`), so it
works both with Docker Desktop and plain Linux Docker. To use a different model or endpoint, edit
`.env` (see `.env.example`):

```dotenv
LLM_PROVIDER=ollama
LLM_MODEL=deepseek-v4.1-flash:1214-cloud
LLM_API=openai-completions
LLM_API_KEY=ollama
LLM_BASE_URL=http://model-relay:18999/v1   # URL Pi agents use (inside the Docker network)
LLM_UPSTREAM_URL=http://host.docker.internal:11434  # URL model-relay forwards to
LLM_CONTEXT_WINDOW=262144
LLM_PLAN_TIMEOUT_SECS=90  # Team wizard planner timeout in the app container
```

Pi's `models.json` is generated by the app from the configured **provider templates** and written to
the shared `pi-agent` volume, while `model-relay` reads the generated route table to forward each
template's requests to its upstream base URL. Providers, models and default selections can be defined
in two places:

1. **Declarative deploy configuration** — `config/providers.json` is bind-mounted read-only at
   `/config/providers.json` (override with `PROVIDERS_CONFIG_FILE`). It ships with Ollama, OpenAI and
   Amazon Bedrock templates and supports `${VAR}` / `${VAR:-fallback}` placeholders for environment
   values. It also declares default provider/model selections. On startup Stormo merges the file into
   app state: missing providers/models are added, while existing providers/models edited in the UI are
   preserved.
2. **UI** — open **Settings (⚙) → Provider / model templates** to add, edit or remove provider
   templates and their models, stored in app state. Each template has a provider ID, API type, base
   URL, optional API key/secret (`$ENV` or `!command` supported), environment variables (e.g.
   `AWS_REGION`), compatibility JSON and a model list with per-model options (thinking level, context
   window, max tokens, reasoning/image capability, temperature, top-p and advanced Pi model JSON).

To reuse the **same upstream model with different configurations** (for example a “Creative” preset
with high temperature and a “Precise” preset with low temperature), add multiple model entries with
the same Model ID but distinct Configuration names and options. Each entry appears as a separate
selectable node in the model tree/picker; selecting it stores its options with the agent or team and
Stormo creates a deterministic Pi provider alias when model-level options differ from the canonical
entry. The **Defaults for new agents and teams** section also selects the default provider template,
model and model options. Every chat and team agent can override the provider template, model and
model options; per-agent model-level options produce a deterministic Pi provider alias while thinking
level is passed via `--thinking`. Agent/team/settings dialogs use a provider → model tree picker with
fuzzy search, showing each model configuration and its option summary.

`LLM_SUPPORTS_IMAGES` (default `1`) sets the seeded Ollama model input to `["text", "image"]` so Pi
sends image blocks from `read`, user attachments, and tool results to the model; set it to `0` for a
text-only model. For OpenAI/Bedrock, put `OPENAI_API_KEY` or AWS credentials in `.env` (or configure
the API key/env fields on the template). The env vars remain useful as defaults and for the team
planner; Settings overrides are stored in app state and take precedence.

## Using the UI

- **Sidebar** — chats grouped by Roost workspace; search filters by title, agent, workspace, cwd,
  model, or last message preview. Workspace groups collapse. Status dots/badges show `starting`,
  `working`, `needs input`, `ready`, and `done`.
- **New chat (＋)** — choose an existing workspace or create a new one, working directory, provider
  and model via the fuzzy-search tree picker (grouped by provider; repeated model IDs show their
  configuration names/options), optional agent name, extra system prompt, the
  **skills** to load, the initial internet policy, and optional **execution limits** (max active
  execution time in seconds, max input tokens, max output tokens). All limits are blank/off by
  default; when a configured limit is reached the agent is interrupted and further messages,
  resumes, and team messages are blocked. Fields start from the saved **Settings**
  defaults (falling back to `.env`). Use the **Agent template** picker to load a saved configuration
  or **Save as template…** to store the current form in the backend (`POST /api/templates`).
  Creating a chat creates a Roost workspace/tab/pane, installs the per-chat proxy token in the pane
  environment, and starts a Pi agent there via Roost's `agent.start`.
- **New team (👥)** — start with the **Team wizard** or configure manually. Describe the task and
  set a **Maximum agents** value, then click **Plan team**: the app asks the configured LLM (through
  `model-relay`) to draft a team name, agent roster/roles/system prompts, and least-privilege
  permissions (internet policy + allowed hosts, skills, and skill-tool execution). The proposal
  fills the New team modal with a summary/permission chips, where you can adapt every field or
  re-plan, then click **Confirm & create team**. The wizard task description is saved with the
  team settings, so it is prefilled when you later edit the team or start a new team from its
  configuration. The manual form creates one session with 2–16
  agents in the same workspace. Give each agent a title, optional name, its own system prompt, and
  mark exactly one as **Master / main agent**.
  Use the **Add member(s)** control (with a count) to append several additional member rows at once;
  remove any row before creating the team.
  Pick the skills that apply to all agents in the team (API callers can also override `skills` per
  agent). Optional execution limits in the same modal apply to each agent (all off by default) and
  are inherited by agents added later. Team templates can be saved/loaded/deleted from the same
  modal, capturing agent rows, roles, prompts, skills, network, tool policy and limits.
  Team templates also retain the wizard task description when present.
  Team chats open in a multi-pane grid with visibility toggles per agent; click a pane to make it
  the composer target, **double-click** a pane (or use its ⤢ button) to focus it as the main pane,
  and use **Restore layout** (or double-click again) to return to the multi-pane layout. Use the
  **Layout** presets in the team bar to switch between **Grid** (auto-flow), **Lead left** (lead
  agent large on the left, other agents in a scrollable column of smaller panes on the right),
  **Lead top** (lead agent across the top, other agents in a scrollable row below), and **Stack**
  (all panes in one scrollable column). Each pane body scrolls independently when messages overflow.
  **Drag** pane headers (⋮⋮) onto another pane to reorder panes; hidden panes, order, arrangement and
  focus state are persisted per team in browser localStorage. Teams can be changed **on the fly**: click
  **＋ Add agent** in the team bar to start a new member in the team workspace, or use a pane's 🗑
  button / the chat close button to remove an agent while its teammates keep running (the oldest
  remaining member is promoted automatically if the master is removed). Each agent gets a team
  context prompt and Pi tools:
  - `team_message(to, text)` — send to a teammate name, `"master"`, or `"*"` broadcast.
  - `team_roster()` — list the current members, roles, titles, statuses, who spawned each dynamic
    agent, and the leader's spawn budget.
  - `team_spawn_agent(...)` / `team_manage_agent(agent, action)` — available to the
    **master/leader** only when the built-in **`team-management`** skill is enabled and the team's
    **max spawned agents** (`max_spawned_agents`, set in the New/Edit team modal) is above zero.
    The leader can spawn up to that many live extra members (they inherit team defaults, can override
    title/prompt/model/skills, and count against the 16-member team cap) and can `interrupt` (Esc),
    `pause`, `stop`/cancel (Esc+Ctrl+C), `resume`, or `remove` **only the agents it spawned**.
    Removed spawned agents free a spawn slot; initial/manual members cannot be managed this way.
    See `skills/team-management/SKILL.md` and the agent-authenticated `/api/team/agents` endpoints.
  Messages arrive in the target agent's conversation as `[Team message from <name>] ...` and trigger
  the target to run; replies are sent back with `team_message`.
- **Conversation** — messages, thinking blocks, tool calls, tool results, token usage, model, and
  cancelled-run markers are read structurally from Pi's JSONL session file (not scraped from the
  terminal). Images in user/assistant/tool messages (base64 blocks or attachment/workspace links)
  render inline with click-to-open. Markdown image references such as `![plot](/workspace/plot.png)`, relative paths, and
  inline `<img>` tags are rendered (resolved relative to the markdown file in the file preview). The terminal is only shown for live
  progress while working/starting or when an agent is blocked.
- **Composer & images** — Enter sends, Shift+Enter adds a newline. The 📎 button attaches up to 8
  images per message (PNG/JPEG/GIF/WebP/BMP/AVIF, max 10 MB each) with thumbnail previews and remove
  buttons. Attachments are written under `/workspace/.stormo-uploads/<chat>/`, included in the
  prompt as local paths for Pi's `read` tool, and shown inline in the conversation. While an agent
  is working, messages are queued/steered through Pi. **Pause** sends `Esc` (`app.interrupt`),
  **Cancel** sends `Esc` then `Ctrl+C` to cancel and clear the prompt queue.
- **Settings (⚙)** — configure defaults for new agents/teams (default provider/model via the same
  tree picker, model options, working directory, internet policy and allowed hosts), manage
  provider/model templates and model configurations (Ollama, OpenAI, Bedrock, custom endpoints),
  download/upload the skill template, upload archives
  directly to the skill library, inspect library skills, and delete skills from the library.
- **Blocked agents** — when Pi waits for input (e.g. a confirmation), the banner and quick-key bar
  appear. Send `Enter`, `Esc`, arrow keys, `Tab`, `Ctrl+C`, etc. through Roost's `agent.send_keys`,
  or open the terminal modal to see the prompt.
- **Network** — choose `No internet`, `Allowlist` (host patterns such as `github.com`,
  `*.example.com`), or `Unrestricted`. Changes apply live to the running agent. The modal also shows
  the proxy activity log for that chat.
- **Terminal** — read-only live view of the pane's recent terminal output.
- **Skills** — each creation modal lists available skills with a **fuzzy search** box and a
  **folder-style, collapsible tree** (Skill library folders plus Session uploads); **no skills are
  selected by default**. Use **All shown** / **Clear** for bulk selection; selected skill names
  appear in the chat header and team pane header. To add a skill, create
  `./skills/<name>/SKILL.md` with `name` and `description` YAML frontmatter (see Pi's Agent Skills
  format); `GET /api/skills` refreshes automatically on page load and when a modal opens. You can
  also **Download template folder (.zip)** from the modal or Settings, upload a `.zip`, `.tar`, or
  `.tar.gz` skill archive directly in the modal, or manage/delete library skills in **Settings**.
  By default an uploaded skill goes to a session-only volume (`/data/session-skills`) and is
  selectable only by the agent/team being created; tick **Save to library for future sessions** (or
  upload from Settings) to save it in `./skills/<name>/` for future sessions.
- **Per-skill tool execution** — each skill row in the picker has a 🔧 toggle (off/read-only by
  default) and the picker toolbar has icon buttons with tooltips to disable all tools (click again
  to restore the previous per-skill selection), enable tools for all selected skills, select all
  shown skills, or clear the selection. The API accepts `skill_tools: [skill-id]` and still accepts
  the legacy `allow_skill_tools` boolean
  per-agent override). When off, the app creates a per-agent read-only runtime copy in
  `/data/agent-skills/<agent-name>/` with execute/setuid bits stripped from regular files; Roost
  mounts only that runtime volume read-only (never the library or session volumes). A Pi extension
  (`docker/stormo-skill-tools.ts`) also adds a policy note and blocks `bash` commands that
  reference skill directories. When on, executable permissions are preserved/restored for ELF
  binaries and `#!` scripts so bundled tools can run.
- **Execution limits** — both creation modals accept optional `max_execution_secs`,
  `max_input_tokens`, and `max_output_tokens` (via the nested `limits` object; everything is off by
  default). Active execution time is accumulated only while an agent is working/starting; token
  totals come from Pi JSONL `usage` records. The 400 ms poller enforces limits, interrupts the
  agent (Esc + Ctrl+C), persists a `limit_hit` marker plus `restore_state: "canceled"`, and rejects
  further prompts/resumes with `409 limit_reached`. Team limits are stored on `TeamMeta` and
  applied per agent, including agents added via `POST /api/teams/{id}/agents`.
- **Workspace context menu** — right-click a workspace group (or click its `⋯` button) for:
  - **Token usage & plot** — can be opened at workspace, team, or agent scope (from the
    corresponding context menu, or by clicking a team/agent row in the workspace breakdown). Each
    scope returns only its own agents so totals, plot, buckets, and exports are not mixed. The
    workspace view also shows a per-team breakdown plus standalone agents; totals cover tokens,
    input/output, cache read/write, requests, and used agents, with a stacked SVG plot over time
    (all / 24h / 7d / 30d) and CSV/JSON export.
  - **Download conversations** — export every agent conversation in the workspace as a readable
    Markdown transcript (`.md`) or structured JSON (`.json`).
  - **Archive / Unarchive workspace** — archived workspaces move into a collapsible "Archived
    workspaces" section in the sidebar (persisted in app state).
  - **Delete workspace…** — closes the Roost workspace and all its agent panes, then removes chat,
    team, policy and archive metadata (with confirmation).
- **Chat / team context menu** — right-click a chat or team row for **Pause execution**,
  **Resume execution** (enabled for paused agents and stopped idle agents with a session),
  **Edit settings** (opens the New chat / New team form prefilled with the
  current configuration), and for teams **New team from this configuration**. The workspace actions
  (usage, downloads, archive, delete) are also available below them, and child team-member rows have
  their own chat context menu.
- **Rename / Delete (close)** — renames the Roost tab/chat or closes the tab/pane and removes metadata.

### External stop / restart recovery

When the stack is stopped externally, Roost restores each active Pi pane using its saved resume
script and exact session. On startup Stormo detects chats whose previous run was interrupted
automatically: it marks them `restore_state: "interrupted"` and sends `agent.prompt "Continue"`
as soon as the restored pane is ready, retrying while Roost finishes restoring. If the automatic
resume cannot complete, the chat stays `interrupted` so **Resume execution** is available in the
chat/team context menu and through `POST /api/chats/{id}/resume` or `/api/teams/{id}/resume`.
Intentionally paused agents are not auto-resumed; canceled or limit-stopped agents stay stopped.
The same recovery applies when a Pi process is killed while the stack is running (for example
SIGKILL/OOM): Roost captures the exit status/signal and OOM flag, Stormo relaunches the agent and
sends a Continue prompt that includes the kill reason and recent terminal output so the agent can
avoid repeating the cause. If the process exits unexpectedly 3 times within 5 minutes, automatic
restarts stop and the chat shows **Unable to continue** (`restart_blocked: true`), while sending
a message or using **Resume execution** still relaunches it manually. Sending a normal message to
any stopped/exited agent implies restart: the message is delivered after relaunch, preceded by
the crash context and an instruction to avoid repeating it.

## Architecture

### Roost integration

`roost` is Stormo's in-house replacement for `herdr`: a small Rust binary (crate in `roost/`)
that hosts PTY-backed shells and agents inside workspaces → tabs → panes, persists the session
snapshot, restores panes/agents after restart, and exposes a JSONL-over-Unix-socket API plus a
`roost` CLI/skill for agents inside panes. It is built into the `roost` Docker image
(`Dockerfile.roost`) and uses `portable-pty` + `vt100` for PTY and terminal emulation.

`app` speaks Roost's **socket API** directly (JSONL requests over `/run/roost/roost.sock`;
implemented in `roost/src/lib.rs`) rather than scraping terminal output or shelling out to the CLI:

- `session.snapshot` — discovers workspaces, tabs, panes, agents, statuses and session paths.
- `workspace.create` / `tab.create` — allocate panes with per-chat environment variables.
- `agent.start` (`kind: "pi"`) — starts Pi inside the pane with `--name`, `--provider`, `--model`,
  optional `--append-system-prompt`, and `--no-skills` plus one `--skill <path>` per selected
  skill.
- `agent.get` — reconciles Roost's `launch_pending` state after start.
- `agent.prompt` — submits a chat message.
- `agent.send_keys` — pause (`esc`), cancel (`esc` + `ctrl+c`), and blocked-agent key presses.
- `agent.rename` / `tab.rename` / `tab.close` / `pane.read` — rename, close, terminal view.

The Roost container installs Stormo's `roost-agent-state.ts` Pi extension into
`PI_CODING_AGENT_DIR` (`/data/pi-agent`). The extension reports `agent_session` (a path to Pi's
JSONL session file), lifecycle status transitions, and Stormo's per-chat `resume.sh` command back
through Roost, so the app can tail the session file incrementally and map tool
calls/thinking/usage to chat bubbles. Roost writes its session snapshot to
`/data/roost/state/session.json` in the `roost-data` volume so panes and interrupted chats survive
container restarts.

The 400 ms poller rebuilds an `AppView` and broadcasts diffs to browsers over SSE
(`/api/events`, event `state`). For conversation monitoring, `GET /api/chats/{id}/events` adds a
per-chat SSE stream emitting `snapshot`, `chat`, `messages` (with `message_revision` as the SSE event
id), `state`, and `deleted` events; ordinary REST calls remain available for creating agents/teams,
sending messages, managing skills/network rules, and fetching transcripts.

For teams, every agent gets `STORMO_TEAM_ID`, `STORMO_TEAM_TOKEN`, `STORMO_AGENT_NAME`,
`STORMO_MASTER_AGENT`, `STORMO_APP_URL` and `STORMO_TEAM_CONTEXT` in its pane environment. The
`stormo-team.ts` Pi extension reads these, appends the team instructions to the system prompt,
and registers `team_message`/`team_roster` tools that call the app's coordinator API over
`agentnet`. The app relays `team_message` calls into the target agent via Roost's `agent.prompt`,
so coordination uses the same supported Roost path as user chat messages.

### Skills support

- The repository ships default skills in `skills/`: `roost` (in-house Roost control skill for agents),
  `code-review`, `systematic-debugging`, `plan-first`, `web-access` (web fetching,
  search, reader/archive fallbacks, and egress-allowlist troubleshooting), and
  `sqlite-coordination` (shared SQLite task queue, inbox, artifacts, KV, and locks for multi-agent
  coordination), and `team-management` (leader-only dynamic agent spawning and control). Built-in
  skills are versioned and mounted read-only in `app`; do not add user uploads there.
- User-uploaded and JSON-created skills live in `USER_SKILLS_DIR` (`/data/user-skills`, bind-mounted
  from `./user-skills`, which is git-ignored and not versioned). `app` scans both
  `SKILLS_DIR` (`./skills`) and `USER_SKILLS_DIR` with `src/skills.rs` and exposes `GET /api/skills`
  (`{skills:[{id,name,description,path}], skills_dir, user_skills_dir}`). User skills take
  precedence if a folder id matches a built-in skill. The named volume `session-skills` is
  mounted read-write at `/data/session-skills` in `app` for session-only uploads. The
  `agent-skills` named volume is mounted read-write at `/data/agent-skills` in `app` and read-only
  at `/data/agent-skills` in `roost`; `roost` does **not** mount `./skills` or `session-skills`, so
  agents only see their sanitized per-agent runtime copies.
  `GET /api/skills/template` downloads a starter `my-skill/` folder as a zip (with an executable
  `scripts/example.sh`); `POST /api/skills/upload?save=true|false` accepts a multipart `file` field
  containing a `.zip`, `.tar`, or `.tar.gz` with one or more skill folders (or a root `SKILL.md`),
  validates paths and frontmatter, preserves executable mode bits, and returns the installed skill
  descriptors (`saved` is true for library skills and false for session-only ids such as
  `<upload-id>/<folder>`). Non-skill sibling folders/files in the archive (for example a shared
  `gsq/` toolkit referenced as `../gsq`) are preserved next to the skills and copied into each
  selected agent's runtime directory so those relative paths resolve inside the sandbox.
- At agent/team creation the app copies each selected skill into
  `/data/agent-skills/<agent-name>/<skill>/` (`src/skill_tools.rs`). With `allow_skill_tools: false`
  (default) all execute/setuid/setgid/sticky bits are removed from regular files; with `true`
  executable bits are preserved and added to ELF/`#!` files if needed. Pi is always launched with
  `--no-skills --skill /data/agent-skills/<agent-name>/<skill>` per selected skill, so its
  advertised `<available_skills>` block contains exactly the chosen skills and points at the
  runtime copy (only name/description/location are in the prompt until the model reads `SKILL.md`).
  An omitted or empty `skills` field in the API adds **no** skills; list explicit ids to enable
  them; unknown ids return `400`.
- Selected skill ids (library ids or session upload ids) are persisted per chat (`ChatMeta.skills`,
  exposed as `skills` on each chat in `/api/state`), along with `skill_tools` and legacy `allow_skill_tools` (exposed on
  each chat in `/api/state`); per-agent overrides are supported for teams.

### Skill tool execution policy

- `POST /api/chats` and `POST /api/teams` accept `allow_skill_tools` (boolean, default `false`).
  Teams accept it at the top level (applies to all agents) and per agent as an override.
- `false` (default): per-agent runtime copies are stripped of execute bits (`0644` files, `0755`
  directories), mounted read-only in Roost, and the `docker/stormo-skill-tools.ts` Pi extension
  adds a policy note plus blocks bash commands that execute, copy, or modify files in
  `/data/agent-skills`, `/data/skills`, or `/data/session-skills`. Reading skill instructions and
  normal project commands/tools remain allowed. Direct execution of bundled tools fails with
  `Permission denied`; deleting a chat/workspace removes its runtime directory.
- `true`: runtime copies keep executable bits (`0755` for executable files, `0644` for data), and
  Pi can run bundled binaries/scripts with bash.
- The extension reads the live per-agent policy file written by the app on every turn/tool call, so
  toggling per-skill tools (`skill_tools`) or changing skills via **Edit settings** applies to an existing
  agent after **Resume execution** without recreating the chat.
- **Why not SELinux / limits:** SELinux is a host-level mandatory access control system and is not
  a good fit for per-chat dynamic policy in Docker Compose (Docker Desktop/macOS has no SELinux;
  agents run as root inside one shared `roost` container and mounts/labels are not dynamic per
  agent). The current controls block direct execution, prevent chmod via read-only mounts, hide the
  library/session originals from the agent container, and add a Pi bash guard. A determined root
  agent could still copy a binary to writable `/workspace` and chmod it, or inspect another agent's
  runtime copy; for hostile/untrusted skill code use a stronger execution sandbox (separate
  container/VM per agent such as OpenShell or Docker Sandboxes, Landlock/seccomp wrappers, or
  `noexec` mounts on writable locations). See `docs/network-policy.md` for a comparison of
  SELinux, seccomp, noexec, Landlock, OpenShell, and per-agent containers.

### Templates, settings, images, and team layout

- **Agent/team templates** are persisted in `Store.templates` (`id`, `name`, `kind: "chat"|"team"`,
  `data` JSON object, timestamps) via `GET/POST /api/templates` and `DELETE /api/templates/{id}`.
  Saving with the same `kind` + case-insensitive `name` updates the existing template. The chat
  template data stores title/cwd/provider/model/agent name/system prompt/skills/tool flag/network;
  team templates also store the full agent rows (titles, names, prompts, master flag).
- **Settings** live in `Store.settings` (`default_provider`, `default_model`,
  `default_model_options`, `default_cwd`, `default_network_policy`, `default_network_allow`).
  `GET/PUT /api/settings` exposes effective defaults (settings overrides, then `config/providers.json`
  defaults, then `.env`/`Config` defaults) and the raw overrides. Provider templates live in
  `Store.providers` (seeded/merged from `PROVIDERS_CONFIG_FILE` and managed via `GET/POST /api/providers`
  and `PUT/DELETE /api/providers/{id}`); `GET /api/models` returns the templates plus defaults.
  Model entries may share the same upstream `id` when they have distinct names/options, allowing
  named configurations of one model. `create_chat`, `create_team`, `add_team_agent` and `update_*`
  resolve template/provider/model/model-options overrides and resync Pi `models.json`, relay routes
  and egress allow-hosts.
- **Images:** the `app` container mounts the same `./workspace:/workspace` bind as `roost`.
  `POST /api/chats/{id}/messages` accepts optional `attachments` (`filename`, `mime_type`,
  `data_base64`), validates allowed image MIME types by sniffing/extension, caps at 8 files × 10 MB,
  writes them to `/workspace/.stormo-uploads/<chat>/<group>-<i>.<ext>`, and appends a prompt note
  listing the paths plus an HTML marker carrying the attachment group id. The marker is stripped
  from displayed messages and replaced with `images` URLs served by
  `GET /api/chats/{id}/attachments/{group}/{index}`. Pi JSONL image blocks (e.g. `read` tool results)
  are parsed by `src/pi_session.rs` into base64 `images` on messages. Markdown image paths under
  `/workspace` (or relative image paths) are resolved client-side to
  `GET /api/chats/{id}/workspace-image?path=...`, which canonicalizes the path, requires it to stay
  inside the workspace root, sniffs allowed image MIME, and caps size at 25 MB. Pi declares image
  input via `models.json` unless `LLM_SUPPORTS_IMAGES=0`.
- **Team layout:** the UI stores `{order, hidden, maximized, arrangement}` per `team_id` in browser
  localStorage (`stormo-team-layout`, migrating the older `stormo-team-hidden`). `arrangement` is
  one of `grid`, `lead-left`, `lead-top` or `stack`. Double-click/⤢ toggles the focused pane, the
  Layout preset buttons switch `arrangement` (and clear `maximized`), drag-and-drop reorders
  `order` using HTML5 drag events, visibility chips update `hidden`, and **Restore layout** clears
  `maximized` while preserving hidden panes, order and arrangement. Collapsed team groups in the
  sidebar are stored under `stormo-collapsed-teams`. Clicking a team row clears hidden/maximized
  state for that team and selects a member so all panes are visible.
- **Agent avatars:** inline SVGs are generated deterministically from the agent name, choosing a
  bird breed (starling, owl, robin, cardinal, blue jay, parrot, penguin, seagull, sparrow, canary,
  crow, hummingbird, eagle, cockatoo) plus breed-specific features (crests, ear tufts, beaks, face
  patches) and clothing accessories (glasses/monocle, hats/headphones, scarves, bowties, bandanas,
  ties; team lead forces a tie). They are cached in memory and in localStorage under
  `stormo-avatar-cache-v2` (capped at 300 entries). Team parent rows use a composite three-bird
  flock avatar seeded by the team and its members. The UI icon and favicon (`web/logo.svg`,
  `web/favicon.svg`) depict a flock of starlings.
- **Message rendering:** `renderMarkdown` parses headings, nested/task lists, fenced code blocks,
  blockquotes, horizontal rules, tables with alignment, inline code, links, images, autolinks, bare
  URLs, emphasis, and strikethrough; raw HTML is escaped and `javascript:`/`data:` link targets are
  rejected. `renderChatText` wraps output in `.md-body` (markdown) or `.msg-plain` (escaped plain
  text). Per-agent modes live in localStorage under `stormo-render-modes`; default is markdown.
  The chat header `renderModeBtn` and each team pane's `data-render-toggle` button switch modes.

### Internet access control

Each chat has a random token. When a chat is created, its pane environment receives:

```
HTTP_PROXY=http://<token>:<token>@egress-proxy:8888
HTTPS_PROXY=http://<token>:<token>@egress-proxy:8888
ALL_PROXY=http://<token>:<token>@egress-proxy:8888
NO_PROXY=localhost,127.0.0.1,::1,model-relay,egress-proxy
NODE_USE_ENV_PROXY=1
```

The `app` writes `/data/policy/policies.json` (shared volume with the proxy) whenever a chat or
policy changes. The proxy:

- identifies the chat by proxy credentials (`Proxy-Authorization` Basic/Bearer or `X-Egress-Token`);
- looks up the chat's policy: `none` (deny all), `allowlist` (only listed hosts/patterns), or
  `unrestricted`;
- supports exact hosts, suffix matches, `.example.com`, and `*.example.com`;
- handles both HTTPS `CONNECT` tunnels and plain HTTP absolute-URI requests;
- appends a JSON line to `access.log.jsonl` for every decision (shown in the Network modal);
- rejects unknown tokens with `407 Proxy Authentication Required`.

The agent network (`agentnet`) is `internal: true`, so even a process that ignores proxy variables
cannot reach the public internet directly. Only the proxy and relay also join `egressnet`.
Model traffic goes to `model-relay` by service name and is excluded from the proxy via `NO_PROXY`,
so changing internet policy never prevents an agent from talking to its model.

### Persistence

Named Docker volumes:

- `roost-data` — Roost state/session snapshot (`/data/roost/state`).
- `pi-agent` — Pi config, extensions, models, JSONL session transcripts (`/data/pi-agent`).
- `policy-data` — `policies.json` + `access.log.jsonl` (`/data/policy`).
- `app-data` — app chat metadata and per-chat network tokens (`/data/app/state.json`).
- `roost-run` — Roost Unix socket (`/run/roost`).
- `./workspace` — bind-mounted to `/workspace` in the Roost container so agents edit your files.
- `./config/providers.json` — bind-mounted read-only at `/config/providers.json` in the app as the
  declarative provider/model/default catalogue (`PROVIDERS_CONFIG_FILE`).
- `./skills` — bind-mounted to `/data/skills` in the app (read-write); edit `SKILL.md` files on the
  host or upload archives from the UI to add/update skills. Session-only uploads live in the
  `session-skills` Docker volume (`/data/session-skills`). Per-agent sanitized runtime copies live
  in the `agent-skills` Docker volume (`/data/agent-skills`, read-only in `roost`).

## API overview

All endpoints return JSON (except static assets and SSE). Errors use
`{"error": {"code": "...", "message": "..."}}`.

| Method | Path | Description |
| --- | --- | --- |
| GET | `/docs` | Self-contained interactive API docs (OpenAPI-driven; aliases `/api/docs`, `/swagger`). |
| GET | `/api/openapi.json` | OpenAPI 3.0.3 spec for all endpoints (aliases `/openapi.json`, `/swagger.json`). |
| GET | `/api/health` | Liveness, Roost connection and chat count. |
| GET | `/api/state` | Full `AppView` snapshot (workspaces + chats). |
| GET | `/api/events` | SSE stream of `state` events for workspace/agent monitoring. |
| GET | `/api/models` | Provider templates plus default provider/model/model options. |
| GET/POST | `/api/providers` | List or create provider templates. |
| PUT/DELETE | `/api/providers/{id}` | Update or delete a provider template. |
| GET | `/api/chats` | List running chats/agents (`?workspace_id=&team_id=&status=&q=`). |
| GET | `/api/chats/{id}` | Current chat/agent view. |
| GET | `/api/teams` | List teams with members/roles/statuses (`?workspace_id=&q=`). |
| GET | `/api/skills` | Discovered Pi library skills (`?q=` search, `?id=`, `?include_session=true`). |
| POST | `/api/skills` | Create/update a library skill from JSON (`name`, `description`, optional `content`). |
| GET | `/api/skills/template` | Download a starter skill folder as `skill-template.zip`. |
| POST | `/api/skills/upload?save=true\|false` | Upload a `.zip`/`.tar`/`.tar.gz` skill archive (multipart `file`); optionally save it to the library for future sessions. |
| GET | `/api/workspaces` | Workspace list from current snapshot (includes `archived` flag). |
| GET | `/api/workspaces/{id}/usage` | Workspace token usage totals with separate per-team/per-agent breakdown, time series and events (`?from_ms=&to_ms=&bucket_ms=`). |
| GET | `/api/teams/{id}/usage` | Team-scoped token usage totals, member breakdown, time series and events (`?from_ms=&to_ms=&bucket_ms=`). |
| GET | `/api/chats/{id}/usage` | Agent-scoped token usage totals, time series and events (`?from_ms=&to_ms=&bucket_ms=`). |
| GET | `/api/workspaces/{id}/export?format=md\|json` | Download conversations for all agents in the workspace. |
| POST | `/api/workspaces/{id}/archive` | Archive/unarchive workspace (`{"archived": true\|false}`). |
| DELETE | `/api/workspaces/{id}` | Close the Roost workspace and remove its chat/team metadata. |
| POST | `/api/chats` | Create chat/agent (see `docs/api.md`). |
| POST | `/api/teams` | Create a multi-agent team session (`agents[]`, `is_master`, prompts). |
| GET | `/api/team/roster` | Team roster for an agent (requires `X-Team-Token`). |
| POST | `/api/team/message` | Agent-to-agent message delivery (requires `X-Team-Token`). |
| PATCH | `/api/chats/{id}` | Rename chat (`{"title": "..."}`). |
| DELETE | `/api/chats/{id}` | Close tab/pane and delete chat metadata. |
| GET | `/api/chats/{id}/messages` | Parsed conversation from Pi's JSONL session. |
| GET | `/api/chats/{id}/events` | Per-chat SSE stream (`snapshot`, `chat`, `messages`, `deleted`) for conversation monitoring. |
| POST | `/api/chats/{id}/messages` | Prompt the agent (`{"text": "..."}`). |
| POST | `/api/chats/{id}/pause` | Interrupt current run (`Esc`). |
| POST | `/api/chats/{id}/resume` | Resume a paused run (sends `Continue`). |
| POST | `/api/teams/{id}/pause` | Pause all agents in a team. |
| POST | `/api/teams/{id}/resume` | Resume paused agents in a team. |
| POST | `/api/chats/{id}/cancel` | Cancel + clear (`Esc`, `Ctrl+C`). |
| POST | `/api/chats/{id}/keys` | Send keys (`{"keys": ["enter"]}`). |
| GET | `/api/chats/{id}/terminal?lines=N` | Read pane terminal output. |
| GET | `/api/chats/{id}/files?path=` | List files/folders in the session workspace directory (relative to its `cwd`). |
| GET | `/api/chats/{id}/files/content?path=` | View a session workspace file inline (opens in a new browser tab). |
| GET | `/api/chats/{id}/files/download?path=` | Download one file from the session workspace. |
| GET | `/api/chats/{id}/files/archive?path=` | Download a session workspace folder as a `.zip` archive. |
| GET | `/api/chats/{id}/network` | Network policy, proxy info, and chat access log. |
| PUT | `/api/chats/{id}/network` | Update policy (`{"mode":"allowlist","allow":["github.com"]}`). |
| GET | `/api/network/log` | Recent proxy decisions (optional `?chat_id=...&limit=N`). |

Chat IDs are Roost pane IDs (e.g. `w1:p1`).

## Configuration

Key `app` environment variables (defaults in parentheses):

- `BIND_ADDR` (`0.0.0.0:3000`), `ROOST_SOCKET` (`/run/roost/roost.sock`)
- `PI_AGENT_DIR` (`/data/pi-agent`), `SKILLS_DIR` (`/data/skills`), `USER_SKILLS_DIR`
  (`/data/user-skills`), `SESSION_SKILLS_DIR` (`/data/session-skills`), `AGENT_SKILLS_DIR`
  (`/data/agent-skills`), `DATA_DIR` (`/data/app`),
  `POLICY_FILE` (`/data/policy/policies.json`)
- `DEFAULT_CWD` (`/workspace`), `PI_PROVIDER` (`ollama`), `PI_MODEL` (`""`)
- `EGRESS_PROXY_HOST` (`egress-proxy`), `EGRESS_PROXY_PORT` (`8888`)
- `DEFAULT_NETWORK_POLICY` (`allowlist`; `none` / `allowlist` / `unrestricted`)
- `NETWORK_DEFAULT_ALLOW` (comma-separated default allowlist for new chats)
- `MAX_TERMINAL_LINES` (`240`)
- `MAX_CHATS` (`32`), `MAX_TEAMS` (`16`), `MAX_CONCURRENT_REQUESTS` (`16`),
  `MAX_SSE_CONNECTIONS` (`64`) — resource caps against accidental or abusive growth
- `STORMO_ALLOWED_HOSTS` (`localhost,127.0.0.1,::1,app`) — extra Host header names
  allowed in addition to IP literals (set this if you use a custom domain; cross-origin
  browser requests and DNS-rebinding Hosts are rejected by default)
- `RELAY_TOKEN_FILE` (`/data/relay/relay.token`) — shared internal model-relay token

See `.env.example` for Compose-level settings (port, LLM provider/model/upstream, versions).

## Development

The app is plain Rust (Axum + Tokio) and vanilla JS/CSS; no Node build step.

```bash
# type-check / build inside the same Rust image used by Dockerfile.app
docker run --rm -v "$PWD":/app -w /app rust:bookworm cargo check

# rebuild only the app image and restart it
docker compose build app && docker compose up -d app

# tail logs
docker compose logs -f app roost egress-proxy model-relay
```

The backend sources are in `src/` (`main.rs`, `api.rs`, `roost.rs`, `pi_session.rs`, `state.rs`,
`skills.rs`, `skill_upload.rs`, `skill_tools.rs`, `usage.rs`, `config.rs`). The in-house Roost
server/CLI crate is in `roost/`. The UI is in `web/`. Default skills are in `skills/`. Proxy and
relay containers are tiny Python scripts in `docker/`.

## Security notes

- The web UI/API has no authentication and is meant to run on a trusted local machine/network. Do not
  expose port 3000 to the public internet without putting an authenticating reverse proxy in front.
- Agents run with your mounted `./workspace` and the Roost/Pi containers run as root by default; this
  is a local developer tool, not a hardened multi-tenant sandbox.
- **Per-workspace filesystem sandbox:** every Pi launch goes through a small
  `stormo-sandbox` launcher (`docker/landlock-exec.c`, invoked by the `pi` wrapper in the `roost`
  image). It provides two layers:
  - **Private mount namespace (workspace visibility isolation):** when an agent's workspace root is
    a subdirectory of `/workspace` (for example `/workspace/project-a`), the launcher gives it a
    private mount namespace where `/workspace` is an empty tmpfs containing only that workspace
    folder, its own upload directory, and the shared `/workspace/.coord` coordination directory.
    Sibling workspace folders are not merely denied — they are absent from the agent's namespace.
    If a chat still uses the legacy workspace root `/workspace` but has its own cwd subdirectory,
    the launcher isolates to that cwd. This works on macOS Docker Desktop FUSE/virtiofs bind mounts
    and requires `cap_add: [SYS_ADMIN]` on the `roost` container (set in `docker-compose.yml`);
    the launcher blocks `mount`/`unshare` with seccomp before exec'ing Pi. If `SYS_ADMIN` is
    unavailable, the launcher logs `workspace_isolation=mountns_unavailable:...` and falls back to
    Landlock alone.
  - **Landlock allow-list + seccomp:** inside the namespace an agent can read/write/execute its
    workspace root, read/write/execute its own private `/tmp` tmpfs (mount-namespace isolated),
    read/write its own private Pi state under `/data/agent-state/<agent>` (sessions, `HOME`,
    `TMPDIR`, `models.json`, settings, extensions), and read/execute its own runtime skill copy
    under `/data/agent-skills/<agent>` (execute only when that skill's tools are enabled). It can
    read its own `/proc/<pid>` entry and a small set of harmless `/proc` files, but not other
    agents' `/proc` entries, the shared `/data/agent-skills` tree, or `/workspace` siblings.
    Other agents' private state, sessions, and workspace folders remain denied (`EACCES`) or hidden.
  A team shares its workspace folder, so teammates can collaborate on the same files, while a
  different workspace/team with a distinct folder such as `/workspace/project-b` cannot see or modify
  them. Workspaces that share the same root (such as `/workspace` with cwd `/workspace`) intentionally
  share that subtree; set a distinct folder such as `/workspace/<workspace-name>` to isolate one.
  The app container and the UI/API file browser are not sandboxed, so users can still view, upload,
  download, and manage all files under `./workspace` as before. Set `AGENT_SANDBOX=0` to disable.
  **Landlock defaults:** enabled by default and **fail-closed**: if workspace preflight fails the
  agent refuses to start (exit 126) rather than running unsandboxed. Build with
  `LANDLOCK_ENABLED=0` to disable Landlock everywhere (not recommended); runtime
  `STORMO_SANDBOX_LANDLOCK=1` / `=0` forces it on/off per launch. Each launch's
  `stormo-sandbox.log` records `version`, `root`, `boundary_root`, `workspace_fs`,
  `workspace_isolation=mountns|mountns_unavailable:...`, `landlock_enabled_default=0|1`,
  `landlock=applied` / `disabled_by_default` / `disabled_by_env`, and
  `selftest workspace_read/write=ok|error:...` lines.
  Remaining caveats: same-uid agents should still be treated as trusted against kernel-level
  escapes. The Roost control socket requires an admin token (the app/CLI) or a per-pane agent
  token limited to reporting that pane; existing team chats from older versions receive new
  per-member tokens on startup and should be restarted once to pick them up.
- Internet policy is enforced at the network-proxy layer (`agentnet` is internal). Agents can still
  reach the model relay and other services on `agentnet` (`model-relay`, `egress-proxy`).
- The egress proxy accepts only chat tokens present in `policies.json`; tokens are random 128-bit
  UUIDs and are injected per pane. Deleting a chat removes its token. Access logs record a
  truncated SHA-256 token id (not the raw token), agent names and chat IDs. Private/reserved IP
  targets and internal hostnames are blocked by DNS resolution checks; model hosts are matched as
  exact `host:port` pairs and still obey the agent's `none` policy.
