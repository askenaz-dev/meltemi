// SPDX-License-Identifier: Apache-2.0
// Reaches one state of the side panel and stays there, for a picture
// (paneles-a-un-gesto 5.1). The state, the theme and the surface come in the
// address; `scripts/panels-shots.mjs` is what asks.
import { mount } from "svelte";
import App from "../src/App.svelte";
import { setLocale } from "../src/lib/i18n";
import "../src/app.css";
import {
  button, items, menu, one, openConversation, panel, plus, root, until, words, world,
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
  await openConversation("Migrar la cola de avisos");
  if (state === "menu") {
    plus("header").click();
    await until(() => menu(), "The menu did not open");
  } else if (state === "log" || state === "over") {
    await open("Registro");
  }
  document.getElementById("result").textContent = "SHOT-READY";
} catch (error) {
  document.getElementById("result").hidden = false;
  document.getElementById("result").textContent = "FAIL " + error.stack;
}
