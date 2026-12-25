// SPDX-License-Identifier: Apache-2.0
// What a session has running besides its own turn (paneles-a-un-gesto D6): the
// workers a coordinator launched, the other participants of a work with several
// agents, and the messages that wait for the turn to end. Pure, so the
// desktop's tab, the count in the session's header and the companion's sheet
// say the same of the same session.

import type { MessageKey } from "./messages";

/** One task a coordinator delegated, as `lead/status` reports it. */
export interface LeadWorker {
  id: string;
  task: string;
  agent: string;
  status: string;
  sessionId?: string;
  worktree?: string;
  sha?: string;
  summary?: string;
  depth?: number;
  parentId?: string;
  specification?: { change: string; task: string };
}

/** A coordinator's own account of its team. */
export interface LeadStatus {
  enabled: boolean;
  running: boolean;
  stopping: boolean;
  workers: LeadWorker[];
  questions: string[];
  limits?: { depth: number; parallel: number; attempts: number };
}

/** One worktree the daemon manages, as `worktree/list` reports it. */
export interface Lane {
  path: string;
  branch?: string;
}

/**
 * What a worker is doing, said to a person. A worker stopped on a permission
 * is waiting on the person, whatever its coordinator calls it.
 */
export function workerState(worker: LeadWorker, waitsOnPerson: boolean): string {
  return waitsOnPerson ? "permission" : worker.status;
}

/** The glyph of each state of a worker. The word beside it is what names it. */
const GLYPH: Record<string, string> = {
  queued: "◌",
  preparing: "◌",
  running: "▸",
  permission: "●",
  stopping: "◼",
  completed: "✓",
  refused: "✕",
  interrupted: "▲",
  failed: "✕",
};

export function workerGlyph(state: string): string {
  return GLYPH[state] ?? "·";
}

const WORD: Record<string, MessageKey> = {
  queued: "lead.status.queued",
  preparing: "lead.status.preparing",
  running: "lead.status.running",
  permission: "lead.status.permission",
  stopping: "lead.status.stopping",
  completed: "lead.status.completed",
  refused: "lead.status.refused",
  interrupted: "lead.status.interrupted",
  failed: "lead.status.failed",
};

/** The word of a worker's state; null for one this version does not know,
    which is then shown as the daemon wrote it. */
export function workerWord(state: string): MessageKey | null {
  return WORD[state] ?? null;
}

/** Whether a worker is still at it: there is something to open, or to stop. */
export function workerRuns(worker: LeadWorker): boolean {
  return ["queued", "preparing", "running"].includes(worker.status);
}

/** Whether a worker can be told to stop: it runs, and in a session of its own. */
export function stoppable(worker: LeadWorker): boolean {
  return worker.status === "running" && typeof worker.sessionId === "string";
}

/** The workers as a tree read top to bottom: each after the one that launched it. */
export function workerTree(workers: readonly LeadWorker[]): LeadWorker[] {
  const known = new Set(workers.map((worker) => worker.id));
  const under = (parent?: string): LeadWorker[] =>
    workers
      .filter((worker) =>
        parent === undefined
          ? worker.parentId === undefined || !known.has(worker.parentId)
          : worker.parentId === parent,
      )
      .flatMap((worker) => [worker, ...under(worker.id)]);
  return under();
}

/** The branch a worker works on: the one of the worktree it was given. */
export function branchOf(worker: LeadWorker, lanes: readonly Lane[]): string | null {
  if (!worker.worktree) return null;
  const flat = (path: string) => path.replaceAll("\\", "/").replace(/\/+$/, "").toLowerCase();
  const at = flat(worker.worktree);
  return lanes.find((lane) => flat(lane.path) === at)?.branch ?? null;
}

/** What the session has running besides its turn, counted. */
export interface TaskCounts {
  /** Workers that have not finished. */
  workers: number;
  /** The other participants of the work that are alive. */
  participants: number;
  /** Messages waiting for the turn to end. */
  queued: number;
}

/** The count the session's header shows: everything running besides the turn. */
export function taskTotal(counts: TaskCounts): number {
  return counts.workers + counts.participants + counts.queued;
}

interface Folded {
  kind: string;
  pending?: boolean;
  text?: string;
}

/**
 * The messages that wait for the turn to end, in the order they will be sent:
 * what the conversation's fold still holds as written and not yet sent.
 */
export function queuedOf(conversation: readonly Folded[]): string[] {
  return conversation
    .filter((item) => item.kind === "human" && item.pending === true)
    .map((item) => item.text ?? "");
}
