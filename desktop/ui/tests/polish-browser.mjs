// SPDX-License-Identifier: Apache-2.0
// The owner's recording of 2026-12-18 as a scenario: the real shell over a fake
// daemon whose bridge reports its status again and again while a permission waits
// (pulido-de-la-sesion, aviso-de-version-en-calma).
import { mount, unmount, tick } from "svelte";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import App from "../src/App.svelte";
import { setLocale } from "../src/lib/i18n";
import "../src/app.css";

const SESSION = "46d7330a-0149-44ba-a0f1-b2728a81bc33";
let session = {
  sessionId: SESSION, title: "Crear tres agentes", state: "waiting_permission", level: 2,
  projectRoot: "/Scheduled", agentCommand: ["claude"], agentId: "claude-code",
  startedAt: "2026-12-18T21:57:39Z", resumable: false,
};
let queue = [{
  requestId: "r1", sessionId: SESSION, tool: "search", summary: "Glob: .claude/agents/*.md",
  expired: false, waitingSeconds: 4,
  options: [
    { name: "Allow once", optionId: "allow-once", kind: "allow_once" },
    { name: "Reject", optionId: "reject", kind: "reject_once" },
  ],
}];
const blank = { type: "agent_update", ts: "2026-12-18T21:58:00Z", payload: { update: {
  sessionUpdate: "agent_thought_chunk", content: { type: "text", text: "" },
} } };
const log = [
  { type: "prompt_sent", ts: "2026-12-18T21:57:42Z", payload: { text: "Crea 3 agentes" } },
  blank, blank,
  { type: "agent_update", ts: "2026-12-18T21:58:10Z", payload: { update: {
    sessionUpdate: "tool_call", toolCallId: "t1", title: "Glob: .claude/agents/*.md", status: "in_progress",
  } } },
  { type: "permission_requested", ts: "2026-12-18T21:58:11Z", payload: { request: {
    toolCall: { toolCallId: "t1", title: "Glob: .claude/agents/*.md" }, options: queue[0].options,
  } } },
];
const newer = (dismissed) => {
  const row = {
    piece: "desktop", path: "C:/Program Files/Meltemi", channel: "msi", installed: "0.2.57",
    latest: "0.2.58", state: "newer", action: "apply",
  };
  return { report: { checkedAt: 1, rows: [row], selfUpdating: [] }, notice: dismissed ? [] : [row],
    switchOn: true, configOff: false };
};
let dismissed = false;
let saved = {};
let calls = [];
let reads = 0;
let resumable = false;

mockIPC((command, args) => {
  if (command === "ui_state_load") return { locale: "es", activeProject: "/Scheduled", lastView: "home" };
  if (command === "ui_state_save") { saved = args.state; return null; }
  if (command === "onboarding_seen") return true;
  if (command === "updates_check" || command === "updates_state") return newer(dismissed);
  if (command === "updates_dismiss") { dismissed = true; return null; }
  if (command !== "daemon_request") return null;
  const { method, params } = args;
  calls.push({ method, params });
  if (method === "session/list") return { sessions: [{ ...session, resumable }] };
  if (method === "project/list") return { projects: [{ projectKey: "k", root: "/Scheduled", exists: true }] };
  if (method === "change/list") return { changes: [] };
  if (method === "fleet/list") return { agents: [] };
  if (method === "forge/profiles") return [];
  if (method === "lead/list") return { sessions: [] };
  if (method === "permission/pending") {
    reads += 1;
    // The half second in which the old surface showed nothing.
    return new Promise((resolve) => setTimeout(() => resolve({ pending: queue }), 60));
  }
  if (method === "permission/decide") { queue = []; return {}; }
  if (method === "session/log") {
    const lines = log.map((event) => JSON.stringify(event));
    return { lines: lines.slice(params.offset, params.offset + params.limit), total: lines.length };
  }
  if (method === "session/direct") return { disposition: "queued", sessionId: SESSION, queuePosition: 1 };
  if (method === "session/start") return { sessionId: SESSION };
  return {};
}, { shouldMockEvents: true });

