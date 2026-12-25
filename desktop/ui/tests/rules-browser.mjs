// SPDX-License-Identifier: Apache-2.0
// The rules a repository brings, on the desktop and on the phone, over a fake
// daemon that behaves like the real one (reglas-de-un-repositorio-ajeno, design
// "Pantallas"): a project that brings rules is announced, its section shows
// them in words, "accept all" names the broad one before anything is sent,
// they are reviewed one by one, left, withdrawn, and a file that changed while
// it was read is said and read again. A request an unaccepted rule would have
// granted says so, on the desktop with a way to the rules and on the phone
// with none.
//
// `?shot=desktop-dark|desktop-light|phone` leaves the surface standing on the
// section or the request, for a screenshot, and asserts nothing.
import { mount, unmount, tick } from "svelte";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import App from "../src/App.svelte";
import Mobile from "../src/Mobile.svelte";
import { setLocale } from "../src/lib/i18n";
import "../src/app.css";

const SESSION = "c0ffee00-0149-44ba-a0f1-b2728a81bc44";
const ROOT = "/scheduled";
const FILE = ROOT + "/.meltemi/permissions.toml";
const options = [
  { name: "Allow once", optionId: "allow-once", kind: "allow_once" },
  { name: "Reject", optionId: "reject", kind: "reject_once" },
];
const rule = (effect, match) => ({ effect, scope: "project", ...match });
const NPM = rule("allow", { tool: "execute", commandPrefix: "npm test", exact: true });
const SRC = rule("allow", { tool: "edit", pathPrefix: "src/" });
const EVERY = rule("allow", { tool: "execute" });
const PUSH = rule("deny", { tool: "execute", commandPrefix: "git push" });
const CARGO = rule("allow", { tool: "execute", commandPrefix: "cargo test" });

/** The listing the daemon gives for what stands where now. */
function listing(states, fingerprint, gone = []) {
  const all = [NPM, SRC, EVERY, PUSH];
  const rules = all.map((one, at) => ({
    number: at + 1,
    rule: one,
    state: one.effect === "deny" ? "restriction" : states[at] ?? "waiting",
    ...(one.effect === "allow" && !one.commandPrefix && !one.pathPrefix ? { broad: true } : {}),
    ...(states[at] === "waiting" && fresh ? { new: true } : {}),
    ...(states[at] === "accepted" ? { acceptedAt: "2026-12-24T12:00:00Z" } : {}),
  }));
  const waiting = rules.filter((row) => row.state === "waiting").length;
  return {
    projectRoot: ROOT, file: FILE, exists: true, rules,
    gone: gone.map((one) => ({ rule: one, acceptedAt: "2026-12-20T12:00:00Z" })),
    fingerprint, waiting, new: fresh ? waiting : 0,
  };
}

let fresh = true;
let current = listing(["waiting", "waiting", "waiting"], "f000000000000001", [CARGO]);
let refuseNext = false;
let session = {
  sessionId: SESSION, title: "Arreglar las pruebas", state: "active", level: 2,
  projectRoot: ROOT, agentCommand: ["claude"], agentId: "claude-code",
  startedAt: "2026-12-24T12:00:00Z", resumable: false,
};
let queue = [];
let companionStarted = false;
const calls = [];
const waitingRequest = (requestId) => ({
  requestId, sessionId: SESSION, tool: "execute", summary: "npm test", options,
  expired: false, waitingSeconds: 1, command: "npm test", waitingRule: NPM,
  offers: [rule("allow", { tool: "execute", commandPrefix: "npm test", exact: true })],
});

const shot = new URLSearchParams(location.search).get("shot");

