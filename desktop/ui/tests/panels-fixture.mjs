// SPDX-License-Identifier: Apache-2.0
// What the scenarios of the side panel share (paneles-a-un-gesto): a fake
// daemon with two conversations of one project, what the surface asks of its
// host, and the hands a scenario drives the real shell with. Nothing here
// asserts; `panels-browser.mjs` does, and `panels-shots.mjs` only looks.
import { tick } from "svelte";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";

export const FRONT = "11111111-0149-44ba-a0f1-b2728a81bc33";
export const OTHER = "22222222-0149-44ba-a0f1-b2728a81bc33";
const row = (sessionId, title, agentId, projectRoot) => ({
  sessionId, title, agentId, projectRoot, state: "active", level: 2, agentCommand: [agentId],
  startedAt: "2026-12-24T10:42:00Z", resumable: false,
});
const sessions = [
  row(FRONT, "Migrar la cola de avisos", "claude-code", "/meltemi-ide"),
  row(OTHER, "Crear tres agentes", "claude-code", "/meltemi-ide"),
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
};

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
  if (method === "lead/status") return { enabled: false, workers: [], questions: [], running: false, stopping: false };
  if (method === "permission/pending") return { pending: world.queue };
  if (method === "session/log") {
    return { lines: LOG.slice(params.offset, params.offset + params.limit), total: LOG.length };
  }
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
