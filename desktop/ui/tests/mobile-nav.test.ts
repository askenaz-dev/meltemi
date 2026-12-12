// SPDX-License-Identifier: Apache-2.0
// The companion's boundary, executed. `mobile-companion` limits this surface to
// four verbs and forbids authoring; a comment saying so would be a comment, and
// these are the two rules most likely to be widened by accident.

import assert from "node:assert/strict";
import test from "node:test";

import {
  DESTINATIONS,
  TOUCH_MIN_PX,
  destructiveMayRestUnderThumb,
  mayAuthor,
} from "../src/lib/mobile-nav.ts";

// Scenario: Propuesta de autoría en el móvil
test("the companion does not author, and says so in a way a test can hold", () => {
  assert.equal(mayAuthor(), false);
});

test("there are four destinations and a fifth needs an amendment, not an afternoon", () => {
  assert.equal(DESTINATIONS.length, 4);
  assert.deepEqual(
    DESTINATIONS.map((d) => d.id),
    ["sessions", "permissions", "review", "settings"],
  );
  // Directing is not a destination: it is something done to a session you are
  // looking at, not a place to go. Its absence here is deliberate.
  assert.ok(!DESTINATIONS.some((d) => d.id === ("direct" as never)));
});

test("every destination's label is a message key and never text", () => {
  for (const destination of DESTINATIONS) {
    assert.match(
      destination.label,
      /^mobile\.nav\./,
      `${destination.id} must label itself from the catalogue`,
    );
  }
});

test("the companion touch target is at least 48 CSS pixels", () => {
  assert.equal(TOUCH_MIN_PX, 48);
});

test("a destructive action never rests under the thumb", () => {
  // Fixed by the mock-up before the app existed: on a phone the risk is the
  // thumb.
  assert.equal(destructiveMayRestUnderThumb(), false);
});

// The two boundaries the review screen rests on, asserted against the source
// because they are rules about what is ABSENT — and absence is what quietly
// stops being true when somebody adds a field.
test("the review screen adopts with confirmation and offers nowhere to type", async () => {
  const { readFile } = await import("node:fs/promises");
  const mobile = await readFile(
    new URL("../src/Mobile.svelte", import.meta.url),
    "utf8",
  );

  // Scenario: Adopción de un archivo de un competidor desde el móvil
  const adopt = mobile.slice(mobile.indexOf("async function adopt("));
  const body = adopt.slice(0, adopt.indexOf("\n  }"));
  assert.ok(
    body.includes("confirm: true"),
    "the daemon's own gate is asked for explicitly",
  );
  assert.ok(
    mobile.includes("<ConfirmDialog") && mobile.includes("mobile.review.adopt.ask"),
    "and the surface asks first, in its own words",
  );

  // Scenario: Propuesta de autoría en el móvil
  // Two text fields in the whole companion, and each is named: the composer,
  // which carries an instruction for the agent, and the destination, which is
  // a place to go. Neither is content for a file (companero-que-conecta D7).
  const inputs = mobile.match(/<textarea|<input/g) ?? [];
  assert.equal(
    inputs.length,
    2,
    `the companion has exactly two text fields, the composer and the destination: found ${inputs.length}`,
  );
  assert.ok(
    mobile.includes("mobile.direct.placeholder"),
    "one is the composer",
  );
  assert.ok(
    mobile.includes("mobile.pair.placeholder"),
    "and the other is the destination",
  );
  // Scenario: La clave se ve y se copia sin conexión
  // Code shapes, not words: a comment that explains the rule must not trip it.
  assert.ok(
    !/type="password"|privateKey|<input[^>]*type="(?!text")/.test(mobile),
    "and no field anywhere takes a private key",
  );
});

// What the emulator smoke found (companero-que-conecta 4.3): the dialer quoted
// the two host keys in its words, the line could not break, and the whole page
// grew past the screen — after which nothing on it wrapped either. The rule is
// held against the source because it is about a class and a style, and a
// style is what quietly goes missing in a refactor.
test("the dialer's words wrap on a phone, even when they quote a key", async () => {
  const { readFile } = await import("node:fs/promises");
  const mobile = await readFile(
    new URL("../src/Mobile.svelte", import.meta.url),
    "utf8",
  );
  const details = mobile.match(/<p class="[^"]*">\{paired\.detail\}<\/p>/g) ?? [];
  assert.equal(
    details.length,
    2,
    "the connecting and the refused screens each show the dialer's words",
  );
  for (const line of details) {
    assert.ok(/class="[^"]*\bdetail\b[^"]*"/.test(line), `${line} carries the wrapping class`);
  }
  const rule = mobile.slice(mobile.indexOf("\n  .detail {"));
  assert.ok(
    rule.slice(0, rule.indexOf("}")).includes("overflow-wrap: anywhere"),
    "and the class breaks anywhere",
  );
});
