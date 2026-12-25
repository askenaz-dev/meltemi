// SPDX-License-Identifier: Apache-2.0
// What the scenarios of the side panel share (paneles-a-un-gesto): a fake
// daemon with three conversations of one project, what the surface asks of its
// host, and the hands a scenario drives the real shell with. Nothing here
// asserts; `panels-browser.mjs` does, and `panels-shots.mjs` only looks.
import { tick } from "svelte";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { scopeKey } from "../src/lib/work-groups";

export const FRONT = "11111111-0149-44ba-a0f1-b2728a81bc33";
export const OTHER = "22222222-0149-44ba-a0f1-b2728a81bc33";
/** A conversation that continues the first one, in a session of its own. */
export const LATER = "33333333-0149-44ba-a0f1-b2728a81bc33";
const row = (sessionId, title, agentId, projectRoot) => ({
  sessionId, title, agentId, projectRoot, state: "active", level: 2, agentCommand: [agentId],
  startedAt: "2026-12-24T10:42:00Z", resumable: false,
});
const sessions = [
  row(FRONT, "Migrar la cola de avisos", "claude-code", "/meltemi-ide"),
  row(OTHER, "Crear tres agentes", "claude-code", "/meltemi-ide"),
  row(LATER, "Seguir con los avisos", "claude-code", "/meltemi-ide"),
];
const event = (type, payload, second) =>
  JSON.stringify({ type, ts: `2026-12-24T10:42:${String(second).padStart(2, "0")}Z`, payload });
export const LOG = [
  event("session_started", { sessionId: FRONT, agentCommand: ["claude"], projectRoot: "/meltemi-ide" }, 7),
  event("checkpoint_created", { gitRef: "refs/meltemi/checkpoints/free/x", change: "free", task: FRONT, agent: "claude-code" }, 7),
  event("prompt_sent", { text: "Migra la cola de avisos a una región flotante." }, 8),
  event("agent_update", { update: { sessionUpdate: "agent_message_chunk", content: { type: "text", text: "Voy a leer cómo se montan hoy los avisos." } } }, 9),
  event("agent_update", { update: { sessionUpdate: "tool_call", toolCallId: "t-1", title: "Read: /meltemi-ide/src/lib/notices.ts", kind: "read", status: "completed", locations: [{ path: "/meltemi-ide/src/lib/notices.ts" }] } }, 10),
  event("agent_update", { update: { sessionUpdate: "tool_call", toolCallId: "t-2", title: "Read: /etc/hosts", kind: "read", status: "completed", locations: [{ path: "/etc/hosts" }] } }, 11),
];
/** The log of each session. One that is not here has the first one's. */
const LOGS = {
  [FRONT]: LOG,
  [OTHER]: [
    event("session_started", { sessionId: OTHER, agentCommand: ["claude"], projectRoot: "/meltemi-ide" }, 20),
    event("prompt_sent", { text: "Crea tres agentes." }, 21),
    event("agent_update", { update: { sessionUpdate: "agent_message_chunk", content: { type: "text", text: "Empiezo por el plan." } } }, 22),
  ],
  // A later stretch of the first conversation, with a restore point of its own.
  [LATER]: [
    event("session_started", { sessionId: LATER, agentCommand: ["claude"], projectRoot: "/meltemi-ide", resumedFrom: FRONT }, 40),
    event("checkpoint_created", { gitRef: "refs/meltemi/checkpoints/free/y", change: "free", task: LATER, agent: "claude-code" }, 41),
    event("prompt_sent", { text: "Sigue con la bandeja." }, 42),
    event("agent_update", { update: { sessionUpdate: "agent_message_chunk", content: { type: "text", text: "Sigo donde lo dejamos." } } }, 43),
  ],
};
const changed = (path, kind, added, removed, more = {}) =>
  ({ path, kind, ...(added === null ? {} : { added, removed }), ...more });
const answer = (sessionId, files, more) => ({
  sessionId, tree: "/meltemi-ide", files, total: files.length, truncated: false,
  added: files.reduce((sum, file) => sum + (file.added ?? 0), 0),
  removed: files.reduce((sum, file) => sum + (file.removed ?? 0), 0),
  ...more,
});
const point = (sessionId, takenAt) =>
  ({ point: { kind: "checkpoint", rev: "0f3a9c1", gitRef: "refs/meltemi/checkpoints/free/x", takenAt, sessionId } });
