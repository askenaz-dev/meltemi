// SPDX-License-Identifier: Apache-2.0
// From the flat fleet listing to a tree that can be read (flota-en-arbol design
// D1, D3, D6): each installed agent with its configurations under it, then the
// agents that are not installed, then the configurations whose agent the
// catalog does not know. A pure view of what `fleet/list` already returns —
// nothing is asked of the daemon and nothing is stored.

import type { Translate } from "./i18n";
import type { FleetAgent } from "./stores";

/**
 * The level's state in words — `integration-levels` asks for the
 * declared/verified distinction "con etiqueta textual" — and, when the run
 * recorded it, the agent version the level was measured against
 * (codex-al-dia design D11).
 */
export function levelState(agent: FleetAgent, t: Translate): string {
  if (agent.verifiedLevel === undefined) return t("fleet.level.declared");
  return agent.verifiedVersion
    ? t("fleet.level.verifiedWith", { version: agent.verifiedVersion })
    : t("fleet.level.verified");
}

/**
 * Which file declares a configuration. `other` is an origin a newer daemon
 * names and this build does not know: somebody else's, whatever it is.
 */
export type ConfigOrigin = "managed" | "user" | "project" | "other";

/**
 * A configuration: what a session runs an agent with.
 *
 * The first one of every installed agent is the default — the folder its CLI
 * uses when it is told no other. It is not a record of the daemon's: it is
 * drawn from the agent's own row, and its identifier is the agent's (D3).
 */
export interface ConfigNode {
  kind: "config";
  key: string;
  /** What a session names to run with it: the profile's identifier, or the agent's. */
  id: string;
  /** The name to show. `null` on the default, which the surface names in its language. */
  name: string | null;
  isDefault: boolean;
  /** The agent it belongs to; `null` when the catalog does not know it. */
  owner: FleetAgent | null;
  /**
   * Whose it is, as text: the agent's display name, or — for one whose agent is
   * not in the catalog — the identifier it declares.
   */
  ownerName: string;
  /** The profile's own row; `null` on the default. */
  profile: FleetAgent | null;
  /**
   * Where it was declared. `null` on the default, and on a row from a daemon
   * that does not say.
   */
  origin: ConfigOrigin | null;
}

/** The row that ends an agent with nothing but its default: what another is for. */
export interface InviteNode {
  kind: "invite";
  key: string;
  owner: FleetAgent;
}

export interface AgentNode {
  kind: "agent";
  key: string;
  agent: FleetAgent;
  /** Whether its CLI is on this machine (D6). */
  installed: boolean;
  /** How many configurations it has, the default one included. */
  configurations: number;
  children: (ConfigNode | InviteNode)[];
}

export type GroupId = "notInstalled" | "orphans";

export interface GroupNode {
  kind: "group";
  key: string;
  group: GroupId;
  /** How many rows it gathers. */
  count: number;
  children: (AgentNode | ConfigNode)[];
}

export type FleetNode = AgentNode | GroupNode | ConfigNode | InviteNode;

export interface FleetTree {
  roots: (AgentNode | GroupNode)[];
  /** How many agents have their CLI on this machine. */
  installed: number;
  /** How many configurations the tree shows, the default ones included. */
  configurations: number;
  /** How many catalog agents there are at all. */
  agents: number;
}

/**
 * Whether the agent's CLI is on this machine (D6). `not_detected` and
 * `cli_missing` are the two states of an agent that is not there; an adapter
 * that is missing or a script that cannot be launched are things the person
 * has and can fix, so those stay in sight. A row without a state — a daemon
 * that predates it — goes by whether its binary was found.
 */
export function isInstalled(agent: FleetAgent): boolean {
  if (agent.installState === undefined) return agent.detected;
  return agent.installState !== "not_detected" && agent.installState !== "cli_missing";
}

/** Whether a session can be started with the agent right now. */
export function isReady(agent: FleetAgent): boolean {
  return agent.installState ? agent.installState === "ready" : agent.detected;
}

/** The origin a profile row declares; `null` when its daemon does not say. */
export function originOf(profile: FleetAgent): ConfigOrigin | null {
  switch (profile.origin) {
    case undefined:
      return null;
    case "managed":
    case "user":
    case "project":
      return profile.origin;
    default:
      return "other";
  }
}

/**
 * Whether a surface may rename and remove the configuration. Only what Meltemi
 * created (D8). A daemon that does not say where a profile comes from is asked
 * anyway: it refuses what is not its own, with the file to change it in.
 */
export function isManageable(node: ConfigNode): boolean {
  if (node.isDefault || node.profile === null) return false;
  return node.origin === null || node.origin === "managed";
}

/**
 * The name a configuration is shown by, from its identifier: what the catalog
 * calls it today, and the identifier itself when the catalog no longer has
 * it. For the views that are given an identifier and nothing else — the usage
 * and the race.
 */
export function configNameOf(id: string, fleet: readonly FleetAgent[]): string {
  return fleet.find((agent) => agent.source === "profile" && agent.id === id)?.displayName ?? id;
}

function isProfile(agent: FleetAgent): boolean {
  return agent.source === "profile";
}

function byName(a: FleetAgent, b: FleetAgent): number {
  return a.displayName.localeCompare(b.displayName) || a.id.localeCompare(b.id);
}

function configOf(profile: FleetAgent, owner: FleetAgent | null): ConfigNode {
  return {
    kind: "config",
    key: `config:${profile.id}`,
    id: profile.id,
    name: profile.displayName,
    isDefault: false,
    owner,
    // The identifier it declares, so the row still says what it was aiming at.
    ownerName: owner?.displayName ?? profile.underlyingAgent ?? "",
    profile,
    origin: originOf(profile),
  };
}