const root = document.getElementById("session");
const said = () => root.textContent;
function assert(check, message) { if (!check) throw Error(message); }
const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
async function until(predicate, message) {
  for (let i = 0; i < 80; i++) {
    await tick();
    if (predicate()) return;
    await pause(20);
  }
  throw Error(message);
}
const button = (label, from = root) =>
  [...from.querySelectorAll("button")].find((node) => node.textContent.replace(/\s+/g, " ").includes(label));
const status = (uptimeSeconds, endpoint = "pipe") =>
  emit("daemon:state", { state: "connected", version: "0.2.57", uptimeSeconds, sessions: 1, endpoint });
function key(target, name, props = {}) {
  const event = new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true, ...props });
  target.dispatchEvent(event);
  return event;
}
function write(field, text) {
  field.focus();
  field.value = text;
  field.dispatchEvent(new Event("input", { bubbles: true }));
}
const started = () => calls.filter(({ method }) => method === "session/start");
const directed = () => calls.filter(({ method }) => method === "session/direct");

try {
  setLocale("es");
  const app = mount(App, { target: root });
  await until(() => root.querySelector("textarea"), "The composer did not mount");
  await status(1);
  await until(() => button("esperando"), "The waiting permission was not announced");

  // --- the update: a card over the corner, then a word in the status bar ------
  const strip = root.querySelector("nav.desktopMenu");
  assert(!strip.textContent.includes("Actualizaciones"), "The top strip still carries the update button");
  await until(() => root.querySelector(".updateNotice"), "The new version was not announced");
  assert(!root.querySelector("footer .newer"), "The status bar repeated what the card says");
  button("Más tarde").click();
  await until(() => !root.querySelector(".updateNotice"), "Later did not put the card away");
  await until(() => root.querySelector("footer .newer")?.textContent.includes("0.2.58"),
    "The version put off was lost");
  root.querySelector("footer .newer").click();
  await until(() => root.querySelector(".updateNotice")?.textContent.includes("0.2.58"),
    "The status bar did not bring the card back");
  // The card is a notice like the others: it sits in their region, and left
  // alone it leaves at the end of its life, which counts as "Later".
  assert(root.querySelector(".notices .updateNotice"), "The update card kept a place of its own");
  dismissed = false;
  await pause(10_200);
  assert(!root.querySelector(".updateNotice"), "The update card stayed past its life");
  assert(dismissed, "Leaving on its own did not count as Later");
  await until(() => root.querySelector("footer .newer")?.textContent.includes("0.2.58"),
    "The version that left on its own was lost");

  // --- Enter in the new-session composer --------------------------------------
  const box = root.querySelector("textarea");
  write(box, "una línea");
  assert(!key(box, "Enter", { shiftKey: true }).defaultPrevented, "Shift+Enter did not reach the field");
  key(box, "Enter", { isComposing: true });
  await pause(20);
  assert(started().length === 0, "A line break or a composition started a session");
  assert(key(box, "Enter").defaultPrevented, "Enter was left to the field");
  await until(() => started().length === 1, "Enter did not start the session");
  assert(started()[0].params.instruction === "una línea", "The session started with another text");

  // --- the permission that waits ----------------------------------------------
  await until(() => root.querySelector(".ask .answers button"), "The session did not ask where one writes");
  assert(button("Permitir una vez") && button("Rechazar"), "A generic label was left in English");
  assert(said().includes("quiere buscar en archivos") && !said().includes("sobre search"), "The kind was said in protocol");
  assert(!said().includes("agent_thought_chunk") && !said().includes("sessionUpdate"),
    "The conversation showed the protocol");
  assert(!said().includes("el agente envió"), "A fragment with nothing in it drew a line");
  assert(!root.querySelector(".notices .notice"), "A permission left a notice");

  // The card may arrive now, in the middle of a decision.
  root.querySelector("footer .newer").click();
  await until(() => root.querySelector(".updateNotice"), "The card did not open over the session");
  const card = root.querySelector(".updateNotice").getBoundingClientRect();
  const composer = [...root.querySelectorAll(".composer")].find((node) => node.offsetParent).getBoundingClientRect();
  assert(card.bottom <= composer.top || card.left >= composer.right, "The update card covered the composer");
  button("Más tarde").click();

  let vanished = 0;
  const watch = new MutationObserver(() => {
    if (!root.querySelector(".ask .answers button") || !button("esperando")) vanished += 1;
  });
  watch.observe(root, { childList: true, subtree: true });
  const before = reads;
  for (let second = 3; second < 23; second += 2) {
    await status(second);
    await pause(40);
  }
  watch.disconnect();
  assert(vanished === 0, "The waiting permission blinked " + vanished + " times");
  assert(reads === before, "A status of the same link asked for the queue " + (reads - before) + " times");

  // --- twelve of them pile nothing --------------------------------------------
  for (let i = 0; i < 12; i++) {
    await emit("daemon:incoming", { method: "permission/request", params: { sessionId: SESSION } });
  }
  await pause(80);
  assert(!root.querySelector(".notices .notice"), "Twelve permissions piled notices");

  // --- deciding works at once, and says nothing --------------------------------
  // The surface counts no answer in a request's first half second, and this
  // scenario got here in about that long: the press waits until it can count.
  await pause(520);
  button("Permitir una vez", root.querySelector(".ask")).click();
  await until(() => calls.some(({ method }) => method === "permission/decide"), "The option did not decide");
  await emit("daemon:incoming", { method: "permission/changed", params: { pending: [] } });
  await emit("daemon:incoming", { method: "session/state", params: { sessionId: SESSION, state: "active" } });
  await until(() => !root.querySelector(".ask .answers button"), "The decided question stayed");
  assert(!root.querySelector(".notices .notice"), "A decision left a notice");

  // --- Enter behind a turn in flight queues ------------------------------------
  const field = [...root.querySelectorAll("textarea")].find((node) => node.offsetParent);
  assert(field.placeholder.includes("Enter encola"), "The field did not say that Enter queues");
  write(field, "y luego esto");
  await until(() => button("Encolar"), "With a turn in flight the pair was not offered");
  key(field, "Enter");
  await until(() => directed().length === 1, "Enter did not queue the instruction");
  assert(!directed()[0].params.interrupt, "Enter interrupted the turn in flight");
  await until(() => field.value === "" && document.activeElement === field,
    "Sending did not leave the field empty and focused");
  write(field, "mejor esto");
  key(field, "Enter", { ctrlKey: true });
  await until(() => directed().length === 2, "Ctrl+Enter did not dispatch");
  assert(directed()[1].params.interrupt === true, "Ctrl+Enter did not relay the turn");

  // --- a session that ends says whether it can be resumed ----------------------
  resumable = true;
  session = { ...session, state: "ended" };
  await emit("daemon:incoming", { method: "session/state", params: { sessionId: SESSION, state: "ended" } });
  await until(() => root.querySelector('[aria-label="Reanudar"]'), "The ended session did not offer to resume");

  // --- the bar's edge -----------------------------------------------------------
  const bar = root.querySelector("aside");
  const edge = root.querySelector(".edge");
  const first = bar.offsetWidth;
  edge.focus();
  key(edge, "ArrowRight");
  await until(() => bar.offsetWidth === first + 16, "The arrow did not widen the bar");
  assert(saved.navWidth === first + 16, "The width was not remembered");
  key(edge, "End");
  await until(() => bar.offsetWidth > first + 16, "End did not reach the maximum");
  assert(bar.offsetWidth <= Math.floor(window.innerWidth * 0.45), "The bar took the view's room");
  key(edge, "Home");
  await until(() => bar.offsetWidth === 200, "Home did not reach the minimum");
  key(edge, "Delete");
  await until(() => bar.offsetWidth === first, "Delete did not return the default width");
  assert(saved.navWidth === null, "The default was remembered as a choice");

  // --- a new link does reconcile -------------------------------------------------
  const held = reads;
  await status(1, "another-pipe");
  await until(() => reads > held, "A new link did not ask for its queue");

  await unmount(app);
  document.getElementById("result").textContent = "POLISH-BROWSER-PASS";
} catch (error) {
  document.getElementById("result").textContent = "FAIL " + error.stack;
}
