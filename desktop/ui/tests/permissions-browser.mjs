// SPDX-License-Identifier: Apache-2.0
import { mount, unmount, tick } from "svelte";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import Mobile from "../src/Mobile.svelte";
import Sessions from "../src/lib/views/Sessions.svelte";
import Permissions from "../src/lib/views/Permissions.svelte";
import { setLocale } from "../src/lib/i18n";
import "../src/app.css";

const sessionRows = ["Alpha", "Beta"].map((title) => ({
  sessionId: title, title, state: "waiting_permission", level: 2, profile: "Editorial",
  projectRoot: "/" + title, agentCommand: ["claude"], startedAt: "2026-12-12T12:00:00Z",
  resumable: false,
}));
const permissionRows = sessionRows.map(({ sessionId }) => ({
  requestId: "request-" + sessionId, sessionId, tool: "edit", summary: "Edit " + sessionId,
  expired: false, waitingSeconds: 4,
  options: [
    { name: "Allow once", optionId: "once", kind: "allow_once" },
    { name: "Allow always", optionId: "always", kind: "allow_always" },
  ],
}));
let pendingFails = true;
let queue = [...permissionRows];
let decisions = [];
let finishDecision;
let finishRead;
let delayRead = false;

mockIPC((command, { method, params }) => {
  if (command === "companion_destination") return "fixture@example.invalid";
  if (command === "companion_key") return "ssh-ed25519 fixture";
  if (command !== "daemon_request") return null;
  if (method === "session/list") return { sessions: sessionRows };
  if (method === "permission/pending") {
    if (pendingFails) throw Error("fixture read failed");
    if (delayRead) {
      delayRead = false;
      return new Promise((resolve) => { finishRead = resolve; });
    }
    return { pending: queue };
  }
  if (method === "permission/decide") {
    decisions.push(params);
    return new Promise((resolve) => {
      finishDecision = () => {
        queue = queue.filter((permission) => permission.requestId !== params.requestId);
        resolve({});
      };
    });
  }
  return {};
}, { shouldMockEvents: true });

const mobileRoot = document.getElementById("home");
const desktopRoot = document.getElementById("session");
mobileRoot.style.width = "375px";
const contains = (root, label) => root.textContent.includes(label);
function button(root, label) {
  return [...root.querySelectorAll("button")].find((node) => node.textContent.trim().startsWith(label));
}
function assert(check, message) {
  if (!check) throw Error(message);
}
async function until(predicate, message) {
  for (let i = 0; i < 60; i++) {
    await tick();
    if (predicate()) return;
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
  throw Error(message);
}

try {
  setLocale("en");
  const mobile = mount(Mobile, { target: mobileRoot });
  await tick();
  await emit("daemon:state", { state: "connected", version: "fixture", endpoint: "fixture" });
  await until(() => button(mobileRoot, "Permissions"), "Companion navigation did not mount");
  button(mobileRoot, "Permissions").click();
  await until(() => contains(mobileRoot, "Could not refresh"), "Failed permission lookup was not shown");
  assert(!contains(mobileRoot, "Nothing is waiting"), "A failed lookup was presented as empty");
  pendingFails = false;
  button(mobileRoot, "Retry").click();
  await until(() => button(mobileRoot, "Allow once"), "Retry did not restore the queue");
  assert(contains(mobileRoot, "Alpha") && contains(mobileRoot, "/Alpha") &&
    contains(mobileRoot, "Editorial"), "Permission attribution was missing");
  assert(contains(mobileRoot, "Persistent decision"), "Persistent scope was missing");
  const allow = button(mobileRoot, "Allow once");
  assert(allow.getBoundingClientRect().height >= 48, "Permission target fell below 48 CSS pixels");
  allow.click();
  allow.click();
  await until(() => finishDecision && allow.disabled, "Sending did not immediately lock the request");
  assert(decisions.length === 1 && decisions[0].requestId === "request-Alpha",
    "A double tap dispatched an extra or a different decision");
  finishDecision();
  await until(() => contains(mobileRoot, "Decided.") && !contains(mobileRoot, "Edit Alpha"),
    "The resolved card was not removed");

  // A previously queued reply must not restore permission actions on a new connection.
  delayRead = true;
  await emit("daemon:state", { state: "connected", version: "fixture", endpoint: "other-fixture" });
  await until(() => finishRead, "The fixture did not start a refresh");
  queue = [];
  await emit("daemon:state", { state: "connected", version: "fixture", endpoint: "replacement" });
  await until(() => contains(mobileRoot, "Nothing is waiting"), "New connection did not load its queue");
  finishRead({ pending: permissionRows });
  await tick();
  await new Promise((resolve) => setTimeout(resolve, 30));
  assert(!button(mobileRoot, "Allow once"), "An old reply restored stale actions");
  await unmount(mobile);

  queue = [...permissionRows];
  let selected;
  const list = mount(Sessions, { target: desktopRoot, props: {
    onOpen() {}, onNavigate() {}, onNewSession() {},
    onReviewPermission(sessionId, requestId) { selected = { sessionId, requestId }; },
  }});
  await until(() => contains(desktopRoot, "Beta"), "Desktop did not show both sessions");
  const beta = [...desktopRoot.querySelectorAll("tbody tr")].find((row) => contains(row, "Beta"));
  button(beta, "Review permission").click();
  assert(selected?.sessionId === "Beta", "Desktop row opened another session");
  await unmount(list);
  const tray = mount(Permissions, { target: desktopRoot, props: { target: selected, onShowAll() {} } });
  await until(() => contains(desktopRoot, "Edit Beta"), "Desktop did not load the scoped request");
  assert(!contains(desktopRoot, "Edit Alpha"), "Another session's request leaked into the scoped review");
  assert(document.activeElement?.textContent.includes("Permission for Beta"), "Desktop review did not receive focus");
  await unmount(tray);
  document.getElementById("result").textContent = "PERMISSIONS-BROWSER-PASS";
} catch (error) {
  document.getElementById("result").textContent = "FAIL " + error.stack;
}
