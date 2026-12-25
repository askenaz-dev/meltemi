// SPDX-License-Identifier: Apache-2.0
// The terminals this window holds (terminal-en-el-panel D2, D5): each one an
// emulator on screen and a shell in the desktop host, joined by a channel.
//
// A terminal outlives the component that shows it. Hiding the panel, putting
// another tab in front or closing the conversation's tab takes its view away
// and leaves the shell running; the tab's X ends it, and so does the window.
// That is why they live here, by conversation and tab, and not in a component:
// what shows one only lends it a place in the page.
//
// Nothing a terminal carries is kept: the bytes go from the channel to the
// emulator, the keys from the emulator to the host, and neither is logged,
// stored or sent anywhere else (D1).

import { Channel, invoke } from "@tauri-apps/api/core";
import { FitAddon } from "@xterm/addon-fit";
import { Terminal, type ITerminalOptions } from "@xterm/xterm";
import "@xterm/xterm/css/xterm.css";
import { get as getStore, writable, type Readable, type Writable } from "svelte/store";
import {
  TERMINAL_CONTRAST,
  TERMINAL_SCROLLBACK,
  cursorBlinks,
  lengthPx,
  linkGesture,
  linksIn,
  pasteNeedsConfirming,
  refusalOf,
  terminalKey,
  terminalTheme,
  type TerminalRefusal,
} from "./terminal";

/** How a terminal stands, for the tab that shows it. */
export type TerminalPhase =
  | { phase: "waiting" }
  | { phase: "running"; shell: string }
  | { phase: "ended"; shell: string; code: number | null }
  | { phase: "refused"; refusal: TerminalRefusal };

/** What the host answers to `open`. */
interface Opened {
  id: number;
  shell: string;
  limit: number;
}

/** What arrives on a terminal's channel: bytes, and last how its shell ended. */
type Message = ArrayBuffer | { exit: number | null };

export interface LiveTerminal {
  /** Its conversation and tab; a conversation that moves takes it along. */
  key: string;
  readonly folder: string;
  readonly term: Terminal;
  readonly state: Readable<TerminalPhase>;
  /** Whether some of its text is selected: what offers to send it or copy it. */
  readonly selected: Readable<boolean>;
  /** The host's id, once the shell runs. */
  id: number | null;
}

interface Held extends LiveTerminal {
  readonly fit: FitAddon;
  readonly element: HTMLDivElement;
  readonly phase: Writable<TerminalPhase>;
  readonly selection: Writable<boolean>;
  opened: boolean;
  starting: boolean;
  ended: boolean;
}

const held = new Map<string, Held>();
/** The system's wish for less motion, which stops the cursor's blink (D6). */
const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
reducedMotion.addEventListener("change", () => {
  for (const terminal of held.values()) terminal.term.options.cursorBlink = cursorBlinks(reducedMotion.matches);
});
/** Whether the terminals read for a screen reader (D6). */
let reading = false;

/** Turns the reading mode for screen readers on or off, in every terminal. */
export function readForScreenReaders(on: boolean): void {
  reading = on;
  for (const terminal of held.values()) terminal.term.options.screenReaderMode = on;
}
const mac = /Mac|iPhone|iPad/.test(navigator.platform);
const count = writable(0);

/** How many terminals this window holds, for the guard on closing it. */
export const terminalCount: Readable<number> = count;

/** The terminal of `key`, if this window holds it. */
export function liveOf(key: string): LiveTerminal | undefined {
  return held.get(key);
}

/** The key of a conversation's terminal tab. */
export function keyOf(session: string, tab: string): string {
  return `${session}/${tab}`;
}

const command = (name: string) => `plugin:terminal|${name}`;

/** Reads a token of the design system as the page has it now. */
function token(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name);
}

function options(): ITerminalOptions {
  const rootPx = Number.parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
  return {
    // The interface's monospace, at the size its dense text uses.
    fontFamily: token("--font-mono").trim() || "monospace",
    fontSize: lengthPx(token("--fs-dense"), rootPx) ?? 13,
    scrollback: TERMINAL_SCROLLBACK,
    minimumContrastRatio: TERMINAL_CONTRAST,
    theme: terminalTheme(token),
    cursorBlink: cursorBlinks(reducedMotion.matches),
    screenReaderMode: reading,
    allowProposedApi: false,
    // A hyperlink a program writes (OSC 8) opens only on the person's gesture,
    // and only if it is a web address (D5).
    linkHandler: {
      allowNonHttpProtocols: false,
      activate: (event, uri) => openOnGesture(event, uri),
    },
    // ConPTY repaints instead of reflowing; the emulator is told so.
    ...(navigator.userAgent.includes("Windows") ? { windowsPty: { backend: "conpty" as const } } : {}),
  };
}

