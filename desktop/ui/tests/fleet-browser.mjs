// SPDX-License-Identifier: Apache-2.0
// The fleet as a tree, on the real view over a fake daemon (flota-en-arbol):
// what a screen reader is told about each row, the one tab stop, the keys, and
// what the person folded.
import { mount, unmount, tick } from "svelte";
import { mockIPC } from "@tauri-apps/api/mocks";
import Fleet from "../src/lib/views/Fleet.svelte";
import { setLocale } from "../src/lib/i18n";
import { loadUiState } from "../src/lib/ui-state";
import { notices } from "../src/lib/notices";
import { get } from "svelte/store";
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
  profile("trabajo", "Trabajo", "claude-code", "managed", { model: "opus", effort: "high" }),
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
  if (method === "subscription/link") return link(params);
  if (method === "subscription/rename") return rename(params);
  if (method === "subscription/unlink") {
    agents = agents.filter((row) => row.id !== params.name);
    return { profile: params.name, contextDir: "C:\\data\\subscriptions\\" + params.name };
  }
  if (method === "harness/effective") return { rules: [] };
  return {};
}, { shouldMockEvents: true });

/** What the fake daemon refuses with: the prose, and the reason as data. */
function refuse(reason, field, detail) {
  throw {
    code: 2005, message: "subscription refused", kind: "subscription_refused", detail,
    remedy: "Choose a different name.",
    subscriptionRefused: field ? { reason, field } : { reason },
  };
}
/** `subscription/link`, with the rules this scenario needs and no others. */
function link({ agent, label, contextVar, dryRun }) {
  const name = (label ?? "").trim();
  if (!name) refuse("label_empty", "label", "the configuration has no name");
  if (name === "Reservado") refuse("label_reserved_for_teams", "label", "the name is reserved for teams");
  if (agent === "codex-cli" && !contextVar) refuse("context_var_required", "contextVar", "codex-cli needs a valid provider context variable");
  if (contextVar && !/^[A-Z][A-Z0-9_]*$/.test(contextVar)) refuse("context_var_invalid", "contextVar", "not a provider context variable");
  if (agents.some((row) => row.underlyingAgent === agent && row.displayName.toLowerCase() === name.toLowerCase())) {
    refuse("label_taken", "label", "the agent already has a configuration called that");
  }
  const id = name.toLowerCase().replaceAll(" ", "-");
  const answer = {
    profile: id, agent, label: name,
    gesture: {
      var: "CLAUDE_CONFIG_DIR", value: "C:\\data\\subscriptions\\" + id, hint: "claude login",
      posix: `CLAUDE_CONFIG_DIR='/data/subscriptions/${id}' claude login`,
      powershell: `$env:CLAUDE_CONFIG_DIR = 'C:\\data\\subscriptions\\${id}'; claude login`,
    },
  };
  if (name === "Vieja") answer.reusesContextDir = true;
  if (dryRun) return { ...answer, dryRun: true };
  agents = [...agents, profile(id, name, agent, "managed")];
  return answer;
}
/** `subscription/rename`: the name changes, the identifier does not. */
function rename({ name, label }) {
  const next = (label ?? "").trim();
  const current = agents.find((row) => row.id === name);
  if (!next) refuse("label_empty", "label", "the configuration has no name");
  if (agents.some((row) => row !== current && row.underlyingAgent === current.underlyingAgent
    && row.displayName.toLowerCase() === next.toLowerCase())) {
    refuse("label_taken", "label", "the agent already has a configuration called that");
  }
  agents = agents.map((row) => (row === current ? { ...row, displayName: next } : row));
  return { profile: name, agent: current.underlyingAgent, label: next };
}
const sent = (method) => calls.filter((call) => call.method === method).map(({ params }) => params);
const links = () => calls.filter(({ method }) => method === "subscription/link").map(({ params }) => params);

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
function write(field, text) {
  field.focus();
  field.value = text;
  field.dispatchEvent(new Event("input", { bubbles: true }));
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

  // --- the panel of an agent: a sentence, its layers, and paths that read whole ---
  const panel = () => root.querySelector("aside");
  const lines = (selector) => [...panel().querySelectorAll(selector)].map((node) => node.textContent.replace(/\s+/g, " ").trim());
  const open = async (name, label = name, node = row(name)) => {
    node.focus();
    key(document.activeElement, "Enter");
    await until(() => panel()?.getAttribute("aria-label") === label, "The panel of " + name + " did not open: " + panel()?.getAttribute("aria-label"));
  };
  const close = async () => {
    key(document.activeElement, "Escape");
    await until(() => !panel(), "Escape did not close the panel");
  };
  await open("Claude Code");
  assert(panel().offsetWidth === 268, "The panel is not the 268 px the paths have to fit in: " + panel().offsetWidth);
  assert(panel().querySelector(".how").textContent
    === "Meltemi maneja Claude Code con un adaptador propio, incluido en la instalación. El CLI oficial es el tuyo.",
    "The panel does not say how Meltemi handles an agent with its own adapter");
  assert(JSON.stringify(lines("ul.layers li")) === JSON.stringify(["● CLI oficial · presente", "● Adaptador de Meltemi · incluido"]),
    "The layers are not a glyph and a word each: " + lines("ul.layers li"));
  assert(panel().querySelector(".level").textContent.trim() === "Nivel 2 · verificado con 2.1.336",
    "The level does not say what it was verified with");
  const tech = panel().querySelector("details.tech");
  assert(!tech.open && tech.querySelector("summary").textContent.trim() === "Detalle técnico", "The technical detail was not born folded");
  assert(!tech.querySelector(".path").checkVisibility(), "A path is on screen before the technical detail is opened");
  assert(!panel().querySelector(".remedy"), "An agent that is ready was given a remedy");
  tech.querySelector("summary").click();
  await until(() => tech.open && tech.querySelector(".path").checkVisibility(), "The technical detail did not open");
  const path = [...tech.querySelectorAll(".path")].find((node) => node.textContent === BINARY);
  assert(path, "A path does not read whole, character for character");
  const pieces = [...path.querySelectorAll(".piece")];
  const height = pieces[0].offsetHeight;
  assert(pieces.every((piece) => piece.offsetHeight === height), "A path broke inside a name");
  const rowsOfPath = [...new Set(pieces.map((piece) => piece.offsetTop))]
    .map((top) => pieces.filter((piece) => piece.offsetTop === top));
  assert(rowsOfPath.length >= 3, "The path was not wider than the panel, so the case proves nothing: " + rowsOfPath.length);
  assert(rowsOfPath.slice(0, -1).every((line) => line.at(-1).textContent.endsWith("\\")),
    "A line of a path did not end after a separator");
  const body = panel().querySelector(".body");
  assert(body.scrollWidth <= body.clientWidth, "The panel scrolls sideways to show a path");
  assert(tech.querySelectorAll('button[aria-label="Copiar la ruta"]').length === 2, "A path cannot be copied");
  const facts = lines("details.tech dd");
  assert(facts.includes("sí") && facts.includes("registro") && facts.includes("claude-code"),
    "MCP, the origin and the identifier are not in the technical detail: " + facts);
  assert(panel().textContent.includes("Harness"), "The panel lost the agent's harness");
  await close();

  // What is missing and how to fix it is never folded.
  await open("Codex CLI");
  assert(panel().querySelector(".how").textContent.startsWith("Meltemi maneja Codex CLI con un adaptador ACP que instalas tú."),
    "The panel does not say that the adapter is the person's to install");
  assert(JSON.stringify(lines("ul.layers li")) === JSON.stringify(["● CLI oficial · presente", "○ Adaptador ACP · falta"]),
    "A missing layer is not said with its glyph and its word: " + lines("ul.layers li"));
  const remedy = panel().querySelector(".remedy");
  const legal = panel().querySelector(".legal");
  assert(remedy?.getClientRects().length > 0 && !panel().querySelector("details.tech").contains(remedy)
    && remedy.querySelector("code").textContent === "npm install -g @zed-industries/codex-acp"
    && remedy.querySelector('button[aria-label="Copiar el comando"]'),
    "The remedy and its command are not in sight without unfolding anything");
  assert(legal?.getClientRects().length > 0 && !panel().querySelector("details.tech").contains(legal)
    && legal.textContent.includes("The adapter is a community project."), "The legal note was folded away");
  assert(!panel().querySelector("details.tech").open, "The technical detail of another agent came open");
  await close();

  // An agent of a single layer is said in its own words.
  row("Sin instalar").focus();
  key(document.activeElement, "ArrowRight");
  await until(() => row("Gemini CLI"), "The group did not unfold");
  await open("Gemini CLI");
  assert(panel().querySelector(".how").textContent === "Gemini CLI habla ACP por sí mismo: Meltemi lanza su CLI.",
    "An agent that speaks ACP on its own is not said so: " + panel().querySelector(".how").textContent);
  assert(JSON.stringify(lines("ul.layers li")) === JSON.stringify(["○ CLI oficial · falta"]), "The single layer is not listed");
  assert(panel().querySelector(".remedy code").textContent === "npm install -g gemini-cli", "How to install it is not in sight");
  await close();
  row("Sin instalar").focus();
  key(document.activeElement, "ArrowLeft");
  await until(() => !row("Gemini CLI"), "The group did not fold back");

  // --- «Usar» ------------------------------------------------------------------
  row("Trabajo").querySelector("td:last-child button").click();
  assert(started === "trabajo", "Using a configuration did not start with its identifier: " + started);
  rowsNow()[1].querySelector("td:last-child button").click();
  assert(started === "claude-code", "Using the default did not start with the agent itself: " + started);
  assert(!row("Personal").querySelector("td:last-child button"), "A configuration of an agent that cannot be launched offered to be used");

  // --- a new configuration: the name, its identifier, and what is refused --------
  const dialog = () => document.querySelector('[role="dialog"]');
  const field = (id) => dialog().querySelector("#" + id);
  const error = (id) => dialog().querySelector("#" + id + "-error")?.textContent.trim();
  const create = () => [...dialog().querySelectorAll("button")].find((node) => node.textContent.trim() === "Crear");
  const add = row("Claude Code").querySelector("td:last-child button");
  assert(add.textContent.trim() === "Añadir configuración", "An installed agent does not offer to add a configuration");
  add.click();
  await until(() => dialog(), "Adding a configuration did not open its form");
  assert(dialog().getAttribute("aria-modal") === "true"
    && dialog().querySelector("h2").textContent === "Nueva configuración de Claude Code", "The form does not say what it creates");
  await until(() => document.activeElement === field("fleet-new-name"), "The name did not take the keyboard");
  assert(dialog().querySelectorAll("input").length === 1, "An agent that declares its variable was asked for more than a name");
  assert(dialog().textContent.includes("Acceso: cuenta."), "The form does not say how the configuration signs in");
  assert(!create().disabled, "The button was born disabled");

  // Pressed with nothing written: the form says what is missing, by the field.
  create().click();
  await until(() => error("fleet-new-name") === "Escribe un nombre.", "Sending without a name did not say what is missing");
  assert(field("fleet-new-name").getAttribute("aria-invalid") === "true", "The empty field is not marked as invalid");
  assert(field("fleet-new-name").getAttribute("aria-describedby").split(" ").includes("fleet-new-name-error"),
    "The message is not tied to its field for a screen reader");
  assert(document.activeElement === field("fleet-new-name"), "The keyboard did not go to the field in question");
  assert(links().length === 0, "An empty name was sent to the daemon");

  // The identifier is the daemon's, and it is shown before anything exists.
  write(field("fleet-new-name"), "Cuenta del trabajo");
  await until(() => dialog().querySelector(".help code")?.textContent === "cuenta-del-trabajo",
    "The identifier was not shown before creating");
  assert(!dialog().querySelector("#fleet-new-name-error"), "A refusal outlived the text it was about");
  assert(links().length > 0 && links().every((sent) => sent.dryRun === true && sent.label && !("name" in sent)),
    "Something other than a query was sent while writing: " + JSON.stringify(links()));
  assert(!row("Cuenta del trabajo"), "Something was created before the press");
  write(field("fleet-new-name"), "Vieja");
  await until(() => dialog().querySelector(".reuses"), "The form did not say that a folder would be reused");
  assert(dialog().querySelector(".reuses").textContent.includes("Se reutiliza"), "The reuse is not said in words");

  // A name the agent already has: said beside the field, in this language,
  // and what was written stays.
  write(field("fleet-new-name"), "Trabajo");
  create().click();
  await until(() => error("fleet-new-name") === "Claude Code ya tiene una configuración llamada «Trabajo».",
    "The refusal was not said beside its field in the language of the interface: " + error("fleet-new-name"));
  assert(field("fleet-new-name").value === "Trabajo", "What was written was lost");
  assert(field("fleet-new-name").getAttribute("aria-invalid") === "true", "The refused field is not marked as invalid");
  assert(dialog(), "A refusal closed the form");
  // A reason this build has no words for: the daemon's own, in the same place.
  write(field("fleet-new-name"), "Reservado");
  create().click();
  await until(() => error("fleet-new-name")?.includes("the name is reserved for teams"),
    "An unknown reason was not shown with the daemon's text beside its field");

  // Created: listed under its agent, announced, with the keyboard on its row
  // and its sign-in command one gesture from copied.
  write(field("fleet-new-name"), "Cuenta del trabajo");
  field("fleet-new-name").form.requestSubmit();
  await until(() => !dialog() && row("Cuenta del trabajo"), "The new configuration was not listed under its agent");
  assert(told(row("Cuenta del trabajo")) === "2 2 4 -", "The new row is not among its agent's configurations: " + told(row("Cuenta del trabajo")));
  assert(links().at(-1).label === "Cuenta del trabajo" && !links().at(-1).dryRun && !("name" in links().at(-1)),
    "The configuration was not created by its free name: " + JSON.stringify(links().at(-1)));
  assert(calls.filter(({ method }) => method === "fleet/list").length >= 2, "The catalog was not read again");
  assert(get(notices).some((notice) => notice.text === "Configuración «Cuenta del trabajo» creada"), "Creating was not announced");
  await until(() => focused() === "Cuenta del trabajo", "The focus did not go to the new row");
  await until(() => root.querySelector("aside")?.textContent.includes("claude login"), "The sign-in command is not in the panel of what was created");
  assert(root.querySelectorAll('aside .command button[aria-label="Copiar el comando"]').length === 2,
    "The sign-in command is not one gesture from copied, in both shells");
  assert(focused() === "Cuenta del trabajo", "The panel took the keyboard from the new row");
  key(document.activeElement, "Escape");
  await until(() => !root.querySelector("aside"), "Escape did not close the panel");

  // An agent that declares no variable is asked for the provider's.
  row("Codex CLI").querySelector("td:last-child button").click();
  await until(() => dialog(), "The form did not open on the second agent");
  assert(dialog().querySelectorAll("input").length === 2 && field("fleet-new-var"), "The provider's variable was not asked for");
  assert(dialog().querySelector("#fleet-new-var-help").textContent.includes("su documentación"), "The form does not say what the variable is for");
  write(field("fleet-new-name"), "Cliente");
  create().click();
  await until(() => error("fleet-new-var") === "Escribe la variable que el proveedor documenta.", "The missing variable was not said beside its field");
  assert(document.activeElement === field("fleet-new-var"), "The keyboard did not go to the variable");
  write(field("fleet-new-var"), "codex_home");
  create().click();
  await until(() => error("fleet-new-var")?.startsWith("La variable va en mayúsculas"), "A malformed variable was not said beside its field");
  assert(field("fleet-new-name").value === "Cliente" && field("fleet-new-var").value === "codex_home", "A refusal emptied the form");
  key(field("fleet-new-var"), "Escape");
  await until(() => !dialog(), "Escape did not close the form");
  await until(() => focused() === "Codex CLI", "Cancelling did not give the keyboard back to the agent's row");
  assert(!row("Cliente"), "A cancelled form created something");

  // --- the panel of a configuration: what it has, what it inherits ---------------
  const within = (label) => [...panel().querySelectorAll("button")].find((node) => node.textContent.trim() === label);
  await open("Cuenta del trabajo", "Cuenta del trabajo · configuración de Claude Code");
  assert(JSON.stringify(lines("section h3")) === JSON.stringify(["Acceso", "Harness", "Valores por defecto"]),
    "The panel is not access, harness and defaults, in that order: " + lines("section h3"));
  assert(panel().textContent.includes("Cuenta. El CLI inicia sesión en una carpeta propia de esta configuración."),
    "The panel does not say how the configuration signs in");
  assert(panel().textContent.includes("Usa el harness de Claude Code."), "A new configuration does not say whose harness it uses");
  assert(panel().textContent.includes("No tiene valores propios: cada sesión elige los suyos."),
    "A new configuration does not say that it has no defaults of its own");
  assert(panel().querySelectorAll('.command button[aria-label="Copiar el comando"]').length === 2
    && panel().textContent.includes("claude login"), "The panel of what was just created lost its sign-in command");
  const detail = panel().querySelector("details.tech");
  assert(!detail.open, "The technical detail of a configuration was not born folded");
  detail.querySelector("summary").click();
  await until(() => detail.open, "The technical detail did not open");
  assert(JSON.stringify(lines("details.tech dd")) === JSON.stringify(["cuenta-del-trabajo", "CLAUDE_CONFIG_DIR", "Creada en Meltemi"]),
    "The technical detail is not the identifier, the variable and the origin: " + lines("details.tech dd"));

  // Renamed: the name changes, the identifier does not.
  within("Cambiar nombre").click();
  const renameField = () => panel().querySelector("#fleet-rename-name");
  await until(() => document.activeElement === renameField(), "Renaming did not take the keyboard to the name");
  assert(renameField().value === "Cuenta del trabajo", "Renaming did not start from the name it has");
  write(renameField(), "  ");
  renameField().form.requestSubmit();
  await until(() => panel().querySelector("#fleet-rename-error")?.textContent.trim() === "Escribe un nombre.",
    "A blank name was not refused beside the field");
  assert(sent("subscription/rename").length === 0, "A blank name was sent to the daemon");
  write(renameField(), "trabajo");
  renameField().form.requestSubmit();
  await until(() => panel().querySelector("#fleet-rename-error")?.textContent.trim() === "Claude Code ya tiene una configuración llamada «trabajo».",
    "A name the agent already has was not refused beside the field: " + panel().querySelector("#fleet-rename-error")?.textContent);
  assert(renameField().value === "trabajo" && renameField().getAttribute("aria-invalid") === "true", "The refused name was lost or left unmarked");
  write(renameField(), "Cliente A");
  renameField().form.requestSubmit();
  await until(() => row("Cliente A") && !row("Cuenta del trabajo"), "The new name did not reach the tree");
  assert(JSON.stringify(sent("subscription/rename").at(-1)) === JSON.stringify({ name: "cuenta-del-trabajo", label: "Cliente A" }),
    "Renaming did not name the configuration by its identifier: " + JSON.stringify(sent("subscription/rename").at(-1)));
  await until(() => panel()?.getAttribute("aria-label") === "Cliente A · configuración de Claude Code", "The panel did not follow the new name");
  assert(lines("details.tech dd")[0] === "cuenta-del-trabajo", "Renaming changed the identifier");
  assert(get(notices).some((notice) => notice.text === "Ahora se llama «Cliente A»"), "Renaming was not announced");
  assert(!renameField(), "The form stayed open after renaming");

  // Removed: asked first, with what is NOT deleted said in the question.
  within("Quitar").click();
  const confirm = () => document.querySelector('[role="alertdialog"]');
  await until(() => confirm(), "Removing did not ask first");
  assert(confirm().querySelector("h2").textContent === "Quitar «Cliente A»"
    && confirm().textContent.includes("La carpeta con la sesión del CLI no se borra"),
    "The question does not say that the folder of the CLI's session is kept");
  assert(document.activeElement.textContent.trim() === "Cancelar", "The safe answer does not have the keyboard");
  document.activeElement.click();
  await until(() => !confirm(), "Cancelling did not close the question");
  assert(sent("subscription/unlink").length === 0 && row("Cliente A"), "A cancelled removal removed something");
  within("Quitar").click();
  await until(() => confirm(), "Removing did not ask again");
  [...confirm().querySelectorAll("button")].find((node) => node.textContent.trim() === "Quitar").click();
  await until(() => !row("Cliente A") && !panel(), "The removed configuration stayed in the fleet");
  assert(JSON.stringify(sent("subscription/unlink")) === JSON.stringify([{ name: "cuenta-del-trabajo" }]), "The removal did not name the identifier");
  assert(get(notices).some((notice) => notice.text === "Configuración «Cliente A» quitada. Su carpeta queda en C:\\data\\subscriptions\\cuenta-del-trabajo"),
    "The notice does not name the folder that was left: " + get(notices).map((notice) => notice.text).join(" | "));
  await until(() => focused() === "Claude Code", "The keyboard was left on a row that no longer exists");

  // One with defaults of its own shows them; one written by hand names its file.
  await open("Trabajo", "Trabajo · configuración de Claude Code");
  assert(JSON.stringify(lines("section dl dt, section dl dd")) === JSON.stringify(["Modelo", "opus", "Esfuerzo", "high"]),
    "The defaults a configuration declares are not shown: " + lines("section dl dt, section dl dd"));
  assert(within("Cambiar nombre") && within("Quitar"), "A configuration created in Meltemi cannot be renamed or removed");
  assert(!panel().querySelector(".command"), "A sign-in command was invented for a configuration that was not created in this run");
  await close();
  await open("equipo-b", "equipo-b · configuración de Claude Code");
  assert(!within("Cambiar nombre") && !within("Quitar"), "A hand-written configuration offers to be renamed or removed");
  assert(panel().querySelector(".notOurs").textContent.trim() === "Está escrita a mano en tu config.toml. Se cambia y se quita en ese archivo.",
    "A hand-written configuration does not name the file it is changed in");
  panel().querySelector("details.tech summary").click();
  assert(lines("details.tech dd").at(-1) === "Escrita a mano en tu config.toml", "The origin of a hand-written configuration is not said");
  await close();

  // The default is the CLI's own folder: nothing to rename, nothing to remove.
  await open("Predeterminada", "Predeterminada · configuración de Claude Code", rowsNow()[1]);
  assert(!within("Cambiar nombre") && !within("Quitar") && !panel().querySelector(".notOurs"),
    "The default configuration offers to be renamed or removed");
  assert(panel().textContent.includes("la que usa cuando no se le indica otra"), "The default does not say which folder it is");
  within("Ver el harness de Claude Code").click();
  await until(() => panel()?.getAttribute("aria-label") === "Claude Code", "The harness link did not lead to the agent");
  await close();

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

  // --- an agent with nothing but its default invites to add another --------------
  const remount = async (next) => {
    await unmount(view);
    agents = next;
    view = mount(Fleet, { target: root, props: { onStart() {} } });
  };
  const refreshButton = () => [...root.querySelectorAll("button")].find((node) => node.textContent.includes("Refrescar la detección"));
  await remount([claude, ...absent]);
  await until(() => grid() && row("Claude Code") && !row("Codex CLI"), "The fleet did not follow the catalog");
  row("Claude Code").focus();
  key(document.activeElement, "ArrowRight");
  const invitation = () => rowsNow().find((node) => node.textContent.includes("Añade otra: la del trabajo, una personal."));
  await until(() => invitation(), "An agent with only its default does not invite to add another");
  assert(JSON.stringify(names().slice(0, 2)) === JSON.stringify(["Claude Code", "Predeterminada"])
    && rowsNow()[2] === invitation() && told(invitation()) === "2 2 2 -",
    "The invitation is not the row that ends the agent, under its default: " + told(invitation()));
  assert(row("Claude Code").textContent.includes("1 configuración") && !row("Claude Code").textContent.includes("configuraciones"),
    "The invitation was counted as a configuration, or one was said in the plural");
  assert(invitation().querySelector("button")?.textContent.trim() === "Añadir configuración", "The invitation has no control of its own");
  invitation().focus();
  await until(() => invitation().querySelector("button").tabIndex === 0, "The control of the invitation cannot be reached with Tab");
  key(invitation(), "Enter");
  await until(() => dialog()?.querySelector("h2").textContent === "Nueva configuración de Claude Code", "Enter on the invitation did not open the form");
  key(document.activeElement, "Escape");
  await until(() => !dialog() && document.activeElement === invitation(), "Cancelling did not give the keyboard back to the invitation");
  invitation().querySelector("button").click();
  await until(() => dialog(), "The control of the invitation did not open the form");
  key(document.activeElement, "Escape");
  await until(() => !dialog(), "Escape did not close the form");

  // --- nothing installed: the group is open and the view says so ------------------
  await remount(absent);
  await until(() => grid() && row("Gemini CLI") && !row("Claude Code"), "With nothing installed the group was not shown open");
  assert(told(row("Sin instalar")) === "1 1 1 true", "The group is not born open when it is all there is: " + told(row("Sin instalar")));
  assert(rowsNow().length === 9 && row("Sin instalar").textContent.includes("8"), "The eight agents that are not installed are not all in sight");
  assert(root.querySelector(".none")?.textContent.trim() === "Ningún agente instalado. Meltemi maneja los CLI oficiales que ya tienes.",
    "The view does not say that nothing is installed");
  assert(row("Gemini CLI").textContent.includes("Cómo instalarlo"), "An agent that is not installed does not offer how to install it");
  let asked = sent("fleet/list").length;
  refreshButton().click();
  await until(() => sent("fleet/list").length > asked, "With nothing installed the detection cannot be run again");

  // --- an empty catalog ---------------------------------------------------------
  await remount([]);
  await until(() => root.querySelector(".empty h2")?.textContent === "El catálogo no trae ningún agente.", "An empty catalog is not said as one");
  assert(!grid(), "An empty catalog drew an empty tree");
  asked = sent("fleet/list").length;
  refreshButton().click();
  await until(() => sent("fleet/list").length > asked, "An empty catalog offers no way to look again");

  await unmount(view);
  document.getElementById("result").textContent = "FLEET-BROWSER-PASS";
} catch (error) {
  document.getElementById("result").textContent = "FAIL " + error.stack;
}
