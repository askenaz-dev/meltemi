// SPDX-License-Identifier: Apache-2.0
// The things that break silently when a listing becomes a tree: the order, the
// row that belongs nowhere, the group that hides what should be seen, and what
// a screen reader is told about a row's place. Executed rather than reviewed.

import assert from "node:assert/strict";
import test from "node:test";

import {
  bornExpanded,
  buildFleetTree,
  configNameOf,
  fleetRows,
  foldKey,
  isExpanded,
  isManageable,
  levelState,
  type ConfigNode,
  type FleetNode,
  type FleetTree,
} from "../src/lib/fleet-tree.ts";

type Agent = Parameters<typeof buildFleetTree>[0][number];

function agent(id: string, displayName: string, more: Partial<Agent> = {}): Agent {
  return {
    id,
    displayName,
    source: "registry",
    integrationLevel: 1,
    mcpSupport: false,
    detected: true,
    installState: "ready",
    configured: false,
    ...more,
  } as Agent;
}

/** An agent whose CLI is not on this machine. */
function absent(id: string, displayName: string, state = "not_detected"): Agent {
  return agent(id, displayName, { detected: false, installState: state as Agent["installState"] });
}

function config(id: string, under?: string, more: Partial<Agent> = {}): Agent {
  return {
    id,
    displayName: id,
    source: "profile",
    integrationLevel: 1,
    mcpSupport: false,
    detected: true,
    configured: false,
    underlyingAgent: under,
    origin: "managed",
    ...more,
  } as Agent;
}

function label(node: FleetNode): string {
  switch (node.kind) {
    case "agent":
      return `${node.agent.displayName} (${node.configurations})`;
    case "group":
      return `[${node.group}: ${node.count}]`;
    case "invite":
      return "(añade otra)";
    case "config":
      return node.isDefault ? "Predeterminada" : (node.name ?? "");
  }
}

/** The whole tree as indented text, every node open. */
const shape = (tree: FleetTree) =>
  tree.roots.flatMap((root) => [label(root), ...root.children.map((child) => `  ${label(child)}`)]);

const eightAbsent = [
  "gemini-cli",
  "copilot-cli",
  "cursor-cli",
  "opencode",
  "aider",
  "kiro-cli",
  "goose",
  "amp",
].map((id) => absent(id, id));

// Scenario: Varias configuraciones del mismo agente se leen juntas
// Scenario: La predeterminada va primero y no se quita
test("each installed agent is followed by its default and then its own, by name, counted", () => {
  const tree = buildFleetTree([
    agent("claude-code", "Claude Code"),
    agent("codex-cli", "Codex CLI"),
    config("trabajo", "claude-code", { displayName: "Trabajo" }),
    config("personal", "codex-cli", { displayName: "Personal" }),
    config("equipo-b", "claude-code", { displayName: "equipo-b", origin: "user" }),
    config("cliente", "codex-cli", { displayName: "Cliente" }),
  ]);

  assert.deepEqual(shape(tree), [
    "Claude Code (3)",
    "  Predeterminada",
    "  equipo-b",
    "  Trabajo",
    "Codex CLI (3)",
    "  Predeterminada",
    "  Cliente",
    "  Personal",
  ]);
  // The count is on the agent, so it reads without counting rows; the header
  // adds them up.
  assert.equal(tree.installed, 2);
  assert.equal(tree.configurations, 6);

  // The default is the agent itself under another light: a session names the
  // agent's identifier, and nothing about it can be renamed or removed.
  const first = tree.roots[0].children[0] as ConfigNode;
  assert.equal(first.isDefault, true);
  assert.equal(first.id, "claude-code");
  assert.equal(first.profile, null);
  assert.equal(isManageable(first), false);

  // Every configuration says whose it is, by display name.
  for (const root of tree.roots) {
    for (const child of root.children) {
      assert.equal(child.kind, "config");
      assert.equal((child as ConfigNode).ownerName, root.kind === "agent" ? root.agent.displayName : "");
    }
  }
});

// Scenario: La invitación es una fila con su acción
test("an agent with nothing but its default ends with the invitation, which is not one more", () => {
  const tree = buildFleetTree([agent("claude-code", "Claude Code")]);
  assert.deepEqual(shape(tree), ["Claude Code (1)", "  Predeterminada", "  (añade otra)"]);
  assert.equal(tree.configurations, 1);

  // With a configuration of its own, there is nothing to invite to.
  const full = buildFleetTree([agent("claude-code", "Claude Code"), config("trabajo", "claude-code")]);
  assert.deepEqual(shape(full), ["Claude Code (2)", "  Predeterminada", "  trabajo"]);
});

test("agents keep the order the catalog gave them", () => {
  const tree = buildFleetTree([agent("zeta", "Zeta"), agent("alfa", "Alfa"), agent("mu", "Mu")]);
  // Not sorted: the catalog already decided, and a second opinion here would
  // silently disagree with every other surface.
  assert.deepEqual(
    tree.roots.map((root) => (root.kind === "agent" ? root.agent.id : root.group)),
    ["zeta", "alfa", "mu"],
  );
});

