# Architecture

## Components

1. **app** (`Rust`, Axum/Tokio)
   - Serves `web/` static UI and the `/api/*` routes.
   - Maintains a single `RoostClient` connection pool to the Unix socket (`/run/roost/roost.sock`),
     sending JSONL requests and matching responses by `id`.
   - Polls `session.snapshot` every 400 ms, reconciles pending agent launches via `agent.get`,
     tails Pi JSONL transcripts incrementally (`SessionCache`), and broadcasts changed `AppView`
     snapshots over SSE.
   - Scans `/data/skills` (library) and `/data/session-skills` (per-upload session skills,
     `src/skill_upload.rs`) for `SKILL.md` metadata and exposes library skills via `/api/skills`
     (with `?q=` search/filtering, `?include_session=true`, and JSON creation via `POST /api/skills`);
     stores selected skill ids + per-skill `skill_tools` (and legacy `allow_skill_tools`) per chat. Handles template download and
     zip/tar/tar.gz uploads. Creates sanitized per-agent runtime skill copies in
     `/data/agent-skills/<agent-name>/` via `src/skill_tools.rs`.
   - Owns chat metadata and archived workspaces (`/data/app/state.json`) and generates
    `/data/policy/policies.json` for the egress proxy.
  - Parses Pi JSONL `usage` records (`src/usage.rs`) on demand for workspace token analytics and
    builds Markdown/JSON conversation exports from the cached session messages.

2. **roost** (`roost server` + Pi, crate in `roost/`)
   - In-house Rust replacement for herdr: manages workspaces → tabs → panes (PTYs via
     `portable-pty`, terminal capture via `vt100`) and serves the JSONL socket API + `roost` CLI.
   - The entrypoint writes Pi's `models.json`/`settings.json`, configures `XDG_*` directories under
     `/data/roost` for persistence, installs `roost-agent-state.ts` plus the team and skill-tool
     policy extensions, and starts the server. The server persists its session snapshot under
     `/data/roost/state/session.json` and restores panes/resume commands on restart. The `pi`
     wrapper runs Pi as a child, records exit status/signal/OOM activity to
     `STORMO_AGENT_EXIT_FILE` (`pi-exit.json` in the agent's private state), and returns the exit
     status; Roost reads it when latching `process_exited` and exposes `exit_reason`,
     `exit_output`, `exit_unexpected`, and `restart_blocked`.
   - Each chat corresponds to one pane with a Pi process (`agent.start` kind `pi`).
   - Per-chat environment (including proxy credentials) is passed to `workspace.create` /
     `tab.create` so the shell and subsequent Pi process inherit it.

3. **egress-proxy** (`Python`)
   - HTTP proxy + CONNECT tunnel on `:8888`, health endpoint on `:8088`.
   - Loads policy file on change (mtime check), authenticates chat tokens, enforces
     `none`/`allowlist`/`unrestricted`, rotates and appends JSONL access logs.

4. **model-relay** (`Python`)
   - Byte-level reverse proxy on `:18999` to `UPSTREAM_URL` to preserve LLM streaming responses.
   - Agents use `http://model-relay:18999/v1` as Pi's provider `baseUrl`; `NO_PROXY` keeps this
     traffic away from the policy proxy.

## Data flow: sending a message

1. Browser `POST /api/chats/{pane_id}/messages {"text": "..."}`.
2. `app` calls Roost `agent.prompt` with the pane target. If the agent's process had exited
   (`status: "exited"`), `app` first calls Roost `agent.restart` to relaunch `resume.sh` in the
   existing pane, waits for the fresh Pi process to become interactive, and prefixes the prompt
   with the recorded exit cause and an instruction to avoid repeating it.
3. Roost writes the prompt into the pane PTY and submits it.
4. Pi runs, appends events to its JSONL session file, and its Roost integration reports status
   changes (`working` → `idle`/`done`/`blocked`), and reconciles the reported process
   against the live pane/process table so a killed agent becomes `exited` instead of
   staying stale at `working`.
5. The poller refreshes the session summary/file revision, updates the `AppView`, and emits an SSE
   `state` event. The browser sees `message_revision` change and fetches
   `/api/chats/{pane_id}/messages`, rendering the new user/assistant/tool messages.

## Data flow: creating a chat

1. `POST /api/chats` validates input, picks a unique agent name, generates a token, and computes the
   proxy URL.
2. If `workspace_id` is given, `tab.create` adds a tab in that workspace; otherwise
   `workspace.create` creates a workspace + tab. The cwd is validated/absolutized under
   `/workspace` (the bind-mounted workspace).
3. Metadata is stored and `policies.json` is written (chat token → policy).
4. `agent.start` launches `pi --name ... --provider ... --model ... --no-skills --skill <path>...`
   in the pane, with `--skill` pointing at per-agent runtime copies under
   `/data/agent-skills/<agent-name>/`.
5. The poller calls `agent.get` while `launch_pending` is true so Roost reconciles readiness and the
   UI transitions from `Starting` to `Ready`.
6. Rollback closes the tab and removes metadata if `agent.start` fails.

## Skills

- `./skills` is bind-mounted read-write at `/data/skills` in `app` only. Each skill is a directory
  with a `SKILL.md` file containing YAML frontmatter (`name`, `description`) and supporting
  files/scripts/binaries. The repo ships `roost`, `code-review`, `systematic-debugging`,
  `plan-first`, `web-access`, `sqlite-coordination`, and `team-management` (leader-only dynamic
  agent spawn/management tools). `roost` does not mount `/data/skills` or
  `/data/session-skills`; it only sees the `agent-skills` volume at `/data/agent-skills` read-only.
- `scan_skills` recursively parses `SKILL.md` frontmatter and returns `{id, name, description, path}`.
- Pi is always launched with `--no-skills` plus one `--skill /data/agent-skills/<agent-name>/<skill>`
  path per selected skill, so its advertised `<available_skills>` block contains exactly the chosen
  skills and points at the agent's runtime copy (Pi's Agent Skills behavior: only
  name/description/location are in the prompt until the model reads `SKILL.md`).
