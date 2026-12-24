// SPDX-License-Identifier: Apache-2.0
// Where the notices float: never over where one writes or decides.

import assert from "node:assert/strict";
import test from "node:test";

import { MIN_BAND_PX, freeBands, placeRegion, sharesColumn } from "../src/lib/notice-place.ts";

// Between a top bar that ends at 88 and a status bar that starts at 780.
const FRAME = { top: 88, bottom: 780 };
const GAP = 8;

// Scenario: Abajo a la derecha no tapa el compositor
test("in the bottom corner the region ends above the composer, never over it", () => {
  const composer = { top: 640, bottom: 772 };
  const band = placeRegion("bottom", FRAME, [composer], GAP);
  assert.ok(band);
  assert.equal(band.bottom, composer.top - GAP, "its lower edge is the composer's upper one");
  assert.ok(band.top >= FRAME.top, "and it never climbs over the top bar");

  // A composer that grew because a permission is asked in it takes the region up
  // with it: the options of the question are inside the composer.
  const asking = { top: 420, bottom: 772 };
  const above = placeRegion("bottom", FRAME, [asking], GAP);
  assert.equal(above?.bottom, asking.top - GAP);
});

test("a view with no composer anchors the region to the status bar", () => {
  const band = placeRegion("bottom", FRAME, [], GAP);
  assert.deepEqual(band, { top: FRAME.top + GAP, bottom: FRAME.bottom - GAP });
});

test("in the top corner the region hangs under the top bar and stops at what it would cover", () => {
  const composer = { top: 300, bottom: 460 };
  const band = placeRegion("top", FRAME, [composer], GAP);
  assert.deepEqual(band, { top: FRAME.top + GAP, bottom: composer.top - GAP });
});

test("a question listed in the view is stepped over, and the nearest free room is taken", () => {
  // The tray of permissions: one question low in the column, another higher.
  const asks = [
    { top: 560, bottom: 772 },
    { top: 200, bottom: 380 },
  ];
  const bottom = placeRegion("bottom", FRAME, asks, GAP);
  assert.deepEqual(bottom, { top: 388, bottom: 552 }, "between the two, nearest to the corner");
  const top = placeRegion("top", FRAME, asks, GAP);
  assert.deepEqual(top, { top: 96, bottom: 192 });
});

test("with no room left the region is not shown at all", () => {
  const everything = [{ top: 90, bottom: 778 }];
  assert.equal(placeRegion("bottom", FRAME, everything, GAP), null);
  // A sliver is not room: a notice cut to a line is a notice nobody reads.
  const sliver = [{ top: FRAME.top + GAP + MIN_BAND_PX - 1 + GAP, bottom: 778 }];
  assert.equal(placeRegion("top", FRAME, sliver, GAP), null);
});

test("free stretches are what the obstacles leave, merged where they touch", () => {
  const bands = freeBands(
    { top: 0, bottom: 100 },
    [
      { top: 20, bottom: 40 },
      { top: 35, bottom: 50 },
      { top: 120, bottom: 140 },
    ],
    0,
  );
  assert.deepEqual(bands, [
    { top: 0, bottom: 20 },
    { top: 50, bottom: 100 },
  ]);
});

test("an obstacle beside the column is no obstacle", () => {
  const column = { left: 900, right: 1260 };
  assert.equal(sharesColumn(column, { left: 300, right: 880 }), false);
  assert.equal(sharesColumn(column, { left: 300, right: 901 }), true);
});
