// SPDX-License-Identifier: Apache-2.0
// The side panel of a session (paneles-a-un-gesto D1, D2): its bounds at the
// three window widths the design names, when it sits over the conversation,
// what its menu offers, what a chord asks for, and what each conversation
// remembers. Executed, not read: a panel whose floors are wrong takes the
// conversation's room.

import assert from "node:assert/strict";
import test from "node:test";

import {
  CLOSED,
  CONVERSATION_MIN_PX,
  PANEL_DEFAULT_PX,
  PANEL_ENTRIES,
  PANEL_MAX_SHARE,
  PANEL_MIN_PX,
  PANEL_STEP_PX,
  PANEL_TABS,
  REMEMBERED_PANELS,
  chordOf,
  chordWords,
  clampPanelWidth,
  closePanelTab,
  fitsBeside,
  maxPanelWidth,
  offeredEntries,
  openPanelTab,
  panelOf as read,
  projectFile,
  stepPanelWidth,
  stripTarget,
  togglePanel,
  withPanel,
  type PanelTab,
  type StoredPanel,
} from "../src/lib/side-panel.ts";

/** The sidebar's own default width: `clamp(216px, max(13.5rem, 17vw), 264px)`. */
const sidebar = (window: number) => Math.min(Math.max(216, window * 0.17), 264);
/** What is left for a session beside an unfolded sidebar. */
const areaAt = (window: number) => Math.floor(window - sidebar(window));

const key = (key: string, more: Partial<Parameters<typeof chordOf>[0]> = {}) => ({
  key,
  ctrlKey: true,
  metaKey: false,
  shiftKey: false,
  altKey: false,
  ...more,
});

// Scenario: La conversación no baja de su mínimo
test("the panel stops growing where the conversation reaches its minimum", () => {
  // At 1280 the area holds both: the default width is honoured as asked.
  const medium = areaAt(1280);
  assert.ok(fitsBeside(medium));
  assert.equal(clampPanelWidth(PANEL_DEFAULT_PX, medium), PANEL_DEFAULT_PX);
  // Dragged all the way towards the conversation, it stops at whichever comes
  // first: sixty per cent of the area, or what leaves the conversation 420 px.
  const widest = clampPanelWidth(99_999, medium);
  assert.equal(widest, maxPanelWidth(medium));
  assert.ok(medium - widest >= CONVERSATION_MIN_PX, `${medium} - ${widest}`);
  assert.ok(widest <= Math.floor(medium * PANEL_MAX_SHARE));

  // At 1600 the share is what stops it, and the conversation keeps far more.
  const wide = areaAt(1600);
  assert.equal(maxPanelWidth(wide), Math.floor(wide * PANEL_MAX_SHARE));
  assert.ok(wide - maxPanelWidth(wide) > CONVERSATION_MIN_PX);

  // An area that barely holds both: the conversation's floor is what stops it.
  const tight = CONVERSATION_MIN_PX + PANEL_MIN_PX + 40;
  assert.equal(maxPanelWidth(tight), PANEL_MIN_PX + 40);
  assert.equal(tight - clampPanelWidth(99_999, tight), CONVERSATION_MIN_PX);

  // And it never gets narrower than its own floor, whatever is asked.
  assert.equal(clampPanelWidth(0, wide), PANEL_MIN_PX);
  assert.equal(clampPanelWidth(PANEL_MIN_PX - 1, wide), PANEL_MIN_PX);
  // Fractional pixels from a pointer never reach the DOM.
  assert.equal(clampPanelWidth(400.4, wide), 400);
});

// Scenario: En una ventana estrecha se abre encima
test("where the two minimums do not fit, the panel sits over the conversation", () => {
  // The window at its minimum of 900 px with the sidebar unfolded: that case.
  assert.equal(areaAt(900), 684);
  assert.equal(fitsBeside(areaAt(900)), false);
  // The two other widths the design names hold both side by side.
  assert.equal(fitsBeside(areaAt(1280)), true);
  assert.equal(fitsBeside(areaAt(1600)), true);
  // The threshold is the sum of the two floors, exactly.
  assert.equal(fitsBeside(CONVERSATION_MIN_PX + PANEL_MIN_PX), true);
  assert.equal(fitsBeside(CONVERSATION_MIN_PX + PANEL_MIN_PX - 1), false);
  // The same 900 px window with the sidebar folded to its rail has the room.
  assert.equal(fitsBeside(900 - 56), true);
});

