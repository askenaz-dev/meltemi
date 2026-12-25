// SPDX-License-Identifier: Apache-2.0
// Interactive component smoke. The transport is the Tauri SDK's local mock.
import { mount, tick, unmount } from "svelte";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import {updateOnExit} from "../src/lib/updates";
import SessionDetail from "../src/lib/views/SessionDetail.svelte";
import { allSessions } from "../src/lib/stores";
import { get } from "svelte/store";
import { loadUiState, uiState } from "../src/lib/ui-state";
import Settings from "../src/lib/views/Settings.svelte";
import Home from "../src/lib/views/Home.svelte";
import Fleet from "../src/lib/views/Fleet.svelte";
import ForgeSession from "../src/lib/components/ForgeSession.svelte";
import { setLocale } from "../src/lib/i18n";
import { startConnListener } from "../src/lib/daemon";
import { startIncomingRouter } from "../src/lib/stores";

const base = { profile: "editorial", lock: "same-lock", version: "1.0", harness: "claude-code" };
const rows = [
  { ...base, installation: "folder-installation", default: true, diagrams: { mode: "folder", root: "/guides" } },
  { ...base, installation: "private-installation", default: false, diagrams: { mode: "account", project: "private-project" } },
];
let started;
let leadStarted;
let leadStopped;
let linked;
let workerState = "running";
let sessions = [];
let capture;
let openProject;
let delayedDrawing;
let delayNextDrawing = true;
let profileBound = false;
const snapshots = { output: { path: "guide.meltemi", diagram: "guide", sha256: "digest", editorUrl: "https://diagrams.meltemi.dev/?project=private-project" } };
const drawing = { source: "checked source", preview: '<svg xmlns="http://www.w3.org/2000/svg"><title>Guide</title></svg>' };
let persisted;
const accountActions = [];
mockIPC(async (command, { method, params, url, state, action, lang } = {}) => {
  if (command === "open_meltemi_account") { accountActions.push({action,lang}); return; }
  if (command === "machines_list") return { machines: [], diagnostics: [] };
  if (command === "notice_state") return { configured: false };
  if (command === "ui_state_load") return {};
  if (command === "ui_state_save") { persisted = structuredClone(state); return; }
  if (command === "open_diagrams_project") { openProject = url; return null; }
  if (command !== "daemon_request") return null;
  switch (method) {
    case "forge/profiles": return rows;
    case "harness/effective": return { rules: [] };
    case "lead/list": return { sessions: [] };
    case "lead/start": leadStarted = params; return { sessionId: "lead" };
    case "lead/status": return params.sessionId === "lead" ? {
      enabled: true, running: true, stopping: false, questions: [],
      workers: [{id:"worker", task:"review", status:workerState, agent:"codex-cli", sessionId:"B"}],
    } : { enabled: false };
    case "lead/stop": leadStopped = params; return { requested: true };
    case "subscription/link":
      if (!params.dryRun) linked = params;
      return { profile:"second-account", label:params.label, dryRun:params.dryRun, gesture:{powershell:"provider login",posix:"provider login"} };
    case "session/start": {
      started = params;
      await emit("daemon:incoming", {method: "session/event", params: {sessionId: "other", event: {type: "session_started"}}});
      return { sessionId: "B" };
    }
    case "session/log": return { lines: [], total: 0 };
    case "forge/session": return profileBound ? { ...rows[0], drawings: snapshots } : null;
    case "forge/drawing":
      if (!delayNextDrawing) return drawing;
      delayNextDrawing = false;
      return new Promise((resolve) => { delayedDrawing = resolve; });
    case "forge/capture": capture = params; return snapshots.output;
    case "fleet/list": return { agents: [{ id: "claude-code", displayName: "Claude Code", detected: true, configured: true, source:"registry", authContextVar:"CLAUDE_CONFIG_DIR" }, {id:"codex-cli", displayName:"Codex CLI", detected:true, source:"registry", authContextVar:"CODEX_HOME" }] };
    case "project/list": return { projects: [] };
    case "session/list": return { sessions };
    default: return {};
  }
}, { shouldMockEvents: true });
const settled = () => new Promise((resolve) => setTimeout(resolve, 20));
const button = (root, text) => [...root.querySelectorAll("button")].find((b) => b.textContent.includes(text));
// What the header's second row held is a tab of the session's panel now: the
// session's own menu opens it (paneles-a-un-gesto D7).
async function openTab(root, name) {
  (root.querySelector('header .panelMenu button[aria-haspopup="menu"]')
    ?? root.querySelector('[data-side-panel] .panelMenu button[aria-haspopup="menu"]')).click();
  await settled();
  [...root.querySelectorAll('.panelMenu [role="menuitem"]')].find((item) => item.textContent.includes(name)).click();
  await settled();
}
const assert = (value, detail) => { if (!value) throw Error(detail); };
try {
  await loadUiState();
  setLocale("en");
  const preferences = document.createElement("div");
  document.body.append(preferences);
  let openedFleet = false;
  const settings = mount(Settings, { target: preferences, props: {
    onEditFile() {}, onGuarded(go) { go(); }, onFleet() { openedFleet = true; }
  }});
  await tick();
  button(preferences, "120%").click();
  await tick();
  button(preferences, "Compact").click();
  await tick();
  assert(persisted.textScale === 120 && persisted.compact, "Reading preferences were lost");
  assert(document.documentElement.hasAttribute("data-compact"), "Density was not applied");
  button(preferences, "100%").click();
  await tick();
  button(preferences, "Default").click();
  const appearance = preferences.querySelector("#tab-settings-appearance");
  appearance.focus();
  appearance.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
  await tick();
  assert(document.activeElement.id === "tab-settings-account", "Account navigation lost focus");
  assert(!preferences.querySelector("#panel-settings-account").hidden, "Account panel is hidden");
  assert(!accountActions.length, "Switching panels opened a browser without a request");
  button(preferences,"Sign in").click();
  button(preferences,"Manage account").click();
  button(preferences,"Sign out on the web").click();
  await settled();
  assert(accountActions.map(a => a.action + "/" + a.lang).join() === "login/en,manage/en,logout/en", "Account destinations differ");
  button(preferences,"Open Fleet").click();
  assert(openedFleet && accountActions.length === 3, "Agent access must remain separate");
  await unmount(settings);
  preferences.remove();
  const installer = {piece:"desktop", channel:"msi", state:"newer", action:"apply", latest:"0.3.1"};
  assert(updateOnExit([installer]), "An independent MSI can use the installer");
  assert(updateOnExit([{...installer,channel:"macApp"}]), "A standalone app can use the installer");
  for (const change of [{piece:"core"},{channel:"forgeBundle"}, {state:"upToDate"},
    {action:"withBundle"}, {channel:"source"}, {latest:null}]) {
    assert(!updateOnExit([{...installer,...change}]), "Ineligible installer: "+JSON.stringify(change));
  }
  await startConnListener();
  await emit("daemon:state", {state:"connected",endpoint:"local",version:"test",uptimeSeconds:1,sessions:0});
  await startIncomingRouter((key) => key);
  const home = document.getElementById("home");
  const panel = document.getElementById("session");
  mount(Home, { target: home, props: { initialProject: "/guides", onOpenSession() {} } });
  mount(ForgeSession, { target: panel, props: { sessionId: "A", projectRoot: "/guides", latestPreview: { path: "guide.meltemi", diagram: "guide", revision: 7 } } });
  await settled();
  assert(!home.querySelector(".advanced"), "Options crowd the initial screen");
  assert(home.querySelector(".send").getAttribute("aria-label")==="Send", "Missing accessible send label");
  const chip = button(home, "Forge profile");
  assert(chip?.textContent.includes("editorial"), "Default profile missing");
  assert(!panel.querySelector("summary"), "The session profile appeared before native activation");
  profileBound = true;
  await emit("daemon:incoming", { method: "session/event", params: { sessionId: "A", event: { type: "turn_completed" } } });
  await settled();
  assert(panel.querySelector("summary")?.textContent.includes("editorial"), "The first completed turn did not refresh an initially unavailable binding");
  chip.click(); await tick();
  button(home, "Private Meltemi Diagrams").click(); await tick();
  const textarea = home.querySelector("textarea");
  textarea.value = "Review the guide";
  textarea.dispatchEvent(new Event("input", { bubbles: true })); await tick();
  home.querySelector(".send").click(); await settled();
  assert(started?.forgeInstallation === "private-installation", "Exact Diagrams installation did not reach session/start");
  panel.querySelector("summary").click(); await tick();
  button(panel, "View saved revision").click(); await settled();
  const phase = panel.querySelector("select");
  phase.value = "input";
  phase.dispatchEvent(new Event("change", { bubbles: true })); await tick();
  delayedDrawing(drawing); await settled();
  assert(!panel.querySelector("img"), "The result loaded after the phase changed");
  phase.value = "output";
  phase.dispatchEvent(new Event("change", { bubbles: true })); await tick();
  assert(!button(panel, "View saved revision")?.disabled, "A stale request left the controls disabled");
  button(panel, "View saved revision").click(); await settled();
  assert(panel.querySelector("img")?.src.startsWith("data:image/svg+xml"), "Verified preview missing");
  assert(panel.querySelector("pre")?.textContent === "checked source", "Historical source missing");
  button(panel, "Open current project").click(); await settled();
  assert(openProject === snapshots.output.editorUrl, "Current project did not reach the native opener");
  button(panel, "Use the session preview revision").click(); await tick();
  button(panel, "Capture revision").click(); await settled();
  assert(capture?.phase === "output" && capture?.diagram === "guide" && capture.revision === 7, "Captured a different preview");
  // A stopped agent still has a work group. Its successor is selected by
  // the start response even if an unrelated session_started arrives first.
  const target = document.createElement("div");
  document.body.append(target);
  sessions = [{ sessionId:"A", projectRoot:"/guides", agentId:"claude-code",
    title:"Review onboarding", state:"ended", resumable:false, agentCommand:["claude"],
    startedAt:new Date().toISOString(), endedAt:new Date().toISOString() }];
  allSessions.set(sessions);
  let opened;
  const detail = mount(SessionDetail, {target, props:{sessionId:"A", onOpenSession(id) {opened=id;}}});
  await settled();
  assert(!button(target, "Add agent"), "The header still carries a second row");
  await openTab(target, "Session");
  button(target, "Add agent").click(); await settled();
  const dialog = target.querySelector("dialog");
  button(dialog, "Agent or configuration").click(); await tick();
  button(dialog, "Codex CLI").click(); await tick();
  assert(!button(dialog, "Forge profile"), "Claude profile leaked to Codex");
  button(dialog, "Options").click(); await tick();
  button(dialog, "Effort").click(); await tick();
  [...dialog.querySelectorAll(".item")].find(b => b.textContent.trim()==="high").click(); await tick();
  button(dialog, "Options").click(); await tick();
  assert(!dialog.querySelector(".advanced"), "Options did not collapse");
  const prompt = dialog.querySelector("textarea");
  prompt.value = "Check errors";
  prompt.dispatchEvent(new Event("input", { bubbles:true })); await tick();
  dialog.querySelector(".send").click(); await settled();
  assert(opened==="B" && started.agent==="codex-cli" && started.effort==="high" &&
    started.projectRoot==="/guides" && !started.forgeInstallation, "Wrong participant or options");
  assert(Object.values(get(uiState).workGroups).flat().some(ids => ids.join(",")==="A,B"), "Wrong session group");
  assert(Object.values(persisted.workGroups).flat().some(ids => ids.join(",")==="A,B"), "Group was not saved");
  await unmount(detail);
  sessions.push({...sessions[0], sessionId:"B", agentId:"codex-cli", title:"Check errors"});
  allSessions.set([...sessions]);
  mount(SessionDetail, {target, props:{sessionId:"B", onOpenSession(id) {opened=id;}}});
  await settled();
  // The participants of the work are listed in the Tasks tab, each with a way
  // to open it: the selector of the header left with its second row.
  await openTab(target, "Tasks");
  const participants = () => [...target.querySelectorAll("ul.participants > li")];
  assert(participants().length === 2 && button(participants()[0], "Open session"), "Ended participants cannot be reopened");
  await emit("daemon:state",{state:"connected", endpoint:"exec:ssh other", version:"test",sessions:0});
  await settled();
  assert(participants().length === 0, "Work crossed hosts");
  await emit("daemon:state",{state:"connected", endpoint:"local", version:"test",sessions:0});
  await settled();
  assert(participants().length === 2, "Missing work after reconnect");
  allSessions.set(sessions.slice(1)); await settled();
  await openTab(target, "Session");
  assert(participants().length === 0 && button(target,"Add agent"), "Partial history blocked further work");
  button(home, "Lead Agent").click();
  await tick();
  textarea.value = "Coordinate the guide review";
  textarea.dispatchEvent(new Event("input", { bubbles: true }));
  await tick();
  home.querySelector(".send").click();
  await settled();
  assert(leadStarted?.agent === "claude-code" && leadStarted.projectRoot === "/guides",
    "The composer did not start the selected Lead Agent");
  const leadTarget = document.createElement("div");
  document.body.append(leadTarget);
  sessions.push({ ...sessions[0], sessionId:"lead", title:"Review the guide", state:"active" });
  allSessions.set([...sessions]);
  const activeLead = mount(SessionDetail, {target:leadTarget, props:{sessionId:"lead", onOpenSession(id) {opened=id;}}});
  await settled();
  // The team is read beside the conversation, in the Tasks tab of the session's
  // panel: the header counts what runs and leads there (paneles-a-un-gesto D6).
  assert(!leadTarget.textContent.includes("Delegated tasks"), "The coordinator's team still takes room over the conversation");
  button(leadTarget, "1 task").click();
  await settled();
  assert(leadTarget.textContent.includes("Delegated tasks") && leadTarget.textContent.includes("Running"),
    "The coordinator transcript did not show its worker");
  workerState = "completed";
  await emit("daemon:incoming", { method:"session/event", params:{ sessionId:"lead", event:{type:"lead_worker"} } });
  await settled();
  assert(leadTarget.querySelector('section[aria-label="Lead Agent"]').textContent.includes("Completed"),
    "The worker's completed state did not reach the panel");
  button(leadTarget, "Open session").click();
  await settled();
  assert(opened === "B", "The worker link did not open its session");
  button(leadTarget, "Stop Lead Agent").click();
  await tick();
  button(leadTarget, "Stop the whole team").click();
  await settled();
  assert(leadStopped?.sessionId === "lead" && !leadStopped.keepWorkers, "Stop targeted a different session");
  await unmount(activeLead);

  const fleetTarget = document.createElement("div");
  document.body.append(fleetTarget);
  const fleetView = mount(Fleet, {target:fleetTarget, props:{onStart() {}}});
  await settled();
  button(fleetTarget, "Add configuration").click();
  await settled();
  const accountField = document.querySelector("#fleet-new-name");
  assert(document.activeElement === accountField, "Add configuration did not focus the name of the new one");
  accountField.value = "Second account";
  accountField.dispatchEvent(new Event("input", { bubbles:true }));
  await tick();
  button(document.body, "Create").click();
  await settled();
  assert(linked?.agent === "claude-code" && linked.label === "Second account" && !("name" in linked),
    "Fleet did not create a separate Claude configuration by its name");
  await unmount(fleetView);
  document.getElementById("result").textContent = "FORGE-BROWSER-PASS";
} catch (error) {
  document.getElementById("result").textContent = "FAIL " + error.stack;
}
