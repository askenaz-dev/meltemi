// SPDX-License-Identifier: Apache-2.0
// Where the floating region of the notices may sit (avisos-que-se-van D3).
//
// Pure on purpose: the rule —never over where one writes or decides— is a spec
// obligation, so it is a function of rectangles that an executed test holds,
// and the component only measures and obeys.

/** A stretch of the window's height, in px from its top. */
export interface Band {
  top: number;
  bottom: number;
}

export type NoticeCorner = "bottom" | "top";

/** The least room worth showing a notice in. Less than this and it stays in the tray. */
export const MIN_BAND_PX = 56;

/** The stretches of a column that nothing occupies, from the top down. */
export function freeBands(frame: Band, obstacles: Band[], gap: number): Band[] {
  const taken = obstacles
    .map((o) => ({ top: o.top - gap, bottom: o.bottom + gap }))
    .filter((o) => o.bottom > frame.top && o.top < frame.bottom)
    .sort((a, b) => a.top - b.top);
  const free: Band[] = [];
  let from = frame.top;
  for (const o of taken) {
    if (o.top > from) free.push({ top: from, bottom: o.top });
    from = Math.max(from, o.bottom);
  }
  if (from < frame.bottom) free.push({ top: from, bottom: frame.bottom });
  return free;
}

/**
 * The stretch the region takes: the free one nearest to the chosen corner that
 * has room for a notice. `frame` is what lies between the top bar and the
 * status bar; `obstacles` are the composer of the session in front and the
 * options of a permission that waits, when they share the region's column.
 *
 * In the bottom corner that is the room just above the composer, or above the
 * status bar when the view has no composer. `null` means there is no room at
 * all, and the notice is read in the tray.
 */
export function placeRegion(
  corner: NoticeCorner,
  frame: Band,
  obstacles: Band[],
  gap: number,
): Band | null {
  const inside = { top: frame.top + gap, bottom: frame.bottom - gap };
  const roomy = freeBands(inside, obstacles, gap).filter(
    (band) => band.bottom - band.top >= MIN_BAND_PX,
  );
  if (roomy.length === 0) return null;
  return corner === "bottom" ? roomy[roomy.length - 1] : roomy[0];
}

/** Whether two rectangles share any width: an obstacle beside the column is none. */
export function sharesColumn(
  a: { left: number; right: number },
  b: { left: number; right: number },
): boolean {
  return a.left < b.right && b.left < a.right;
}
