// SPDX-License-Identifier: Apache-2.0

import assert from "node:assert/strict";
import { test } from "node:test";

import { applicable, oneVersion, opensCard } from "../src/lib/update-rows.ts";
import type { UpdateRow } from "../src/lib/updates";

const row = (over: Partial<UpdateRow> = {}): UpdateRow => ({
  piece: "desktop",
  path: "C:/Program Files/Meltemi",
  channel: "msi",
  installed: "0.2.57",
  latest: "0.2.58",
  state: "newer",
  action: "apply",
  ...over,
});

// Scenario: Sin versión nueva no hay control
test("only what is newer and applied from here is pending", () => {
  assert.deepEqual(applicable([row({ state: "upToDate" }), row({ state: "unchecked" })]), []);
  assert.deepEqual(
    applicable([row({ action: "command" }), row({ action: "withBundle" })]),
    [],
    "what another manager updates is for Settings, not for a notice",
  );
  assert.equal(applicable([row(), row({ piece: "core" })]).length, 2);
});

// Scenario: Descartado no vuelve con la misma versión
test("an answer with nothing new to name opens nothing, and a manual check never does", () => {
  assert.equal(opensCard(false, []), false);
  assert.equal(opensCard(false, [row()]), true);
  assert.equal(opensCard(true, [row()]), false, "Settings shows its own list");
});

test("the pill names the version the pieces share, and none when they differ", () => {
  assert.equal(oneVersion([row(), row({ piece: "core" })]), "0.2.58");
  assert.equal(oneVersion([row(), row({ piece: "diagramsCli", latest: "1.12.0" })]), null);
});
