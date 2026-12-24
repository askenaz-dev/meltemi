// SPDX-License-Identifier: Apache-2.0
// What the person chose about the notices, read from the persisted state with
// its defaults (avisos-que-se-van D2, D3, D5, D6). Pure, so that a state file
// written before these fields existed is a case an executed test holds.

import type { NoticeCorner } from "./notice-place.ts";
import { DEFAULT_LIFE_S, NOTICE_LIVES } from "./notices.ts";

/** How the app says it outside its window. */
export type NoticeMedium = "popup" | "system" | "none";

/** The classes of notice a person can switch off. */
export type NoticeClass = "waiting" | "turn" | "failed" | "update";

export const NOTICE_CORNERS: readonly NoticeCorner[] = ["bottom", "top"];
export const NOTICE_MEDIA: readonly NoticeMedium[] = ["popup", "system", "none"];
export const NOTICE_CLASSES: readonly NoticeClass[] = ["waiting", "turn", "failed", "update"];

export interface NoticeSettings {
  corner: NoticeCorner;
  /** Seconds; zero keeps a notice until it is closed. */
  life: number;
  medium: NoticeMedium;
  off: ReadonlySet<NoticeClass>;
}

/** What of the persisted state this reads. Every field may be missing. */
export interface StoredNoticeSettings {
  noticeCorner?: string | null;
  noticeLife?: number | null;
  noticeMedium?: string | null;
  noticeOff?: readonly string[] | null;
  /** The switch that existed before the medium did: off meant "say nothing outside". */
  noticesEnabled?: boolean | null;
}

/**
 * The settings in force. Anything missing or unknown is its default: the bottom
 * right corner, ten seconds, Meltemi's own popup and every class on. A state
 * written before the medium existed keeps what its only switch said.
 */
export function noticeSettings(stored: StoredNoticeSettings): NoticeSettings {
  const corner = NOTICE_CORNERS.find((c) => c === stored.noticeCorner) ?? "bottom";
  const life = (NOTICE_LIVES as readonly number[]).includes(stored.noticeLife ?? -1)
    ? (stored.noticeLife as number)
    : DEFAULT_LIFE_S;
  const medium =
    NOTICE_MEDIA.find((m) => m === stored.noticeMedium) ??
    (stored.noticesEnabled === false ? "none" : "popup");
  const off = new Set(
    NOTICE_CLASSES.filter((cls) => (stored.noticeOff ?? []).includes(cls)),
  );
  return { corner, life, medium, off };
}

/**
 * Whether a class says anything, inside the window or outside it. That
 * something waits for a decision cannot be switched off inside: its switch
 * only silences what is said outside.
 */
export function classOn(
  settings: NoticeSettings,
  cls: NoticeClass,
  where: "inside" | "outside",
): boolean {
  if (where === "outside" && settings.medium === "none") return false;
  if (cls === "waiting" && where === "inside") return true;
  return !settings.off.has(cls);
}

/** The list of switched-off classes after flipping one. */
export function toggledOff(off: ReadonlySet<NoticeClass>, cls: NoticeClass, on: boolean): NoticeClass[] {
  return NOTICE_CLASSES.filter((each) => (each === cls ? !on : off.has(each)));
}
