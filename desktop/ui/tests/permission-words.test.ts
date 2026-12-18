// SPDX-License-Identifier: Apache-2.0

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { kindWord, optionWord } from "../src/lib/permission-words.ts";

// Scenario: Un rótulo genérico se dice en el idioma de la superficie
test("the generic labels of the adapters have a word of the surface", () => {
  assert.equal(optionWord({ name: "Allow once", kind: "allow_once" }), "permissions.option.once");
  assert.equal(optionWord({ name: "Reject", kind: "reject_once" }), "permissions.option.reject");
  assert.equal(
    optionWord({ name: "Allow for this session", kind: "allow_always" }),
    "permissions.option.session",
  );
  // Read from the adapters, so a label they change cannot go back to English
  // without this failing.
  for (const adapter of ["claude", "codex"]) {
    const source = readFileSync(
      new URL(`../../../core/meltemi-adapters/src/${adapter}/permission.rs`, import.meta.url),
      "utf8",
    );
    const approval = source.split("#[cfg(test)]")[0];
    const offered = [...approval.matchAll(/PermissionOption::new\(\s*\w+,\s*"([^"]+)",[^)]*?PermissionOptionKind::(\w+)/g)];
    assert.ok(offered.length >= 2, `${adapter} offers its approvals`);
    for (const [, name, kind] of offered) {
      const acp = kind.replace(/(?!^)([A-Z])/g, "_$1").toLowerCase();
      assert.ok(optionWord({ name, kind: acp }), `${adapter}: «${name}» (${acp})`);
    }
  }
});

// Scenario: El rótulo propio del agente no se toca
test("an option the agent wrote keeps its words, whatever its kind", () => {
  assert.equal(optionWord({ name: "Rewrite it", kind: "allow_once" }), null);
  assert.equal(optionWord({ name: "Reject", kind: "allow_once" }), null, "a label against its kind");
  assert.equal(optionWord({ name: "Allow once" }), null, "a label with no kind");
});

// Scenario: La espera se explica en el idioma de la superficie
test("every kind of the protocol has a word, and an unknown one keeps its name", () => {
  assert.equal(kindWord("search"), "permissions.kind.search");
  assert.equal(kindWord("other"), "permissions.kind.other");
  assert.equal(kindWord("teleport"), null);
});
