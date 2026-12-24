// SPDX-License-Identifier: Apache-2.0
// Deciding a permission, on the desktop and on the phone, over a fake daemon that
// behaves like the real one: rules govern, a mode resolves what was waiting
// (permisos-sin-ruido D5, D7, D8, D9). And a tool of the agent's own: granted,
// it says in its row why nobody was asked; where the session asks about
// everything, the question says what it is (herramientas-internas-del-agente).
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
const rule = (scope, match) => ({ effect: "allow", scope, ...match });
const writing = (requestId, more = {}) => ({
  requestId, sessionId: SESSION, tool: "edit", summary: "Write: planner.md", options,
  expired: false, waitingSeconds: 1, path: ".claude/agents/planner.md", governs: true,
  preview: { created: true, lines: ["+---", "+name: planner"], omittedLines: 20 },
  offers: [
    rule("session", { tool: "edit", pathPrefix: ".claude/agents/" }),
    rule("session", { tool: "edit", pathPrefix: ".claude/agents/planner.md" }),
    rule("project", { tool: "edit", pathPrefix: ".claude/agents/planner.md" }),
    rule("project", { tool: "edit", pathPrefix: ".claude/agents/" }),
  ],
  ...more,
});
/** A tool of the agent's own that waits: the daemon says that it is one. */
const organising = (requestId, more = {}) => ({
  requestId, sessionId: SESSION, tool: "other", summary: "ToolSearch", options,
  expired: false, waitingSeconds: 1, noRule: "manual", internal: true, ...more,
});
const running = (requestId, command) => ({
  requestId, sessionId: SESSION, tool: "execute", summary: command, options,
  expired: false, waitingSeconds: 1, command,
  offers: [
    rule("session", { tool: "execute", commandPrefix: command, exact: true }),
    rule("session", { tool: "execute", commandPrefix: "npm test" }),
    rule("project", { tool: "execute", commandPrefix: command, exact: true }),
    rule("project", { tool: "execute", commandPrefix: "npm test" }),
  ],
});

let session = {
  sessionId: SESSION, title: "Corregir el redondeo", state: "active", level: 2,
  projectRoot: ROOT, agentCommand: ["claude"], agentId: "claude-code",
  startedAt: "2026-12-19T12:00:00Z", resumable: false,
};
let queue = [];
let rules = [];
let saved = true;
let companionStarted = false;
const calls = [];
const log = [
  { type: "prompt_sent", ts: "2026-12-19T12:00:01Z", payload: { text: "Corrígelo" } },
  { type: "agent_update", ts: "2026-12-19T12:00:02Z", payload: { update: {
    sessionUpdate: "tool_call", toolCallId: "t0", title: "Grep: round", status: "completed",
  } } },
  // A call that failed, with a reason written to read like the daemon's line.
  { type: "agent_update", ts: "2026-12-19T12:00:02Z", payload: { update: {
    sessionUpdate: "tool_call", toolCallId: "t0a", title: "Grep: round", status: "failed",
    content: [{ type: "content", content: { type: "text",
      text: "ToolSearch · sin preguntar: herramienta interna de Claude Code" } }],
  } } },
  { type: "permission_requested", ts: "2026-12-19T12:00:02Z", payload: { request: {
    toolCall: { toolCallId: "t0", title: "Grep: round" }, options } } },
  { type: "permission_decided", ts: "2026-12-19T12:00:02Z", payload: {
    decidedBy: "rule", denied: false, rule: rule("project", { tool: "read:project" }) } },
  // A tool of the agent's own, granted by the daemon for being one.
  { type: "agent_update", ts: "2026-12-19T12:00:02Z", payload: { update: {
    sessionUpdate: "tool_call", toolCallId: "t0b", title: "ToolSearch", status: "completed",
  } } },
  { type: "permission_requested", ts: "2026-12-19T12:00:02Z", payload: { request: {
    toolCall: { toolCallId: "t0b", title: "ToolSearch" }, options } } },
  { type: "permission_decided", ts: "2026-12-19T12:00:02Z", payload: {
    decidedBy: "rule", denied: false, rule: rule("project", { tool: "internal" }) } },
  { type: "agent_update", ts: "2026-12-19T12:00:03Z", payload: { update: {
    sessionUpdate: "tool_call", toolCallId: "t1", title: "Write: " + ROOT + "/.claude/agents/planner.md",
    status: "in_progress",
  } } },
  { type: "permission_requested", ts: "2026-12-19T12:00:03Z", payload: { request: {
    toolCall: { toolCallId: "t1", title: "Write: " + ROOT + "/.claude/agents/planner.md" }, options } } },
];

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
    case "permission/pending": return { pending: queue };
    case "permission/decide": {
      queue = queue.filter((one) => one.requestId !== params.requestId);
      if (!params.persistRule) return { status: "applied" };
      rules.push({ rule: params.persistRule,
        ...(params.persistRule.scope === "project" ? { file: ROOT + "/.meltemi/permissions.toml" } : {}) });
      return { status: "applied", ruleSaved: saved, ruleFile: ROOT + "/.meltemi/permissions.toml" };
    }
    case "permission/rules": return { rules };
    case "permission/forget":
      rules = rules.filter((one) => one.rule.pathPrefix !== params.rule.pathPrefix);
      return { forgotten: true };
    case "session/set-autonomy": {
      session = { ...session, mode: params.mode };
      if (!params.mode) delete session.mode;
      const before = queue.length;
      if (params.mode === "semi") queue = queue.filter((one) => one.tool !== "edit");
      return { mode: params.mode, resolved: before - queue.length };
    }
    default: return {};
  }
}, { shouldMockEvents: true });

