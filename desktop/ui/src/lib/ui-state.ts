// SPDX-License-Identifier: Apache-2.0
// Surface state that outlives the process: theme, locale, last view, window
// geometry, editor recents, palette frecency and the "open with" template.
// Persisted by the Rust side in the user's data directory (design D3).

import { joinWork, type WorkGroups } from "./work-groups";
import type { NoticeCorner } from "./notice-place";
import { noticeSettings, type NoticeClass, type NoticeMedium } from "./notice-settings";
import { setNoticeLife } from "./notices";
import { panelOf, withPanel, type PanelMemory, type StoredPanel } from "./side-panel";
import { invoke } from "@tauri-apps/api/core";
import { get, writable, type Readable } from "svelte/store";

export type ThemeChoice = "system" | "light" | "dark";

export interface Usage {
  count: number;
  lastAt: number;
}

export interface UiState {
  theme: ThemeChoice | null;
  textScale: number | null;
  compact: boolean;
  locale: "es" | "en" | null;
  lastView: string | null;
  window: unknown | null;
  openWithTemplate: string | null;
  editorRecents: Record<string, string[]>;
  workGroups: WorkGroups;
  paletteUsage: Record<string, Usage>;
  activeProject: string | null;
  /** Whether the navigation sidebar is folded to its rail. */
  navCollapsed: boolean;
  /** Navigation height in px; null means "as the browser lays it out". */
  navSplit: number | null;
  /** Sidebar width in px; null means the default, which follows the window. */
  navWidth: number | null;
  /** Whether the sidebar lists the open tabs, or only says how many there are. */
  navOpenExpanded: boolean;
  /**
   * Whether the composer has already acknowledged the detected fleet once.
   * Once said, never again: the recognition is a greeting, not a badge
   * (primer-arranque-del-home design D3).
   */
  fleetGreeted: boolean;
  /**
   * What the person folded and unfolded in the fleet tree, by node. A node
   * that is not here is shown as it is born (flota-en-arbol design D1).
   */
  fleetFolds: Record<string, boolean>;
  /** Whether anything is said outside the window. Absent means yes. It is the
      switch that existed before the medium did, and it is kept in step with it
      so that a state written by one version reads the same in another
      (avisos-de-escritorio design D1, avisos-que-se-van D6). */
  noticesEnabled: boolean;
  /** The corner the notices float in. Absent means the bottom right. */
  noticeCorner: NoticeCorner | null;
  /** How long a notice lives, in seconds; 0 keeps it until it is closed.
      Absent means ten. */
  noticeLife: number | null;
  /** How the app says it outside its window. Absent means its own popup. */
  noticeMedium: NoticeMedium | null;
  /** The classes of notice that were switched off. Empty means none. */
  noticeOff: NoticeClass[];
  /** Whether the desktop looks for new versions when it opens. Absent means
      on; config.toml can still turn it off (actualizar-desde-el-cliente D5). */
  updatesEnabled: boolean;
  updateOnExit: boolean;
  /** Width of a session's side panel in px; null means its default. One for
      the whole application (paneles-a-un-gesto D1). */
  sidePanelWidth: number | null;
  /** What each conversation remembers of its side panel: its tabs, the one in
      front and whether it shows. The fifty most recent, the latest first. */
  sidePanels: StoredPanel[];
  /** Whether the person read whose the terminal is: said once, the first
      time one opens (terminal-en-el-panel D1). */
  terminalNoticeSeen: boolean;
  /** The program the panel's terminal opens, by its full path; null for the
      platform's default. The person's alone: never read from a project
      (terminal-en-el-panel D4). */
  terminalShell: string | null;
  /** Whether the person turned on the terminal's reading mode for screen
      readers, where the system does not say it runs one (D6). */
  terminalScreenReader: boolean;
}