const DIFFS = {
  "src/lib/notices.ts": { diff: [
    "diff --git a/src/lib/notices.ts b/src/lib/notices.ts",
    "index 3b18e51..9d2f0aa 100644",
    "--- a/src/lib/notices.ts",
    "+++ b/src/lib/notices.ts",
    "@@ -10,6 +10,8 @@ import { writable } from \"svelte/store\";",
    " export const notices = writable([]);",
    " ",
    "-export function pushNotice(text) {",
    "+/** Raises a notice that leaves by itself. */",
    "+export function pushNotice(text: string, kind = \"info\") {",
    "+  const id = nextId();",
    "   notices.update((list) => [...list, { text }]);",
    " }",
    "",
  ].join("\n"), truncated: false },
  "src/lib/notice-place.ts": { diff: [
    "diff --git a/src/lib/notice-place.ts b/src/lib/notice-place.ts",
    "new file mode 100644",
    "--- /dev/null",
    "+++ b/src/lib/notice-place.ts",
    "@@ -0,0 +1,2 @@",
    "+// Where the notices float.",
    "+export const CORNER = \"bottom-right\";",
    "",
  ].join("\n"), truncated: true },
  "assets/bell.png": { diff: "", truncated: false, binary: true },
  ".env.local": { diff: "", truncated: false, secret: true },
};

/** The project's tree, as `repo/map` lists it, and what its files hold. */
const TREE = [
  { path: "README.md", isDir: false, size: 120 },
  { path: "src", isDir: true, size: 0 },
  { path: "src/app.css", isDir: false, size: 900 },
  { path: "src/lib", isDir: true, size: 0 },
  { path: "src/lib/notices.ts", isDir: false, size: 2400 },
  { path: "src/lib/stores.ts", isDir: false, size: 5100 },
];
const FILES = {
  "README.md": "# Meltemi IDE\n\nLa sesión gobernada.\n",
  "src/app.css": ":root {\n  --sp-1: 4px;\n}\n",
  "src/lib/notices.ts": Array.from({ length: 60 }, (_, at) =>
    at === 11 ? "export function pushNotice(text: string) {" : `// línea ${at + 1} de los avisos`).join("\n"),
  "src/lib/stores.ts": "export const notices = writable([]);\n",
};
export const ask = {
  requestId: "r-1", sessionId: FRONT, tool: "execute", summary: "npm install", command: "npm install",
  expired: false, waitingSeconds: 1,
  options: [
    { name: "Allow once", optionId: "allow-once", kind: "allow_once" },
    { name: "Reject", optionId: "reject", kind: "reject_once" },
  ],
};
/** What the fake daemon and the fake host hold, for a scenario to set and read. */
export const world = {
  queue: [],
  saved: {},
  stored: { locale: "es", activeProject: "/meltemi-ide", lastView: "sessions" },
  asked: [],
  /** The files the surface read from its host, and the ones it sent outside. */
  read: [],
  opened: [],
  /** What each session changed, as the daemon would answer it. */
  changes: {
    [FRONT]: answer(FRONT, [
      changed("src/lib/notices.ts", "modified", 12, 3),
      changed("src/lib/notice-place.ts", "added", 48, 0),
      changed("docs/avisos.md", "renamed", 0, 0, { oldPath: "docs/notices.md" }),
      changed("assets/bell.png", "added", null, null, { binary: true }),
      changed(".env.local", "modified", 1, 1, { secret: true }),
      changed("src/lib/tray.ts", "deleted", 0, 40),
    ], point(FRONT, "2026-12-24T10:42:07Z")),
    // A folder with no restore point: what the agent touched, by the log.
    [OTHER]: answer(OTHER, [changed("notas/plan.md", "touched", null, null)], { noPoint: "not_a_git_repo" }),
    [LATER]: answer(LATER, [changed("src/lib/tray.ts", "added", 30, 0)], point(LATER, "2026-12-24T10:42:41Z")),
  },
  /** Every question about changes and diffs, in order: [method, session, path]. */
  compared: [],
  /** What was sent to a session as an instruction. */
  sent: [],
  /** The team of each session that coordinates one, and the project's worktrees. */
  lead: {},
  lanes: [],
  /** What the daemon was told without waiting for an answer: [method, params]. */
  notified: [],
  /** What the surface put on the clipboard. */
  copied: [],
  /** The person's terminals, as the desktop host holds them (terminal-en-el-panel):
      what each was opened with, what was typed into it, and which were closed. */
  terminals: { next: 0, open: {}, closed: [], links: [], running: {} },
  /** Whether the surface told the host to close the window. */
  quit: false,
};
const encoder = new TextEncoder();
/** Prints into a terminal of the fake host, as its shell would. */
export function printed(id, text) {
  world.terminals.open[id]?.events.onmessage(encoder.encode(text).buffer);
}
/** Ends a terminal's shell in the fake host, with its exit code. */
export function exited(id, code) {
  world.terminals.open[id]?.events.onmessage({ exit: code });
}
/** The terminals the fake host has open now. */
export const openTerminals = () => Object.values(world.terminals.open);
Object.defineProperty(navigator, "clipboard", { configurable: true, value: {
  writeText: (text) => { world.copied.push(text); return Promise.resolve(); },
} });
/** Appends to a session's log and rings its reader, as the daemon would. */
export async function logged(sessionId, type, payload) {
  LOGS[sessionId].push(JSON.stringify({ type, ts: new Date().toISOString(), payload }));
  await emit("daemon:incoming", { method: "session/event", params: { sessionId, event: { type, payload } } });
}

