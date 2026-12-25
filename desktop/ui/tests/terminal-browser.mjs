// SPDX-License-Identifier: Apache-2.0
// The person's terminal in the side panel, on the real shell over a fake
// daemon and a fake desktop host (terminal-en-el-panel). A browser cannot run
// a shell, so the host's `terminal` plugin is answered by the fixture, which
// records what it was asked and prints what a shell would: the emulator, the
// tab, the keys and the paste are the real ones.
import { mount, unmount } from "svelte";
import { emit } from "@tauri-apps/api/event";
import App from "../src/App.svelte";
import { setLocale } from "../src/lib/i18n";
import { keyOf, liveOf } from "../src/lib/live-terminals";
import "../src/app.css";
import {
  FRONT, assert, button, chord, field, front, inPanel, items, menu, one, openConversation, openTerminals,
  panel, pause, plus, printed, root, tabs, talk, until, words, world,
} from "./panels-fixture.mjs";

/** The tab in front's terminal, as the page draws it. */
const screen = () => one('[data-side-panel] [role="tabpanel"]:not([hidden]) [data-terminal]');
const keyboard = () => screen()?.querySelector("textarea");
/** Types text into the emulator the way the system's input does. */
const typed = (text) =>
  keyboard().dispatchEvent(new InputEvent("input", { data: text, inputType: "insertText", bubbles: true }));