- Uploads: `POST /api/skills/upload?save=...` extracts a `.zip`, `.tar`, or `.tar.gz` archive into a
  temporary staging directory with path-traversal/link/size checks, preserves executable mode bits,
  finds all `SKILL.md` folders, validates frontmatter, then copies each skill either into
  `/data/skills/<folder>` (`save=true`, available to future sessions) or
  `/data/session-skills/<upload_id>/<folder>` (`save=false`, current creation only; id
  `<upload_id>/<folder>`). The upload modal shows session-only choices with a **session only**
  badge, and an unchecked **Save to library for future sessions** checkbox (tick it to persist into
  `/data/skills`). `GET /api/skills/template` serves a starter zip whose `scripts/example.sh` is
  executable.
- Per-agent runtime copy and tool policy: before creating tabs for a chat/team, the app copies every
  selected skill to `/data/agent-skills/<agent-name>/<skill>/` (`src/skill_tools.rs`). Regular files
  are normalized to `0644`, directories to `0755`; symlinks/special files are skipped. If
  `allow_skill_tools` is true, files with archive execute bits or ELF/`#!` signatures become `0755`;
  if false, all regular files stay `0644` (no execute/setuid/setgid/sticky bits). The runtime volume
  is mounted read-only into `roost`, so agents cannot chmod these files. The app injects
  `STORMO_SKILL_TOOLS_ALLOWED` and `STORMO_BLOCKED_SKILL_DIRS` and writes a live
  `.stormo-skill-policy.json` file in the agent runtime directory; the
  `docker/stormo-skill-tools.ts` Pi extension reads that policy on each turn/tool call, appends a
  policy note, and blocks bash commands that execute, copy, or modify skill files while allowing
  reads and normal project commands. Runtime directories are removed on creation rollback and
  chat/workspace deletion.
