// SPDX-License-Identifier: Apache-2.0

import assert from "node:assert/strict";
import { test } from "node:test";

import { MAX_WIDTH_PX, MIN_WIDTH_PX, clampNavWidth, maxNavWidth } from "../src/lib/nav-width.ts";

// Scenario: El teclado llega a los mismos límites
test("a drag and the two ends by name stop at the same bounds", () => {
  assert.equal(clampNavWidth(0, 1920), MIN_WIDTH_PX);
  assert.equal(clampNavWidth(5000, 1920), MAX_WIDTH_PX);
  assert.equal(clampNavWidth(5000, 1920), maxNavWidth(1920));
  assert.equal(clampNavWidth(320.4, 1920), 320, "whole pixels");
});

// Scenario: La vista conserva su sitio
test("a window too narrow for the remembered width gets the most it admits", () => {
  assert.equal(clampNavWidth(480, 900), 405);
  assert.equal(clampNavWidth(480, 1920), 480, "and it comes back with the room");
  assert.equal(clampNavWidth(300, 300), MIN_WIDTH_PX, "the floor outranks the share");
});