function defaultOf(agent: FleetAgent): ConfigNode {
  return {
    kind: "config",
    key: `default:${agent.id}`,
    id: agent.id,
    name: null,
    isDefault: true,
    owner: agent,
    ownerName: agent.displayName,
    profile: null,
    origin: null,
  };
}

/** The group of agents without their CLI, which has two births (see `foldKey`). */
const NOT_INSTALLED = "group:not-installed";

/**
 * Agents keep the order they arrive in — the catalog already decided it, and
 * reordering here would be a second opinion. Under each, the default goes
 * first and the rest by name, the only stable thing the person controls.
 *
 * Nothing is dropped. A configuration whose agent is not in the catalog lands
 * in a final group with the identifier it declares, and an agent without its
 * CLI that has configurations stays in sight with them instead of going to the
 * folded group: hiding it would hide what the person wrote.
 */
export function buildFleetTree(fleet: FleetAgent[]): FleetTree {
  const catalog = fleet.filter((agent) => !isProfile(agent));
  const known = new Map(catalog.map((agent) => [agent.id, agent]));

  const byAgent = new Map<string, FleetAgent[]>();
  const orphans: FleetAgent[] = [];
  for (const profile of fleet.filter(isProfile)) {
    const under = profile.underlyingAgent;
    if (under !== undefined && known.has(under)) {
      const list = byAgent.get(under) ?? [];
      list.push(profile);
      byAgent.set(under, list);
    } else {
      orphans.push(profile);
    }
  }

  const roots: (AgentNode | GroupNode)[] = [];
  const absent: AgentNode[] = [];
  let installed = 0;
  let configurations = 0;
  for (const agent of catalog) {
    const here = isInstalled(agent);
    const own = (byAgent.get(agent.id) ?? []).sort(byName).map((p) => configOf(p, agent));
    const children: (ConfigNode | InviteNode)[] = here ? [defaultOf(agent), ...own] : own;
    const count = children.length;
    if (here && own.length === 0) {
      children.push({ kind: "invite", key: `invite:${agent.id}`, owner: agent });
    }
    const node: AgentNode = {
      kind: "agent",
      key: `agent:${agent.id}`,
      agent,
      installed: here,
      configurations: count,
      children,
    };
    if (here) installed += 1;
    if (here || own.length > 0) {
      roots.push(node);
      configurations += count;
    } else {
      absent.push(node);
    }
  }

  if (absent.length > 0) {
    roots.push({
      kind: "group",
      key: NOT_INSTALLED,
      group: "notInstalled",
      count: absent.length,
      children: absent,
    });
  }
  if (orphans.length > 0) {
    const children = orphans.sort(byName).map((profile) => configOf(profile, null));
    configurations += children.length;
    roots.push({
      kind: "group",
      key: "group:orphans",
      group: "orphans",
      count: children.length,
      children,
    });
  }
  return { roots, installed, configurations, agents: catalog.length };
}

/**
 * The key a node's folding is remembered under.
 *
 * The group of agents that are not installed has two: one for when something
 * is installed, where it is born folded, and one for when nothing is, where it
 * is born open so the screen is not mute (D6). What the person folds in one
 * situation says nothing about the other.
 */
export function foldKey(tree: FleetTree, node: AgentNode | GroupNode): string {
  if (node.kind === "group" && node.group === "notInstalled" && tree.installed === 0) {
    return `${NOT_INSTALLED}:alone`;
  }
  return node.key;
}

/** How a node is born: an agent in sight open, a group folded unless it is all there is. */
export function bornExpanded(tree: FleetTree, node: AgentNode | GroupNode): boolean {
  if (node.kind === "agent") return true;
  if (node.group === "notInstalled") return tree.installed === 0;
  return false;
}

/** Whether a node is open: what the person chose, or how it is born. */
export function isExpanded(
  tree: FleetTree,
  node: AgentNode | GroupNode,
  folds: Readonly<Record<string, boolean>>,
): boolean {
  return folds[foldKey(tree, node)] ?? bornExpanded(tree, node);
}

/** One row of the grid, with what a screen reader is told about its place. */
export interface FleetRow {
  key: string;
  node: FleetNode;
  /** 1 for an agent or a group; 2 for what hangs from one. */
  level: 1 | 2;
  /** Its position among its sisters, from 1. */
  position: number;
  /** How many sisters it has, itself included. */
  setSize: number;
  /** The key of the row it hangs from; `null` at the first level. */
  parent: string | null;
  /** Whether it has rows under it. */
  expandable: boolean;
  expanded: boolean;
}

/**
 * Every row of the tree in reading order, each with whether its own children
 * are open. The rows of a folded node are in the list too: which ones are
 * visible is the walk's question (`treegrid.ts`), asked once and in one place.
 */
export function fleetRows(
  tree: FleetTree,
  folds: Readonly<Record<string, boolean>>,
): FleetRow[] {
  const rows: FleetRow[] = [];
  tree.roots.forEach((root, index) => {
    const expandable = root.children.length > 0;
    rows.push({
      key: root.key,
      node: root,
      level: 1,
      position: index + 1,
      setSize: tree.roots.length,
      parent: null,
      expandable,
      expanded: expandable && isExpanded(tree, root, folds),
    });
    root.children.forEach((child, at) => {
      rows.push({
        key: child.key,
        node: child,
        level: 2,
        position: at + 1,
        setSize: root.children.length,
        parent: root.key,
        expandable: false,
        expanded: false,
      });
    });
  });
  return rows;
}
