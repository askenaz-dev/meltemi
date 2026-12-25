// SPDX-License-Identifier: Apache-2.0
// Why a conversation is paused and what writing into it will do
// (conversacion-que-continua D3, D5). The daemon says both: the reason of a
// pause and its continuation come from `conversation/list`, and a stretch that
// ended inside the thread is read from its own `session_ended` the way the
// daemon reads it. No surface decides a continuation of its own.

import type { FailurePhase } from "./failure-words.ts";

export type PauseReason =
  | "idle_timeout"
  | "no_client"
  | "idle_cap"
  | "user"
  | "daemon_stopped"
  | "daemon_crashed"
  | "turn_done"
  | "start_failed"
  | "turn_failed"
  | "process_exited";

export type Continuation = "resume" | "retry" | "handoff" | "none";

export type Continuity = "resumed" | "retried" | "handed_off";

const REASONS = new Set<PauseReason>([
  "idle_timeout",
  "no_client",
  "idle_cap",
  "user",
  "daemon_stopped",
  "daemon_crashed",
  "turn_done",
  "start_failed",
  "turn_failed",
  "process_exited",
]);

/** A pause reason the contract names, or `null` for one this surface does not know. */
export function pauseReasonOf(value: unknown): PauseReason | null {
  return typeof value === "string" && REASONS.has(value as PauseReason)
    ? (value as PauseReason)
    : null;
}

/**
 * The pause a stretch's ending leaves, read as the daemon reads it
 * (`conversation.rs`, `reason_of`): `completed` and the one turn of a caller
 * that was not staying are a turn that was done; a refused lever is a start
 * that failed; an error is placed by its phase, and without one by whether a
 * prompt had gone out.
 */
export function pauseOfEnding(
  reason: string | null,
  phase: FailurePhase | null,
  prompts: number,
): PauseReason {
  switch (reason) {
    case "idle_timeout":
    case "no_client":
    case "idle_cap":
    case "user":
    case "daemon_stopped":
      return reason;
    case "lever_refused":
      return "start_failed";
    case "error":
      if (phase === "launch" || phase === "handshake" || phase === "open") return "start_failed";
      if (phase === "turn") return "turn_failed";
      if (phase === "exit") return "process_exited";
      return prompts === 0 ? "start_failed" : "turn_failed";
    default:
      return "turn_done";
  }
}

/** Whether a pause is a failure, as `pause.failed` says for the reasons alone. */
export function failedReason(reason: PauseReason): boolean {
  return reason === "start_failed" || reason === "turn_failed" || reason === "process_exited";
}

/**
 * The key of a reason in words. A crash that took a turn with it says so: what
 * was lost is the turn, and that is still said (P1).
 */
export function reasonKey(reason: PauseReason, lostTurn = false, idleMinutes: number | null = null): string {
  if (reason === "daemon_crashed" && lostTurn) return "pause.reason.daemon_crashed_turn";
  if (reason === "idle_timeout" && idleMinutes !== null && idleMinutes > 0) {
    return "pause.reason.idle_minutes";
  }
  return `pause.reason.${reason}`;
}

/** The continuity a stretch's `session_started` names; a legacy resume is a resumption. */
export function continuityOf(payload: Record<string, unknown>): Continuity | null {
  const said = payload.continuity;
  if (said === "resumed" || said === "retried" || said === "handed_off") return said;
  return typeof payload.resumedFrom === "string" ? "resumed" : null;
}

/** A continuation the contract names, else `null`. */
export function continuationOf(value: unknown): Continuation | null {
  return value === "resume" || value === "retry" || value === "handoff" || value === "none"
    ? value
    : null;
}
