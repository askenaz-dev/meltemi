// SPDX-License-Identifier: Apache-2.0
// One line of a session's log, as a surface reads it: when, what kind of
// event, and a short text of what it carries. The desktop's log tab and the
// companion's log sheet read the same log; they read each line the same way.

/** One event of a session's log, ready to draw. */
export interface LogLine {
  /** Its position in the session's log, from 1; negative for a cut marker. */
  id: number;
  ts: string;
  kind: string;
  text: string;
  /** The full payload, revealed on expand. */
  full: string;
  /** The event's payload as received, which the fold reads. */
  payload?: unknown;
  cut?: boolean;
}

/** How long a line's text is before it is cut, in characters. */
export const SHORT_TEXT = 140;

const cut = (text: string) => (text.length > SHORT_TEXT ? `${text.slice(0, SHORT_TEXT)}…` : text);

/**
 * What an event carries, in a line and in full. The first field that reads as
 * a sentence is the line; an event with none is shown as the data it is.
 */
export function payloadText(payload: unknown): { short: string; full: string } {
  if (payload === undefined || payload === null) return { short: "", full: "" };
  if (typeof payload !== "object") {
    const value = String(payload);
    return { short: value, full: value };
  }
  const record = payload as Record<string, unknown>;
  for (const key of ["text", "message", "instruction", "detail", "title", "file", "reason"]) {
    const value = record[key];
    if (typeof value === "string" && value.trim()) {
      return { short: cut(value.replaceAll(/\s+/g, " ").trim()), full: value };
    }
  }
  return { short: cut(JSON.stringify(payload)), full: JSON.stringify(payload, null, 2) };
}

/** One line of the log, from the line of JSON the daemon keeps. */
export function logLine(raw: string, id: number): LogLine {
  try {
    const event = JSON.parse(raw) as { ts?: string; type?: string; payload?: unknown };
    const { short, full } = payloadText(event.payload);
    return {
      id,
      ts: event.ts ?? "",
      kind: event.type ?? "event",
      text: short,
      full: full || raw,
      payload: event.payload,
    };
  } catch {
    // A line that is not an event is still a line of the log: nothing is dropped.
    return { id, ts: "", kind: "raw", text: raw, full: raw };
  }
}