const hostOf = (n) => openTerminals()[n];
/** Everything a terminal of the window holds, line by line. */
const buffer = (session, tab) => {
  const { term } = liveOf(keyOf(session, tab));
  const lines = [];
  for (let at = 0; at < term.buffer.active.length; at += 1) lines.push(term.buffer.active.getLine(at)?.translateToString(true) ?? "");
  return lines.join("\n");
};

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
  // What the shell printed is read from the emulator: a headless browser
  // paints when it pleases, and the bytes reaching it is what is asked.
  await until(() => buffer(FRONT, "terminal").includes("PS /meltemi-ide>"), "What the shell printed did not reach the terminal");
  assert(screen().querySelector(".xterm-rows"), "The emulator draws no rows");
  await until(() => inPanel() && document.activeElement === keyboard(), "The chord did not give the focus to the terminal");
  assert(words(screen().querySelector(".head")).includes("meltemi-ide"), "The tab's head does not name the session's folder");

  // --- the first time, it says whose it is (D1) ---------------------------------------
  const yours = () => screen().querySelector(".yours");
  assert(yours() && words(yours()).includes("Esta terminal es tuya. Lo que escribas no pasa por los permisos de Meltemi ni queda en el registro de la sesión."),
    "The first terminal does not say whose it is");
  [...yours().querySelectorAll("button")].find((b) => words(b) === "Entendido").click();
  await until(() => !yours() && world.saved.terminalNoticeSeen === true, "Got it did not put the line away for good");

  // --- what is typed goes to the shell, and only there ----------------------------
  const asked = world.asked.length;
  typed("git status");
  press(keyboard(), "Enter", { keyCode: 13 });
  await until(() => first.typed.join("") === "git status\r", `The shell received ${JSON.stringify(first.typed.join(""))}`);
  assert(world.asked.slice(asked).length === 0, "Typing in the terminal asked the daemon something");
  assert(world.notified.length === 0, "Typing in the terminal told the daemon something");

  // --- a selection goes to the composer as a quote, and nothing is sent (D1) ---------
  const actions = () => [...(screen().querySelector(".head .actions")?.querySelectorAll("button") ?? [])];
  assert(actions().length === 0, "With nothing selected the tab offers to send something");
  liveOf(keyOf(FRONT, "terminal")).term.selectAll();
  await until(() => actions().length === 2, "A selection does not offer to send it to the composer and to copy it");
  const sentBefore = world.sent.length;
  actions().find((b) => words(b) === "Enviar al compositor").click();
  await until(() => field().value.includes("> PS /meltemi-ide>"), "The selection did not reach the composer as a quote");
  assert(document.activeElement === field(), "Sending to the composer did not leave the focus in it");
  assert(world.sent.length === sentBefore && !world.asked.slice(asked).includes("session/direct"),
    "Sending to the composer sent something to the agent");
  field().value = "";
  field().dispatchEvent(new Event("input", { bubbles: true }));
  liveOf(keyOf(FRONT, "terminal")).term.clearSelection();
  await until(() => actions().length === 0, "Clearing the selection did not put its actions away");
  keyboard().focus();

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

  // --- a paste of several lines is shown and confirmed first (D5) -----------------
  const dialog = () => document.querySelector('[role="alertdialog"]');
  const six = "cd web\nnpm ci\nnpm run build\nnpm test\ngit add -A\ngit commit -m listo";
  const sent = typedNow().length;
  paste(keyboard(), six);
  await until(() => dialog(), "A paste of six lines was not shown before it was written");
  assert(words(dialog()).includes("Vas a pegar 6 líneas en la terminal"), "The confirmation does not say how many lines");
  assert(dialog().querySelector("[data-paste-lines]").textContent === six, "The confirmation does not show the lines");
  assert(typedNow().length === sent, "The lines reached the shell before they were confirmed");
  assert(document.activeElement === [...dialog().querySelectorAll("button")].find((b) => words(b) === "Cancelar"),
    "The confirmation does not start on Cancel");
  press(document.activeElement, "Escape", { keyCode: 27 });
  await until(() => !dialog(), "Escape did not cancel the paste");
  await until(() => document.activeElement === keyboard(), "Cancelling did not give the focus back to the terminal");
  assert(typedNow().length === sent, "A cancelled paste reached the shell");
  paste(keyboard(), six);
  await until(() => dialog(), "The paste was not shown again");
  [...dialog().querySelectorAll("button")].find((b) => words(b) === "Pegar").click();
  await until(() => typedNow().endsWith("git commit -m listo"), "The confirmed lines did not reach the shell");
  assert(typedNow().slice(sent).split("\r").length === 6, "The lines did not reach the shell as six lines");

  // --- a program cannot write to the clipboard ---------------------------------------
  const copiedBefore = world.copied.length;
  printed(first.id, "\x1b]52;c;bWVsdGVtaQ==\x07");
  await pause(80);
  assert(world.copied.length === copiedBefore, "A program wrote to the clipboard through an escape sequence");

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
  // The emulator is fitted when the browser reports the new size, which a
  // headless browser does on its own frames: it is given time for several.
  await patiently(() => first.cols > cols, () => `Widening the panel did not widen the shell (${cols} → ${first.cols})`);

  // --- hiding the panel keeps the shell; showing it shows the same one -------------
  chord("b", { altKey: true });
  await until(() => !panel(), "The panel did not hide");
  await pause(50);
  assert(openTerminals().length === 1 && world.terminals.closed.length === 0, "Hiding the panel ended the shell");
  chord("b", { altKey: true });
  await until(() => panel() && screen() && buffer(FRONT, "terminal").includes("PS /meltemi-ide>") &&
    screen().querySelector(".xterm") && liveOf(keyOf(FRONT, "terminal")).term.element?.isConnected,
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
  // With something running, the X asks first; Cancel keeps it.
  const third = hostOf(1);
  world.terminals.running[third.id] = true;
  const confirmation = () => document.querySelector('[role="alertdialog"]');
  one('[data-side-panel] button[aria-label="Cerrar Terminal 3"]').click();
  await until(() => confirmation(), "Closing a terminal with something running did not ask first");
  assert(words(confirmation()).includes("Hay un proceso en marcha en esta terminal. Cerrarla lo termina."),
    "The question does not say that closing ends what runs");
  [...confirmation().querySelectorAll("button")].find((b) => words(b) === "Cancelar").click();
  await until(() => !confirmation(), "Cancel did not close the question");
  assert(tabs().includes("Terminal 3") && !world.terminals.closed.includes(third.id), "Cancelling closed the terminal");
  one('[data-side-panel] button[aria-label="Cerrar Terminal 3"]').click();
  await until(() => confirmation(), "The question did not come back");
  [...confirmation().querySelectorAll("button")].find((b) => words(b) === "Cerrar").click();
  await until(() => world.terminals.closed.includes(third.id) && !tabs().includes("Terminal 3"), "Confirming did not end the terminal");
  // Where the host cannot tell, it asks every time.
  const fourth = hostOf(1);
  world.terminals.running[fourth.id] = null;
  one('[data-side-panel] button[aria-label="Cerrar Terminal 4"]').click();
  await until(() => confirmation() && words(confirmation()).includes("No se puede saber"), "A terminal the host cannot read did not ask before closing");
  [...confirmation().querySelectorAll("button")].find((b) => words(b) === "Cerrar").click();
  await until(() => !tabs().includes("Terminal 4"), "Terminal 4 did not close");
  assert(words(talk()).length > 0, "The conversation is gone");

  printed(first.id, "\r\nlisto\r\n");
  // Read from the emulator itself: a headless browser draws a tab that comes
  // back to the front when it pleases, and what is asked here is whether the
  // bytes reached this terminal and no other.
  await until(() => buffer(FRONT, "terminal").includes("listo"), "What the shell printed after the others closed did not reach its terminal");

  // --- the shell is chosen in Settings, and only there (D4) ---------------------------
  // The surface never names a program: the host reads the person's choice.
  assert(first.asked.sort().join() === "cols,cwd,events,rows", `The host was told what to open: ${first.asked}`);
  button("Ajustes").click();
  await until(() => document.getElementById("tab-settings-tools"), "Settings did not open");
  document.getElementById("tab-settings-tools").click();
  const shellField = () => [...root.querySelectorAll("input")].find((input) => input.getAttribute("aria-label") === "Shell de la terminal");
  await until(() => shellField() && shellField().placeholder.includes("pwsh.exe"), "Settings does not show the terminal's shell with the platform's default");
  shellField().value = "C:\\Program Files\\Git\\bin\\bash.exe";
  shellField().dispatchEvent(new Event("input", { bubbles: true }));
  button("Guardar", shellField().closest(".row")).click();
  await until(() => world.saved.terminalShell === "C:\\Program Files\\Git\\bin\\bash.exe", "Saving did not keep the chosen shell in the person's state");
  button("Restablecer", shellField().closest(".row")).click();
  await until(() => world.saved.terminalShell === null && shellField().value === "", "Reset did not go back to the platform's shell");

  // --- a screen reader, and less motion (D6) ------------------------------------------
  const shown = liveOf(keyOf(FRONT, "terminal"));
  assert(shown.term.options.cursorBlink === !matchMedia("(prefers-reduced-motion: reduce)").matches,
    "The cursor's blink does not follow the system's wish for less motion");
  assert(shown.term.options.screenReaderMode === false, "The terminal reads for a screen reader nobody runs");
  const reader = () => [...root.querySelectorAll('input[type="checkbox"]')].find((box) => words(box.closest("label")).includes("Leer la terminal con un lector de pantalla"));
  reader().click();
  await until(() => shown.term.options.screenReaderMode === true && world.saved.terminalScreenReader === true,
    "Turning on the reading mode in Settings did not reach the terminal");
  reader().click();
  await until(() => shown.term.options.screenReaderMode === false, "Turning off the reading mode did not reach the terminal");

  // --- closing the window with a terminal open asks first ------------------------------
  await emit("app:close-requested");
  await until(() => confirmation(), "Closing the window with a terminal open did not ask first");
  assert(words(confirmation()).includes("Hay una terminal abierta. Cerrar Meltemi termina su shell"),
    "The question does not say that closing ends the terminal");
  [...confirmation().querySelectorAll("button")].find((b) => words(b) === "Cancelar").click();
  await until(() => !confirmation(), "Cancel did not close the question");
  assert(!world.quit, "Cancelling closed the window");
  await emit("app:close-requested");
  await until(() => confirmation(), "The question did not come back");
  [...confirmation().querySelectorAll("button")].find((b) => words(b) === "Cerrar Meltemi").click();
  await until(() => world.quit, "Confirming did not close the window");

  await unmount(app);
  document.getElementById("result").textContent = "TERMINAL-BROWSER-PASS";
} catch (error) {
  document.getElementById("result").textContent = "FAIL " + error.stack;
}

async function patiently(predicate, message) {
  for (let at = 0; at < 600; at += 1) {
    if (predicate()) return;
    await pause(25);
  }
  throw Error(message());
}

function paste(target, text) {
  const data = new DataTransfer();
  data.setData("text/plain", text);
  target.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }));
}

function press(target, key, more = {}) {
  target.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...more }));
}
