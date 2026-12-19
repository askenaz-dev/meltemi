// SPDX-License-Identifier: Apache-2.0
// Which words of a permission request belong to the surface and which to the
// agent (pulido-de-la-sesion D5). The generic ones — allow once, reject — are
// said in the reader's language; a question's own options are the agent's and
// travel untouched, because what they say is the question.

import type { MessageKey } from "./messages";

export type PermissionWord = Extract<
  MessageKey,
  `permissions.option.${string}` | `permissions.kind.${string}`
>;

/**
 * The labels Meltemi's own adapters write and their exact equivalents, by the
 * kind ACP gives the option. Both have to match: the kind alone would translate
 * "Rewrite it" into "allow once" and lose what was asked.
 */
const GENERIC: Record<string, Record<string, PermissionWord>> = {
  allow_once: {
    "allow once": "permissions.option.once",
    allow: "permissions.option.once",
  },
  allow_always: {
    "allow for this session": "permissions.option.session",
    "allow always": "permissions.option.always",
    "always allow": "permissions.option.always",
  },
  reject_once: {
    reject: "permissions.option.reject",
    "reject once": "permissions.option.reject",
    deny: "permissions.option.reject",
  },
  reject_always: {
    "reject always": "permissions.option.rejectAlways",
    "always reject": "permissions.option.rejectAlways",
  },
};

/** The surface's word for a generic option, or `null`: the agent's own stands. */
export function optionWord(option: { name: string; kind?: string }): PermissionWord | null {
  return GENERIC[option.kind ?? ""]?.[option.name.trim().toLowerCase()] ?? null;
}

/**
 * Whether the choice outlives the session. ACP has one kind for "remember it",
 * and an option that says "for this session" is of that kind without lasting
 * beyond it: marking it as persistent would claim more than it does.
 */
export function persists(option: { name: string; kind?: string }): boolean {
  return (
    (option.kind === "allow_always" || option.kind === "reject_always") &&
    optionWord(option) !== "permissions.option.session"
  );
}

/** The surface's word when it has one; the agent's or the protocol's when not. */
export function inWords(
  translate: (key: PermissionWord) => string,
  word: PermissionWord | null,
  own: string,
): string {
  return word ? translate(word) : own;
}

/** ACP's tool kinds. */
const KINDS = new Set([
  "read",
  "edit",
  "delete",
  "move",
  "search",
  "execute",
  "think",
  "fetch",
  "switch_mode",
  "other",
]);

/** The word for the kind of operation, or `null` for one this build never met. */
export function kindWord(tool: string): PermissionWord | null {
  return KINDS.has(tool) ? (`permissions.kind.${tool}` as PermissionWord) : null;
}
