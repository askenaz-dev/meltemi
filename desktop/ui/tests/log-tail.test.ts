// SPDX-License-Identifier: Apache-2.0
// The reader behind a session's transcript (pantalla-quieta design D1). A fake
// log stands in for the daemon's, paged and clamped the way `session/log` is.

import assert from "node:assert/strict";
import { test } from "node:test";

import { tailLog, type LogTailOptions } from "../src/lib/log-tail.ts";

const event = (n: number) => JSON.stringify({ type: "agent_update", n });
const settle = () => new Promise((resolve) => setTimeout(resolve, 15));

function harness(log: string[], options: Partial<LogTailOptions> = {}) {
  const seen: { first: number; lines: string[] }[] = [];
  const reads: number[] = [];
  const tail = tailLog({
    read: async (offset, limit) => {
      reads.push(offset);
      const start = Math.min(offset, log.length);
      return { lines: log.slice(start, start + limit), total: log.length };
    },
    admit: (lines, first) => seen.push({ first, lines }),
    pause: () => 1,
    growing: () => true,
    ...options,
  });
  return { tail, seen, reads, all: () => seen.flatMap((batch) => batch.lines) };
}

// Scenario: Una sesión larga se lee entera
test("a log longer than a page is read whole and admitted at once", async () => {
  const log = Array.from({ length: 2300 }, (_, n) => event(n));
  const { tail, seen, all } = harness(log);
  await tail.pull();
  assert.deepEqual(all(), log);
  assert.equal(seen.length, 1, "one batch, so the transcript does not grow page by page");
  assert.equal(seen[0].first, 1);
});

test("what arrives later is added from where the last read ended", async () => {
  const log = [event(0), event(1)];
  const { tail, seen, reads } = harness(log);
  await tail.pull();
  log.push(event(2));
  tail.ring();
  await settle();
  assert.deepEqual(seen[1], { first: 3, lines: [event(2)] });
  assert.equal(reads.at(-1), 2, "nothing held is asked for again");
  tail.stop();
});

test("a burst of bells is answered by one read", async () => {
  const log = [event(0)];
  const { tail, reads, all } = harness(log, { pause: () => 5 });
  await tail.pull();
  for (let n = 1; n <= 40; n += 1) {
    log.push(event(n));
    tail.ring();
  }
  await settle();
  assert.equal(reads.length, 2);
  assert.deepEqual(all(), log);
  tail.stop();
});

test("a bell during a read is answered after it", async () => {
  const log = [event(0)];
  let release = () => {};
  let first = true;
  const { tail, all } = harness(log, {
    read: async (offset) => {
      const page = { lines: log.slice(offset), total: log.length };
      if (first) {
        first = false;
        await new Promise<void>((resolve) => (release = resolve));
      }
      return page;
    },
  });
  const pulling = tail.pull();
  // Persisted after the page was taken: that read cannot contain it.
  log.push(event(1));
  tail.ring();
  release();
  await pulling;
  await settle();
  assert.deepEqual(all(), log);
  tail.stop();
});

// Scenario: Un corte no deja huecos ni repite eventos
test("what happened during a cut arrives once the link is back, and only once", async () => {
  const log = [event(0), event(1)];
  let linked = true;
  const { tail, all } = harness(log, {
    read: async (offset) => {
      if (!linked) throw new Error("unreachable");
      return { lines: log.slice(offset), total: log.length };
    },
  });
  await tail.pull();
  linked = false;
  log.push(event(2), event(3));
  await tail.pull();
  assert.equal(all().length, 2, "nothing is invented while the link is down");
  linked = true;
  await tail.pull();
  await tail.pull();
  assert.deepEqual(all(), log);
});

test("a failure halfway keeps the pages that did arrive", async () => {
  const log = Array.from({ length: 1500 }, (_, n) => event(n));
  let failing = true;
  const { tail, all } = harness(log, {
    read: async (offset, limit) => {
      if (offset > 0 && failing) throw new Error("dropped");
      return { lines: log.slice(offset, offset + limit), total: log.length };
    },
  });
  await tail.pull();
  assert.equal(all().length, 1000);
  failing = false;
  await tail.pull();
  assert.deepEqual(all(), log);
});

test("a line still being written waits, and an ended log shows it as it is", async () => {
  const log = [event(0), '{"type":"agent_upd'];
  const live = harness(log);
  await live.tail.pull();
  assert.deepEqual(live.all(), [event(0)]);
  log[1] = event(1);
  await live.tail.pull();
  assert.deepEqual(live.all(), [event(0), event(1)]);

  const torn = [event(0), '{"type":"agent_upd'];
  const ended = harness(torn, { growing: () => false });
  await ended.tail.pull();
  assert.deepEqual(ended.all(), torn);
});

test("a shorter log belongs to another daemon and changes nothing", async () => {
  const log = [event(0), event(1), event(2)];
  const { tail, all } = harness(log);
  await tail.pull();
  log.length = 1;
  await tail.pull();
  assert.equal(all().length, 3);
});

test("nothing is admitted after the panel is gone", async () => {
  const { tail, seen } = harness([event(0)]);
  const pulling = tail.pull();
  tail.stop();
  await pulling;
  tail.ring();
  await settle();
  assert.equal(seen.length, 0);
});
