// SPDX-License-Identifier: Apache-2.0
// A conversation read as one thread (conversacion-que-continua D2, D3, D6, D7):
// the separator of every pause, the instruction that did not go out, and the
// failure said by its class and its phase. Pure functions over the log, executed
// by `npm test`; `desktop/tests/scenarios_shell.rs` links them to the spec.

import assert from "node:assert/strict";
import { test } from "node:test";
import { canResend, fold, type FoldEvent, type HumanTurn } from "../src/lib/conversation.ts";
import { failureKey, failureOf, lowerFirst } from "../src/lib/failure-words.ts";
import { pauseOfEnding, reasonKey } from "../src/lib/pause-words.ts";

let seq = 0;
function at(ts: string, type: string, payload: unknown): FoldEvent {
  seq += 1;
  return { id: seq, ts, type, payload };
}
const event = (type: string, payload: unknown) => at("2026-12-18T16:00:00Z", type, payload);

function accountsFor(feed: FoldEvent[]) {
  const ids = fold(feed).flatMap((item) => item.eventIds).sort((a, b) => a - b);
  assert.deepEqual(ids, feed.map((one) => one.id).sort((a, b) => a - b));
}

// Scenario: Dos pausas, un hilo
test("a conversation of three stretches reads as one thread with two separators", () => {
  const feed = [
    at("2026-12-18T16:00:00Z", "session_started", { conversationId: "c1", openedBy: "person" }),
    at("2026-12-18T16:00:01Z", "instruction_queued", { instruction: "uno", id: "i1" }),
    at("2026-12-18T16:00:02Z", "prompt_sent", { text: "uno", instructionId: "i1" }),
    at("2026-12-18T16:27:00Z", "turn_completed", { stopReason: "end_turn" }),
    at("2026-12-18T16:42:00Z", "session_ended", { reason: "idle_timeout" }),
    at("2026-12-19T09:10:00Z", "session_started", {
      conversationId: "c1",
      continuity: "resumed",
      model: "opus",
      effort: "high",
    }),
    at("2026-12-19T09:10:01Z", "instruction_queued", { instruction: "dos", id: "i2" }),
    at("2026-12-19T09:10:02Z", "prompt_sent", { text: "dos", instructionId: "i2" }),
    at("2026-12-19T09:11:00Z", "session_ended", { reason: "user" }),
    at("2026-12-19T10:00:00Z", "session_started", { conversationId: "c1", continuity: "handed_off" }),
  ];
  const items = fold(feed);
  const pauses = items.filter((item) => item.kind === "pause");
  assert.equal(pauses.length, 2, "one separator for each pause");
  const [first, second] = pauses;
  if (first.kind !== "pause" || second.kind !== "pause") return;
  assert.equal(first.reason, "idle_timeout");
  assert.equal(first.idleMinutes, 15, "the wait is measured from the log");
  assert.equal(first.since, "2026-12-18T16:42:00Z");
  assert.deepEqual(first.continued, {
    ts: "2026-12-19T09:10:00Z",
    continuity: "resumed",
    model: "opus",
    effort: "high",
  });
  assert.equal(second.reason, "user", "each separator says the reason of its own pause");
  assert.equal(second.continued?.continuity, "handed_off");
  assert.deepEqual(
    items.filter((item) => item.kind === "human").map((item) => item.kind === "human" && item.text),
    ["uno", "dos"],
    "the history of every stretch, in order",
  );
  accountsFor(feed);
});

// Scenario: El separador de un informe dice que el agente empezó de nuevo
test("the separator of a hand-off says the agent started anew, in words of its own", () => {
  assert.notEqual(reasonKey("user"), "pause.cont.handed_off");
  const items = fold([
    event("session_started", { conversationId: "c" }),
    event("session_ended", { reason: "error" }),
    event("session_started", { conversationId: "c", continuity: "handed_off" }),
    event("instruction_queued", { instruction: "sigue", id: "i9", handoff: "Informe de traspaso" }),
  ]);
  const pause = items.find((item) => item.kind === "pause");
  assert.equal(pause?.kind === "pause" && pause.continued?.continuity, "handed_off");
  const human = items.find((item) => item.kind === "human") as HumanTurn;
  assert.equal(human.handoff, "Informe de traspaso", "the report travels folded under its message");
});

test("a stretch the daemon never closed is a crash, and one with a turn in flight lost it", () => {
  const items = fold([
    event("session_started", {}),
    event("prompt_sent", { text: "hola" }),
    event("session_started", { continuity: "resumed" }),
  ]);
  const pause = items.find((item) => item.kind === "pause");
  assert.equal(pause?.kind === "pause" && pause.reason, "daemon_crashed");
  assert.equal(pause?.kind === "pause" && pause.lostTurn, true);
  assert.equal(reasonKey("daemon_crashed", true), "pause.reason.daemon_crashed_turn");
});

test("a prompt that carries expanded references resolves its instruction, not a stale queued bubble", () => {
  const items = fold([
    event("instruction_queued", { instruction: "mira @src/main.rs", id: "i1" }),
    event("prompt_sent", { text: "mira <file src/main.rs>…</file>", instructionId: "i1" }),
  ]);
  const humans = items.filter((item) => item.kind === "human") as HumanTurn[];
  assert.equal(humans.length, 1, "one instruction, one bubble");
  assert.equal(humans[0].pending, false);
  assert.equal(humans[0].text, "mira @src/main.rs", "as the person wrote it");
});