// Scenario: El borde se mueve con el teclado
test("the arrows move the edge one step, and Home and End go to its ends", () => {
  const area = areaAt(1600);
  // The edge is the panel's left side: left is wider, right is narrower.
  assert.equal(stepPanelWidth(480, "ArrowLeft", area), 480 + PANEL_STEP_PX);
  assert.equal(stepPanelWidth(480, "ArrowRight", area), 480 - PANEL_STEP_PX);
  assert.equal(stepPanelWidth(480, "Home", area), PANEL_MIN_PX);
  assert.equal(stepPanelWidth(480, "End", area), maxPanelWidth(area));
  // Stepping past either end lands on the end, never beyond it.
  assert.equal(stepPanelWidth(PANEL_MIN_PX, "ArrowRight", area), PANEL_MIN_PX);
  assert.equal(stepPanelWidth(maxPanelWidth(area), "ArrowLeft", area), maxPanelWidth(area));
  // Any other key is not the edge's.
  assert.equal(stepPanelWidth(480, "ArrowUp", area), null);
  assert.equal(stepPanelWidth(480, "a", area), null);
});

// Scenario: El panel nace cerrado
test("a conversation nobody opened a panel in has none", () => {
  const panelOf = read;
  assert.deepEqual(panelOf([], "s-1"), CLOSED);
  assert.deepEqual(panelOf(undefined, "s-1"), CLOSED);
  assert.equal(CLOSED.open, false);
  assert.deepEqual(CLOSED.tabs, []);
  // Another conversation's panel is not this one's.
  const other: StoredPanel[] = [{ id: "s-2", tabs: ["log"], front: "log", open: true }];
  assert.deepEqual(panelOf(other, "s-1"), CLOSED);
});

// Scenario: Cada conversación recuerda su panel
test("each conversation remembers its tabs and the one in front, the fifty most recent", () => {
  const tabs = ["changes", "files"] as PanelTab[];
  const can = ["changes", "files", "log", "tasks", "session"];
  const panelOf = (stored: readonly StoredPanel[] | undefined, id: string) => read(stored, id, can);
  // Changes and Files open, with Changes in front.
  let memory = openPanelTab(openPanelTab(CLOSED, "changes"), "files");
  memory = { ...memory, front: "changes" };
  let stored = withPanel([], "s-1", memory);
  // Going to another conversation, and coming back.
  stored = withPanel(stored, "s-2", openPanelTab(CLOSED, "log"));
  assert.deepEqual(panelOf(stored, "s-1"), { tabs, front: "changes", open: true });
  assert.deepEqual(panelOf(stored, "s-2"), { tabs: ["log"], front: "log", open: true });
  assert.equal(stored[0].id, "s-2", "the most recent is first");

  // Hidden, it keeps its tabs for when it is shown again.
  const hidden = togglePanel(memory, "changes");
  assert.deepEqual(hidden, { tabs, front: "changes", open: false });
  assert.deepEqual(togglePanel(hidden, "log"), { tabs, front: "changes", open: true });
  // Shown for the first time, it opens on what it is given rather than empty.
  assert.deepEqual(togglePanel(CLOSED, "log"), { tabs: ["log"], front: "log", open: true });

  // Opening a tab that is already there brings it to the front, once.
  assert.deepEqual(openPanelTab(memory, "files").tabs, tabs);
  assert.equal(openPanelTab(memory, "files").front, "files");
  // Closing the tab in front gives the front to its neighbour; the last one
  // closes the panel, and a conversation with nothing to keep is not kept.
  assert.deepEqual(closePanelTab(memory, "changes"), { tabs: ["files"], front: "files", open: true });
  assert.deepEqual(closePanelTab(closePanelTab(memory, "changes"), "files"), CLOSED);
  assert.deepEqual(withPanel(stored, "s-1", CLOSED).map((panel) => panel.id), ["s-2"]);
  assert.deepEqual(closePanelTab(memory, "log"), memory, "a tab that is not open is not closed");

  // Fifty conversations, and the oldest gives way.
  let many: StoredPanel[] = [];
  for (let n = 0; n < REMEMBERED_PANELS + 7; n += 1) many = withPanel(many, `s-${n}`, memory);
  assert.equal(many.length, REMEMBERED_PANELS);
  assert.equal(many[0].id, `s-${REMEMBERED_PANELS + 6}`);
  assert.deepEqual(panelOf(many, "s-0"), CLOSED, "the oldest is no longer remembered");
  assert.equal(panelOf(many, "s-7").open, true);

  // A file written by a later version: a tab this one cannot show is left
  // out, a front that is not among the tabs falls back, and no tabs is closed.
  const later = [
    { id: "s-1", tabs: ["chat", "files"], front: "chat", open: true },
    { id: "s-2", tabs: ["chat"], front: "chat", open: true },
  ];
  assert.deepEqual(panelOf(later, "s-1"), { tabs: ["files"], front: "files", open: true });
  assert.deepEqual(panelOf(later, "s-2"), { tabs: [], front: null, open: false });
  // And a tab this installation cannot show is not restored either.
  assert.deepEqual(read(stored, "s-1", ["files"]), { tabs: ["files"], front: "files", open: true });
});

