// SPDX-License-Identifier: Apache-2.0
// The mode that stops asking, on the desktop and on the phone, over a fake
// daemon that keeps the real one's rule: no declaration, no mode
// (modo-sin-preguntas D3, D4, D7, D8, D9).
import { mount, unmount, tick } from "svelte";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import App from "../src/App.svelte";
import Mobile from "../src/Mobile.svelte";
import { setLocale } from "../src/lib/i18n";
import "../src/app.css";

const SESSION = "c0ffee00-0149-44ba-a0f1-b2728a81bc33";
const ROOT = "/tienda";
const options = [
  { name: "Allow once", optionId: "allow-once", kind: "allow_once" },
  { name: "Reject", optionId: "reject", kind: "reject_once" },
];
const by = (tool) => ({ effect: "allow", scope: "project", tool });

let session = {
  sessionId: SESSION, title: "Corregir el redondeo", state: "active", level: 2, mode: "semi",
  projectRoot: ROOT, agentCommand: ["claude"], agentId: "claude-code",
  startedAt: "2026-12-21T12:00:00Z", resumable: false,
};
/** What governs the fake session, as `permission/rules` says it. */
let governing = { until: undefined, returnsTo: undefined };
let rules = [
  { rule: { effect: "deny", scope: "project", commandPrefix: "git push" }, file: ROOT + "/.meltemi/permissions.toml" },
  { rule: { effect: "deny", scope: "global", tool: "fetch" } },
  { rule: { effect: "allow", scope: "session", commandPrefix: "npm test" } },
];
let restorePoint = "2026-12-21T10:42:00Z";
let companionStarted = false;
const calls = [];
const log = [
  { type: "prompt_sent", ts: "2026-12-21T12:00:01Z", payload: { text: "Corrígelo" } },
];
let call = 0;

/** Writes an event in the fake log and says so, as the daemon does. */
async function logged(type, payload) {
  log.push({ type, ts: "2026-12-21T12:00:10Z", payload });
  await emit("daemon:incoming", { method: "session/event", params: { sessionId: SESSION, event: { type, payload } } });
}
/** A call the mode granted, as the log holds it. */
async function grants(title) {
  const toolCallId = "t" + ++call;
  await logged("agent_update", { update: { sessionUpdate: "tool_call", toolCallId, title, status: "completed" } });
  await logged("permission_requested", { request: { toolCall: { toolCallId, title }, options } });
  await logged("permission_decided", { decidedBy: "rule", denied: false, mode: "full", rule: by("mode:full") });
}

