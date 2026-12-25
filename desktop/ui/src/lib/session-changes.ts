// SPDX-License-Identifier: Apache-2.0
// What a session changed, as the daemon answers it (`session/changes`,
// `session/diff`; paneles-a-un-gesto D3), and what the surfaces need to say it
// the same way: the sign and the word of each kind of change, what a line of
// the list says of its counts, when the list is out of date, and which
// stretches of a conversation it can be compared from. Pure, so the desktop's
// tab and the companion's sheet cannot come to read one answer differently.

import type { MessageKey } from "./messages";

export type ChangeKind = "added" | "modified" | "deleted" | "renamed" | "touched";
export type NoPoint = "not_a_git_repo" | "no_history" | "not_taken" | "gone" | "tree_gone";

export interface ChangedFile {
  /** Relative to the session's folder; only a `touched` file outside it is absolute. */
  path: string;
  kind: ChangeKind;
  oldPath?: string;
  /** Absent when the lines were not counted. */
  added?: number;
  removed?: number;
  binary?: boolean;
  secret?: boolean;
}

export interface ChangesPoint {
  kind: "checkpoint" | "lane_base";
  rev: string;
  gitRef?: string;
  takenAt?: string;
  /** The stretch of the conversation that took the checkpoint. */
  sessionId?: string;
}

export interface SessionChanges {
  sessionId: string;
  /** The folder that was compared: the one the session works in. */
  tree: string;
  point?: ChangesPoint;
  noPoint?: NoPoint;
  files: ChangedFile[];
  total: number;
  added: number;
  removed: number;
  truncated: boolean;
}

export interface SessionDiff {
  sessionId: string;
  path: string;
  diff: string;
  truncated: boolean;
  binary?: boolean;
  secret?: boolean;
  noPoint?: NoPoint;
}

type Say = (key: MessageKey, vars?: Record<string, string | number>) => string;

/**
 * Since when a comparison runs, in words: the time of a point taken today, the
 * date of an earlier one, and for a lane the revision it was cut from, which is
 * not a moment.
 */
export function sinceWords(point: ChangesPoint, say: Say, locale: string, now = new Date()): string {
  if (point.kind === "lane_base" || !point.takenAt) return say("panel.changes.sinceLane");
  const date = new Date(point.takenAt);
  if (Number.isNaN(date.getTime())) return say("panel.changes.sinceLane");
  return date.toDateString() === now.toDateString()
    ? say("panel.changes.sinceTime", {
        time: new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit" }).format(date),
      })
    : say("panel.changes.sinceDate", {
        date: new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }).format(date),
      });
}

/** The sign of each kind: the ones the terminal prints for the same answer. */
export const KIND_SIGN: Record<ChangeKind, string> = {
  added: "A",
  modified: "M",
  deleted: "D",
  renamed: "R",
  touched: "?",
};

const KIND_WORD: Record<ChangeKind, MessageKey> = {
  added: "panel.changes.kind.added",
  modified: "panel.changes.kind.modified",
  deleted: "panel.changes.kind.deleted",
  renamed: "panel.changes.kind.renamed",
  touched: "panel.changes.kind.touched",
};

/** The word of a kind. One the surface does not know is read as a change. */
export function kindWord(kind: string): MessageKey {
  return KIND_WORD[kind as ChangeKind] ?? "panel.changes.kind.modified";
}

export function kindSign(kind: string): string {
  return KIND_SIGN[kind as ChangeKind] ?? "M";
}

const WHY: Record<NoPoint, MessageKey> = {
  not_a_git_repo: "panel.changes.why.not_a_git_repo",
  no_history: "panel.changes.why.no_history",
  not_taken: "panel.changes.why.not_taken",
  gone: "panel.changes.why.gone",
  tree_gone: "panel.changes.why.tree_gone",
};

/** Why there is nothing to compare against, in the catalog's words. */
export function whyNoPoint(reason: string | undefined): MessageKey {
  return WHY[reason as NoPoint] ?? "panel.changes.why.not_taken";
}

/**
 * What a line of the list says after its path. What was not counted is never
 * shown as zero: a binary file says so, and so does one past the bound.
 */
export type Counts =
  | { kind: "lines"; added: number; removed: number }
  | { kind: "binary" }
  | { kind: "uncounted" }
  | { kind: "none" };

export function countsOf(file: ChangedFile): Counts {
  if (file.kind === "touched") return { kind: "none" };
  if (file.binary) return { kind: "binary" };
  if (typeof file.added === "number" && typeof file.removed === "number") {
    return { kind: "lines", added: file.added, removed: file.removed };
  }
  return { kind: "uncounted" };
}

