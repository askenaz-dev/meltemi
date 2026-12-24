// SPDX-License-Identifier: Apache-2.0
// What the notice popup is handed to draw (avisos-que-se-van design D6).
//
// The popup is a window outside the main one. It has no catalogue, no stores
// and no clocks: the main webview builds this sheet with its own words and the
// host carries it. Pure, so that "three at most, one per session" is a case an
// executed test holds.

import { VISIBLE_NOTICES, type Notice, type NoticeKind, type NoticeTone } from "./notices.ts";

export interface PopupCard {
  id: number;
  kind: NoticeKind;
  tone: NoticeTone;
  /** Who waits or finished, and what happened. Never a session's title. */
  title: string;
  /** Where, and how many. */
  body: string;
  /** What following it does, in words; `null` for one that leads nowhere. */
  go: string | null;
}

export interface PopupSheet {
  /** The product's name, which heads every card: the popup sits over other applications. */
  app: string;
  /** What the region is, for a screen reader. */
  label: string;
  /** What the control that closes a card says. */
  close: string;
  lang: string;
  theme: "light" | "dark" | "system";
  /** The most recent first, and no more than the corner shows. */
  cards: PopupCard[];
  /** How many more there are, in words, or `null`. */
  more: string | null;
}

export interface PopupWords {
  app: string;
  label: string;
  close: string;
  go: (kind: NoticeKind) => string;
  more: (count: number) => string;
}

/** The sheet for what is live outside the window: the newest three, and a count of the rest. */
export function popupSheet(
  live: readonly Notice[],
  words: PopupWords,
  look: { lang: string; theme: PopupSheet["theme"] },
): PopupSheet {
  const ordered = [...live].reverse();
  const shown = ordered.slice(0, VISIBLE_NOTICES);
  const hidden = ordered.length - shown.length;
  return {
    app: words.app,
    label: words.label,
    close: words.close,
    lang: look.lang,
    theme: look.theme,
    cards: shown.map((notice) => ({
      id: notice.id,
      kind: notice.kind,
      tone: notice.tone,
      title: notice.text,
      body: notice.detail ?? "",
      go: notice.target ? words.go(notice.kind) : null,
    })),
    more: hidden > 0 ? words.more(hidden) : null,
  };
}
