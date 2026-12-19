// SPDX-License-Identifier: Apache-2.0
// How wide the sidebar may be. Pure arithmetic, beside nav-split.ts and for the
// same reason: the bounds are driven by an executed test.

/** The floor: a session row still reads its title and its state. */
export const MIN_WIDTH_PX = 200;

/** The ceiling: past it the bar stops being a bar. */
export const MAX_WIDTH_PX = 480;

/** And never more than this share of the window: the view keeps the larger half. */
export const MAX_SHARE = 0.45;

/** The widest the bar may be in a window of `available` px. */
export function maxNavWidth(available: number): number {
  return Math.max(MIN_WIDTH_PX, Math.min(MAX_WIDTH_PX, Math.floor(available * MAX_SHARE)));
}

/** The width that `desired` resolves to in a window of `available` px. */
export function clampNavWidth(desired: number, available: number): number {
  return Math.min(Math.max(Math.round(desired), MIN_WIDTH_PX), maxNavWidth(available));
}
