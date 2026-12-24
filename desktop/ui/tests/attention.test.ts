// SPDX-License-Identifier: Apache-2.0
import { strict as assert } from "node:assert";
import { test } from "node:test";

import { get } from "svelte/store";

import {
  decide,
  isNew,
  sessionMoment,
  waitingBySession,
  waitingTransitions,
} from "../src/lib/attention.ts";
import { amendNotice, notices, notify, resetNotices, withdrawNotice } from "../src/lib/notices.ts";

const translate = (key: string, vars: Record<string, string> = {}) =>
  Object.entries(vars).reduce((out, [k, v]) => out.replaceAll(`{${k}}`, v), key);

const base = { focused: false, last: null, enabled: true, translate };

// Scenario: Con la ventana al frente no se pide atención
test("with the window in front nothing is raised: the tray already is the notice", () => {
  const out = decide({ reason: "permission", count: 1 }, { ...base, focused: true });
  assert.equal(out.notice, null);
  // The title still says what waits: it is read from the taskbar either way.
  assert.match(out.title, /window\.title\.pending/);
});

// Scenario: Se pide atención cuando un permiso queda esperando
test("a waiting permission is raised when the window is behind", () => {
  const out = decide({ reason: "permission", count: 1 }, base);
  assert.ok(out.notice);
  assert.match(out.notice!.title, /attention\.permission/);
});

// Scenario: Una compuerta que espera pide atención
// Scenario: Una sesión que termina pide atención
test("a gate and a session end are raised too, not only permissions", () => {
  for (const reason of ["gate", "session"] as const) {
    const out = decide({ reason, count: 1, subject: "x" }, base);
    assert.ok(out.notice, `${reason} deserves the same treatment`);
  }
});

// Scenario: Lo mismo no se pide dos veces
test("the same moment is not announced twice", () => {
  const moment = { reason: "permission" as const, count: 2 };
  const first = decide(moment, base);
  assert.ok(first.notice);
  const again = decide(moment, { ...base, last: { reason: "permission", count: 2 } });
  assert.equal(again.notice, null, "a repaint must not ring again");
});

test("a burst becomes one moment with a count, not one notice each", () => {
  // Two arriving at once is a different moment from one; three is different
  // again. What never happens is one notice per repaint of the same number.
  assert.equal(isNew({ reason: "permission", count: 2 }, { reason: "permission", count: 1 }), true);
  assert.equal(isNew({ reason: "permission", count: 2 }, { reason: "permission", count: 2 }), false);
});

test("nothing waiting is not a moment", () => {
  const out = decide({ reason: "permission", count: 0 }, base);
  assert.equal(out.notice, null);
  assert.match(out.title, /window\.title$/);
});

// Scenario: El aviso se puede apagar
test("switched off, nothing is raised and the title still tells the truth", () => {
  const out = decide({ reason: "permission", count: 3 }, { ...base, enabled: false });
  assert.equal(out.notice, null);
  assert.match(out.title, /window\.title\.pending/);
});

// Scenario: El motivo viaja, el contenido no
test("no turn text ever leaves the window", () => {
  const secret = "el token es sk-live-abcdef y la clave del cliente";
  const out = decide(
    { reason: "session", count: 1, subject: secret },
    base,
  );
  // The subject is the surface's own — a change name, a session title — and the
  // caller is what must never hand it prose. Pinned here so the shape of the
  // contract stays visible: the module has no access to turn text at all.
  assert.equal(out.notice!.body, secret);
  assert.ok(!out.title.includes(secret), "the window title never carries a subject");
});

// ---- inside the window: one notice per session --------------------------------

/** The corner as the surface drives it: each change of the queue, applied. */
function corner(viewed: string | null) {
  let before = new Map<string, number>();
  return (queue: { sessionId: string; expired?: boolean }[]) => {
    const now = waitingBySession(queue);
    const change = waitingTransitions(before, now, viewed);
    before = now;
    for (const { sessionId, count } of change.raise) {
      notify({ kind: "waiting", text: "espera tu decisión", count, target: { type: "session", sessionId } });
    }
    for (const { sessionId, count } of change.amend) amendNotice(`waiting:${sessionId}`, { count });
    for (const sessionId of change.withdraw) withdrawNotice(`waiting:${sessionId}`);
    return change;
  };
}
const requests = (sessionId: string, n: number) =>
  Array.from({ length: n }, () => ({ sessionId, expired: false }));

