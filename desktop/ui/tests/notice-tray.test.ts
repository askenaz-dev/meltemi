// SPDX-License-Identifier: Apache-2.0
// What left the corner stays in the tray, and a failure or something lost stays
// unseen until somebody looks. It is what keeps the obligation the old rule
// served —nothing of that kind is discarded silently— now that everything leaves
// by itself (avisos-que-se-van D4).

import assert from "node:assert/strict";
import test from "node:test";
import { get } from "svelte/store";

import {
  DEFAULT_LIFE_S,
  NOTICE_TTL_MS,
  TRAY_CAP,
  clearSeen,
  closeTray,
  dismissNotice,
  notices,
  notify,
  openTray,
  pushNotice,
  resetNotices,
  tray,
  trayFresh,
  trayOpen,
  unseenCount,
  visitSession,
  withdrawNotice,
} from "../src/lib/notices.ts";

const LIFE_MS = DEFAULT_LIFE_S * 1000;
const session = (sessionId: string) => ({ type: "session" as const, sessionId });

// Scenario: El aviso que se fue sigue en la bandeja
test("an error that left the corner is listed unseen, and the status bar counts it", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  resetNotices();

  pushNotice("la operación falló", "danger");
  assert.equal(get(unseenCount), 0, "while it is in the corner there is nothing to count");

  t.mock.timers.tick(LIFE_MS + 1);
  assert.equal(get(notices).length, 0, "it left the corner");
  const [kept] = get(tray);
  assert.equal(kept.text, "la operación falló");
  assert.equal(kept.live, false);
  assert.equal(kept.seen, false, "nobody saw it leave");
  assert.equal(get(unseenCount), 1);
});

test("what waits, what was lost and what failed stay unseen; the rest is seen by leaving", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  resetNotices();

  notify({ kind: "waiting", text: "espera tu decisión", target: session("s1") });
  notify({ kind: "failed", text: "se detuvo", target: session("s2") });
  pushNotice("venció un permiso", "expired");
  pushNotice("no caben más pestañas", "warn");
  pushNotice("no se pudo guardar", "danger");
  notify({ kind: "turn", text: "terminó su turno", target: session("s3") });
  pushNotice("copiado", "info");

  t.mock.timers.tick(LIFE_MS + 1);
  const unseen = get(tray)
    .filter((n) => !n.seen)
    .map((n) => n.kind)
    .sort();
  assert.deepEqual(unseen, ["danger", "expired", "failed", "waiting", "warn"]);
  assert.equal(get(unseenCount), 5);
});

test("closing a notice is a look, and so is going where it leads", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  resetNotices();

  pushNotice("no se pudo guardar", "danger");
  dismissNotice(get(notices)[0].id);
  assert.equal(get(tray)[0].seen, true, "the person closed it with their own hand");
  assert.equal(get(unseenCount), 0);

  // A session's failure left the corner unseen; opening that session sees it.
  notify({ kind: "failed", text: "se detuvo", target: session("s1") });
  notify({ kind: "expired", text: "venció un permiso", target: session("s1") });
  t.mock.timers.tick(LIFE_MS + 1);
  assert.equal(get(unseenCount), 2);
  visitSession("s1");
  assert.equal(get(unseenCount), 0, "visiting what they name is seeing them");
});

test("going to a session takes its notices out of the corner, except what was lost", () => {
  resetNotices();
  notify({ kind: "waiting", text: "espera tu decisión", target: session("s1") });
  notify({ kind: "turn", text: "terminó su turno", target: session("s1") });
  notify({ kind: "expired", text: "venció un permiso", target: session("s1") });
  notify({ kind: "waiting", text: "espera tu decisión", target: session("s2") });

  visitSession("s1");
  assert.deepEqual(
    get(notices).map((n) => `${n.kind}:${n.key}`),
    ["expired:expired:s1", "waiting:waiting:s2"],
    "the conversation already says the rest; another session keeps its own",
  );
  assert.ok(get(tray).filter((n) => n.target?.type === "session" && n.target.sessionId === "s1").every((n) => n.seen));
});

