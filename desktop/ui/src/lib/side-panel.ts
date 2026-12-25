// SPDX-License-Identifier: Apache-2.0
// The side panel of a session (paneles-a-un-gesto D1, D2): how wide it may be,
// when it opens beside the conversation and when over it, what its menu
// offers, which chord opens what, and what each conversation remembers of it.
//
// Pure on purpose, like the sidebar's split: the bounds and the memory are
// spec obligations, so they are functions an executed test holds, and the
// components only measure and obey.

import type { IconName } from "./icons";
import type { MessageKey } from "./messages";

/**
 * The person's terminals (terminal-en-el-panel D5): one tab each, up to the
 * host's cap of four per window. The first is "Terminal", the next "Terminal 2".
 */
export type TerminalTab = "terminal" | "terminal-2" | "terminal-3" | "terminal-4";

/** Every terminal tab a conversation can hold, in the order they are numbered. */
export const TERMINAL_TABS: readonly TerminalTab[] = ["terminal", "terminal-2", "terminal-3", "terminal-4"];

/** What the panel can show. Each one is a tab. */
export type PanelTab = "changes" | "files" | "log" | "tasks" | "session" | TerminalTab;

/**
 * What the menu may offer: the tabs of this change, the terminal, and the side
 * chat that arrives with a change of its own. An entry is drawn only where its
 * capability exists, so that one has its place and nothing else yet.
 */
export type PanelEntryId = PanelTab | "chat";

/** The conversation never gets narrower than this. */
export const CONVERSATION_MIN_PX = 420;
/** The panel is never narrower than this. */
export const PANEL_MIN_PX = 320;
/** Its width before anybody moves its edge. */
export const PANEL_DEFAULT_PX = 420;
/** And never more than this share of the session's area. */
export const PANEL_MAX_SHARE = 0.6;
/** One arrow press on its edge, matching the skin's --sp-4. */
export const PANEL_STEP_PX = 16;
/** How many conversations keep their panel. The oldest gives way. */
export const REMEMBERED_PANELS = 50;

/**
 * Whether an area of `area` px holds the conversation and the panel side by
 * side. When it does not, the panel opens over the conversation.
 */
export function fitsBeside(area: number): boolean {
  return area >= CONVERSATION_MIN_PX + PANEL_MIN_PX;
}

/** The widest the panel may be beside the conversation, in an area of `area` px. */
export function maxPanelWidth(area: number): number {
  const byShare = Math.floor(area * PANEL_MAX_SHARE);
  const byConversation = Math.floor(area - CONVERSATION_MIN_PX);
  return Math.max(PANEL_MIN_PX, Math.min(byShare, byConversation));
}

/** The width that `desired` resolves to in an area of `area` px. */
export function clampPanelWidth(desired: number, area: number): number {
  return Math.min(Math.max(Math.round(desired), PANEL_MIN_PX), maxPanelWidth(area));
}

/**
 * Where a key on the panel's edge takes its width. The edge is the panel's
 * left side, so the left arrow widens it. `null` for a key the edge ignores.
 */
export function stepPanelWidth(current: number, key: string, area: number): number | null {
  if (key === "ArrowLeft") return clampPanelWidth(current + PANEL_STEP_PX, area);
  if (key === "ArrowRight") return clampPanelWidth(current - PANEL_STEP_PX, area);
  if (key === "Home") return PANEL_MIN_PX;
  if (key === "End") return maxPanelWidth(area);
  return null;
}

/** A chord: the control key (or the command key) with these. */
export interface Chord {
  key: string;
  shift?: boolean;
  alt?: boolean;
}

export interface PanelEntry {
  id: PanelEntryId;
  icon: IconName;
  label: MessageKey;
  /** The words of its chord, when it has one. */
  chordLabel?: MessageKey;
  chord?: Chord;
  /** A rule is drawn above it. */
  ruled?: boolean;
}

/** The menu, in the order the design gives it. */
export const PANEL_ENTRIES: readonly PanelEntry[] = [
  { id: "changes", icon: "diff", label: "panel.tab.changes", chordLabel: "panel.chord.changes", chord: { key: "d", shift: true } },
  { id: "files", icon: "project", label: "panel.tab.files", chordLabel: "panel.chord.files", chord: { key: "f", shift: true } },
  { id: "terminal", icon: "editor", label: "panel.tab.terminal", chordLabel: "panel.chord.terminal", chord: { key: "`" } },
  { id: "log", icon: "log", label: "panel.tab.log", chordLabel: "panel.chord.log", chord: { key: "l", shift: true } },
  { id: "chat", icon: "sessions", label: "panel.tab.chat", chordLabel: "panel.chord.chat", chord: { key: ";" }, ruled: true },
  { id: "tasks", icon: "tasks", label: "panel.tab.tasks" },
  { id: "session", icon: "adjust", label: "panel.tab.session" },
];

