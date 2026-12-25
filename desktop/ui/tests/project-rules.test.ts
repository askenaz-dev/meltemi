// SPDX-License-Identifier: Apache-2.0

import assert from "node:assert/strict";
import { test } from "node:test";

import { messages, type MessageKey } from "../src/lib/messages.ts";
import {
  broadWaiting,
  newlyWaiting,
  ruleSentence,
  ruleWords,
  rulesChanged,
  rowsIn,
  waitsOnARule,
  type ProjectRules,
} from "../src/lib/project-rules.ts";
import type { PendingPermission, PermissionRule } from "../src/lib/stores.ts";

const allow = (more: Partial<PermissionRule>): PermissionRule => ({
  effect: "allow",
  scope: "project",
  ...more,
});

const say = (locale: "es" | "en") => (key: MessageKey, vars?: Record<string, string | number>) => {
  let text: string = messages[locale][key];
  assert.ok(text, `${locale}: ${key}`);
  for (const [name, value] of Object.entries(vars ?? {})) text = text.replaceAll(`{${name}}`, String(value));
  return text;
};

// Scenario: Un proyecto con reglas que esperan las muestra en palabras
test("a rule is said in words, never as an identifier of the contract", () => {
  const es = say("es");
  const en = say("en");
  assert.equal(
    ruleSentence(allow({ tool: "execute", commandPrefix: "npm test", exact: true }), es),
    "Permite ejecutar «npm test» y nada más",
  );
  assert.equal(
    ruleSentence(allow({ tool: "execute", commandPrefix: "cargo test" }), en),
    "Allows running whatever starts with «cargo test»",
  );
  assert.equal(
    ruleSentence(allow({ tool: "edit", pathPrefix: "src/" }), es),
    "Permite editar todo lo que esté en «src/»",
  );
  assert.equal(
    ruleSentence({ effect: "deny", tool: "execute", commandPrefix: "git push", scope: "project" }, es),
    "Deniega ejecutar lo que empiece por «git push»",
  );
  assert.equal(ruleSentence(allow({ tool: "execute" }), en), "Allows running any command");
  assert.equal(ruleSentence(allow({}), es), "Permite todo");
  assert.equal(ruleSentence(allow({ tool: "think" }), en), "Allows the tool think without any limit");
  for (const rule of [
    allow({ tool: "execute" }),
    allow({}),
    allow({ tool: "edit" }),
    allow({ tool: "unknown_kind" }),
  ]) {
    assert.ok(ruleWords(rule).broad, JSON.stringify(rule));
    for (const locale of ["es", "en"] as const) {
      const sentence = ruleSentence(rule, say(locale));
      assert.doesNotMatch(sentence, /\b(allow|deny|execute|commandPrefix|pathPrefix|scope)\b/);
    }
  }
  assert.equal(ruleWords(allow({ tool: "execute", commandPrefix: "x" })).broad, false);
  assert.equal(ruleWords(allow({ pathPrefix: "docs/" })).broad, false);
});

const listing = (rows: ProjectRules["rules"]): ProjectRules => ({
  projectRoot: "C:/repo",
  file: "C:/repo/.meltemi/permissions.toml",
  exists: true,
  rules: rows,
  gone: [],
  fingerprint: "0123456789abcdef",
  waiting: rows.filter((row) => row.state === "waiting").length,
  new: 0,
});

// Scenario: Aceptar todas con una regla amplia pide confirmación
test("accepting all has to name the broad rule that waits", () => {
  const rules = listing([
    { number: 1, rule: allow({ tool: "execute", commandPrefix: "npm test" }), state: "waiting" },
    { number: 2, rule: allow({ tool: "execute" }), state: "waiting", broad: true },
    { number: 3, rule: allow({}), state: "accepted", broad: true },
    { number: 4, rule: { effect: "deny", tool: "execute", scope: "project" }, state: "restriction" },
  ]);
  assert.deepEqual(broadWaiting(rules).map((row) => row.number), [2]);
  assert.deepEqual(rowsIn(rules, "restriction").map((row) => row.number), [4]);
  assert.deepEqual(broadWaiting(null), []);
});

// Scenario: Las reglas cambiaron mientras se miraban
test("the refusal for a changed file is told apart from any other", () => {
  assert.ok(rulesChanged({ code: 7000, kind: "project_rules_changed" }));
  assert.ok(rulesChanged({ code: null, kind: "project_rules_changed" }));
  assert.ok(!rulesChanged({ code: -32602, kind: "invalid_params" }));
  assert.ok(!rulesChanged(new Error("boom")));
});

// Scenario: La petición explica por qué pregunta
test("a request says a rule would have granted it only on the daemon's word", () => {
  const item: PendingPermission = {
    requestId: "1",
    sessionId: "s",
    tool: "execute",
    summary: "npm test",
    options: [],
    waitingSeconds: 0,
    expired: false,
  };
  assert.ok(!waitsOnARule(item));
  assert.ok(waitsOnARule({ ...item, waitingRule: allow({ tool: "execute" }) }));
  assert.ok(!waitsOnARule({ ...item, waitingRule: { ...allow({}), effect: "deny" } }));
});

// Scenario: Dejar sin aceptar no bloquea el compositor
test("a project is announced when it has rules nobody saw, and not again until one is new", () => {
  const seen = new Map<string, number>();
  const list = [
    { root: "C:/a", exists: true, rulesWaiting: 3, rulesNew: 3 },
    { root: "C:/b", exists: true, rulesWaiting: 2, rulesNew: 0 },
    { root: "C:/gone", exists: false, rulesWaiting: 1, rulesNew: 1 },
  ];
  assert.deepEqual(newlyWaiting(seen, list), [{ root: "C:/a", waiting: 3, fresh: 3 }]);
  seen.set("C:/a", 3);
  assert.deepEqual(newlyWaiting(seen, list), []);
  // Left without accepting: they wait, and none is new.
  assert.deepEqual(newlyWaiting(seen, [{ root: "C:/a", exists: true, rulesWaiting: 3, rulesNew: 0 }]), []);
  // A pull brings one more.
  assert.deepEqual(
    newlyWaiting(new Map([["C:/a", 0]]), [{ root: "C:/a", exists: true, rulesWaiting: 4, rulesNew: 1 }]),
    [{ root: "C:/a", waiting: 4, fresh: 1 }],
  );
});
