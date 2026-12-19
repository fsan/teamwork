---
name: roost
description: "Control Roost, Stormo's in-house terminal multiplexer and agent coordinator. Use only when the user explicitly mentions Roost or asks to inspect or control panes, tabs, workspaces, commands, or another agent. Do not use merely because a task could benefit from a background terminal, delegation, or parallel work. Requires ROOST_ENV=1."
---

# Roost

Roost organizes terminals into workspaces, tabs, and panes, hosts coding agents in PTYs, and exposes the current session through the `roost` CLI. Stormo runs each Pi agent inside a Roost pane and uses Roost for status, session discovery, and restart recovery.

Before issuing any control command, verify that this agent is running inside a Roost-managed pane:

```bash
test "${ROOST_ENV:-}" = 1
```

If the check fails, say that you are not running inside a Roost session and stop. Do not inspect or control the Roost server from outside a Roost pane.

When the check passes, the `roost` binary in `PATH` talks to the current server socket (`ROOST_SOCKET_PATH`). Most commands print JSON to stdout. Read identifiers from those responses instead of guessing them. Errors print JSON on stderr and exit with status 1.

## Discover current state

```bash
roost --help
roost status
roost workspace list
roost tab list --workspace "$ROOST_WORKSPACE_ID"
roost pane list --workspace "$ROOST_WORKSPACE_ID"
roost pane current --current
roost agent list
roost snapshot
```

Public IDs are stable handles:

- workspace: `w1`
- tab: `w1:t1`
- pane: `w1:p1`

Every managed pane receives these environment variables:

```bash
printf '%s\n' "$ROOST_WORKSPACE_ID" "$ROOST_TAB_ID" "$ROOST_PANE_ID" "$ROOST_SOCKET_PATH"
```

Prefer `--current` (or an explicit pane ID) for pane commands. An omitted `pane split` target uses the server's focused pane, which may belong to the user or another chat.

## Layout and ordinary commands

Creation responses expose the IDs to use next:

- `roost workspace create --cwd ... --label ... --no-focus` returns `.workspace`, `.tab`, and `.root_pane`.
- `roost tab create --workspace <id> --cwd ... --label ... --no-focus` returns `.tab` and `.root_pane`.
- `roost pane split --current --direction right --cwd "$PWD" --no-focus` returns `.pane`.

Default to a sibling pane in the current tab and working directory. Split a wide pane to the right and a narrow pane down; avoid creating unusably small panes. Keep the user's focus unchanged with `--no-focus` unless they asked to switch.

Run ordinary shell commands in a pane and inspect output:

```bash
roost pane run <pane-id> "just test"
roost pane wait-output <pane-id> --match "test result" --timeout 120000
roost pane read <pane-id> --source recent --lines 120
```

`pane run` writes the command plus Enter; it does not wait for completion. `pane wait-output` accepts `--match` for a literal substring or `--regex` for a Rust regular expression. Read sources are `visible`, `recent`, `recent-unwrapped`, and `detection`. Use `--format ansi` only when terminal styling matters.

## Start and coordinate an agent

An available shell pane must exist before starting an agent; `agent start` never creates or splits layout.

```bash
roost agent start reviewer --kind pi --pane <pane-id>
```

Agent names must match `[a-z][a-z0-9_-]{0,31}` and be unique among live agents. Agent commands accept a unique live agent name or the pane ID hosting it. `agent start` waits until the pane's agent reports ready (up to the startup timeout). Native agent arguments can be passed after `--`.

Submit work through the agent surface:

```bash
roost agent prompt reviewer "Review the current diff and report only actionable findings." --wait --timeout 120000
```

`agent prompt` honors bracketed paste and sends text plus Enter as one submission. It rejects an agent that is `blocked` with `agent_blocked`. With `--wait`, it waits for the turn to settle in `idle`, `done`, or `blocked`. Use `--until blocked --timeout 120000` when waiting for a specific state. Without `--wait`, success only means the input was written.

Use logical keys for interactive UI controls:

```bash
roost agent send-keys reviewer esc
roost agent send-keys reviewer ctrl+c
```

`agent send-keys` validates every key before writing any bytes. Supported names include `enter`, `esc`, `tab`, `shift+tab`, `backspace`, `delete`, `up`, `down`, `left`, `right`, `home`, `end`, `pageup`, `pagedown`, `f1`–`f12`, `ctrl+a`–`ctrl+z`, `alt+<char>`, and single printable characters.

Inspect an agent after waiting or before sending more input:

```bash
roost agent get reviewer
roost agent read reviewer --source recent --lines 120
```

Agent states:

- `idle` / `done`: ready for input (done is accepted from compatible reporters).
- `working`: actively running a turn.
- `blocked`: waiting on interactive input or a permission prompt. Inspect the UI and ask the user before answering.
- `unknown`: agent identity is present but no state has been reported yet.

If a wait times out, do not blindly resubmit the prompt: inspect `agent get` and `agent read` first.

## Safety and coordination rules

- Use `--no-focus` for background work unless the user asked to switch context.
- Use `--current`, an explicit pane ID, or a unique agent name; do not assume another client's focused pane.
- Parse IDs from JSON responses; do not derive them from order or examples.
- Do not close workspaces, tabs, panes, or agents you did not create unless the user explicitly asked.
- Never stop the server (`roost server stop`) unless the user explicitly intends to stop the server and its pane processes.
- Do not run `roost server stop` from an active session.
- Use `roost pane read` only for inspection; use agent commands for agent interaction when possible.