- API semantics: omitted `skills` or `[]` → no skills; `[ids]` → exactly those (library or
  session-upload ids); unknown ids → 400. The UI picker starts with nothing selected and offers
  fuzzy search plus collapsible folder groups (Skill library folders and Session uploads); library
  skills can be deleted from the Settings modal (`DELETE /api/skills?id=...`). `skill_tools` defaults to empty per agent (for
  teams: top-level value, optionally overridden per agent). Selected ids and policy are persisted in
  `ChatMeta.skills` / `ChatMeta.skill_tools` (plus legacy `allow_skill_tools`) and shown on chat/team headers (skills displayed
  by basename for session uploads).
- **Per-workspace mount-namespace + Landlock/seccomp sandbox:** the `pi` wrapper in the `roost` image
  launches `stormo-sandbox` (`docker/landlock-exec.c`). When the agent's workspace root (or, for
  legacy chats under the shared `/workspace` root, its cwd) is a subdirectory such as
  `/workspace/project-a`, the launcher unshares a private mount namespace where `/workspace` is an
  empty tmpfs containing only that folder, the agent's upload directory, and `/workspace/.coord`.
  Sibling workspace folders are absent from the agent's namespace; this also works on macOS Docker
  Desktop FUSE/virtiofs bind mounts where Landlock path rules are unreliable. The `roost` service has
  `cap_add: [SYS_ADMIN]` in `docker-compose.yml` for this; the launcher applies seccomp (blocking
  `mount`/`unshare`) before exec'ing Pi. If the capability is unavailable the failure is logged as
  `workspace_isolation=mountns_unavailable:...` and Landlock remains the fallback.
  Inside the namespace the launcher also applies a Landlock allow-list: read/write/execute the
  workspace root and `/tmp`; read/write the agent's private `/data/agent-state/<agent>` directory
  (sessions/home/tmp, copied models/settings/extensions); read its own runtime skill copy (execute
  only when enabled) and read-only access to shared `/data/agent-skills`; read-only access to the
  `/workspace` parent; and no write access to sibling workspace trees. Access to other agents'
  private state/sessions is denied by the kernel; no extra container is required. Workspace roots are
  recorded in `Store.workspace_roots` and logged at launch for diagnostics; a team shares its
  workspace root so teammates can collaborate, while workspaces with distinct folders are isolated.
  Landlock is enabled by default and automatically disabled on macOS Docker Desktop
  (virtiofs/gRPC-FUSE bind mounts), where rules may stop matching after FUSE inode revalidation;
  seccomp and mount-namespace isolation always remain active. Build with `LANDLOCK_ENABLED=0` to
  disable Landlock everywhere, or `LANDLOCK_AUTO_DISABLE=0` to strictly enforce it everywhere;
  runtime `STORMO_SANDBOX_LANDLOCK=1` / `=0` overrides per launch. The launcher logs the decision,
  isolation mode, and workspace read/write self-tests in `stormo-sandbox.log`. Workspace sandbox
  roots are persisted in `Store.workspace_roots` (the workspace cwd at creation) so later `cd`
  changes cannot widen them. The app's UI/API file endpoints remain unrestricted under `/workspace`
  so users can still manage files. This still only isolates cooperating agents: the Roost control
  socket and `/proc` metadata remain reachable, and hostile kernel-level code would need separate
  containers or stronger sandboxing; see
  `docs/network-policy.md#sandboxing-skill-code-open-shell-seccomp-noexec-landlock`.
- **Why not SELinux / limits:** SELinux/AppArmor are host-level MAC mechanisms and do not fit
  per-chat policy inside one root container (SELinux is also absent on Docker Desktop). Skill-copy
  controls, read-only mounts, hidden skill originals, and the Pi bash guard remain as
  defense-in-depth alongside the Landlock/seccomp sandbox.

## Templates, settings, images, and team layout

- **Team wizard:** `POST /api/teams/plan` uses `src/llm.rs` to call the OpenAI-compatible
  `/chat/completions` endpoint at `LLM_BASE_URL` (the internal `model-relay`) with the task,
  `max_agents`, and the library + session skill catalogue. The response is parsed/validated
  server-side (2–`max_agents` agents, exactly one master, unique agent slugs, known skill ids,
  normalized least-privilege network policy) into a proposal. The New team modal displays the
  proposal summary and permission chips, fills the existing editable form/agent rows/skills picker,
  and lets the user adapt it before the normal `POST /api/teams` creates the team.