/** The chord that shows or hides the panel. */
export const TOGGLE_CHORD: Chord = { key: "b", alt: true };

/** Every tab this version knows how to name. */
const KNOWN_TABS: readonly PanelTab[] = ["changes", "files", "log", "tasks", "session", ...TERMINAL_TABS];

/**
 * What this installation can show in the panel. The desktop has the person's
 * terminal (terminal-en-el-panel); the phone has no panel at all (D2).
 */
export const PANEL_TABS: readonly PanelTab[] = ["changes", "files", "log", "tasks", "session", ...TERMINAL_TABS];

export function isPanelTab(value: unknown): value is PanelTab {
  return typeof value === "string" && (KNOWN_TABS as readonly string[]).includes(value);
}

/** Whether a tab is one of the person's terminals. */
export function isTerminalTab(value: unknown): value is TerminalTab {
  return typeof value === "string" && (TERMINAL_TABS as readonly string[]).includes(value);
}

/**
 * The tab a new terminal takes: the lowest number this conversation has free,
 * so closing "Terminal 2" and opening another gives "Terminal 2" again. Null
 * when all four are open.
 */
export function nextTerminalTab(tabs: readonly PanelTab[]): TerminalTab | null {
  return TERMINAL_TABS.find((tab) => !tabs.includes(tab)) ?? null;
}

/**
 * The terminal a chord goes to: the one in front if it is a terminal, else the
 * last one opened. Null when the conversation has none.
 */
export function terminalToShow(memory: PanelMemory): TerminalTab | null {
  if (isTerminalTab(memory.front)) return memory.front;
  const open = memory.tabs.filter(isTerminalTab);
  return open[open.length - 1] ?? null;
}

/** A tab's name: its entry's, and for a terminal after the first, its number. */
export function tabLabel(tab: PanelTab): { key: MessageKey; n?: number } {
  if (isTerminalTab(tab) && tab !== "terminal") {
    return { key: "panel.tab.terminalN", n: TERMINAL_TABS.indexOf(tab) + 1 };
  }
  return { key: entryOf(tab).label };
}

/**
 * The entries the menu draws: those whose capability exists here. The rule
 * above a group is kept by its first entry that is drawn.
 */
export function offeredEntries(capabilities: readonly string[] = PANEL_TABS): PanelEntry[] {
  const offered: PanelEntry[] = [];
  let ruled = false;
  for (const entry of PANEL_ENTRIES) {
    ruled ||= entry.ruled === true;
    if (!capabilities.includes(entry.id)) continue;
    offered.push({ ...entry, ruled: ruled && offered.length > 0 });
    ruled = false;
  }
  return offered;
}

/** The entry of a tab. Every terminal is the terminal's entry. */
export function entryOf(tab: PanelTab): PanelEntry {
  const id: PanelEntryId = isTerminalTab(tab) ? "terminal" : tab;
  return PANEL_ENTRIES.find((entry) => entry.id === id) as PanelEntry;
}

/** What of a key press a chord is read from. */
export interface KeyLike {
  key: string;
  ctrlKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  isComposing?: boolean;
  repeat?: boolean;
}

function pressed(event: KeyLike, chord: Chord): boolean {
  return (
    (event.ctrlKey || event.metaKey) &&
    event.shiftKey === (chord.shift === true) &&
    event.altKey === (chord.alt === true) &&
    event.key.toLowerCase() === chord.key
  );
}

/**
 * What a key press asks of the panel: a tab to open, the panel to show or
 * hide, or nothing. A key held down and a key that accepts a composition ask
 * nothing, and neither does the chord of something this installation lacks.
 */
export function chordOf(
  event: KeyLike,
  capabilities: readonly string[] = PANEL_TABS,
): PanelTab | "toggle" | null {
  if (event.isComposing || event.repeat) return null;
  if (pressed(event, TOGGLE_CHORD)) return "toggle";
  for (const entry of PANEL_ENTRIES) {
    if (!entry.chord || !capabilities.includes(entry.id) || !isPanelTab(entry.id)) continue;
    if (pressed(event, entry.chord)) return entry.id;
  }
  return null;
}

/** A chord's words on this machine: the command key where there is one. */
export function chordWords(words: string, mac: boolean): string {
  return mac ? words.replace("Ctrl", "Cmd") : words;
}

/** What a conversation remembers of its panel. */
export interface PanelMemory {
  /** The tabs it has open, in the order they were opened. */
  tabs: PanelTab[];
  /** The one in front. */
  front: PanelTab | null;
  /** Whether the panel is showing. It is born closed. */
  open: boolean;
}