mockIPC((command, args) => {
  if (command === "ui_state_load") {
    return {
      locale: "es", activeProject: ROOT, lastView: "home", updatesEnabled: false,
      theme: shot === "desktop-dark" ? "dark" : "light",
    };
  }
  if (command === "onboarding_seen") return true;
  if (command === "companion_destination") return "fixture@example.invalid";
  if (command === "companion_connect") { companionStarted = true; return null; }
  if (command === "companion_key") return "ssh-ed25519 fixture";
  if (command !== "daemon_request") return null;
  const { method, params } = args;
  calls.push({ method, params });
  switch (method) {
    case "session/list": return { sessions: [session] };
    case "project/list": return { projects: [{
      projectKey: "k", root: ROOT, exists: true, firstSeenAt: "x", lastSeenAt: "x",
      sessionsTotal: 1, resumableSessions: 0, rulesWaiting: current.waiting, rulesNew: current.new,
    }] };
    case "change/list": return { changes: [] };
    case "fleet/list": return { agents: [] };
    case "forge/profiles": return [];
    case "lead/list": return { sessions: [] };
    case "session/log": return { lines: [], total: 0 };
    case "permission/pending": return { pending: queue };
    case "permission/decide":
      queue = queue.filter((one) => one.requestId !== params.requestId);
      return { status: "applied" };
    case "permission/rules": return {
      rules: [{ rule: PUSH, file: FILE }],
      waiting: current.rules.filter((row) => row.state === "waiting").map((row) => ({ rule: row.rule, file: FILE })),
    };
    case "permission/project-rules": return current;
    case "permission/accept-rules": {
      if (refuseNext || params.fingerprint !== current.fingerprint) {
        refuseNext = false;
        // A pull landed: the file has one more line by now.
        current = { ...current, fingerprint: "f0000000000000ff" };
        return Promise.reject({
          code: 7000, kind: "project_rules_changed", message: "the project's rules changed",
          detail: "the rules file says something else", remedy: null,
        });
      }
      fresh = false;
      const named = (one) => (params.rules ?? []).some((other) => JSON.stringify(other) === JSON.stringify(one));
      const states = current.rules.slice(0, 3).map((row) => {
        if (params.action === "accept" && row.state === "waiting" && (!params.rules?.length || named(row.rule))) return "accepted";
        if (params.action === "withdraw" && row.state === "accepted" && named(row.rule)) return "waiting";
        return row.state;
      });
      const before = current;
      current = listing(states, "f" + String(calls.length).padStart(15, "0"));
      const changed = (want) => before.rules.filter((row, at) => row.state !== current.rules[at].state && current.rules[at].state === want).map((row) => row.rule);
      return {
        listing: current,
        accepted: params.action === "accept" ? changed("accepted") : [],
        left: params.action === "leave" ? (params.rules?.length ? params.rules : before.rules.filter((row) => row.state === "waiting").map((row) => row.rule)) : [],
        withdrawn: params.action === "withdraw" ? changed("waiting") : [],
        sessions: 1, resolved: 0,
      };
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
/** A control once it can be pressed: the previous change has come back. */
async function ready(label, from) {
  await until(() => { const node = button(label, from()); return node && !node.disabled; },
    "«" + label + "» never became available");
  return button(label, from());
}
const changes = () => calls.filter(({ method }) => method === "permission/accept-rules").map(({ params }) => params);
const reads = () => calls.filter(({ method }) => method === "permission/project-rules").length;
const READ = 560;

const root = document.getElementById("session");
const phone = document.getElementById("home");
phone.style.width = "375px";
const section = () => [...root.querySelectorAll(".rules")].find((node) => seen(node) && node.querySelector("h3"));

try {
  setLocale("es");
  if (shot === "phone") {
    root.remove();
    queue = [waitingRequest("m1")];
    const mobile = mount(Mobile, { target: phone });
    await until(() => companionStarted, "The companion did not start");
    await emit("daemon:state", { state: "connected", version: "fixture", endpoint: "phone" });
    await until(() => button("Permisos", phone), "The companion did not mount");
    button("Permisos", phone).click();
    await until(() => seen(phone.querySelector(".ask")), "The phone did not show the request");
    document.getElementById("result").textContent = "";
    void mobile;
  } else if (shot) {
    phone.remove();
    const app = mount(App, { target: root });
    await until(() => root.querySelector("textarea"), "The composer did not mount");
    await emit("daemon:state", { state: "connected", version: "fixture", uptimeSeconds: 1, sessions: 1, endpoint: "pipe" });
    await until(() => root.querySelector(".notices") && words(root.querySelector(".notices")).includes("trae 3 reglas"),
      "The project's rules were not announced");
    button("Revisar", root.querySelector(".notices")).click();
    await until(() => section(), "The section did not open");
    document.getElementById("result").textContent = "";
    void app;
  } else {
    // ---------------------------------------------------------------- desktop ----
    const app = mount(App, { target: root });
    await until(() => root.querySelector("textarea"), "The composer did not mount");
    await emit("daemon:state", { state: "connected", version: "fixture", uptimeSeconds: 1, sessions: 1, endpoint: "pipe" });

    // A project that brings rules nobody saw is announced, by name and count,
    // and the notice leads to them.
    await until(() => words(root.querySelector(".notices")).includes("scheduled trae 3 reglas que permiten sin preguntar."),
      "The project's rules were not announced: " + words(root.querySelector(".notices")));
    assert(words(root.querySelector(".notices")).includes("No rigen hasta que las aceptes en este equipo."),
      "The notice did not say they do not govern");
    button("Revisar", root.querySelector(".notices")).click();
    await until(() => section(), "The notice did not lead to the project's rules");

    // In words, with its file, and the three ways out.
    const shown = words(section());
    for (const said of [
      "Reglas que trae scheduled", ".meltemi/permissions.toml", "Esperan tu aceptación (3)",
      "Permite ejecutar npm test y nada más", "Permite editar todo lo que esté en src/",
      "! Permite ejecutar cualquier comando — esta regla no nombra comando ni ruta",
      "Restricciones (1)", "Deniega ejecutar lo que empiece por git push",
      "Ya no están en el archivo (1)", "Aceptar las 3", "Revisar una a una", "Dejar sin aceptar",
      "Sin aceptarlas puedes trabajar igual",
    ]) {
      assert(shown.includes(said), "The section did not say «" + said + "»: " + shown);
    }
    for (const identifier of ["commandPrefix", "pathPrefix", "\"allow\"", "scope", "f000000000000001"]) {
      assert(!shown.includes(identifier), "The section showed an identifier of the contract: " + identifier);
    }
    const broadRow = [...section().querySelectorAll("li")].find((row) => words(row).includes("cualquier comando"));
    assert(broadRow.classList.contains("wide") && broadRow.querySelector(".mark"),
      "The broad rule was not marked with its symbol and tone");

    // Accept all: the broad one is named before anything is sent.
    button("Aceptar las 3", section()).click();
    await until(() => root.querySelector(".scrim"), "Accepting all did not ask");
    const dialog = words(root.querySelector(".scrim"));
    assert(dialog.includes("Esta no nombra comando ni ruta: Permite ejecutar cualquier comando"),
      "The confirmation did not name the broad rule: " + dialog);
    assert(changes().length === 0, "Something was accepted before the person confirmed");
    button("Cancelar", root.querySelector(".scrim")).click();
    await until(() => !root.querySelector(".scrim"), "Cancelling did not close the confirmation");
    assert(changes().length === 0, "Cancelling accepted something");

    // The file changed while it was read: said, read again, nothing accepted.
    refuseNext = true;
    const readBefore = reads();
    button("Aceptar las 3", section()).click();
    await until(() => root.querySelector(".scrim"), "Accepting all did not ask again");
    button("Aceptar", root.querySelector(".scrim")).click();
    await until(() => words(section()).includes("Las reglas cambiaron mientras las mirabas. Míralas otra vez."),
      "A file that changed was not said: " + words(section()));
    assert(reads() > readBefore, "The rules were not read again");
    assert(changes()[0].fingerprint === "f000000000000001" && changes()[0].action === "accept",
      "The change did not travel with the fingerprint that was shown: " + JSON.stringify(changes()[0]));
    assert(!words(section()).includes("Aceptadas en este equipo"), "A rule figured as accepted by a refused gesture");

    // One by one.
    await pause(READ);
    button("Revisar una a una", section()).click();
    await until(() => button("Dejar", section()) && [...section().querySelectorAll(".one")].length === 3,
      "Reviewing one by one did not put Accept and Leave on each rule");
    const npmRow = [...section().querySelectorAll("li")].find((row) => words(row).includes("npm test"));
    button("Aceptar", npmRow).click();
    await until(() => words(section()).includes("Aceptadas en este equipo (1)"), "Accepting one did not show it accepted");
    const one = changes().at(-1);
    assert(one.fingerprint === "f0000000000000ff" && one.rules?.length === 1 && one.rules[0].commandPrefix === "npm test",
      "Accepting one sent something else: " + JSON.stringify(one));
    const srcRow = () => [...section().querySelectorAll("li")].find((row) => words(row).includes("src/"));
    (await ready("Dejar", srcRow)).click();
    await until(() => changes().at(-1).action === "leave", "Leaving one did not leave it");
    assert(changes().at(-1).rules[0].pathPrefix === "src/", "Another rule was left");

    // Leave the rest: they keep waiting, and the composer still works.
    (await ready("Dejar sin aceptar", section)).click();
    await until(() => changes().at(-1).action === "leave" && !changes().at(-1).rules, "Leaving all did not leave them");
    assert(words(section()).includes("Esperan tu aceptación (2)"), "Left rules stopped being listed");

    // Withdraw the accepted one: it waits again.
    const accepted = () => [...section().querySelectorAll("li")].find((row) => words(row).includes("npm test"));
    (await ready("Retirar", accepted)).click();
    await until(() => changes().at(-1).action === "withdraw", "Withdrawing did not withdraw");
    assert(changes().at(-1).rules[0].commandPrefix === "npm test", "Another rule was withdrawn");
    await until(() => words(section()).includes("Esperan tu aceptación (3)"), "The withdrawn rule did not wait again");

    // A request an unaccepted rule would have granted says so where one writes,
    // and leads to the rules.
    root.querySelector(".notices") && [...root.querySelectorAll(".notices button")].forEach(() => {});
    session = { ...session, state: "waiting_permission" };
    queue = [waitingRequest("r1")];
    await emit("daemon:incoming", { method: "permission/changed", params: { pending: queue } });
    await until(() => button("Arreglar las pruebas", root), "The session was not listed");
    button("Arreglar las pruebas", root).click();
    const ask = () => [...root.querySelectorAll(".ask")].find(seen);
    await until(() => ask(), "The conversation did not ask");
    assert(words(ask()).includes("Una regla de este proyecto lo permitiría. No rige porque no la has aceptado en este equipo."),
      "The request did not say why it asks: " + words(ask()));
    // The composer is not blocked by rules left unaccepted.
    const field = [...root.querySelectorAll("textarea")].find(seen);
    assert(field && !field.disabled, "Leaving the rules unaccepted blocked the composer");
    // The autonomy menu counts them.
    const chip = [...root.querySelectorAll(".chip .face")].find((node) => seen(node) && words(node).startsWith("Autonomía"));
    chip.click();
    await until(() => words(root.querySelector(".menu")).includes("3 reglas del proyecto esperan tu aceptación"),
      "The autonomy menu did not count the rules that wait: " + words(root.querySelector(".menu")));
    chip.click();
    await until(() => !root.querySelector(".menu"), "The menu did not close");
    button("Revisar las reglas", ask()).click();
    await until(() => section() && document.activeElement?.tagName === "H3",
      "The request did not lead to the rules with the keyboard on them");

    // Left without accepting, the project is not announced again until a rule
    // is new.
    const announced = root.querySelectorAll(".notices li, .notices [role=status], .notices article").length;
    await emit("daemon:state", { state: "connected", version: "fixture", uptimeSeconds: 2, sessions: 1, endpoint: "pipe2" });
    await pause(200);
    assert(words(root.querySelector(".notices")).split("trae 3 reglas").length <= 2 &&
      root.querySelectorAll(".notices li, .notices [role=status], .notices article").length <= announced,
      "The project was announced again without a new rule");
    await unmount(app);

    // ------------------------------------------------------------------ phone ----
    calls.length = 0;
    queue = [waitingRequest("m1")];
    const mobile = mount(Mobile, { target: phone });
    await until(() => companionStarted, "The companion did not start its transport");
    await emit("daemon:state", { state: "connected", version: "fixture", endpoint: "phone" });
    await until(() => button("Permisos", phone), "The companion did not mount");
    button("Permisos", phone).click();
    await until(() => seen(phone.querySelector(".ask")), "The phone did not show the request");
    const asked = phone.querySelector(".ask");
    assert(words(asked).includes("Una regla de este proyecto lo permitiría. No rige porque no la has aceptado en este equipo. Se acepta en el equipo."),
      "The phone did not say that a rule waits on the computer: " + words(asked));
    assert(!button("Revisar las reglas", phone) && !button("Aceptar", phone),
      "The phone offered to accept the project's rules");
    assert(!calls.some(({ method }) => method === "permission/project-rules" || method === "permission/accept-rules"),
      "The phone reached the project's rules");
    for (const target of asked.querySelectorAll(".answers button")) {
      assert(target.getBoundingClientRect().height >= 48, "A target under 48 px: " + words(target));
    }
    assert(phone.scrollWidth <= 375, "The request widened the phone to " + phone.scrollWidth);
    await pause(READ);
    button("Permitir una vez", asked).click();
    await until(() => calls.some(({ method, params }) => method === "permission/decide" && params.optionId === "allow-once"),
      "The phone could not decide the request");
    await unmount(mobile);

    document.getElementById("result").textContent = "RULES-BROWSER-PASS";
  }
} catch (error) {
  document.getElementById("result").textContent = "FAIL " + error.stack;
}
