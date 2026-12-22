// installed by roost
// Reports Pi lifecycle state, session reference, and Stormo's resume command to
// the Roost socket. Roost uses this to drive chat status and to restore panes
// after a server/container restart.
// ROOST_INTEGRATION_ID=pi
// @ts-nocheck

import net from "node:net";
import path from "node:path";

const ROOST_ENV = process.env.ROOST_ENV;
const socketPath = process.env.ROOST_SOCKET_PATH;
const paneId = process.env.ROOST_PANE_ID;
const resumeScript = process.env.STORMO_RESUME_SCRIPT;
const roostAgentToken = process.env.STORMO_ROOST_AGENT_TOKEN || "";
const source = "roost:pi";

function enabled() {
  return ROOST_ENV === "1" && !!socketPath && !!paneId;
}

function sendRequestAttempt(request: unknown, timeoutMs: number): Promise<boolean> {
  if (!enabled()) {
    return Promise.resolve(true);
  }

  return new Promise((resolve) => {
    let done = false;
    let timeout: ReturnType<typeof setTimeout> | undefined;
    const finish = (delivered: boolean) => {
      if (done) return;
      done = true;
      if (timeout) {
        clearTimeout(timeout);
      }
      socket.destroy();
      resolve(delivered);
    };

    const socket = net.createConnection(socketPath!);
    const payload =
      request && typeof request === "object"
        ? { ...(request as Record<string, unknown>), auth: roostAgentToken }
        : request;
    socket.on("error", () => finish(false));
    socket.on("connect", () => socket.write(`${JSON.stringify(payload)}\n`));
    socket.on("data", () => finish(true));
    socket.on("end", () => finish(false));
    timeout = setTimeout(() => finish(false), timeoutMs);
    timeout.unref?.();
  });
}

async function sendRequest(request: unknown): Promise<boolean> {
  if (await sendRequestAttempt(request, 500)) {
    return true;
  }
  return await sendRequestAttempt(request, 1500);
}

type AgentState = "working" | "blocked" | "idle";

type QueuedState = {
  state: AgentState;
  message?: string;
  seq: number;
};

let reportSeq = Date.now() * 1000;
let currentAgentSessionId: string | undefined;
let currentAgentSessionPath: string | undefined;

function nextReportSeq(): number {
  reportSeq += 1;
  return reportSeq;
}

function updateSessionRef(ctx: any): void {
  try {
    const file = ctx?.sessionManager?.getSessionFile?.();
    currentAgentSessionPath =
      typeof file === "string" &&
      (path.posix.isAbsolute(file) || path.win32.isAbsolute(file))
        ? file
        : undefined;
  } catch {
    currentAgentSessionPath = undefined;
  }

  try {
    const id = ctx?.sessionManager?.getSessionId?.();
    currentAgentSessionId = typeof id === "string" && id.length > 0 ? id : undefined;
  } catch {
    currentAgentSessionId = undefined;
  }
}

function resumeArgvField(): Record<string, unknown> {
  if (!resumeScript) {
    return {};
  }
  return { resume_argv: ["sh", resumeScript] };
}

function processRefField(): Record<string, unknown> {
  const pid = typeof process.pid === "number" && process.pid > 1 ? process.pid : undefined;
  return pid ? { agent_pid: pid } : {};
}

function withSessionRef(params: Record<string, unknown>): Record<string, unknown> {
  const resume = resumeArgvField();
  const processRef = processRefField();
  if (currentAgentSessionPath) {
    return { ...params, agent_session_path: currentAgentSessionPath, ...resume, ...processRef };
  }
  if (currentAgentSessionId) {
    return { ...params, agent_session_id: currentAgentSessionId, ...resume, ...processRef };
  }
  return { ...params, ...resume, ...processRef };
}

function reportSession(sessionStartSource?: string): Promise<boolean> {
  return sendRequest({
    id: `${source}:session:${Date.now()}:${Math.random().toString(36).slice(2)}`,
    method: "pane.report_agent_session",
    params: {
      pane_id: paneId,
      source,
      agent: "pi",
      seq: nextReportSeq(),
      session_start_source: sessionStartSource,
      ...withSessionRef({}),
    },
  });
}

function sendState(state: AgentState, message?: string, seq = nextReportSeq()): Promise<boolean> {
  return sendRequest({
    id: `${source}:${Date.now()}:${Math.random().toString(36).slice(2)}`,
    method: "pane.report_agent",
    params: withSessionRef({
      pane_id: paneId,
      source,
      agent: "pi",
      state,
      message,
      seq,
    }),
  });
}

let sendInFlight = false;
let queuedState: QueuedState | undefined;

function queueState(state: AgentState, message?: string): void {
  queuedState = { state, message, seq: nextReportSeq() };
  if (!sendInFlight) {
    void drainStateQueue();
  }
}

async function drainStateQueue(): Promise<void> {
  if (sendInFlight) {
    return;
  }

  sendInFlight = true;
  try {
    while (queuedState) {
      const next = queuedState;
      queuedState = undefined;
      await sendState(next.state, next.message, next.seq);
    }
  } finally {
    sendInFlight = false;
    if (queuedState) {
      void drainStateQueue();
    }
  }
}

export default function (pi) {
  if (!enabled()) {
    return;
  }

  let agentActive = false;
  let lastState: AgentState | undefined;
  let lastMessage: string | undefined;
  let rootSession = false;

  function desiredState(): { state: AgentState; message?: string } {
    if (agentActive) {
      return { state: "working" };
    }
    return { state: "idle" };
  }

  function publishState(force = false) {
    const next = desiredState();
    if (!force && next.state === lastState && next.message === lastMessage) {
      return;
    }
    lastState = next.state;
    lastMessage = next.message;
    queueState(next.state, next.message);
  }

  pi.on("session_start", async (event, ctx) => {
    // TUI only: RPC/JSON/print modes are headless.
    if (ctx?.mode !== "tui") {
      return;
    }
    rootSession = true;
    updateSessionRef(ctx);
    await reportSession(event?.reason);
    // A reload can replace this extension mid-run without emitting agent_start.
    agentActive = ctx?.isIdle?.() === false;
    publishState(true);
  });

  pi.on("agent_start", (_event, ctx) => {
    if (!rootSession) {
      return;
    }
    updateSessionRef(ctx);
    void reportSession();
    agentActive = true;
    publishState();
  });

  pi.on("agent_settled", (_event, ctx) => {
    if (!rootSession || ctx?.isIdle?.() !== true) {
      return;
    }
    agentActive = false;
    publishState();
  });
}
