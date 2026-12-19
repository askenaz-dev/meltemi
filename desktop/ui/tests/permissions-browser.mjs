// SPDX-License-Identifier: Apache-2.0
import { mount, unmount, tick } from "svelte";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import Mobile from "../src/Mobile.svelte";
import App from "../src/App.svelte";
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
let adopted;
let forgottenHosts = 0;
let companionStarted = false;
const lanePath = "/Alpha/.meltemi/worktrees/lane";
const diff = [
  "diff --git a/one.txt b/one.txt", "--- a/one.txt", "+++ b/one.txt",
  "@@ -1,1 +1,1 @@", "-old", "+first change",
  "@@ -8,1 +8,1 @@", "-old ending", "+second change",
  "diff --git a/two.txt b/two.txt", "--- a/two.txt", "+++ b/two.txt",
  "@@ -3,1 +3,1 @@", "-previous", "+second file",
].join("\n");

mockIPC((command, { method, params }) => {
  if (command === "companion_destination") return "fixture@example.invalid";
  if (command === "companion_connect") { companionStarted = true; return null; }
  if (command === "companion_key") return "ssh-ed25519 fixture";
  if (command === "ui_state_load") return { locale: "en", activeProject: "/Alpha", lastView: "home", updatesEnabled: false };
  if (command === "onboarding_seen") return true;
  if (command === "companion_forget_host") { forgottenHosts += 1; return null; }
  if (command !== "daemon_request") return null;
  if (method === "session/list") return { sessions: sessionRows };
  if (method === "fleet/list") return { agents: [] };
  if (method === "forge/profiles") return [];
  if (method === "project/list") return { projects: [] };
  if (method === "change/list") return { changes: [{
    name: "refine-access", archived: false, gatePending: true, gateArtifact: "design",
    artifacts: { design: true }, tasksDone: 0, tasksTotal: 1, reviewDecided: 0, reviewTotal: 0,
    verified: 0, verifyTotal: 0,
  }] };
  if (method === "session/log") {
    const lines = [{ type: "prompt_sent", ts: "2026-12-12T12:01:00Z", payload: {
      text: "Read " + params.sessionId,
    } }].map((event) => JSON.stringify(event));
    return { lines: lines.slice(params.offset, params.offset + params.limit), total: lines.length };
  }
  if (method === "worktree/list") return { worktrees: [
    { change: "read-the-result", task: "1.1", path: lanePath, branch: "candidate" },
  ] };
  if (method === "worktree/diff") return { competitors: [
    { path: "/other", diff: "", changedFiles: [] },
    { path: lanePath, diff, changedFiles: ["one.txt", "two.txt"] },
  ] };
  if (method === "worktree/merge-file") { adopted = params; return {}; }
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
  await until(() => companionStarted, "The companion did not start its native transport");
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
  // Half a second has to pass before a request can be decided: one that just
  // appeared has not been read.
  allow.click();
  await tick();
  assert(decisions.length === 0, "A request was decided the instant it appeared");
  await new Promise((resolve) => setTimeout(resolve, 560));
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

  queue = [...permissionRows];
  await emit("daemon:incoming", { method: "permission/changed", params: { pending: queue } });
  button(mobileRoot, "Sessions").click();
  await until(() => button(mobileRoot, "Open session"), "Session list was not ready");
  document.getElementById("mobile-session-Alpha").click();
  await until(() => contains(mobileRoot, "Read Alpha"), "Recent session activity was not displayed");
  button(mobileRoot, "Review permission").click();
  await until(() => contains(mobileRoot, "Edit Alpha"), "The companion did not find the session's request");
  assert(!contains(mobileRoot, "Edit Beta"), "Companion permission navigation leaked another session's request");
  button(mobileRoot, "Sessions").click();
  await until(() => mobileRoot.querySelector("textarea"), "Returning from the permission lost the session");
  const draft = mobileRoot.querySelector("textarea");
  draft.value = "Keep this draft";
  draft.dispatchEvent(new Event("input", { bubbles: true }));
  button(mobileRoot, "Back to Sessions").click();
  await until(() => document.activeElement?.id === "mobile-session-Alpha", "Returning lost the session selection");
  document.getElementById("mobile-session-Beta").click();
  await until(() => contains(mobileRoot, "Read Beta"), "The second session did not show its own history");
  assert(!mobileRoot.querySelector("textarea").value, "A different session received the draft");
  button(mobileRoot, "Back to Sessions").click();
  await tick();
  document.getElementById("mobile-session-Alpha").click();
  await until(() => mobileRoot.querySelector("textarea")?.value === "Keep this draft",
    "Returning to the session lost the draft");

  button(mobileRoot.querySelector("nav"), "Review").click();
  await until(() => button(mobileRoot, "View changes"), "Review lanes did not load when opened");
  button(mobileRoot, "View changes").click();
  await until(() => contains(mobileRoot, "+first change"), "The selected lane's first hunk did not load");
  mobileRoot.querySelector('[aria-label="Next hunk"]').click();
  await until(() => contains(mobileRoot, "+second change"), "The next hunk could not be opened");
  const files = mobileRoot.querySelector("select");
  files.value = "two.txt";
  files.dispatchEvent(new Event("change", { bubbles: true }));
  await until(() => contains(mobileRoot, "+second file"), "File selection did not reset to the selected diff");
  button(mobileRoot, "Adopt").click();
  await until(() => mobileRoot.querySelector('[role="alertdialog"]'), "Adoption did not ask for confirmation");
  assert(!adopted, "The client adopted before confirmation");
  const dialog = mobileRoot.querySelector('[role="alertdialog"]');
  button(dialog, "Adopt").click();
  await until(() => adopted, "Confirmed adoption did not reach the daemon");
  assert(adopted.file === "two.txt" && adopted.source === lanePath &&
    adopted.target === "/Alpha" && adopted.confirm === true,
    "Confirmed adoption used a different file, source, or target");
  button(mobileRoot, "Back to Review").click();
  await until(() => document.activeElement?.id === "mobile-lane-" + lanePath,
    "Returning from the diff lost the lane selection");

  await emit("daemon:state", {
    state: "refused", kind: "hostKeyChanged", detail: "Expected fixture A, received fixture B",
    endpoint: "fixture@example.invalid",
  });
  await until(() => button(mobileRoot, "Forget this host"), "The changed host refused state did not load");
  button(mobileRoot, "Forget this host").click();
  await until(() => mobileRoot.querySelector('[role="alertdialog"]'), "Replacing the host key needs confirmation");
  assert(!forgottenHosts, "The stored fingerprint was erased before confirmation");
  button(mobileRoot.querySelector('[role="alertdialog"]'), "Cancel").click();
  await until(() => document.activeElement?.id === "mobile-forget-host", "Cancel did not restore focus");
  assert(!forgottenHosts, "Cancel erased the stored fingerprint");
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
  const app = mount(App, { target: desktopRoot });
  await until(() => desktopRoot.querySelector("textarea"), "The desktop composer did not mount");
  const composer = desktopRoot.querySelector("textarea");
  composer.focus();
  composer.value = "Unsent desktop draft";
  composer.dispatchEvent(new Event("input", { bubbles: true }));
  function key(target, value, props = {}) {
    target.dispatchEvent(new KeyboardEvent("keydown", { key: value, bubbles: true, cancelable: true, ...props }));
  }
  key(composer, "k", { ctrlKey: true });
  await until(() => desktopRoot.querySelector(".palette input"), "Ctrl+K from the composer did not open the palette");
  let query = desktopRoot.querySelector(".palette input");
  key(query, "Escape");
  await until(() => document.activeElement === composer, "Canceling the palette lost the composer focus");
  assert(composer.value === "Unsent desktop draft", "Canceling the palette changed the draft");
  key(composer, "k", { metaKey: true });
  await until(() => desktopRoot.querySelector(".palette input"), "Cmd+K did not open the palette");
  query = desktopRoot.querySelector(".palette input");
  query.value = "refine-access";
  query.dispatchEvent(new Event("input", { bubbles: true }));
  await until(() => desktopRoot.querySelector(".palette .jump [title='/Alpha']"),
    "The palette did not find the active change within its project");
  query.value = "Beta";
  query.dispatchEvent(new Event("input", { bubbles: true }));
  await until(() => desktopRoot.querySelector(".palette .jump"), "The palette did not find the session");
  assert(desktopRoot.querySelector(".palette .jump [title='/Beta']"), "A session result did not show its project");
  key(query, "Enter");
  await until(() => !desktopRoot.querySelector(".palette") && desktopRoot.querySelector("#panel-Beta:not([hidden])"),
    "Enter did not open the session selected by the palette");
  await unmount(app);
  document.getElementById("result").textContent = "PERMISSIONS-BROWSER-PASS";
} catch (error) {
  document.getElementById("result").textContent = "FAIL " + error.stack;
}
