// SPDX-License-Identifier: Apache-2.0
// What a person can answer to a permission request, in one order for every
// surface (permisos-sin-ruido D5, D9). The rules come made from the daemon:
// nothing here builds one, it only says which are on offer and what each means.

import type { PendingPermission, PermissionRule } from "./stores";

export type AgentOption = PendingPermission["options"][number];

/** One answer, in the order it is shown and numbered. */
export type Choice =
  /** An option of the agent's, as it offered it. */
  | { act: "option"; option: AgentOption }
  /** Allow it, and this much more until the session ends. */
  | { act: "session"; option: AgentOption; rule: PermissionRule }
  /** Open what else can be remembered, and where. */
  | { act: "always" };

/**
 * Whether the agent is asking a question rather than for permission: it offers
 * no way to refuse, so its options are the answers and they are shown as they
 * came. The same reading the daemon makes.
 */
export function isQuestion(item: PendingPermission): boolean {
  return !item.options.some((option) => option.kind?.startsWith("reject"));
}

/**
 * Whether the request is one of the agent's own tools, which only organises its
 * work (herramientas-internas-del-agente D4). The daemon's word, and held to
 * what that word means: one that named a command or a file, changed something
 * or was a question would not be told that it touches nothing.
 */
export function isInternal(item: PendingPermission): boolean {
  return (
    item.internal === true &&
    !isQuestion(item) &&
    item.command === undefined &&
    item.path === undefined &&
    !item.morePaths?.length &&
    !item.preview &&
    !item.governs
  );
}

const once = (item: PendingPermission) =>
  item.options.find((option) => option.kind === "allow_once");

/** What the agent itself would remember: Meltemi sees nothing of what follows. */
export function agentMemories(item: PendingPermission): AgentOption[] {
  return item.options.filter((option) => option.kind === "allow_always");
}

/**
 * The answers to a request: once, for the session, always…, no, and then
 * whatever else the agent offers. A question keeps the agent's own list.
 */
export function choices(item: PendingPermission): Choice[] {
  const asOffered = (option: AgentOption): Choice => ({ act: "option", option });
  if (isQuestion(item)) return item.options.map(asOffered);
  const allow = once(item);
  const reject = item.options.find((option) => option.kind === "reject_once");
  const rule = item.offers?.find((offer) => offer.scope === "session");
  const said: Choice[] = [];
  if (allow) said.push(asOffered(allow));
  if (allow && rule) said.push({ act: "session", option: allow, rule });
  const memories = agentMemories(item);
  if ((allow && item.offers?.length) || memories.length) said.push({ act: "always" });
  if (reject) said.push(asOffered(reject));
  for (const option of item.options) {
    if (option !== allow && option !== reject && !memories.includes(option)) {
      said.push(asOffered(option));
    }
  }
  return said;
}

/** What a rule covers, as the daemon matches it. */
export interface Reach {
  kind: "command" | "folder" | "file";
  /** The words or the path. */
  text: string;
  /** Whether it covers more than the request that brought it. */
  wider: boolean;
}

export function reachOf(rule: PermissionRule): Reach {
  if (rule.commandPrefix !== undefined) {
    return {
      kind: "command",
      text: rule.commandPrefix,
      wider: !rule.exact,
    };
  }
  const path = rule.pathPrefix ?? "";
  const folder = path.endsWith("/");
  return { kind: folder ? "folder" : "file", text: path, wider: folder };
}

/** What can be remembered, narrowest first, with the rule for each place. */
export interface Remembered {
  reach: Reach;
  session?: PermissionRule;
  project?: PermissionRule;
}

export function remembered(item: PendingPermission): Remembered[] {
  const all: Remembered[] = [];
  for (const rule of item.offers ?? []) {
    const reach = reachOf(rule);
    let same = all.find(
      ({ reach: one }) =>
        one.kind === reach.kind && one.text === reach.text && one.wider === reach.wider,
    );
    if (!same) all.push((same = { reach }));
    if (rule.scope === "session") same.session = rule;
    else if (rule.scope === "project") same.project = rule;
  }
  return all.sort((a, b) => Number(a.reach.wider) - Number(b.reach.wider));
}

/** The sentence a request is announced with. */
export type AskTitle =
  | "ask.create"
  | "ask.edit"
  | "ask.delete"
  | "ask.move"
  | "ask.read"
  | "ask.search"
  | "ask.execute"
  | "ask.fetch"
  | "ask.other"
  | "ask.internal";

export function askTitle(item: PendingPermission): AskTitle {
  if (isInternal(item)) return "ask.internal";
  if (item.command !== undefined) return "ask.execute";
  if (item.preview?.created) return "ask.create";
  switch (item.tool) {
    case "edit":
    case "delete":
    case "move":
    case "read":
    case "search":
    case "execute":
    case "fetch":
      return `ask.${item.tool}`;
    default:
      return "ask.other";
  }
}

/** How a line of a change reads. */
export function lineTone(line: string): "added" | "removed" | "file" | "same" {
  if (line.startsWith("+")) return "added";
  if (line.startsWith("-")) return "removed";
  return line.startsWith("@") ? "file" : "same";
}

/**
 * How long a request has to have been on screen before a key or a click decides
 * it. One that arrives under a hand already typing, or in place of the one just
 * answered, has not been read.
 */
export const READABLE_MS = 500;