test("a prompt from no instruction of a person is not paired with one by its text", () => {
  const items = fold([
    event("instruction_queued", { instruction: "igual", id: "i1" }),
    event("prompt_sent", { text: "igual" }),
  ]);
  assert.equal(items.filter((item) => item.kind === "human").length, 2);
});

// Scenario: El mensaje que no salió no queda encolado
test("an instruction the stretch never sent is said as not sent, with its reason", () => {
  const items = fold([
    event("session_started", {}),
    event("instruction_queued", { instruction: "arregla el build", id: "i1" }),
    event("error", {
      kind: "acp",
      detail: "handshake",
      phase: "handshake",
      cause: { kind: "provider_handshake_failed", detail: "no answer in 60 s" },
    }),
    event("instruction_unsent", { instruction: "arregla el build", id: "i1", reason: "error" }),
    event("session_ended", { reason: "error" }),
  ]);
  const human = items.find((item) => item.kind === "human") as HumanTurn;
  assert.equal(human.pending, false, "never queued");
  assert.deepEqual(human.unsent, { reason: "start_failed" });
  assert.equal(reasonKey(human.unsent.reason), "pause.reason.start_failed");
});

// Scenario: Lo antiguo no ofrece reenviar
test("only an instruction nothing was sent after may be sent again", () => {
  const items = fold([
    event("instruction_queued", { instruction: "uno", id: "i1" }),
    event("instruction_unsent", { instruction: "uno", id: "i1", reason: "user" }),
    event("session_ended", { reason: "user" }),
  ]);
  const unsent = items.find((item) => item.kind === "human") as HumanTurn;
  assert.equal(canResend(items, unsent), true, "nothing went out after it");

  const later = fold([
    event("instruction_queued", { instruction: "uno", id: "i1" }),
    event("instruction_unsent", { instruction: "uno", id: "i1", reason: "user" }),
    event("session_ended", { reason: "user" }),
    event("session_started", { continuity: "resumed" }),
    event("instruction_queued", { instruction: "dos", id: "i2" }),
    event("prompt_sent", { text: "dos", instructionId: "i2" }),
  ]);
  const old = later.find((item) => item.kind === "human") as HumanTurn;
  assert.equal(canResend(later, old), false, "something was sent after it");
});

// Scenario: La frase sale de la clase registrada
test("the sentence comes from the recorded class, never from the detail", () => {
  const failure = failureOf({
    kind: "acp",
    detail: "the CLI refused the connection",
    phase: "handshake",
    cause: { kind: "provider_handshake_failed", layer: "cli", detail: "no answer in 60 s", remedy: "retry" },
  });
  assert.equal(failureKey(failure), "fail.class.open", "could not open the session with the CLI");
  assert.equal(failure.start, true, "a handshake is before the first prompt");
  assert.deepEqual(failure.cause, {
    kind: "provider_handshake_failed",
    layer: "cli",
    detail: "no answer in 60 s",
    remedy: "retry",
  });
  // A kind nobody listed is said by where it happened.
  assert.equal(failureOf({ phase: "turn", cause: { kind: "mystery", detail: "?" } }).sentence, "turn");
  assert.equal(failureOf({ phase: "exit", cause: { detail: "gone" } }).sentence, "exit");
  assert.equal(failureOf({ phase: "launch" }).sentence, "launch");
  assert.equal(lowerFirst("No se pudo abrir la sesión con el CLI"), "no se pudo abrir la sesión con el CLI");
});

// Scenario: Un registro anterior sigue leyéndose
test("a record from before the cause keeps its detail, and the expression picks only the sentence", () => {
  const failure = failureOf({ kind: "acp", detail: "ACP session failed: provider_cli_not_launchable" });
  assert.equal(failure.sentence, "launch");
  assert.equal(failure.stored, "ACP session failed: provider_cli_not_launchable");
  assert.equal(failure.cause, null);
  const unknown = failureOf({ kind: "x", detail: "boom" });
  assert.equal(unknown.sentence, "unknown", "it still says it failed");
  assert.equal(unknown.stored, "boom", "and shows what the record keeps");
});

test("a stretch's ending is read the way the daemon reads it", () => {
  assert.equal(pauseOfEnding("completed", null, 1), "turn_done");
  assert.equal(pauseOfEnding("idle_disabled", null, 1), "turn_done");
  assert.equal(pauseOfEnding("lever_refused", null, 0), "start_failed");
  assert.equal(pauseOfEnding("error", "open", 0), "start_failed");
  assert.equal(pauseOfEnding("error", "turn", 1), "turn_failed");
  assert.equal(pauseOfEnding("error", "exit", 1), "process_exited");
  assert.equal(pauseOfEnding("error", null, 0), "start_failed");
  assert.equal(pauseOfEnding("error", null, 2), "turn_failed");
  for (const reason of ["idle_timeout", "no_client", "idle_cap", "user", "daemon_stopped"]) {
    assert.equal(pauseOfEnding(reason, null, 1), reason, "said as itself, never raw");
  }
  assert.equal(reasonKey("idle_timeout", false, 15), "pause.reason.idle_minutes");
});
