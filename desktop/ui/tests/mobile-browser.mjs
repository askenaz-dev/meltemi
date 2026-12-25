// SPDX-License-Identifier: Apache-2.0
import { mount, tick } from "svelte";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { setLocale } from "../src/lib/i18n";
import Mobile from "../src/Mobile.svelte";
import "../src/app.css";

const app = document.getElementById("app");
const result = document.getElementById("result");
const sessionId = "session-atlas";
const endpoint = "dev@atlas.local";
const session = {
  sessionId,
  title: "Atlas review",
  agentId: "mock-agent",
  // The configuration it runs with: `trabajo`, which is called «Cliente A» today.
  profile: "trabajo",
  profileLabel: "Cliente A",
  projectRoot: "/fixtures/atlas",
  state: "waiting_instruction",
};
const entry = (text) => JSON.stringify({
  ts: "2026-12-11T00:00:00Z",
  type: "prompt_sent",
  payload: { text },
});
const log = [entry("Before leaving")];
const watches = [];
const offsets = [];
const pendingPermission = {
  requestId: "write-atlas", sessionId, tool: "Edit",
  summary: "Edit the Atlas fixture", expired: false,
  options: [{ optionId: "allow", name: "Allow once", kind: "allow_once" }],
};
let waiting = [];
let relisted = null;
let isOnline = false;
let failPermissions = false;
let decisions = 0;
let lists = 0;
let finishDecision;
const connection = async (state) => {
  isOnline = state === "connected";
  await emit("daemon:state", {
    state, endpoint, version: "fixture", uptimeSeconds: 1, sessions: 1,
  });
};
const published = () => emit("daemon:incoming", {
  method: "session/event", params: { sessionId, event: { type: "prompt_sent" } },
});
mockIPC(async (command, { method, params } = {}) => {
  if (command === "companion_key") return "ssh-ed25519 fixture meltemi-mobile";
  if (command === "companion_destination") return null;
  if (command === "companion_pair") { await connection("connected"); return endpoint; }
  if (command !== "daemon_request") return;
  if (!isOnline) throw Error("fixture disconnected");
  switch (method) {
    // The fixture hands the same record back, except where a step needs the
    // daemon to say something else about the session.
    case "session/list": lists += 1; return { sessions: [relisted ?? session] };
    case "session/watch":
      if (params.watch) watches.push(params.sessionId);
      return {};
    case "session/log":
      if (params.sessionId !== sessionId || params.projectRoot !== session.projectRoot) {
        throw Error("read the wrong session");
      }
      offsets.push(params.offset);
      return { lines: log.slice(params.offset, params.offset + params.limit), total: log.length };
    case "permission/pending":
      if (failPermissions) throw Error("fixture pending query failed");
      return { pending: waiting };
    case "permission/decide":
      decisions += 1;
      return new Promise((resolve) => {
        finishDecision = () => {
          waiting = [];
          resolve({ status: "applied" });
        };
      });
    case "worktree/list": return { worktrees: [] };
    default: return {};
  }
}, { shouldMockEvents: true });

const button = (label) => [...app.querySelectorAll("button")]
  .find((node) => node.textContent.trim() === label);
const visible = (text) => app.textContent.includes(text);
const settled = () => new Promise((resolve) => setTimeout(resolve, 60));
async function until(predicate, description) {
  for (let turn = 0; turn < 30; turn += 1) {
    await tick();
    if (predicate()) return;
    await settled();
  }
  throw Error(description);
}
function replaceText(field, value) {
  field.value = value;
  field.dispatchEvent(new Event("input", { bubbles: true }));
}
function occurrence(text) {
  return app.textContent.split(text).length - 1;
}