/** The same, as the state file keeps it: by conversation, most recent first. */
export interface StoredPanel {
  id: string;
  tabs: string[];
  front: string | null;
  open: boolean;
}

export const CLOSED: PanelMemory = { tabs: [], front: null, open: false };

/**
 * What `id` remembers, read from the stored list. What another version wrote
 * and this installation cannot show is left out, never guessed at.
 */
export function panelOf(
  stored: readonly StoredPanel[] | undefined,
  id: string,
  capabilities: readonly string[] = PANEL_TABS,
): PanelMemory {
  const found = stored?.find((panel) => panel.id === id);
  if (!found) return CLOSED;
  const tabs = (found.tabs ?? []).filter(isPanelTab).filter((tab) => capabilities.includes(tab));
  const front = isPanelTab(found.front) && tabs.includes(found.front) ? found.front : (tabs[0] ?? null);
  return { tabs, front, open: found.open === true && tabs.length > 0 };
}

/**
 * The stored list with `id` remembering `memory`: first in the list, which
 * keeps the fifty most recent. A conversation with nothing to remember is
 * dropped rather than kept as an empty entry.
 */
export function withPanel(
  stored: readonly StoredPanel[] | undefined,
  id: string,
  memory: PanelMemory,
): StoredPanel[] {
  const others = (stored ?? []).filter((panel) => panel.id !== id);
  if (memory.tabs.length === 0) return others;
  const entry: StoredPanel = { id, tabs: [...memory.tabs], front: memory.front, open: memory.open };
  return [entry, ...others].slice(0, REMEMBERED_PANELS);
}

/** Opens a tab: added if it was not there, in front, with the panel showing. */
export function openPanelTab(memory: PanelMemory, tab: PanelTab): PanelMemory {
  const tabs = memory.tabs.includes(tab) ? memory.tabs : [...memory.tabs, tab];
  return { tabs, front: tab, open: true };
}

/**
 * Closes a tab. The one beside it comes to the front, and the panel closes
 * with its last tab.
 */
export function closePanelTab(memory: PanelMemory, tab: PanelTab): PanelMemory {
  const at = memory.tabs.indexOf(tab);
  if (at === -1) return memory;
  const tabs = memory.tabs.filter((open) => open !== tab);
  if (tabs.length === 0) return CLOSED;
  const front = memory.front === tab ? tabs[Math.min(at, tabs.length - 1)] : memory.front;
  return { tabs, front, open: memory.open };
}

/**
 * Shows or hides the panel without touching its tabs. Shown for the first
 * time it opens on `first`, so that it never shows empty.
 */
export function togglePanel(memory: PanelMemory, first: PanelTab): PanelMemory {
  if (memory.open) return { ...memory, open: false };
  if (memory.tabs.length === 0) return openPanelTab(memory, first);
  return { ...memory, front: memory.front ?? memory.tabs[0], open: true };
}

/** The tab a key on the strip moves to, or the same one. */
export function stripTarget(tabs: readonly PanelTab[], from: PanelTab, key: string): PanelTab {
  const at = tabs.indexOf(from);
  if (at === -1 || tabs.length === 0) return from;
  if (key === "ArrowRight") return tabs[(at + 1) % tabs.length];
  if (key === "ArrowLeft") return tabs[(at - 1 + tabs.length) % tabs.length];
  if (key === "Home") return tabs[0];
  if (key === "End") return tabs[tabs.length - 1];
  return from;
}

/**
 * A path an agent named, as a file of the project: relative to its root, with
 * forward slashes. Null when it is not inside the project, which is the only
 * place the panel reads from: a path elsewhere is not offered as one to open.
 */
export function projectFile(path: string, root: string | null): string | null {
  if (!root) return null;
  const flat = (text: string) => text.replaceAll("\\", "/").replace(/\/+$/, "");
  const at = flat(path.trim());
  const base = flat(root);
  if (at === "" || base === "") return null;
  let inside: string;
  if (/^([a-zA-Z]:)?\//.test(at)) {
    // Windows names a folder in any case; elsewhere the case is the name.
    const windows = /^[a-zA-Z]:\//.test(base);
    const same = windows
      ? at.toLowerCase().startsWith(base.toLowerCase() + "/")
      : at.startsWith(base + "/");
    if (!same) return null;
    inside = at.slice(base.length + 1);
  } else {
    inside = at.replace(/^\.\//, "");
  }
  // The host refuses anything that climbs, and so does this.
  if (inside === "" || inside.split("/").some((piece) => piece === ".." || piece === "")) return null;
  return inside;
}
