// SPDX-License-Identifier: Apache-2.0
// Reaches one state of the person's terminal and stays there, for a picture
// (terminal-en-el-panel). Evidence for a person to look at, not a test:
// `scripts/terminal-shots.mjs` asks, with the state and the theme in the address.
import { mount } from "svelte";
import App from "../src/App.svelte";
import { setLocale } from "../src/lib/i18n";
import "../src/app.css";
import { chord, field, openConversation, openTerminals, panel, printed, root, until, world } from "./panels-fixture.mjs";

const query = new URLSearchParams(location.search);
const state = query.get("state") ?? "tab";
document.documentElement.setAttribute("data-theme", query.get("theme") ?? "dark");
// The theme the surface reads from its state as it starts.
world.stored = { ...world.stored, theme: query.get("theme") ?? "dark" };

const ESC = "\x1b";
/** What a session of work prints, with the colours programs ask for. */
const SESSION = [
  `${ESC}[32mmeltemi-ide${ESC}[0m on ${ESC}[35mmain${ESC}[0m via ${ESC}[33mnode v26${ESC}[0m`,
  "PS /meltemi-ide> git status --short",
  ` ${ESC}[31mM${ESC}[0m desktop/ui/src/lib/terminal.ts`,
  ` ${ESC}[31mM${ESC}[0m desktop/src/terminal.rs`,
  `${ESC}[32m??${ESC}[0m desktop/ui/tests/terminal.test.ts`,
  "PS /meltemi-ide> npm test --prefix desktop/ui",
  `${ESC}[32m✔${ESC}[0m the colours come from the design system's tokens ${ESC}[90m(0.4ms)${ESC}[0m`,
  `${ESC}[32m✔${ESC}[0m a paste with a line ending is shown before it is written ${ESC}[90m(0.2ms)${ESC}[0m`,
  `${ESC}[36mℹ${ESC}[0m tests 290  ${ESC}[32mpass 290${ESC}[0m  ${ESC}[31mfail 0${ESC}[0m`,
  `${ESC}[33mwarn${ESC}[0m  Local: ${ESC}[4mhttp://localhost:1420/${ESC}[0m`,
  `${ESC}[1;34mbold blue${ESC}[0m ${ESC}[1;31mbold red${ESC}[0m ${ESC}[1;32mbold green${ESC}[0m ${ESC}[1;33mbold yellow${ESC}[0m ${ESC}[1;35mmagenta${ESC}[0m ${ESC}[1;36mcyan${ESC}[0m`,
  "PS /meltemi-ide> ",
].join("\r\n");

try {
  setLocale("es");
  mount(App, { target: root });
  await openConversation("Migrar la cola de avisos");
  field().focus();
  chord("`");
  await until(() => panel() && openTerminals().length === 1, "The terminal did not open");
  await new Promise((resolve) => setTimeout(resolve, 100));
  printed(openTerminals()[0].id, "\x1b[2J\x1b[H" + SESSION);
  if (state === "paste") {
    const keyboard = root.querySelector("[data-terminal] textarea");
    const data = new DataTransfer();
    data.setData("text/plain", "cd web\nnpm ci\nnpm run build\nnpm test\ngit add -A\ngit commit -m listo\n");
    keyboard.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }));
    await until(() => document.querySelector('[role="alertdialog"]'), "The paste was not shown");
  }
  document.getElementById("result").textContent = "READY";
} catch (error) {
  document.getElementById("result").textContent = "FAIL " + error.stack;
}
