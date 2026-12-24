// SPDX-License-Identifier: Apache-2.0
// Every notice has a life, whatever its consequence, and the person chooses how
// long. The rule replaced one that kept a warning or an error until somebody
// closed it, so each term is executed rather than reviewed (avisos-que-se-van).

import assert from "node:assert/strict";
import test from "node:test";
import { get } from "svelte/store";

import {
  DEFAULT_LIFE_S,
  NOTICE_TTL_MS,
  dismissNotice,
  holdNotices,
  lifeOf,
  notices,
  notify,
  pinNotice,
  pushNotice,
  releaseNotices,
  resetNotices,
  setNoticeLife,
  tray,
} from "../src/lib/notices.ts";

const LIFE_MS = DEFAULT_LIFE_S * 1000;

// Scenario: El error también se va
test("an error leaves the corner when its life is over, like any other notice", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  resetNotices();

  pushNotice("la operación falló", "danger");
  pushNotice("permiso vencido: denegado por plazo", "expired");
  pushNotice("no caben más pestañas", "warn");
  assert.equal(get(notices).length, 3);

  t.mock.timers.tick(LIFE_MS - 1);
  assert.equal(get(notices).length, 3, "none leaves early");
  t.mock.timers.tick(2);
  assert.equal(get(notices).length, 0, "and none stays for being an error");
  assert.equal(get(tray).length, 3, "what left is still in the tray");
});

// Scenario: La vida se elige
test("a notice that confirms nothing lasts the life the person chose", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  for (const seconds of [10, 15, 20]) {
    resetNotices();
    setNoticeLife(seconds);
    pushNotice("la operación falló", "danger");
    t.mock.timers.tick(seconds * 1000 - 1);
    assert.equal(get(notices).length, 1, `${seconds} s: still there a moment before`);
    t.mock.timers.tick(2);
    assert.equal(get(notices).length, 0, `${seconds} s: gone a moment after`);
  }
  // Anything that is not one of the lives is the default, never "no life".
  resetNotices();
  setNoticeLife(7);
  assert.equal(lifeOf("danger"), LIFE_MS);
  setNoticeLife(null);
  assert.equal(lifeOf("danger"), LIFE_MS);
});

test("the life rules from the next notice on", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  resetNotices();

  pushNotice("la primera", "warn");
  setNoticeLife(20);
  pushNotice("la segunda", "warn");

  t.mock.timers.tick(LIFE_MS + 1);
  assert.deepEqual(
    get(notices).map((n) => n.text),
    ["la segunda"],
    "the one already in the corner kept the clock it was given",
  );
  t.mock.timers.tick(10_000);
  assert.equal(get(notices).length, 0);
});

// Scenario: Quien lo necesita quita el límite
test("with the life switched off a notice stays until the person closes it", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  resetNotices();
  setNoticeLife(0);

  pushNotice("la operación falló", "danger");
  notify({ kind: "turn", text: "terminó su turno", target: { type: "session", sessionId: "s1" } });
  t.mock.timers.tick(LIFE_MS * 100);
  assert.equal(get(notices).length, 2, "no clock exists that could reach them");

  // Leaving the region after a hover must not mint a clock either.
  holdNotices();
  releaseNotices();
  t.mock.timers.tick(LIFE_MS * 100);
  assert.equal(get(notices).length, 2);

  dismissNotice(get(notices)[0].id);
  assert.equal(get(notices).length, 1, "a gesture is what retires them");
});

test("a confirmation keeps its short, fixed term whatever the life", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  for (const seconds of [10, 20, 0]) {
    resetNotices();
    setNoticeLife(seconds);
    pushNotice("copiado", "info");
    t.mock.timers.tick(NOTICE_TTL_MS - 1);
    assert.equal(get(notices).length, 1, "it does not leave early");
    t.mock.timers.tick(2);
    assert.equal(get(notices).length, 0, `life ${seconds}: it leaves at six seconds`);
  }

  // The control still works before the clock runs out, and cancels the timer so
  // nothing later tries to retire an id that is already gone.
  pushNotice("otra confirmación", "info");
  dismissNotice(get(notices)[0].id);
  assert.equal(get(notices).length, 0);
  t.mock.timers.tick(NOTICE_TTL_MS * 2);
  assert.equal(get(notices).length, 0);
});

