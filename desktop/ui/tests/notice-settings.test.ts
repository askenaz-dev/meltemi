// SPDX-License-Identifier: Apache-2.0
// What the person chose about the notices, and what a state file from before
// the choice existed means.

import assert from "node:assert/strict";
import test from "node:test";

import { classOn, noticeSettings, toggledOff } from "../src/lib/notice-settings.ts";

test("nothing chosen is the bottom right corner, ten seconds, Meltemi's popup and every class on", () => {
  const settings = noticeSettings({});
  assert.equal(settings.corner, "bottom");
  assert.equal(settings.life, 10);
  assert.equal(settings.medium, "popup");
  assert.equal(settings.off.size, 0);
});

// Scenario: La elección vuelve al arrancar
test("what was chosen is what is read back, as the state file keeps it", () => {
  // The state as the host returns it after a restart: plain JSON.
  const saved = JSON.parse(
    JSON.stringify({ noticeCorner: "top", noticeLife: 20, noticeMedium: "system", noticeOff: ["turn"] }),
  );
  const settings = noticeSettings(saved);
  assert.equal(settings.corner, "top");
  assert.equal(settings.life, 20, "the life chosen is the life of the next run");
  assert.equal(settings.medium, "system");
  assert.deepEqual([...settings.off], ["turn"]);

  // "Until I close it" is a life like the others, not the absence of one.
  assert.equal(noticeSettings({ noticeLife: 0 }).life, 0);
});

test("a state written before these fields existed keeps what its only switch said", () => {
  assert.equal(noticeSettings({ noticesEnabled: false }).medium, "none", "off stays off");
  assert.equal(noticeSettings({ noticesEnabled: true }).medium, "popup");
  // Once a medium was chosen, it is what counts.
  assert.equal(noticeSettings({ noticesEnabled: false, noticeMedium: "system" }).medium, "system");
});

test("a value nobody could have chosen is the default, never a broken surface", () => {
  const settings = noticeSettings({
    noticeCorner: "left",
    noticeLife: 7,
    noticeMedium: "carrier-pigeon",
    noticeOff: ["waiting", "everything"],
  });
  assert.equal(settings.corner, "bottom");
  assert.equal(settings.life, 10);
  assert.equal(settings.medium, "popup");
  assert.deepEqual([...settings.off], ["waiting"]);
});

// Scenario: Una clase apagada no avisa
test("a class switched off says nothing, and the others keep saying it", () => {
  const settings = noticeSettings({ noticeOff: ["turn"] });
  assert.equal(classOn(settings, "turn", "outside"), false);
  assert.equal(classOn(settings, "turn", "inside"), false);
  assert.equal(classOn(settings, "waiting", "outside"), true, "a permission that waits still does");
  assert.equal(classOn(settings, "failed", "outside"), true);
});

test("that something waits cannot be switched off inside the window, only outside", () => {
  const settings = noticeSettings({ noticeOff: ["waiting"] });
  assert.equal(classOn(settings, "waiting", "inside"), true);
  assert.equal(classOn(settings, "waiting", "outside"), false);
});

// Scenario: El aviso se puede apagar
test("with no medium nothing is said outside, whatever the classes say", () => {
  const settings = noticeSettings({ noticeMedium: "none" });
  for (const cls of ["waiting", "turn", "failed"] as const) {
    assert.equal(classOn(settings, cls, "outside"), false);
  }
  // Inside the window is another matter: the corner keeps its own rule.
  assert.equal(classOn(settings, "turn", "inside"), true);
});

test("flipping one switch leaves the others as they were", () => {
  const off = noticeSettings({ noticeOff: ["turn"] }).off;
  assert.deepEqual(toggledOff(off, "failed", false), ["turn", "failed"]);
  assert.deepEqual(toggledOff(off, "turn", true), []);
  assert.deepEqual(toggledOff(off, "turn", false), ["turn"]);
});
