// SPDX-License-Identifier: Apache-2.0
// One entry per conversation (conversacion-que-continua D2, D3, D10): what a
// row, a tab and a participant are when a conversation has several stretches.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  conversationMembers,
  conversationOf,
  onePerConversation,
  rowOf,
  shownState,
  type ConversationInfo,
} from "../src/lib/conversations.ts";
import type { SessionInfo } from "../src/lib/stores.ts";

function stretch(sessionId: string, conversationId: string, startedAt: string, state: SessionInfo["state"] = "ended"): SessionInfo {
  return {
    sessionId,
    conversationId,
    agentCommand: ["claude"],
    projectRoot: "C:/p",
    state,
    level: 1,
    startedAt,
    resumable: true,
  };
}

const three = [
  stretch("s3", "s1", "2026-12-19T10:00:00Z"),
  stretch("s1", "s1", "2026-12-18T16:00:00Z"),
  stretch("s2", "s1", "2026-12-19T09:10:00Z"),
  stretch("other", "other", "2026-12-17T08:00:00Z", "waiting_instruction"),
];

const paused: ConversationInfo = {
  conversationId: "s1",
  projectRoot: "C:/p",
  title: "arregla el build",
  agentCommand: ["claude"],
  state: "paused",
  sessionId: "s3",
  stretches: 3,
  startedAt: "2026-12-18T16:00:00Z",
  lastActivityAt: "2026-12-19T11:00:00Z",
  pendingPermissions: 0,
  pause: { reason: "idle_timeout", since: "2026-12-19T11:00:00Z", failed: false, continuation: "resume", unsent: 0 },
};

test("a conversation of three stretches is one row: its last stretch, with its pause", () => {
  const rows = onePerConversation(three, [paused]);
  assert.deepEqual(rows.map((row) => row.sessionId), ["s3", "other"]);
  assert.equal(rows[0].conversationId, "s1");
  assert.equal(rows[0].stretches, 3);
  assert.equal(rows[0].title, "arregla el build", "named by what its first instruction said");
  assert.deepEqual(rows[0].pause, paused.pause);
  assert.equal(rows[1].pause, undefined, "a live conversation has no pause");
});

// Scenario: Una conversación sin proceso no se lee como terminada
test("a row with no process says paused, never ended", () => {
  const [row] = onePerConversation(three, [paused]);
  assert.equal(shownState(row), "paused");
  assert.notEqual(shownState(row), "ended");
});

// Scenario: Un fallo se distingue de una pausa
test("a failed pause says failed, with the failure's row", () => {
  const failed = { ...paused, pause: { ...paused.pause!, reason: "start_failed" as const, failed: true, continuation: "retry" as const } };
  const [row] = onePerConversation(three, [failed]);
  assert.equal(shownState(row), "failed");
});

test("a live stretch is the row, whatever stretch the list named last", () => {
  const live = [...three.slice(0, 3), stretch("s4", "s1", "2026-12-19T12:00:00Z", "active")];
  const [row] = onePerConversation(live, [{ ...paused, state: "active", sessionId: "s4", pause: undefined }]);
  assert.equal(row.sessionId, "s4");
  assert.equal(shownState(row), "active");
});

test("a daemon before conversations keeps one row per session", () => {
  const old = three.map(({ conversationId: _drop, ...rest }) => rest as SessionInfo);
  assert.equal(onePerConversation(old, []).length, 4);
});

// Scenario: Una pestaña guardada con un tramo antiguo abre la conversación
test("a tab that names an old stretch opens the conversation", () => {
  const rows = onePerConversation(three, [paused]);
  assert.equal(conversationOf(three, "s2"), "s1");
  assert.equal(rowOf(rows, "s1", three)?.sessionId, "s3", "by its own id");
  assert.equal(rowOf(rows, "s2", three)?.sessionId, "s3", "by any of its stretches");
  assert.equal(rowOf(rows, "nobody", three), undefined);
});

test("a group saved with every stretch a resumption opened counts the conversation once", () => {
  const groups = { scope: [["s1", "s2", "s3", "other"]] };
  assert.deepEqual(conversationMembers(groups, "scope", "s3", three), ["s1", "other"]);
  assert.deepEqual(conversationMembers({}, "scope", "s2", three), ["s1"], "alone, it is itself");
});