mockIPC((command, args) => {
  if (command === "ui_state_load") return { locale: "es", activeProject: ROOT, lastView: "home", updatesEnabled: false };
  if (command === "onboarding_seen") return true;
  if (command === "companion_destination") return "fixture@example.invalid";
  if (command === "companion_connect") { companionStarted = true; return null; }
  if (command === "companion_key") return "ssh-ed25519 fixture";
  if (command !== "daemon_request") return null;
  const { method, params } = args;
  calls.push({ method, params });
  switch (method) {
    case "session/list": return { sessions: [session] };
    case "project/list": return { projects: [{ projectKey: "k", root: ROOT, exists: true }] };
    case "change/list": return { changes: [] };
    case "fleet/list": return { agents: [] };
    case "forge/profiles": return [];
    case "lead/list": return { sessions: [] };
    case "session/log": {
      const lines = log.map((event) => JSON.stringify(event));
      return { lines: lines.slice(params.offset, params.offset + params.limit), total: lines.length };
    }
    case "permission/pending": return { pending: [] };
    case "permission/rules":
      return { mode: session.mode, until: governing.until, returnsTo: governing.returnsTo, rules };
    case "checkpoint/list":
      return { checkpoints: restorePoint ? [{ change: "free", task: SESSION, createdAt: restorePoint }] : [] };
    case "session/start": {
      // The same rule at the start.
      if (params.mode === "full" && (params.acknowledged !== true || !params.until)) {
        throw Error("full takes until and acknowledged");
      }
      return {};
    }
    case "session/set-autonomy": {
      // The real daemon's rule, so that a surface that forgot the declaration
      // fails here as it would there.
      if (params.mode === "full") {
        if (params.acknowledged !== true || !params.until) throw Error("full takes until and acknowledged");
        if (session.mode !== "full") governing.returnsTo = session.mode;
        governing.until = params.until;
        session = { ...session, mode: "full" };
        return { mode: "full", until: params.until, resolved: 0 };
      }
      if (params.until) throw Error("until is only for full");
      session = { ...session, mode: params.mode };
      if (!params.mode) delete session.mode;
      governing = { until: undefined, returnsTo: undefined };
      return { mode: params.mode, resolved: 0 };
    }
    default: return {};
  }
}, { shouldMockEvents: true });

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
const words = (node) => node?.textContent.replace(/\s+/g, " ").trim() ?? "";
const seen = (node) => node && node.offsetParent !== null;
function button(label, from) {
  return [...from.querySelectorAll("button")].find((node) => seen(node) && words(node).includes(label));
}
function key(target, name, props = {}) {
  const event = new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true, ...props });
  target.dispatchEvent(event);
  return event;
}
const put = () => calls.filter(({ method }) => method === "session/set-autonomy").map(({ params }) => params);
/** The time the dialog ignores a press for, and a little more. */
const SETTLED = 560;

const root = document.getElementById("session");
const phone = document.getElementById("home");
phone.style.width = "375px";

