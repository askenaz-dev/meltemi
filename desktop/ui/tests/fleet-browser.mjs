// SPDX-License-Identifier: Apache-2.0
// The fleet as a tree, on the real view over a fake daemon (flota-en-arbol):
// what a screen reader is told about each row, the one tab stop, the keys, and
// what the person folded.
import { mount, unmount, tick } from "svelte";
import { mockIPC } from "@tauri-apps/api/mocks";
import Fleet from "../src/lib/views/Fleet.svelte";
import { setLocale } from "../src/lib/i18n";
import { loadUiState } from "../src/lib/ui-state";
import "../src/app.css";

const BINARY = "C:\\Users\\ana.garcia\\AppData\\Roaming\\npm\\node_modules\\@anthropic-ai\\claude-code\\bin\\claude.exe";
const ADAPTER = "C:\\Program Files\\Meltemi\\resources\\adapters\\meltemi-acp-claude.exe";

const claude = {
  id: "claude-code", displayName: "Claude Code", source: "registry", integrationLevel: 2,
  verifiedLevel: 2, verifiedVersion: "2.1.336", mcpSupport: true, detected: true,
  binaryPath: ADAPTER, configured: true, installState: "ready", authContextVar: "CLAUDE_CONFIG_DIR",
  layers: [
    { kind: "cli", bin: "claude", detected: true, binaryPath: BINARY, source: "path" },
    { kind: "adapter", bin: "meltemi-acp-claude", detected: true, binaryPath: ADAPTER, bundled: true, source: "bundled" },
  ],
};
const codex = {
  id: "codex-cli", displayName: "Codex CLI", source: "registry", integrationLevel: 2,
  mcpSupport: true, detected: false, configured: false, installState: "adapter_missing",
  authContextVar: "CODEX_HOME",
  remedy: "The ACP adapter is missing: install it and refresh.",
  remedyCommand: "npm install -g @zed-industries/codex-acp",
  legalStatus: "tolerated", legalNote: "The adapter is a community project.",
  layers: [
    { kind: "cli", bin: "codex", detected: true, binaryPath: "C:\\tools\\codex.exe", source: "path" },
    { kind: "adapter", bin: "codex-acp", detected: false, install: "npm install -g @zed-industries/codex-acp" },
  ],
};
const absent = ["Gemini CLI", "GitHub Copilot CLI", "Cursor CLI", "OpenCode", "Aider", "Kiro CLI", "Goose", "Amp"]
  .map((displayName) => ({
    id: displayName.toLowerCase().replaceAll(" ", "-"), displayName, source: "registry",
    integrationLevel: 1, mcpSupport: false, detected: false, configured: false,
    installState: "not_detected", remedy: `Install ${displayName} and refresh.`,
    remedyCommand: `npm install -g ${displayName.toLowerCase().replaceAll(" ", "-")}`,
    layers: [{ kind: "cli", bin: displayName.toLowerCase().split(" ")[0], detected: false }],
  }));
const profile = (id, displayName, underlyingAgent, origin, more = {}) => ({
  id, displayName, source: "profile", integrationLevel: 2, mcpSupport: true,
  detected: underlyingAgent === "claude-code", configured: false, underlyingAgent, origin,
  installState: underlyingAgent === "claude-code" ? "ready" : "adapter_missing",
  contextVars: underlyingAgent === "claude-code" ? ["CLAUDE_CONFIG_DIR"] : ["CODEX_HOME"], ...more,
});
let agents = [
  claude,
  ...absent.slice(0, 3),
  codex,
  ...absent.slice(3),
  profile("trabajo", "Trabajo", "claude-code", "managed"),
  profile("equipo-b", "equipo-b", "claude-code", "user"),
  profile("personal", "Personal", "codex-cli", "managed"),
  profile("fantasma", "fantasma", "un-agente-que-no-existe", "user"),
];

let stored = { locale: "es", activeProject: "C:/repos/meltemi" };
let saved = null;
let calls = [];

mockIPC((command, args) => {
  if (command === "ui_state_load") return stored;
  if (command === "ui_state_save") { saved = args.state; return null; }
  if (command !== "daemon_request") return null;
  const { method, params } = args;
  calls.push({ method, params });
  if (method === "fleet/list") return { registryVersion: "2026-10-28", agents };
  if (method === "harness/effective") return { rules: [] };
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
function key(target, name, props = {}) {
  const event = new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true, ...props });
  target.dispatchEvent(event);
  return event;
}
const grid = () => root.querySelector('[role="treegrid"]');
const rowsNow = () => [...grid().querySelectorAll("tbody tr")];
const row = (name) => rowsNow().find((node) => node.querySelector(".name")?.textContent.trim() === name);
const names = () => rowsNow().map((node) => node.querySelector(".name")?.textContent.trim());
const told = (node) => ["aria-level", "aria-posinset", "aria-setsize", "aria-expanded"]
  .map((attribute) => node.getAttribute(attribute) ?? "-").join(" ");
