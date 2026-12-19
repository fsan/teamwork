# Development notes

## Layout

```
src/
  main.rs       shared state, 400 ms poll/broadcast loop, graceful shutdown
  api.rs        Axum router + handlers, chat creation/rollback, network endpoints
  roost.rs      JSONL-over-Unix-socket Roost API client
  pi_session.rs incremental Pi JSONL session parser (messages, thinking, tools, usage)
  state.rs      persisted chat metadata, policy file writer, snapshot → AppView projection
  skills.rs     SKILL.md discovery/frontmatter parser and skill metadata
  skill_upload.rs  skill archive extraction (zip/tar/tar.gz), template zip, session/library install
  skill_tools.rs   per-agent runtime skill copies, execute-bit policy, cleanup
  usage.rs      Pi JSONL token-usage extraction + ISO8601 timestamp helpers
  config.rs     environment configuration and allowlist normalization
web/
  index.html    single-page chat UI (Telegram/WhatsApp-Web layout)
  app.js        SSE client, rendering, actions, modals
  styles.css    dark responsive theme
docker/
  entrypoint-roost.sh  generates Pi config, installs roost-agent-state.ts + team extensions, starts roost server
  roost-agent-state.ts Pi extension: reports status, session path, and Stormo resume argv to Roost
  egress_proxy.py      token-authenticated policy-enforcing HTTP/CONNECT proxy + access log
  model_relay.py       streaming byte relay to the configured LLM upstream
  stormo-team.ts   Pi extension: team system prompt + team_message/team_roster tools
  stormo-skill-tools.ts  Pi extension: skill tool policy note + bash guard
skills/         default Pi skills (roost, code-review, systematic-debugging, plan-first)
roost/          in-house Roost server + CLI crate (portable-pty + vt100, JSONL socket API)
Dockerfile.app / Dockerfile.roost / Dockerfile.proxy / Dockerfile.relay
docker-compose.yml
```

## Building without a host Rust toolchain

`Dockerfile.app` is multi-stage (`rust:bookworm` builder → `debian:bookworm-slim` runtime). To
iterate on compile errors quickly:

```bash
docker run --rm -v "$PWD":/app -w /app -v roost-cargo-reg:/usr/local/cargo/registry \
  -v roost-target:/app/target rust:bookworm cargo check
```

Then rebuild the app image: `docker compose build app && docker compose up -d app`.

## Testing the stack manually

```bash
make serve
curl -s localhost:3000/api/health
curl -s localhost:3000/api/skills
# search/filter skills and include session uploads
curl -s 'localhost:3000/api/skills?q=review'
curl -s 'localhost:3000/api/skills?include_session=true'
# create a library skill from JSON
curl -s -X POST localhost:3000/api/skills -H 'content-type: application/json' \
  -d '{"name":"release-notes","description":"Draft release notes from git history","content":"# Release notes\n\nSummarize merged changes."}'
# list chats/teams and monitor one conversation over SSE
curl -s localhost:3000/api/chats
curl -s localhost:3000/api/teams
curl -N localhost:3000/api/chats/<id>/events
# Create an agent with skill tool execution blocked (default) or allowed:
curl -s -X POST localhost:3000/api/chats -H 'content-type: application/json' \
  -d '{"title":"Tool policy test","skills":["code-review"],"allow_skill_tools":false,"network":{"mode":"none"}}'
# Template + upload smoke test:
curl -sS -o /tmp/skill-template.zip localhost:3000/api/skills/template
# session-only upload (not listed by GET /api/skills):
curl -sS -X POST -F 'file=@/tmp/my-skill.zip' 'localhost:3000/api/skills/upload?save=false'
# saved to ./skills for future sessions:
curl -sS -X POST -F 'file=@/tmp/my-skill.zip' 'localhost:3000/api/skills/upload?save=true'
curl -s -X POST localhost:3000/api/chats -H 'content-type: application/json' \
  -d '{"title":"Test","skills":["code-review"],"network":{"mode":"allowlist","allow":[]}}'
# use the returned chat_id (no skills are added when skills is omitted or []):
curl -s -X POST localhost:3000/api/chats/<id>/messages -H 'content-type: application/json' \
  -d '{"text":"Say hello"}'
curl -s localhost:3000/api/chats/<id>/messages
# settings and agent/team templates:
curl -s localhost:3000/api/settings
curl -s -X PUT localhost:3000/api/settings -H 'content-type: application/json' \
  -d '{"defaults":{"model":"deepseek-v4.1-flash:1214-cloud","network_policy":"allowlist","network_allow":["github.com"]}}'
curl -s -X POST localhost:3000/api/templates -H 'content-type: application/json' \
  -d '{"name":"Demo agent","kind":"chat","data":{"title":"Demo","skills":[],"network":{"mode":"none","allow":[]}}}'
curl -s 'localhost:3000/api/templates?kind=chat'
# image attachment (small base64 PNG; max 8 x 10 MB per message):
curl -s -X POST localhost:3000/api/chats/<id>/messages -H 'content-type: application/json' \
  -d '{"text":"Look at the attached image","attachments":[{"filename":"red.png","mime_type":"image/png","data_base64":"iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAIAAAAmkwkpAAAAEElEQVR4nGP4z8AARwzEcQCukw/x0F8jngAAAABJRU5ErkJggg=="}]}'
curl -s localhost:3000/api/chats/<id>/messages
# remove a library skill:
curl -s -X DELETE 'localhost:3000/api/skills?id=my-uploaded-skill'
```

