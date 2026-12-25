// SPDX-License-Identifier: Apache-2.0
// What a failure says, chosen by the class and the phase the daemon recorded
// (conversacion-que-continua D7). The agent's own text is kept whole and apart:
// the surface words the failure, and never deduces the words from the detail.
// The regular expression of `session-failure.ts` is read only for a record
// written before the cause travelled.

import { sessionFailure } from "./session-failure.ts";

/** Where in a session's life it failed, as `error.phase` names it. */
export type FailurePhase = "launch" | "handshake" | "open" | "turn" | "exit";

/** Which sentence says it. Each is a key `fail.class.<class>` of the catalog. */
export type FailureClass =
  | "launch"
  | "login"
  | "version"
  | "open"
  | "lever"
  | "exit"
  | "turn"
  | "forge"
  | "unknown";

/** The cause as the agent gave it: never reworded. */
export interface FailureCause {
  kind: string | null;
  layer: string | null;
  detail: string;
  remedy: string | null;
}

export interface Failure {
  sentence: FailureClass;
  /** Whether the agent never got to take a prompt: it did not start. */
  start: boolean;
  phase: FailurePhase | null;
  cause: FailureCause | null;
  /** What a record from before the cause keeps, shown as it is. */
  stored: string | null;
}

const PHASES = new Set<FailurePhase>(["launch", "handshake", "open", "turn", "exit"]);

/** The agent's class of the failure, read into a sentence. */
const BY_KIND: Record<string, FailureClass> = {
  provider_cli_not_launchable: "launch",
  agent_not_found: "launch",
  provider_surface_not_signed_in: "login",
  provider_version_unreadable: "version",
  provider_version_mismatch: "version",
  provider_version_skew: "version",
  provider_version_contradicted: "version",
  provider_handshake_failed: "open",
  provider_refused_session: "open",
  provider_thread_refused: "open",
  provider_gate_refused: "open",
  model_not_found: "lever",
  provider_option_incompatible: "lever",
  lever_refused: "lever",
  provider_gone: "exit",
  provider_turn_failed: "turn",
};

/** A kind nobody listed is said by where it happened. */
const BY_PHASE: Record<FailurePhase, FailureClass> = {
  launch: "launch",
  handshake: "open",
  open: "open",
  turn: "turn",
  exit: "exit",
};

/** The keys `session-failure.ts` answers with, for a record from before. */
const BY_LEGACY: Record<string, FailureClass> = {
  "work.launch": "launch",
  "work.login": "login",
  "work.optionError": "lever",
  "work.version": "version",
  "work.handshake": "open",
  "work.turnFailed": "turn",
  "work.forgeError": "forge",
};

function record(value: unknown): Record<string, unknown> {
  return value && typeof value === "object" ? (value as Record<string, unknown>) : {};
}

function text(value: unknown): string | null {
  return typeof value === "string" && value.trim() !== "" ? value : null;
}

/** The cause of an `error`, or of a pause, as the contract carries it. */
export function causeOf(value: unknown): FailureCause | null {
  if (!value || typeof value !== "object") return null;
  const cause = record(value);
  return {
    kind: text(cause.kind),
    layer: text(cause.layer),
    detail: typeof cause.detail === "string" ? cause.detail : "",
    remedy: text(cause.remedy),
  };
}

/** The phase of an `error`, or of a pause, when it names one it knows. */
export function phaseOf(value: unknown): FailurePhase | null {
  return typeof value === "string" && PHASES.has(value as FailurePhase)
    ? (value as FailurePhase)
    : null;
}

/** Whether a phase is before the first prompt: the agent did not start. */
export function startPhase(phase: FailurePhase | null): boolean {
  return phase === "launch" || phase === "handshake" || phase === "open";
}

/**
 * A failure from what was recorded of it: the `error` event's payload, or the
 * `phase` and `cause` of a pause. `startedTurns` says, for a record without a
 * phase, whether a prompt had already gone out.
 */
export function failureOf(payload: unknown, startedTurns = 0): Failure {
  const fields = record(payload);
  const phase = phaseOf(fields.phase);
  const cause = causeOf(fields.cause);
  if (phase || cause) {
    const sentence =
      (cause?.kind ? BY_KIND[cause.kind] : undefined) ??
      (phase ? BY_PHASE[phase] : undefined) ??
      "unknown";
    const start = phase ? startPhase(phase) : sentence !== "turn" && sentence !== "exit" && startedTurns === 0;
    return { sentence, start, phase, cause, stored: null };
  }
  // A record from before the cause travelled: its detail is all there is, and
  // it is shown as it is. The expression only picks the sentence.
  const stored = text(fields.detail) ?? text(fields.message) ?? null;
  const legacy = stored ? sessionFailure(stored) : null;
  const sentence = (legacy && BY_LEGACY[legacy]) || "unknown";
  return {
    sentence,
    start: startedTurns === 0 && sentence !== "turn",
    phase: null,
    cause: null,
    stored,
  };
}

/** The sentence's key in the catalog. */
export function failureKey(failure: Pick<Failure, "sentence">): string {
  return `fail.class.${failure.sentence}`;
}

/** A translator, as the surfaces hold one: a key and its values. */
export type Say = (key: string, vars?: Record<string, string | number>) => string;

/**
 * The failure in one line: «▲ {agente} no arrancó. No se pudo abrir la sesión
 * con el CLI.» for a start, «{agente}: el turno falló.» otherwise.
 */
export function failureHeadline(failure: Failure, agent: string, say: Say): string {
  const sentence = say(failureKey(failure));
  if (failure.start && failure.sentence !== "unknown") {
    return say("fail.head.start", { agent, sentence });
  }
  return say("fail.head.other", { agent, sentence: lowerFirst(sentence) });
}

/** The same sentence starting in lower case, to follow a colon. */
export function lowerFirst(sentence: string): string {
  return sentence.charAt(0).toLocaleLowerCase() + sentence.slice(1);
}
