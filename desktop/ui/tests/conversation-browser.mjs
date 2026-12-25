// SPDX-License-Identifier: Apache-2.0
// The conversation that goes on, on the real shell and the real companion over
// a fake daemon (conversacion-que-continua 4.6): a paused conversation read as
// one thread and resumed in the same tab, a start that failed with its sentence
// and the instruction sent again, a conversation continued with a report seen
// and edited first, the gesture that pauses, and the same on the phone.
//
// `scripts/conversation-shots.mjs` runs this same page to keep screenshots: at
// each `shot()` it captures the screen, and without it `shot()` does nothing.
import { mount, unmount, tick } from "svelte";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import App from "../src/App.svelte";
import Mobile from "../src/Mobile.svelte";
import { setLocale } from "../src/lib/i18n";
import "../src/app.css";

const ROOT = "/meltemi-ide";
const A1 = "a1000000-0000-4000-8000-000000000001";
const A2 = "a2000000-0000-4000-8000-000000000002";
const A3 = "a3000000-0000-4000-8000-000000000003";
const B1 = "b1000000-0000-4000-8000-000000000001";
const C1 = "c1000000-0000-4000-8000-000000000001";
const D1 = "d1000000-0000-4000-8000-000000000001";

const stretch = (sessionId, conversationId, title, agentId, state, startedAt, more = {}) => ({
  sessionId, conversationId, title, agentId, projectRoot: ROOT, state, level: 2, agentCommand: [agentId],
  startedAt, resumable: false, mode: "semi", ...more,
});
const ev = (type, ts, payload) => ({ type, ts, payload });
const cause = {
  kind: "provider_handshake_failed", layer: "cli",
  detail: "El CLI no contestó en 60 segundos.", remedy: "Comprueba que el CLI arranca a mano.",
};

let sessions;
let threads;
let logs;
let calls;
let notified;

