// SPDX-License-Identifier: Apache-2.0
// Reads a session's log as it grows (pantalla-quieta design D1).
//
// The log is the only source of what a transcript says; a live event is a
// doorbell. It carries no position, so it cannot say whether the last read
// already had it — but the daemon persists before it publishes, so the read that
// answers the bell always finds it. Holding N lines and asking from N is exact
// by construction: nothing missing, nothing twice, nothing replaced.

export interface LogPage {
  lines: string[];
  /** How many lines the whole log has. */
  total: number;
}

export interface LogTailOptions {
  read: (offset: number, limit: number) => Promise<LogPage>;
  /** A bounded view can begin at a known position instead of replaying the log. */
  startOffset?: number;
  onRead?: (received: boolean) => void;
  /** What was missing, in order. `first` is the log position of the first line, from 1. */
  admit: (lines: string[], first: number) => void;
  /** Milliseconds to gather bells before answering them with one read. */
  pause: () => number;
  /** Whether the log may still be growing, so its last line may be half written. */
  growing: () => boolean;
}

export interface LogTail {
  /** Something happened: read what is missing, shortly. */
  ring: () => void;
  /** Read what is missing now. */
  pull: () => Promise<void>;
  stop: () => void;
}

/** Larger than the daemon's own default, which is sized for a glance. */
const PAGE = 1000;

function complete(line: string): boolean {
  try {
    JSON.parse(line);
    return true;
  } catch {
    return false;
  }
}

export function tailLog({ read, startOffset = 0, onRead, admit, pause, growing }: LogTailOptions): LogTail {
  let held = startOffset;
  let reading = false;
  /** The bell rang during a read, which may have missed what it announced. */
  let rung = false;
  let stopped = false;
  let timer: ReturnType<typeof setTimeout> | undefined;

  function ring() {
    if (stopped) return;
    if (reading) rung = true;
    else timer ??= setTimeout(() => void pull(), pause());
  }

  async function pull() {
    clearTimeout(timer);
    timer = undefined;
    if (stopped) return;
    if (reading) {
      rung = true;
      return;
    }
    reading = true;
    const missing: string[] = [];
    let received = true;
    try {
      for (;;) {
        const page = await read(held + missing.length, PAGE);
        missing.push(...page.lines);
        // A log shorter than what is held is another daemon's: it answers with
        // no lines, and what is on screen stays (design D5).
        if (page.lines.length === 0 || held + missing.length >= page.total) break;
      }
    } catch {
      received = false;
      // Unreachable, or a session so young it has no log. What did arrive is
      // kept, and the next bell or the next connection asks for the rest.
    }
    reading = false;
    if (stopped) return;
    onRead?.(received);

    // Its own event has not been published yet, so its bell is still to come.
    if (growing() && missing.length > 0 && !complete(missing[missing.length - 1])) missing.pop();
    if (missing.length > 0) {
      const first = held + 1;
      held += missing.length;
      admit(missing, first);
    }
    if (rung) {
      rung = false;
      ring();
    }
  }

  function stop() {
    stopped = true;
    clearTimeout(timer);
  }

  return { ring, pull, stop };
}
