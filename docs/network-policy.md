# Internet access control

## Model

Each chat gets a random token (`uuid` v4 hex) at creation. Its Herdr pane environment contains
proxy URLs with the token as both username and password:

```
HTTP_PROXY=http://<token>:<token>@egress-proxy:8888
HTTPS_PROXY=http://<token>:<token>@egress-proxy:8888
ALL_PROXY=http://<token>:<token>@egress-proxy:8888
NO_PROXY=localhost,127.0.0.1,::1,model-relay,egress-proxy
NODE_USE_ENV_PROXY=1
```

`app` writes `/data/policy/policies.json`:

```json
{
  "version": 1,
  "updated_at": 1760000000000,
  "always_allow": [],
  "tokens": {
    "<token>": {
      "chat_id": "w1:p2",
      "agent": "build-helper",
      "policy": "allowlist",
      "allow": ["github.com", "*.npmjs.org"],
      "updated_at": 1760000000000
    }
  }
}
```

Policies are normalized by the app: modes are `none`, `allowlist`, `unrestricted` (aliases such as
`deny`/`offline`, `full`/`open` are accepted); allowlist entries are lowercased, scheme/path/user/port
stripped, leading dots removed, and deduplicated. `*.example.com` is stored as `example.com` and
matches the domain and its subdomains.

## Enforcement

The Herdr container is attached only to `agentnet`, an `internal: true` Docker network. Containers
on an internal network have no default route to the outside world and cannot resolve external names,
so direct outbound connections fail. Agents reach the internet only via `egress-proxy`, which is
attached to both `agentnet` and `egressnet`, and via `model-relay` for model API calls.

The proxy (`docker/egress_proxy.py`):

1. Parses `Proxy-Authorization` (Basic username or Bearer token) or `X-Egress-Token`. Missing or
   unknown credentials → `407 Proxy Authentication Required`.
2. Looks up the token's policy in `policies.json` (reloaded automatically when mtime changes).
3. Decides for the requested host:
   - `none` → deny (`policy_none`);
   - `allowlist` → allow if host matches any entry or `always_allow` (exact match, suffix match, or
     subdomain match), else deny (`not_in_allowlist`);
   - `unrestricted` → allow.
4. For HTTPS: reads the `CONNECT host:port` request, replies `200 Connection Established`, and
   relays bytes bidirectionally (with an idle-tolerant `select` loop). For plain HTTP: forwards the
   absolute-URI request with `Connection: close`.
5. Appends a JSON line to `/data/policy/access.log.jsonl`:
   `{ts, token, chat_id, agent, policy, host, port, allowed, reason}`. The file rotates at 5 MB to
   `.1`.

The UI's **Network** modal fetches the chat's policy and recent log entries from
`GET /api/chats/{id}/network`; `PUT /api/chats/{id}/network` updates the policy live. Because the
token→policy mapping is read per request, the running agent is affected immediately without
restarting it.

### What is *not* proxied

Model API calls go to `http://model-relay:18999/v1`, which is listed in `NO_PROXY` and is reachable
on `agentnet`. This ensures changing internet policy never breaks the model connection. Other
services on `agentnet` (`egress-proxy`, `model-relay`) are likewise reachable directly; the policy
controls egress to the internet only.

### Limits

- The proxy filters at the host level (HTTP `Host`, CONNECT target). It does not inspect TLS
  payloads or paths, so an allowed domain (e.g. `github.com`) permits all HTTP(S) traffic to that
  domain, including raw TCP-like tunnels to allowed hosts on arbitrary ports.
- Non-HTTP protocols are not proxied; internal networking still blocks direct external routes.
- Agents that deliberately bypass proxy configuration can still reach `model-relay` and
  `egress-proxy` on `agentnet`, but not the public internet.
- DNS resolution happens in the proxy container (which has external DNS on `egressnet`), so
  allowlists should contain hostnames, not IPs (IP literals can be listed too via exact match).

## Policy presets

- **No internet** — strongest isolation; model calls still work via the relay. Pi's optional tools
  that download binaries are unavailable (Pi's `find` tool uses the preinstalled `fd`).
- **Allowlist** — default. Add domains such as `github.com`, `*.npmjs.org`, `pypi.org`,
  `registry.npmjs.org`. Use `*.example.com` for subdomains (matches the root too).
- **Unrestricted** — allows all hosts. Useful for experiments; still logged per chat.

Set defaults for new chats with `DEFAULT_NETWORK_POLICY` and `NETWORK_DEFAULT_ALLOW` in `.env`.