const focused = () => document.activeElement?.querySelector?.(".name")?.textContent.trim();
/** Everything a Tab press could land on inside the tree. */
const tabStops = () => [...grid().querySelectorAll("tr, button, a, input")]
  .filter((node) => node.tabIndex >= 0);

try {
  await loadUiState();
  setLocale("es");
  let started = null;
  let view = mount(Fleet, { target: root, props: { onStart: (id) => { started = id; } } });
  await until(() => grid() && row("Claude Code"), "The fleet did not draw its tree");

  // --- what the tree is, and what it tells a screen reader ----------------------
  assert(grid().getAttribute("aria-label") === "Flota", "The tree has no name");
  assert(JSON.stringify(names()) === JSON.stringify([
    "Claude Code", "Predeterminada", "equipo-b", "Trabajo",
    "Codex CLI", "Predeterminada", "Personal",
    "Sin instalar", "Sin agente en el catálogo",
  ]), "The rows are not the installed agents with their configurations and the two groups: " + names());
  assert(root.querySelector(".summary").textContent.replace(/\s+/g, " ").trim() === "2 agentes instalados · 6 configuraciones",
    "The header does not count the installed agents and their configurations");
  assert(told(row("Claude Code")) === "1 1 4 true", "An agent does not say its level, its place and that it is open: " + told(row("Claude Code")));
  assert(told(row("Trabajo")) === "2 3 3 -", "A configuration does not say it is of level 2 and its place among its sisters: " + told(row("Trabajo")));
  assert(told(row("Sin instalar")) === "1 3 4 false", "The group of agents that are not installed is not born folded: " + told(row("Sin instalar")));
  assert(row("Sin instalar").textContent.includes("8"), "The group does not say how many it gathers");
  assert(!row("Gemini CLI"), "A folded group showed its rows");
  assert(row("Claude Code").textContent.includes("3 configuraciones")
    && row("Claude Code").textContent.includes("Agente de este proyecto"),
    "An agent does not say how many configurations it has, or that the project uses it");
  assert(row("Codex CLI").textContent.includes("falta el adaptador") && row("Codex CLI").textContent.includes("▲"),
    "The agent missing its adapter was hidden, or lost its state");
  // The relation is in the row's own name, never in its indent.
  assert(row("Trabajo").getAttribute("aria-label") === "Trabajo, configuración de Claude Code, Cuenta",
    "A configuration does not name its agent: " + row("Trabajo").getAttribute("aria-label"));
  assert(row("equipo-b").getAttribute("aria-label") === "equipo-b, configuración de Claude Code, Escrita a mano",
    "A hand-written configuration does not say so");
  assert(rowsNow()[1].getAttribute("aria-label") === "Predeterminada, configuración de Claude Code, Cuenta",
    "The default configuration does not name its agent");
  assert(grid().querySelectorAll('td[role="gridcell"]').length === rowsNow().length * 3, "A row is not three cells");

  // --- one tab stop ------------------------------------------------------------
  assert(rowsNow().filter((node) => node.tabIndex === 0).length === 1 && rowsNow()[0].tabIndex === 0,
    "The tree is not a single tab stop on its first row");
  assert(tabStops().every((node) => node === rowsNow()[0] || rowsNow()[0].contains(node)),
    "Tab would walk every row: a control outside the row in focus is a tab stop");
  rowsNow()[1].focus();
  await until(() => rowsNow()[1].tabIndex === 0, "The tab stop did not follow the focus");
  // The default has one control, «Usar»: Tab reaches it and then leaves the tree.
  assert(tabStops().length === 2 && tabStops()[1].textContent.trim() === "Usar",
    "Tab does not go through the row's own controls and out: " + tabStops().length);

  // --- the keys ----------------------------------------------------------------
  rowsNow()[0].focus();
  assert(key(rowsNow()[0], "ArrowDown").defaultPrevented, "The arrow was left to the page");
  await until(() => focused() === "Predeterminada", "ArrowDown did not go to the next row");
  key(document.activeElement, "ArrowDown");
  await until(() => focused() === "equipo-b", "ArrowDown did not go on");
  key(document.activeElement, "ArrowLeft");
  await until(() => focused() === "Claude Code", "ArrowLeft did not go up to the agent");
  key(document.activeElement, "ArrowLeft");
  await until(() => told(row("Claude Code")) === "1 1 4 false" && !row("Trabajo"), "ArrowLeft did not fold the agent");
  assert(saved?.fleetFolds?.["agent:claude-code"] === false, "What was folded was not remembered");
  assert(focused() === "Claude Code", "Folding lost the focus");
  key(document.activeElement, "ArrowRight");
  await until(() => told(row("Claude Code")) === "1 1 4 true", "ArrowRight did not unfold the agent");
  assert(focused() === "Claude Code", "The first ArrowRight moved instead of unfolding");
  key(document.activeElement, "ArrowRight");
  await until(() => focused() === "Predeterminada", "The second ArrowRight did not go to the first configuration");
  key(document.activeElement, "End");
  await until(() => focused() === "Sin agente en el catálogo", "End did not go to the last row in sight");
  assert(!row("fantasma"), "End unfolded something");
  key(document.activeElement, "Home");
  await until(() => focused() === "Claude Code", "Home did not go to the first row");
  assert(!key(document.activeElement, "Tab").defaultPrevented, "Tab was taken from the browser");

  // --- the groups --------------------------------------------------------------
  row("Sin instalar").focus();
  key(document.activeElement, "ArrowRight");
  await until(() => row("Gemini CLI"), "ArrowRight did not unfold the group");
  assert(saved.fleetFolds["group:not-installed"] === true, "Unfolding the group was not remembered");
  assert(told(row("Gemini CLI")) === "2 1 8 -" && told(row("Amp")) === "2 8 8 -", "An agent in the group does not say its place");
  assert(row("Gemini CLI").textContent.includes("Cómo instalarlo"), "An agent that is not installed does not offer how to install it");
  key(document.activeElement, "Enter");
  await until(() => !row("Gemini CLI"), "Enter on a group did not fold it");
  row("Sin agente en el catálogo").querySelector(".twisty").dispatchEvent(new MouseEvent("click", { bubbles: true }));
  await until(() => row("fantasma"), "The pointer did not unfold the group");
  assert(row("fantasma").textContent.includes("apunta a un-agente-que-no-existe, que no está en el catálogo"),
    "A configuration without a known agent does not say what it points to");

  // --- the detail --------------------------------------------------------------
  row("Codex CLI").focus();
  key(document.activeElement, "Enter");
  await until(() => root.querySelector("aside")?.getAttribute("aria-label") === "Codex CLI", "Enter did not open the detail of the row");
  assert(row("Codex CLI").getAttribute("aria-selected") === "true", "The open row is not marked");
  assert(rowsNow().length > 3, "The detail took the list away");
  key(document.activeElement, "Escape");
  await until(() => !root.querySelector("aside"), "Escape did not close the detail");
  await until(() => focused() === "Codex CLI", "Closing the detail did not give the keyboard back to its row");

  // --- «Usar» ------------------------------------------------------------------
  row("Trabajo").querySelector("td:last-child button").click();
  assert(started === "trabajo", "Using a configuration did not start with its identifier: " + started);
  rowsNow()[1].querySelector("td:last-child button").click();
  assert(started === "claude-code", "Using the default did not start with the agent itself: " + started);
  assert(!row("Personal").querySelector("td:last-child button"), "A configuration of an agent that cannot be launched offered to be used");

  // --- what was folded is how the tree comes back -------------------------------
  row("Claude Code").focus();
  key(document.activeElement, "ArrowLeft");
  await until(() => !row("Trabajo"), "The agent did not fold");
  await unmount(view);
  view = mount(Fleet, { target: root, props: { onStart() {} } });
  await until(() => grid() && row("Claude Code"), "The fleet did not come back");
  assert(told(row("Claude Code")) === "1 1 4 false" && !row("Trabajo"), "The agent the person folded came back open");
  assert(row("fantasma") && !row("Gemini CLI"), "The groups did not come back as they were left");
  assert(JSON.stringify(saved.fleetFolds) === JSON.stringify({
    "agent:claude-code": false, "group:not-installed": false, "group:orphans": true,
  }), "The host was not given what to remember: " + JSON.stringify(saved.fleetFolds));

  await unmount(view);
  document.getElementById("result").textContent = "FLEET-BROWSER-PASS";
} catch (error) {
  document.getElementById("result").textContent = "FAIL " + error.stack;
}