// Scenario: Ocho sin instalar ocupan una fila
test("the agents that are not installed are gathered in one group at the end, counted", () => {
  const tree = buildFleetTree([
    eightAbsent[0],
    agent("claude-code", "Claude Code"),
    ...eightAbsent.slice(1, 5),
    agent("codex-cli", "Codex CLI"),
    ...eightAbsent.slice(5),
  ]);

  assert.deepEqual(
    tree.roots.map(label),
    ["Claude Code (1)", "Codex CLI (1)", "[notInstalled: 8]"],
  );
  const group = tree.roots[2];
  assert.equal(group.kind, "group");
  // Inside, the catalog's order still.
  assert.deepEqual(
    group.children.map((child) => (child.kind === "agent" ? child.agent.id : "")),
    eightAbsent.map((a) => a.id),
  );
  // An agent that is not there has no default folder and nothing to invite to.
  for (const child of group.children) {
    assert.equal(child.kind, "agent");
    if (child.kind === "agent") assert.deepEqual(child.children, []);
  }
  assert.equal(tree.installed, 2);
  // Born folded: two installed agents and one row is all there is to read.
  assert.equal(bornExpanded(tree, group), false);
  assert.equal(isExpanded(tree, group, {}), false);
});

// Scenario: Al que le falta el adaptador no se le esconde
test("an agent the person has and can fix stays in sight, and one missing its CLI does not", () => {
  const tree = buildFleetTree([
    agent("claude-code", "Claude Code"),
    agent("codex-cli", "Codex CLI", { detected: false, installState: "adapter_missing" }),
    agent("gemini-cli", "Gemini CLI", { detected: true, installState: "not_launchable" }),
    absent("copilot-cli", "Copilot CLI", "cli_missing"),
    absent("aider", "Aider"),
  ]);
  assert.deepEqual(tree.roots.map(label), [
    "Claude Code (1)",
    "Codex CLI (1)",
    "Gemini CLI (1)",
    "[notInstalled: 2]",
  ]);
  assert.equal(tree.installed, 3);
});

// Scenario: Sin ninguno instalado el grupo se ve abierto
test("with nothing installed the group is born open, and remembered apart", () => {
  const tree = buildFleetTree(eightAbsent);
  assert.deepEqual(tree.roots.map(label), ["[notInstalled: 8]"]);
  assert.equal(tree.installed, 0);
  const group = tree.roots[0];
  assert.equal(bornExpanded(tree, group), true);
  assert.equal(isExpanded(tree, group, {}), true);

  // Folding it while something was installed says nothing about now.
  assert.equal(isExpanded(tree, group, { "group:not-installed": false }), true);
  assert.equal(foldKey(tree, group), "group:not-installed:alone");
  // And what the person folds now is kept.
  assert.equal(isExpanded(tree, group, { "group:not-installed:alone": false }), false);

  const some = buildFleetTree([agent("claude-code", "Claude Code"), ...eightAbsent]);
  assert.equal(foldKey(some, some.roots[1]), "group:not-installed");
});

// Scenario: La configuración sin agente conocido no desaparece
test("a configuration whose agent is not in the catalog is listed in a group of its own", () => {
  const tree = buildFleetTree([
    agent("claude-code", "Claude Code"),
    config("trabajo", "claude-code"),
    config("fantasma", "un-agente-que-ya-no-existe"),
    config("sin-agente", undefined),
  ]);
  assert.deepEqual(shape(tree), [
    "Claude Code (2)",
    "  Predeterminada",
    "  trabajo",
    "[orphans: 2]",
    "  fantasma",
    "  sin-agente",
  ]);
  const orphans = tree.roots[1].children as ConfigNode[];
  // It still says what it was aiming at, so the row is a diagnosis and not a
  // mystery. One that declares nothing says nothing rather than inventing.
  assert.equal(orphans[0].ownerName, "un-agente-que-ya-no-existe");
  assert.equal(orphans[0].owner, null);
  assert.equal(orphans[1].ownerName, "");
  // And it is never counted against an agent that does not own it.
  assert.equal((tree.roots[0] as { configurations: number }).configurations, 2);
  assert.equal(tree.configurations, 4);
  assert.equal(bornExpanded(tree, tree.roots[1]), false);
});

test("an agent without its CLI that has configurations stays in sight with them", () => {
  const tree = buildFleetTree([
    agent("claude-code", "Claude Code"),
    absent("codex-cli", "Codex CLI"),
    absent("aider", "Aider"),
    config("cliente", "codex-cli"),
  ]);
  // Going to the folded group would hide what the person wrote. It has no
  // default folder, because there is no CLI to have one, and no invitation.
  assert.deepEqual(shape(tree), [
    "Claude Code (1)",
    "  Predeterminada",
    "  (añade otra)",
    "Codex CLI (1)",
    "  cliente",
    "[notInstalled: 1]",
    "  Aider (0)",
  ]);
  assert.equal(tree.installed, 1);
});

