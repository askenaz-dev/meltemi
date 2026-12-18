// SPDX-License-Identifier: Apache-2.0
// What the update notice shows, when it may open on its own, and what is left in
// the status bar (aviso-de-version-en-calma). Pure: the host decides what is new
// and whether anything is asked of the network.

import type { UpdateRow } from "./updates";

/**
 * How often an open app asks the host again. The host answers from memory until
 * a day has passed, so this is not a request an hour: it is how soon a computer
 * that wakes from sleep finds out (D1).
 */
export const CHECK_EVERY_MS = 60 * 60 * 1000;

/** The rows with a newer version this app can apply, dismissed or not (D3). */
export function applicable(rows: UpdateRow[]): UpdateRow[] {
  return rows.filter((row) => row.action === "apply" && row.state === "newer");
}

/**
 * Whether an answer opens the card. Never whether it closes it: the host leaves
 * out of `notice` what was put off, and the card may be open because the person
 * asked for it back (D2).
 */
export function opensCard(force: boolean, notice: UpdateRow[]): boolean {
  return !force && notice.length > 0;
}

/** The one version the pending pieces share, or `null` when they differ. */
export function oneVersion(rows: UpdateRow[]): string | null {
  const versions = new Set(rows.map((row) => row.latest));
  return versions.size === 1 ? (rows[0].latest ?? null) : null;
}
