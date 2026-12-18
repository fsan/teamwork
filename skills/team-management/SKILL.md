---
name: team-management
description: "Let the team master/leader dynamically spawn up to a configured number of extra agents and manage only the agents it created: interrupt, pause, stop/cancel, resume, or remove them. Use in a Stormo team when the leader needs extra capacity for a clearly scoped sub-task, or needs to stop/reduce agents it spawned."
---

# Team management (leader only)

This skill enables the **team master/leader** to grow and shrink its own team at runtime. It is
disabled unless the team was configured with the skill and a positive leader spawn limit
(`max_spawned_agents`). Only the current master/leader can use it, and the leader can manage
**only agents it spawned through `team_spawn_agent`** — never the initial roster, manually added
members, itself, or the current master.

## Tools

Use these Pi tools; they call the app coordinator API with `X-Team-Token` automatically:

- `team_roster()` — list members, roles, statuses, who spawned each dynamic agent, and the current
  management budget (`spawned_count` / `max_spawned_agents` / `remaining_spawns`).
- `team_spawn_agent({ title, agent_name?, system_prompt?, provider?, model?, skills?, allow_skill_tools? })`
  — create a new member agent in the team workspace. It inherits the team's network policy, cwd,
  limits, model defaults, configured skills, and skill-tool policy unless you override them.
  Each live spawned agent uses one slot; the call fails when the configured limit is reached or the
  team already has 16 members.
- `team_manage_agent({ agent, action })` — act on one of your spawned agents. `agent` is its name,
  title, or chat/pane id. Actions:
  - `interrupt` — send Esc to stop the current turn; the agent remains available for messages.
  - `pause` — stop the current turn and mark the agent paused (it will not auto-resume).
  - `stop` — send Esc then Ctrl+C and mark the agent canceled/stopped (not auto-restored).
  - `resume` — send `Continue` and mark the agent active again.
  - `remove` — close its tab/pane and delete it, freeing a spawn slot.

## Working rules

1. Check `team_roster()` first to see the budget and existing members. Do not try to spawn beyond
   `remaining_spawns`.
2. Spawn only for a concrete, non-overlapping responsibility. Give each spawned agent a focused
   `system_prompt` with its ownership, expected deliverable, and reporting boundary.
3. Prefer reusing an idle existing agent over spawning another. Keep the team as small as practical.
4. Assign work after spawning with `team_message` (use the returned `agent_name`). Wait for results
   or check `team_roster()` statuses before deciding to pause or remove.
5. Remove spawned agents when their work is finished so slots are freed. Never remove an agent while
   it owns unreviewed work without first collecting its output.
6. Do not use `stop`/`remove` on the initial team members or on agents added manually by the user;
   the app rejects those attempts. Report blockers to the user instead.

## Fallback HTTP API

If the Pi tools are unavailable, call the app directly with `STORMO_APP_URL` and
`STORMO_TEAM_TOKEN`:

- `POST $STORMO_APP_URL/api/team/agents` with `X-Team-Token` and JSON
  `{"from":"<your-agent-name>","title":"...","system_prompt":"...","skills":[...]}`.
- `POST $STORMO_APP_URL/api/team/agents/<agent-name-or-pane-id>/action` with `X-Team-Token` and
  JSON `{"from":"<your-agent-name>","action":"interrupt|pause|stop|resume|remove"}`.
- `GET $STORMO_APP_URL/api/team/roster` with `X-Team-Token` for status and budget.

The API returns `403 team_manager_only` for non-master callers, `403 team_management_disabled` when
the skill/spawn limit is not enabled, `409 spawn_limit_reached` at the cap, and
`403 agent_not_manager_spawned` when targeting an agent the leader did not create.
