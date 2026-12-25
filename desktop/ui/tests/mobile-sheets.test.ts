// SPDX-License-Identifier: Apache-2.0
// What an opened session offers besides itself on the phone
// (paneles-a-un-gesto D8). They are sheets of the session, not places to go,
// and the phone has no files and no terminal.

import assert from "node:assert/strict";
import test from "node:test";

import { DESTINATIONS } from "../src/lib/mobile-nav.ts";
import { SESSION_SHEETS, sheetLabel } from "../src/lib/mobile-sheets.ts";

// Scenario: Los cambios se leen desde el teléfono
test("a session offers its changes and its log, and nothing the phone does not have", () => {
  const sheets = SESSION_SHEETS.map((sheet) => sheet.id as string);
  // The three the design names, in its order.
  assert.deepEqual(sheets, ["changes", "log", "tasks"]);
  assert.ok(!sheets.includes("files") && !sheets.includes("terminal"));
  // Each is named from the catalogue, by the desktop's own name for it.
  for (const sheet of SESSION_SHEETS) {
    assert.match(sheet.label, /^panel\.tab\./);
    assert.equal(sheetLabel(sheet.id), sheet.label);
  }
});

test("a sheet is not a destination: the navigation keeps its four verbs", () => {
  const sheets = SESSION_SHEETS.map((sheet) => sheet.id as string);
  assert.equal(DESTINATIONS.length, 4);
  assert.ok(!DESTINATIONS.some((destination) => sheets.includes(destination.id)));
});
