// SPDX-License-Identifier: Apache-2.0
// Own line iconography (design system: iconos de línea, trazo 1.5, geometría
// del mark). Inline SVG paths — no icon font, no platform emoji, nothing
// remote. Every icon that carries state is paired with a visible or
// accessible label by its caller.

export type IconName =
  | "appearance" | "info" | "network" | "account" | "monitor"
  | "undo" | "redo" | "send" | "adjust"
  | "sessions"
  | "project"
  | "permissions"
  | "fleet"
  | "editor"
  | "analytics"
  | "identity"
  | "settings"
  | "search"
  | "plus"
  | "chevronDown"
  | "chevronRight"
  | "chevronLeft"
  | "close"
  | "check"
  | "warning"
  | "refresh"
  | "external"
  | "copy"
  | "save"
  | "diff"
  | "bell"
  | "alert"
  | "log"
  | "tasks";

/** Path data for a 24×24 viewBox, stroked (never filled). */
export const ICONS: Record<IconName, string> = {
  // Two asymmetric sails over a tapered hull: the mark's geometry.
  fleet: "M12 3v9M12 3l6 9h-6M12 6l-4 6h4M4 16h16l-2.5 4h-11z",
  appearance: "M12 3a9 9 0 1 0 0 18c2 0 2.6-1.7 1.6-3.1-1.1-1.5-.1-3.4 1.6-3.4H18c2 0 3-1.3 3-3.2A9 9 0 0 0 12 3ZM7 11h.5M10 7.5h.5M15 8h.5M7.5 15h.5",
  info: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 16v-5h-1m1-3v.2",
  network: "M9 3h6v5H9zM3 16h6v5H3zM15 16h6v5h-6zM12 8v4M6 16v-4h12v4",
  account: "M16 8a4 4 0 1 1-8 0 4 4 0 1 1 8 0ZM4 21v-1a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v1",
  monitor: "M3 4h18v13H3zM12 17v3M8 20h8",
  undo: "M9 5 3 11l6 6M3 11h11a6 6 0 0 1 6 6v2",
  redo: "M15 5l6 6-6 6M21 11H10a6 6 0 0 0-6 6v2",
  send: "M12 20V4M5 11l7-7 7 7",
  adjust: "M3 7h3m4 0h11M3 17h11m4 0h3M6 7a2 2 0 1 0 4 0 2 2 0 1 0-4 0M14 17a2 2 0 1 0 4 0 2 2 0 1 0-4 0",
  sessions: "M4 12h3l2.5-6 3 12 2.5-6H20",
  project: "M4 6h6l1.5 2H20v11H4zM4 6v13",
  permissions: "M12 3l7 3v6c0 4-3 6.5-7 8-4-1.5-7-4-7-8V6zM9 12l2 2 4-4",
  editor: "M4 5h9M4 10h6M4 15h5M13.5 17.5l6-6 2.5 2.5-6 6H13.5z",
  analytics: "M4 20V10M9.5 20V5M15 20v-7M20.5 20v-11",
  // Three linked nodes: a mesh. Deliberately NOT the agents' initials avatar —
  // that palette identifies agents, and a login whose initials collided would
  // render the same chip as one of them (identidad-propia design D6).
  identity:
    "M12 3.5a2 2 0 100 4 2 2 0 000-4zM5 16.5a2 2 0 100 4 2 2 0 000-4zM19 16.5a2 2 0 100 4 2 2 0 000-4zM10.8 8.2L6.6 15M13.2 8.2l4.2 6.8M7.5 18.5h9",
  settings: "M12 9.5a2.5 2.5 0 100 5 2.5 2.5 0 000-5zM4 12h2M18 12h2M12 4v2M12 18v2M6.5 6.5l1.5 1.5M16 16l1.5 1.5M17.5 6.5L16 8M8 16l-1.5 1.5",
  search: "M11 4a7 7 0 100 14 7 7 0 000-14zM16 16l4 4",
  plus: "M12 5v14M5 12h14",
  chevronDown: "M6 9.5l6 6 6-6",
  chevronRight: "M9.5 6l6 6-6 6",
  chevronLeft: "M14.5 6l-6 6 6 6",
  close: "M6 6l12 12M18 6L6 18",
  check: "M5 13l4.5 4.5L19 7",
  warning: "M12 4l8.5 15H3.5zM12 10v4M12 16.5v.5",
  refresh: "M20 12a8 8 0 11-2.5-5.8M20 4v4h-4",
  external: "M14 5h5v5M19 5l-7 7M10 6H6v12h12v-4",
  copy: "M9 9h10v11H9zM15 9V4H5v11h4",
  save: "M5 5h11l3 3v11H5zM8 5v5h7M8 15h8",
  diff: "M6 4v10a3 3 0 003 3h9M18 14l-3 3 3 3M9 4h9M13.5 8H9",
  // The tray of notices, and the notice that something waits for a decision.
  bell: "M6.5 16.5v-5a5.5 5.5 0 0111 0v5l1.5 2h-14zM10 20.5h4",
  alert: "M20 12a8 8 0 11-16 0 8 8 0 0116 0zM12 8v4.5M12 15.5v.5",
  // The session's record, line by line, and what runs beside its turn.
  log: "M5 6h14M5 12h14M5 18h9",
  tasks: "M4 6.5l1.5 1.5L8 5.5M4 12.5l1.5 1.5L8 11.5M4 18.5l1.5 1.5L8 17.5M11.5 7H20M11.5 13H20M11.5 19H20",
};