// Scenario: Lo plegado se recuerda
test("what the person folded is what is shown, and nothing else changes", () => {
  const tree = buildFleetTree([
    agent("claude-code", "Claude Code"),
    agent("codex-cli", "Codex CLI"),
    absent("aider", "Aider"),
  ]);
  const [claude, codex, group] = tree.roots;
  assert.equal(isExpanded(tree, claude, {}), true, "an installed agent is born open");
  const folds = { "agent:claude-code": false, "group:not-installed": true };
  assert.equal(isExpanded(tree, claude, folds), false);
  assert.equal(isExpanded(tree, codex, folds), true);
  assert.equal(isExpanded(tree, group, folds), true);
});

// Scenario: El nivel se anuncia
test("every row carries its level, its place among its sisters and whether it is open", () => {
  const tree = buildFleetTree([
    agent("claude-code", "Claude Code"),
    config("trabajo", "claude-code"),
    config("personal", "claude-code"),
    absent("aider", "Aider"),
  ]);
  const rows = fleetRows(tree, {});
  const told = rows.map(
    (row) =>
      `${row.key} L${row.level} ${row.position}/${row.setSize}` +
      (row.expandable ? (row.expanded ? " open" : " folded") : ""),
  );
  assert.deepEqual(told, [
    "agent:claude-code L1 1/2 open",
    "default:claude-code L2 1/3",
    "config:personal L2 2/3",
    "config:trabajo L2 3/3",
    "group:not-installed L1 2/2 folded",
    "agent:aider L2 1/1",
  ]);
  // A child names the row it hangs from; the first level hangs from nothing.
  assert.equal(rows[1].parent, "agent:claude-code");
  assert.equal(rows[5].parent, "group:not-installed");
  assert.equal(rows[0].parent, null);
});

// Scenario: Una escrita a mano señala su archivo
test("only what Meltemi created is renamed and removed from a surface", () => {
  const tree = buildFleetTree([
    agent("claude-code", "Claude Code"),
    config("a-managed", "claude-code", { origin: "managed" }),
    config("b-user", "claude-code", { origin: "user" }),
    config("c-project", "claude-code", { origin: "project" }),
    // A daemon that predates the field: asked anyway, and it refuses what is
    // not its own.
    config("d-older", "claude-code", { origin: undefined }),
    // A daemon that names an origin this build does not know: not ours.
    config("e-newer", "claude-code", { origin: "team_vault" }),
  ]);
  const configs = tree.roots[0].children.filter((c): c is ConfigNode => c.kind === "config");
  assert.deepEqual(
    configs.map((c) => `${c.isDefault ? "default" : c.id}:${c.origin ?? "-"}:${isManageable(c)}`),
    [
      "default:-:false",
      "a-managed:managed:true",
      "b-user:user:false",
      "c-project:project:false",
      "d-older:-:true",
      "e-newer:other:false",
    ],
  );
});

test("an empty catalog builds an empty tree rather than throwing", () => {
  const tree = buildFleetTree([]);
  assert.deepEqual(tree, { roots: [], installed: 0, configurations: 0, agents: 0 });
  assert.deepEqual(fleetRows(tree, {}), []);
});

test("a daemon that reports no install state goes by whether the binary was found", () => {
  const tree = buildFleetTree([
    agent("a", "A", { installState: undefined, detected: true }),
    agent("b", "B", { installState: undefined, detected: false }),
  ]);
  assert.deepEqual(tree.roots.map(label), ["A (1)", "[notInstalled: 1]"]);
});

// Scenario: El catálogo nombra la versión medida
test("a verified level says which version it was measured against", () => {
  const said = (key: string, vars?: Record<string, string | number>) =>
    vars ? `${key}:${JSON.stringify(vars)}` : key;
  const t = said as Parameters<typeof levelState>[1];

  const declared = agent("codex-cli", "Codex CLI");
  assert.equal(levelState(declared, t), "fleet.level.declared");

  const verified = { ...declared, verifiedLevel: 2 };
  assert.equal(levelState(verified, t), "fleet.level.verified");

  const measured = { ...verified, verifiedVersion: "0.156.1" };
  assert.equal(levelState(measured, t), 'fleet.level.verifiedWith:{"version":"0.156.1"}');
});

// Scenario: El compositor ofrece las configuraciones por su nombre
test("a configuration is named from the catalog by its identifier, and by its identifier when it is gone", () => {
  const fleet = [
    agent("claude-code", "Claude Code"),
    config("trabajo", "claude-code", { displayName: "Cuenta del trabajo" }),
    config("equipo-b", "claude-code"),
  ];
  assert.equal(configNameOf("trabajo", fleet), "Cuenta del trabajo");
  assert.equal(configNameOf("equipo-b", fleet), "equipo-b");
  // Unlinked since: the identifier is what is left to show.
  assert.equal(configNameOf("antigua", fleet), "antigua");
  // An agent's identifier is not a configuration's name.
  assert.equal(configNameOf("claude-code", fleet), "claude-code");
  assert.equal(configNameOf("trabajo", []), "trabajo");
});