// Scenario: Doce permisos fuera de la vista son un aviso
test("twelve permissions of a session that is not in view are one notice, with its count", () => {
  resetNotices();
  const apply = corner("the-one-in-front");
  for (let n = 1; n <= 12; n += 1) apply(requests("s1", n));

  const live = get(notices);
  assert.equal(live.length, 1, "one notice, not twelve");
  assert.equal(live[0].count, 12);
  assert.deepEqual(live[0].target, { type: "session", sessionId: "s1" });

  // Another session that asks has a notice of its own.
  apply([...requests("s1", 12), ...requests("s2", 1)]);
  assert.equal(get(notices).length, 2);
});

// Scenario: Doce permisos no apilan nada
test("a session in view gets no notice for what it asks: the question is in its composer", () => {
  resetNotices();
  const apply = corner("s1");
  for (let n = 1; n <= 12; n += 1) apply(requests("s1", n));
  // Decided one by one, with the session still in front.
  for (let n = 11; n >= 0; n -= 1) apply(requests("s1", n));
  assert.equal(get(notices).length, 0);
});

test("the same queue read twice raises nothing, and a count that goes down is not news", () => {
  resetNotices();
  const apply = corner(null);
  apply(requests("s1", 3));
  const [first] = get(notices);

  // A repaint: the bridge reports the same queue again.
  const repaint = apply(requests("s1", 3));
  assert.deepEqual(repaint, { raise: [], amend: [], withdraw: [] });

  // One was decided somewhere else: the count changes where it is.
  const fewer = apply(requests("s1", 2));
  assert.deepEqual(fewer.amend, [{ sessionId: "s1", count: 2 }]);
  assert.equal(get(notices)[0].count, 2);
  assert.equal(get(notices)[0].at, first.at, "it did not come back to the front");

  // The last one was decided: nothing waits, and the notice is taken back.
  const none = apply([]);
  assert.deepEqual(none.withdraw, ["s1"]);
  assert.equal(get(notices).length, 0);
});

test("a request that expired waits for nobody", () => {
  const counts = waitingBySession([
    { sessionId: "s1", expired: true },
    { sessionId: "s1", expired: false },
    { sessionId: "s2", expired: true },
  ]);
  assert.deepEqual([...counts], [["s1", 1]]);
});

// ---- a turn that finishes -------------------------------------------------------

// Scenario: Un turno que termina pide atención
test("a turn that finishes is raised when the window is behind, naming who finished", () => {
  const out = decide(
    { reason: "turn", count: 1, sessionId: "s1", who: "Codex", subject: "meltemi-ide" },
    base,
  );
  assert.ok(out.notice);
  assert.match(out.notice!.title, /attention\.turn/);
  assert.equal(out.notice!.body, "meltemi-ide", "the project, never what was asked or answered");
  // The window title counts what waits for a decision, and a finished turn is not that.
  assert.match(decide({ reason: "turn", count: 1 }, { ...base, pending: 0 }).title, /window\.title$/);
  assert.match(decide({ reason: "turn", count: 1 }, { ...base, pending: 3 }).title, /window\.title\.pending/);
});

// Scenario: Un turno que termina fuera de la vista avisa
test("a turn finished when a session that worked comes to wait for the next instruction", () => {
  assert.equal(sessionMoment("active", "waiting_instruction"), "turn");
  // A question was answered by the agent's own rules, and the turn ended.
  assert.equal(sessionMoment("waiting_permission", "waiting_instruction"), "turn");
});

test("a session that starts waiting, or says again where it stands, finished nothing", () => {
  assert.equal(sessionMoment("starting", "waiting_instruction"), null);
  assert.equal(sessionMoment("waiting_instruction", "waiting_instruction"), null, "a repaint");
  assert.equal(sessionMoment(undefined, "waiting_instruction"), null, "a session just met");
  assert.equal(sessionMoment("waiting_instruction", "active"), null, "a turn that starts");
  assert.equal(sessionMoment("active", "waiting_permission"), null, "that is a question, said as one");
});

test("a session that leaves life by itself is said once, by the door it left through", () => {
  assert.equal(sessionMoment("active", "ended"), "ended");
  assert.equal(sessionMoment("waiting_instruction", "ended"), "ended");
  assert.equal(sessionMoment("active", "interrupted"), "interrupted");
  // Already over: nothing new happened.
  assert.equal(sessionMoment("ended", "interrupted"), null);
  assert.equal(sessionMoment("ended", "ended"), null);
});

test("each session has its own moment outside the window too", () => {
  const first = { reason: "permission" as const, count: 1, sessionId: "s1" };
  assert.equal(isNew({ ...first, sessionId: "s2" }, first), true, "another session is another notice");
  assert.equal(isNew(first, first), false);
});