function reset() {
  calls = [];
  notified = [];
  sessions = [
    stretch(A1, A1, "Migrar la cola de avisos", "claude-code", "ended", "2026-08-16T08:36:00Z", { endedAt: "2026-08-16T09:00:00Z" }),
    stretch(A2, A1, "Migrar la cola de avisos", "claude-code", "ended", "2026-08-17T09:10:00Z", { endedAt: "2026-08-17T09:30:00Z", continuity: "resumed" }),
    stretch(B1, B1, "Arregla el build", "claude-code", "interrupted", "2026-12-24T07:00:00Z", { endedAt: "2026-12-24T07:00:05Z" }),
    stretch(C1, C1, "Compositor con memoria", "codex-cli", "ended", "2026-12-23T16:00:00Z", { endedAt: "2026-12-23T16:30:00Z" }),
    stretch(D1, D1, "Revisar las specs", "claude-code", "waiting_instruction", "2026-12-24T08:00:00Z"),
  ];
  const info = (conversationId, sessionId, title, agentId, stretches, pause, state = "paused") => ({
    conversationId, projectRoot: ROOT, title, agentCommand: [agentId], agentId, state, sessionId, stretches,
    startedAt: "2026-08-16T08:36:00Z", lastActivityAt: "2026-12-24T07:00:05Z", mode: "semi", pendingPermissions: 0,
    ...(pause ? { pause } : {}),
  });
  threads = [
    info(A1, A2, "Migrar la cola de avisos", "claude-code", 2,
      { reason: "user", since: "2026-08-17T09:30:00Z", failed: false, continuation: "resume", unsent: 0 }),
    info(B1, B1, "Arregla el build", "claude-code", 1,
      { reason: "start_failed", since: "2026-12-24T07:00:05Z", failed: true, phase: "handshake", cause, continuation: "retry", unsent: 1 }),
    info(C1, C1, "Compositor con memoria", "codex-cli", 1,
      { reason: "idle_timeout", since: "2026-12-23T16:30:00Z", failed: false, continuation: "handoff", unsent: 0 }),
    info(D1, D1, "Revisar las specs", "claude-code", 1, null, "waiting_instruction"),
  ];
  const chunk = (text) => ({ update: { sessionUpdate: "agent_message_chunk", content: { type: "text", text } } });
  logs = {
    [A1]: [
      ev("session_started", "2026-08-16T08:36:00Z", { conversationId: A1, openedBy: "person" }),
      ev("instruction_queued", "2026-08-16T08:36:01Z", { instruction: "Migra la cola de avisos.", id: "a-1" }),
      ev("prompt_sent", "2026-08-16T08:36:02Z", { text: "Migra la cola de avisos.", instructionId: "a-1" }),
      ev("agent_update", "2026-08-16T08:40:00Z", chunk("Hecho: la cola flota en una esquina.")),
      ev("turn_completed", "2026-08-16T08:45:00Z", { stopReason: "end_turn" }),
      ev("session_ended", "2026-08-16T09:00:00Z", { reason: "idle_timeout" }),
    ],
    [A2]: [
      ev("session_started", "2026-08-17T09:10:00Z", { conversationId: A1, continuity: "resumed", model: "opus", effort: "alto" }),
      ev("instruction_queued", "2026-08-17T09:10:01Z", { instruction: "Y los permisos?", id: "a-2" }),
      ev("prompt_sent", "2026-08-17T09:10:02Z", { text: "Y los permisos?", instructionId: "a-2" }),
      ev("agent_update", "2026-08-17T09:11:00Z", chunk("Un aviso por sesión.")),
      ev("turn_completed", "2026-08-17T09:12:00Z", { stopReason: "end_turn" }),
      ev("session_ended", "2026-08-17T09:30:00Z", { reason: "user" }),
    ],
    [B1]: [
      ev("session_started", "2026-12-24T07:00:00Z", { conversationId: B1, openedBy: "person" }),
      ev("instruction_queued", "2026-12-24T07:00:01Z", { instruction: "Arregla el build de Windows", id: "b-1" }),
      ev("error", "2026-12-24T07:00:04Z", { kind: "acp", detail: "the CLI refused the connection", phase: "handshake", cause }),
      ev("instruction_unsent", "2026-12-24T07:00:05Z", { instruction: "Arregla el build de Windows", id: "b-1", reason: "error" }),
      ev("session_ended", "2026-12-24T07:00:05Z", { reason: "error" }),
    ],
    [C1]: [
      ev("session_started", "2026-12-23T16:00:00Z", { conversationId: C1, openedBy: "person" }),
      ev("instruction_queued", "2026-12-23T16:00:01Z", { instruction: "Diseña el compositor.", id: "c-1" }),
      ev("prompt_sent", "2026-12-23T16:00:02Z", { text: "Diseña el compositor.", instructionId: "c-1" }),
      ev("agent_update", "2026-12-23T16:10:00Z", chunk("Propuesta lista.")),
      ev("turn_completed", "2026-12-23T16:15:00Z", { stopReason: "end_turn" }),
      ev("session_ended", "2026-12-23T16:30:00Z", { reason: "idle_timeout" }),
    ],
    [D1]: [
      ev("session_started", "2026-12-24T08:00:00Z", { conversationId: D1, openedBy: "person" }),
      ev("prompt_sent", "2026-12-24T08:00:02Z", { text: "Revisa las specs." }),
      ev("turn_completed", "2026-12-24T08:01:00Z", { stopReason: "end_turn" }),
    ],
  };
}
reset();

const conversationOf = (id) => sessions.find((one) => one.sessionId === id)?.conversationId ?? id;
const threadLines = (id) => {
  const conversation = conversationOf(id);
  return sessions
    .filter((one) => one.conversationId === conversation)
    .sort((a, b) => a.startedAt.localeCompare(b.startedAt))
    .flatMap((one) => (logs[one.sessionId] ?? []).map((event) => JSON.stringify(event)));
};

