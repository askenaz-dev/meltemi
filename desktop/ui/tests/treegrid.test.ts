// SPDX-License-Identifier: Apache-2.0
// One case per key of the tree grid (flota-en-arbol design D1), and the one
// thing a walk must never do: land on a row nobody can see.

import assert from "node:assert/strict";
import test from "node:test";

import { focusAfter, moveFor, visibleRows, type GridRow } from "../src/lib/treegrid.ts";

function row(key: string, parent: string | null, expanded?: boolean): GridRow {
  return { key, parent, expandable: expanded !== undefined, expanded: expanded ?? false };
}

/**
 *   claude        (open)
 *     default
 *     trabajo
 *   codex         (folded)
 *     personal
 *   aider         (nothing under it)
 *   absent        (folded)
 *     gemini
 */
const rows: GridRow[] = [
  row("claude", null, true),
  row("default", "claude"),
  row("trabajo", "claude"),
  row("codex", null, false),
  row("personal", "codex"),
  row("aider", null),
  row("absent", null, false),
  row("gemini", "absent"),
];

const keys = (list: readonly GridRow[]) => list.map((r) => r.key);

test("only the rows under open rows can be seen", () => {
  assert.deepEqual(keys(visibleRows(rows)), ["claude", "default", "trabajo", "codex", "aider", "absent"]);
});

test("ArrowDown goes to the next visible row and stops at the last", () => {
  assert.deepEqual(moveFor(rows, "claude", "ArrowDown"), { type: "focus", key: "default" });
  // Past a folded row, to the next one in sight: never into what it hides.
  assert.deepEqual(moveFor(rows, "codex", "ArrowDown"), { type: "focus", key: "aider" });
  assert.equal(moveFor(rows, "absent", "ArrowDown"), null);
});

test("ArrowUp goes to the previous visible row and stops at the first", () => {
  assert.deepEqual(moveFor(rows, "aider", "ArrowUp"), { type: "focus", key: "codex" });
  assert.deepEqual(moveFor(rows, "codex", "ArrowUp"), { type: "focus", key: "trabajo" });
  assert.equal(moveFor(rows, "claude", "ArrowUp"), null);
});

// Scenario: La derecha despliega y luego baja
test("ArrowRight unfolds a folded row, and on an open one goes to its first child", () => {
  const first = moveFor(rows, "codex", "ArrowRight");
  assert.deepEqual(first, { type: "expand", key: "codex" });
  // The caller unfolds it; the same key then goes down.
  const unfolded = rows.map((r) => (r.key === "codex" ? { ...r, expanded: true } : r));
  assert.deepEqual(moveFor(unfolded, "codex", "ArrowRight"), { type: "focus", key: "personal" });
  // A row with nothing under it has nowhere to go.
  assert.equal(moveFor(rows, "aider", "ArrowRight"), null);
  assert.equal(moveFor(rows, "trabajo", "ArrowRight"), null);
});

// Scenario: La izquierda sube a la madre
test("ArrowLeft folds an open row, and from a child goes to its parent", () => {
  assert.deepEqual(moveFor(rows, "trabajo", "ArrowLeft"), { type: "focus", key: "claude" });
  assert.deepEqual(moveFor(rows, "claude", "ArrowLeft"), { type: "collapse", key: "claude" });
  // Already folded, at the first level: nothing above it.
  assert.equal(moveFor(rows, "codex", "ArrowLeft"), null);
  assert.equal(moveFor(rows, "aider", "ArrowLeft"), null);
});

// Scenario: Inicio y Fin llevan a los extremos
test("Home and End go to the first and the last visible row, unfolding nothing", () => {
  assert.deepEqual(moveFor(rows, "trabajo", "Home"), { type: "focus", key: "claude" });
  // The last row in sight is the folded group, not the agent inside it.
  assert.deepEqual(moveFor(rows, "claude", "End"), { type: "focus", key: "absent" });
  assert.equal(moveFor(rows, "claude", "Home"), null, "already there");
  assert.equal(moveFor(rows, "absent", "End"), null, "already there");
});

test("Enter opens the detail of the row that has the focus", () => {
  assert.deepEqual(moveFor(rows, "trabajo", "Enter"), { type: "open", key: "trabajo" });
  assert.deepEqual(moveFor(rows, "claude", "Enter"), { type: "open", key: "claude" });
});

// Scenario: Tab no recorre todas las filas
test("Tab and every other key are left to the browser", () => {
  for (const key of ["Tab", " ", "a", "Escape", "PageDown"]) {
    assert.equal(moveFor(rows, "claude", key), null, key);
  }
});

test("no key ever lands on a row under a folded one", () => {
  const hidden = new Set(["personal", "gemini"]);
  for (const from of keys(visibleRows(rows))) {
    for (const key of ["ArrowDown", "ArrowUp", "ArrowRight", "ArrowLeft", "Home", "End", "Enter"]) {
      const move = moveFor(rows, from, key);
      if (move?.type === "focus") {
        assert.ok(!hidden.has(move.key), `${key} from ${from} landed on ${move.key}`);
      }
    }
  }
});

test("with the focus nowhere in sight a walking key starts from an end", () => {
  assert.deepEqual(moveFor(rows, null, "ArrowDown"), { type: "focus", key: "claude" });
  assert.deepEqual(moveFor(rows, "personal", "ArrowUp"), { type: "focus", key: "claude" });
  assert.deepEqual(moveFor(rows, null, "End"), { type: "focus", key: "absent" });
  assert.equal(moveFor(rows, null, "Enter"), null, "there is no row to open");
  assert.equal(moveFor([], null, "ArrowDown"), null);
});

test("a focus left on a row that was folded away goes to the row that hides it", () => {
  assert.equal(focusAfter(rows, "trabajo"), "trabajo", "still in sight: it stays");
  assert.equal(focusAfter(rows, "personal"), "codex");
  assert.equal(focusAfter(rows, "gemini"), "absent");
  // A row that is gone altogether, or no focus at all: the first one.
  assert.equal(focusAfter(rows, "removed"), "claude");
  assert.equal(focusAfter(rows, null), "claude");
  assert.equal(focusAfter([], "anything"), null);
});