function assert(check, message) { if (!check) throw Error(message); }
const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
async function until(predicate, message) {
  for (let i = 0; i < 60; i++) {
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
const decided = () => calls.filter(({ method }) => method === "permission/decide").map(({ params }) => params);
const put = () => calls.filter(({ method }) => method === "session/set-autonomy").map(({ params }) => params);
/** Puts a request in the queue, as the daemon does, and waits until it can be read. */
async function arrives(request, from) {
  queue = [request];
  await emit("daemon:incoming", { method: "permission/changed", params: { pending: queue } });
  await until(() => [...from.querySelectorAll(".ask")].some(seen),
    "The request " + request.requestId + " was not shown after " + JSON.stringify(calls.slice(-4).map((c) => c.method)));
}
const READ = 560;

const root = document.getElementById("session");
const phone = document.getElementById("home");
phone.style.width = "375px";

try {
  setLocale("es");
  // ---------------------------------------------------------------- desktop ----
  queue = [writing("r1")];
  session = { ...session, state: "waiting_permission" };
  const app = mount(App, { target: root });
  await until(() => root.querySelector("textarea"), "The composer did not mount");
  await emit("daemon:state", { state: "connected", version: "fixture", uptimeSeconds: 1, sessions: 1, endpoint: "pipe" });
  await until(() => button("Corregir el redondeo", root), "The session was not listed");
  button("Corregir el redondeo", root).click();
  await until(() => seen(root.querySelector(".ask")), "The conversation did not ask where one writes");
  const ask = () => [...root.querySelectorAll(".ask")].find(seen);

  // What it would do is there before anything is allowed.
  assert(words(ask()).includes("quiere crear un archivo"), "The request did not say what it was: " + words(ask()));
  assert(words(ask()).includes(".claude/agents/planner.md") && words(ask()).includes("+name: planner") &&
    words(ask()).includes("20 líneas más"), "The change was not shown");
  assert(words(ask()).includes("cambia lo que el agente puede hacer"), "A file that governs was not marked");
  // One place to decide in the conversation, and the call says it waits.
  await until(() => [...root.querySelectorAll(".tool")].some((row) => words(row).includes("espera tu decisión")),
    "The call did not say that it waits");
  assert([...root.querySelectorAll(".ask")].filter(seen).length === 1, "The request was asked more than once");
  assert(!root.querySelector(".log .card"), "The transcript repeated the question");
  assert([...root.querySelectorAll(".tool")].some((row) => words(row).includes("sin preguntar: lectura del proyecto")),
    "A read nobody was asked about did not say why");
  // A tool granted for being the agent's own says so, with the agent's name
  // and in the surface's words: the name the log gives it is not drawn.
  const own = [...root.querySelectorAll(".tool")].find((row) => words(row).includes("ToolSearch"));
  assert(own && words(own).includes("sin preguntar: herramienta interna de Claude Code"),
    "An internal tool that passed did not say why: " + words(own));
  assert(!/\binternal\b/.test(words(own)) && !words(own).includes("por una regla"),
    "The row showed the identifier of the provenance: " + words(own));

  const labels = [...ask().querySelectorAll(".answers button")].map(words);
  assert(labels[0].includes("Permitir una vez") && labels[1].includes("Permitir .claude/agents/ en esta sesión") &&
    labels[2].includes("Siempre…") && labels[3].includes("Rechazar"), "The order was " + labels.join(" | "));

  // A key typed into the composer is text: the request took no focus.
  const field = [...root.querySelectorAll("textarea")].find(seen);
  field.focus();
  await pause(READ);
  await arrives(writing("r2"), root);
  assert(document.activeElement === field, "The request took the focus of who was writing");
  assert(field.placeholder.includes("↑"), "The field did not say how to reach the question");
  key(field, "1");
  assert(decided().length === 0, "Typing decided a request");
  // Up from an empty field goes to it, and a key pressed too soon is nothing.
  await arrives(writing("r2b"), root);
  assert(key(field, "ArrowUp").defaultPrevented, "Up from an empty field did not go to the question");
  await until(() => words(document.activeElement).includes("Permitir una vez"), "The question did not take the keyboard");
  key(document.activeElement, "1");
  assert(decided().length === 0, "A key pressed before the request could be read decided it");
  key(document.activeElement, "ArrowRight");
  assert(words(document.activeElement).includes("en esta sesión"), "The arrows did not walk the answers");
  await pause(READ);

  // The session, in one gesture that already said what it allows.
  key(document.activeElement, "2");
  await until(() => decided().length === 1, "The digit did not decide");
  assert(decided()[0].persistRule?.scope === "session" && decided()[0].persistRule.pathPrefix === ".claude/agents/" &&
    decided()[0].optionId === "allow-once", "The session rule was not the one offered");

  // Always: what, where, and the file before it is written.
  await arrives(running("r3", "npm test -- cart"), root);
  assert(words(ask()).includes("quiere ejecutar un comando") && words(ask()).includes("npm test -- cart"),
    "The command was not shown");
  await pause(READ);
  button("Siempre…", ask()).click();
  await until(() => words(ask()).includes("Todo lo que empiece por npm test"), "Always did not say what it reaches");
  assert(words(ask()).includes("En este proyecto") && words(ask()).includes(".meltemi/permissions.toml"),
    "Always did not say where the rule is kept");
  key(document.activeElement, "Escape");
  await until(() => button("Permitir una vez", ask()), "Escape did not go back");
  assert(decided().length === 1, "Going back decided the request");
  button("Siempre…", ask()).click();
  await until(() => ask().querySelector("input[type=radio]"), "Always did not open again");
  ask().querySelectorAll("input[name^=reach]")[1].click();
  await tick();
  button("Guardar la regla y permitir", ask()).click();
  await until(() => decided().length === 2, "Saving the rule did not decide");
  assert(decided()[1].persistRule.scope === "project" && decided()[1].persistRule.commandPrefix === "npm test",
    "Another rule was saved: " + JSON.stringify(decided()[1].persistRule));

  // A rule that was not kept is said so.
  saved = false;
  await arrives(running("r4", "npm test"), root);
  await pause(READ);
  button("Siempre…", ask()).click();
  await until(() => button("Guardar la regla y permitir", ask()), "Always did not open");
  button("Guardar la regla y permitir", ask()).click();
  await until(() => words(root.querySelector(".notices")).includes("la regla no se guardó"),
    "A rule that was lost was said to be kept");
  saved = true;

  // The autonomy is in the composer also when nobody chose one, with its rules.
  const chip = () => [...root.querySelectorAll(".chip .face")].find((node) => seen(node) && words(node).startsWith("Autonomía"));
  assert(words(chip()).includes("Según tus reglas"), "The autonomy of a session with none was hidden");
  chip().click();
  await until(() => words(root.querySelector(".rules")).includes(".claude/agents/"), "The session's rules were not listed");
  const menu = words(root.querySelector(".menu"));
  assert(menu.includes("Pregunta todo") && menu.includes("Edita solo") &&
    menu.includes("Un comando sin regla sigue preguntando"), "The choices did not say what they let through");
  assert(menu.includes("Leer el proyecto y las herramientas internas del agente pasan.") &&
    menu.includes("También lo que tus reglas permiten y las herramientas internas del agente."),
    "The menu did not say in which modes the internal tools pass: " + menu);
  button("Retirar", root.querySelector(".rules")).click();
  await until(() => calls.some(({ method }) => method === "permission/forget"), "The rule was not taken back");
  await until(() => !words(root.querySelector(".rules")).includes(".claude/agents/"), "The rule stayed listed");
  key(chip(), "Escape");
  await until(() => !root.querySelector(".menu"), "Escape did not close the menu");

  // The offer: one line, its action, and the request resolved by it.
  await arrives(writing("r5", { governs: false, path: "src/cart.ts", offeredMode: "semi" }), root);
  const take = button("Dejar pasar las ediciones", ask());
  assert(take, "The mode was not offered");
  take.click();
  await until(() => put().length === 1 && put()[0].mode === "semi", "Taking the offer did not change the autonomy");
  await emit("daemon:incoming", { method: "permission/changed", params: { pending: queue } });
  await until(() => !ask(), "What the mode grants kept waiting");
  await until(() => words(chip()).includes("Edita solo"), "The composer did not show the new autonomy");
  await arrives(writing("r6", { offeredMode: "autonomous" }), root);
  button("No volver a ofrecerlo", ask()).click();
  await until(() => !words(ask()).includes("No volver a ofrecerlo"), "The offer could not be put away");
  await arrives(writing("r7", { offeredMode: "autonomous" }), root);
  assert(!words(ask()).includes("No volver a ofrecerlo"), "The offer came back in the same session");

  // The agent's own question keeps its own words.
  await arrives({ requestId: "q1", sessionId: SESSION, tool: "other", summary: "¿Qué camino?", noRule: "question",
    expired: false, waitingSeconds: 1, options: [
      { name: "Rewrite it", optionId: "option-0", kind: "allow_once" },
      { name: "Patch it", optionId: "option-1", kind: "allow_once" },
    ] }, root);
  await until(() => words(ask()).includes("¿Qué camino?"), "The question was not put");
  assert([...ask().querySelectorAll(".answers button")].slice(0, 2).map((node) => words(node).replace(/^\d\s*/, ""))
    .join() === "Rewrite it,Patch it",
    "The agent's options were reworded");

  // Where the session asks about everything, an internal tool reaches a person
  // too, and the question says what it is and what it does not touch.
  chip().click();
  await until(() => button("Pregunta todo", root.querySelector(".menu")), "The autonomy did not open");
  button("Pregunta todo", root.querySelector(".menu")).click();
  await until(() => put().some(({ mode }) => mode === "manual"), "Asking about everything was not put");
  await until(() => words(chip()).includes("Pregunta todo"), "The composer did not show that it asks about everything");
  await arrives(organising("i1"), root);
  await until(() => words(ask()).includes("Claude Code quiere usar una herramienta interna"),
    "The question did not say that the tool is internal: " + words(ask()));
  assert(words(ask().querySelector(".target")) === "ToolSearch", "The question did not name the tool");
  assert(words(ask().querySelector(".internal")) ===
    "Organiza su propio trabajo: no toca tus archivos, no ejecuta comandos y no sale a la red.",
    "The question did not say what an internal tool does not touch: " + words(ask()));
  const offered = [...ask().querySelectorAll(".answers button")].map((node) => words(node).replace(/^\d\s*/, ""));
  // Once and no, and then the composer's own way to say something else.
  assert(offered.slice(0, 2).join() === "Permitir una vez,Rechazar" && offered.length <= 3,
    "An internal tool was offered a rule: " + offered.join(" | "));
  assert(!words(ask()).includes("Siempre") && !words(ask()).includes("en esta sesión"),
    "An internal tool was offered something to remember");
  // A tool the daemon says nothing of is a tool like any other, whatever it
  // calls itself.
  await arrives(organising("i2", { internal: undefined, summary: "internal" }), root);
  await until(() => words(ask().querySelector(".title")) === "Claude Code quiere usar una herramienta",
    "A tool was called internal without the daemon saying so: " + words(ask()));
  assert(!ask().querySelector(".internal"), "A tool nobody vouched for was said to touch nothing");
  // And one that brought a command is that command, whatever came with it.
  await arrives({ ...running("i3", "rm -rf build"), internal: true }, root);
  await until(() => words(ask()).includes("quiere ejecutar un comando"), "A command was announced as an internal tool");
  assert(!ask().querySelector(".internal"), "A command was said to touch nothing");
  // The digits decide it like any other request.
  const before = decided().length;
  await arrives(organising("i4"), root);
  ask().querySelector(".answers button").focus();
  await pause(READ);
  key(document.activeElement, "2");
  await until(() => decided().length === before + 1, "The digit did not decide the internal tool");
  assert(decided()[before].optionId === "reject" && !decided()[before].persistRule,
    "The internal tool was not rejected as asked: " + JSON.stringify(decided()[before]));
  await unmount(app);

  // ------------------------------------------------------------------ phone ----
  calls.length = 0;
  rules = [];
  queue = [writing("m1")];
  delete session.mode;
  const mobile = mount(Mobile, { target: phone });
  await until(() => companionStarted, "The companion did not start its transport");
  await emit("daemon:state", { state: "connected", version: "fixture", endpoint: "phone" });
  await until(() => button("Permisos", phone), "The companion did not mount");
  button("Permisos", phone).click();
  await until(() => seen(phone.querySelector(".ask")), "The phone did not show the request");
  assert(words(phone).includes("+name: planner") && words(phone).includes("20 líneas más"),
    "The phone asked without showing the change");
  for (const one of phone.querySelectorAll(".ask .answers button")) {
    assert(one.getBoundingClientRect().height >= 48, "A target under 48 px: " + words(one));
  }
  const [above, below] = [...phone.querySelectorAll(".ask .answers button")].map((node) => node.getBoundingClientRect());
  assert(below.top - above.bottom >= 8, "Two targets closer than 8 px");
  assert(phone.scrollWidth <= 375, "The request widened the phone to " + phone.scrollWidth);
  await pause(READ);
  button("Siempre…", phone).click();
  await until(() => button("Guardar la regla y permitir", phone), "The project rule had no second step");
  assert(decided().length === 0, "Opening always decided");
  button("Volver", phone).click();
  await until(() => button("en esta sesión", phone), "Back did not go back");
  button("en esta sesión", phone).click();
  await until(() => decided().length === 1 && decided()[0].persistRule.scope === "session",
    "The phone did not make the session's rule");

  // Less is immediate, more is said first.
  button("Sesiones", phone).click();
  await until(() => button("Abrir", phone), "The sessions did not load");
  document.getElementById("mobile-session-" + SESSION).click();
  await until(() => phone.querySelector(".autonomy"), "The phone did not show the autonomy");
  phone.querySelector(".autonomy summary").click();
  await until(() => button("Autónomo", phone), "The autonomy did not open");
  button("Autónomo", phone).click();
  await until(() => words(phone.querySelector(".sure")).includes("sin preguntarte"), "Raising it asked for nothing");
  assert(put().length === 0, "Raising it did not wait for a yes");
  button("Cancelar", phone).click();
  button("Edita solo", phone).click();
  await until(() => button("Dejar pasar", phone), "The confirmation did not open");
  button("Dejar pasar", phone).click();
  await until(() => put().length === 1 && put()[0].mode === "semi", "The phone did not change the autonomy");
  await until(() => words(phone.querySelector(".autonomy strong")) === "Edita solo", "The phone kept the old one");
  button("Pregunta todo", phone).click();
  await until(() => put().length === 2 && put()[1].mode === "manual", "Lowering it was not immediate");

  // The phone's activity says that an internal tool passed, and why; no
  // request for it ever reached the phone.
  await until(() => words(phone.querySelector('[data-provenance="internal"]')) ===
      "sin preguntar: herramienta interna de Claude Code",
    "The phone did not say why an internal tool passed: " + words(phone.querySelector("section")));
  // The line is the daemon's own, with a mark no text can draw, right under the
  // call it is about; a reason the agent wrote is said as its reason.
  const passed = phone.querySelector('[data-provenance="internal"]');
  assert(passed.querySelector("svg") && words(passed.previousElementSibling) === "ToolSearch",
    "The phone's line could be written by an agent: " + words(passed.parentElement));
  const failed = [...phone.querySelectorAll("section p")].find((line) => words(line).includes("falló"));
  assert(words(failed) === "Grep: round · falló: ToolSearch · sin preguntar: herramienta interna de Claude Code" &&
    !failed.querySelector("svg") && phone.querySelectorAll('[data-provenance="internal"]').length === 1,
    "A reason the agent wrote read as the daemon's line: " + words(failed));
  // Where the session asks about everything, the request explains itself with
  // the desktop's own words.
  const waiting = decided().length;
  queue = [organising("mi1")];
  await emit("daemon:incoming", { method: "permission/changed", params: { pending: queue } });
  button("Permisos", phone).click();
  await until(() => seen(phone.querySelector(".ask")), "The phone did not show the internal tool that waits");
  const asked = phone.querySelector(".ask");
  assert(words(asked).includes("Claude Code quiere usar una herramienta interna") &&
    words(asked.querySelector(".internal")) ===
      "Organiza su propio trabajo: no toca tus archivos, no ejecuta comandos y no sale a la red.",
    "The phone did not explain the internal tool: " + words(asked));
  const targets = [...asked.querySelectorAll(".answers button")];
  assert(targets.map(words).join() === "Permitir una vez,Rechazar",
    "The phone offered more than once or no: " + targets.map(words).join(" | "));
  for (const one of targets) {
    assert(one.getBoundingClientRect().height >= 48, "A target under 48 px on the internal tool: " + words(one));
  }
  assert(phone.scrollWidth <= 375, "The internal tool widened the phone to " + phone.scrollWidth);
  await pause(READ);
  button("Permitir una vez", asked).click();
  await until(() => decided().length === waiting + 1 && decided()[waiting].optionId === "allow-once" &&
    !decided()[waiting].persistRule, "The phone did not allow the internal tool once");
  await unmount(mobile);

  document.getElementById("result").textContent = "DECISIONS-BROWSER-PASS";
} catch (error) {
  document.getElementById("result").textContent = "FAIL " + error.stack;
}
