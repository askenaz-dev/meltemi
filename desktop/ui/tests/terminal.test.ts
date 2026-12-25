// SPDX-License-Identifier: Apache-2.0
// The person's terminal in the side panel (terminal-en-el-panel D5): how its
// tabs are numbered and named, where its chord goes, its colours from the
// design system's tokens, and what the host's refusals say. Executed, not
// read.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import {
  CLOSED,
  PANEL_TABS,
  TERMINAL_TABS,
  chordOf,
  entryOf,
  isTerminalTab,
  nextTerminalTab,
  offeredEntries,
  openPanelTab,
  tabLabel,
  terminalToShow,
  type PanelTab,
} from "../src/lib/side-panel.ts";
import {
  TERMINAL_CONTRAST,
  TERMINAL_LIMIT,
  TERMINAL_SCROLLBACK,
  TERMINAL_TOKENS,
  folderName,
  lengthPx,
  refusalOf,
  terminalTheme,
} from "../src/lib/terminal.ts";

const key = (k: string, more: Record<string, unknown> = {}) => ({
  key: k, ctrlKey: true, metaKey: false, shiftKey: false, altKey: false, ...more,
});

test("the desktop offers the terminal, third in the menu, with its chord", () => {
  const offered = offeredEntries();
  assert.equal(offered[2].id, "terminal");
  assert.deepEqual(offered[2].chord, { key: "`" });
  assert.equal(chordOf(key("`")), "terminal");
  // On a Mac, with the command key.
  assert.equal(chordOf(key("`", { ctrlKey: false, metaKey: true })), "terminal");
  // The bare key, and the key with Shift, are the shell's.
  assert.equal(chordOf(key("`", { ctrlKey: false })), null);
  assert.equal(chordOf(key("`", { shiftKey: true })), null);
  for (const tab of TERMINAL_TABS) assert.ok((PANEL_TABS as readonly string[]).includes(tab));
});

// Scenario: El tope de terminales se dice
test("a conversation numbers its terminals from the lowest free, up to the cap", () => {
  assert.equal(TERMINAL_TABS.length, TERMINAL_LIMIT, "a conversation can hold the window's whole cap");
  let memory = CLOSED;
  const opened: PanelTab[] = [];
  for (;;) {
    const next = nextTerminalTab(memory.tabs);
    if (!next) break;
    opened.push(next);
    memory = openPanelTab(memory, next);
  }
  assert.deepEqual(opened, ["terminal", "terminal-2", "terminal-3", "terminal-4"]);
  assert.equal(nextTerminalTab(memory.tabs), null, "past the cap there is no fifth");
  // Closing the second frees its number for the next one.
  assert.equal(nextTerminalTab(["changes", "terminal", "terminal-3"]), "terminal-2");
  assert.equal(nextTerminalTab(["changes"]), "terminal");
});

test("a terminal is named Terminal, then Terminal 2, and every one is the terminal's entry", () => {
  assert.deepEqual(tabLabel("terminal"), { key: "panel.tab.terminal" });
  assert.deepEqual(tabLabel("terminal-2"), { key: "panel.tab.terminalN", n: 2 });
  assert.deepEqual(tabLabel("terminal-4"), { key: "panel.tab.terminalN", n: 4 });
  assert.deepEqual(tabLabel("files"), { key: "panel.tab.files" });
  for (const tab of TERMINAL_TABS) {
    assert.equal(entryOf(tab).id, "terminal");
    assert.ok(isTerminalTab(tab));
  }
  assert.ok(!isTerminalTab("files"));
  assert.ok(!isTerminalTab("terminal-5"));
});

test("the chord goes to the terminal in front, or else to the last one opened", () => {
  assert.equal(terminalToShow(CLOSED), null, "with none, the chord opens one");
  const two = { tabs: ["terminal", "files", "terminal-2"] as PanelTab[], front: "files" as PanelTab, open: true };
  assert.equal(terminalToShow(two), "terminal-2");
  assert.equal(terminalToShow({ ...two, front: "terminal" }), "terminal");
});

test("the colours come from the design system's tokens, in whatever theme is in force", () => {
  const tokens: Record<string, string> = { "--bg": " #10141c", "--text": "#e2e8f0", "--term-red": "#f87171" };
  const theme = terminalTheme((name) => tokens[name] ?? "");
  assert.equal(theme.background, "#10141c", "the terminal's background is the interface's");
  assert.equal(theme.foreground, "#e2e8f0");
  assert.equal(theme.red, "#f87171");
  assert.equal(theme.green, undefined, "a token that is not there is left to the emulator");

  // Every token the terminal reads is declared in the stylesheet, in light,
  // in dark and in both overrides of Settings.
  const css = readFileSync(new URL("../src/app.css", import.meta.url), "utf8");
  for (const token of new Set(Object.values(TERMINAL_TOKENS))) {
    const declared = css.split(`${token}:`).length - 1;
    assert.ok(declared >= 4 || ["--bg", "--text"].includes(token),
      `${token} is declared ${declared} times; light, dark and the two overrides need it`);
  }
  assert.ok(TERMINAL_CONTRAST >= 4.5, "every colour keeps the contrast text needs");
  assert.equal(TERMINAL_SCROLLBACK, 5000);
});

test("the terminal's text is the interface's monospace at its dense size", () => {
  assert.equal(lengthPx("0.8125rem", 16), 13);
  assert.equal(lengthPx("0.8125rem", 19.2), 16, "the text scale of Settings reaches it");
  assert.equal(lengthPx("13px", 16), 13);
  assert.equal(lengthPx("auto", 16), null);
});

test("the head names the session's folder by its last part", () => {
  assert.equal(folderName("/work/meltemi-ide"), "meltemi-ide");
  assert.equal(folderName("C:\\work\\meltemi-ide\\"), "meltemi-ide");
  assert.equal(folderName(null), "");
});

test("a refusal of the host is read as the host says it", () => {
  assert.deepEqual(refusalOf({ kind: "limit", detail: "at most 4", limit: 4 }), { kind: "limit", detail: "at most 4", limit: 4 });
  assert.deepEqual(refusalOf({ kind: "folder", detail: "gone" }), { kind: "folder", detail: "gone" });
  assert.deepEqual(refusalOf("boom"), { kind: "io", detail: "boom" });
});
