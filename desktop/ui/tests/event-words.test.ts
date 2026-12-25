// SPDX-License-Identifier: Apache-2.0

import assert from "node:assert/strict";
import { test } from "node:test";

import {
  decidedWithoutAsking,
  eventDetail,
  fromProject,
  ruleCovers,
  ruleReach,
  toolLabel,
} from "../src/lib/event-words.ts";

const ROOT = "C:\\work\\harbour (v2)";

test("a path inside the project is written from its root, however the agent wrote it", () => {
  assert.equal(fromProject("C:\\work\\harbour (v2)\\docs\\a.md", ROOT), "docs\\a.md");
  assert.equal(fromProject("c:/work/harbour (v2)/docs/a.md", ROOT), "docs/a.md");
  assert.equal(fromProject("cp /repo/x/a /repo/x/b", "/repo/x/"), "cp a b");
  assert.equal(fromProject("C:\\work\\harbour (v2) copy\\a.md", ROOT), "C:\\work\\harbour (v2) copy\\a.md");
  assert.equal(fromProject("/etc/hosts", ROOT), "/etc/hosts");
  assert.equal(fromProject("/etc/hosts", null), "/etc/hosts");
  assert.equal(fromProject("/etc/hosts", "/"), "/etc/hosts");
});

test("a tool's title reads as what it did and on what", () => {
  assert.deepEqual(toolLabel(`Read: ${ROOT}\\docs\\a.md`, ROOT), {
    name: "Read",
    target: "docs\\a.md",
    server: "",
  });
  assert.deepEqual(toolLabel("mcp__harbour-diagrams__preview: docs/a.meltemi", ROOT), {
    name: "preview",
    target: "docs/a.meltemi",
    server: "harbour-diagrams",
  });
  assert.deepEqual(toolLabel("ToolSearch", ROOT), { name: "ToolSearch", target: "", server: "" });
  // A sentence of the agent's own, colon included, is not taken apart.
  const sentence = "server `fs` started: three tools are not gated";
  assert.deepEqual(toolLabel(sentence, ROOT), { name: sentence, target: "", server: "" });
});

test("a rule says what it covers, and one that covers everything says nothing", () => {
  const rule = { scope: "project", tool: "read", commandPrefix: null, pathPrefix: `${ROOT}\\docs` };
  assert.equal(ruleCovers(rule, ROOT), "read · docs");
  assert.equal(
    ruleCovers({ scope: "global", tool: null, commandPrefix: null, pathPrefix: null }, ROOT),
    "",
  );
});

test("a known event says its data in words, and an unknown one is not guessed at", () => {
  assert.equal(eventDetail("error", { kind: "x", detail: "the agent left" }), "the agent left");
  assert.equal(eventDetail("agent_process", { pid: 7772, binary: "C:\\long\\path" }), "7772");
  assert.equal(eventDetail("session_cancelled", {}), "");
  // What a restore could not undo is the whole point of the line.
  assert.equal(eventDetail("checkpoint_restored", { irreversible: ["git push"] }), "git push");
  assert.equal(
    eventDetail("session_info_update", {
      _meta: { meltemi: { providerVersion: "2.1.336", providerBin: "/bin/agent" } },
    }),
    "2.1.336",
  );
  assert.equal(eventDetail("moon_phase_reported", { detail: "waxing" }), null);
});

test("what nobody was asked about is told apart from a rule somebody wrote", () => {
  const by = (tool: string | null) => ({ scope: "project", tool, commandPrefix: null, pathPrefix: null });
  assert.deepEqual(decidedWithoutAsking(by("read:project")), { by: "read" });
  assert.deepEqual(decidedWithoutAsking(by("mode:semi")), { by: "mode", mode: "semi" });
  // A tool of the agent's own has a provenance of its own, exactly spelled.
  assert.deepEqual(decidedWithoutAsking(by("internal")), { by: "internal" });
  // A rule that says what it reaches is a rule somebody made, whatever tool it
  // names: the ledger's own entries reach nothing.
  for (const tool of ["internal", "read:project", "mode:semi", "mode:full"]) {
    assert.equal(decidedWithoutAsking({ ...by(tool), commandPrefix: "git push" }), null, tool);
    assert.equal(decidedWithoutAsking({ ...by(tool), pathPrefix: "src/" }), null, tool);
  }
  for (const near of ["Internal", "internal:", "mode:internal", "internal-tools", "other"]) {
    assert.notDeepEqual(decidedWithoutAsking(by(near)), { by: "internal" }, near);
  }
  assert.equal(decidedWithoutAsking(by("edit")), null);
  assert.equal(decidedWithoutAsking(null), null);
  assert.equal(ruleReach({ ...by("edit"), pathPrefix: "notes/" }, ROOT), "notes/");
  assert.equal(ruleReach({ ...by("execute"), commandPrefix: "npm test" }, ROOT), "npm test");
  assert.equal(eventDetail("permission_rule_removed", { rule: { pathPrefix: "notes/" } }), "notes/");
  // The rules of the project a person accepted or withdrew, each by its reach.
  assert.equal(
    eventDetail("permission_rules_accepted", {
      rules: [{ commandPrefix: "npm test" }, { pathPrefix: "src/" }],
      file: "/r/.meltemi/permissions.toml",
    }),
    "npm test, src/",
  );
  assert.equal(eventDetail("permission_rules_withdrawn", { rules: [{ tool: "execute" }] }), "execute");
});
