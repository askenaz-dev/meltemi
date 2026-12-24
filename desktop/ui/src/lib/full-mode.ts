// SPDX-License-Identifier: Apache-2.0
// The mode that stops asking, in words (modo-sin-preguntas D7, D8).
//
// The daemon composes the account of a stretch; this only says it. Every
// surface that shows it — the desktop, the companion — says it through here,
// so the same stretch never reads two ways.

import type { Locale, MessageKey } from "./messages";

/** Until when the mode lasts. */
export type AutonomyUntil = "turn" | "session";

/** What the mode granted in one stretch, by kind, as the daemon counted it. */
export interface FullTally {
  governing: number;
  commands: number;
  network: number;
  outside: number;
  removals: number;
  other: number;
  governingFiles?: string[];
}

/** A change of autonomy, as the session's log records it. */
export interface AutonomyChange {
  from?: string;
  to?: string;
  until?: AutonomyUntil;
  declaredBy?: string;
  cause?: "person" | "turn_ended" | "session_ended" | "resumed";
  granted?: FullTally;
}

/** What `permission/rules` says of the mode in force. */
export interface Governing {
  mode?: string;
  /** Present exactly while the mode is in force. */
  until?: AutonomyUntil;
  /** The mode it goes back to; read only beside `until`. */
  returnsTo?: string;
}

type Say = (key: MessageKey, vars?: Record<string, string | number>) => string;

/** The kinds of an account, in the order a person reads them. */
const KINDS = ["commands", "network", "outside", "governing", "removals", "other"] as const;

/** How many requests the mode granted. */
export function granted(tally: FullTally): number {
  return KINDS.reduce((sum, kind) => sum + (tally[kind] || 0), 0);
}

/** A payload of the log as a change of autonomy; what is not there is absent. */
export function changeOf(payload: unknown): AutonomyChange {
  return payload && typeof payload === "object" ? (payload as AutonomyChange) : {};
}

/** Whether a change is the session entering the mode, or taking another reach. */
export function enters(change: AutonomyChange): boolean {
  return change.to === "full";
}

/** Whether a change is the session leaving the mode. */
export function leaves(change: AutonomyChange): boolean {
  return change.from === "full" && change.to !== "full";
}

/** The kinds that were used, each with its count: "9 comandos", "1 comando". */
function kindsOf(tally: FullTally, say: Say): string[] {
  return KINDS.filter((kind) => tally[kind] > 0).map((kind) =>
    say(`full.kind.${kind}.${tally[kind] === 1 ? "one" : "many"}` as MessageKey, { n: tally[kind] }),
  );
}

/** A list as the language joins it: "a, b y c". */
function listed(parts: string[], locale: Locale): string {
  return new Intl.ListFormat(locale, { style: "long", type: "conjunction" }).format(parts);
}

/**
 * The account of a stretch in one sentence: how many calls, and of what kind.
 * Only the kinds that were used are named.
 */
export function accountWords(tally: FullTally, say: Say, locale: Locale): string {
  const n = granted(tally);
  if (n === 0) return say("full.granted.none");
  return say(n === 1 ? "full.granted.one" : "full.granted.many", {
    n,
    kinds: listed(kindsOf(tally, say), locale),
  });
}

/** The mode's name with its reach: "Sin preguntas · este turno". */
export function reachWords(until: AutonomyUntil | undefined, say: Say): string {
  return until ? `${say("mode.full")} · ${say(`full.reach.${until}`)}` : say("mode.full");
}

/**
 * What a change of autonomy says in the conversation.
 *
 * `files` are the files that govern the agent, named one by one when the
 * session left the mode: they are what a person looks at after a stretch.
 */
export function changeWords(
  change: AutonomyChange,
  say: Say,
  locale: Locale,
): { text: string; files: string[]; left: boolean } {
  const named = (mode: string | undefined) => say(`mode.${mode ?? "none"}` as MessageKey);
  if (change.cause === "resumed") {
    return { text: say("full.resumed", { mode: named(change.to) }), files: [], left: false };
  }
  if (enters(change)) {
    return {
      text: say(`full.entered.${change.until ?? "session"}` as MessageKey),
      files: [],
      left: false,
    };
  }
  if (leaves(change)) {
    const why = say(`full.left.${change.cause ?? "person"}` as MessageKey, { mode: named(change.to) });
    const account = change.granted ? accountWords(change.granted, say, locale) : "";
    return {
      text: [why, account].filter(Boolean).join(" "),
      files: change.granted?.governingFiles ?? [],
      left: true,
    };
  }
  return { text: named(change.to), files: [], left: false };
}

/** How many written `deny` rules reach a session. */
export function deniesIn(rules: { rule: { effect: string } }[]): number {
  return rules.filter((one) => one.rule.effect === "deny").length;
}