/** The terminal of `key`, made the first time it is asked for. */
export function liveTerminal(key: string, folder: string): LiveTerminal {
  const found = held.get(key);
  if (found) return found;
  const element = document.createElement("div");
  element.className = "terminalScreen";
  const term = new Terminal(options());
  const fit = new FitAddon();
  term.loadAddon(fit);
  const phase = writable<TerminalPhase>({ phase: "waiting" });
  const selection = writable(false);
  term.onSelectionChange(() => selection.set(term.hasSelection()));
  const made: Held = {
    key, folder, term, fit, element, phase, state: phase, selection, selected: selection,
    id: null, opened: false, starting: false, ended: false,
  };
  term.onData((data) => {
    if (made.id === null || made.ended) return;
    void invoke(command("write"), { id: made.id, data }).catch(() => {});
  });
  term.onResize(({ cols, rows }) => {
    if (made.id === null || made.ended) return;
    void invoke(command("resize"), { id: made.id, cols, rows }).catch(() => {});
  });
  // Copy and paste with the platform's keys (D5). Everything else is the
  // shell's, Ctrl+C and Ctrl+V included where they are not the system's.
  term.attachCustomKeyEventHandler((event) => {
    const what = terminalKey(event, mac);
    if (what === "shell") return true;
    if (event.type === "keydown" && what === "copy" && term.hasSelection()) {
      void navigator.clipboard.writeText(term.getSelection()).catch(() => {});
    }
    // A paste key is left to the system, whose paste reaches `pasted` below.
    return false;
  });
  // A program may not write to the person's clipboard (D5). The emulator's
  // core does not answer that sequence; this says so in code, so that no
  // later version of it can start to without this being changed.
  term.parser.registerOscHandler(52, () => true);
  // A web address printed in the terminal opens on the person's gesture.
  term.registerLinkProvider({
    provideLinks(y, give) {
      const line = term.buffer.active.getLine(y - 1)?.translateToString(true) ?? "";
      const found = linksIn(line).map((link) => ({
        range: { start: { x: link.start + 1, y }, end: { x: link.end, y } },
        text: link.url,
        activate: (event: MouseEvent, text: string) => openOnGesture(event, text),
      }));
      give(found.length ? found : undefined);
    },
  });
  // Every paste is read here first, before the emulator writes it.
  element.addEventListener(
    "paste",
    (event) => {
      event.preventDefault();
      event.stopPropagation();
      const text = event.clipboardData?.getData("text/plain") ?? "";
      if (text) pasted(made, text);
    },
    true,
  );
  held.set(key, made);
  count.set(held.size);
  return made;
}

/**
 * Lends the terminal a place in the page. The emulator is opened the first
 * time, where it can measure its font; later it is only moved.
 */
export function attach(live: LiveTerminal, host: HTMLElement): void {
  const terminal = held.get(live.key);
  if (!terminal) return;
  if (terminal.element.parentElement !== host) host.append(terminal.element);
  if (!terminal.opened) {
    terminal.term.open(terminal.element);
    terminal.opened = true;
  }
}

/**
 * What a paste writes into the terminal. The emulator turns its line endings
 * into what a terminal sends and marks it as a paste for the programs that ask.
 */
function pasted(terminal: Held, text: string): void {
  if (terminal.id === null || terminal.ended) return;
  // A paste with a line ending would run without anybody pressing Enter: it
  // is shown first, and written only when the person says so (D5).
  if (pasteNeedsConfirming(text)) {
    asked.set({ key: terminal.key, text });
    return;
  }
  terminal.term.paste(text);
}

const asked = writable<{ key: string; text: string } | null>(null);

/** A paste that waits for the person to confirm it, and in which terminal. */
export const pasteAsked: Readable<{ key: string; text: string } | null> = asked;

/** Writes the paste that was waiting, as the person confirmed it. */
export function confirmPaste(): void {
  const waiting = getStore(asked);
  asked.set(null);
  const terminal = waiting && held.get(waiting.key);
  if (!terminal) return;
  if (terminal.id !== null && !terminal.ended) terminal.term.paste(waiting.text);
  terminal.term.focus();
}

