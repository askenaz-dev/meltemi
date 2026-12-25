// SPDX-License-Identifier: Apache-2.0
// Where a refusal lands in a form, and what it says when this build has no
// words for it (flota-en-arbol design D5).

import assert from "node:assert/strict";
import test from "node:test";

import { KNOWN_REASONS, missingField, readRefusal } from "../src/lib/fleet-form.ts";

function refused(reason: string, field?: string) {
  return {
    code: 2005,
    message: "subscription refused",
    kind: "subscription_refused",
    detail: "Claude Code already has a configuration called `Trabajo`",
    remedy: "Choose a different name, or rename the other one.",
    subscriptionRefused: field ? { reason, field } : { reason },
  };
}

// Scenario: El rehúso aparece junto a su campo y en el idioma de la interfaz
test("a refusal about a field goes beside that field, with its reason", () => {
  assert.deepEqual(readRefusal(refused("label_taken", "label")), {
    field: "label",
    reason: "label_taken",
    detail:
      "Claude Code already has a configuration called `Trabajo` — Choose a different name, or rename the other one.",
  });
  const variable = readRefusal(refused("context_var_invalid", "contextVar"));
  assert.equal(variable.field, "contextVar");
  assert.equal(variable.reason, "context_var_invalid");
});

test("a refusal about no field goes beside the button", () => {
  for (const reason of ["agent_unknown", "hand_written", "not_found"]) {
    const read = readRefusal(refused(reason));
    assert.equal(read.field, null, reason);
    assert.equal(read.reason, reason);
  }
});

test("a refusal about the identifier has no field in a form that has none for it", () => {
  // Known to the contract, not to this form: the daemon's text, by the button.
  for (const reason of ["name_invalid", "name_taken"]) {
    const read = readRefusal(refused(reason, "name"));
    assert.equal(read.field, null, reason);
    assert.equal(read.reason, null, reason);
    assert.match(read.detail, /Trabajo/);
  }
});

test("a reason this build does not know is shown with the daemon's text, in its place", () => {
  // Beside the field the daemon names…
  const beside = readRefusal(refused("label_reserved_for_teams", "label"));
  assert.equal(beside.field, "label");
  assert.equal(beside.reason, null);
  assert.match(beside.detail, /already has a configuration/);
  // …beside the button when it names a field this form does not have…
  assert.equal(readRefusal(refused("key_missing", "keyName")).field, null);
  // …and by the reason's own name when it names none at all.
  assert.equal(readRefusal(refused("label_reserved_for_teams")).field, "label");
  assert.equal(readRefusal(refused("context_var_shadowed")).field, "contextVar");
});

test("an error that is not a refusal is still said, beside the button", () => {
  // An older daemon: the prose alone.
  assert.deepEqual(
    readRefusal({ code: 2005, message: "subscription refused", detail: "`X` is not a valid link name", remedy: "Use kebab-case." }),
    { field: null, reason: null, detail: "`X` is not a valid link name — Use kebab-case." },
  );
  // The daemon could not be reached, or something threw.
  assert.equal(readRefusal({ message: "daemon unreachable", detail: null, remedy: null }).detail, "daemon unreachable");
  assert.equal(readRefusal(new Error("boom")).detail, "boom");
  assert.equal(readRefusal("plain").detail, "plain");
  assert.equal(readRefusal(undefined).detail, "undefined");
});

// Scenario: Enviar sin nombre dice qué falta
test("a press on an empty form says what is missing, beside its field", () => {
  assert.deepEqual(missingField({ label: "   ", contextVar: "", needsVar: false }), {
    field: "label",
    reason: "label_empty",
    detail: "",
  });
  // The name first: one thing at a time, in the order the form is read.
  assert.equal(missingField({ label: "", contextVar: "", needsVar: true })?.field, "label");
  assert.deepEqual(missingField({ label: "Trabajo", contextVar: " ", needsVar: true }), {
    field: "contextVar",
    reason: "context_var_required",
    detail: "",
  });
  // The variable is asked for only where the agent declares none.
  assert.equal(missingField({ label: "Trabajo", contextVar: "", needsVar: false }), null);
  // Anything else about a name is the daemon's to judge, not this module's.
  assert.equal(missingField({ label: "x".repeat(200), contextVar: "lower", needsVar: true }), null);
});

test("every reason with words here is a reason of the contract", async () => {
  const { readFileSync } = await import("node:fs");
  const schema = JSON.parse(
    readFileSync(new URL("../../../proto/schemas/v1/error.schema.json", import.meta.url), "utf-8"),
  );
  const contract: string[] = schema.$defs.subscriptionRefusal.properties.reason.enum;
  for (const reason of KNOWN_REASONS) {
    assert.ok(contract.includes(reason), `${reason} is not a reason the daemon sends`);
  }
  // And the two it has no words for are the two about the identifier.
  assert.deepEqual(
    contract.filter((reason) => !(KNOWN_REASONS as readonly string[]).includes(reason)),
    ["name_invalid", "name_taken"],
  );
});