const EMPTY: UiState = {
  theme: null,
  textScale: null,
  compact: false,
  locale: null,
  lastView: null,
  window: null,
  openWithTemplate: null,
  editorRecents: {},
  workGroups: {},
  paletteUsage: {},
  activeProject: null,
  navCollapsed: false,
  navSplit: null,
  navWidth: null,
  navOpenExpanded: false,
  fleetGreeted: false,
  fleetFolds: {},
  noticesEnabled: true,
  noticeCorner: null,
  noticeLife: null,
  noticeMedium: null,
  noticeOff: [],
  updatesEnabled: true,
  updateOnExit: false,
  sidePanelWidth: null,
  sidePanels: [],
  terminalNoticeSeen: false,
  terminalShell: null,
  terminalScreenReader: false,
};

const store = writable<UiState>(EMPTY);
export const uiState: Readable<UiState> = store;

let loaded = false;

/**
 * Reads the persisted state and applies the theme before the first paint. The
 * entry point awaits this BEFORE mounting, so a chosen theme never flashes its
 * opposite; calling it again returns the state already held.
 */
export async function loadUiState(): Promise<UiState> {
  if (loaded) return get(store);
  const state = { ...EMPTY, ...(await invoke<Partial<UiState>>("ui_state_load")) };
  state.workGroups ??= {};
  state.editorRecents ??= {};
  state.paletteUsage ??= {};
  state.fleetFolds ??= {};
  state.noticeOff ??= [];
  state.sidePanels ??= [];
  store.set(state);
  loaded = true;
  setNoticeLife(noticeSettings(state).life);
  applyTheme(state.theme ?? "system");
  applyReading(state.textScale, state.compact);
  return state;
}

function persist(next: UiState): void {
  store.set(next);
  if (loaded) void invoke("ui_state_save", { state: next });
}

/** Applies a theme choice to the document (system = follow the OS). */
export function applyTheme(choice: ThemeChoice): void {
  const root = document.documentElement;
  if (choice === "system") {
    root.removeAttribute("data-theme");
  } else {
    root.setAttribute("data-theme", choice);
  }
}

/** A newly created participant is linked only to the work it came from. */
export function linkParticipant(scope: string, parent: string, child: string): void {
  const state = get(store);
  const workGroups = joinWork(state.workGroups, scope, parent, child);
  if (workGroups !== state.workGroups) persist({ ...state, workGroups });
}

function applyReading(scale: number | null, compact: boolean) {
  const root = document.documentElement;
  root.style.fontSize = (scale === 110 || scale === 120 ? scale : 100) + "%";
  root.toggleAttribute("data-compact", compact);
}

export function setReading(textScale: number, compact: boolean) {
  applyReading(textScale, compact);
  persist({ ...get(store), textScale, compact });
}

export function setTheme(choice: ThemeChoice): void {
  applyTheme(choice);
  persist({ ...get(store), theme: choice });
}

export function setStoredLocale(locale: "es" | "en"): void {
  persist({ ...get(store), locale });
}

export function setLastView(view: string): void {
  const current = get(store);
  if (current.lastView === view) return;
  persist({ ...current, lastView: view });
}

export function setOpenWithTemplate(template: string): void {
  persist({ ...get(store), openWithTemplate: template.trim() || null });
}

/** Remembers the sidebar's folded state beside the theme and the geometry:
    a layout preference belongs with the other layout preferences (D3). */
export function setNavCollapsed(collapsed: boolean): void {
  persist({ ...get(store), navCollapsed: collapsed });
}

/** Remembers the split, on release and never mid-drag: this writes the whole
    object, and ~200 writes per drag would feed a race the host already has
    with its own load-modify-save of the window geometry (D3). */
export function setNavSplit(px: number | null): void {
  persist({ ...get(store), navSplit: px });
}

/** Remembers the sidebar's width, on release and never mid-drag, like the split. */
export function setNavWidth(px: number | null): void {
  persist({ ...get(store), navWidth: px });
}

/** Remembers whether the sidebar's open tabs are unfolded. */
export function setNavOpenExpanded(expanded: boolean): void {
  persist({ ...get(store), navOpenExpanded: expanded });
}

export function setActiveProject(root: string | null): void {
  persist({ ...get(store), activeProject: root });
}

/** The corner the notices float in, from the next one on. */
export function setNoticeCorner(corner: NoticeCorner): void {
  persist({ ...get(store), noticeCorner: corner });
}

