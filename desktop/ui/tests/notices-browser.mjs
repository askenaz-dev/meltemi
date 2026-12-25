// SPDX-License-Identifier: Apache-2.0
// The notices that leave by themselves, on the real shell over a fake daemon
// (avisos-que-se-van): an error goes away at ten seconds and waits in the tray,
// twelve permissions of a session out of view are one notice, and nothing ever
// sits over where one writes or decides.
import { mount, unmount, tick } from "svelte";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import App from "../src/App.svelte";
import { setLocale } from "../src/lib/i18n";
import "../src/app.css";

const FRONT = "11111111-0149-44ba-a0f1-b2728a81bc33";
const OTHER = "22222222-0149-44ba-a0f1-b2728a81bc33";
const THIRD = "33333333-0149-44ba-a0f1-b2728a81bc33";
const row = (sessionId, title, agentId, projectRoot) => ({
  sessionId, title, agentId, projectRoot, state: "active", level: 2, agentCommand: [agentId],
  startedAt: "2026-12-24T10:00:00Z", resumable: false,
});
const sessions = [
  row(FRONT, "Migrar la cola de avisos", "claude-code", "/meltemi-ide"),
  row(OTHER, "Crear tres agentes", "claude-code", "/Scheduled"),
  row(THIRD, "Compositor con memoria", "codex-cli", "/meltemi-ide"),
];
const ask = (requestId, sessionId) => ({
  requestId, sessionId, tool: "execute", summary: "npm install", command: "npm install",
  expired: false, waitingSeconds: 1,
  options: [
    { name: "Allow once", optionId: "allow-once", kind: "allow_once" },
    { name: "Reject", optionId: "reject", kind: "reject_once" },
  ],
});
let queue = [];
let saved = {};
let decided = 0;
const popup = { shown: [], hidden: 0 };
const log = (text) => [JSON.stringify({ type: "prompt_sent", ts: "2026-12-24T10:00:02Z", payload: { text } })];

mockIPC((command, args) => {
  if (command === "ui_state_load") return { locale: "es", activeProject: "/meltemi-ide", lastView: "sessions" };
  if (command === "ui_state_save") { saved = args.state; return null; }
  if (command === "onboarding_seen") return true;
  if (command === "updates_check" || command === "updates_state") {
    return { report: { checkedAt: 1, rows: [], selfUpdating: [] }, notice: [], switchOn: true, configOff: false };
  }
  if (command === "machines_list") return { machines: [], diagnostics: [] };
  if (command === "notice_state") return { configured: false };
  if (command === "notice_popup_supported") return true;
  if (command === "notice_popup_show") { popup.shown.push(args); return null; }
  if (command === "notice_popup_hide") { popup.hidden += 1; return null; }
  if (command !== "daemon_request") return null;
  const { method, params } = args;
  if (method === "session/list") return { sessions };
  if (method === "project/list") {
    return { projects: [
      { projectKey: "a", root: "/meltemi-ide", exists: true }, { projectKey: "b", root: "/Scheduled", exists: true },
    ] };
  }
  if (method === "change/list") return { changes: [] };
  if (method === "fleet/list") return { agents: [] };
  if (method === "forge/profiles") return [];
  if (method === "lead/list") return { sessions: [] };
  if (method === "permission/pending") return { pending: queue };
  if (method === "permission/decide") { decided += 1; return {}; }
  if (method === "session/log") {
    const lines = log("Migra la cola de avisos a una región flotante.");
    return { lines: lines.slice(params.offset, params.offset + params.limit), total: lines.length };
  }
  return {};
}, { shouldMockEvents: true });

const root = document.getElementById("session");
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
const words = (node) => (node?.textContent ?? "").replace(/\s+/g, " ").trim();
const button = (label, from = root) =>
  [...from.querySelectorAll("button")].find((node) => words(node).includes(label));
