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
  inTerminal,
  lengthPx,
  linkGesture,
  linksIn,
  pasteLines,
  pasteNeedsConfirming,
  quoted,
  cursorBlinks,
  readsAloud,
  refusalOf,
  terminalKeeps,
  terminalKey,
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

const press = (k: string, more: Record<string, unknown> = {}) => ({
  type: "keydown", key: k, ctrlKey: false, metaKey: false, shiftKey: false, altKey: false, ...more,
});

test("copy and paste take the platform's keys and leave the shell its own", () => {
  // Windows and Linux: Ctrl+Shift+C and Ctrl+Shift+V; Ctrl+C and Ctrl+V are the shell's.
  assert.equal(terminalKey(press("C", { ctrlKey: true, shiftKey: true }), false), "copy");
  assert.equal(terminalKey(press("V", { ctrlKey: true, shiftKey: true }), false), "paste");
  assert.equal(terminalKey(press("c", { ctrlKey: true }), false), "shell", "Ctrl+C interrupts, as in any terminal");
  assert.equal(terminalKey(press("v", { ctrlKey: true }), false), "shell");
  assert.equal(terminalKey(press("c", { metaKey: true }), false), "shell");
  // macOS: Cmd+C and Cmd+V; Ctrl+C is the shell's there too.
  assert.equal(terminalKey(press("c", { metaKey: true }), true), "copy");
  assert.equal(terminalKey(press("v", { metaKey: true }), true), "paste");
  assert.equal(terminalKey(press("c", { ctrlKey: true }), true), "shell");
  assert.equal(terminalKey(press("v", { ctrlKey: true, shiftKey: true }), true), "shell");
  // Anything else is the shell's.
  for (const other of [press("Escape"), press("1"), press("k", { ctrlKey: true }), press("F10")]) {
    assert.equal(terminalKey(other, false), "shell");
    assert.equal(terminalKey(other, true), "shell");
  }
});

// Scenario: Esc llega al programa
// Scenario: Siempre se sale con el teclado
test("in the terminal every key is the shell's but its own chord and the panel's", () => {
  const chord = (k: string, more: Record<string, unknown> = {}) => chordOf(key(k, more));
  // Its own chord goes back to the composer; the panel's toggle still hides it.
  assert.equal(terminalKeeps(chord("`")), false);
  assert.equal(terminalKeeps(chord("b", { altKey: true })), false);
  // The other chords of the panel, and every plain key, are the shell's.
  assert.equal(terminalKeeps(chord("D", { shiftKey: true })), true);
  assert.equal(terminalKeeps(chord("F", { shiftKey: true })), true);
  assert.equal(terminalKeeps(chord("L", { shiftKey: true })), true);
  assert.equal(terminalKeeps(null), true, "Escape, a digit, Ctrl+K and F10 are not chords of the panel");
  // What is inside a terminal is told by the page, not guessed.
  const inside = { closest: (selector: string) => (selector === "[data-terminal]" ? {} : null) };
  const outside = { closest: () => null };
  assert.equal(inTerminal(inside), true);
  assert.equal(inTerminal(outside), false);
  assert.equal(inTerminal(null), false);
  assert.equal(inTerminal({}), false);
});

// Scenario: Pegar varias líneas se confirma
test("a paste with a line ending is shown, line by line, before it is written", () => {
  const six = "cd web\nnpm ci\nnpm run build\nnpm test\ngit add -A\ngit commit -m listo\n";
  assert.ok(pasteNeedsConfirming(six));
  assert.equal(pasteLines(six).length, 6, "a final line ending does not add a seventh, empty line");
  assert.deepEqual(pasteLines("a\r\nb\rc"), ["a", "b", "c"], "every kind of line ending is one");
  // One line that ends in a line ending runs as it lands: it is confirmed too.
  assert.ok(pasteNeedsConfirming("rm -rf build\n"));
  assert.deepEqual(pasteLines("rm -rf build\n"), ["rm -rf build"]);
  // A plain word is written at once.
  assert.ok(!pasteNeedsConfirming("echo hola"));
});

test("a web address in the terminal is found whole, without the sentence around it", () => {
  assert.deepEqual(linksIn("Local: http://localhost:5173/ ready"), [{ start: 7, end: 29, url: "http://localhost:5173/" }]);
  assert.deepEqual(linksIn("see https://meltemi.dev/docs."), [{ start: 4, end: 28, url: "https://meltemi.dev/docs" }]);
  assert.deepEqual(linksIn("(https://example.com/a)").map((link) => link.url), ["https://example.com/a"]);
  assert.deepEqual(linksIn("https://en.wikipedia.org/wiki/Meltemi_(wind)").map((link) => link.url),
    ["https://en.wikipedia.org/wiki/Meltemi_(wind)"], "a bracket the address opened is its own");
  assert.deepEqual(linksIn("file:///etc/passwd and javascript:alert(1)"), [], "only web addresses");
  assert.deepEqual(linksIn("https:// nothing"), []);
});

test("a link opens only with the gesture: Ctrl+click, or Cmd+click on macOS", () => {
  assert.ok(linkGesture({ ctrlKey: true, metaKey: false }, false));
  assert.ok(!linkGesture({ ctrlKey: false, metaKey: false }, false), "a plain click selects text");
  assert.ok(!linkGesture({ ctrlKey: false, metaKey: true }, false));
  assert.ok(linkGesture({ ctrlKey: false, metaKey: true }, true));
  assert.ok(!linkGesture({ ctrlKey: true, metaKey: false }, true));
});

// Scenario: Enviar al compositor no envía
test("a selection of the terminal waits in the composer as a quote", () => {
  assert.equal(quoted("", "npm test\r\n✔ 290 pass\r\n"), "> npm test\n> ✔ 290 pass\n\n");
  assert.equal(quoted("Mira esto:", "error TS2304"), "Mira esto:\n\n> error TS2304\n\n", "it goes after what is being written");
  assert.equal(quoted("a", "x\n\ny"), "a\n\n> x\n>\n> y\n\n", "a blank line inside stays in the quote");
  assert.equal(quoted("a", "\n\n   \n"), "a", "an empty selection quotes nothing");
});

test("the terminal reads for a screen reader when the system or the person says so, and stills its cursor", () => {
  assert.equal(readsAloud(true, false), true, "a screen reader running turns it on");
  assert.equal(readsAloud(false, false), false);
  assert.equal(readsAloud(null, false), false, "where the system cannot be asked, it waits for the person");
  assert.equal(readsAloud(null, true), true);
  assert.equal(readsAloud(false, true), true, "the person's choice holds");
  assert.equal(cursorBlinks(true), false, "less motion: the cursor does not blink");
  assert.equal(cursorBlinks(false), true);
});