mockIPC((command, args) => {
  if (command === "ui_state_load") return world.stored;
  if (command === "ui_state_save") { world.saved = args.state; return null; }
  if (command === "onboarding_seen") return true;
  if (command === "updates_check" || command === "updates_state") {
    return { report: { checkedAt: 1, rows: [], selfUpdating: [] }, notice: [], switchOn: true, configOff: false };
  }
  if (command === "machines_list") return { machines: [], diagnostics: [] };
  if (command === "notice_state") return { configured: false };
  if (command === "notice_popup_supported") return false;
  // The companion's own host: a key to show and a destination that connects.
  if (command === "companion_key") return "ssh-ed25519 fixture meltemi-mobile";
  if (command === "companion_destination") return null;
  if (command === "companion_pair") {
    return emit("daemon:state", { state: "connected", version: "0.2.60", uptimeSeconds: 1, sessions: 3, endpoint: "dev@atlas.local" })
      .then(() => "dev@atlas.local");
  }
  if (command === "tree_read") {
    world.read.push(args.file);
    if (!(args.file in FILES)) throw { kind: "refused", detail: "`" + args.file + "` is not a file" };
    return { file: args.file, content: FILES[args.file] };
  }
  if (command === "tree_search") {
    const matches = [];
    for (const [file, content] of Object.entries(FILES)) {
      content.split("\n").forEach((text, at) => {
        if (args.query && text.includes(args.query)) matches.push({ file, line: at + 1, text });
      });
    }
    return { matches, truncated: false };
  }
  if (command === "open_with") { world.opened.push([args.file, args.line ?? null]); return "code"; }
  if (command === "daemon_notify") { world.notified.push([args.method, args.params]); return null; }
  if (command === "close_confirmed") { world.quit = true; return null; }
  // The person's terminal: the desktop host's plugin, which a browser cannot
  // run. It answers as the host does and prints a prompt.
  if (command.startsWith("plugin:terminal|")) {
    const verb = command.slice("plugin:terminal|".length);
    const terminals = world.terminals;
    if (verb === "open") {
      if (Object.keys(terminals.open).length >= 4) {
        throw { kind: "limit", detail: "a window holds at most 4 terminals", limit: 4 };
      }
      const id = ++terminals.next;
      terminals.open[id] = { id, cwd: args.cwd, cols: args.cols, rows: args.rows, events: args.events, typed: [], asked: Object.keys(args) };
      setTimeout(() => printed(id, "PS " + args.cwd + "> "), 0);
      return { id, shell: "C:\\Program Files\\PowerShell\\7\\pwsh.exe", limit: 4 };
    }
    const held = terminals.open[args.id];
    if (verb === "write") { held?.typed.push(args.data); return null; }
    if (verb === "resize") { if (held) { held.cols = args.cols; held.rows = args.rows; } return null; }
    if (verb === "close") { delete terminals.open[args.id]; terminals.closed.push(args.id); return null; }
    if (verb === "running") return args.id in terminals.running ? terminals.running[args.id] : false;
    if (verb === "open_link") { terminals.links.push(args.url); return null; }
    if (verb === "info") {
      return { defaultShell: "C:\\Program Files\\PowerShell\\7\\pwsh.exe", chosenShell: world.saved.terminalShell ?? null };
    }
    return null;
  }
  if (command !== "daemon_request") return null;
  const { method, params } = args;
  world.asked.push(method);
  if (method === "session/list") return { sessions };
  if (method === "repo/map") return { entries: TREE, truncated: false };
  if (method === "project/list") return { projects: [{ projectKey: "a", root: "/meltemi-ide", exists: true }] };
  if (method === "change/list") return { changes: [] };
  if (method === "fleet/list") return { agents: [] };
  if (method === "forge/profiles") return [];
  if (method === "lead/list") return { sessions: [] };
  if (method === "lead/status") {
    return world.lead[params.sessionId] ?? { enabled: false, workers: [], questions: [], running: false, stopping: false };
  }
  if (method === "worktree/list") return { worktrees: world.lanes };
  if (method === "permission/pending") return { pending: world.queue };
  if (method === "session/log") {
    const log = LOGS[params.sessionId] ?? LOG;
    return { lines: log.slice(params.offset, params.offset + params.limit), total: log.length };
  }
  if (method === "session/changes") {
    world.compared.push([method, params.sessionId]);
    const known = world.changes[params.sessionId];
    if (!known) throw { kind: "not_found", detail: "no such session" };
    return known;
  }
  if (method === "session/diff") {
    world.compared.push([method, params.sessionId, params.path]);
    const noPoint = world.changes[params.sessionId]?.noPoint;
    if (noPoint) return { sessionId: params.sessionId, path: params.path, diff: "", truncated: false, noPoint };
    return { sessionId: params.sessionId, path: params.path, diff: "", truncated: false, ...DIFFS[params.path] };
  }
  if (method === "session/direct") { world.sent.push(params); return { queuePosition: 1 }; }
  return {};
}, { shouldMockEvents: true });