// Scenario: Lo que no existe no se ofrece
test("the menu draws only what this installation can show, in the design's order", () => {
  // The design's whole list, in its order, with its four chords.
  assert.deepEqual(
    PANEL_ENTRIES.map((entry) => entry.id),
    ["changes", "files", "terminal", "log", "chat", "tasks", "session"],
  );
  const chords = Object.fromEntries(
    PANEL_ENTRIES.filter((entry) => entry.chord).map((entry) => [entry.id, entry.chord]),
  );
  assert.deepEqual(chords, {
    changes: { key: "d", shift: true },
    files: { key: "f", shift: true },
    terminal: { key: "`" },
    log: { key: "l", shift: true },
    chat: { key: ";" },
  });

  // An installation with no terminal in the panel: its entry is not drawn.
  const offered = offeredEntries(["changes", "files", "log", "tasks", "session"]);
  assert.deepEqual(
    offered.map((entry) => entry.id),
    ["changes", "files", "log", "tasks", "session"],
  );
  assert.ok(!offered.some((entry) => entry.id === "terminal" || entry.id === "chat"));
  // The rule the design draws above the side chat moves to what follows it.
  assert.deepEqual(offered.filter((entry) => entry.ruled).map((entry) => entry.id), ["tasks"]);
  // With them, they are drawn where the design puts them.
  const whole = offeredEntries(PANEL_ENTRIES.map((entry) => entry.id));
  assert.equal(whole[2].id, "terminal");
  assert.deepEqual(whole.filter((entry) => entry.ruled).map((entry) => entry.id), ["chat"]);
  // What this build offers is what it can show: the person's terminal
  // (terminal-en-el-panel) and no side chat yet.
  assert.ok(offeredEntries().every((entry) => (PANEL_TABS as readonly string[]).includes(entry.id)));
  assert.ok((PANEL_TABS as readonly string[]).includes("terminal"));
  assert.ok(!(PANEL_TABS as readonly string[]).includes("chat"));
  // And a rule never opens the menu.
  assert.equal(offeredEntries(["tasks", "session"])[0].ruled, false);
});

