/**
 * Herdr Chat team extension.
 *
 * Activated only when HERDR_TEAM_TOKEN is present in the Pi process environment
 * (injected by the app when creating a team session). It appends team context
 * to the system prompt and registers tools for agent-to-agent coordination via
 * the Herdr Chat coordinator API (POST /api/team/message, GET /api/team/roster).
 */
import { Type } from "@earendil-works/pi-ai";
import { defineTool, type ExtensionAPI } from "@earendil-works/pi-coding-agent";

const TEAM_TOKEN = process.env.HERDR_TEAM_TOKEN || "";
const TEAM_ID = process.env.HERDR_TEAM_ID || "";
const AGENT_NAME = process.env.HERDR_AGENT_NAME || "";
const MASTER_NAME = process.env.HERDR_MASTER_AGENT || "";
const TEAM_CONTEXT = process.env.HERDR_TEAM_CONTEXT || "";
const APP_URL = (process.env.HERDR_APP_URL || "http://app:3000").replace(/\/+$/, "");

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
		"Send a message to another agent in your Herdr Chat team. Use to=\"master\" for the main/master agent, to=\"*\" to broadcast to all other teammates, or to=\"<agent-name>\" for a specific teammate. Messages are delivered into the target agent's conversation and trigger them to respond.",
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
	description: "List the agents in your Herdr Chat team with their roles, titles, and current statuses.",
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
			const lines = agents.map(
				(a) =>
					`- ${a.agent_name}${a.is_master ? " [MASTER]" : ""} — ${a.title} (${a.role}) · ${a.status_label || a.status}`,
			);
			return {
				content: [
					{
						type: "text",
						text: `Team "${data.team_name}" (you are ${AGENT_NAME}; master is ${MASTER_NAME || data.master_agent || "?"}):\n${lines.join("\n")}`,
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

export default function herdrChatTeamExtension(pi: ExtensionAPI) {
	if (!TEAM_TOKEN || !AGENT_NAME) return;
	const marker = "## Herdr Chat team";
	pi.on("before_agent_start", async (event) => {
		if (!TEAM_CONTEXT || event.systemPrompt.includes(marker)) return;
		return { systemPrompt: `${event.systemPrompt}\n\n${TEAM_CONTEXT}` };
	});
	pi.registerTool(teamMessageTool);
	pi.registerTool(teamRosterTool);
}