// Scenario: Nada desaparece bajo la mano que iba a leerlo
test("a hand on one notice stops the clock of every visible one, and leaving restarts them", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  resetNotices();

  pushNotice("la operación falló", "danger");
  pushNotice("copiado", "info");
  t.mock.timers.tick(NOTICE_TTL_MS - 100);

  holdNotices();
  // Held: however long the pointer stays, they all stay.
  t.mock.timers.tick(LIFE_MS * 5);
  assert.equal(get(notices).length, 2, "nothing moves under the hand");

  // One that arrives meanwhile waits too: it would leave under the same hand.
  pushNotice("otra cosa falló", "danger");
  t.mock.timers.tick(LIFE_MS * 5);
  assert.equal(get(notices).length, 3);

  // Leaving RESTARTS rather than resumes, each one with its own term.
  releaseNotices();
  t.mock.timers.tick(NOTICE_TTL_MS - 1);
  assert.equal(get(notices).length, 3, "the clocks started over, not resumed");
  t.mock.timers.tick(2);
  assert.equal(get(notices).length, 2, "the confirmation leaves at its own term");
  t.mock.timers.tick(LIFE_MS - NOTICE_TTL_MS);
  assert.equal(get(notices).length, 0);
});

// Scenario: El mismo error dos veces es una línea
test("a notice that repeats another renews it and adds no line", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout", "Date"] });
  resetNotices();

  pushNotice("no se pudo guardar", "danger");
  const [first] = get(notices);
  pushNotice("otra cosa falló", "danger");
  t.mock.timers.tick(5000);
  pushNotice("no se pudo guardar", "danger");

  assert.equal(get(notices).length, 2, "two facts, two lines");
  const last = get(notices)[1];
  assert.equal(last.id, first.id, "the same line, back at the front");
  assert.equal(last.at - first.at, 5000, "with the hour of the last time");
  assert.equal(get(tray).length, 2, "and one line in the tray too");

  // The same words with another consequence are another notice.
  pushNotice("no se pudo guardar", "info");
  assert.equal(get(notices).length, 3);

  // Renewed, it lasts its whole life again.
  t.mock.timers.tick(LIFE_MS - 1);
  assert.ok(get(notices).some((n) => n.id === first.id), "its clock started over");
});

test("the class and the session are what make two notices the same one", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  resetNotices();
  const session = (sessionId: string) => ({ type: "session" as const, sessionId });

  for (let count = 1; count <= 12; count += 1) {
    notify({ kind: "waiting", text: `espera · ${count}`, count, target: session("s1") });
  }
  assert.equal(get(notices).length, 1, "twelve of one session are one notice");
  assert.equal(get(notices)[0].count, 12, "with its count");
  assert.equal(get(notices)[0].text, "espera · 12", "and the words of the last one");

  // Another session, or another class about the same one, is another notice.
  notify({ kind: "waiting", text: "espera", target: session("s2") });
  notify({ kind: "turn", text: "terminó", target: session("s1") });
  assert.equal(get(notices).length, 3);
});

test("renewing a notice restarts its clock, unless someone is reading it", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  resetNotices();

  pushNotice("copiado", "info");
  t.mock.timers.tick(NOTICE_TTL_MS - 1);
  pushNotice("copiado", "info");
  t.mock.timers.tick(NOTICE_TTL_MS - 1);
  assert.equal(get(notices).length, 1, "it lasts its whole time again");

  holdNotices();
  pushNotice("copiado", "info");
  t.mock.timers.tick(NOTICE_TTL_MS * 5);
  assert.equal(get(notices).length, 1, "the hand reading it still holds it");
});

test("the clock tells whoever raised the notice that it left on its own", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  resetNotices();
  let expired = 0;

  const id = notify({ kind: "update", text: "hay versiones nuevas", onExpire: () => (expired += 1) });
  dismissNotice(id);
  t.mock.timers.tick(LIFE_MS * 2);
  assert.equal(expired, 0, "a gesture is not the clock");

  notify({ kind: "update", text: "hay versiones nuevas", onExpire: () => (expired += 1) });
  t.mock.timers.tick(LIFE_MS + 1);
  assert.equal(expired, 1, "the clock is");
});

test("a notice that something still running keeps stays, and gets its clock back afterwards", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  resetNotices();
  let expired = 0;

  notify({ kind: "update", key: "update", text: "hay versiones nuevas", onExpire: () => (expired += 1) });
  t.mock.timers.tick(LIFE_MS - 1);
  // An update starts from the card a moment before its life ends.
  pinNotice("update", true);
  t.mock.timers.tick(LIFE_MS * 10);
  assert.equal(get(notices).length, 1, "it stays to say how the update ended");
  assert.equal(expired, 0);

  // A hand that comes and goes does not give it a clock while it is kept.
  holdNotices();
  releaseNotices();
  t.mock.timers.tick(LIFE_MS * 10);
  assert.equal(get(notices).length, 1);

  pinNotice("update", false);
  t.mock.timers.tick(LIFE_MS - 1);
  assert.equal(get(notices).length, 1, "its whole life again, from when it was let go");
  t.mock.timers.tick(2);
  assert.equal(get(notices).length, 0);
  assert.equal(expired, 1);
});
