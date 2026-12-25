// SPDX-License-Identifier: Apache-2.0
// What the panel of an agent says before any path (flota-en-arbol design D7):
// how Meltemi handles it, in one sentence, and a path that reads whole.

import type { FleetAgent } from "./stores";

/**
 * How Meltemi handles an agent, as the key of one sentence (D7): through an
 * adapter of its own that travels with the installation, through an adapter
 * the person installs, by speaking ACP to the CLI itself, or as an agent the
 * person declared.
 */
export type Handling = "bundledAdapter" | "adapter" | "native" | "custom";

export function handlingOf(agent: FleetAgent): Handling {
  if (agent.source === "custom") return "custom";
  const adapter = (agent.layers ?? []).find((layer) => layer.kind === "adapter");
  if (!adapter) return "native";
  return adapter.bundled || adapter.source === "bundled" ? "bundledAdapter" : "adapter";
}

/**
 * A path in the pieces it may break between: each ends right after a
 * separator, so a line never ends inside a name (D7). Joined, the pieces are
 * the path, character for character — nothing is inserted into what is copied.
 */
export function pathPieces(path: string): string[] {
  return path.match(/[^\\/]*[\\/]+|[^\\/]+$/g) ?? (path ? [path] : []);
}
