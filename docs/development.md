# Development notes

## Layout

```
src/
  main.rs       shared state, 400 ms poll/broadcast loop, graceful shutdown
  api.rs        Axum router + handlers, chat creation/rollback, network endpoints
  herdr.rs      JSONL-over-Unix-socket Herdr API client
  pi_session.rs incremental Pi JSONL session parser (messages, thinking, tools, usage)
  state.rs      persisted chat metadata, policy file writer, snapshot → AppView projection
  skills.rs     SKILL.md discovery/frontmatter parser and skill metadata
  config.rs     environment configuration and allowlist normalization
web/
  index.html    single-page chat UI (Telegram/WhatsApp-Web layout)
  app.js        SSE client, rendering, actions, modals
  styles.css    dark responsive theme
docker/
  entrypoint-herdr.sh  generates Pi config, installs Herdr Pi integration + team extension, starts herdr server
  egress_proxy.py      token-authenticated policy-enforcing HTTP/CONNECT proxy + access log
  model_relay.py       streaming byte relay to the configured LLM upstream
  herdr-chat-team.ts   Pi extension: team system prompt + team_message/team_roster tools
skills/         default Pi skills (herdr, code-review, systematic-debugging, plan-first)
Dockerfile.app / Dockerfile.herdr / Dockerfile.proxy / Dockerfile.relay
docker-compose.yml
```

## Building without a host Rust toolchain

`Dockerfile.app` is multi-stage (`rust:bookworm` builder → `debian:bookworm-slim` runtime). To
iterate on compile errors quickly:

```bash
docker run --rm -v "$PWD":/app -w /app -v herdr-cargo-reg:/usr/local/cargo/registry \
  -v herdr-target:/app/target rust:bookworm cargo check
```

Then rebuild the app image: `docker compose build app && docker compose up -d app`.

## Testing the stack manually

```bash
make serve
curl -s localhost:3000/api/health
curl -s localhost:3000/api/skills
curl -s -X POST localhost:3000/api/chats -H 'content-type: application/json' \
  -d '{"title":"Test","skills":["code-review"],"network":{"mode":"allowlist","allow":[]}}'
# use the returned chat_id:
curl -s -X POST localhost:3000/api/chats/<id>/messages -H 'content-type: application/json' \
  -d '{"text":"Say hello"}'
curl -s localhost:3000/api/chats/<id>/messages
```

Verify egress control from inside the Herdr container using the chat token from
`policies.json`:

```bash
docker compose exec app cat /data/policy/policies.json
docker compose exec herdr sh -lc \
  'curl -sS -m 8 -x http://<token>:x@egress-proxy:8888 -o /dev/null -w "%{http_code}\n" https://example.com'
# expect 403 with empty allowlist; PUT /api/chats/<id>/network allow example.com, then 200
# direct (no proxy) attempts fail DNS/routing because agentnet is internal:
docker compose exec herdr sh -lc 'curl -sS -m 5 https://example.com'
```

## Herdr details

- API client sends one JSON object per line on the Unix socket with unique `id` and `method`; reads
  lines until matching `id`. Responses are `{"id": "...", "result": {...}}` or
  `{"id": "...", "error": {"code": "...", "message": "..."}}`.
- `agent.start` returns immediately with `launch_pending: true`; a subsequent `agent.get` after
  Herdr's launch settle window clears it. The poll loop targets pending panes every 400 ms.
- Pi's JSONL session path is reported in `agent_session` (`kind: "path"`, `source: "herdr:pi"`) by
  the installed Pi extension. The parser tails appended lines and builds a revision from file size +
  message count so the frontend can poll cheaply.
- Pi is preconfigured with the Herdr extension and provider `models.json` under
  `/data/pi-agent`, persisted in the `pi-agent` volume. `PI_OFFLINE=1` stops automatic pi.dev
  catalogue/version network calls; the `fd` binary is preinstalled for Pi's find tool.
- Skills are bind-mounted from `./skills` to `/data/skills`; `settings.json` includes that path and
  each agent is started with `--no-skills --skill <selected path>`. Startup pane output lists the
  loaded skills under `[Skills]`; add `./skills/<name>/SKILL.md` to make a new skill selectable in
  the UI.

## Common issues

- **Agent never leaves "Starting"**: the poll loop calls `agent.get` to reconcile `launch_pending`;
  if Herdr is unavailable check `docker compose logs herdr` and the socket in `herdr-run`.
- **Model errors / no reply**: failed assistant turns now show Pi's `errorMessage` in the chat
  bubble (e.g. `model upstream unavailable: ...` or HTTP status from the provider). Check
  `docker compose logs model-relay` and `LLM_UPSTREAM_URL`. The relay tries
  `host.docker.internal:11434` first, then `docker-host` (host gateway) and `172.17.0.1:11434`
  automatically; override with `LLM_UPSTREAM_URL` / `LLM_UPSTREAM_FALLBACKS` if needed. Verify with
  `curl` from the relay container to `/healthz` and your upstream.
- **Proxy 403/407**: 407 means the token is unknown (chat deleted or policy file not updated); 403
  means the host is not allowlisted. Inspect the Network modal log or `/api/network/log`.
- **Port 3000 in use**: set `PORT=3001` in `.env`.
