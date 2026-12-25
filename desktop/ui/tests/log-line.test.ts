// SPDX-License-Identifier: Apache-2.0
// One line of a session's log, as the desktop's log tab and the companion's
// log sheet both read it: nothing is dropped, and a long payload is cut in the
// line and whole when it is asked for.

import assert from "node:assert/strict";
import test from "node:test";

import { SHORT_TEXT, logLine, payloadText } from "../src/lib/log-line.ts";

test("a line of the log says when, what kind, and what it carries", () => {
  const line = logLine(
    JSON.stringify({ ts: "2026-12-24T10:42:08Z", type: "prompt_sent", payload: { text: "Migra  la cola\nde avisos." } }),
    3,
  );
  assert.equal(line.id, 3);
  assert.equal(line.ts, "2026-12-24T10:42:08Z");
  assert.equal(line.kind, "prompt_sent");
  // The line is flat; the full text keeps what was written.
  assert.equal(line.text, "Migra la cola de avisos.");
  assert.equal(line.full, "Migra  la cola\nde avisos.");
  assert.deepEqual(line.payload, { text: "Migra  la cola\nde avisos." });
});

test("an event with no sentence is shown as the data it is, cut in the line", () => {
  const payload = { update: { sessionUpdate: "tool_call", title: "x".repeat(400) } };
  const { short, full } = payloadText(payload);
  assert.equal(short.length, SHORT_TEXT + 1);
  assert.ok(short.endsWith("…"));
  assert.deepEqual(JSON.parse(full), payload);
  // The first field that reads as a sentence is the line.
  assert.equal(payloadText({ detail: "pipe closed", code: 2 }).short, "pipe closed");
  assert.equal(payloadText({ text: "   ", message: "said" }).short, "said");
  // Nothing, and what is not an object.
  assert.deepEqual(payloadText(undefined), { short: "", full: "" });
  assert.deepEqual(payloadText(null), { short: "", full: "" });
  assert.deepEqual(payloadText(7), { short: "7", full: "7" });
});

test("a line that is not an event is still a line of the log", () => {
  const line = logLine("not json at all", 9);
  assert.deepEqual(line, { id: 9, ts: "", kind: "raw", text: "not json at all", full: "not json at all" });
  // An event that says neither when nor what keeps its place.
  const bare = logLine("{}", 1);
  assert.equal(bare.kind, "event");
  assert.equal(bare.ts, "");
  assert.equal(bare.full, "{}");
});