export const root = document.getElementById("session");
export function assert(check, message) { if (!check) throw Error(message); }
export const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
/** A frame of the browser, or a moment when it draws none: what measures
    itself does it on the next frame, and a headless run does not owe one. */
export const frame = () => Promise.race([
  new Promise((resolve) => requestAnimationFrame(() => resolve())),
  pause(40),
]);
export async function until(predicate, message) {
  for (let i = 0; i < 150; i++) {
    await tick();
    if (predicate()) return;
    await pause(20);
    await frame();
  }
  throw Error(message);
}
export const words = (node) => (node?.textContent ?? "").replace(/\s+/g, " ").trim();
export const shown = (node) => node && node.offsetParent !== null;
export const all = (selector) => [...root.querySelectorAll(selector)].filter(shown);
export const one = (selector) => all(selector)[0];
export const button = (label, from = root) =>
  [...from.querySelectorAll("button")].filter(shown).find((node) => words(node).includes(label));
export const box = (node) => node.getBoundingClientRect();
export const overlaps = (a, b) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
export const area = () => one(".session");
export const talk = () => one(".session > section");
export const panel = () => one("[data-side-panel]");
export const tabs = () => all('[data-side-panel] [role="tab"]').map(words);
export const front = () => words(one('[data-side-panel] [role="tab"][aria-selected="true"]'));
export const composer = () => one(".composer");
export const field = () => one(".composer textarea");
export const plus = (where) => one(`${where} .panelMenu button[aria-haspopup="menu"]`);
export const menu = () => one('.panelMenu [role="menu"]');
export const items = () => [...(menu()?.querySelectorAll('[role="menuitem"]') ?? [])];
export const edge = () => one('[data-side-panel] [role="separator"]');
export const press = (target, key, more = {}) =>
  target.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...more }));
export const chord = (key, more) => press(document.activeElement ?? document.body, key, { ctrlKey: true, ...more });
export const inPanel = () => !!panel() && panel().contains(document.activeElement);
export const pushed = (method, params) => emit("daemon:incoming", { method, params });
/** The window as wide as `px`, or as wide as it is: the surface is told, as a
    window that is resized tells it. */
export const narrow = (px) => {
  root.style.width = px ? px + "px" : "";
  window.dispatchEvent(new Event("resize"));
};


/** Connects the surface and opens the conversation named `title`. */
export async function openConversation(title) {
  await pause(100);
  await emit("daemon:state", { state: "connected", version: "0.2.60", uptimeSeconds: 1, sessions: 2, endpoint: "pipe" });
  await until(() => button(title), "The sessions did not load");
  button(title).click();
  await until(() => field() && words(talk()).length > 0, "The session in front has no conversation");
}

/** A coordinator's team: one worker at it in a worktree of its own, one waiting. */
export const TEAM = {
  enabled: true, running: true, stopping: false, questions: [],
  limits: { depth: 2, parallel: 3, attempts: 2 },
  workers: [
    { id: "w-1", task: "Mover la bandeja a la barra", agent: "codex-cli", status: "running", sessionId: OTHER,
      worktree: "/meltemi-ide/.meltemi/worktrees/avisos-bandeja", depth: 1 },
    { id: "w-2", task: "Probar los avisos en el teléfono", agent: "claude-code", status: "queued", depth: 1 },
  ],
};
export const TEAM_LANES = [
  { change: "avisos", task: "bandeja", branch: "meltemi/avisos-bandeja", path: "/meltemi-ide/.meltemi/worktrees/avisos-bandeja" },
];

/** Makes these sessions one work with several agents, as the surface remembers
    it. To be called before the shell is mounted: it is read as it starts. */
export async function workTogether(...ids) {
  const scope = await scopeKey("pipe", "/meltemi-ide");
  world.stored = { ...world.stored, workGroups: { [scope]: [...(world.stored.workGroups?.[scope] ?? []), ids] } };
}