/** How long a notice lives, from the next one on. Zero keeps it until closed. */
export function setNoticeLifeChoice(seconds: number): void {
  persist({ ...get(store), noticeLife: seconds });
  setNoticeLife(noticeSettings(get(store)).life);
}

/**
 * How the app says it outside its window: its own popup, the system's
 * notification, or nothing. The attention request keeps its own rule.
 */
export function setNoticeMedium(medium: NoticeMedium): void {
  persist({ ...get(store), noticeMedium: medium, noticesEnabled: medium !== "none" });
}

/** Switches a class of notice on or off. */
export function setNoticeOff(off: NoticeClass[]): void {
  persist({ ...get(store), noticeOff: off });
}

/** Turns the automatic check for new versions on or off. */
export function setUpdatesEnabled(on: boolean): void {
  persist({ ...get(store), updatesEnabled: on, updateOnExit: on && get(store).updateOnExit });
}

export function setUpdateOnExit(on: boolean): void {
  persist({ ...get(store), updateOnExit: on });
}

/** Remembers the side panel's width, on release and never mid-drag. */
export function setSidePanelWidth(px: number | null): void {
  persist({ ...get(store), sidePanelWidth: px });
}

/** The shell the panel's terminal opens; empty goes back to the default. */
export function setTerminalShell(program: string | null): void {
  persist({ ...get(store), terminalShell: program?.trim() || null });
}

/** The terminal's reading mode for screen readers, chosen by the person. */
export function setTerminalScreenReader(on: boolean): void {
  persist({ ...get(store), terminalScreenReader: on });
}

/** The person read the terminal's first line; it is not said again. */
export function setTerminalNoticeSeen(): void {
  persist({ ...get(store), terminalNoticeSeen: true });
}

/** Remembers what a conversation has in its side panel. */
export function rememberPanel(sessionId: string, memory: PanelMemory): void {
  const state = get(store);
  persist({ ...state, sidePanels: withPanel(state.sidePanels, sessionId, memory) });
}

/** A conversation that continues in a new session takes its panel with it. */
export function inheritPanel(from: string, to: string): void {
  const state = get(store);
  const kept = panelOf(state.sidePanels, from);
  if (kept.tabs.length === 0 || state.sidePanels.some((panel) => panel.id === to)) return;
  persist({ ...state, sidePanels: withPanel(state.sidePanels, to, kept) });
}

/** Marks the fleet acknowledgement as said, so it is never said twice. */
export function markFleetGreeted(): void {
  persist({ ...get(store), fleetGreeted: true });
}

/** Remembers that the person folded or unfolded a node of the fleet tree. */
export function setFleetFold(node: string, expanded: boolean): void {
  const current = get(store);
  if (current.fleetFolds[node] === expanded) return;
  persist({ ...current, fleetFolds: { ...current.fleetFolds, [node]: expanded } });
}

/** Records a palette invocation: recency + count drive the frecency order. */
export function recordPaletteUse(method: string): void {
  const current = get(store);
  const previous = current.paletteUsage[method] ?? { count: 0, lastAt: 0 };
  persist({
    ...current,
    paletteUsage: {
      ...current.paletteUsage,
      [method]: {
        count: previous.count + 1,
        lastAt: Math.floor(Date.now() / 1000),
      },
    },
  });
}

/** A frecency bonus for palette ranking: recent and frequent rise first. */
export function frecencyBonus(method: string): number {
  const usage = get(store).paletteUsage[method];
  if (!usage) return 0;
  const ageHours = (Date.now() / 1000 - usage.lastAt) / 3600;
  const recency = ageHours < 1 ? 30 : ageHours < 24 ? 20 : ageHours < 168 ? 10 : 4;
  return recency + Math.min(usage.count, 10) * 2;
}

/** The most recently opened files of a project, most recent first. */
export function recentFiles(project: string): string[] {
  return get(store).editorRecents[project] ?? [];
}

export function recordRecentFile(project: string, file: string): void {
  const current = get(store);
  const previous = current.editorRecents[project] ?? [];
  const next = [file, ...previous.filter((entry) => entry !== file)].slice(0, 20);
  persist({
    ...current,
    editorRecents: { ...current.editorRecents, [project]: next },
  });
}