/** The daemon opens the next stretch of conversation A, as it does on `resume`. */
async function resumeA(instruction) {
  const at = "2026-12-24T10:00:00Z";
  sessions = sessions.map((one) => (one.sessionId === A2 ? one : one));
  sessions.push(stretch(A3, A1, "Migrar la cola de avisos", "claude-code", "active", at, { continuity: "resumed", mode: "manual" }));
  threads = threads.map((one) =>
    one.conversationId === A1 ? { ...one, state: "active", sessionId: A3, stretches: 3, pause: undefined, mode: "manual" } : one);
  logs[A3] = [
    ev("session_started", at, { conversationId: A1, continuity: "resumed", model: "opus", effort: "alto" }),
    ev("instruction_queued", at, { instruction, id: "a-3" }),
    ev("prompt_sent", at, { text: instruction, instructionId: "a-3" }),
    ev("agent_update", at, { update: { sessionUpdate: "agent_message_chunk", content: { type: "text", text: "Retomo: sigo con los permisos." } } }),
  ];
  for (const event of logs[A3]) {
    await emit("daemon:incoming", { method: "session/event", params: { sessionId: A3, event } });
  }
}

mockIPC((command, args) => {
  if (command === "ui_state_load") return { locale: "es", activeProject: ROOT, lastView: "sessions", updatesEnabled: false };
  if (command === "ui_state_save") return null;
  if (command === "onboarding_seen") return true;
  if (command === "updates_check" || command === "updates_state") {
    return { report: { checkedAt: 1, rows: [], selfUpdating: [] }, notice: [], switchOn: true, configOff: false };
  }
  if (command === "machines_list") return { machines: [], diagnostics: [] };
  if (command === "notice_state") return { configured: false };
  if (command === "companion_destination") return "fixture@example.invalid";
  if (command === "companion_connect") return null;
  if (command === "companion_key") return "ssh-ed25519 fixture";
  if (command === "daemon_notify") { notified.push(args); return null; }
  if (command !== "daemon_request") return null;
  const { method, params } = args;
  calls.push({ method, params });
  switch (method) {
    case "session/list": return { sessions };
    case "conversation/list": return { conversations: threads };
    case "project/list": return { projects: [{ projectKey: "k", root: ROOT, exists: true }] };
    case "change/list": return { changes: [] };
    case "fleet/list": return { agents: [] };
    case "forge/profiles": return [];
    case "lead/list": return { sessions: [] };
    case "permission/pending": return { pending: [] };
    case "permission/rules": return { rules: [] };
    case "conversation/log": {
      const lines = threadLines(params.conversationId);
      return { conversationId: conversationOf(params.conversationId), lines: lines.slice(params.offset, params.offset + params.limit),
        total: lines.length, offset: params.offset, stretches: [] };
    }
    case "conversation/watch": return { conversationId: conversationOf(params.conversationId), watching: params.watch };
    case "conversation/handoff-report":
      return { conversationId: C1, report: "Informe de traspaso\nInstrucciones: Diseña el compositor.\nÚltimo mensaje: Propuesta lista.", lines: 3, omitted: 0 };
    case "session/direct": {
      if (conversationOf(params.sessionId) === A1) {
        void resumeA(params.instruction);
        return { disposition: "resumed", sessionId: A3, conversationId: A1 };
      }
      return { disposition: params.handoff !== undefined ? "handed_off" : "retried", sessionId: params.sessionId };
    }
    default: return {};
  }
}, { shouldMockEvents: true });

function assert(check, message) { if (!check) throw Error(message); }
const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
async function until(predicate, message) {
  for (let i = 0; i < 100; i++) {
    await tick();
    if (predicate()) return;
    await pause(20);
  }
  throw Error(message);
}
const words = (node) => (node?.textContent ?? "").replace(/\s+/g, " ").trim();
const seen = (node) => node && node.offsetParent !== null;
const button = (label, from) =>
  [...from.querySelectorAll("button")].find((node) => seen(node) && words(node).includes(label));
const named = (label, from) =>
  [...from.querySelectorAll("button")].find((node) => seen(node) && node.getAttribute("aria-label") === label);
const directed = () => calls.filter(({ method }) => method === "session/direct").map(({ params }) => params);
/** A pause for the screenshots script; nothing without it. */
const shot = (name, selector = "") =>
  typeof window.meltemiShot === "function"
    ? new Promise((resolve) => { window.__shotDone = resolve; window.meltemiShot(JSON.stringify({ name, selector })); })
    : Promise.resolve();

const root = document.getElementById("session");
const phone = document.getElementById("home");
const panel = () => [...root.querySelectorAll('[role="tabpanel"]')].find(seen);
const tabs = () => root.querySelectorAll('[role="tab"]').length;
const field = () => panel()?.querySelector(".composer textarea");