const region = () => root.querySelector(".notices");
const cards = () => [...root.querySelectorAll(".notices .notice")];
const card = (text) => cards().find((node) => words(node).includes(text));
const shown = (node) => node && node.offsetParent !== null;
const composer = () => [...root.querySelectorAll(".composer")].find(shown);
const field = () => [...root.querySelectorAll(".composer textarea")].find(shown);
const box = (node) => node.getBoundingClientRect();
const overlaps = (a, b) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
const places = () => [composer(), root.querySelector("main"), root.querySelector("footer"), root.querySelector("aside")]
  .map((node) => { const r = box(node); return [r.left, r.top, r.width, r.height].map(Math.round).join(","); })
  .join(" | ");
const pushed = (method, params) => emit("daemon:incoming", { method, params });
const state = (sessionId, next) => pushed("session/state", { sessionId, state: next });
/**
 * Copies the whole log of the session in front: the action whose outcome the
 * notices say. It lives in the log tab of the session's panel, so the panel is
 * opened for it and closed again, leaving the screen as it was.
 */
async function copyAll() {
  root.querySelector('header .panelMenu button[aria-haspopup="menu"]').click();
  await until(() => root.querySelector('.panelMenu [data-entry="log"]'), "The session's menu did not offer its log");
  root.querySelector('.panelMenu [data-entry="log"]').click();
  await until(() => button("Copiar todo"), "The log tab did not open");
  button("Copiar todo").click();
  root.querySelector('[data-side-panel] button.hide').click();
  await until(() => !root.querySelector("[data-side-panel]"), "The panel did not close");
}
const bell = () => root.querySelector("footer button.bell");
const tray = () => root.querySelector("footer .tray");

