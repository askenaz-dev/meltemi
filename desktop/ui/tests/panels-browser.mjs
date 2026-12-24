// SPDX-License-Identifier: Apache-2.0
// The side panel of a session, on the real shell over a fake daemon
// (paneles-a-un-gesto): it is born closed, its "+" menu is walked with the
// keyboard, a chord opens a tab and takes the focus and the same chord gives it
// back to the composer, the edge moves with the keyboard and stops where the
// conversation reaches its minimum, a narrow window puts the panel over the
// conversation and Escape closes it, and each conversation remembers its own.
import { mount, unmount } from "svelte";
import App from "../src/App.svelte";
import { setLocale } from "../src/lib/i18n";
import "../src/app.css";
import {
  FRONT, LOG, OTHER, all, area, ask, assert, box, button, chord, composer, edge, field, front,
  inPanel, items, menu, narrow, one, openConversation, overlaps, panel, pause, plus, press, pushed,
  root, tabs, talk, until, words, world,
} from "./panels-fixture.mjs";

try {
  setLocale("es");
  const app = mount(App, { target: root });
  await openConversation("Migrar la cola de avisos");
  await until(() => words(talk()).includes("Voy a leer"), "The conversation did not read its log");

  // --- the panel is born closed ------------------------------------------------
  assert(!panel(), "A conversation opened for the first time already shows a panel");
  assert(Math.abs(box(talk()).width - box(area()).width) < 1, "The conversation does not take the whole width of the session");
  assert(plus("header"), "The session's header offers no way to open the panel");
  assert(plus("header").getAttribute("aria-label") === "Abrir en el panel", "The control has no accessible name");

  // --- the menu is walked with the keyboard ------------------------------------
  plus("header").focus();
  plus("header").click();
  await until(() => menu(), "The menu did not open");
  assert(document.activeElement === items()[0], "Opening the menu did not put the focus on its first entry");
  assert(!items().some((item) => /Terminal|Chat lateral/.test(words(item))), "The menu offers what this installation does not have");
  for (const item of items()) {
    assert(item.querySelector("svg") && words(item).length > 0, "An entry of the menu has no name");
  }
  // Escape closes it and gives the focus back to the control that opened it.
  press(document.activeElement, "Escape");
  await until(() => !menu(), "Escape did not close the menu");
  assert(document.activeElement === plus("header"), "Escape did not give the focus back to the control");
  assert(one(".session"), "Escape on the menu left the session");
  // The arrows walk it and wrap; Enter opens the entry in the panel.
  plus("header").click();
  await until(() => menu(), "The menu did not open again");
  const count = items().length;
  press(document.activeElement, "ArrowDown");
  press(document.activeElement, "ArrowDown");
  assert(document.activeElement === items()[2 % count], "Two presses of the down arrow are not on the third entry");
  press(document.activeElement, "ArrowUp");
  press(document.activeElement, "ArrowUp");
  press(document.activeElement, "ArrowUp");
  assert(document.activeElement === items()[count - 1], "The up arrow does not wrap to the last entry");
  press(document.activeElement, "Home");
  const third = items()[2 % count];
  const wanted = words(third.querySelector(".name"));
  press(document.activeElement, "ArrowDown");
  press(document.activeElement, "ArrowDown");
  document.activeElement.click();
  await until(() => panel() && front() === wanted, "Enter on the third entry did not open it in the panel");
  assert(!plus("header") && plus("[data-side-panel]"), "With the panel open its strip carries the control, not the header");
  assert(panel().contains(document.activeElement), "Opening an entry did not give the focus to its tab");

  // --- the log is read beside the conversation ---------------------------------
  chord("L", { shiftKey: true });
  await until(() => front() === "Registro", "The chord of the log did not bring it to the front");
  assert(words(panel()).includes("session_started") && words(panel()).includes("checkpoint_created"),
    "The log tab does not show the session's events");
  assert(words(panel()).includes(`${LOG.length} eventos`), "The log does not count what was received");
  assert(words(talk()).includes("Voy a leer") && !words(talk()).includes("session_started"),
    "The conversation was replaced by the log instead of being read beside it");
  assert(!overlaps(box(talk()), box(panel())), "The panel is drawn over the conversation in a window that holds both");
  assert(!button("Registro", one("header")) && !button("Conversación", one("header")),
    "The header still carries a switch that replaces one reading with the other");
  // The conversation keeps its minimum, and the composer stays under it.
  assert(box(talk()).width >= 420, `The conversation is ${box(talk()).width}px wide beside the panel`);
  assert(box(composer()).right <= box(panel()).left + 1 && talk().contains(composer()),
    "The composer left the conversation's column");

  // --- a chord opens its tab and takes the focus; the same chord gives it back --
  panel().querySelector('button[aria-label="Cerrar el panel"]').click();
  await until(() => !panel(), "The panel did not close");
  field().focus();
  chord("L", { shiftKey: true });
  await until(() => panel() && front() === "Registro" && inPanel(), "The chord did not open the log with the focus in it");
  chord("L", { shiftKey: true });
  await until(() => document.activeElement === field(), "The same chord did not give the focus back to the composer");
  assert(panel() && front() === "Registro", "The same chord closed the tab");
  // The chord that shows and hides the panel keeps its tabs.
  const had = tabs().join();
  chord("b", { altKey: true });
  await until(() => !panel(), "The chord did not hide the panel");
  chord("b", { altKey: true });
  await until(() => panel() && tabs().join() === had && front() === "Registro", "The chord did not show the panel with its tabs");

  // --- a file is read without leaving the conversation ---------------------------
  const filesTab = () => one('[data-side-panel] [role="tabpanel"]:not([hidden])');
  const node = (name) => [...filesTab().querySelectorAll('[role="treeitem"]')].find((row) => words(row) === name);
  const reader = () => filesTab().querySelector(".reader");
  field().focus();
  chord("F", { shiftKey: true });
  await until(() => front() === "Archivos" && inPanel(), "The chord of the files did not open them with the focus");
  assert(document.activeElement.getAttribute("aria-label") === "Buscar en el proyecto", "Opening the files did not put the focus on their search");
  await until(() => node("README.md") && node("src"), "The files tab does not show the project's tree");
  assert(world.asked.includes("repo/map"), "The tree is not the one the Editor draws");
  assert(!node("notices.ts"), "A folder is drawn open before anybody opened it");
  // The arrows walk the tree; the right one opens a folder.
  node("src").focus();
  press(node("src"), "ArrowRight");
  await until(() => node("lib") && node("app.css"), "The right arrow did not open the folder");
  press(node("src"), "ArrowDown");
  assert(document.activeElement === node("app.css") || document.activeElement === node("lib"), "The down arrow did not move along the tree");
  node("lib").click();
  await until(() => node("stores.ts"), "A folder did not open on a press");
  node("stores.ts").click();
  await until(() => reader() && words(reader()).includes("export const notices = writable([]);"), "Choosing a file did not show its content in the panel");
  assert(words(reader()).includes("src/lib/stores.ts"), "The reader does not say which file it shows");
  assert(node("stores.ts").getAttribute("aria-selected") === "true", "The tree does not say which file is being read");
  assert(words(talk()).includes("Voy a leer") && !overlaps(box(talk()), box(panel())), "Reading a file took the conversation out of view");
  assert(!reader().querySelector("textarea, input, [contenteditable]"), "The reader of the panel can be written in");
  assert(world.read.at(-1) === "src/lib/stores.ts", "The file was not read through the host's contained read");
  // The search of the project, and a hit that opens on its line.
  const searchField = filesTab().querySelector(".search input");
  searchField.value = "pushNotice";
  searchField.dispatchEvent(new Event("input", { bubbles: true }));
  press(searchField, "Enter");
  await until(() => button("src/lib/notices.ts:12", filesTab()), "The search did not list its hit with file and line");
  button("src/lib/notices.ts:12", filesTab()).click();
  await until(() => reader()?.querySelector(".row.target"), "A hit did not open the file on its line");
  assert(words(reader().querySelector(".row.target")).includes("export function pushNotice"), "The reader marked another line than the hit's");
  // To edit, it leads outside: the person's own editor, on that line.
  button("Abrir con…", reader()).click();
  await until(() => world.opened.length === 1, "The reader did not offer the person's own editor");
  assert(world.opened[0][0] === "src/lib/notices.ts" && world.opened[0][1] === 12, "The person's editor was not sent the file and its line");
  assert(button("Abrir en el Editor", reader()), "The reader does not offer the Editor");

  // --- a path of the conversation opens in the panel ------------------------------
  panel().querySelector('button[aria-label="Cerrar el panel"]').click();
  await until(() => !panel(), "The panel did not close before following a path");
  const path = () => button("src/lib/notices.ts", talk());
  assert(path() && path().closest(".tool"), "A tool's file is not a control in its row");
  assert(!button("/etc/hosts", talk()) && words(talk()).includes("/etc/hosts"), "A file outside the project is offered as one to open");
  const readBefore = world.read.length;
  path().click();
  await until(() => panel() && front() === "Archivos" && reader() && words(reader()).includes("línea 1 de los avisos"),
    "Activating a path in a tool row did not open the file in the files tab");
  assert(world.read.length === readBefore + 1 && world.read.at(-1) === "src/lib/notices.ts", "The path was not read as a file of the project");
  assert(words(talk()).includes("Voy a leer"), "Following a path left the conversation");
  chord("L", { shiftKey: true });
  await until(() => front() === "Registro" && inPanel(), "The chord of the log did not come back to it");

  // --- a digit inside the panel does not change the view ------------------------
  one('[data-side-panel] [role="tabpanel"]').focus();
  assert(inPanel(), "The tab's body did not take the focus");
  press(document.activeElement, "2");
  press(document.activeElement, "a");
  await pause(60);
  assert(panel() && one(".session"), "A single key inside the panel changed the view of the shell");
  // Outside it, with the focus on nothing that writes, the same digit does.
  // (Checked last, below: it leaves the conversation.)

  // --- the edge moves with the keyboard, within its bounds ----------------------
  const widthOf = () => Math.round(box(panel()).width);
  const whole = Math.round(box(area()).width);
  assert(edge().getAttribute("aria-label") === "Ancho del panel", "The edge has no accessible name");
  assert(Number(edge().getAttribute("aria-valuenow")) === widthOf(), "The edge does not declare its value");
  assert(edge().getAttribute("aria-valuemin") === "320", "The edge does not declare its minimum");
  const before = widthOf();
  edge().focus();
  press(edge(), "ArrowLeft");
  await until(() => widthOf() === before + 16, "The left arrow did not widen the panel one step");
  press(edge(), "ArrowRight");
  await until(() => widthOf() === before, "The right arrow did not narrow it back");
  press(edge(), "Home");
  await until(() => widthOf() === 320, "Home did not take the panel to its minimum");
  press(edge(), "End");
  await until(() => widthOf() === Number(edge().getAttribute("aria-valuemax")), "End did not take the panel to its maximum");
  assert(whole - widthOf() >= 420, `At its widest the panel leaves the conversation ${whole - widthOf()}px`);
  assert(widthOf() <= Math.floor(whole * 0.6), "The panel takes more than sixty per cent of the area");
  await until(() => world.saved.sidePanelWidth === widthOf(), "The width was not remembered");
  // Dragged towards the conversation, it stops where the conversation would
  // drop below its minimum.
  const grip = box(edge());
  const drag = (type, x) => edge().dispatchEvent(new PointerEvent(type, { pointerId: 1, clientX: x, bubbles: true }));
  press(edge(), "Home");
  await until(() => widthOf() === 320, "Home did not take the panel to its minimum again");
  edge().setPointerCapture = () => {};
  drag("pointerdown", box(edge()).left + 4);
  drag("pointermove", 0);
  await until(() => widthOf() > 320, "Dragging the edge did not move it");
  assert(Math.round(box(talk()).width) >= 420, `Dragging left the conversation ${box(talk()).width}px`);
  drag("pointerup", 0);
  void grip;
  // No layout animation on the panel or on what it resizes.
  for (const node of [panel(), talk(), area()]) {
    const style = getComputedStyle(node);
    assert(style.transitionDuration.split(",").every((d) => parseFloat(d) === 0) && style.animationName === "none",
      "Opening or resizing the panel animates the layout");
  }

  // --- a question that waits stays in the composer ------------------------------
  world.queue = [ask];
  await pushed("permission/changed", { pending: world.queue });
  await until(() => one(".composer .ask"), "The question did not reach the composer");
  panel().querySelector('button[aria-label="Cerrar el panel"]').click();
  await until(() => !panel(), "The panel did not close");
  chord("L", { shiftKey: true });
  await until(() => panel(), "The chord did not open the panel with a question waiting");
  assert(one(".composer .ask") && composer().contains(one(".composer .ask")), "Opening the panel moved the question out of the composer");
  assert(!overlaps(box(composer()), box(panel())), "The panel covers the composer and its question");

  // --- a narrow window: the panel sits over the conversation, Escape closes it --
  narrow(900);
  await until(() => panel() && one(".panelHost.over"), "A narrow window did not put the panel over the conversation");
  const over = box(panel());
  const conversation = box(one(".transcript"));
  assert(Math.abs(over.left - conversation.left) < 2 && Math.abs(over.right - conversation.right) < 2
    && Math.abs(over.top - conversation.top) < 2 && Math.abs(over.bottom - conversation.bottom) < 2,
    "Over the conversation, the panel does not take exactly its room");
  assert(!overlaps(over, box(composer())), "Over the conversation, the panel covers the composer");
  assert(one(".composer .ask"), "The question left the composer when the panel went over the conversation");
  assert(button("Volver a la conversación", panel()), "Over the conversation there is no visible way back to it");
  assert(one(".transcript").inert, "What the panel covers can still take the focus");
  assert(!edge(), "Over the conversation there is no edge to move");
  field().focus();
  press(field(), "Escape");
  await until(() => !panel(), "Escape did not close the panel that covered the conversation");
  assert(one(".session") && !one(".transcript").inert, "Escape left the session, or left the conversation unreachable");
  chord("L", { shiftKey: true });
  await until(() => panel(), "The panel did not open again over the conversation");
  button("Volver a la conversación", panel()).click();
  await until(() => !panel(), "The way back to the conversation did not close the panel");
  // Wide again, it is beside the conversation again, with the width it had.
  chord("L", { shiftKey: true });
  await until(() => one(".panelHost.over"), "The panel did not open over the conversation");
  narrow(0);
  await until(() => panel() && !one(".panelHost.over") && edge(), "Widening the window did not put the panel back beside the conversation");
  assert(!overlaps(box(talk()), box(panel())), "Back in a wide window the panel still covers the conversation");
  // A window of 1600 px: there the share of the area is what stops the panel,
  // and a width chosen there is borrowed, not rewritten, by a narrower window.
  narrow(1600);
  await until(() => Math.round(box(area()).width) > 1300, "The surface did not take the wider window");
  press(edge(), "End");
  await until(() => widthOf() === Math.floor(box(area()).width * 0.6), "At 1600 px the panel does not stop at sixty per cent of the area");
  const chosen = widthOf();
  narrow(0);
  await until(() => widthOf() < chosen && Math.round(box(talk()).width) >= 420, "Back at 1280 px the panel kept a width that leaves the conversation under its minimum");
  assert(world.saved.sidePanelWidth === chosen, "A narrower window rewrote the width the person chose");
  world.queue = [];
  await pushed("permission/changed", { pending: [] });

  // --- each conversation remembers its own panel --------------------------------
  const kept = () => world.saved.sidePanels?.find((entry) => entry.id === FRONT);
  await until(() => kept()?.open === true && kept().front === "log" && kept().tabs.join() === "files,log",
    "What the conversation has open was not remembered");
  press(one("main"), "Escape");
  await until(() => button("Crear tres agentes"), "Escape did not go back to the list");
  button("Crear tres agentes").click();
  await until(() => all(".session").length === 1 && field(), "The other conversation did not open");
  assert(!panel(), "A conversation opened for the first time shows another one's panel");
  press(one("main"), "Escape");
  await until(() => button("Migrar la cola de avisos"), "Escape did not go back to the list again");
  button("Migrar la cola de avisos").click();
  await until(() => panel() && tabs().join() === "Archivos,Registro" && front() === "Registro",
    "Coming back, the conversation did not show its panel as it was");
  assert(!world.saved.sidePanels.some((entry) => entry.id === OTHER), "A conversation with no panel was remembered");

  // --- the Editor, from the reader: the one way out of the session ---------------
  chord("F", { shiftKey: true });
  await until(() => front() === "Archivos" && reader(), "The files tab did not keep the file it was showing");
  button("Abrir en el Editor", reader()).click();
  await until(() => root.querySelector("section.editor"), "The reader did not lead to the Editor");

  await unmount(app);
  document.getElementById("result").textContent = "PANELS-BROWSER-PASS";
} catch (error) {
  document.getElementById("result").textContent = "FAIL " + error.stack;
}
