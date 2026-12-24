// SPDX-License-Identifier: Apache-2.0
// What a session changed, as every surface reads the daemon's answer
// (paneles-a-un-gesto D3): the sign and the word of each kind, what a line
// says of lines nobody counted, when the list is out of date, the stretches a
// conversation can be compared from, and what a mention leaves in the composer.

import assert from "node:assert/strict";
import test from "node:test";

import {
  KIND_SIGN,
  MOST_STRETCHES,
  countsOf,
  diffState,
  editsEnded,
  kindSign,
  kindWord,
  mentioned,
  reachable,
  readableDiff,
  sinceWords,
  stretchesOf,
  whyNoPoint,
  type ChangedFile,
  type LoggedEvent,
} from "../src/lib/session-changes.ts";

const file = (path: string, kind: ChangedFile["kind"], more: Partial<ChangedFile> = {}): ChangedFile => ({
  path,
  kind,
  ...more,
});
const tool = (update: Record<string, unknown>): LoggedEvent => ({
  type: "agent_update",
  payload: { update },
});

// Scenario: La lista dice qué cambió y cuánto
test("each kind of change has a sign and a word, and uncounted lines are never zero", () => {
  // The signs the terminal prints for the same answer.
  assert.deepEqual(KIND_SIGN, { added: "A", modified: "M", deleted: "D", renamed: "R", touched: "?" });
  assert.equal(kindWord("added"), "panel.changes.kind.added");
  assert.equal(kindWord("modified"), "panel.changes.kind.modified");
  assert.equal(kindWord("deleted"), "panel.changes.kind.deleted");
  assert.equal(kindWord("renamed"), "panel.changes.kind.renamed");
  assert.equal(kindWord("touched"), "panel.changes.kind.touched");
  // A kind of a later contract is read as a change, not as nothing.
  assert.equal(kindSign("copied"), "M");
  assert.equal(kindWord("copied"), "panel.changes.kind.modified");

  assert.deepEqual(countsOf(file("a.ts", "modified", { added: 12, removed: 3 })), {
    kind: "lines",
    added: 12,
    removed: 3,
  });
  assert.deepEqual(countsOf(file("a.ts", "added", { added: 30, removed: 0 })), {
    kind: "lines",
    added: 30,
    removed: 0,
  });
  // What was not counted says so: a binary file, and one past the bound.
  assert.deepEqual(countsOf(file("logo.png", "added", { binary: true })), { kind: "binary" });
  assert.deepEqual(countsOf(file("huge.sql", "added")), { kind: "uncounted" });
  // A file the log names has no lines to say.
  assert.deepEqual(countsOf(file("notes.md", "touched")), { kind: "none" });
});

// Scenario: Elegir un archivo muestra su diff
test("the pane of a file shows its diff, or says why there is none", () => {
  const answer = { sessionId: "s", path: "a.ts", truncated: false };
  assert.equal(diffState({ ...answer, diff: "diff --git a/a.ts b/a.ts\n@@ -1 +1 @@\n-a\n+b\n" }), "diff");
  assert.equal(diffState({ ...answer, diff: "", binary: true }), "binary");
  assert.equal(diffState({ ...answer, diff: "", secret: true }), "secret");
  assert.equal(diffState({ ...answer, diff: "", noPoint: "not_a_git_repo" }), "no-point");
  assert.equal(diffState({ ...answer, diff: "" }), "same");
  // A withheld file is withheld even if something came with it.
  assert.equal(diffState({ ...answer, diff: "+x", secret: true }), "secret");
});

// Scenario: Sin punto de restauración se dice
test("each reason for having no restore point has its own words", () => {
  const words = new Set(
    ["not_a_git_repo", "no_history", "not_taken", "gone", "tree_gone"].map((reason) => whyNoPoint(reason)),
  );
  assert.equal(words.size, 5, "five reasons, five sentences");
  assert.equal(whyNoPoint("not_a_git_repo"), "panel.changes.why.not_a_git_repo");
  // An answer that gives no reason, or one this version does not know.
  assert.equal(whyNoPoint(undefined), "panel.changes.why.not_taken");
  assert.equal(whyNoPoint("later"), "panel.changes.why.not_taken");
});