try {
  setLocale("en");
  mount(Mobile, { target: app });
  await until(() => button("Connect"), "The local pairing form did not open.");
  replaceText(app.querySelector("input"), "meltemi-lan:1:192.168.1.20:6768:fixture");
  await until(() => !button("Connect").disabled, "The LAN destination was not accepted.");
  button("Connect").click();
  await until(() => button("Open session"), "Expected an account-free connection and the Atlas session.");
  button("Open session").click();
  await until(() => visible("Before leaving"), "The session history did not load.");
  await until(() => app.querySelector("textarea"), "The composer did not open.");
  replaceText(app.querySelector("textarea"), "Keep this draft");

  await connection("unreachable");
  await until(() => visible("Disconnected."), "The old history should be marked stale.");
  log.push(entry("While disconnected"));
  await connection("connected");
  await until(() => visible("While disconnected"), "The missed event was not recovered.");
  log.push(entry("After reconnecting"));
  await published();
  await published();
  await until(() => visible("After reconnecting"), "Repeated notifications should still update the transcript.");
  if (watches.length !== 2 || watches.some((id) => id !== sessionId) || offsets[0] !== 0 ||
      !offsets.includes(1) || occurrence("Before leaving") !== 1 ||
      occurrence("While disconnected") !== 1 || occurrence("After reconnecting") !== 1 ||
      app.querySelector("textarea")?.value !== "Keep this draft") {
    throw Error("A reconnect lost the session, duplicated the log, or discarded the draft.");
  }

  await connection("unreachable");
  log.push(entry("While returning"));
  await connection("connected");
  await until(() => visible("While returning"), "The second reconnect did not recover the same session.");
  if (watches.length !== 3 || !offsets.includes(3) ||
      occurrence("Before leaving") !== 1 || occurrence("While disconnected") !== 1 ||
      occurrence("After reconnecting") !== 1 || occurrence("While returning") !== 1) {
    throw Error("Returning to the initial route changed the conversation.");
  }

  // The bridge reports its status every two seconds. A report of the same link is
  // not a reconnection: nothing on screen may go away under the finger
  // (pulido-de-la-sesion, "El compañero conserva lo que muestra").
  waiting = [pendingPermission];
  await emit("daemon:incoming", { method: "permission/changed", params: { pending: waiting } });
  await until(() => button("Review permission"), "A pushed permission did not reach the open session.");
  // The header says what the session runs with: the agent and the NAME of its
  // configuration, never the identifier a session record keeps (flota-en-arbol D10).
  if (!visible("mock-agent · Cliente A · /fixtures/atlas") || visible("· trabajo")) {
    throw Error("The session header does not name the configuration by its name.");
  }
  const tab = [...app.querySelectorAll("nav button")].find((node) => node.textContent.includes("Permissions"));
  if (tab.getAttribute("aria-label") !== "Permissions, 1 waiting" || tab.querySelector(".count")?.textContent !== "1") {
    throw Error("The navigation did not say that a permission waits.");
  }
  const still = { watches: watches.length, lists };
  let vanished = 0;
  const watcher = new MutationObserver(() => {
    if (!button("Review permission") || visible("Syncing") || !visible("Before leaving")) vanished += 1;
  });
  watcher.observe(app, { childList: true, subtree: true, characterData: true });
  for (let uptimeSeconds = 3; uptimeSeconds < 23; uptimeSeconds += 2) {
    await emit("daemon:state", { state: "connected", endpoint, version: "fixture", uptimeSeconds, sessions: 1 });
    await settled();
  }
  watcher.disconnect();
  if (vanished) throw Error("The open session blinked on the phone " + vanished + " times.");
  if (watches.length !== still.watches || lists !== still.lists) {
    throw Error("A status of the same link read everything again.");
  }
  // Thinking in silence draws no empty card, and what went wrong is said in words.
  const turns = () => [...app.querySelectorAll("article h3")].filter((node) => node.textContent === "Agent").length;
  const before = turns();
  const update = (body) => JSON.stringify({ ts: "2026-12-11T00:01:00Z", type: "agent_update", payload: { update: body } });
  log.push(update({ sessionUpdate: "agent_thought_chunk", content: { type: "text", text: "" } }),
    update({ sessionUpdate: "agent_thought_chunk", content: { type: "text", text: "let me see" } }), entry("After thinking"));
  await published();
  await until(() => visible("After thinking"), "The log did not go on after the thoughts.");
  if (turns() !== before) throw Error("A turn that only thought drew an empty card.");
  log.push(JSON.stringify({ ts: "2026-12-11T00:02:00Z", type: "error", payload: {
    kind: "agent_session_failed", detail: 'acp session failed: Error { code: -32010, data: "provider_handshake_failed" }' } }),
    JSON.stringify({ ts: "2026-12-11T00:02:01Z", type: "session_ended", payload: { reason: "idle_timeout" } }));
  await published();
  await until(() => visible("closed after sitting idle"), "The ending was not said in words.");
  if (visible("idle_timeout") || visible("-32010") || visible("acp session failed")) {
    throw Error("The phone showed the protocol.");
  }
  // And what does change still arrives, with no polling behind it.
  session.state = "active";
  await emit("daemon:incoming", { method: "session/state", params: { sessionId, state: "active" } });
  await until(() => visible("active"), "A state pushed by the daemon did not show.");
  await emit("daemon:incoming", { method: "session/state", params: { sessionId: "session-borea", state: "active" } });
  await until(() => lists > still.lists, "A session another client opened was not asked for.");
  waiting = [];
  await emit("daemon:incoming", { method: "permission/changed", params: { pending: waiting } });
  await until(() => !button("Review permission"), "A resolved permission stayed on the phone.");

  failPermissions = true;
  await connection("unreachable");
  await connection("connected");
  button("Permissions").click();
  await until(() => visible("Could not refresh"), "A failed permission query was not disclosed.");
  if (visible("Nothing is waiting on you.")) throw Error("A failed query was shown as an empty tray.");
  failPermissions = false;
  waiting = [pendingPermission];
  button("Retry").click();
  await until(() => button("Allow once") && !button("Allow once").disabled, "Pending permission never loaded.");
  // Each request says the agent and the name of its configuration…
  const asked = () => app.querySelector("ul.rows li .detail")?.textContent.replace(/\s+/g, " ").trim();
  if (!asked()?.endsWith("mock-agent · Cliente A")) {
    throw Error("The permission request does not say the name of the configuration: " + asked());
  }
  // …and when that configuration no longer exists, the identifier that is left.
  relisted = { ...session };
  delete relisted.profileLabel;
  await emit("daemon:incoming", { method: "session/state", params: { sessionId: "session-cierzo", state: "active" } });
  await until(() => asked()?.endsWith("mock-agent · trabajo"), "A configuration that is gone did not leave its identifier: " + asked());
  const allow = button("Allow once");
  // A request that just appeared has not been read: the first taps decide nothing.
  await new Promise((resolve) => setTimeout(resolve, 560));
  allow.click();
  allow.click();
  await until(() => button("Allow once")?.disabled && finishDecision,
    "Pending decision did not disable the button.");
  if (decisions !== 1) throw Error("A rapid double tap sent more than one decision.");
  finishDecision();
  await until(() => visible("Nothing is waiting on you.") && visible("Decided."), "The resolved permission remained actionable.");

  // --- the notices of the phone (avisos-que-se-van) ------------------------------
  // What used to be a line that never left is a notice at the top, and it goes
  // by itself: a confirmation in six seconds, the rest in the life chosen.
  const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const notice = () => app.querySelector(".notices .notice");
  const overlaps = (a, b) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
  if (!notice()?.textContent.includes("Decided.")) throw Error("The confirmation was not a notice.");
  if (app.querySelector(".said")) throw Error("The line that never left is still there.");
  await pause(6_200);
  if (notice()) throw Error("A confirmation stayed on the phone.");

  // A permission expires while the phone is on another screen: it is said,
  // naming the session, where nothing was said before.
  await emit("daemon:incoming", { method: "permission/timeout", params: { sessionId } });
  await until(() => notice()?.textContent.includes("Atlas review"),
    "An expired permission was not said on the phone.");
  const bar = app.querySelector("nav").getBoundingClientRect();
  if (overlaps(app.querySelector(".notices").getBoundingClientRect(), bar)) {
    throw Error("A notice covered the navigation.");
  }
  const close = notice().querySelector("button.close").getBoundingClientRect();
  if (close.width < 44 || close.height < 44) throw Error("The control of a notice is not a touch target.");

  // Touching it stops its clock, like the pointer does on the desktop.
  const region = app.querySelector(".notices");
  region.dispatchEvent(new PointerEvent("pointerenter"));
  await pause(12_000);
  if (!notice()) throw Error("A notice left under the finger that held it.");
  region.dispatchEvent(new PointerEvent("pointerleave"));

  // Tapping it opens the session it names.
  notice().click();
  await until(() => app.querySelector("#mobile-session-title")?.textContent === "Atlas review",
    "Tapping a notice did not open its session.");
  if (notice()) throw Error("The notice stayed after it was followed.");

  // With the session open, a notice does not cover where one writes.
  await until(() => app.querySelector("textarea"), "The open session lost its field.");
  await emit("daemon:incoming", { method: "permission/timeout", params: { sessionId } });
  await until(() => notice(), "An expiry of the session in view was not said.");
  await pause(120);
  const field = app.querySelector("textarea").getBoundingClientRect();
  const corner = app.querySelector(".notices").getBoundingClientRect();
  if (corner.height > 0 && overlaps(corner, field)) throw Error("A notice covered where one writes.");
  if (overlaps(corner, app.querySelector("nav").getBoundingClientRect())) {
    throw Error("A notice covered the navigation.");
  }

  // And it goes by itself when its life ends.
  await pause(10_200);
  if (notice()) throw Error("A notice stayed on the phone past its life.");

  // The life is chosen in the companion's own settings, and rules from the
  // next notice on.
  button("Settings").click();
  await until(() => button("20 s"), "The companion does not offer how long a notice lives.");
  button("20 s").click();
  await until(() => button("20 s").getAttribute("aria-pressed") === "true", "The life chosen was not marked.");
  await emit("daemon:incoming", { method: "permission/timeout", params: { sessionId } });
  await until(() => notice(), "The expiry was not said from the settings.");
  await pause(10_200);
  if (!notice()) throw Error("The life chosen on the phone did not rule.");
  await pause(10_000);
  if (notice()) throw Error("A notice outlived the life chosen on the phone.");
  result.textContent = "MOBILE-BROWSER-PASS";
} catch (error) {
  result.textContent = String(error);
}