/** Whether a file of the list can be handed to a program by its path. */
export function reachable(file: ChangedFile): boolean {
  // A deleted file is not there, and a touched one outside the folder is not
  // the folder's to open.
  return file.kind !== "deleted" && !/^([a-zA-Z]:)?[\\/]/.test(file.path);
}

/**
 * What the pane of a file shows: its diff, or the sentence that says why there
 * is none. Decided here so that every surface says the same of the same answer.
 */
export type DiffState = "diff" | "binary" | "secret" | "no-point" | "same";

export function diffState(answer: SessionDiff): DiffState {
  if (answer.secret) return "secret";
  if (answer.binary) return "binary";
  if (answer.noPoint) return "no-point";
  return answer.diff.trim() === "" ? "same" : "diff";
}

/**
 * A file's diff as a person reads it: without the line that names its two
 * blobs, which says nothing to a reader. What says that a file is new, gone or
 * moved stays.
 */
export function readableDiff(diff: string): string {
  const lines = diff.split("\n");
  const firstHunk = lines.findIndex((line) => line.startsWith("@@"));
  const head = firstHunk === -1 ? lines.length : firstHunk;
  return lines.filter((line, at) => at >= head || !line.startsWith("index ")).join("\n");
}

export interface LoggedEvent {
  type: string;
  ts?: string;
  payload: unknown;
}

const record = (value: unknown): Record<string, unknown> =>
  value && typeof value === "object" ? (value as Record<string, unknown>) : {};

/** The kinds of tool that change files, in the protocol's own words. */
const WRITES = new Set(["edit", "delete", "move"]);

/**
 * How many times a tool that edits, deletes or moves has ended in this log.
 * The list of changes is out of date whenever this grows, and never polls the
 * disk (design D3). An update says how a call ended and often not what kind it
 * was, so the kind is remembered from the call that opened it.
 */
export function editsEnded(events: readonly LoggedEvent[]): number {
  const kinds = new Map<string, string>();
  let ended = 0;
  for (const event of events) {
    if (event.type !== "agent_update") continue;
    const update = record(record(event.payload).update);
    const said = update.sessionUpdate;
    if (said !== "tool_call" && said !== "tool_call_update") continue;
    const id = typeof update.toolCallId === "string" ? update.toolCallId : "";
    if (typeof update.kind === "string") kinds.set(id, update.kind);
    const kind = kinds.get(id);
    if (!kind || !WRITES.has(kind)) continue;
    if (update.status === "completed" || update.status === "failed") ended += 1;
  }
  return ended;
}

/** A stretch of a conversation that took a restore point of its own. */
export interface Stretch {
  sessionId: string;
  takenAt: string;
}

/** The most stretches a conversation is walked back through. */
export const MOST_STRETCHES = 12;

/**
 * The stretches of a conversation that can be compared from, the latest first:
 * this session and each one it continues, when its log says it took a restore
 * point. `head` reads the beginning of a session's log, which is where a
 * session says what it continues and where its point is recorded, before its
 * first turn. A stretch that cannot be read ends the walk: what is not known is
 * not offered.
 */
export async function stretchesOf(
  sessionId: string,
  head: (sessionId: string) => Promise<readonly LoggedEvent[]>,
): Promise<Stretch[]> {
  const found: Stretch[] = [];
  const seen = new Set<string>();
  let at: string | null = sessionId;
  while (at && !seen.has(at) && seen.size < MOST_STRETCHES) {
    seen.add(at);
    let events: readonly LoggedEvent[];
    try {
      events = await head(at);
    } catch {
      break;
    }
    let earlier: string | null = null;
    let takenAt: string | null = null;
    for (const event of events) {
      const payload = record(event.payload);
      if (event.type === "session_started" && typeof payload.resumedFrom === "string") {
        earlier = payload.resumedFrom;
      }
      if (event.type === "checkpoint_created" && takenAt === null) takenAt = event.ts ?? "";
    }
    if (takenAt !== null) found.push({ sessionId: at, takenAt });
    at = earlier;
  }
  return found;
}

/**
 * A path, added to what is being written: after what is there, apart from it by
 * a space, and never sent. A path with a space in it goes between quotes, so
 * that it still reads as one.
 */
export function mentioned(draft: string, path: string): string {
  const said = /\s/.test(path) ? `"${path}"` : path;
  const before = draft === "" || /\s$/.test(draft) ? draft : `${draft} `;
  return `${before}${said} `;
}
