// SPDX-License-Identifier: Apache-2.0
// What the surfaces say about the agent's internal tools, in both languages
// (herramientas-internas-del-agente, Pantallas): the tool's row, the autonomy
// menu and the question where the session asks about everything.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { decidedWithoutAsking } from "../src/lib/event-words.ts";
import { messages, type Locale, type MessageKey } from "../src/lib/messages.ts";
import { askTitle } from "../src/lib/permission-ask.ts";
import type { PendingPermission } from "../src/lib/stores.ts";

const say = (locale: Locale) => (key: MessageKey, vars?: Record<string, string | number>) => {
  let text: string = messages[locale][key] ?? key;
  for (const [name, value] of Object.entries(vars ?? {})) text = text.replaceAll(`{${name}}`, String(value));
  return text;
};
const source = (path: string) => readFileSync(new URL(`../src/${path}`, import.meta.url), "utf8");

// Scenario: Una herramienta interna concedida dice por qué no se preguntó
test("the row of an internal tool says that nobody was asked, and whose tool it is", () => {
  const rule = { scope: "project", tool: "internal", commandPrefix: null, pathPrefix: null };
  assert.deepEqual(decidedWithoutAsking(rule), { by: "internal" });
  assert.equal(
    say("es")("conv.by.internal", { who: "Claude Code" }),
    "sin preguntar: herramienta interna de Claude Code",
  );
  assert.equal(
    say("en")("conv.by.internal", { who: "Claude Code" }),
    "not asked: an internal tool of Claude Code",
  );
  // In words of the surface and with the agent's name: the identifier the log
  // carries is not what a person reads in Spanish, and the name is never fixed.
  assert.ok(!/\binternal\b/.test(messages.es["conv.by.internal"]));
  for (const locale of ["es", "en"] as const) {
    assert.ok(messages[locale]["conv.by.internal"].includes("{who}"), locale);
  }
  // The desktop's conversation and the phone's read the same words.
  for (const view of ["lib/views/SessionDetail.svelte", "lib/components/MobileSessionLog.svelte"]) {
    assert.ok(source(view).includes('$t("conv.by.internal", { who'), view);
  }
  // On the phone the daemon's line is an element of its own with a mark no
  // text can draw, and the agent's reason is said as a reason: nothing the
  // agent wrote can read as the line.
  const phone = source("lib/components/MobileSessionLog.svelte");
  const line = phone.split('<p class="by" data-provenance="internal">')[1]?.split("</p>")[0] ?? "";
  assert.ok(line.includes("<Icon name=") && line.includes('$t("conv.by.internal", { who })'), line);
  assert.ok(!line.includes("part.reason") && !line.includes("part.title"), line);
  assert.ok(phone.includes('${$t("conv.tool.failed")}: ${part.reason}'));
});

// Scenario: El menú de autonomía nombra las herramientas internas
test("the autonomy menu says in which modes the internal tools pass", () => {
  assert.equal(
    messages.es["mode.none.hint"],
    "Leer el proyecto y las herramientas internas del agente pasan. Lo demás, lo que digan tus reglas.",
  );
  assert.equal(
    messages.es["mode.manual.hint"],
    "También lo que tus reglas permiten y las herramientas internas del agente.",
  );
  assert.equal(
    messages.en["mode.none.hint"],
    "Reading the project and the agent's internal tools pass. The rest, as your rules say.",
  );
  assert.equal(messages.en["mode.manual.hint"], "Also what your rules allow and the agent's internal tools.");
  // The two that do not change say what they said.
  assert.equal(messages.es["mode.semi.hint"], "Además, editar archivos del proyecto.");
  assert.ok(messages.es["mode.autonomous.hint"].endsWith("Un comando sin regla sigue preguntando."));
  // One catalogue for the desktop's menu, the launcher's and the phone's.
  for (const view of [
    "lib/components/AutonomyMenu.svelte",
    "lib/components/MobileAutonomy.svelte",
    "lib/views/Home.svelte",
  ]) {
    assert.ok(/mode\.\$\{[^}]+\}\.hint|mode\.none\.hint/.test(source(view)), view);
  }
});

// Scenario: Pregunta todo explica la herramienta interna
test("the question says that it is an internal tool and what it does not touch", () => {
  const waiting: PendingPermission = {
    requestId: "perm-1",
    sessionId: "s-1",
    tool: "other",
    summary: "ToolSearch",
    options: [
      { optionId: "allow_once", name: "Allow once", kind: "allow_once" },
      { optionId: "reject", name: "Reject", kind: "reject_once" },
    ],
    waitingSeconds: 0,
    expired: false,
    noRule: "manual",
    internal: true,
  };
  assert.equal(say("es")(askTitle(waiting), { who: "Claude Code" }), "Claude Code quiere usar una herramienta interna");
  assert.equal(say("en")(askTitle(waiting), { who: "Claude Code" }), "Claude Code wants to use an internal tool");
  assert.equal(
    messages.es["ask.internal.what"],
    "Organiza su propio trabajo: no toca tus archivos, no ejecuta comandos y no sale a la red.",
  );
  assert.equal(
    messages.en["ask.internal.what"],
    "It organises its own work: it does not touch your files, run commands or reach the network.",
  );
  // One component for the composer, the tray and the phone, and it says the
  // explanation only where the request is one.
  const ask = source("lib/components/PermissionAsk.svelte");
  assert.ok(ask.includes("{#if internal}") && ask.includes('$t("ask.internal.what")'));
  assert.ok(ask.includes("const internal = $derived(isInternal(item));"));
});
