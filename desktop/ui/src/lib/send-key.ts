// SPDX-License-Identifier: Apache-2.0
// What a key press means in a composer (pulido-de-la-sesion D6). One answer for
// every composer, so a key taught in one place does the same in the next.

/** The part of a keyboard event this reads, so a test needs no browser. */
export interface KeyPress {
  key: string;
  ctrlKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  isComposing: boolean;
  keyCode?: number;
}

/**
 * - `send`: the next turn. Behind the one in flight when there is one: the key
 *   is pressed out of habit, and interrupting costs the turn's work.
 * - `dispatch`: now, interrupting the turn in flight if there is one.
 * - `queue`: behind the turn in flight, always.
 */
export type SendAct = "send" | "dispatch" | "queue";

/** What the press asks for, or `null`: the field keeps it, a line break included. */
export function sendAct(event: KeyPress): SendAct | null {
  if (event.key !== "Enter") return null;
  // The Enter that accepts what an input method is composing belongs to it. Some
  // web engines report that press only as key code 229.
  if (event.isComposing || event.keyCode === 229) return null;
  if (event.ctrlKey || event.metaKey) return event.shiftKey ? "queue" : "dispatch";
  if (event.shiftKey || event.altKey) return null;
  return "send";
}
