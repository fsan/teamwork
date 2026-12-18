/**
 * Stormo team extension.
 *
 * Activated only when STORMO_TEAM_TOKEN is present in the Pi process environment
 * (injected by the app when creating a team session). It appends team context
 * to the system prompt and registers tools for agent-to-agent coordination via
 * the Stormo coordinator API (POST /api/team/message, GET /api/team/roster).
 */
import { Type } from "@earendil-works/pi-ai";
import { defineTool, type ExtensionAPI } from "@earendil-works/pi-coding-agent";

const TEAM_TOKEN = process.env.STORMO_TEAM_TOKEN || "";
const TEAM_ID = process.env.STORMO_TEAM_ID || "";
const AGENT_NAME = process.env.STORMO_AGENT_NAME || "";
const MASTER_NAME = process.env.STORMO_MASTER_AGENT || "";
const TEAM_CONTEXT = process.env.STORMO_TEAM_CONTEXT || "";
const APP_URL = (process.env.STORMO_APP_URL || "http://app:3000").replace(/\/+$/, "");

async function teamRequest(path: string, init: RequestInit = {}) {
	const headers = {
		...(init.headers || {}),
		"X-Team-Token": TEAM_TOKEN,
	};
	const res = await fetch(`${APP_URL}${path}`, { ...init, headers });
	let data: any = {};
	try {
		data = await res.json();
	} catch {
		data = {};
	}
	return { res, data };
}

const teamMessageTool = defineTool({
	name: "team_message",
	label: "Team message",
	description:
		"Send a message to another agent in your Stormo team. Use to=\"master\" for the main/master agent, to=\"*\" to broadcast to all other teammates, or to=\"<agent-name>\" for a specific teammate. Messages are delivered into the target agent's conversation and trigger them to respond.",
	parameters: Type.Object({
		to: Type.String({
			description: "Target agent name, 'master' for the main agent, or '*' to broadcast to all other teammates.",
		}),
		text: Type.String({ description: "Concise, actionable message text." }),
	}),
	async execute(_toolCallId, params, signal) {
		if (!TEAM_TOKEN || !AGENT_NAME) {
			return {
				content: [{ type: "text", text: "Team coordination is not configured for this agent." }],
				details: { ok: false },
			};
		}
		try {
			const { res, data } = await teamRequest("/api/team/message", {
				method: "POST",
				headers: { "Content-Type": "application/json" },
				body: JSON.stringify({ from: AGENT_NAME, to: params.to, text: params.text }),
				signal,
			});
			if (!res.ok) {
				const msg = data?.error?.message || `request failed (${res.status})`;
				return {
					content: [{ type: "text", text: `Team message failed: ${msg}` }],
					details: { ok: false, error: data?.error || msg },
				};
			}
			const delivered: any[] = Array.isArray(data.delivered) ? data.delivered : [];
			if (!delivered.length) {
				return {
					content: [{ type: "text", text: "No teammates were targeted." }],
					details: data,
				};
			}
			const lines = delivered.map((d) =>
				d.ok ? `- ${d.to}: delivered` : `- ${d.to}: FAILED (${d.error || d.code || "unknown error"})`,
			);
			const allFailed = delivered.every((d) => !d.ok);
			return {
				content: [
					{
						type: "text",
						text: `${allFailed ? "Team message NOT delivered" : "Team message sent"}:\n${lines.join("\n")}`,
					},
				],
				details: data,
			};
		} catch (err: any) {
			return {
				content: [{ type: "text", text: `Team message failed: ${err?.message || String(err)}` }],
				details: { ok: false, error: String(err) },
			};
		}
	},
});

const teamRosterTool = defineTool({
	name: "team_roster",
	label: "Team roster",
	description: "List the agents in your Stormo team with their roles, titles, and current statuses.",
	parameters: Type.Object({}),
	async execute(_toolCallId, _params, signal) {
		if (!TEAM_TOKEN) {
			return {
				content: [{ type: "text", text: "Team coordination is not configured for this agent." }],
				details: { ok: false },
			};
		}
		try {
			const { res, data } = await teamRequest("/api/team/roster", { method: "GET", signal });
			if (!res.ok) {
				const msg = data?.error?.message || `request failed (${res.status})`;
				return {
					content: [{ type: "text", text: `Team roster failed: ${msg}` }],
					details: { ok: false },
				};
			}
			const agents: any[] = Array.isArray(data.agents) ? data.agents : [];
			const lines = agents.map((a) => {
				const spawned = a.spawned_by ? ` · spawned by ${a.spawned_by}` : "";
				return `- ${a.agent_name}${a.is_master ? " [MASTER]" : ""} — ${a.title} (${a.role}) · ${a.status_label || a.status}${spawned}`;
			});
			const mgmt = data.management || {};
			const mgmtLine = mgmt.enabled
				? `Agent management: ENABLED (up to ${mgmt.max_spawned_agents} leader-spawned agents; ${mgmt.spawned_count} active, ${mgmt.remaining_spawns} slot(s) free)`
				: "Agent management: disabled (select the team-management skill and configure a spawn limit in team settings).";
			return {
				content: [
					{
						type: "text",
						text: `Team "${data.team_name}" (you are ${AGENT_NAME}; master is ${data.master_agent || MASTER_NAME || "?"}):\n${lines.join("\n")}\n${mgmtLine}`,
					},
				],
				details: data,
			};
		} catch (err: any) {
			return {
				content: [{ type: "text", text: `Team roster failed: ${err?.message || String(err)}` }],
				details: { ok: false, error: String(err) },
			};
		}
	},
});

