# Architecture

## Components

1. **app** (`Rust`, Axum/Tokio)
   - Serves `web/` static UI and the `/api/*` routes.
   - Maintains a single `HerdrClient` connection pool to the Unix socket (`/run/herdr/herdr.sock`),
     sending JSONL requests and matching responses by `id`.
   - Polls `session.snapshot` every 400 ms, reconciles pending agent launches via `agent.get`,
     tails Pi JSONL transcripts incrementally (`SessionCache`), and broadcasts changed `AppView`
     snapshots over SSE.
   - Scans `/data/skills` (library) and `/data/session-skills` (per-upload session skills,
     `src/skill_upload.rs`) for `SKILL.md` metadata and exposes library skills via `/api/skills`;
     stores selected skill ids per chat. Handles template download and zip/tar/tar.gz uploads.
   - Owns chat metadata and archived workspaces (`/data/app/state.json`) and generates
    `/data/policy/policies.json` for the egress proxy.
  - Parses Pi JSONL `usage` records (`src/usage.rs`) on demand for workspace token analytics and
    builds Markdown/JSON conversation exports from the cached session messages.

2. **herdr** (`herdr server` + Pi)
   - Herdr manages workspaces → tabs → panes (PTYs).
   - The entrypoint writes Pi's `models.json`/`settings.json` (including `"skills": ["/data/skills"]`),
     configures `XDG_*` directories under `/data/herdr` for persistence, installs Herdr's Pi
     integration extension, and starts the server.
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
2. `app` calls Herdr `agent.prompt` with the pane target.
3. Herdr writes the prompt into the pane PTY and submits it.
4. Pi runs, appends events to its JSONL session file, and its Herdr integration reports status
   changes (`working` → `idle`/`done`/`blocked`).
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
   in the pane, with the skills selected at creation.
5. The poller calls `agent.get` while `launch_pending` is true so Herdr reconciles readiness and the
   UI transitions from `Starting` to `Ready`.
6. Rollback closes the tab and removes metadata if `agent.start` fails.

## Skills

- `./skills` is bind-mounted read-write at `/data/skills` in `app` (read-only in `herdr`). Each skill
  is a directory with a `SKILL.md` file containing YAML frontmatter (`name`, `description`) and
  instructions. The repo ships `herdr`, `code-review`, `systematic-debugging`, and `plan-first`.
- `scan_skills` recursively parses `SKILL.md` frontmatter and returns `{id, name, description, path}`.
- Pi's generated `settings.json` lists `/data/skills`, enabling discovery by default. For each
  launched agent the app passes `--no-skills` plus one `--skill <path>` per selected skill, so Pi's
  advertised `<available_skills>` block contains exactly the chosen skills (Pi's Agent Skills
  behavior: only name/description/location are in the prompt until the model reads `SKILL.md`).
- Uploads: `POST /api/skills/upload?save=...` extracts a `.zip`, `.tar`, or `.tar.gz` archive into a
  temporary staging directory with path-traversal/link/size checks, finds all `SKILL.md` folders,
  validates frontmatter, then copies each skill either into `/data/skills/<folder>` (`save=true`,
  available to future sessions) or `/data/session-skills/<upload_id>/<folder>` (`save=false`, current
  creation only; id `<upload_id>/<folder>`). The `session-skills` named volume is mounted read-only
  into `herdr`, so the launched Pi agent can read the uploaded `SKILL.md` at the same path. The
  upload modal shows session-only choices with a **session only** badge, and an unchecked **Save to
  library for future sessions** checkbox (tick it to persist into `/data/skills`). `GET /api/skills/template` serves a starter zip.
- API semantics: omitted `skills` → all library skills; `[]` → none; `[ids]` → exactly those (library
  or session-upload ids); unknown ids → 400. Selected ids are persisted in `ChatMeta.skills` and
  shown on chat/team headers (displayed by basename for session uploads).

## Workspace actions

The sidebar workspace header supports right-click and an explicit `⋯` context menu:

- **Usage & plot** calls `GET /api/workspaces/{id}/usage`. The backend scans each chat's Pi JSONL
  session for assistant-message `usage` objects (`input`, `output`, `cacheRead`, `cacheWrite`,
  `totalTokens`), aggregates totals per agent and per time bucket, and returns a time series. The
  browser renders a stacked SVG bar chart (input / cache read / cache write / output), a totals
  card row, per-agent and per-bucket tables, and exports the plotted buckets as CSV or the full
  payload as JSON.
- **Download conversations** calls `/api/workspaces/{id}/export?format=md|json`; Markdown renders a
  readable transcript per agent, JSON includes metadata + structured messages.
- **Archive** stores the workspace id in `Store.archived_workspaces`; `WorkspaceView.archived`
  drives the collapsible "Archived workspaces" sidebar section. Running agents continue.
- **Delete** calls Herdr `workspace.close` (with `close_group` fallback) and cleans up chat/team
  metadata, egress tokens, and archive entries.

## Pause / cancel / keys

Pi's keybindings define `escape` as interrupt (`app.interrupt`) and `ctrl+c` as clear/exit
(`app.clear`). The app maps:

- **Pause**: `agent.send_keys [esc]` — stops the current model/tool run, keeping the session alive.
- **Cancel**: `agent.send_keys [esc]`, wait 250 ms, then `[ctrl+c]` — interrupt and clear the input
  queue.
- **Raw keys**: arbitrary Herdr key names (`enter`, `tab`, `up`, `down`, `left`, `right`, `esc`,
  `ctrl+c`, `space`, single characters, etc.) from the blocked-agent key bar or terminal modal.

## Team sessions

A team is a `TeamMeta` in the app store plus a set of `ChatMeta` records sharing `team_id` and
carrying `team_role` (`master` or `member`). Creation allocates one workspace and one tab/pane per
agent, each with its own proxy token and network policy, and starts Pi with the agent's own
`--append-system-prompt`. Team-wide context and coordination env vars are passed through the pane
environment and picked up by the installed `herdr-chat-team.ts` Pi extension:

- `HERDR_TEAM_ID`, `HERDR_TEAM_TOKEN`, `HERDR_AGENT_NAME`, `HERDR_MASTER_AGENT`
- `HERDR_TEAM_CONTEXT` — roster/role instructions appended by the extension via `before_agent_start`
- `HERDR_APP_URL=http://app:3000` (excluded from the egress proxy via `NO_PROXY`)

The extension registers two Pi tools:

- `team_message` → `POST /api/team/message` with `X-Team-Token`. The app authenticates the team,
  resolves the sender/target(s), and delivers `[Team message from <name>] ...` through Herdr
  `agent.prompt` to the target pane, which triggers the target Pi agent to run and reply via the
  same tool.
- `team_roster` → `GET /api/team/roster`.

The app container joins `agentnet` in addition to `frontend` so the Herdr container can reach the
coordinator API. The UI opens team chats in a pane grid with per-agent show/hide toggles
(persisted in localStorage) and a shared composer targeting the selected pane.

## Failure handling

- Herdr down/unreachable: `/api/health` and `/api/state` report `connected: false` with `error`;
  the UI shows an offline banner and disables sending. The poller reconnects automatically.
- Pi has not created its session file yet: chat shows `starting`/`ready` with `has_session: false`
  and empty messages; the file is picked up as soon as Herdr reports its path.
- Agent blocked on input: `status: blocked` surfaces a banner, key bar and terminal; `agent.prompt`
  may return `agent_blocked` (HTTP 409), which the UI explains.
- Invalid proxy token / denied host: proxy returns `407` or `403` and logs the decision; the chat
  network modal shows the allow/deny reason.