- **Templates:** `Store.templates` holds `{id, name, kind, data, created_at, updated_at}`. The UI
  builds chat/team template payloads from creation-modals and calls `POST /api/templates`
  (upsert by kind + case-insensitive name); loading a template repopulates form fields, agent rows,
  network policy, skill selection, and the skill-tools flag. `GET /api/templates` and
  `DELETE /api/templates/{id}` manage the stored list.
- **REST API and SSE:** Every UI operation is exposed via `/api/*` (`docs/api.md`): create/list
  chats and teams, send/inspect messages, upload/pause/cancel/keys/terminal, skills
  create/search/upload/delete, templates/settings, workspace usage/export/archive/delete, and network
  policy/log endpoints. `GET /api/events` streams the full `AppView` on changes (status/workspace
  monitoring); `GET /api/chats/{id}/events` streams conversation-focused SSE `snapshot`/`chat`/
  `messages`/`state`/`deleted` events with the chat's `message_revision` as SSE id.
- **Settings:** `Store.settings` stores optional overrides for provider, model, cwd, network policy,
  and network allowlist. `effective_defaults` merges these over `Config`/`.env` for `create_chat`,
  `create_team`, `GET /api/settings`, and `GET /api/models`. The Settings modal also manages library
  skills (upload via `POST /api/skills/upload?save=true`, delete via `DELETE /api/skills?id=`).
- **Images:** `app` mounts the same `./workspace:/workspace` bind as `roost`. User attachments
  (`POST /api/chats/{id}/messages` with `attachments`) are base64-decoded, MIME-sniffed, size-capped
  (8 images × 10 MB), written to `/workspace/.stormo-uploads/<chat>/<group>-<i>.<ext>`, and
  referenced in the prompt with local paths and an HTML marker. `get_messages` strips the marker and
  injects `images` URLs served by `GET /api/chats/{id}/attachments/{group}/{index}`. Pi JSONL
  `image` and `image_url` content blocks (for example `read` tool results) are extracted by
  `src/pi_session.rs` into `ImageAttachmentView` entries with base64 `data`; the UI renders both
  forms inline. Markdown images in assistant text pointing under `/workspace` (or relative paths)
  are routed through `GET /api/chats/{id}/workspace-image?path=...`, which canonicalizes the path,
  requires containment under the workspace root, sniffs image MIME, and caps size at 25 MB. The
  Roost entrypoint writes `"input": ["text","image"]` into `models.json` unless
  `LLM_SUPPORTS_IMAGES=0`, so Pi sends image blocks to vision-capable models; text-only models still
  receive the tool result text and the UI still displays the image.
- **Team layout:** `web/app.js` persists `{order, hidden, maximized}` per team in localStorage
  (`stormo-team-layout`; legacy `stormo-team-hidden` is migrated on load). A pane click
  selects the composer target, double-click or the ⤢ button toggles focus (showing only that pane),
  **Restore layout** clears `maximized`, visibility chips toggle `hidden`, and HTML5 drag-and-drop on
  pane headers rewrites `order`. `Show all panes` clears `hidden`.
- **Message rendering:** `renderMarkdown` is a small safe block/inline parser (headings, nested and
  task lists, fenced code, blockquotes, HR, aligned tables, links, images, autolinks, bare URLs,
  emphasis, strikethrough; raw HTML escaped; unsafe link schemes rejected). `renderChatText` chooses
  between `.md-body` and escaped `.msg-plain`. Per-agent render modes are stored in localStorage
  (`stormo-render-modes`, default markdown) and toggled via the chat header button
  `#renderModeBtn` or each team pane's `[data-render-toggle]`.
