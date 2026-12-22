// SPDX-License-Identifier: Apache-2.0

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import {
  accountWords,
  changeWords,
  deniesIn,
  enters,
  granted,
  leaves,
  reachWords,
  type FullTally,
} from "../src/lib/full-mode.ts";
import { messages, type Locale, type MessageKey } from "../src/lib/messages.ts";

/** The catalog's own words, as the surfaces read them. */
const say = (locale: Locale) => (key: MessageKey, vars?: Record<string, string | number>) => {
  let text: string = messages[locale][key] ?? key;
  for (const [name, value] of Object.entries(vars ?? {})) text = text.replaceAll(`{${name}}`, String(value));
  return text;
};
const tally = (some: Partial<FullTally>): FullTally => ({
  governing: 0, commands: 0, network: 0, outside: 0, removals: 0, other: 0, ...some,
});

// Scenario: El final del turno deja su cuenta
test("the account says how many calls and of what kind, and only the kinds that were used", () => {
  const stretch = tally({ commands: 9, outside: 2, governing: 3 });
  assert.equal(granted(stretch), 14);
  assert.equal(
    accountWords(stretch, say("es"), "es"),
    "Concedió 14 llamadas: 9 comandos, 2 fuera del proyecto y 3 archivos que cambian lo que el agente puede hacer.",
  );
  assert.equal(
    accountWords(tally({ commands: 1 }), say("es"), "es"),
    "Concedió 1 llamada: 1 comando.",
  );
  assert.equal(accountWords(tally({}), say("es"), "es"), "No concedió ninguna llamada.");
  assert.equal(
    accountWords(tally({ network: 1, removals: 2, other: 1 }), say("en"), "en"),
    "It granted 4 calls: 1 call to the network, 2 deletions or moves, and 1 more.",
  );
});

// Scenario: El final del turno deja su cuenta
// Scenario: Retomar dice que ya no rige
test("a change of autonomy is said as what it is: entered, left with its account, or left behind", () => {
  const es = say("es");
  const entered = { from: "semi", to: "full", until: "turn" as const, declaredBy: "meltemi-desktop" };
  assert.ok(enters(entered) && !leaves(entered));
  assert.deepEqual(changeWords(entered, es, "es"), {
    text: "Sin preguntas hasta que termine este turno.",
    files: [],
    left: false,
  });
  assert.equal(
    changeWords({ to: "full", until: "session" }, es, "es").text,
    "Sin preguntas toda la sesión.",
  );

  const left = {
    from: "full",
    to: "semi",
    cause: "turn_ended" as const,
    granted: tally({ commands: 2, governing: 1, governingFiles: [".claude/settings.json"] }),
  };
  assert.ok(leaves(left) && !enters(left));
  assert.deepEqual(changeWords(left, es, "es"), {
    text:
      "Sin preguntas terminó con el turno. Concedió 3 llamadas: 2 comandos y 1 archivo que cambia lo que el agente puede hacer.",
    files: [".claude/settings.json"],
    left: true,
  });
  assert.equal(
    changeWords({ from: "full", cause: "person", granted: tally({}) }, es, "es").text,
    "Saliste de sin preguntas. Ahora: «Según tus reglas». No concedió ninguna llamada.",
  );
  assert.match(
    changeWords({ from: "full", to: "manual", cause: "session_ended", granted: tally({ other: 1 }) }, es, "es").text,
    /^Sin preguntas terminó con la sesión\. Concedió 1 llamada: 1 más\.$/,
  );

  // The same stretch asked for again with another reach is not an exit.
  const again = { from: "full", to: "full", until: "session" as const };
  assert.ok(enters(again) && !leaves(again));

  assert.deepEqual(changeWords({ from: "full", to: "semi", cause: "resumed" }, es, "es"), {
    text: "Esta conversación corría sin preguntas. Ahora está en «Edita solo».",
    files: [],
    left: false,
  });
  // What is not about the mode keeps saying the mode it went to.
  assert.equal(changeWords({ from: "semi", to: "manual" }, es, "es").text, "Pregunta todo");
  assert.equal(changeWords({ from: "semi" }, es, "es").text, "Según tus reglas");
});

// Scenario: El modo se ve en tres sitios
test("the mode is always a word, with its reach beside it", () => {
  assert.equal(reachWords("turn", say("es")), "Sin preguntas · este turno");
  assert.equal(reachWords("session", say("en")), "No questions · the whole session");
  assert.equal(reachWords(undefined, say("es")), "Sin preguntas", "before the reach is known");
});

// Scenario: La advertencia dice si hay punto de restauración
test("the warning counts the written denies that reach the session", () => {
  const rule = (effect: string) => ({ rule: { effect } });
  assert.equal(deniesIn([rule("allow"), rule("deny"), rule("deny")]), 2);
  assert.equal(deniesIn([]), 0);
});

test("every kind and every cause of the contract has its words in both languages", () => {
  // Read from the contract, so a kind or a cause it gains cannot reach a
  // surface without words.
  const text = JSON.stringify(JSON.parse(
    readFileSync(new URL("../../../proto/schemas/v1/session-event.schema.json", import.meta.url), "utf8"),
  ));
  const causes = /"cause":\{"type":"string","enum":\[([^\]]+)\]/.exec(text)?.[1].replaceAll('"', "").split(",");
  assert.deepEqual(causes, ["person", "turn_ended", "session_ended", "resumed"]);
  const kinds = /"granted":\{.*?"required":\[([^\]]+)\]/.exec(text)?.[1].replaceAll('"', "").split(",");
  assert.deepEqual(kinds, ["governing", "commands", "network", "outside", "removals", "other"]);
  for (const locale of ["es", "en"] as const) {
    for (const kind of kinds!) {
      for (const form of ["one", "many"]) {
        assert.ok(messages[locale][`full.kind.${kind}.${form}` as MessageKey], `${locale} ${kind} ${form}`);
      }
    }
    for (const cause of causes!.filter((one) => one !== "resumed")) {
      assert.ok(messages[locale][`full.left.${cause}` as MessageKey], `${locale} ${cause}`);
    }
    assert.ok(messages[locale]["full.resumed"]);
  }
});