/** Drops the paste that was waiting; nothing reaches the shell. */
export function cancelPaste(): void {
  const waiting = getStore(asked);
  asked.set(null);
  if (waiting) held.get(waiting.key)?.term.focus();
}

/** Opens a link in the person's browser, on their gesture and on nothing else. */
function openOnGesture(event: MouseEvent, url: string): void {
  if (!linkGesture(event, mac)) return;
  void invoke(command("open_link"), { url }).catch(() => {});
}

/** Takes the terminal's view away; its shell goes on. */
export function detach(live: LiveTerminal): void {
  held.get(live.key)?.element.remove();
}

/**
 * Fits the terminal to its place, and starts its shell the first time it has
 * a size: a tab behind another measures nothing, and a shell is not opened
 * at a size of zero.
 */
export function fitTerminal(live: LiveTerminal): void {
  const terminal = held.get(live.key);
  if (!terminal || !terminal.opened || !terminal.element.isConnected) return;
  if (terminal.element.clientWidth === 0 || terminal.element.clientHeight === 0) return;
  try {
    terminal.fit.fit();
    // A view that comes back to the front is drawn again whole.
    terminal.term.refresh(0, terminal.term.rows - 1);
  } catch {
    // A view that is measured while it is being moved: the next fit holds.
    return;
  }
  if (!terminal.starting && terminal.id === null && !terminal.ended) void start(terminal);
}

async function start(terminal: Held): Promise<void> {
  terminal.starting = true;
  const events = new Channel<Message>();
  events.onmessage = (message) => {
    if (message instanceof ArrayBuffer) {
      terminal.term.write(new Uint8Array(message));
      return;
    }
    if (message && typeof message === "object" && "exit" in message) {
      terminal.ended = true;
      terminal.phase.update((now) => ({
        phase: "ended",
        shell: now.phase === "running" ? now.shell : "",
        code: message.exit,
      }));
    }
  };
  try {
    const opened = await invoke<Opened>(command("open"), {
      cwd: terminal.folder,
      cols: terminal.term.cols,
      rows: terminal.term.rows,
      events,
    });
    if (!held.has(terminal.key)) {
      // Closed while it was opening: the shell that came up goes too.
      void invoke(command("close"), { id: opened.id }).catch(() => {});
      return;
    }
    terminal.id = opened.id;
    if (!terminal.ended) terminal.phase.set({ phase: "running", shell: opened.shell });
  } catch (error) {
    terminal.ended = true;
    terminal.phase.set({ phase: "refused", refusal: refusalOf(error) });
  } finally {
    terminal.starting = false;
  }
}

/** Repaints every terminal with the tokens in force, after a change of theme. */
export function retheme(): void {
  const theme = terminalTheme(token);
  for (const terminal of held.values()) terminal.term.options.theme = theme;
}

/** Ends a terminal: its shell and what it launched, then its emulator. */
export async function endTerminal(key: string): Promise<void> {
  const terminal = held.get(key);
  if (!terminal) return;
  held.delete(key);
  count.set(held.size);
  terminal.ended = true;
  terminal.element.remove();
  terminal.term.dispose();
  if (terminal.id !== null) await invoke(command("close"), { id: terminal.id }).catch(() => {});
}

/**
 * Whether something runs in a terminal besides its shell, as the host says:
 * `true`, `false`, or `null` when it cannot tell, and closing it is then
 * confirmed every time (D5). A terminal whose shell never started or ended
 * runs nothing.
 */
export async function terminalRunning(key: string): Promise<boolean | null> {
  const terminal = held.get(key);
  if (!terminal || terminal.id === null || terminal.ended) return false;
  try {
    return await invoke<boolean | null>(command("running"), { id: terminal.id });
  } catch {
    return null;
  }
}

/** The keys of the terminals a conversation holds. */
export function terminalsOf(session: string): string[] {
  return [...held.keys()].filter((key) => key.startsWith(session + "/"));
}

/**
 * A conversation that goes on in another session takes its terminals with
 * it, as it takes its panel.
 */
export function moveTerminals(from: string, to: string): void {
  for (const key of terminalsOf(from)) {
    const terminal = held.get(key) as Held;
    held.delete(key);
    terminal.key = keyOf(to, key.slice(from.length + 1));
    held.set(terminal.key, terminal);
  }
}
