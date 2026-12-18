/**
 * Stormo skill tool policy extension.
 *
 * The app writes a per-agent policy file (.stormo-skill-policy.json) next to
 * the resume script with allow_skill_tools + blocked skill directories. This
 * extension reads that file on each turn and tool call, so editing settings
 * applies to an already-running agent without restarting Pi. Environment
 * variables are used as a fallback for agents created before the file existed.
 *
 * When tool execution is disabled, the app strips execute bits from the
 * per-agent runtime copies and mounts them read-only. This extension adds the
 * policy note and blocks bash commands that execute, copy, or modify files in
 * skill directories. Reading skill instructions and normal tools elsewhere are
 * intentionally allowed.
 */
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";

const ENV_ALLOWED = process.env.STORMO_SKILL_TOOLS_ALLOWED === "1";
const ENV_BLOCKED_DIRS = (process.env.STORMO_BLOCKED_SKILL_DIRS || "")
	.split(":")
	.map((s) => s.trim())
	.filter(Boolean);
const BASE_PROTECTED_DIRS = [
	"/data/agent-skills",
	"/data/skills",
	"/data/user-skills",
	"/data/session-skills",
];

type SkillPolicy = {
	allowed: boolean;
	blockedDirs: string[];
};

function policyFilePath(): string | null {
	const explicit = process.env.STORMO_SKILL_POLICY_FILE;
	if (explicit) return explicit;
	const resumeScript = process.env.STORMO_RESUME_SCRIPT;
	if (resumeScript) return join(dirname(resumeScript), ".stormo-skill-policy.json");
	return null;
}

function readPolicy(): SkillPolicy {
	let allowed = ENV_ALLOWED;
	let blockedDirs = ENV_BLOCKED_DIRS;
	const file = policyFilePath();
	if (file) {
		try {
			const parsed = JSON.parse(readFileSync(file, "utf8"));
			if (typeof parsed?.allow_skill_tools === "boolean") {
				allowed = parsed.allow_skill_tools;
			}
			if (Array.isArray(parsed?.blocked_dirs)) {
				blockedDirs = parsed.blocked_dirs
					.filter((v: unknown) => typeof v === "string" && v.trim())
					.map((v: string) => v.trim());
			}
		} catch {
			// No readable policy file yet; keep the environment fallback.
		}
	}
	return { allowed, blockedDirs };
}

function policyActive(policy: SkillPolicy): boolean {
	// `allowed` is true when at least one skill may run bundled tools; the
	// per-skill policy is enforced by blocking commands that touch any of the
	// remaining skill directories in `blockedDirs`.
	return policy.blockedDirs.length > 0;
}

function protectedPrefixes(policy: SkillPolicy): string[] {
	return Array.from(
		new Set(
			[...policy.blockedDirs, ...BASE_PROTECTED_DIRS].map((p) => p.replace(/\/+$/, "")).filter(Boolean),
		),
	);
}

const POLICY_MARKER = "## Skill tool execution policy";
const POLICY_NOTE = [
	POLICY_MARKER,
	"Running binaries and scripts bundled inside one or more skill directories is DISABLED for this agent by its creator.",
	"Files inside disabled skill directories are read-only and have no execute permissions.",
	"This restriction applies ONLY to executing, copying, or modifying scripts/binaries from disabled skill directories; normal bash commands for project work and the read/write/edit tools remain available.",
	"Do not run, copy, chmod, or otherwise attempt to execute scripts/binaries from disabled skill directories.",
	"You may still read skill instructions and supporting text files. If a skill requires running a bundled executable, tell the user that bundled skill tools are disabled for that skill.",
].join("\n");
const POLICY_NOTE_VERSION = "disabled skill directories";

function stripPolicyNote(prompt: string): string {
	const idx = prompt.indexOf(POLICY_MARKER);
	if (idx === -1) return prompt;
	const nextSection = prompt.indexOf("\n\n## ", idx + POLICY_MARKER.length);
	const end = nextSection === -1 ? prompt.length : nextSection;
	return `${prompt.slice(0, idx).trimEnd()}${prompt.slice(end)}`;
}

function unquote(token: string): string {
	const trimmed = token.trim();
	if (
		(trimmed.startsWith('"') && trimmed.endsWith('"')) ||
		(trimmed.startsWith("'") && trimmed.endsWith("'"))
	) {
		return trimmed.slice(1, -1);
	}
	return trimmed;
}

