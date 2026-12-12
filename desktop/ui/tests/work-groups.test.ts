// SPDX-License-Identifier: Apache-2.0
import { test } from "node:test";
import assert from "node:assert/strict";
import { joinWork, membersOf, scopeKey, type WorkGroups } from "../src/lib/work-groups.ts";
import { sessionFailure } from "../src/lib/session-failure.ts";

test("ended participants survive reload independently of the tab limit and host", async () => {
  const scope = await scopeKey("exec:ssh private", "/work");
  let groups: WorkGroups = {};
  for (let i = 1; i <= 12; ++i) groups = joinWork(groups, scope, String(i-1), String(i));
  assert.equal(joinWork(groups, scope, "0", "1"), groups);
  const saved = JSON.stringify(groups);
  assert.doesNotMatch(saved, /private|work/);
  const restored = JSON.parse(saved);
  assert.equal(membersOf(restored, scope, "12").length, 13);
  assert.deepEqual(membersOf(restored, await scopeKey("local", "/work"), "0"), ["0"]);
  assert.deepEqual(membersOf(restored, await scopeKey("exec:ssh private", "/other"), "0"), ["0"]);
  assert.deepEqual(membersOf(restored, scope, "unrelated"), ["unrelated"]);
});

test("specific provider failures take precedence over the enclosing ACP refusal", () => {
  assert.equal(sessionFailure("provider_turn_failed model_not_found"), "work.optionError");
  assert.equal(sessionFailure("provider_handshake_failed /login"), "work.login");
  assert.equal(sessionFailure("provider_cli_not_launchable"), "work.launch");
  assert.equal(sessionFailure("provider_version_unreadable"), "work.version");
  assert.equal(sessionFailure("provider_gone"), "work.turnFailed");
  assert.equal(sessionFailure("provider_refused_session"), "work.handshake");
  assert.equal(sessionFailure("other error"), null);
});
