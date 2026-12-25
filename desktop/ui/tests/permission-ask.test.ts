// SPDX-License-Identifier: Apache-2.0
// The answers to a permission request, for every surface
// (permisos-sin-ruido D5, D9).
import assert from "node:assert/strict";
import test from "node:test";
import {
  agentMemories,
  askTitle,
  choices,
  isInternal,
  isQuestion,
  lineTone,
  reachOf,
  remembered,
} from "../src/lib/permission-ask.ts";
import type { PendingPermission, PermissionRule } from "../src/lib/stores.ts";

const yes = { optionId: "allow-once", name: "Allow once", kind: "allow_once" };
const no = { optionId: "reject", name: "Reject", kind: "reject_once" };
const session = { optionId: "s", name: "Allow for this session", kind: "allow_always" };

function rule(scope: string, match: Partial<PermissionRule>): PermissionRule {
  return { effect: "allow", tool: "execute", scope, ...match };
}

function request(more: Partial<PendingPermission> = {}): PendingPermission {
  return {
    requestId: "r",
    sessionId: "s",
    tool: "execute",
    summary: "npm test",
    options: [yes, no],
    waitingSeconds: 0,
    expired: false,
    ...more,
  };
}

const acts = (item: PendingPermission) =>
  choices(item).map((choice) => (choice.act === "option" ? choice.option.optionId : choice.act));

test("the order is once, this session, always, no", () => {
  const offers = [rule("session", { commandPrefix: "npm test" })];
  assert.deepEqual(acts(request({ offers })), ["allow-once", "session", "always", "reject"]);
  assert.deepEqual(acts(request()), ["allow-once", "reject"], "nothing is offered that is not there");
});

test("what the agent remembers on its own is kept inside always", () => {
  // The order is fixed whatever order the agent sent them in.
  const item = request({ options: [no, session, yes] });
  assert.deepEqual(acts(item), ["allow-once", "always", "reject"]);
  assert.deepEqual(agentMemories(item), [session]);
});

test("a question keeps the agent's own list", () => {
  const options = [
    { optionId: "a", name: "Rewrite it", kind: "allow_once" },
    { optionId: "b", name: "Patch it", kind: "allow_once" },
  ];
  const item = request({ options, noRule: "question" });
  assert.ok(isQuestion(item));
  assert.deepEqual(acts(item), ["a", "b"]);
});

test("an option nobody knows is shown and not lost", () => {
  const never = { optionId: "never", name: "Reject always", kind: "reject_always" };
  assert.deepEqual(acts(request({ options: [yes, never, no] })), ["allow-once", "reject", "never"]);
});

test("a rule says what it covers, and whether that is more than this", () => {
  assert.deepEqual(reachOf(rule("session", { commandPrefix: "npm test -- cart", exact: true })), {
    kind: "command",
    text: "npm test -- cart",
    wider: false,
  });
  assert.equal(reachOf(rule("session", { commandPrefix: "npm test" })).wider, true);
  assert.deepEqual(reachOf(rule("session", { pathPrefix: ".claude/agents/" })), {
    kind: "folder",
    text: ".claude/agents/",
    wider: true,
  });
  assert.equal(reachOf(rule("project", { pathPrefix: "src/a.ts" })).kind, "file");
});

test("what can be remembered is listed once, narrowest first, with each place", () => {
  const item = request({
    tool: "edit",
    path: "src/a.ts",
    offers: [
      rule("session", { pathPrefix: "src/" }),
      rule("session", { pathPrefix: "src/a.ts" }),
      rule("project", { pathPrefix: "src/a.ts" }),
      rule("project", { pathPrefix: "src/" }),
    ],
  });
  const all = remembered(item);
  assert.deepEqual(all.map((one) => one.reach.text), ["src/a.ts", "src/"]);
  assert.ok(all.every((one) => one.session && one.project));
  // In a lane there is no project to keep it in.
  const lane = remembered(request({ offers: [rule("session", { commandPrefix: "ls" })] }));
  assert.equal(lane[0].project, undefined);
});

test("the same words can be that command alone or whatever starts with them", () => {
  const all = remembered(
    request({
      command: "npm test",
      offers: [
        rule("session", { commandPrefix: "npm test", exact: true }),
        rule("session", { commandPrefix: "npm test" }),
        rule("project", { commandPrefix: "npm test", exact: true }),
      ],
    }),
  );
  assert.deepEqual(all.map((one) => one.reach.wider), [false, true]);
  assert.equal(all[0].project?.exact, true);
  assert.equal(all[1].project, undefined);
});

test("a request is announced by what it would do", () => {
  const preview = { created: true, lines: ["+a"], omittedLines: 0 };
  assert.equal(askTitle(request({ tool: "edit", preview })), "ask.create");
  assert.equal(askTitle(request({ tool: "edit", preview: { ...preview, created: false } })), "ask.edit");
  assert.equal(askTitle(request({ tool: "other", command: "ls" })), "ask.execute");
  assert.equal(askTitle(request({ tool: "mcp__mail__send" })), "ask.other");
});

test("a change reads line by line", () => {
  assert.deepEqual(["+a", "-b", " c", "@ d.ts"].map(lineTone), ["added", "removed", "same", "file"]);
});

// Scenario: Pregunta todo explica la herramienta interna
test("an internal tool is announced as one only on the daemon's word", () => {
  const tool = request({ tool: "other", summary: "ToolSearch", noRule: "manual", internal: true });
  assert.ok(isInternal(tool));
  assert.equal(askTitle(tool), "ask.internal");
  // Two answers and no rule to make: it is asked because the session asks.
  assert.deepEqual(acts(tool), ["allow-once", "reject"]);

  // Without the daemon saying so it is a tool like any other, whatever the
  // request calls itself.
  for (const unsaid of [
    request({ tool: "other", summary: "ToolSearch" }),
    request({ tool: "other", summary: "internal" }),
    request({ tool: "internal", summary: "ToolSearch" }),
    request({ tool: "other", summary: "ToolSearch", internal: false }),
    request({ tool: "other", summary: "ToolSearch", internal: "true" as unknown as boolean }),
    request({ tool: "other", summary: "ToolSearch", internal: 1 as unknown as boolean }),
  ]) {
    assert.ok(!isInternal(unsaid), JSON.stringify(unsaid));
    assert.equal(askTitle(unsaid), "ask.other");
  }
});

test("a request that brings more than words is never told that it touches nothing", () => {
  const said = { tool: "other", summary: "ToolSearch", internal: true } as const;
  for (const more of [
    { command: "rm -rf build" },
    { path: "src/cart.ts" },
    { morePaths: ["src/cart.ts"] },
    { preview: { created: false, lines: ["+a"], omittedLines: 0 } },
    { governs: true },
  ]) {
    assert.ok(!isInternal(request({ ...said, ...more })), JSON.stringify(more));
  }
  assert.equal(askTitle(request({ ...said, command: "npm test" })), "ask.execute");
  // Nor a question, which is the agent's and is put in its own words.
  const question = request({
    ...said,
    noRule: "question",
    options: [
      { optionId: "a", name: "This one", kind: "allow_once" },
      { optionId: "b", name: "That one", kind: "allow_once" },
    ],
  });
  assert.ok(isQuestion(question) && !isInternal(question));
});
