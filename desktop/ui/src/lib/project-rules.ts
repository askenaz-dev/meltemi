// SPDX-License-Identifier: Apache-2.0
// The rules a repository brings, in words, and what a person can do with them
// (reglas-de-un-repositorio-ajeno, design "Pantallas"). The daemon says where
// each rule stands; this says it so that a person reads what it grants and
// never an identifier of the contract.

import type { MessageKey } from "./messages";
import type { PendingPermission, PermissionRule } from "./stores";

/** Where a rule of the project's file stands on this machine. */
export type RuleState = "waiting" | "accepted" | "restriction";

/** One rule of a project's file, as `permission/project-rules` lists it. */
export interface ProjectRuleRow {
  /** Its place in the file, from 1. */
  number: number;
  rule: PermissionRule;
  state: RuleState;
  /** An `allow` that names no command and no path. */
  broad?: boolean;
  /** It waits and nobody saw it yet. */
  new?: boolean;
  acceptedAt?: string;
}

/** What a project's rules file brings, and where each rule stands. */
export interface ProjectRules {
  projectRoot: string;
  file: string;
  exists: boolean;
  rules: ProjectRuleRow[];
  gone: { rule: PermissionRule; acceptedAt: string }[];
  /** What was shown, in its order: a change is made with it. */
  fingerprint: string;
  waiting: number;
  new: number;
  diagnostics?: string[];
}

/** What a person does with the rules that wait, or with an accepted one. */
export type RulesAction = "accept" | "leave" | "withdraw";

/** What a change did. */
export interface AcceptedRules {
  listing: ProjectRules;
  accepted: PermissionRule[];
  left: PermissionRule[];
  withdrawn: PermissionRule[];
  /** The live sessions of the project it reached. */
  sessions: number;
  /** The requests that waited and were resolved by it. */
  resolved: number;
}

/** The code the daemon refuses a change with when the file changed. */
export const RULES_CHANGED = 7000;

/** A rule in words: what comes before its command or path, the command or path,
    and what follows. */
export interface RuleWords {
  lead: MessageKey;
  /** The tool, for a kind this build does not know: shown as written. */
  tool?: string;
  /** What it names, shown as code. */
  code?: string;
  before?: MessageKey;
  after?: MessageKey;
  /** It names no command and no path. */
  broad: boolean;
}

/** The verbs a rule's tool has words for. */
const VERBS = new Set(["execute", "edit", "read", "delete", "move", "search", "fetch"]);

/**
 * A rule in the same words the button that makes it uses: "Allows running
 * `npm test` and nothing else", "Allows editing everything in `src/`". A rule
 * that names no command and no path says that it names none.
 */
export function ruleWords(rule: PermissionRule): RuleWords {
  const effect = rule.effect === "deny" ? "deny" : "allow";
  const broad = rule.commandPrefix === undefined && rule.pathPrefix === undefined;
  if (rule.commandPrefix !== undefined) {
    return {
      lead: `rules.${effect}.execute` as MessageKey,
      code: rule.commandPrefix,
      before: rule.exact ? undefined : "rules.object.prefix",
      after: rule.exact ? "rules.object.exact" : undefined,
      broad,
    };
  }
  const known = rule.tool !== undefined && VERBS.has(rule.tool);
  const lead = (
    rule.tool === undefined
      ? broad
        ? `rules.${effect}.everything`
        : `rules.${effect}.any`
      : known
        ? `rules.${effect}.${rule.tool}`
        : `rules.${effect}.tool`
  ) as MessageKey;
  const tool = known || rule.tool === undefined ? undefined : rule.tool;
  if (rule.pathPrefix !== undefined) {
    return { lead, tool, code: rule.pathPrefix, before: "rules.object.in", broad };
  }
  if (rule.tool === undefined) return { lead, broad };
  const after: MessageKey =
    rule.tool === "execute"
      ? "rules.object.anyCommand"
      : ["edit", "read", "delete", "move", "search"].includes(rule.tool)
        ? "rules.object.anyFile"
        : "rules.object.any";
  return { lead, tool, after, broad };
}

/** The same rule as one line of text, for a confirmation that names it. */
export function ruleSentence(
  rule: PermissionRule,
  translate: (key: MessageKey, vars?: Record<string, string | number>) => string,
): string {
  const words = ruleWords(rule);
  return [
    translate(words.lead, { tool: words.tool ?? "" }),
    words.before ? translate(words.before) : "",
    words.code !== undefined ? `«${words.code}»` : "",
    words.after ? translate(words.after) : "",
  ]
    .filter(Boolean)
    .join(" ");
}

/** The rules of a listing in one state, in the order of the file. */
export function rowsIn(listing: ProjectRules | null, state: RuleState): ProjectRuleRow[] {
  return listing?.rules.filter((row) => row.state === state) ?? [];
}

/** The rules that wait and name no command and no path: what "accept all"
    has to name before it does anything. */
export function broadWaiting(listing: ProjectRules | null): ProjectRuleRow[] {
  return rowsIn(listing, "waiting").filter((row) => row.broad);
}

/**
 * Whether a request waits because a rule of its project nobody accepted on this
 * machine would have granted it: the daemon's word, on the waiting entry.
 */
export function waitsOnARule(item: PendingPermission): boolean {
  return item.waitingRule !== undefined && item.waitingRule.effect === "allow";
}

/** Whether a refusal is the daemon saying the rules changed since they were read. */
export function rulesChanged(raw: unknown): boolean {
  const error = raw as { code?: number | null; kind?: string } | null;
  return error?.code === RULES_CHANGED || error?.kind === "project_rules_changed";
}

/**
 * The projects that bring rules nobody saw yet, for the notice: the first time
 * a project is seen with new rules, and each time their number grows. A
 * project left without accepting is not announced again until a rule is new.
 */
export function newlyWaiting(
  before: ReadonlyMap<string, number>,
  projects: readonly { root: string; exists: boolean; rulesNew?: number; rulesWaiting?: number }[],
): { root: string; waiting: number; fresh: number }[] {
  return projects
    .filter((project) => project.exists && (project.rulesNew ?? 0) > (before.get(project.root) ?? 0))
    .map((project) => ({
      root: project.root,
      waiting: project.rulesWaiting ?? 0,
      fresh: project.rulesNew ?? 0,
    }));
}
