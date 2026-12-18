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

## Sandboxing skill code: Open Shell, seccomp, noexec, Landlock

The skill-tool flag (`allow_skill_tools`) is an app-level guard: it strips execute bits, mounts the
per-agent runtime skill copy read-only in `herdr`, hides the library/session skill directories from
the agent container, and blocks Pi `bash` commands that reference skill directories. That is enough
to prevent accidental execution of bundled scripts by a cooperative coding agent, but it is **not**
a security boundary against hostile code: all agents share one root `herdr` container, and a
determined agent can copy bytes to `/workspace` and mark them executable (or read another agent's
runtime directory). SELinux is not a good fit here because:

- SELinux is a host-level mandatory access control system; Docker Desktop / macOS does not expose
  it, and typical Linux Docker hosts run containers with a single label/context rather than
  per-chat dynamic labels.
- You cannot assign distinct labels dynamically to individual agent processes inside one shared
  container per chat, and bind-mounted host directories (`./workspace`, `./skills`) have fixed host
  labels that would need relabeling (`:Z`) and privilege to manage.
- It adds host-specific configuration and failure modes without solving the "same root container,
  multiple agents" problem.

If skill code must be treated as untrusted, these are the open, non-proprietary building blocks,
roughly from least to most invasive:

### `noexec` mounts

`mount -o noexec` prevents execution of binaries from a filesystem even if the execute bit is set.
It is a kernel/VFS flag, available on Linux without proprietary components and easy to reason about.

- **Where it helps:** mount the shared workspace and uploads `noexec` in the `herdr` container
  (e.g. `./workspace:/workspace:ro,noexec` or a separate `uploads` volume), plus `/tmp` if possible.
  Combined with stripped modes this blocks direct execution of copied skill binaries.
- **Caveats:** agents legitimately need to run project scripts/builds from `/workspace` in many
  workflows, so `noexec` there can break normal coding tasks. Scripts can still be run through an
  interpreter (`bash file.sh`, `node file.js`, `python file.py`), which `noexec` does not stop. On
  Docker Desktop, bind-mount flags are mediated by the VM file-sharing layer and may not behave
  identically to native Linux. Applying different mount flags per agent requires a separate
  container/mount namespace per agent; in one shared `herdr` container the flag applies to all.
- **Verdict:** good low-cost defense-in-depth for a dedicated uploads/temp mount or a hardened
  deployment, not sufficient alone, and awkward for `/workspace` where agents must build/run code.

### `seccomp`

seccomp-bpf filters syscalls per process/container. Docker already ships a default seccomp profile
that blocks many dangerous syscalls. Custom profiles are open-source (`libseccomp`) and can deny
`execve`, `execveat`, `ptrace`, `mount`, `bpf`, `keyctl`, etc.

- **Where it helps:** a custom seccomp profile for a dedicated execution container/runner that
  should never spawn new programs; or a hardened per-agent container that blocks namespace/mount
  escapes even if the process is root.
- **Caveats:** Pi itself needs `execve` for `bash`, `git`, `node`, `fd`, etc., so you cannot simply
  block `execve` for the main agent without breaking it. seccomp cannot distinguish "execute a file
  under `/data/agent-skills`" from "execute `/usr/bin/bash`" because it sees syscalls, not paths
  (file-path checks belong in Landlock/LSM or a wrapper). Docker applies one seccomp profile per
  container; per-agent profiles require per-agent containers. Modifying profiles may require host
  Docker daemon configuration.
- **Verdict:** a strong complement in a per-agent-container or dedicated skill-runner design, but
  not a drop-in per-skill policy inside the current shared container.

### Landlock (Linux LSM)

Landlock is an unprivileged, stackable Linux Security Module (kernel 5.13+) that lets a process
restrict its own future filesystem access (including `LANDLOCK_ACCESS_FS_EXECUTE`, read, write,
and — in newer kernels — network/scope rules). A small non-setuid wrapper or launcher can apply a
Landlock ruleset before `exec`ing Pi or a skill command, allowing read-only access to
`/data/agent-skills` and denying execution under it.

- **Where it helps:** path-aware restrictions exactly where seccomp is blind. It is open source,
  requires no SELinux policy or host relabeling, and can be scoped to a process tree.
- **Caveats:** Linux-only and kernel-version dependent; not available through the standard Docker
  Desktop Linux VM in all configurations; requires a launcher/wrapper (Rust/C or a helper using
  `landlock_create_ruleset`/`landlock_add_rule`) and careful ruleset design so Pi can still use
  `/usr`, `/lib`, `/workspace`, and its agent directory while being denied execute on skill copies.
  Once applied it cannot be relaxed, so it must be set up per agent process.
- **Verdict:** the best open, path-based per-process option on modern Linux if you are willing to
  run a wrapper; otherwise a natural part of a per-agent container image.

### Open Shell / Docker Sandboxes / per-agent containers

Policy-sandbox runtimes (for example Nvidia OpenShell, Docker Sandboxes, or plain Docker
containers with `--read-only`, non-root users, dropped capabilities, custom seccomp, `noexec`
mounts, and an isolated network) give each agent its own execution boundary instead of sharing
`herdr`'s root filesystem.

- **Open Shell** (if available in your environment) provides prebuilt policy-based sandboxing for
  agent execution, including filesystem/network policies. It is an extra runtime/dependency and may
  be proprietary or tied to a specific stack depending on distribution; evaluate its license and
  operability before adopting. The same high-level policy can be implemented with plain Docker
  primitives if avoiding proprietary components is a requirement.
- **Plain Docker per-agent container / Docker Sandboxes:** one container per agent (or per team)
  with a non-root user, read-only root filesystem + explicit writable workspace, `noexec` on
  uploads/temp, custom seccomp profile, dropped capabilities, and no access to other agents'
  runtime skill directories. This is the cleanest open-source way to get true per-agent isolation,
  but it increases container count/resource use and requires running Herdr/Pi inside each agent
  container (or a dedicated Herdr per sandbox).
- **Verdict:** necessary when executing untrusted skill code or when agents must not read each
  other's data. For the default "trusted/curated skills" case, the app's existing permission
  stripping + read-only runtime mount + hidden originals + Pi bash guard are a pragmatic baseline.

### Recommendation for this project

1. **Keep SELinux out** of the default Docker Compose deployment: it does not fit the single
   shared root `herdr` container model and is unavailable on common Docker Desktop hosts.
2. **Keep the current app-level controls** for trusted skills and keep `allow_skill_tools=false` by
   default.
3. **Avoid proprietary dependencies by default.** If stronger isolation is needed, prefer open
   primitives in this order: per-agent container with non-root/read-only rootfs + `noexec` + custom
   seccomp profile; Landlock wrapper for path-aware execute restrictions on Linux; dedicated
   `noexec` mounts for uploads/temp. Open Shell can be plugged in as an optional external runtime if
   your deployment already supports and licenses it, but it is not required to meet the goal.
