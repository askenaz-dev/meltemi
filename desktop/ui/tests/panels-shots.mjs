// SPDX-License-Identifier: Apache-2.0
// Reaches one state of the side panel and stays there, for a picture
// (paneles-a-un-gesto 5.1). The state, the theme and the surface come in the
// address; `scripts/panels-shots.mjs` is what asks.
import { mount } from "svelte";
import App from "../src/App.svelte";
import { setLocale } from "../src/lib/i18n";
import "../src/app.css";
import {
  button, items, menu, openConversation, panel, plus, root, talk, until, words, world,
} from "./panels-fixture.mjs";

const query = new URLSearchParams(location.search);
const state = query.get("state") ?? "closed";
document.documentElement.setAttribute("data-theme", query.get("theme") ?? "dark");
world.stored = { ...world.stored, theme: query.get("theme") ?? "dark" };

/** Opens the entry of the "+" menu named `label`, from wherever the menu is. */
async function open(label) {
  (plus("header") ?? plus("[data-side-panel]")).click();
  await until(() => menu(), "The menu did not open");
  items().find((item) => words(item).includes(label)).click();
  await until(() => panel(), "The panel did not open");
}

try {
  setLocale("es");
  mount(App, { target: root });
  await openConversation(state === "changes-no-point" ? "Crear tres agentes" : "Migrar la cola de avisos");
  if (state === "menu") {
    plus("header").click();
    await until(() => menu(), "The menu did not open");
  } else if (state === "log" || state === "over") {
    await open("Registro");
  } else if (state === "changes") {
    await open("Cambios");
    const row = () => [...panel().querySelectorAll("button.file")].find((line) => line.dataset.path === "src/lib/notices.ts");
    await until(row, "The changes did not list their files");
    row().click();
    await until(() => panel().querySelector(".patch"), "The diff did not show");
  } else if (state === "changes-no-point") {
    await open("Cambios");
    await until(() => panel().querySelector("button.file"), "The touched files were not listed");
    panel().querySelector("button.file").click();
    await until(() => panel().querySelector("[data-diff-state]"), "The file did not say why it has no diff");
  } else if (state === "files") {
    // The way a person gets there: a file named in the conversation.
    await until(() => button("src/lib/notices.ts", talk()), "The conversation did not name the file");
    button("src/lib/notices.ts", talk()).click();
    await until(() => panel()?.querySelector(".reader"), "The file did not open in the panel");
  }
  document.getElementById("result").textContent = "SHOT-READY";
} catch (error) {
  // Said over the picture: a state that was not reached must not pass for one.
  const said = document.getElementById("result");
  said.hidden = false;
  said.style.cssText = "position:fixed;inset:0 0 auto 0;z-index:999;margin:0;padding:12px;background:#fff;color:#000;font:14px monospace;white-space:pre-wrap";
  said.textContent = "FAIL " + error.stack;
}
