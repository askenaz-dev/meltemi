// SPDX-License-Identifier: Apache-2.0
// Reaches one state of the side panel and stays there, for a picture
// (paneles-a-un-gesto 5.1). The state, the theme and the surface come in the
// address; `scripts/panels-shots.mjs` is what asks.
import { mount } from "svelte";
import App from "../src/App.svelte";
import Mobile from "../src/Mobile.svelte";
import { setLocale } from "../src/lib/i18n";
import "../src/app.css";
import {
  FRONT, LATER, TEAM, TEAM_LANES, button, items, logged, menu, openConversation, panel, plus, root,
  talk, until, words, workTogether, world,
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

/** The companion, connected, with the first conversation open. */
async function openOnThePhone() {
  mount(Mobile, { target: root });
  await until(() => button("Conectar"), "The companion did not offer to connect");
  const destination = root.querySelector("input");
  destination.value = "meltemi-lan:1:192.168.1.20:6768:fixture";
  destination.dispatchEvent(new Event("input", { bubbles: true }));
  await until(() => !button("Conectar").disabled, "The destination was not accepted");
  button("Conectar").click();
  await until(() => document.getElementById("mobile-session-" + FRONT), "The companion did not list the sessions");
  document.getElementById("mobile-session-" + FRONT).click();
  await until(() => document.getElementById("mobile-session-more"), "The session did not open on the phone");
}

/** One of the sheets of the session on the phone, by its name. */
async function openSheet(name) {
  document.getElementById("mobile-session-more").click();
  await until(() => button(name), "The session's control did not offer " + name);
  button(name).click();
  await until(() => document.getElementById("mobile-sheet-title"), "The sheet did not open");
}

/** Reaches the state asked for, on the surface asked for. */
async function reach() {
  if (query.get("surface") === "mobile") {
    await openOnThePhone();
    if (state === "phone-menu") {
      document.getElementById("mobile-session-more").click();
      await until(() => button("Cambios"), "The session's control did not open");
    } else if (state === "phone-changes") {
      await openSheet("Cambios");
      await until(() => root.querySelector("button[data-changed]"), "The changes did not list their files");
    } else if (state === "phone-diff") {
      await openSheet("Cambios");
      await until(() => root.querySelector("button[data-changed]"), "The changes did not list their files");
      root.querySelector("button[data-changed]").click();
      await until(() => root.querySelector(".patch"), "The diff did not show on the phone");
    } else if (state === "phone-tasks" || state === "phone-stop") {
      world.lead[FRONT] = TEAM;
      await logged(FRONT, "instruction_queued", { instruction: "Después, revisa la bandeja." });
      await openSheet("Tareas");
      await until(() => root.querySelector("li[data-worker]"), "The tasks did not list the workers on the phone");
      if (state === "phone-stop") {
        root.querySelector("li[data-worker] button").click();
        await until(() => root.querySelector('[role="alertdialog"]'), "The phone did not ask before stopping");
      }
    } else if (state === "phone-log") {
      await openSheet("Registro");
      await until(() => root.querySelector("ol li"), "The log did not show on the phone");
    }
    return;
  }
  if (state === "tasks") await workTogether(FRONT, LATER);
  mount(App, { target: root });
  await openConversation(state === "changes-no-point" ? "Crear tres agentes" : "Migrar la cola de avisos");
  if (state === "tasks") {
    // A coordinator with two workers, another participant, and a message that waits.
    world.lead[FRONT] = TEAM;
    world.lanes = TEAM_LANES;
    await logged(FRONT, "lead_worker", { id: "w-1" });
    await logged(FRONT, "instruction_queued", { instruction: "Después, revisa la bandeja." });
    await until(() => root.querySelector("header .tools button.tasks"), "The header did not count the tasks");
    root.querySelector("header .tools button.tasks").click();
    await until(() => panel()?.querySelector("li.worker code.branch"), "The tasks did not list the workers");
  } else if (state === "session") {
    await open("Sesión");
    await until(() => button("Añadir agente", panel()), "The session tab did not open");
  } else if (state === "menu") {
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
}

try {
  setLocale("es");
  await reach();
  document.getElementById("result").textContent = "SHOT-READY";
} catch (error) {
  // Said over the picture: a state that was not reached must not pass for one.
  const said = document.getElementById("result");
  said.hidden = false;
  said.style.cssText = "position:fixed;inset:0 0 auto 0;z-index:999;margin:0;padding:12px;background:#fff;color:#000;font:14px monospace;white-space:pre-wrap";
  said.textContent = "FAIL " + error.stack;
}
