// SPDX-License-Identifier: Apache-2.0
// The person's own terminal in the side panel (terminal-en-el-panel D1, D5):
// what it decides without a screen. Its colours from the design system's
// tokens, how many there may be, and how a folder is named in its head.
//
// Pure on purpose, like the panel's own module: these are spec obligations,
// so they are functions an executed test holds, and the component only draws.

import type { ITheme } from "@xterm/xterm";

/** How many terminals one window holds; the host refuses past it (D5). */
export const TERMINAL_LIMIT = 4;

/** Lines of output each terminal keeps in memory. Nothing is kept on disk. */
export const TERMINAL_SCROLLBACK = 5000;

/**
 * The minimum contrast every colour keeps against the background. The
 * emulator lightens or darkens a colour a program asks for until it reads.
 */
export const TERMINAL_CONTRAST = 4.5;

/**
 * Which design-system token gives each colour of the terminal. The surface,
 * the text and the cursor are the interface's own; the sixteen colours a
 * program may ask for are tokens of their own (docs/ux/design-system.md), in
 * light and in dark like every other.
 */
export const TERMINAL_TOKENS = {
  background: "--bg",
  foreground: "--text",
  cursor: "--text",
  cursorAccent: "--bg",
  selectionBackground: "--term-selection",
  black: "--term-black",
  red: "--term-red",
  green: "--term-green",
  yellow: "--term-yellow",
  blue: "--term-blue",
  magenta: "--term-magenta",
  cyan: "--term-cyan",
  white: "--term-white",
  brightBlack: "--term-bright-black",
  brightRed: "--term-bright-red",
  brightGreen: "--term-bright-green",
  brightYellow: "--term-bright-yellow",
  brightBlue: "--term-bright-blue",
  brightMagenta: "--term-bright-magenta",
  brightCyan: "--term-bright-cyan",
  brightWhite: "--term-bright-white",
} as const satisfies Partial<Record<keyof ITheme, string>>;

/**
 * The terminal's theme, read from the tokens in force: `read` answers the
 * value of a custom property, as `getComputedStyle` does. A token that is not
 * there is left out, and the emulator keeps its own colour for it.
 */
export function terminalTheme(read: (token: string) => string): ITheme {
  const theme: Record<string, string> = {};
  for (const [part, token] of Object.entries(TERMINAL_TOKENS)) {
    const value = read(token).trim();
    if (value) theme[part] = value;
  }
  return theme as ITheme;
}

/**
 * A size in px from a CSS length the tokens use: `px`, or `rem` against the
 * root's size, which is what the text scale of Settings changes.
 */
export function lengthPx(value: string, rootPx: number): number | null {
  const text = value.trim();
  const number = Number.parseFloat(text);
  if (!Number.isFinite(number)) return null;
  if (text.endsWith("rem")) return Math.round(number * rootPx);
  if (text.endsWith("px")) return Math.round(number);
  return null;
}

/** The last part of a folder's path, as the head of the tab names it. */
export function folderName(path: string | null): string {
  if (!path) return "";
  const parts = path.replaceAll("\\", "/").replace(/\/+$/, "").split("/");
  return parts[parts.length - 1] || path;
}

/** Why the host refused, as it says it (`TerminalError` in desktop/src/terminal.rs). */
export interface TerminalRefusal {
  kind: string;
  detail: string;
  limit?: number;
}

/** Reads whatever the host threw as a refusal; an unknown shape is `io`. */
export function refusalOf(error: unknown): TerminalRefusal {
  if (error && typeof error === "object" && "kind" in error && typeof error.kind === "string") {
    const raw = error as { kind: string; detail?: unknown; limit?: unknown };
    return {
      kind: raw.kind,
      detail: typeof raw.detail === "string" ? raw.detail : "",
      ...(typeof raw.limit === "number" ? { limit: raw.limit } : {}),
    };
  }
  return { kind: "io", detail: String(error) };
}
