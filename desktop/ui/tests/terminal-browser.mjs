// SPDX-License-Identifier: Apache-2.0
// The person's terminal in the side panel, on the real shell over a fake
// daemon and a fake desktop host (terminal-en-el-panel). A browser cannot run
// a shell, so the host's `terminal` plugin is answered by the fixture, which
// records what it was asked and prints what a shell would: the emulator, the
// tab, the keys and the paste are the real ones.
import { mount, unmount } from "svelte";
import App from "../src/App.svelte";
import { setLocale } from "../src/lib/i18n";
import { keyOf, liveOf } from "../src/lib/live-terminals";
import "../src/app.css";
import {
  FRONT, assert, chord, field, front, inPanel, items, menu, one, openConversation, openTerminals,
  panel, pause, plus, printed, root, tabs, talk, until, words, world,
} from "./panels-fixture.mjs";

/** The tab in front's terminal, as the page draws it. */
const screen = () => one('[data-side-panel] [role="tabpanel"]:not([hidden]) [data-terminal]');
const drawn = () => words(screen()?.querySelector(".xterm-rows"));
const keyboard = () => screen()?.querySelector("textarea");
/** Types text into the emulator the way the system's input does. */
const typed = (text) =>
  keyboard().dispatchEvent(new InputEvent("input", { data: text, inputType: "insertText", bubbles: true }));
const hostOf = (n) => openTerminals()[n];