Verify egress control from inside the Roost container using the chat token from
`policies.json`:

```bash
docker compose exec app cat /data/policy/policies.json
docker compose exec roost sh -lc \
  'curl -sS -m 8 -x http://<token>:x@egress-proxy:8888 -o /dev/null -w "%{http_code}\n" https://example.com'
# expect 403 with empty allowlist; PUT /api/chats/<id>/network allow example.com, then 200
# direct (no proxy) attempts fail DNS/routing because agentnet is internal:
docker compose exec roost sh -lc 'curl -sS -m 5 https://example.com'
```

## Roost details

- API client sends one JSON object per line on the Unix socket with unique `id` and `method`; reads
  lines until matching `id`. Responses are `{"id": "...", "result": {...}}` or
  `{"id": "...", "error": {"code": "...", "message": "..."}}`.
- `agent.start` returns immediately with `launch_pending: true`; a subsequent `agent.get` after
  Roost's 3 s launch settle window clears it once the agent has reported state. The poll loop
  targets pending panes every 400 ms. The same settle/reconcile logic clears restored agents once
  their resumed Pi process reports `idle`/`blocked`.
- Pi's JSONL session path is reported in `agent_session` (`kind: "path"`, `source: "roost:pi"`) by
  `docker/roost-agent-state.ts`. The parser tails appended lines and builds a revision from file size +
  message count so the frontend can poll cheaply.
- Roost persists workspaces/tabs/panes/agents (including the per-chat `resume_argv` reported from
  `STORMO_RESUME_SCRIPT`) to `/data/roost/state/session.json`. On restart it respawns each pane's
  shell and types the resume command; Stormo then auto-resumes interrupted chats once ready.
- The Roost crate can be built and tested standalone: `cd roost && cargo build --release` and
  `cd roost && cargo test`. Its CLI (`roost --help`) talks to `ROOST_SOCKET_PATH` and is what the
  in-pane `roost` skill uses.
- Pi is preconfigured with the Roost extension and provider `models.json` under
  `/data/pi-agent`, persisted in the `pi-agent` volume. `PI_OFFLINE=1` stops automatic pi.dev
  catalogue/version network calls; the `fd` binary is preinstalled for Pi's find tool.
- The `app` container mounts `./workspace:/workspace` (same bind as `roost`) so uploaded image
  attachments under `/workspace/.stormo-uploads/` are readable by Pi agents and the
  workspace-image endpoint can serve files created by agents.
- Skills live in `./skills` (`/data/skills` in `app` only) and, for session-only uploads, in the
  `session-skills` volume (`/data/session-skills`, `app` only). At creation the app copies selected
  skills into `agent-skills:/data/agent-skills/<agent-name>/` (read-only in `roost`) with permissions
  determined by `allow_skill_tools`; Pi is launched with `--no-skills --skill
  /data/agent-skills/<agent-name>/<skill>`. Startup pane output lists the loaded skills under
  `[Skills]` and extensions including `stormo-skill-tools.ts`. Check permissions with
  `docker exec stormo-roost-1 find /data/agent-skills -maxdepth 4 -printf '%m %p\n'`; direct
  execution in `roost` should fail (`Permission denied`) when tools are blocked and succeed when
  allowed. Add `./skills/<name>/SKILL.md` or upload a `.zip`/`.tar`/`.tar.gz` from the creation modal
  (tick **Save to library for future sessions** to persist it in `./skills`; leave it unchecked for
  a session-only skill).

## Workspace menu debugging

```bash
# token totals / series for a workspace
curl -s localhost:3000/api/workspaces/w1/usage | jq '{totals, agents: [.agents[] | {title, tokens, requests}]}'
# readable / structured conversation downloads
curl -s 'localhost:3000/api/workspaces/w1/export?format=md' | head -40
curl -s 'localhost:3000/api/workspaces/w1/export?format=json' | jq '.agents | length'
# archive toggle and workspace deletion
curl -s -X POST localhost:3000/api/workspaces/w1/archive -H 'content-type: application/json' -d '{"archived":true}'
curl -s -X DELETE localhost:3000/api/workspaces/<id>
```

## Common issues

- **Agent never leaves "Starting"**: the poll loop calls `agent.get` to reconcile `launch_pending`;
  if Roost is unavailable check `docker compose logs roost` and the socket in `roost-run`.
- **Model errors / no reply**: failed assistant turns now show Pi's `errorMessage` in the chat
  bubble (e.g. `model upstream unavailable: ...` or HTTP status from the provider). Check
  `docker compose logs model-relay` and `LLM_UPSTREAM_URL`. The relay tries
  `host.docker.internal:11434` first, then `docker-host` (host gateway) and `172.17.0.1:11434`
  automatically; override with `LLM_UPSTREAM_URL` / `LLM_UPSTREAM_FALLBACKS` if needed. Verify with
  `curl` from the relay container to `/healthz` and your upstream.
- **Proxy 403/407**: 407 means the token is unknown (chat deleted or policy file not updated); 403
  means the host is not allowlisted. Inspect the Network modal log or `/api/network/log`.
- **Port 3000 in use**: set `PORT=3001` in `.env`.