try {
  setLocale("es");
  const app = mount(App, { target: root });
  await pause(100);
  await emit("daemon:state", { state: "connected", version: "0.2.60", uptimeSeconds: 1, sessions: 3, endpoint: "pipe" });
  await until(() => button("Migrar la cola de avisos"), "The sessions did not load");
  button("Migrar la cola de avisos").click();
  await until(() => field(), "The session in front has no composer");
  assert(region() && cards().length === 0, "The region of the notices is not there before any notice");

  // --- an error leaves at ten seconds, and it waits in the tray ----------------
  const before = places();
  const typing = field();
  typing.focus();
  const clipboard = { fails: true };
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: {
    writeText: () => (clipboard.fails ? Promise.reject(Error("denied")) : Promise.resolve()),
  } });
  await copyAll();
  await until(() => card("no se pudo copiar"), "A failed action raised no notice");
  typing.focus();
  const failure = card("no se pudo copiar");
  assert(words(failure).includes("Error"), "The notice did not say its class in a word");
  assert(failure.getAttribute("role") === "alert", "A failure did not interrupt a screen reader");
  assert(failure.querySelector("svg"), "The notice did not say its class with an icon");
  assert(places() === before, "A notice moved the view: " + before + " → " + places());
  assert(document.activeElement === typing, "A notice took the focus from who was writing");
  await pause(60);
  assert(box(region()).bottom <= box(composer()).top, "The notice covered the composer");
  assert(box(region()).width <= 360, "The region is wider than a notice");
  assert(getComputedStyle(region()).position === "fixed", "The notices take room from the view");
  await pause(9_500);
  assert(card("no se pudo copiar"), "The error left before its ten seconds");
  await pause(700);
  assert(!card("no se pudo copiar"), "The error stayed past its ten seconds");
  assert(places() === before, "A notice that left moved the view");
  await until(() => words(bell()).includes("1"), "The status bar did not count the error nobody saw");
  bell().click();
  await until(() => tray(), "The tray did not open");
  assert(words(tray()).includes("no se pudo copiar") && words(tray()).includes("sin ver"),
    "The tray did not keep the error as unseen");
  assert(!words(bell()).includes("1"), "Opening the tray did not leave the count at zero");
  assert(document.activeElement === tray(), "The tray did not take the focus it was opened for");
  tray().dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
  await until(() => !tray(), "Escape did not close the tray");
  assert(document.activeElement === bell(), "Closing the tray lost the focus");

  // A confirmation keeps its six seconds, whatever the life.
  clipboard.fails = false;
  await copyAll();
  await until(() => cards().length === 1, "A confirmation raised no notice");
  await pause(6_300);
  assert(cards().length === 0, "A confirmation outlived its six seconds");

  // --- twelve permissions out of view are one notice ---------------------------
  for (let n = 1; n <= 12; n++) {
    queue = [...queue, ask("o" + n, OTHER)];
    await pushed("permission/changed", { pending: queue });
  }
  await until(() => card("Crear tres agentes espera tu decisión"), "A session out of view that asks raised no notice");
  assert(cards().length === 1, "Twelve permissions out of view piled " + cards().length + " notices");
  assert(words(cards()[0]).includes("12 permisos"), "The notice did not carry its count");
  assert(words(cards()[0]).includes("Te espera"), "The notice did not say that something waits");
  assert(!button("Permitir", region()) && !button("Rechazar", region()), "A notice offered to decide a permission");
  assert(button("Ir a responder", region()), "The notice did not offer to go and answer");

  // The same from the session in view leaves no notice: the question is in its
  // composer. The composer grows with it, and the region steps up above it.
  queue = [...queue, ask("f1", FRONT)];
  await pushed("permission/changed", { pending: queue });
  await pushed("session/state", { sessionId: FRONT, state: "waiting_permission" });
  await until(() => composer().querySelector(".ask .answers button"), "The session in view did not ask in its composer");
  assert(cards().length === 1, "A permission of the session in view left a notice");
  await pause(120);
  assert(!overlaps(box(region()), box(composer())), "The notice covered the composer that grew");
  assert(!overlaps(box(region()), box(composer().querySelector(".ask"))),
    "The notice covered the options of a permission that waits");

  // --- a turn that finishes ------------------------------------------------------
  await state(THIRD, "waiting_instruction");
  await until(() => card("Compositor con memoria terminó su turno"), "A turn that finished out of view left no notice");
  assert(words(card("Compositor con memoria terminó su turno")).includes("Turno terminado"),
    "The finished turn did not say its class");
  queue = queue.filter((item) => item.sessionId !== FRONT);
  await pushed("permission/changed", { pending: queue });
  await state(FRONT, "active");
  await state(FRONT, "waiting_instruction");
  await pause(80);
  assert(!card("Migrar la cola de avisos terminó su turno"), "A turn that finished in view left a notice");

  // --- the fourth notice is counted ------------------------------------------------
  await pushed("permission/timeout", { sessionId: OTHER });
  await until(() => card("Venció un permiso en Crear tres agentes"), "An expired permission was not said by its session");
  clipboard.fails = true;
  await copyAll();
  await until(() => button("+1 más", region()), "The fourth notice was not counted");
  assert(cards().length === 3, "The region showed " + cards().length + " notices");
  button("+1 más", region()).click();
  await until(() => tray(), "The counter did not open the tray");
  assert(tray().querySelectorAll("li").length >= 4, "The tray did not list what the corner could not show");

  // From the tray one goes to what a notice names.
  const finished = [...tray().querySelectorAll("li")].find((node) => words(node).includes("Compositor con memoria"));
  button("Ir", finished).click();
  await until(() => words(root.querySelector('[role="tab"][aria-selected="true"]')).includes("Compositor con memoria"),
    "The tray did not open the session a notice names");
  assert(!tray(), "The tray stayed open over the session it led to");

  // --- going to answer lands on the question ----------------------------------------
  await until(() => button("Ir a responder", region()), "The waiting notice left before it was followed");
  button("Ir a responder", region()).click();
  await until(() => words(root.querySelector('[role="tab"][aria-selected="true"]')).includes("Crear tres agentes"),
    "The notice did not open its session");
  await until(() => document.activeElement?.closest(".ask .answers"), "Going to answer did not leave the focus on the question");
  assert(!card("Crear tres agentes espera tu decisión"), "The notice stayed with its session in view");
  assert(decided === 0, "Following a notice decided a permission");

  // --- a hand on a notice stops every clock ------------------------------------------
  await copyAll();
  await until(() => card("no se pudo copiar"), "The error to hold was not raised");
  region().dispatchEvent(new PointerEvent("pointerenter"));
  await pause(25_000);
  assert(card("no se pudo copiar"), "A notice left under the pointer that held it");
  region().dispatchEvent(new PointerEvent("pointerleave"));
  await pause(9_500);
  assert(card("no se pudo copiar"), "Leaving the notice resumed its clock instead of restarting it");
  await pause(800);
  assert(!card("no se pudo copiar"), "The notice stayed after the pointer left");

  // --- settings: the corner, the life and the rehearsal ------------------------------
  button("Ajustes", root.querySelector("aside")).click();
  await until(() => root.querySelector("#tab-settings-notices"), "Settings has no place for the notices");
  root.querySelector("#tab-settings-notices").click();
  await until(() => button("Probar aviso"), "Settings does not offer to try a notice");
  for (const stale of cards()) stale.querySelector("button.close")?.click();
  button("Arriba a la derecha").click();
  await until(() => saved.noticeCorner === "top", "The corner chosen was not kept");
  button("Probar aviso").click();
  await until(() => card("Aviso de prueba"), "The test notice did not appear");
  await pause(60);
  const bar = box(root.querySelector(".main > header"));
  assert(region().classList.contains("top") && Math.abs(box(region()).top - bar.bottom) <= 16,
    "The test notice did not appear in the corner just chosen");
  // Outside the window it goes by the way chosen: Meltemi's own popup, handed
  // the same corner and the words to draw, and no way to decide.
  await until(() => popup.shown.length > 0, "The rehearsal was not handed to the popup");
  const handed = popup.shown[popup.shown.length - 1];
  assert(handed.corner === "top" && handed.sheet.cards[0].title === "Aviso de prueba",
    "The popup was not handed the test notice in the chosen corner");
  card("Aviso de prueba").querySelector("button.close").click();

  button("20 s").click();
  await until(() => saved.noticeLife === 20, "The life chosen was not kept");
  button("Probar aviso").click();
  await until(() => card("Aviso de prueba"), "The test notice did not come back");
  await pause(10_500);
  assert(card("Aviso de prueba"), "A life of twenty seconds ended at ten");
  await pause(10_000);
  assert(!card("Aviso de prueba"), "The notice outlived the twenty seconds chosen");

  button("Hasta que los cierre").click();
  await until(() => saved.noticeLife === 0, "Switching the life off was not kept");
  button("Probar aviso").click();
  await until(() => card("Aviso de prueba"), "The test notice did not come back");
  await pause(30_000);
  assert(card("Aviso de prueba"), "A notice left although its life was switched off");
  card("Aviso de prueba").querySelector("button.close").click();
  await until(() => !card("Aviso de prueba"), "The person could not close the notice");

  // --- the connection banner is not a notice: it has no life -----------------------
  button("10 s").click();
  await until(() => saved.noticeLife === 10, "The life was not set back to ten seconds");
  await emit("daemon:state", { state: "unreachable", detail: "pipe closed", endpoint: "pipe" });
  await until(() => root.querySelector(".banner"), "The daemon going away raised no banner");
  assert(!root.querySelector(".notices .banner") && !root.querySelector(".banner .close"),
    "The connection banner can be closed like a notice");
  // Longer than any life a notice can be given.
  await pause(25_000);
  assert(words(root.querySelector(".banner")).includes("pipe closed"),
    "The connection banner left while the daemon was still unreachable");
  await emit("daemon:state", { state: "connected", version: "0.2.60", uptimeSeconds: 1, sessions: 3, endpoint: "pipe" });
  await until(() => !root.querySelector(".banner"), "The banner stayed after the daemon came back");

  await unmount(app);
  document.getElementById("result").textContent = "NOTICES-BROWSER-PASS";
} catch (error) {
  document.getElementById("result").textContent = "FAIL " + error.stack;
}
