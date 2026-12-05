// SPDX-License-Identifier: Apache-2.0
// Interactive component smoke. The transport is the Tauri SDK's local mock.
import { mount, tick } from "svelte";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import Home from "../src/lib/views/Home.svelte";
import ForgeSession from "../src/lib/components/ForgeSession.svelte";
import { setLocale } from "../src/lib/i18n";
import { startIncomingRouter } from "../src/lib/stores";

const base = { profile: "editorial", lock: "same-lock", version: "1.0", harness: "claude-code" };
const rows = [
  { ...base, installation: "folder-installation", default: true, diagrams: { mode: "folder", root: "/guides" } },
  { ...base, installation: "private-installation", default: false, diagrams: { mode: "account", project: "private-project" } },
];
let started;
let capture;
let openProject;
let delayedDrawing;
let delayNextDrawing = true;
let profileBound = false;
const snapshots = { output: { path: "guide.meltemi", diagram: "guide", sha256: "digest", editorUrl: "https://diagrams.meltemi.dev/?project=private-project" } };
const drawing = { source: "checked source", preview: '<svg xmlns="http://www.w3.org/2000/svg"><title>Guide</title></svg>' };
mockIPC((command, { method, params, url }) => {
  if (command === "open_diagrams_project") { openProject = url; return null; }
  if (command !== "daemon_request") return null;
  switch (method) {
    case "forge/profiles": return rows;
    case "session/start": started = params; return { sessionId: "B" };
    case "forge/session": return profileBound ? { ...rows[0], drawings: snapshots } : null;
    case "forge/drawing":
      if (!delayNextDrawing) return drawing;
      delayNextDrawing = false;
      return new Promise((resolve) => { delayedDrawing = resolve; });
    case "forge/capture": capture = params; return snapshots.output;
    case "fleet/list": return { agents: [{ id: "claude-code", displayName: "Claude Code", detected: true, configured: true }] };
    case "project/list": return { projects: [] };
    case "session/list": return { sessions: [] };
    default: return {};
  }
}, { shouldMockEvents: true });
const settled = () => new Promise((resolve) => setTimeout(resolve, 20));
const button = (root, text) => [...root.querySelectorAll("button")].find((b) => b.textContent.includes(text));
const assert = (value, detail) => { if (!value) throw Error(detail); };
try {
  setLocale("en");
  await startIncomingRouter((key) => key);
  const home = document.getElementById("home");
  const panel = document.getElementById("session");
  mount(Home, { target: home, props: { initialProject: "/guides", onOpenSession() {} } });
  mount(ForgeSession, { target: panel, props: { sessionId: "A", projectRoot: "/guides", latestPreview: { path: "guide.meltemi", diagram: "guide", revision: 7 } } });
  await settled();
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
  document.getElementById("result").textContent = "FORGE-BROWSER-PASS";
} catch (error) {
  document.getElementById("result").textContent = "FAIL " + error.stack;
}
