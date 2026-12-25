// SPDX-License-Identifier: Apache-2.0
// What the popup outside the window shows: one notice per session, three at
// most, with the same life and the same pause as the ones inside.

import assert from "node:assert/strict";
import test from "node:test";
import { get } from "svelte/store";

import { DEFAULT_LIFE_S, notices, outside, resetNotices } from "../src/lib/notices.ts";
import { popupSheet, type PopupWords } from "../src/lib/popup-sheet.ts";

const words: PopupWords = {
  app: "Meltemi",
  label: "Avisos",
  close: "Cerrar aviso",
  go: (kind) => (kind === "waiting" ? "Ir a responder" : "Abrir"),
  more: (count) => `+${count} más`,
};
const look = { lang: "es", theme: "dark" as const };
const session = (sessionId: string) => ({ type: "session" as const, sessionId, ask: true });
const sheet = () => popupSheet(get(outside.notices), words, look);

// Scenario: Doce permisos, una ventana
test("twelve permissions of one session are one card of the popup, with its count", () => {
  resetNotices();
  for (let count = 1; count <= 12; count += 1) {
    outside.notify({
      kind: "waiting",
      text: "Claude Code espera tu decisión",
      detail: `Scheduled · ${count} permisos`,
      count,
      target: session("s1"),
    });
  }
  const shown = sheet();
  assert.equal(shown.cards.length, 1, "one card, not twelve");
  assert.equal(shown.cards[0].body, "Scheduled · 12 permisos");
  assert.equal(shown.cards[0].go, "Ir a responder");
  assert.equal(shown.more, null);
  assert.equal(get(notices).length, 0, "and it is another board than the one inside the window");
});

test("the popup shows three notices at most and counts the rest", () => {
  resetNotices();
  for (const id of ["s1", "s2", "s3", "s4", "s5"]) {
    outside.notify({ kind: "turn", text: `Codex terminó su turno (${id})`, target: session(id) });
  }
  const shown = sheet();
  assert.deepEqual(
    shown.cards.map((card) => card.title),
    ["Codex terminó su turno (s5)", "Codex terminó su turno (s4)", "Codex terminó su turno (s3)"],
    "the most recent first",
  );
  assert.equal(shown.more, "+2 más");
});

// Scenario: Se cierra sola
test("a card of the popup lasts what a notice lasts, and a hand on it stops the clock", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  resetNotices();
  const life = DEFAULT_LIFE_S * 1000;

  outside.notify({ kind: "waiting", text: "Claude Code espera tu decisión", target: session("s1") });
  t.mock.timers.tick(life - 1);
  assert.equal(sheet().cards.length, 1);
  // The pointer rests on the popup a moment before the life ends.
  outside.holdNotices();
  t.mock.timers.tick(life * 5);
  assert.equal(sheet().cards.length, 1, "nothing leaves under the pointer");
  outside.releaseNotices();
  t.mock.timers.tick(life + 1);
  assert.equal(sheet().cards.length, 0, "ten seconds with nobody on it, and the popup has nothing to show");
});

test("the sheet carries words and never a way to decide", () => {
  resetNotices();
  outside.notify({ kind: "waiting", text: "Claude Code espera tu decisión", detail: "Scheduled · 1 permiso", target: session("s1") });
  outside.notify({ kind: "failed", text: "Codex se detuvo", detail: "meltemi-ide" });
  const shown = sheet();
  assert.equal(shown.app, "Meltemi");
  assert.equal(shown.cards[0].go, null, "a notice that names nothing leads nowhere");
  // A card is a title, a line and where it leads: there is no field for an answer.
  assert.deepEqual(Object.keys(shown.cards[1]).sort(), ["body", "go", "id", "kind", "title", "tone"]);
});