try {
  setLocale("es");
  const app = mount(App, { target: root });
  await openConversation("Migrar la cola de avisos");

  // --- the chord opens a terminal in the session's folder, with the focus ------
  field().focus();
  chord("`");
  await until(() => panel() && front() === "Terminal" && screen(), "The terminal's chord did not open a Terminal tab");
  await until(() => openTerminals().length === 1, "Opening the tab did not start a shell in the host");
  const first = hostOf(0);
  assert(first.cwd === "/meltemi-ide", `The shell started in ${first.cwd}, not in the session's folder`);
  assert(first.cols > 10 && first.rows > 3, `The shell started at ${first.cols}x${first.rows}, not at the panel's size`);
  await until(() => drawn().includes("PS /meltemi-ide>"), "What the shell printed is not on screen");
  await until(() => inPanel() && document.activeElement === keyboard(), "The chord did not give the focus to the terminal");
  assert(words(screen().querySelector(".head")).includes("meltemi-ide"), "The tab's head does not name the session's folder");

  // --- what is typed goes to the shell, and only there ----------------------------
  const asked = world.asked.length;
  typed("git status");
  press(keyboard(), "Enter", { keyCode: 13 });
  await until(() => first.typed.join("") === "git status\r", `The shell received ${JSON.stringify(first.typed.join(""))}`);
  assert(world.asked.slice(asked).length === 0, "Typing in the terminal asked the daemon something");
  assert(world.notified.length === 0, "Typing in the terminal told the daemon something");

  // --- the keys are the shell's (D5) ------------------------------------------------
  const typedNow = () => first.typed.join("");
  keyboard().focus();
  press(keyboard(), "Escape", { keyCode: 27 });
  await until(() => typedNow().endsWith("\x1b"), "Escape did not reach the shell");
  assert(panel() && front() === "Terminal", "Escape in the terminal closed the panel");
  press(keyboard(), "1", { keyCode: 49 });
  typed("1");
  await until(() => typedNow().endsWith("1"), "A digit did not reach the shell");
  assert(one(".session") && panel() && front() === "Terminal", "A digit in the terminal changed the view");
  press(keyboard(), "D", { ctrlKey: true, shiftKey: true, keyCode: 68 });
  press(keyboard(), "k", { ctrlKey: true, keyCode: 75 });
  press(keyboard(), "p", { ctrlKey: true, keyCode: 80 });
  press(keyboard(), "F10", { keyCode: 121 });
  await until(() => typedNow().includes("\x0b") && typedNow().includes("\x10"), "Ctrl+K and Ctrl+P did not reach the shell");
  assert(front() === "Terminal" && !tabs().includes("Cambios"), "Ctrl+Shift+D in the terminal opened the changes");
  assert(!document.querySelector(".palette"), "Ctrl+K in the terminal opened the palette");
  assert(!root.querySelector("section.editor"), "Ctrl+P in the terminal opened a file");
  assert(!document.querySelector('.popup[role="menu"]'), "F10 in the terminal opened the menu bar");
  assert(document.activeElement === keyboard(), "A shortcut of the shell took the focus from the terminal");
  // The terminal's own chord always goes back to the composer, and returns.
  chord("`");
  await until(() => document.activeElement === field(), "The terminal's chord did not give the focus back to the composer");
  assert(panel() && front() === "Terminal", "Going back to the composer closed the terminal");
  chord("`");
  await until(() => document.activeElement === keyboard(), "The chord did not take the focus back to the terminal");

  // --- copy and paste with the platform's keys --------------------------------------
  liveOf(keyOf(FRONT, "terminal")).term.selectAll();
  press(keyboard(), "C", { ctrlKey: true, shiftKey: true, keyCode: 67 });
  await until(() => world.copied.some((text) => text.includes("PS /meltemi-ide>")), "Ctrl+Shift+C did not copy the selection");
  const before = typedNow().length;
  press(keyboard(), "V", { ctrlKey: true, shiftKey: true, keyCode: 86 });
  press(keyboard(), "c", { ctrlKey: true, keyCode: 67 });
  await until(() => typedNow().endsWith("\x03"), "Ctrl+C did not reach the shell as an interrupt");
  assert(typedNow().length === before + 1, "Ctrl+Shift+V typed something of its own");
  paste(keyboard(), "echo hola");
  await until(() => typedNow().endsWith("echo hola"), "A paste did not reach the shell");

  // --- its colours are the design system's -----------------------------------------
  const css = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  // The emulator paints its background on its scrolling surface, inline.
  const background = () =>
    [...screen().querySelectorAll(".xterm *")].find((node) => node.style.backgroundColor)?.style.backgroundColor;
  const rgb = (hex) => {
    const n = Number.parseInt(hex.replace("#", ""), 16);
    return `rgb(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255})`;
  };
  document.documentElement.setAttribute("data-theme", "dark");
  await until(() => background() === rgb(css("--bg")), `The terminal's background is ${background()}, not the dark theme's ${css("--bg")}`);
  document.documentElement.setAttribute("data-theme", "light");
  await until(() => background() === rgb(css("--bg")), `The terminal's background is ${background()}, not the light theme's ${css("--bg")}`);
  const live = liveOf(keyOf(FRONT, "terminal"));
  assert(live.term.options.scrollback === 5000, "The terminal does not keep 5,000 lines");
  assert(live.term.options.fontFamily.includes("Cascadia Mono"), "The terminal's font is not the interface's monospace");

  // --- it fits the panel's width ---------------------------------------------------
  const cols = first.cols;
  const edge = one('[data-side-panel] [role="separator"]');
  edge.focus();
  for (let n = 0; n < 6; n += 1) press(edge, "ArrowLeft");
  await until(() => first.cols > cols, `Widening the panel did not widen the shell (${cols} → ${first.cols})`);

  // --- hiding the panel keeps the shell; showing it shows the same one -------------
  chord("b", { altKey: true });
  await until(() => !panel(), "The panel did not hide");
  await pause(50);
  assert(openTerminals().length === 1 && world.terminals.closed.length === 0, "Hiding the panel ended the shell");
  chord("b", { altKey: true });
  await until(() => panel() && drawn().includes("PS /meltemi-ide>"),
    "Showing the panel again did not show the same terminal");

  // --- the menu opens another one, numbered, up to the window's cap ----------------
  for (const n of [2, 3, 4]) {
    plus("[data-side-panel]").click();
    await until(() => menu(), "The menu did not open");
    items().find((item) => words(item).includes("Terminal")).click();
    await until(() => front() === `Terminal ${n}` && openTerminals().length === n, `The menu did not open Terminal ${n}`);
  }
  plus("[data-side-panel]").click();
  await until(() => menu(), "The menu did not open");
  items().find((item) => words(item).includes("Terminal")).click();
  await until(() => words(document.body).includes("Ya hay 4 terminales abiertas en esta ventana"),
    "Past the cap, the refusal does not say the cap");
  assert(openTerminals().length === 4 && tabs().filter((name) => name.startsWith("Terminal")).length === 4,
    "Past the cap, a fifth terminal was opened");

  // --- the tab's X ends its shell --------------------------------------------------
  const second = hostOf(1).id;
  one('[data-side-panel] button[aria-label="Cerrar Terminal 2"]').click();
  await until(() => world.terminals.closed.includes(second), "Closing the tab did not end its shell");
  await until(() => !tabs().includes("Terminal 2"), "The closed terminal's tab is still there");
  for (const name of ["Terminal 3", "Terminal 4"]) {
    one(`[data-side-panel] button[aria-label="Cerrar ${name}"]`).click();
    await until(() => !tabs().includes(name), `${name} did not close`);
  }
  assert(words(talk()).length > 0, "The conversation is gone");

  printed(first.id, "\r\nlisto\r\n");
  await until(() => drawn().includes("listo"), "What the shell printed after the others closed is not on screen");

  await unmount(app);
  document.getElementById("result").textContent = "TERMINAL-BROWSER-PASS";
} catch (error) {
  document.getElementById("result").textContent = "FAIL " + error.stack;
}

function paste(target, text) {
  const data = new DataTransfer();
  data.setData("text/plain", text);
  target.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }));
}

function press(target, key, more = {}) {
  target.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...more }));
}
