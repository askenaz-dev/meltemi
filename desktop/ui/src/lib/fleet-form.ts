// SPDX-License-Identifier: Apache-2.0
// What the forms of a configuration do with a refusal (flota-en-arbol design
// D5). The daemon says why as data — a reason and the field it is about — and
// this decides where it is shown and whether this build has words for it. No
// rule about names lives here: the daemon is the one place that knows them.

import type { DaemonError } from "./daemon";

/** The fields a form of this surface has. */
export type FormField = "label" | "contextVar";

/** The reasons this build says in its own words. */
export const KNOWN_REASONS = [
  "label_empty",
  "label_too_long",
  "label_invalid",
  "label_taken",
  "context_var_required",
  "context_var_invalid",
  "agent_unknown",
  "hand_written",
  "not_found",
] as const;

export type KnownReason = (typeof KNOWN_REASONS)[number];

export interface FormRefusal {
  /** The field it is shown beside; `null` puts it beside the button. */
  field: FormField | null;
  /** The reason, when this build has words for it. */
  reason: KnownReason | null;
  /**
   * The daemon's own text. Shown as it came when there is no reason this build
   * knows — in the same place a known one would have gone.
   */
  detail: string;
}

function isKnown(reason: unknown): reason is KnownReason {
  return typeof reason === "string" && (KNOWN_REASONS as readonly string[]).includes(reason);
}

/** The field a reason is about by its own name, for a refusal that names none. */
function fieldOfReason(reason: string): FormField | null {
  if (reason.startsWith("label_")) return "label";
  if (reason.startsWith("context_var_")) return "contextVar";
  return null;
}

/**
 * Reads what the bridge rejected with.
 *
 * `name` — the identifier — is a field of the contract that no form here has:
 * a refusal about it goes beside the button, with the daemon's text.
 */
export function readRefusal(raw: unknown): FormRefusal {
  const error = (raw ?? {}) as Partial<DaemonError>;
  const refused = error.subscriptionRefused;
  const said = error.detail || error.message || String(raw);
  const detail = error.remedy ? `${said} — ${error.remedy}` : said;
  const word = typeof refused?.reason === "string" ? refused.reason : "";
  const named =
    refused?.field === "label" || refused?.field === "contextVar" ? refused.field : null;
  const field = refused?.field === undefined ? fieldOfReason(word) : named;
  return { field, reason: isKnown(word) ? word : null, detail };
}

/**
 * What is plainly missing, said before asking: a form whose button is never
 * disabled has to answer a press on an empty field, and that answer needs no
 * daemon. Everything else about a name is the daemon's to judge.
 */
export function missingField(form: {
  label: string;
  contextVar: string;
  needsVar: boolean;
}): FormRefusal | null {
  if (!form.label.trim()) return { field: "label", reason: "label_empty", detail: "" };
  if (form.needsVar && !form.contextVar.trim()) {
    return { field: "contextVar", reason: "context_var_required", detail: "" };
  }
  return null;
}