try {
  setLocale("es");
  // ---------------------------------------------------------------- desktop ----
  const app = mount(App, { target: root });
  await until(() => root.querySelector("textarea"), "The composer did not mount");
  await emit("daemon:state", { state: "connected", version: "fixture", uptimeSeconds: 1, sessions: 1, endpoint: "pipe" });
  await until(() => button("Corregir el redondeo", root), "The session was not listed");
  const dialog = () => root.querySelector("[role=alertdialog]");
  const started = () => calls.filter(({ method }) => method === "session/start").map(({ params }) => params);

  // Scenario: El lanzador lo ofrece con la misma advertencia
  // A session can start in the mode, behind the same warning, and the launch
  // carries the declaration once.
  const launcher = () => [...root.querySelectorAll(".chip .face")].find((node) => seen(node) && words(node).startsWith("Autonomía"));
  button("Opciones", root).click();
  await until(() => launcher(), "The launcher did not show the autonomy");
  launcher().click();
  await until(() => button("Sin preguntas…", root), "The launcher did not offer the mode");
  button("Sin preguntas…", root).click();
  await until(() => dialog(), "The launcher did not open the warning");
  assert(words(dialog()).includes("Al arrancar se toma un punto de restauración") &&
    words(dialog()).includes("Lo que denegaste por escrito sigue denegado."),
    "The launcher's warning said: " + words(dialog()));
  key(document.activeElement, "Enter");
  await until(() => !dialog(), "Enter did not close the launcher's warning");
  assert(words(launcher()).includes("Según tus reglas"), "Enter chose the mode in the launcher");
  launcher().click();
  await until(() => button("Sin preguntas…", root), "The launcher's list did not open again");
  button("Sin preguntas…", root).click();
  await until(() => dialog(), "The launcher's warning did not open again");
  dialog().querySelector("input[value=session]").click();
  await pause(SETTLED);
  button("Activar sin preguntas", dialog()).click();
  await until(() => words(launcher()).includes("Sin preguntas · toda la sesión"), "The launcher did not say the mode: " + words(launcher()));
  assert(launcher().classList.contains("danger"), "The launcher's chip was not in the mode's tone");
  const draft = [...root.querySelectorAll("textarea")].find(seen);
  draft.value = "Compila y ajusta lo que haga falta";
  draft.dispatchEvent(new Event("input", { bubbles: true }));
  await until(() => !root.querySelector("button.send").disabled, "The launcher could not send");
  root.querySelector("button.send").click();
  await until(() => started().length === 1, "The launch was not sent");
  assert(started()[0].mode === "full" && started()[0].until === "session" && started()[0].acknowledged === true,
    "The launch did not carry its declaration: " + JSON.stringify(started()[0]));
  // Said for that launch, and spent with it.
  button("Nueva sesión", root)?.click();
  await until(() => !launcher() || words(launcher()).includes("Según tus reglas"),
    "The launcher kept the mode for the next launch: " + words(launcher()));

  button("Corregir el redondeo", root).click();
  const chip = () => [...root.querySelectorAll(".chip .face")].find((node) => seen(node) && words(node).startsWith("Autonomía"));
  await until(() => chip(), "The composer did not show the autonomy");

  // Scenario: Elegir el modo no lo activa todavía
  chip().click();
  await until(() => button("Sin preguntas…", root), "The mode was not offered in the list");
  const items = [...root.querySelectorAll(".menu .item")].map(words);
  assert(items[items.length - 1].startsWith("Sin preguntas…") && items[items.length - 1].includes("Pide confirmación"),
    "The mode was not the last entry, apart, with what it does: " + items.join(" | "));
  assert(root.querySelector(".menu .item.apart"), "The mode was not set apart from the others");
  button("Sin preguntas…", root).click();
  await until(() => dialog(), "Choosing the mode did not open its warning");
  assert(put().length === 0 && session.mode === "semi", "Choosing the mode changed it before any yes");

  // What the warning says, in words.
  const warning = words(dialog());
  assert(warning.includes("Trabajar sin preguntas") &&
    warning.includes("ejecutará comandos, usará la red y cambiará archivos dentro y fuera de este proyecto"),
    "The warning did not say what the agent will do: " + warning);
  assert(warning.includes("sigue denegado (2 reglas)"), "The warning did not count the written denies: " + warning);
  assert(warning.includes("registro de la sesión") && warning.includes("te seguirá esperando") &&
    warning.includes("aunque cierres la ventana") && warning.includes("configuración de Meltemi siguen pidiéndote"),
    "The warning left out what stays the same: " + warning);
  // Scenario: La advertencia dice si hay punto de restauración
  assert(warning.includes("Punto de restauración de las") && warning.includes("no lo que salga de él"),
    "The warning did not say what the restore point undoes: " + warning);
  assert(dialog().querySelector("input[value=turn]").checked, "The turn was not the reach chosen");
  assert(words(document.activeElement) === "Cancelar", "The focus did not start on cancel: " + words(document.activeElement));
  assert(!dialog().closest(".scrim").getAnimations().length && !dialog().getAnimations().length,
    "The warning moved");

  // Scenario: Enter no activa
  key(document.activeElement, "Enter");
  await until(() => !dialog(), "Enter did not close the warning");
  assert(put().length === 0, "Enter turned the mode on");

  // A press in the first half second does not count, wherever it lands.
  chip().click();
  await until(() => button("Sin preguntas…", root), "The list did not open again");
  button("Sin preguntas…", root).click();
  await until(() => dialog(), "The warning did not open again");
  button("Activar sin preguntas", dialog()).click();
  await tick();
  assert(put().length === 0 && dialog(), "A press as the warning appeared turned the mode on");
  // Nor Enter on the yes itself, once it can be pressed.
  await pause(SETTLED);
  button("Activar sin preguntas", dialog()).focus();
  key(document.activeElement, "Enter");
  await until(() => !dialog(), "Enter on the yes did not close the warning");
  assert(put().length === 0, "Enter on the yes turned the mode on");

  // Without a restore point it says what that means.
  restorePoint = null;
  chip().click();
  await until(() => button("Sin preguntas…", root), "The list did not open a third time");
  button("Sin preguntas…", root).click();
  await until(() => dialog(), "The warning did not open a third time");
  assert(words(dialog()).includes("no tiene punto de restauración") &&
    words(dialog()).includes("no se podrá deshacer desde Meltemi"),
    "A session with no restore point was not told so: " + words(dialog()));
  key(dialog(), "Escape");
  await until(() => !dialog(), "Escape did not close the warning");
  restorePoint = "2026-12-21T10:42:00Z";

  // The yes, for the turn.
  chip().click();
  await until(() => button("Sin preguntas…", root), "The list did not open a fourth time");
  button("Sin preguntas…", root).click();
  await until(() => dialog(), "The warning did not open a fourth time");
  await pause(SETTLED);
  button("Activar sin preguntas", dialog()).click();
  await until(() => put().length === 1, "The yes did not ask for the mode");
  assert(put()[0].mode === "full" && put()[0].until === "turn" && put()[0].acknowledged === true,
    "The request did not carry its reach and its declaration: " + JSON.stringify(put()[0]));
  await logged("autonomy_changed", { from: "semi", to: "full", until: "turn", declaredBy: "meltemi-desktop" });

  // Scenario: El modo se ve en tres sitios
  await until(() => words(chip()).includes("Sin preguntas · este turno"), "The composer did not say the mode and its reach: " + words(chip()));
  assert(chip().classList.contains("danger") && chip().querySelector("svg"), "The chip was not in the mode's tone with its symbol");
  assert(root.querySelector(".composer.full"), "The composer's frame did not carry the mode");
  const marks = () => [...root.querySelectorAll(".fullMark")].filter(seen);
  await until(() => marks().some((mark) => mark.closest("nav, aside, .sidebar, .tabs, [role=tablist]")) || marks().length >= 2,
    "The session's row did not carry the mark: " + marks().length);
  assert(marks().every((mark) => mark.querySelector("[aria-label='Corre sin preguntas']")), "A mark had no name");
  const bar = () => [...root.querySelectorAll("footer .seg.full")].find(seen);
  await until(() => bar(), "The status bar did not say it");
  assert(words(bar()) === "1 sesión sin preguntas", "The status bar said: " + words(bar()));
  for (const still of [chip(), bar(), ...marks(), root.querySelector(".composer.full")]) {
    assert(still.getAnimations().length === 0, "Something about the mode was animated");
  }

  // Every call it grants says so.
  await grants("Bash: npm run build");
  await grants("Write: " + ROOT + "/.claude/settings.json");
  await until(() => [...root.querySelectorAll(".byFull")].filter(seen).length === 2,
    "The calls did not say who granted them: " + words(root.querySelector(".log") ?? root));
  assert(words(root.querySelector(".byFull")) === "concedido · sin preguntas", "A grant said: " + words(root.querySelector(".byFull")));

  // Scenario: Se sale con un gesto
  chip().click();
  await until(() => button("Volver a «Edita solo»", root), "The way back was not offered: " + words(root.querySelector(".menu")));
  assert(words(root.querySelector(".menu .item")).startsWith("Volver a «Edita solo»"), "The way back was not the first choice");
  key(chip(), "Escape");
  await until(() => !root.querySelector(".menu"), "Escape did not close the list");

  // Scenario: El final del turno deja su cuenta
  session = { ...session, mode: "semi" };
  governing = { until: undefined, returnsTo: undefined };
  await logged("autonomy_changed", { from: "full", to: "semi", cause: "turn_ended", granted: {
    governing: 1, commands: 1, network: 0, outside: 0, removals: 0, other: 0,
    governingFiles: [".claude/settings.json"] } });
  const account = () => root.querySelector("[data-autonomy=left]");
  await until(() => account(), "The end of the turn left no account");
  assert(words(account()).includes("Sin preguntas terminó con el turno. Concedió 2 llamadas: 1 comando y 1 archivo que cambia lo que el agente puede hacer."),
    "The account said: " + words(account()));
  assert(words(account().querySelector(".governing")).includes(".claude/settings.json"),
    "The file that governs was not named: " + words(account()));
  await until(() => words(chip()).includes("Edita solo") && !chip().classList.contains("danger"),
    "The composer did not go back to the mode it had: " + words(chip()));
  await until(() => !bar() && marks().length === 0, "The bar or the row kept saying it");
  // The way to where the stretch began.
  button("Ver el tramo", account()).click();
  await until(() => document.activeElement?.dataset?.autonomy === "entered", "The account did not lead to where the stretch began");
  assert(words(document.activeElement).includes("Sin preguntas hasta que termine este turno."),
    "The stretch began with: " + words(document.activeElement));

  // Leaving by hand takes one gesture and no question.
  chip().click();
  await until(() => button("Sin preguntas…", root), "The list did not open after the turn");
  button("Sin preguntas…", root).click();
  await until(() => dialog(), "The warning did not open after the turn");
  dialog().querySelector("input[value=session]").click();
  await pause(SETTLED);
  button("Activar sin preguntas", dialog()).click();
  await until(() => put().length === 2 && put()[1].until === "session", "The whole session was not asked for");
  await logged("autonomy_changed", { from: "semi", to: "full", until: "session", declaredBy: "meltemi-desktop" });
  await until(() => words(chip()).includes("Sin preguntas · toda la sesión"), "The reach was not the session: " + words(chip()));
  chip().click();
  await until(() => button("Volver a «Edita solo»", root), "The way back was not offered again");
  button("Volver a «Edita solo»", root).click();
  await until(() => put().length === 3, "Going back did not ask the daemon");
  assert(put()[2].mode === "semi" && put()[2].until === undefined && !dialog(), "Going back asked something: " + JSON.stringify(put()[2]));
  await until(() => words(chip()).includes("Edita solo"), "The composer did not show the mode it went back to");

  // Another client turns it on: nothing of that session's log reaches this
  // one, only where the session stands — and that is enough to say it.
  await emit("daemon:incoming", { method: "session/state", params: {
    sessionId: SESSION, projectRoot: ROOT, state: "active", since: "2026-12-21T12:30:00Z",
    pendingPermissions: 0, mode: "full" } });
  await until(() => bar() && marks().length > 0, "A mode another client turned on was not shown");
  // An older daemon says nothing of the mode, and nothing is taken for it.
  await emit("daemon:incoming", { method: "session/state", params: {
    sessionId: SESSION, projectRoot: ROOT, state: "active", since: "2026-12-21T12:30:01Z", pendingPermissions: 0 } });
  await pause(60);
  assert(bar(), "An affirmation that does not say the mode cleared it");
  await emit("daemon:incoming", { method: "session/state", params: {
    sessionId: SESSION, projectRoot: ROOT, state: "active", since: "2026-12-21T12:30:02Z",
    pendingPermissions: 0, mode: null } });
  await until(() => !bar() && marks().length === 0, "A mode that ended elsewhere stayed on screen");

  // Scenario: Retomar dice que ya no rige
  await logged("autonomy_changed", { from: "full", to: "semi", cause: "resumed" });
  await until(() => words(root).includes("Esta conversación corría sin preguntas. Ahora está en «Edita solo»."),
    "A continuation did not say that the mode is gone");
  await unmount(app);

  // ------------------------------------------------------------------ phone ----
  calls.length = 0;
  session = { ...session, mode: "semi" };
  governing = { until: undefined, returnsTo: undefined };
  const mobile = mount(Mobile, { target: phone });
  await until(() => companionStarted, "The companion did not start its transport");
  await emit("daemon:state", { state: "connected", version: "fixture", endpoint: "phone" });
  await until(() => button("Sesiones", phone), "The companion did not mount");
  button("Sesiones", phone).click();
  await until(() => button("Abrir", phone), "The sessions did not load");
  document.getElementById("mobile-session-" + SESSION).click();
  await until(() => phone.querySelector(".autonomy"), "The phone did not show the autonomy");
  phone.querySelector(".autonomy summary").click();
  await until(() => button("Sin preguntas…", phone), "The phone did not offer the mode");
  const choices = [...phone.querySelectorAll(".autonomy .mode")].map(words);
  assert(choices[choices.length - 1].startsWith("Sin preguntas…"), "The mode was not the last of the list: " + choices.join(" | "));
  button("Sin preguntas…", phone).click();
  const sheet = () => phone.querySelector("[role=alertdialog]") ?? document.querySelector("[role=alertdialog]");
  await until(() => sheet(), "The phone did not open the warning");
  assert(put().length === 0, "Choosing the mode on the phone changed it");
  assert(words(sheet()).includes("sigue denegado (2 reglas)") && words(sheet()).includes("Hasta cuándo") &&
    words(sheet()).includes("aunque cierres la ventana"), "The phone's warning was not the whole one: " + words(sheet()));
  for (const one of sheet().querySelectorAll("button")) {
    assert(one.getBoundingClientRect().height >= 44, "A target under 44 px: " + words(one));
  }
  assert(sheet().getBoundingClientRect().right <= innerWidth && phone.scrollWidth <= 375,
    "The warning did not fit the phone");

  // Scenario: Una pulsación no basta
  await pause(SETTLED);
  button("Activar sin preguntas", sheet()).click();
  await until(() => button("Pulsa otra vez: sin preguntas", sheet()), "The second step did not name the mode");
  assert(put().length === 0 && session.mode === "semi", "One press turned the mode on");
  button("Pulsa otra vez: sin preguntas", sheet()).click();
  await until(() => put().length === 1, "The second press did not ask for the mode");
  assert(put()[0].mode === "full" && put()[0].until === "turn" && put()[0].acknowledged === true,
    "The phone's request was " + JSON.stringify(put()[0]));
  await logged("autonomy_changed", { from: "semi", to: "full", until: "turn", declaredBy: "meltemi-companion" });

  // Scenario: La lista de sesiones lo marca
  await until(() => words(phone.querySelector(".autonomy summary")).includes("Sin preguntas · este turno"),
    "The phone's session did not say the mode: " + words(phone.querySelector(".autonomy summary")));
  assert(words(phone.querySelector(".unasked")) === "Sin preguntas" && phone.querySelector(".unasked svg"),
    "The session's header did not say it with its symbol and its word");

  // Scenario: Salir es inmediato
  button("Volver a «Edita solo»", phone).click();
  await until(() => put().length === 2, "Leaving was not immediate");
  assert(put()[1].mode === "semi" && !phone.querySelector(".sure") && !sheet(), "Leaving asked for a confirmation");
  await logged("autonomy_changed", { from: "full", to: "semi", cause: "person", granted: {
    governing: 0, commands: 3, network: 0, outside: 0, removals: 0, other: 0 } });
  await until(() => words(phone).includes("Concedió 3 llamadas: 3 comandos."), "The phone did not show the account: " + words(phone.querySelector("section")));
  await until(() => !phone.querySelector(".unasked"), "The header kept saying it");

  // In the list, while it runs.
  session = { ...session, mode: "full" };
  governing = { until: "session", returnsTo: "semi" };
  await logged("autonomy_changed", { from: "semi", to: "full", until: "session", declaredBy: "meltemi" });
  button("Volver a Sesiones", phone).click();
  await until(() => document.getElementById("mobile-session-" + SESSION), "The list of sessions did not come back");
  await until(() => words(phone.querySelector(".rows .unasked")) === "Sin preguntas", "The list did not mark the session");
  await unmount(mobile);

  document.getElementById("result").textContent = "FULL-BROWSER-PASS";
} catch (error) {
  document.getElementById("result").textContent = "FAIL " + error.stack;
}