// Scenario: Una escritura nueva aparece sola
test("the list is out of date each time a tool that changes files ends", () => {
  const log: LoggedEvent[] = [
    { type: "prompt_sent", payload: { text: "go" } },
    tool({ sessionUpdate: "tool_call", toolCallId: "t1", kind: "edit", status: "in_progress" }),
  ];
  // Still writing: nothing has ended.
  assert.equal(editsEnded(log), 0);
  // The update that ends it says no kind: it is the kind of the call it ends.
  log.push(tool({ sessionUpdate: "tool_call_update", toolCallId: "t1", status: "completed" }));
  assert.equal(editsEnded(log), 1);
  // Deleting and moving change files too; a failed write may have written.
  log.push(tool({ sessionUpdate: "tool_call", toolCallId: "t2", kind: "delete", status: "completed" }));
  log.push(tool({ sessionUpdate: "tool_call", toolCallId: "t3", kind: "move", status: "pending" }));
  log.push(tool({ sessionUpdate: "tool_call_update", toolCallId: "t3", status: "failed" }));
  assert.equal(editsEnded(log), 3);
  // Reading, searching and running a command are not writes the log can name.
  log.push(tool({ sessionUpdate: "tool_call", toolCallId: "t4", kind: "read", status: "completed" }));
  log.push(tool({ sessionUpdate: "tool_call", toolCallId: "t5", kind: "execute", status: "completed" }));
  log.push(tool({ sessionUpdate: "tool_call", toolCallId: "t6", kind: "search", status: "completed" }));
  log.push(tool({ sessionUpdate: "agent_message_chunk", content: { type: "text", text: "done" } }));
  assert.equal(editsEnded(log), 3);
  // An update of a call nobody announced has no kind, and counts for nothing.
  log.push(tool({ sessionUpdate: "tool_call_update", toolCallId: "t9", status: "completed" }));
  assert.equal(editsEnded(log), 3);
  // It only grows: the same log read again gives the same count.
  assert.equal(editsEnded(log), 3);
  assert.equal(editsEnded([]), 0);
  // A payload that is not what the contract says is skipped, not thrown on.
  assert.equal(editsEnded([{ type: "agent_update", payload: null }, { type: "agent_update", payload: "x" }]), 0);
});

// Scenario: Mencionar lleva la ruta al compositor
test("a mention adds the path to what is being written, and nothing else", () => {
  assert.equal(mentioned("", "src/cart/total.ts"), "src/cart/total.ts ");
  // After what is there, apart from it by one space.
  assert.equal(mentioned("revisa", "src/a.ts"), "revisa src/a.ts ");
  assert.equal(mentioned("revisa ", "src/a.ts"), "revisa src/a.ts ");
  assert.equal(mentioned("revisa\n", "src/a.ts"), "revisa\nsrc/a.ts ");
  // A path with a space still reads as one.
  assert.equal(mentioned("", "docs/mi plan.md"), '"docs/mi plan.md" ');
  // Twice is twice: the composer is the person's, and nothing is deduplicated.
  assert.equal(mentioned(mentioned("", "a.ts"), "b.ts"), "a.ts b.ts ");
});

test("a file is handed to a program only when it is there and is the folder's", () => {
  assert.equal(reachable(file("src/a.ts", "modified")), true);
  assert.equal(reachable(file("src/a.ts", "added")), true);
  assert.equal(reachable(file("docs/final.md", "renamed", { oldPath: "docs/draft.md" })), true);
  assert.equal(reachable(file("notes.md", "touched")), true);
  // A deleted file is not there to open.
  assert.equal(reachable(file("src/old.ts", "deleted")), false);
  // A touched file outside the folder is absolute, and is not the folder's.
  assert.equal(reachable(file("/etc/hosts", "touched")), false);
  assert.equal(reachable(file("C:\\Users\\x\\notes.md", "touched")), false);
});