// Scenario: El acorde abre y enfoca
test("a chord asks for its tab, with the control key or the command key", () => {
  const all = ["changes", "files", "log", "tasks", "session"];
  assert.equal(chordOf(key("D", { shiftKey: true }), all), "changes");
  assert.equal(chordOf(key("f", { shiftKey: true }), all), "files");
  assert.equal(chordOf(key("L", { shiftKey: true }), all), "log");
  assert.equal(chordOf(key("b", { altKey: true }), all), "toggle");
  // On a Mac, the command key in place of the control key.
  assert.equal(chordOf(key("D", { ctrlKey: false, metaKey: true, shiftKey: true }), all), "changes");
  assert.equal(chordWords("Ctrl+Shift+D", true), "Cmd+Shift+D");
  assert.equal(chordWords("Ctrl+Shift+D", false), "Ctrl+Shift+D");

  // None of them is a chord the shell already has: without Shift, Ctrl+D,
  // Ctrl+F and Ctrl+L ask nothing of the panel, and neither does the bare key.
  assert.equal(chordOf(key("d"), all), null);
  assert.equal(chordOf(key("f"), all), null);
  assert.equal(chordOf(key("d", { ctrlKey: false, shiftKey: true }), all), null);
  assert.equal(chordOf(key("b"), all), null);
  assert.equal(chordOf(key("k"), all), null);
  // A key held down, and one that accepts a composition, ask nothing.
  assert.equal(chordOf(key("D", { shiftKey: true, repeat: true }), all), null);
  assert.equal(chordOf(key("D", { shiftKey: true, isComposing: true }), all), null);
  // The chord of what this installation lacks opens nothing.
  assert.equal(chordOf(key("`"), all), null);
  assert.equal(chordOf(key(";"), all), null);
  assert.equal(chordOf(key("D", { shiftKey: true }), ["log"]), null);
});

test("the arrows walk the strip of tabs and wrap at its ends", () => {
  const tabs = ["changes", "files", "log"] as PanelTab[];
  assert.equal(stripTarget(tabs, "changes", "ArrowRight"), "files");
  assert.equal(stripTarget(tabs, "log", "ArrowRight"), "changes");
  assert.equal(stripTarget(tabs, "changes", "ArrowLeft"), "log");
  assert.equal(stripTarget(tabs, "files", "Home"), "changes");
  assert.equal(stripTarget(tabs, "files", "End"), "log");
  assert.equal(stripTarget(tabs, "files", "x"), "files");
});

// Scenario: Una ruta de la conversación se abre en el panel
test("a path an agent named is a file of the project only when it is inside it", () => {
  // As agents write them: absolute, under the project's root.
  assert.equal(projectFile("/work/shop/src/cart/total.ts", "/work/shop"), "src/cart/total.ts");
  assert.equal(projectFile("/work/shop/src/cart/total.ts", "/work/shop/"), "src/cart/total.ts");
  assert.equal(projectFile("C:\\work\\shop\\src\\cart\\total.ts", "C:\\work\\shop"), "src/cart/total.ts");
  // Windows names a folder in any case, and a tool may mix its slashes.
  assert.equal(projectFile("c:/Work/Shop/src/a.ts", "C:\\work\\shop"), "src/a.ts");
  // Elsewhere the case is the name.
  assert.equal(projectFile("/Work/shop/src/a.ts", "/work/shop"), null);
  // Already relative to the project.
  assert.equal(projectFile("src/a.ts", "/work/shop"), "src/a.ts");
  assert.equal(projectFile("./src/a.ts", "/work/shop"), "src/a.ts");
  // A lane's own tree is under the project, and is read from there.
  assert.equal(
    projectFile("/work/shop/.meltemi/worktrees/a/src/a.ts", "/work/shop"),
    ".meltemi/worktrees/a/src/a.ts",
  );

  // Outside the project it is not one of its files: nothing to open.
  assert.equal(projectFile("/etc/hosts", "/work/shop"), null);
  assert.equal(projectFile("/work/shop-other/a.ts", "/work/shop"), null);
  assert.equal(projectFile("D:\\elsewhere\\a.ts", "C:\\work\\shop"), null);
  // Nothing that climbs, as the host itself refuses.
  assert.equal(projectFile("/work/shop/../secret", "/work/shop"), null);
  assert.equal(projectFile("../secret", "/work/shop"), null);
  // The root itself, nothing, and a session with no project.
  assert.equal(projectFile("/work/shop", "/work/shop"), null);
  assert.equal(projectFile("  ", "/work/shop"), null);
  assert.equal(projectFile("src/a.ts", null), null);
});
