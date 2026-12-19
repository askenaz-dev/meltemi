// SPDX-License-Identifier: Apache-2.0

import assert from "node:assert/strict";
import { test } from "node:test";

import { sendAct, type KeyPress } from "../src/lib/send-key.ts";

const press = (over: Partial<KeyPress> = {}): KeyPress => ({
  key: "Enter",
  ctrlKey: false,
  metaKey: false,
  shiftKey: false,
  altKey: false,
  isComposing: false,
  ...over,
});

// Scenario: Enter envía cuando la sesión espera
test("Enter sends", () => {
  assert.equal(sendAct(press()), "send");
});

// Scenario: Mayús+Enter salta de línea
test("Shift+Enter is the field's, like every other key", () => {
  assert.equal(sendAct(press({ shiftKey: true })), null);
  assert.equal(sendAct(press({ altKey: true })), null);
  assert.equal(sendAct(press({ key: "a" })), null);
  assert.equal(sendAct(press({ key: "a", ctrlKey: true })), null);
});

// Scenario: Confirmar una composición no envía
test("the Enter that accepts a composition sends nothing, however it is reported", () => {
  assert.equal(sendAct(press({ isComposing: true })), null);
  assert.equal(sendAct(press({ keyCode: 229 })), null);
  assert.equal(sendAct(press({ isComposing: true, ctrlKey: true })), null);
});

// Scenario: Los acordes viejos no se pisan
test("the two chords keep their meaning on both platforms", () => {
  assert.equal(sendAct(press({ ctrlKey: true })), "dispatch");
  assert.equal(sendAct(press({ metaKey: true })), "dispatch");
  assert.equal(sendAct(press({ ctrlKey: true, shiftKey: true })), "queue");
  assert.equal(sendAct(press({ metaKey: true, shiftKey: true })), "queue");
});
