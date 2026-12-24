// SPDX-License-Identifier: Apache-2.0
// A path that reads whole, and the sentence that says how an agent is handled
// (flota-en-arbol design D7).

import assert from "node:assert/strict";
import test from "node:test";

import { handlingOf, pathPieces } from "../src/lib/fleet-detail.ts";

type Agent = Parameters<typeof handlingOf>[0];

// Scenario: Una ruta larga no se parte dentro de un nombre
test("a Windows path is cut only after its separators, and joins back to itself", () => {
  const path = "C:\\Users\\ana.garcia\\AppData\\Roaming\\npm\\node_modules\\@anthropic-ai\\claude-code\\bin\\claude.exe";
  const pieces = pathPieces(path);
  assert.deepEqual(pieces, [
    "C:\\",
    "Users\\",
    "ana.garcia\\",
    "AppData\\",
    "Roaming\\",
    "npm\\",
    "node_modules\\",
    "@anthropic-ai\\",
    "claude-code\\",
    "bin\\",
    "claude.exe",
  ]);
  // Nothing is inserted and nothing is lost: what is shown is what is copied.
  assert.equal(pieces.join(""), path);
  // A hyphen or a dot inside a name is not a place to cut.
  assert.ok(pieces.includes("claude-code\\") && pieces.includes("ana.garcia\\"));
});

test("every kind of path is cut the same way", () => {
  for (const path of [
    "/home/ana/.local/share/meltemi/adapters/meltemi-acp-claude",
    "/Users/ana/Library/Application Support/Meltemi/adapters/codex-acp",
    "\\\\servidor\\compartido\\herramientas\\claude.cmd",
    "C:/tools/mixed\\separators/agent.exe",
    "relative\\dir\\",
  ]) {
    const pieces = pathPieces(path);
    assert.equal(pieces.join(""), path, path);
    for (const piece of pieces.slice(0, -1)) {
      assert.match(piece, /[\\/]$/, `${piece} of ${path} does not end at a separator`);
    }
    for (const piece of pieces) {
      // A separator is only ever at the end of a piece.
      assert.doesNotMatch(piece.replace(/[\\/]+$/, ""), /[\\/]/, piece);
    }
  }
  // A space is part of a name, not a place to cut.
  assert.ok(pathPieces("/Users/ana/Library/Application Support/x").includes("Application Support/"));
  assert.deepEqual(pathPieces("claude.exe"), ["claude.exe"]);
  assert.deepEqual(pathPieces(""), []);
});

// Scenario: La frase distingue el adaptador propio del ACP nativo
test("how an agent is handled goes by its layers and by who declared it", () => {
  const base = { id: "a", displayName: "A", source: "registry" } as Agent;
  const cli = { kind: "cli", bin: "a", detected: true } as const;

  // An adapter of Meltemi's own, found beside it or declared as travelling
  // with it even when it is missing.
  assert.equal(
    handlingOf({ ...base, layers: [cli, { kind: "adapter", bin: "x", detected: true, source: "bundled" }] }),
    "bundledAdapter",
  );
  assert.equal(
    handlingOf({ ...base, layers: [cli, { kind: "adapter", bin: "x", detected: false, bundled: true }] }),
    "bundledAdapter",
  );
  // An adapter the person installs.
  assert.equal(
    handlingOf({ ...base, layers: [cli, { kind: "adapter", bin: "x", detected: true, source: "path" }] }),
    "adapter",
  );
  // A single layer: the CLI speaks ACP itself.
  assert.equal(handlingOf({ ...base, layers: [cli] }), "native");
  assert.equal(handlingOf({ ...base, layers: undefined }), "native");
  // An agent the person declared, whatever its layers.
  assert.equal(handlingOf({ ...base, source: "custom", layers: [cli] }), "custom");
});
