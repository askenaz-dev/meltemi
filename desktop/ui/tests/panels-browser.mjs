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
  FRONT, LATER, LOG, OTHER, TEAM, TEAM_LANES, all, area, ask, assert, box, button, chord, composer,
  edge, field, front, inPanel, items, logged, menu, narrow, one, openConversation, overlaps, panel,
  pause, plus, press, pushed, root, shown, tabs, talk, until, words, workTogether, world,
} from "./panels-fixture.mjs";

try {
  setLocale("es");
  // Two of the conversations are one work with two agents.
  await workTogether(OTHER, LATER);
  const app = mount(App, { target: root });
  await openConversation("Migrar la cola de avisos");
  await until(() => words(talk()).includes("Voy a leer"), "The conversation did not read its log");

  // The header of the session, measured before anything is opened: one row,
  // which is what it stays at every width below.
  const head = () => one(".session > section > header");
  const tall = Math.round(box(head()).height);
  const oneRow = (where) => {
    const row = box(head());
    assert(head().children.length === 1 && head().querySelectorAll("select, details").length === 0,
      `${where}: the header carries a second row`);
    assert(Math.abs(Math.round(row.height) - tall) <= 1, `${where}: the header is ${Math.round(row.height)}px tall, and was ${tall}px`);
    for (const piece of [...head().querySelectorAll(".who > *, .tools > *")].filter(shown)) {
      const at = box(piece);
      assert(at.left >= row.left - 1 && at.right <= row.right + 1, `${where}: a piece of the header is pushed out of it`);
      assert(at.top >= row.top - 1 && at.bottom <= row.bottom + 1, `${where}: a piece of the header went to a second row`);
    }
    assert(shown(one("header .title")) && shown(one("header .identity")) && shown(one('header .tools button[aria-label="buscar en el registro…"]')),
      `${where}: the header lost who the session is, how it stands or its search`);
  };
  oneRow("with the panel closed");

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
  assert(!items().some((item) => /Chat lateral/.test(words(item))), "The menu offers what this installation does not have");
  // The desktop has the person's terminal (terminal-en-el-panel): its entry is
  // where the design puts it, third, with its chord. Its own scenario opens it.
  assert(words(items()[2]).includes("Terminal") && words(items()[2]).includes("Ctrl+`"), "The menu does not offer the terminal, third, with its chord");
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
  // The entry after the terminal: this scenario is about the panel's own tabs.
  const fourth = items()[3 % count];
  const wanted = words(fourth.querySelector(".name"));
  press(document.activeElement, "ArrowDown");
  press(document.activeElement, "ArrowDown");
  press(document.activeElement, "ArrowDown");
  document.activeElement.click();
  await until(() => panel() && front() === wanted, "Enter on the fourth entry did not open it in the panel");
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

  // --- the chord of the changes opens them, with the focus -----------------------
  panel().querySelector('button[aria-label="Cerrar el panel"]').click();
  await until(() => !panel(), "The panel did not close before the chord of the changes");
  assert(world.compared.length === 0, "The changes were asked for before anybody looked at them");
  field().focus();
  chord("D", { shiftKey: true });
  await until(() => panel() && front() === "Cambios" && inPanel(), "The chord of the changes did not open them with the focus");
  chord("D", { shiftKey: true });
  await until(() => document.activeElement === field(), "The chord of the changes did not give the focus back to the composer");
  assert(panel() && front() === "Cambios", "The chord of the changes closed its tab");

  // --- the list says what changed and how much -----------------------------------
  const changesTab = () => one('[data-side-panel] [role="tabpanel"]:not([hidden])');
  const fileRow = (name) => [...changesTab().querySelectorAll("button.file")].find((line) => line.dataset.path === name);
  const patch = () => changesTab().querySelector(".patch");
  const asks = () => world.compared.filter(([method]) => method === "session/changes").length;
  const refresh = () => changesTab().querySelector('button[aria-label="Actualizar"]').click();
  await until(() => fileRow("src/lib/notices.ts") && fileRow("src/lib/notice-place.ts"), "The changes tab does not list the files that changed");
  assert(world.compared[0][0] === "session/changes" && world.compared[0][1] === FRONT, "The list is not the daemon's answer for this session");
  const modified = words(fileRow("src/lib/notices.ts"));
  assert(modified.startsWith("M ") && modified.includes("modificado") && modified.includes("+12") && modified.includes("−3"),
    `A modified file does not say its kind in a sign and a word, and its lines: ${modified}`);
  const added = words(fileRow("src/lib/notice-place.ts"));
  assert(added.startsWith("A ") && added.includes("añadido") && added.includes("+48") && added.includes("−0"),
    `An added file does not say its kind in a sign and a word, and its lines: ${added}`);
  assert(words(fileRow("docs/avisos.md")).includes("renombrado") && words(fileRow("src/lib/tray.ts")).includes("borrado"),
    "A renamed or deleted file does not say what it is");
  assert(words(fileRow("assets/bell.png")).includes("binario") && !/[+−]\d/.test(words(fileRow("assets/bell.png"))),
    "A binary file is shown with lines nobody counted");
  const sum = words(changesTab().querySelector(".head"));
  assert(sum.includes("6 archivos") && sum.includes("+61") && sum.includes("−44") && sum.includes("desde"),
    `The head does not say how many files, how many lines and since when: ${sum}`);
  assert(words(changesTab()).includes("Incluye lo que tú cambiaste en la carpeta desde entonces."),
    "The tab does not say that it includes what the person changed");
  assert(!changesTab().querySelector("select"), "A conversation with one stretch offers to choose among several");

  // --- choosing a file shows its diff ---------------------------------------------
  fileRow("src/lib/notices.ts").click();
  await until(() => patch(), "Choosing a file did not show its diff");
  assert(words(patch()).includes("+export function pushNotice(text: string") && words(patch()).includes("-export function pushNotice(text) {"),
    "The diff on screen is not the file's");
  assert(patch().querySelector(".row.add") && patch().querySelector(".row.del") && patch().querySelector(".row.hunk"),
    "The diff does not tell its added lines from its removed ones");
  assert(fileRow("src/lib/notices.ts").getAttribute("aria-current") === "true", "The list does not say whose diff is on screen");
  assert(words(talk()).includes("Voy a leer") && !overlaps(box(talk()), box(panel())) && one(".session"),
    "Reading a diff left the session");
  // What cannot be shown is said in words, and so is a diff that was cut.
  fileRow("src/lib/notice-place.ts").click();
  await until(() => words(changesTab()).includes("El diff es demasiado grande: solo se muestra el principio."),
    "A diff over the bound does not say so in words");
  assert(patch() && words(patch()).includes("+// Where the notices float."), "A diff that was cut shows nothing of what was sent");
  fileRow("assets/bell.png").click();
  await until(() => words(changesTab()).includes("Es un archivo binario: no hay texto que mostrar."), "A binary file does not say why it has no diff");
  fileRow(".env.local").click();
  await until(() => words(changesTab()).includes("este archivo suele guardar secretos"), "A withheld file does not say why it has no diff");
  assert(!patch(), "A file whose content was withheld shows a diff");

  // --- from a file: mention it, copy its path, open it in the person's editor ----
  fileRow("src/lib/notices.ts").click();
  await until(() => patch(), "The diff did not come back");
  const sentBefore = world.sent.length;
  button("Mencionar", changesTab()).click();
  await until(() => field().value.includes("src/lib/notices.ts") && document.activeElement === field(),
    "Mentioning a file did not leave its path in the composer");
  await pause(120);
  assert(world.sent.length === sentBefore, "Mentioning a file sent something");
  field().value = "";
  field().dispatchEvent(new Event("input", { bubbles: true }));
  changesTab().querySelector('button[aria-label="Copiar ruta"]').click();
  await until(() => world.copied.at(-1) === "src/lib/notices.ts", "Copying did not put the file's path on the clipboard");
  // What was done is said by a notice, which keeps its corner with the panel
  // open: over the panel, and never over the composer.
  const said = () => [...root.querySelectorAll(".notices .notice")].find((node) => words(node).includes("ruta copiada"));
  await until(() => said(), "Copying a path raised no notice");
  const corner = box(said());
  assert(!overlaps(corner, box(composer())), "A notice sits over the composer with the panel open");
  const onTop = document.elementFromPoint(corner.left + corner.width / 2, corner.top + corner.height / 2);
  assert(onTop && said().contains(onTop), "A notice is drawn under the session's panel");
  assert(Math.abs(box(panel()).right - box(area()).right) < 1, "A notice pushed the panel out of its place");
  const openedBefore = world.opened.length;
  button("Abrir en el editor", changesTab()).click();
  await until(() => world.opened.length === openedBefore + 1 && world.opened.at(-1)[0] === "src/lib/notices.ts",
    "The file was not handed to the person's editor");
  fileRow("src/lib/tray.ts").click();
  await until(() => button("Abrir en el editor", changesTab())?.disabled, "A file that was deleted is offered to an editor");

  // --- a new write appears by itself ----------------------------------------------
  const asked = asks();
  const everything = world.changes[FRONT];
  world.changes[FRONT] = { ...everything, total: 7, added: 70,
    files: [...everything.files, { path: "src/lib/bandeja.ts", kind: "added", added: 9, removed: 0 }] };
  await logged(FRONT, "agent_update", { update: { sessionUpdate: "tool_call", toolCallId: "t-9", kind: "edit", status: "in_progress",
    title: "Write: /meltemi-ide/src/lib/bandeja.ts", locations: [{ path: "/meltemi-ide/src/lib/bandeja.ts" }] } });
  await pause(200);
  assert(asks() === asked, "The list was asked for again before the tool had ended");
  await logged(FRONT, "agent_update", { update: { sessionUpdate: "tool_call_update", toolCallId: "t-9", status: "completed" } });
  await until(() => fileRow("src/lib/bandeja.ts"), "A file the agent finished writing did not appear without a refresh");
  assert(asks() === asked + 1, `One write made the list be asked for ${asks() - asked} times`);
  assert(words(changesTab().querySelector(".head")).includes("7 archivos"), "The head did not follow the new write");
  // A tool that only reads changes nothing, and asks nothing.
  await logged(FRONT, "agent_update", { update: { sessionUpdate: "tool_call", toolCallId: "t-10", kind: "read", status: "completed", title: "Read: README.md" } });
  await pause(200);
  assert(asks() === asked + 1, "A tool that only read made the list be asked for again");
  // On demand, and what an empty answer says.
  world.changes[FRONT] = { ...everything, files: [], total: 0, added: 0, removed: 0 };
  refresh();
  await until(() => words(changesTab()).includes("Esta sesión no ha cambiado ningún archivo."), "A session that changed nothing does not say so");
  assert(asks() === asked + 2 && !changesTab().querySelector("button.file") && !patch(), "The refresh control did not ask again");
  world.changes[FRONT] = everything;
  refresh();
  await until(() => fileRow("src/lib/notices.ts"), "The list did not come back on a refresh");

  // --- what runs besides the turn: the header counts it and leads to Tasks --------
  const tally = () => all("header .tools button.tasks")[0];
  const tasksTab = () => one('[data-side-panel] [role="tabpanel"]:not([hidden])');
  const worker = (task) => [...tasksTab().querySelectorAll("li.worker")].find((line) => words(line).includes(task));
  assert(!tally(), "A session with nothing running besides its turn shows a count");
  plus("[data-side-panel]").click();
  await until(() => menu(), "The panel's own control did not open its menu");
  items().find((item) => words(item).includes("Tareas")).click();
  await until(() => front() === "Tareas" && words(tasksTab()).includes("Esta sesión no tiene nada corriendo aparte de su turno."),
    "An empty tasks tab does not say that nothing else is running");
  // A coordinator launches two workers, and a message waits for the turn.
  world.lead[FRONT] = TEAM;
  world.lanes = TEAM_LANES;
  await logged(FRONT, "lead_worker", { id: "w-1" });
  await logged(FRONT, "instruction_queued", { instruction: "Después, revisa la bandeja." });
  await until(() => tally() && words(tally()) === "3 tareas", "The header does not count what runs besides the turn");
  // Between the header and the conversation there is nothing else.
  assert(one(".session > section > header").nextElementSibling === one(".transcript"),
    "Something sits between the header and the conversation");
  assert(!talk().querySelector('[aria-label="Lead Agent"]'), "The coordinator's team takes room in the conversation's column");
  // The count leads to the tab, wherever the panel was.
  panel().querySelector('button[aria-label="Cerrar el panel"]').click();
  await until(() => !panel(), "The panel did not close before following the count");
  tally().click();
  await until(() => panel() && front() === "Tareas" && inPanel(), "Activating the count did not open the panel on Tasks");
  await until(() => worker("Mover la bandeja") && worker("Probar los avisos"), "The workers a coordinator launched are not in Tasks");
  // The header keeps its one row with the count in it, down to the
  // conversation's minimum width beside the widest panel.
  oneRow("with the count of tasks");
  press(edge(), "End");
  await until(() => Math.round(box(panel()).width) === Number(edge().getAttribute("aria-valuemax")), "End did not take the panel to its maximum with the count on screen");
  assert(Math.round(box(talk()).width) < 460, `The conversation is not at its minimum: ${box(talk()).width}px`);
  oneRow("at the conversation's minimum width");
  assert(shown(tally()) && words(tally()) === "3 tareas", "At the minimum width the header lost the count of tasks");
  press(edge(), "Home");
  await until(() => Math.round(box(panel()).width) === 320, "Home did not take the panel back to its minimum");
  assert(words(tasksTab().querySelector(".head")) === "2 trabajadores · 1 mensaje en cola", `The tab does not sum what it holds: ${words(tasksTab().querySelector(".head"))}`);
  const running = words(worker("Mover la bandeja"));
  assert(running.startsWith("▸") && running.includes("En curso") && running.includes("codex-cli") && running.includes("meltemi/avisos-bandeja"),
    `A worker does not say its state in a glyph and a word, its agent and its branch: ${running}`);
  const waiting = words(worker("Probar los avisos"));
  assert(waiting.startsWith("◌") && waiting.includes("En cola") && waiting.includes("claude-code"), `A waiting worker does not say so: ${waiting}`);
  assert(world.asked.includes("worktree/list"), "The branch of a worker is not the one of its worktree");
  // A worker that runs can be opened and stopped; one that waits has no session yet.
  assert(button("Abrir sesión", worker("Mover la bandeja")) && !button("Abrir sesión", worker("Probar los avisos")),
    "A worker is not offered to open by having a session");
  assert(!button("Detener", worker("Probar los avisos")), "A worker that is not running is offered to stop");
  button("Detener", worker("Mover la bandeja")).click();
  await until(() => world.notified.some(([method, params]) => method === "session/cancel" && params.sessionId === OTHER),
    "Stopping a worker did not cancel its own session's turn");
  assert(!world.notified.some(([, params]) => params.sessionId === FRONT), "Stopping a worker stopped the coordinator");
  // The message that waits, as it was written; sent, it leaves the queue.
  const queue = words(tasksTab());
  assert(queue.includes("En cola · 1") && queue.includes("Después, revisa la bandeja.") && queue.includes("Se envían cuando termine el turno"),
    "A message that waits for the turn is not in Tasks");
  await logged(FRONT, "prompt_sent", { text: "Después, revisa la bandeja." });
  await until(() => !words(tasksTab()).includes("En cola · 1") && words(tally()) === "2 tareas", "A message that was sent is still counted as waiting");
  // The team is done: nothing runs, and the header says nothing.
  world.lead[FRONT] = { ...TEAM, running: false, workers: TEAM.workers.map((item) => ({ ...item, status: "completed" })) };
  await logged(FRONT, "lead_worker", { id: "w-2" });
  await until(() => !tally() && words(worker("Mover la bandeja")).includes("Completada"), "A finished team is still counted as running");
  assert(words(worker("Mover la bandeja")).startsWith("✓"), "A finished worker does not say so with its glyph");

  // --- what the header's second row held is the Session tab ----------------------
  assert(!button("Añadir agente", head()) && !button("Cambiar perfil", head()), "The header still offers what moved to the Session tab");
  plus("[data-side-panel]").click();
  await until(() => menu(), "The panel's control did not open its menu for the session tab");
  items().find((item) => words(item.querySelector(".name")) === "Sesión").click();
  await until(() => front() === "Sesión" && inPanel() && button("Añadir agente", tasksTab()), "The Session tab does not offer to add an agent");
  assert(button("Cambiar configuración", tasksTab()), "The Session tab does not offer a variant of the profile");
  const facts = words(tasksTab().querySelector("dl"));
  assert(facts.includes("/meltemi-ide") && facts.includes(FRONT) && facts.includes("claude"),
    `The Session tab does not say the session's folder, its agent and its id: ${facts}`);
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
  oneRow("in the narrowest window");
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
  // Changes and Files open, with Changes in front: the log's tab is closed
  // from the keyboard, with Delete on it.
  const tabOf = (name) => all('[data-side-panel] [role="tab"]').find((tab) => words(tab) === name);
  tabOf("Registro").focus();
  press(tabOf("Registro"), "Delete");
  await until(() => !tabOf("Registro") && panel(), "Delete on a tab did not close it");
  assert(panel().contains(document.activeElement), "Closing a tab from the keyboard lost the focus");
  tabOf("Tareas").parentElement.querySelector("button.x").click();
  await until(() => !tabOf("Tareas"), "The X of a tab did not close it");
  tabOf("Sesión").parentElement.querySelector("button.x").click();
  await until(() => !tabOf("Sesión"), "The X of the session tab did not close it");
  chord("D", { shiftKey: true });
  await until(() => front() === "Cambios", "The chord of the changes did not bring them to the front");
  const kept = (id = FRONT) => world.saved.sidePanels?.find((entry) => entry.id === id);
  await until(() => kept()?.open === true && kept().front === "changes" && kept().tabs.join() === "files,changes",
    "What the conversation has open was not remembered");
  press(one("main"), "Escape");
  await until(() => button("Crear tres agentes"), "Escape did not go back to the list");
  button("Crear tres agentes").click();
  await until(() => all(".session").length === 1 && field() && words(talk()).includes("Empiezo por el plan"), "The other conversation did not open");
  assert(!panel(), "A conversation opened for the first time shows another one's panel");
  assert(!kept(OTHER), "A conversation with no panel was remembered");

  // --- with no restore point the tab says so, and lists what the log names -------
  chord("D", { shiftKey: true });
  await until(() => panel() && front() === "Cambios" && fileRow("notas/plan.md"), "With no restore point the files the agent touched are not listed");
  const bare = words(changesTab());
  assert(bare.includes("No hay punto de restauración: la carpeta no es un repositorio de git. Sin él no hay diff."),
    `With no restore point the tab does not say that there is no diff and why: ${bare}`);
  assert(bare.includes("Se listan los archivos que el agente tocó, según el registro."), "The tab does not say where its list comes from");
  assert(!bare.includes("Incluye lo que tú cambiaste"), "With no restore point the tab claims to compare the folder");
  const touched = words(fileRow("notas/plan.md"));
  assert(touched.startsWith("? ") && touched.includes("tocado") && !/[+−]\d/.test(touched), `A touched file claims lines nobody counted: ${touched}`);
  assert(!words(changesTab().querySelector(".head")).includes("desde"), "With no restore point the head says since when it compares");
  fileRow("notas/plan.md").click();
  await until(() => words(changesTab()).includes("No hay diff de este archivo: falta un punto de restauración con el que compararlo."),
    "A touched file does not say why it has no diff");
  assert(!patch(), "A file with no restore point shows a diff");
  // Its last tab closed, the conversation has no panel to remember.
  await until(() => kept(OTHER)?.open === true, "The panel of the other conversation was not remembered while it had one");
  tabOf("Cambios").parentElement.querySelector("button.x").click();
  await until(() => !panel() && !kept(OTHER), "A conversation whose last tab was closed is still remembered");

  // --- the participants of a work with several agents are in Tasks ----------------
  const others = () => all("header .tools button.tasks")[0];
  await until(() => others() && words(others()) === "1 tarea", "The other participant of the work is not counted in the header");
  others().click();
  await until(() => panel() && front() === "Tareas" && tasksTab().querySelectorAll(".participants li").length === 2,
    "The participants of a work with several agents are not in Tasks");
  assert(words(tasksTab().querySelector(".head")) === "2 participantes", "The tab does not say how many take part");
  const mates = [...tasksTab().querySelectorAll(".participants li")];
  const self = mates.find((mate) => mate.getAttribute("aria-current") === "true");
  const mate = mates.find((mate) => mate !== self);
  assert(self && words(self).includes("esta sesión") && !self.querySelector("button"), "The tab does not say which participant is the one on screen");
  assert(words(mate).includes("activa") && words(mate).includes("Seguir con los avisos"), `A participant does not say its state and what it is: ${words(mate)}`);
  assert(!tasksTab().querySelector("li.worker"), "A session that coordinates nobody lists workers");

  // --- a conversation with several stretches is compared from any of them --------
  // The other participant is opened from the tab.
  button("Abrir sesión", mate).click();
  await until(() => all(".session").length === 1 && field() && words(talk()).includes("Sigo donde lo dejamos"), "The later stretch did not open");
  chord("D", { shiftKey: true });
  const stretch = () => changesTab()?.querySelector("select");
  await until(() => panel() && fileRow("src/lib/tray.ts") && stretch()?.options.length === 2,
    "A conversation with two stretches does not offer to compare from either");
  assert(stretch().value === LATER && words(changesTab().querySelector(".head")).includes("1 archivo"),
    "The comparison does not start from the latest stretch");
  assert(words(stretch().closest("label")).includes("Comparar desde"), "The selector has no name");
  stretch().value = FRONT;
  stretch().dispatchEvent(new Event("change", { bubbles: true }));
  await until(() => fileRow("src/lib/notices.ts") && words(changesTab().querySelector(".head")).includes("6 archivos"),
    "Choosing the earlier stretch did not compare from its restore point");
  assert(world.compared.at(-1)[0] === "session/changes" && world.compared.at(-1)[1] === FRONT, "The earlier stretch was not the one asked about");
  fileRow("src/lib/notices.ts").click();
  await until(() => patch(), "The diff from the earlier stretch did not show");
  assert(world.compared.at(-1)[1] === FRONT && world.compared.at(-1)[2] === "src/lib/notices.ts", "The diff was not asked from the stretch chosen");

  press(one("main"), "Escape");
  await until(() => button("Migrar la cola de avisos"), "Escape did not go back to the list again");
  button("Migrar la cola de avisos").click();
  await until(() => panel() && tabs().join() === "Archivos,Cambios" && front() === "Cambios",
    "Coming back, the conversation did not show its panel as it was");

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