try {
  setLocale("es");
  const app = mount(App, { target: root });
  await pause(100);
  await emit("daemon:state", { state: "connected", version: "0.2.62", uptimeSeconds: 1, sessions: 4, endpoint: "pipe" });
  await until(() => button("Migrar la cola de avisos", root), "The conversations did not load");

  // Scenario: Una conversación sin proceso no se lee como terminada
  const leaf = button("Migrar la cola de avisos", root);
  assert(words(leaf).includes("en pausa") && !words(root.querySelector("aside")).includes("finalizada"),
    "The sidebar did not say the conversation is paused: " + words(leaf));
  assert(root.querySelectorAll("aside .leaf").length >= 4 && [...root.querySelectorAll("aside .leaf")]
    .filter((node) => words(node).includes("Migrar la cola de avisos")).length === 1,
    "A conversation of two stretches took more than one row");

  // Scenario: Dos pausas, un hilo
  leaf.click();
  await until(() => panel()?.querySelectorAll('[role="separator"]').length === 2, "The thread did not draw its two pauses");
  const separators = [...panel().querySelectorAll('[role="separator"]')].map(words);
  assert(separators[0].includes("En pausa desde el 16 ago") && separators[0].includes("15 min sin actividad")
    && separators[0].includes("retomada el 17 ago") && separators[0].includes("opus, esfuerzo alto"),
    "The first separator did not say since when, why and how: " + separators[0]);
  assert(separators[1].includes("la pausaste tú"), "The last separator did not say its own reason: " + separators[1]);
  assert(words(panel()).includes("Hecho: la cola flota en una esquina.") && words(panel()).includes("Un aviso por sesión."),
    "The thread did not show the history of both stretches");
  const header = panel().querySelector("header");
  assert(words(header).includes("en pausa") && words(header).includes("Empezó el 16 ago"),
    "The header did not say the pause and the day: " + words(header));
  assert(!words(header).includes("finalizada"), "The header said finished");

  // Scenario: Una conversación en pausa se retoma escribiendo
  await until(() => words(panel()).includes("En pausa. Al enviar, Claude Code retoma la conversación donde quedó."),
    "The composer did not say what writing will do");
  assert(field(), "The composer of a paused conversation was withdrawn");
  assert(named("Retomar", panel()), "The send control did not name the action");
  await shot("desktop-paused", "main");

  // Scenario: La autonomía se baja antes de retomar
  const choice = panel().querySelector('.pauseNote select');
  assert(words(panel().querySelector(".pauseNote .mode")).includes("Se retomará en «Edita solo»"),
    "The pause did not say the autonomy it resumes in");
  choice.value = "manual";
  choice.dispatchEvent(new Event("change", { bubbles: true }));
  await until(() => words(panel().querySelector(".pauseNote .mode")).includes("Se retomará en «Pregunta todo»"),
    "Lowering the autonomy was not said before sending");
  assert(!document.querySelector(".confirm, [role='alertdialog']"), "Lowering the autonomy asked for a confirmation");

  // Scenario: Retomar no abre otra pestaña
  const before = tabs();
  field().value = "Sigue con los permisos";
  field().dispatchEvent(new Event("input", { bubbles: true }));
  await tick();
  named("Retomar", panel()).click();
  await until(() => directed().length === 1, "Sending did not direct the conversation");
  const sent = directed()[0];
  assert(sent.detach === true && sent.mode === "manual" && sent.handoff === undefined && sent.instruction === "Sigue con los permisos",
    "The continuation was not asked as declared: " + JSON.stringify(sent));
  await until(() => words(panel()).includes("Retomo: sigo con los permisos."), "The reply did not arrive in the same tab");
  assert(tabs() === before, "Resuming opened another tab: " + before + " → " + tabs());
  await until(() => panel().querySelectorAll('[role="separator"]').length === 2,
    "The resumed stretch did not sit under the separator of its pause");
  await shot("desktop-resumed", "main");

  // Scenario: Tras un arranque fallido se ofrece reintentar
  // Scenario: La frase sale de la clase registrada
  button("Arregla el build", root.querySelector("aside")).click();
  await until(() => panel()?.querySelector('.failure:not(.headless)[data-failure="open"]'), "The failed start had no sentence");
  const failure = panel().querySelector('.failure:not(.headless)[data-failure="open"]');
  assert(words(failure).includes("Claude Code no arrancó. No se pudo abrir la sesión con el CLI."),
    "The failure was not said by its class: " + words(failure));
  assert(!words(panel()).includes("rechazó la conexión"), "The failure was deduced from the detail");
  await until(() => words(panel()).includes("Claude Code no arrancó: no se pudo abrir la sesión con el CLI. Tu mensaje no se envió."),
    "The composer did not say the cause and that the message was not sent");
  assert(button("Reintentar", panel()), "Trying again was not offered");

  // Scenario: El texto del agente se despliega en su sitio
  button("Ver lo que dijo el agente", failure).click();
  await until(() => words(failure).includes("Texto del agente, sin traducir"), "The agent's text did not unfold in place");
  assert(words(failure).includes("El CLI no contestó en 60 segundos.") && words(failure).includes("Comprueba que el CLI arranca a mano."),
    "The detail and the remedy were not the agent's: " + words(failure));
  assert(failure.querySelector('[translate="no"]'), "The agent's text was not marked as untranslated");
  assert(button("Abrir el registro", failure), "Opening the log was not offered");

  // Scenario: El mensaje que no salió no queda encolado
  const unsent = [...panel().querySelectorAll(".turn.human")].find((node) => words(node).includes("Arregla el build de Windows"));
  assert(words(unsent).includes("no enviada: el agente no arrancó") && !words(unsent).includes("encolada"),
    "The message that did not go out read as queued: " + words(unsent));
  await shot("desktop-failed-start", "main");

  // Scenario: Reenviar reintenta con el mismo texto
  field().value = "lo que estaba escribiendo";
  field().dispatchEvent(new Event("input", { bubbles: true }));
  await tick();
  button("Reenviar", unsent).click();
  await until(() => directed().length === 2, "Sending again directed nothing");
  assert(directed()[1].instruction === "Arregla el build de Windows" && directed()[1].sessionId === B1,
    "Sending again did not send the same text: " + JSON.stringify(directed()[1]));
  assert(field().value === "lo que estaba escribiendo", "Sending again took what was written in the field");

  // Scenario: Un agente que no retoma continúa con un informe
  button("Compositor con memoria", root.querySelector("aside")).click();
  await until(() => words(panel()).includes("Codex no puede retomar esta conversación. Al enviar, empieza de nuevo con un informe de lo hecho hasta aquí.")
    || words(panel()).includes("no puede retomar esta conversación"),
    "The composer did not say the agent starts anew with a report");
  await until(() => button("Ver el informe (3 líneas)", panel()), "Reading the report was not offered");
  assert(named("Continuar con un informe", panel()), "The send control did not say it continues with a report");

  // Scenario: El informe se edita antes de enviar
  button("Ver el informe (3 líneas)", panel()).click();
  await until(() => document.querySelector("dialog.handoff textarea"), "The report did not open to be edited");
  const dialog = document.querySelector("dialog.handoff");
  assert(words(dialog).includes("Lo compuso Meltemi con hechos del registro. Puedes editarlo antes de enviar."),
    "The report did not say who composed it");
  await shot("desktop-report", "dialog.handoff");
  const text = dialog.querySelector("textarea");
  text.value = "Informe editado por mí";
  text.dispatchEvent(new Event("input", { bubbles: true }));
  await tick();
  button("Listo", dialog).click();
  await until(() => !document.querySelector("dialog.handoff"), "The report did not close");
  field().value = "Sigue con el compositor";
  field().dispatchEvent(new Event("input", { bubbles: true }));
  await tick();
  named("Continuar con un informe", panel()).click();
  await until(() => directed().length === 3, "Continuing with a report directed nothing");
  assert(directed()[2].handoff === "Informe editado por mí", "The edited report did not travel: " + JSON.stringify(directed()[2]));

  // Scenario: Pausar dice lo que queda
  button("Revisar las specs", root.querySelector("aside")).click();
  await until(() => button("Opciones", panel()), "The live conversation had no options");
  button("Opciones", panel()).click();
  await until(() => button("Pausar", panel()), "Pausing was not offered");
  assert(!button("Finalizar agente", panel()), "The gesture was still called ending the agent");
  button("Pausar", panel()).click();
  await until(() => words(document.body).includes("Se cierra el proceso de Claude Code. La conversación queda aquí y se retoma al escribir."),
    "The confirmation did not say what stays");
  button("Cancelar", document.body).click();
  await unmount(app);

  // ------------------------------------------------------------------ phone ----
  reset();
  phone.style.width = "375px";
  const mobile = mount(Mobile, { target: phone });
  await pause(100);
  await emit("daemon:state", { state: "connected", version: "fixture", endpoint: "phone" });
  await until(() => button("Sesiones", phone), "The companion did not mount");
  button("Sesiones", phone).click();
  await until(() => document.getElementById("mobile-session-" + A2), "The phone did not list the conversations");

  // Scenario: Una conversación en pausa no se lee como terminada en el teléfono
  const rowA = document.getElementById("mobile-session-" + A2).closest("li");
  assert(words(rowA).includes("‖") && words(rowA).includes("en pausa") && !words(phone).includes("finalizada"),
    "The phone's row did not say paused: " + words(rowA));
  assert(!document.getElementById("mobile-session-" + A1), "The phone listed a stretch as its own row");

  // Scenario: El hilo del teléfono muestra las pausas
  document.getElementById("mobile-session-" + A2).click();
  await until(() => phone.querySelectorAll('[role="separator"]').length === 2, "The phone's thread did not show its pauses");
  await until(() => words(phone).includes("Al enviar, Claude Code retoma la conversación donde quedó."),
    "The phone did not say what sending will do");
  for (const control of phone.querySelectorAll(".pauseNote button, .pauseNote select, main .actions button")) {
    if (seen(control)) assert(control.getBoundingClientRect().height >= 48, "A control of the phone is under 48 px: " + words(control));
  }
  phone.querySelector("main")?.scrollTo(0, 1e6);
  await shot("phone-paused", "#home");

  // Scenario: Retomar desde el teléfono
  const box = phone.querySelector("main textarea");
  assert(box, "The phone withdrew the field of a paused conversation");
  box.value = "Sigue desde el teléfono";
  box.dispatchEvent(new Event("input", { bubbles: true }));
  await tick();
  button("Enviar", phone).click();
  await until(() => directed().length === 1, "The phone did not direct the conversation");
  assert(directed()[0].detach === true && directed()[0].sessionId === A2, "The phone did not ask to be detached: " + JSON.stringify(directed()[0]));
  await until(() => words(phone).includes("Retomo: sigo con los permisos."), "The phone did not show the reply in the same thread");
  assert(!phone.querySelector("main textarea")?.disabled, "The phone kept the field waiting for the turn");

  // Scenario: El teléfono dice qué va a pasar
  // Scenario: El informe no se edita en el teléfono
  button("Volver a Sesiones", phone).click();
  await until(() => document.getElementById("mobile-session-" + C1), "The list did not come back");
  document.getElementById("mobile-session-" + C1).click();
  await until(() => words(phone).includes("no puede retomar esta conversación"), "The phone did not say the agent starts anew");
  await until(() => button("Ver el informe (3 líneas)", phone), "The phone did not offer to read the report");
  assert(button("Enviar sin informe", phone), "The phone did not offer to send without the report");
  button("Ver el informe (3 líneas)", phone).click();
  await until(() => document.querySelector("dialog.handoff"), "The report did not open on the phone");
  assert(!document.querySelector("dialog.handoff textarea") && document.querySelector("dialog.handoff pre"),
    "The phone offered to edit the report");
  button("Cerrar", document.querySelector("dialog.handoff")).click();

  // Scenario: El teléfono no abre conversaciones
  assert(!button("Nueva sesión", phone) && !button("Nueva conversación", phone) && !calls.some(({ method }) => method === "session/start"),
    "The phone offered to open a conversation");
  await unmount(mobile);

  document.getElementById("result").textContent = "CONVERSATION-BROWSER-PASS";
} catch (error) {
  document.getElementById("result").textContent = "FAIL " + error.stack;
}
