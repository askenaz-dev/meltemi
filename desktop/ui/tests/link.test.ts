// SPDX-License-Identifier: Apache-2.0

import assert from "node:assert/strict";
import { test } from "node:test";

import { sameLink } from "../src/lib/link.ts";
import type { ConnState } from "../src/lib/daemon";

const up = (over: Partial<Extract<ConnState, { state: "connected" }>> = {}): ConnState => ({
  state: "connected",
  version: "0.2.57",
  uptimeSeconds: 10,
  sessions: 0,
  endpoint: "pipe-a",
  ...over,
});

// Scenario: Un permiso pendiente se queda quieto
test("the periodic status of a live link is not a new link", () => {
  assert.equal(sameLink(up(), up({ uptimeSeconds: 12, sessions: 3 })), true);
});

// Scenario: Reconectar sí reconcilia
test("coming back, another machine and another version are new links", () => {
  assert.equal(sameLink({ state: "connecting" }, up()), false);
  assert.equal(sameLink({ state: "unreachable", detail: "gone", endpoint: "pipe-a" }, up()), false);
  assert.equal(sameLink(up(), up({ endpoint: "pipe-b" })), false);
  assert.equal(sameLink(up(), up({ version: "0.2.58" })), false);
  assert.equal(sameLink(up(), { state: "connecting" }), false);
});

test("every failed attempt is reported, because the companion counts them", () => {
  const down: ConnState = { state: "unreachable", detail: "refused", endpoint: "pipe-a" };
  assert.equal(sameLink(down, { ...down }), false);
});