function tokenize(segment: string): string[] {
	const tokens: string[] = [];
	const re = /"((?:\\.|[^"\\])*)"|'([^']*)'|(\S+)/g;
	let match: RegExpExecArray | null;
	while ((match = re.exec(segment)) !== null) {
		if (match[1] !== undefined) tokens.push(match[1].replace(/\\(["\\])/g, "$1"));
		else if (match[2] !== undefined) tokens.push(match[2]);
		else if (match[3] !== undefined) tokens.push(match[3]);
	}
	return tokens;
}

function normalizePath(value: string): string {
	return unquote(value).replace(/\/+$/, "");
}

function startsWithProtected(value: string, prefixes: string[]): boolean {
	const token = normalizePath(value);
	return prefixes.some((prefix) => token === prefix || token.startsWith(`${prefix}/`));
}

function mentionsProtected(value: string, prefixes: string[]): boolean {
	const token = normalizePath(value);
	return prefixes.some((prefix) => token === prefix || token.includes(`${prefix}/`));
}

const MUTATING_COMMANDS = new Set([
	"cp",
	"mv",
	"install",
	"ln",
	"rsync",
	"dd",
	"chmod",
	"chown",
	"chgrp",
	"truncate",
	"tee",
]);

const INTERPRETERS = new Set([
	"sh",
	"bash",
	"zsh",
	"dash",
	"ksh",
	"ash",
	"fish",
	"python",
	"python3",
	"node",
	"deno",
	"bun",
	"ruby",
	"perl",
	"php",
	"lua",
	"java",
	"pwsh",
	"powershell",
	"source",
	"eval",
	"exec",
	"env",
	"xargs",
	"time",
	"nice",
	"nohup",
]);

function commandBase(token: string): string {
	const cleaned = unquote(token);
	return cleaned.split("/").pop()?.toLowerCase() || "";
}

function stripCommandWrappers(tokens: string[]): string[] {
	let i = 0;
	while (i < tokens.length) {
		const token = tokens[i];
		if (/^[A-Za-z_][A-Za-z0-9_]*=/.test(token)) {
			i += 1;
			continue;
		}
		const base = commandBase(token);
		if (base === "env" || base === "command" || base === "exec" || base === "time" || base === "nice" || base === "nohup") {
			i += 1;
			while (i < tokens.length && tokens[i].startsWith("-")) i += 1;
			continue;
		}
		break;
	}
	return tokens.slice(i);
}

function violatesSkillPolicy(command: string, prefixes: string[]): boolean {
	const commandMentionsProtected = prefixes.some((prefix) => command.includes(prefix));
	let inProtectedCwd = false;
	const segments = command.split(/(?:&&|\|\||[;|()\n])/);
	for (const rawSegment of segments) {
		const segment = rawSegment.trim();
		if (!segment) continue;
		const tokens = stripCommandWrappers(tokenize(segment));
		if (!tokens.length) continue;
		const first = unquote(tokens[0]);
		const base = commandBase(first);
		const hasProtectedToken = tokens.some((t) => mentionsProtected(t, prefixes));

		if (base === "cd") {
			const targets = tokens.slice(1).filter((t) => !t.startsWith("-"));
			inProtectedCwd = targets.some((t) => startsWithProtected(t, prefixes));
			continue;
		}
		if (base === "source" || base === ".") {
			if (hasProtectedToken || inProtectedCwd) return true;
			continue;
		}
		if (base === "find") {
			const executes = tokens.some((t) => ["-exec", "-execdir", "-ok", "-okdir"].includes(t));
			if (executes && (hasProtectedToken || inProtectedCwd)) return true;
			continue;
		}
		if (MUTATING_COMMANDS.has(base) && (hasProtectedToken || inProtectedCwd)) {
			return true;
		}
		if (INTERPRETERS.has(base)) {
			if (hasProtectedToken || inProtectedCwd) return true;
			if (commandMentionsProtected && command.includes("|")) return true;
			continue;
		}
		if (startsWithProtected(first, prefixes)) return true;
		if (inProtectedCwd && (first.startsWith("./") || first.includes("/"))) return true;
	}
	return false;
}

export default function stormoSkillToolsExtension(pi: ExtensionAPI) {
	pi.on("before_agent_start", async (event) => {
		const policy = readPolicy();
		const active = policyActive(policy);
		if (!active) {
			if (event.systemPrompt.includes(POLICY_MARKER)) {
				const cleaned = stripPolicyNote(event.systemPrompt);
				if (cleaned !== event.systemPrompt) return { systemPrompt: cleaned };
			}
			return;
		}
		if (event.systemPrompt.includes(POLICY_MARKER) && event.systemPrompt.includes(POLICY_NOTE_VERSION)) {
			return;
		}
		const basePrompt = event.systemPrompt.includes(POLICY_MARKER)
			? stripPolicyNote(event.systemPrompt)
			: event.systemPrompt;
		return { systemPrompt: `${basePrompt}\n\n${POLICY_NOTE}` };
	});

	pi.on("tool_call", async (event) => {
		if (event.toolName !== "bash") return;
		const policy = readPolicy();
		if (!policyActive(policy)) return;
		const input = event.input as { command?: unknown } | undefined;
		const command = typeof input?.command === "string" ? input.command : "";
		if (!command) return;
		if (!violatesSkillPolicy(command, protectedPrefixes(policy))) return;
		return {
			block: true,
			reason:
				"Bundled tool execution is disabled for one or more skills on this agent; commands that execute, copy, or modify scripts/binaries in disabled skill directories are blocked. Reading skill instructions and normal project commands remain allowed.",
		};
	});
}
