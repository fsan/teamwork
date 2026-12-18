/**
 * Herdr Chat skill tool policy extension.
 *
 * When the app creates an agent with allow_skill_tools=false, it passes
 * HERDR_SKILL_TOOLS_ALLOWED=0 and HERDR_BLOCKED_SKILL_DIRS=<runtime dirs>.
 * The app has already stripped execute bits from the per-agent runtime copies
 * and mounted them read-only. This extension adds a second layer: it tells the
 * model not to run bundled tools and blocks bash commands that reference the
 * runtime skill directories (including copies belonging to other agents).
 */
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";

const ALLOWED = process.env.HERDR_SKILL_TOOLS_ALLOWED === "1";
const BLOCKED_DIRS = (process.env.HERDR_BLOCKED_SKILL_DIRS || "")
	.split(":")
	.map((s) => s.trim())
	.filter(Boolean);
const PROTECTED_PREFIXES = Array.from(
	new Set([
		...BLOCKED_DIRS,
		"/data/agent-skills",
		"/data/skills",
		"/data/session-skills",
	]),
);

export default function herdrChatSkillToolsExtension(pi: ExtensionAPI) {
	if (ALLOWED || BLOCKED_DIRS.length === 0) return;

	pi.on("before_agent_start", async (event) => {
		const marker = "## Skill tool execution policy";
		if (event.systemPrompt.includes(marker)) return;
		const note = [
			marker,
			"Skill tool execution is DISABLED for this agent by its creator.",
			"Binaries and scripts bundled in skill directories are read-only and have no execute permissions.",
			"Do not run, copy, chmod, or otherwise attempt to execute scripts/binaries from skill directories.",
			"You may still read the skill instructions and supporting text files. If a skill requires running an executable, tell the user that skill tools are disabled for this agent.",
		].join("\n");
		return { systemPrompt: `${event.systemPrompt}\n\n${note}` };
	});

	pi.on("tool_call", async (event) => {
		if (event.toolName !== "bash") return;
		const input = event.input as { command?: unknown } | undefined;
		const command = typeof input?.command === "string" ? input.command : "";
		if (!command) return;
		const hit = PROTECTED_PREFIXES.find((prefix) => command.includes(prefix));
		if (hit) {
			return {
				block: true,
				reason: "Skill tool execution is disabled for this agent; commands referencing skill directories are blocked.",
			};
		}
	});
}