// Scenario: Abrir la bandeja lo da por visto
test("opening the tray leaves the count of unseen at zero", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  resetNotices();

  pushNotice("la operación falló", "danger");
  pushNotice("venció un permiso", "expired");
  t.mock.timers.tick(LIFE_MS + 1);
  assert.equal(get(unseenCount), 2);

  openTray();
  assert.equal(get(trayOpen), true);
  assert.equal(get(unseenCount), 0);
  // While it stays open the tray can still tell which ones were new.
  assert.equal(get(trayFresh).size, 2);

  closeTray();
  assert.equal(get(trayFresh).size, 0);
  assert.equal(get(unseenCount), 0, "seen stays seen");
});

// Scenario: Vaciar no borra lo que nadie vio
test("emptying the seen ones keeps what arrived since the tray was closed", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  resetNotices();

  // The tray was closed with unseen notices in it.
  pushNotice("la primera falló", "danger");
  t.mock.timers.tick(LIFE_MS + 1);
  openTray();
  closeTray();

  // Another one arrives, and nobody opens it.
  pushNotice("la segunda falló", "danger");
  t.mock.timers.tick(LIFE_MS + 1);
  assert.equal(get(unseenCount), 1);

  // Emptying needs the tray open, and opening it is not reading the new one.
  openTray();
  clearSeen();
  assert.deepEqual(
    get(tray).map((n) => n.text),
    ["la segunda falló"],
    "the one seen before went; the new one is still there",
  );

  // Once the tray was closed over it, it is a seen one like any other.
  closeTray();
  openTray();
  clearSeen();
  assert.equal(get(tray).length, 0);
});

test("the tray lists the run, the most recent first, and no more than its cap", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout", "Date"] });
  resetNotices();

  for (let n = 1; n <= TRAY_CAP + 5; n += 1) {
    pushNotice(`confirmación ${n}`, "info");
    t.mock.timers.tick(NOTICE_TTL_MS + 1);
  }
  const all = get(tray);
  assert.equal(all.length, TRAY_CAP);
  assert.equal(all[0].text, `confirmación ${TRAY_CAP + 5}`, "the most recent is first");
  assert.equal(all[all.length - 1].text, "confirmación 6", "the oldest went");
  assert.ok(all.every((n, at) => at === 0 || all[at - 1].at >= n.at));
});

test("over the cap, what was seen goes before what nobody saw", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  resetNotices();

  // The oldest entry is an error nobody saw; everything after it was seen.
  pushNotice("un error que nadie vio", "danger");
  t.mock.timers.tick(LIFE_MS + 1);
  for (let n = 1; n <= TRAY_CAP; n += 1) {
    pushNotice(`confirmación ${n}`, "info");
    t.mock.timers.tick(NOTICE_TTL_MS + 1);
  }
  const all = get(tray);
  assert.equal(all.length, TRAY_CAP);
  assert.ok(
    all.some((n) => n.text === "un error que nadie vio"),
    "the cap did not take the unseen error while there was something seen to take",
  );
});

test("a notice that stopped being true is taken back without a gesture", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  resetNotices();

  notify({ kind: "waiting", text: "espera tu decisión", target: session("s1") });
  withdrawNotice("waiting:s1");
  assert.equal(get(notices).length, 0, "what waited was decided somewhere else");
  assert.equal(get(unseenCount), 0, "and there is nothing left to see about it");

  // The same for one that had already left the corner unseen.
  notify({ kind: "waiting", text: "espera tu decisión", target: session("s2") });
  t.mock.timers.tick(LIFE_MS + 1);
  assert.equal(get(unseenCount), 1);
  withdrawNotice("waiting:s2");
  assert.equal(get(unseenCount), 0);
});

test("a notice that arrives with the tray open is listed there as new", () => {
  resetNotices();
  openTray();
  pushNotice("la operación falló", "danger");
  const [arrived] = get(tray);
  assert.equal(arrived.seen, true, "the person is looking at the list it landed in");
  assert.ok(get(trayFresh).has(arrived.id), "and it is told apart while the tray stays open");
});