- **Team sidebar grouping and avatars:** `workspaceItems` groups chats sharing a `team_id` under one
  team parent row (`data-team-id`) with nested member rows (`data-chat-id`, indented in
  `.team-children`); collapse state is stored in `stormo-collapsed-teams`. Clicking the parent
  calls `selectTeam`, clearing `hidden`/`maximized` so all panes display. Agent avatar SVGs are
  generated deterministically from `agent_name` (hash-seeded bird breed, colors and clothing
  accessories; team master always gets a tie) and cached in `stormo-avatar-cache-v2` + a memory
  map; team parent rows use a composite three-bird flock avatar. The app logo/favicon is a flock of
  starlings (`web/logo.svg`, `web/favicon.svg`).

## Workspace actions

The sidebar workspace header supports right-click and an explicit `⋯` context menu:

- **Usage & plot** supports workspace, team, and agent scopes via
  `GET /api/workspaces/{id}/usage`, `GET /api/teams/{id}/usage`, and
  `GET /api/chats/{id}/usage`. The backend scans only the chats in the selected scope for Pi JSONL
  assistant-message `usage` objects (`input`, `output`, `cacheRead`, `cacheWrite`, `totalTokens`)
  and aggregates totals per team, per agent, and per time bucket. Workspace usage also returns
  separate per-team and standalone-agent breakdowns; team and agent endpoints filter every number
  (totals, plot series, buckets, events, exports) to that specific team or agent. The browser
  renders a stacked SVG bar chart (input / cache read / cache write / output), a totals card row,
  clickable per-team/per-agent breakdowns that switch scope, a per-bucket table, a back-to-
  workspace control when scoped, and exports as CSV or JSON.
- **Download conversations** calls `/api/workspaces/{id}/export?format=md|json`; Markdown renders a
  readable transcript per agent, JSON includes metadata + structured messages.
- **Archive** stores the workspace id in `Store.archived_workspaces`; `WorkspaceView.archived`
  drives the collapsible "Archived workspaces" sidebar section. Running agents continue.
- **Delete** calls Roost `workspace.close` (with `close_group` fallback) and cleans up chat/team
  metadata, egress tokens, and archive entries.

## Execution limits

Chats and teams can carry an optional `ExecutionLimits` object (`max_execution_secs`,
`max_input_tokens`, `max_output_tokens`), all unset/off by default. `ChatMeta` accumulates active
`execution_ms` whenever the poller observes status `working`/`starting` (pausing, blocked input and
idle time do not count), and `src/pi_session.rs` accumulates `input_tokens`/`output_tokens` from Pi
assistant `usage` records as it tails the JSONL session. The 400 ms poller checks limits for every
connected chat and, on a hit, records `limit_hit`, marks `restore_state: "canceled"`, interrupts
the pane with Esc + Ctrl+C, and blocks subsequent prompts, resumes, and team messages. Team limits
are stored on `TeamMeta` and copied to every member's `ChatMeta` (including later additions).

## Pause / cancel / keys

Pi's keybindings define `escape` as interrupt (`app.interrupt`) and `ctrl+c` as clear/exit
(`app.clear`). The app maps:

- **Pause**: `agent.send_keys [esc]` — stops the current model/tool run, keeping the session alive.
- **Resume**: `agent.prompt "Continue"` — restarts a paused run from the same session. For an
  exited process, Stormo calls Roost `agent.restart` (re-running the saved `resume.sh` in the
  existing pane) and includes the exit cause in the Continue prompt.
- **Team pause / resume**: `POST /api/teams/{id}/pause` and `/resume` apply pause/resume to each
  team agent (resume targets agents whose restore state is `interrupted`, stopped idle agents
  with a session, or `exited` agents). Agents that were actively running when the stack was
  stopped externally are detected on startup, marked `interrupted`, and automatically sent
  `Continue` once their restored panes are ready.
