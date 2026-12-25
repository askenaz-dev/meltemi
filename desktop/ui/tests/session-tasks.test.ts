// SPDX-License-Identifier: Apache-2.0
// What a session has running besides its turn (paneles-a-un-gesto D6): the
// state of a worker in a glyph and a word, its branch, what can be stopped,
// what the header counts, and the messages that wait.

import assert from "node:assert/strict";
import test from "node:test";

import { fold } from "../src/lib/conversation.ts";
import {
  branchOf,
  queuedOf,
  stoppable,
  taskTotal,
  workerGlyph,
  workerRuns,
  workerState,
  workerTree,
  workerWord,
  type LeadWorker,
} from "../src/lib/session-tasks.ts";

const worker = (id: string, status: string, more: Partial<LeadWorker> = {}): LeadWorker => ({
  id,
  task: `task ${id}`,
  agent: "codex-cli",
  status,
  ...more,
});

// Scenario: Los trabajadores se ven en Tareas
test("a worker says its state in a glyph and a word, and its branch is its worktree's", () => {
  // Every state the coordinator reports has a glyph and a word of its own kind.
  const states = ["queued", "preparing", "running", "stopping", "completed", "refused", "interrupted", "failed"];
  for (const state of states) {
    assert.notEqual(workerGlyph(state), "·", `${state} has a glyph`);
    assert.equal(workerWord(state), `lead.status.${state}`);
  }
  // Running and done do not look alike, and neither do done and failed.
  assert.notEqual(workerGlyph("running"), workerGlyph("completed"));
  assert.notEqual(workerGlyph("completed"), workerGlyph("failed"));
  // A worker stopped on a permission waits on the person, whatever it is called.
  assert.equal(workerState(worker("a", "running"), true), "permission");
  assert.equal(workerState(worker("a", "running"), false), "running");
  assert.equal(workerWord("permission"), "lead.status.permission");
  // A state of a later daemon keeps its own word and a neutral glyph.
  assert.equal(workerWord("paused"), null);
  assert.equal(workerGlyph("paused"), "·");

  // The branch is the one of the worktree the worker was given, however the
  // two paths are spelled.
  const lanes = [
    { path: "C:\\work\\shop\\.meltemi\\worktrees\\cart-total", branch: "meltemi/cart-total" },
    { path: "/work/shop/.meltemi/worktrees/tax", branch: "meltemi/tax" },
  ];
  assert.equal(
    branchOf(worker("a", "running", { worktree: "c:/work/shop/.meltemi/worktrees/cart-total/" }), lanes),
    "meltemi/cart-total",
  );
  assert.equal(branchOf(worker("b", "running", { worktree: "/work/shop/.meltemi/worktrees/tax" }), lanes), "meltemi/tax");
  // No worktree, or one the project does not list: no branch is claimed.
  assert.equal(branchOf(worker("c", "queued"), lanes), null);
  assert.equal(branchOf(worker("d", "running", { worktree: "/elsewhere" }), lanes), null);
  assert.equal(branchOf(worker("e", "running", { worktree: "/work/shop/.meltemi/worktrees/tax" }), []), null);
});

test("only a worker that runs in a session of its own can be told to stop", () => {
  assert.equal(stoppable(worker("a", "running", { sessionId: "s-1" })), true);
  // Nothing to cancel yet, and nothing left to cancel.
  assert.equal(stoppable(worker("b", "running")), false);
  assert.equal(stoppable(worker("c", "queued", { sessionId: "s-2" })), false);
  assert.equal(stoppable(worker("d", "completed", { sessionId: "s-3" })), false);
  assert.equal(stoppable(worker("e", "stopping", { sessionId: "s-4" })), false);
});

test("the workers are read as a tree, each under the one that launched it", () => {
  const tree = workerTree([
    worker("b", "running", { parentId: "a", depth: 2 }),
    worker("a", "running", { depth: 1 }),
    worker("c", "queued", { depth: 1 }),
    worker("d", "queued", { parentId: "b", depth: 3 }),
    // Launched by one the coordinator no longer lists: still shown, at the top.
    worker("e", "failed", { parentId: "gone", depth: 2 }),
  ]);
  assert.deepEqual(
    tree.map((item) => item.id),
    ["a", "b", "d", "c", "e"],
  );
  assert.deepEqual(workerTree([]), []);
});

// Scenario: La cuenta lleva a la pestaña
test("the header counts what runs besides the turn, and nothing that has ended", () => {
  const workers = [
    worker("a", "running"),
    worker("b", "queued"),
    worker("c", "preparing"),
    worker("d", "completed"),
    worker("e", "failed"),
    worker("f", "interrupted"),
    worker("g", "refused"),
  ];
  assert.equal(workers.filter(workerRuns).length, 3);
  assert.equal(taskTotal({ workers: 3, participants: 1, queued: 2 }), 6);
  // Nothing running: there is no count to show.
  assert.equal(taskTotal({ workers: 0, participants: 0, queued: 0 }), 0);
});

test("the queue is what the conversation still holds as written and not sent", () => {
  const event = (id: number, type: string, payload: unknown) => ({ id, ts: "2026-12-24T10:00:00Z", type, payload });
  const log = [
    event(1, "prompt_sent", { text: "first" }),
    event(2, "instruction_queued", { instruction: "second" }),
    event(3, "instruction_queued", { instruction: "third" }),
  ];
  // In the order they will be sent.
  assert.deepEqual(queuedOf(fold(log)), ["second", "third"]);
  // The one that became the prompt leaves the queue; the other still waits.
  log.push(event(4, "prompt_sent", { text: "second" }));
  assert.deepEqual(queuedOf(fold(log)), ["third"]);
  log.push(event(5, "prompt_sent", { text: "third" }));
  assert.deepEqual(queuedOf(fold(log)), []);
  assert.deepEqual(queuedOf([]), []);
});
