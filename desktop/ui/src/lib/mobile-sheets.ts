// SPDX-License-Identifier: Apache-2.0
// What of an opened session the companion shows as a sheet of its own, full
// screen and with its way back (paneles-a-un-gesto D8). They are not
// destinations of the bottom navigation, which stay four: each is something of
// the session one is looking at. Files and the terminal are not on the phone.

import type { MessageKey } from "./messages";

export type SessionSheet = "changes" | "log" | "tasks";

export interface SheetEntry {
  id: SessionSheet;
  /** The message key for its name: the desktop's own name for the same thing. */
  label: MessageKey;
}

/** The sheets, in the order the session's control offers them. */
export const SESSION_SHEETS: SheetEntry[] = [
  { id: "changes", label: "panel.tab.changes" },
  { id: "log", label: "panel.tab.log" },
  { id: "tasks", label: "panel.tab.tasks" },
];

/** The name of a sheet, as a message key. */
export function sheetLabel(sheet: SessionSheet): MessageKey {
  return SESSION_SHEETS.find((entry) => entry.id === sheet)?.label ?? "panel.tab.log";
}