- **Killed-process recovery**: the app poller detects `status: "exited"` with a recorded
  unexpected exit and, unless the chat is canceled/limited, marks it `interrupted` and calls
  Roost `agent.restart`, then sends a `[Stormo auto-resume]` prompt containing the kill reason
  and recent terminal tail with instructions to continue and avoid the cause. Roost tracks
  unexpected exits per agent in a 5-minute window; after 3 exits it sets `restart_blocked`,
  Stormo stops automatic restarts, and the UI declares the agent cannot continue automatically.
  A normal user message or manual resume still relaunches the agent, with the crash context
  followed by the user's message (`[Stormo recovery]`).
- **Cancel**: `agent.send_keys [esc]`, wait 250 ms, then `[ctrl+c]` — interrupt and clear the input
  queue.
- **Raw keys**: arbitrary Roost key names (`enter`, `tab`, `up`, `down`, `left`, `right`, `esc`,
  `ctrl+c`, `space`, single characters, etc.) from the blocked-agent key bar or terminal modal.

## Team sessions

A team is a `TeamMeta` in the app store plus a set of `ChatMeta` records sharing `team_id` and
carrying `team_role` (`master` or `member`). Creation allocates one workspace and one tab/pane per
agent, each with its own proxy token and network policy, and starts Pi with the agent's own
`--append-system-prompt`. Team-wide context and coordination env vars are passed through the pane
environment and picked up by the installed `stormo-team.ts` Pi extension:

- `STORMO_TEAM_ID`, `STORMO_TEAM_TOKEN`, `STORMO_AGENT_NAME`, `STORMO_MASTER_AGENT`
- `STORMO_TEAM_CONTEXT` — roster/role instructions appended by the extension via `before_agent_start`
- `STORMO_APP_URL=http://app:3000` (excluded from the egress proxy via `NO_PROXY`)

The extension registers two Pi tools:

- `team_message` → `POST /api/team/message` with `X-Team-Token`. The app authenticates the team,
  resolves the sender/target(s), and delivers `[Team message from <name>] ...` through Roost
  `agent.prompt` to the target pane, which triggers the target Pi agent to run and reply via the
  same tool.
- `team_roster` → `GET /api/team/roster`.

The app container joins `agentnet` in addition to `frontend` so the Roost container can reach the
coordinator API. The UI opens team chats in a pane grid with per-agent show/hide toggles, a shared
composer targeting the selected pane, double-click focus with layout **Restore**, and drag-and-drop
reordering; `{order, hidden, maximized}` is persisted per team in browser localStorage
(`stormo-team-layout`).

**Live team changes:** `POST /api/teams/{id}/agents` creates a tab in the team workspace and starts a
new Pi member with the team token, inherited network policy, prepared skills, and a context roster
that includes itself; `DELETE /api/teams/{id}/agents/{chat_id}` closes that member's tab/pane and
cleans up its metadata/skill copy without touching the other panes. Removing the master runs
`promote_team_master` (oldest remaining member becomes `master`), and both the API and
`DELETE /api/chats/{id}` apply the same promotion. Agents query live membership through
`team_roster`; the team UI exposes **＋ Add agent** in the team bar and a 🗑 remove control on each
pane (hidden/disabled for the last member).

## Failure handling

- Roost down/unreachable: `/api/health` and `/api/state` report `connected: false` with `error`;
  the UI shows an offline banner and disables sending. The poller reconnects automatically.
- Pi has not created its session file yet: chat shows `starting`/`ready` with `has_session: false`
  and empty messages; the file is picked up as soon as Roost reports its path.
- Agent blocked on input: `status: blocked` surfaces a banner, key bar and terminal; `agent.prompt`
  may return `agent_blocked` (HTTP 409), which the UI explains.
- Agent process killed/exited: the Pi wrapper records exit status/signal and cgroup OOM activity;
  Roost marks the agent `exited` with `exit_reason`/`exit_output` instead of leaving stale
  `working`. Stormo automatically relaunches and resumes it with the crash context, retrying
  until 3 unexpected exits occur within 5 minutes; then it stops automatic restarts and shows
  `Unable to continue` (`restart_blocked: true`) while still allowing a manual message/resume to
  restart the agent.
- Invalid proxy token / denied host: proxy returns `407` or `403` and logs the decision; the chat
  network modal shows the allow/deny reason.