function teamToolFailure(prefix: string, data: any, status: number) {
	const msg = data?.error?.message || `request failed (${status})`;
	return {
		content: [{ type: "text" as const, text: `${prefix}: ${msg}` }],
		details: { ok: false, error: data?.error || msg },
	};
}

const teamSpawnAgentTool = defineTool({
	name: "team_spawn_agent",
	label: "Team spawn agent",
	description:
		"Leader/master only. Spawn a new member agent in your team when the team-management skill and a spawn limit are enabled. Give it a focused title and role prompt; it inherits the team's workspace, network policy, limits, model defaults, skills, and skill-tool policy unless overridden. The spawn consumes one leader-spawned agent slot until the created agent is removed with team_manage_agent.",
	parameters: Type.Object({
		title: Type.String({ description: "Short human title for the new agent (max 80 chars)." }),
		agent_name: Type.Optional(
			Type.String({ description: "Optional lowercase agent slug; auto-generated and made unique when omitted." }),
		),
		system_prompt: Type.Optional(
			Type.String({ description: "Focused role and ownership instructions for the spawned agent." }),
		),
		provider: Type.Optional(Type.String({ description: "Optional provider template override." })),
		model: Type.Optional(Type.String({ description: "Optional model override." })),
		skills: Type.Optional(
			Type.Array(Type.String(), {
				description: "Optional skill ids for the spawned agent. Omit to inherit the team's configured skills; [] means none.",
			}),
		),
		allow_skill_tools: Type.Optional(
			Type.Boolean({ description: "Optional override for whether bundled skill executables may run." }),
		),
	}),
	async execute(_toolCallId, params, signal) {
		if (!TEAM_TOKEN || !AGENT_NAME) {
			return {
				content: [{ type: "text", text: "Team management is not configured for this agent." }],
				details: { ok: false },
			};
		}
		try {
			const { res, data } = await teamRequest("/api/team/agents", {
				method: "POST",
				headers: { "Content-Type": "application/json" },
				body: JSON.stringify({ from: AGENT_NAME, ...params }),
				signal,
			});
			if (!res.ok) return teamToolFailure("Team spawn failed", data, res.status);
			const remaining = data.remaining_spawns ?? "?";
			const max = data.max_spawned_agents ?? "?";
			return {
				content: [
					{
						type: "text",
						text: `Spawned agent ${data.agent_name} ("${data.title}", chat ${data.chat_id}). Leader-spawned slots used: ${data.spawned_count}/${max} (${remaining} remaining). Assign it work with team_message.`,
					},
				],
				details: data,
			};
		} catch (err: any) {
			return {
				content: [{ type: "text", text: `Team spawn failed: ${err?.message || String(err)}` }],
				details: { ok: false, error: String(err) },
			};
		}
	},
});

const teamManageAgentTool = defineTool({
	name: "team_manage_agent",
	label: "Team manage agent",
	description:
		"Leader/master only. Manage an agent you spawned with team_spawn_agent: action 'interrupt' stops its current turn (Esc), 'pause' stops it and marks it paused, 'stop' cancels it (Esc+Ctrl+C, not auto-restored), 'resume' sends Continue, and 'remove' closes its tab and deletes it (freeing a spawn slot). You cannot manage yourself or agents you did not spawn.",
	parameters: Type.Object({
		agent: Type.String({
			description: "Target agent name, title, or chat/pane id of an agent you spawned.",
		}),
		action: Type.String({
			description: "One of: interrupt, pause, stop, resume, remove.",
		}),
	}),
	async execute(_toolCallId, params, signal) {
		if (!TEAM_TOKEN || !AGENT_NAME) {
			return {
				content: [{ type: "text", text: "Team management is not configured for this agent." }],
				details: { ok: false },
			};
		}
		const action = String(params.action || "").trim().toLowerCase();
		const allowed = ["interrupt", "pause", "stop", "resume", "remove"];
		if (!allowed.includes(action)) {
			return {
				content: [{ type: "text", text: `Invalid action '${params.action}'. Use one of: ${allowed.join(", ")}.` }],
				details: { ok: false, error: "invalid_action" },
			};
		}
		try {
			const target = encodeURIComponent(params.agent);
			const { res, data } = await teamRequest(`/api/team/agents/${target}/action`, {
				method: "POST",
				headers: { "Content-Type": "application/json" },
				body: JSON.stringify({ from: AGENT_NAME, action }),
				signal,
			});
			if (!res.ok) return teamToolFailure(`Team ${action} failed`, data, res.status);
			const who = data.agent_name || data.removed_agent_name || params.agent;
			let extra = "";
			if (action === "remove") {
				extra = " The spawn slot is now free.";
			} else if (action === "stop") {
				extra = " The agent is stopped and will not be auto-restored.";
			} else if (action === "resume") {
				extra = " Sent Continue.";
			}
			return {
				content: [{ type: "text", text: `Action '${action}' applied to ${who}.${extra}` }],
				details: data,
			};
		} catch (err: any) {
			return {
				content: [{ type: "text", text: `Team ${action} failed: ${err?.message || String(err)}` }],
				details: { ok: false, error: String(err) },
			};
		}
	},
});

export default function stormoTeamExtension(pi: ExtensionAPI) {
	if (!TEAM_TOKEN || !AGENT_NAME) return;
	const marker = "## Stormo team";
	pi.on("before_agent_start", async (event) => {
		if (!TEAM_CONTEXT || event.systemPrompt.includes(marker)) return;
		return { systemPrompt: `${event.systemPrompt}\n\n${TEAM_CONTEXT}` };
	});
	pi.registerTool(teamMessageTool);
	pi.registerTool(teamRosterTool);
	pi.registerTool(teamSpawnAgentTool);
	pi.registerTool(teamManageAgentTool);
}
