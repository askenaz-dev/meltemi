// SPDX-License-Identifier: Apache-2.0

import assert from "node:assert/strict";
import { test } from "node:test";

import { keepUnchanged } from "../src/lib/session-state.ts";
import type { SessionInfo } from "../src/lib/stores";

const session = (sessionId: string, state: SessionInfo["state"]): SessionInfo => ({
  sessionId,
  state,
  agentCommand: ["mock-agent"],
  projectRoot: "/repos/harbour",
  level: 1,
  startedAt: "2026-12-04T10:00:00Z",
  resumable: false,
});

// Scenario: Refrescar la lista no toca el transcript
test("a refresh keeps the object of a session that did not change", () => {
  const held = [session("a", "active"), session("b", "active")];
  const listed = keepUnchanged(held, [session("b", "ended"), session("a", "active"), session("c", "active")]);
  assert.deepEqual(
    listed.map((s) => [s.sessionId, s.state]),
    [["b", "ended"], ["a", "active"], ["c", "active"]],
    "the fresh list decides what there is, in its own order",
  );
  assert.equal(listed[1], held[0], "the same object, so nothing that follows it runs again");
  assert.notEqual(listed[0], held[1]);
});
