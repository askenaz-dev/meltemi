// SPDX-License-Identifier: Apache-2.0
// Walking a tree of rows with the keyboard, after the WAI-ARIA `treegrid`
// pattern (flota-en-arbol design D1). Pure: it is told the rows and the key,
// and answers what should happen. It knows nothing of the fleet, so the
// sidebar can walk its own tree with it.

/** What the walk needs to know about a row. */
export interface GridRow {
  key: string;
  /** The key of the row it hangs from; `null` at the first level. */
  parent: string | null;
  /** Whether it has rows under it. */
  expandable: boolean;
  /** Whether those rows are shown. Meaningless on a row that has none. */
  expanded: boolean;
}

/** What a key asks for. The caller does it; nothing here changes a row. */
export type GridMove =
  | { type: "focus"; key: string }
  | { type: "expand"; key: string }
  | { type: "collapse"; key: string }
  | { type: "open"; key: string };

/**
 * The rows a person can see and reach: those whose every ancestor is open. A
 * row under a folded one is not in the answer, so no key ever lands on it.
 */
export function visibleRows<R extends GridRow>(rows: readonly R[]): R[] {
  const shown = new Map<string, boolean>();
  const visible: R[] = [];
  for (const row of rows) {
    // A row is listed after the one it hangs from, so its parent is decided.
    const seen = row.parent === null || shown.get(row.parent) === true;
    shown.set(row.key, seen && row.expandable && row.expanded);
    if (seen) visible.push(row);
  }
  return visible;
}

/**
 * Where the focus is when the row that had it can no longer be seen: on the
 * nearest row above it that can, and on the first row when there is none. A
 * focus left on a hidden row is a focus nobody can find.
 */
export function focusAfter(rows: readonly GridRow[], current: string | null): string | null {
  const visible = visibleRows(rows);
  const seen = new Set(visible.map((row) => row.key));
  const byKey = new Map(rows.map((row) => [row.key, row]));
  let at = current === null ? undefined : byKey.get(current);
  while (at) {
    if (seen.has(at.key)) return at.key;
    at = at.parent === null ? undefined : byKey.get(at.parent);
  }
  return visible[0]?.key ?? null;
}

/**
 * What a key does with the focus on `current`.
 *
 * | Key | Effect |
 * |---|---|
 * | ArrowDown, ArrowUp | the next or the previous visible row |
 * | ArrowRight | folded: unfold. Unfolded: its first child |
 * | ArrowLeft | unfolded: fold. A child: its parent |
 * | Home, End | the first and the last visible row, unfolding nothing |
 * | Enter | open the row's detail |
 *
 * `null` means the key does nothing here: the caller leaves it to the browser,
 * which is how Tab reaches a row's own controls and then leaves the tree.
 */
export function moveFor(
  rows: readonly GridRow[],
  current: string | null,
  key: string,
): GridMove | null {
  const visible = visibleRows(rows);
  if (visible.length === 0) return null;
  const at = visible.findIndex((row) => row.key === current);
  const focus = (index: number): GridMove | null => {
    const target = visible[index];
    return target && target.key !== current ? { type: "focus", key: target.key } : null;
  };
  // With the focus nowhere it can be seen, any walking key starts at the top.
  if (at === -1) {
    return ["ArrowDown", "ArrowUp", "ArrowRight", "ArrowLeft", "Home", "End"].includes(key)
      ? focus(key === "End" ? visible.length - 1 : 0)
      : null;
  }
  const row = visible[at];
  switch (key) {
    case "ArrowDown":
      return focus(at + 1);
    case "ArrowUp":
      return at > 0 ? focus(at - 1) : null;
    case "Home":
      return focus(0);
    case "End":
      return focus(visible.length - 1);
    case "ArrowRight":
      if (!row.expandable) return null;
      if (!row.expanded) return { type: "expand", key: row.key };
      // Unfolded, its first child is the row right under it.
      return visible[at + 1]?.parent === row.key ? focus(at + 1) : null;
    case "ArrowLeft":
      if (row.expandable && row.expanded) return { type: "collapse", key: row.key };
      return row.parent === null ? null : { type: "focus", key: row.parent };
    case "Enter":
      return { type: "open", key: row.key };
    default:
      return null;
  }
}