test("the stretches of a conversation are the sessions that took a restore point", async () => {
  const started = (resumedFrom?: string): LoggedEvent => ({
    type: "session_started",
    ts: "2026-12-24T10:00:00Z",
    payload: resumedFrom ? { resumedFrom } : {},
  });
  const point = (ts: string): LoggedEvent => ({ type: "checkpoint_created", ts, payload: {} });
  const logs: Record<string, LoggedEvent[]> = {
    // The first stretch took the point; its continuation took none, as the
    // daemon does today; a later one took its own.
    first: [started(), point("2026-12-24T10:00:01Z")],
    second: [started("first")],
    third: [started("second"), point("2026-12-24T12:10:00Z")],
  };
  const asked: string[] = [];
  const head = async (id: string) => {
    asked.push(id);
    if (!(id in logs)) throw new Error("no such session");
    return logs[id];
  };

  // The latest first, and a stretch without a point is not one to compare from.
  assert.deepEqual(await stretchesOf("third", head), [
    { sessionId: "third", takenAt: "2026-12-24T12:10:00Z" },
    { sessionId: "first", takenAt: "2026-12-24T10:00:01Z" },
  ]);
  assert.deepEqual(asked, ["third", "second", "first"]);
  // Today's case: one point for the whole conversation, so nothing to choose.
  assert.deepEqual(await stretchesOf("second", head), [
    { sessionId: "first", takenAt: "2026-12-24T10:00:01Z" },
  ]);
  assert.deepEqual(await stretchesOf("first", head), [
    { sessionId: "first", takenAt: "2026-12-24T10:00:01Z" },
  ]);

  // A stretch that cannot be read ends the walk with what was found.
  logs.orphan = [started("missing"), point("2026-12-24T13:00:00Z")];
  assert.deepEqual(await stretchesOf("orphan", head), [
    { sessionId: "orphan", takenAt: "2026-12-24T13:00:00Z" },
  ]);
  // A chain that comes back to itself is walked once, and a long one is cut.
  logs.a = [started("b"), point("2026-12-24T14:00:00Z")];
  logs.b = [started("a"), point("2026-12-24T14:00:01Z")];
  assert.equal((await stretchesOf("a", head)).length, 2);
  for (let n = 0; n < 40; n += 1) logs[`long-${n}`] = [started(`long-${n + 1}`), point("2026-12-24T15:00:00Z")];
  assert.equal((await stretchesOf("long-0", head)).length, MOST_STRETCHES);
});

test("a diff is read without the line that names its blobs, and with what says what happened", () => {
  const modified = [
    "diff --git a/a.ts b/a.ts",
    "index 3b18e51..9d2f0aa 100644",
    "--- a/a.ts",
    "+++ b/a.ts",
    "@@ -1 +1 @@",
    "-index of things",
    "+index of more things",
    "index stays when it is a line of the file",
  ].join("\n");
  const read = readableDiff(modified).split("\n");
  assert.ok(!read.includes("index 3b18e51..9d2f0aa 100644"));
  // Past the first hunk a line is the file's own, whatever it begins with.
  assert.ok(read.includes("index stays when it is a line of the file"));
  assert.equal(read.length, modified.split("\n").length - 1);
  // A new file still says that it is one.
  const created = "diff --git a/n.ts b/n.ts\nnew file mode 100644\nindex 0000000..9d2f0aa\n--- /dev/null\n+++ b/n.ts\n@@ -0,0 +1 @@\n+x\n";
  assert.ok(readableDiff(created).includes("new file mode 100644"));
  assert.ok(!readableDiff(created).includes("index 0000000"));
  // Nothing to read is nothing.
  assert.equal(readableDiff(""), "");
});

test("since when a comparison runs is a time today, a date before, and a base for a lane", () => {
  const said: [string, Record<string, string | number> | undefined][] = [];
  const say = (key: string, vars?: Record<string, string | number>) => {
    said.push([key, vars]);
    return key;
  };
  const now = new Date("2026-12-24T15:00:00");
  const point = (takenAt?: string) => ({ kind: "checkpoint" as const, rev: "0f3a9c1", takenAt });
  assert.equal(sinceWords(point("2026-12-24T10:42:07"), say, "es", now), "panel.changes.sinceTime");
  assert.match(String(said.at(-1)?.[1]?.time), /10:42/);
  assert.equal(sinceWords(point("2026-12-23T18:05:00"), say, "es", now), "panel.changes.sinceDate");
  assert.match(String(said.at(-1)?.[1]?.date), /23/);
  // A lane is compared from a revision, which is not a moment.
  assert.equal(sinceWords({ kind: "lane_base", rev: "0f3a9c1" }, say, "es", now), "panel.changes.sinceLane");
  // A point that does not say when, or says it badly, claims no time.
  assert.equal(sinceWords(point(), say, "es", now), "panel.changes.sinceLane");
  assert.equal(sinceWords(point("not a date"), say, "es", now), "panel.changes.sinceLane");
});
