// SPDX-License-Identifier: Apache-2.0
// The separator of a pause in words (conversacion-que-continua, Pantallas):
// «‖ En pausa desde el 18 dic, 16:42 · 15 min sin actividad · retomada el 19
// dic, 09:10 · Opus, esfuerzo alto». One function for the desktop and the
// phone, so both say the same; the translator and today are handed in.

import type { PauseItem } from "./conversation.ts";
import type { Say } from "./failure-words.ts";
import type { Locale } from "./messages";
import { reasonKey } from "./pause-words.ts";
import { dayTime, isToday } from "./time.ts";

/** An instant after its words: «el 18 dic, 16:42», or «las 16:42» today. */
function said(key: string, iso: string, say: Say, locale: Locale, now: number): string {
  return say(`${key}.${isToday(iso, now) ? "today" : "day"}`, { when: dayTime(iso, locale, now) });
}

/** Since when, why, and how it continued, with what model and effort. */
export function pauseSentence(item: PauseItem, say: Say, locale: Locale, now = Date.now()): string {
  const parts = [
    said("pause.since", item.since, say, locale, now),
    say(reasonKey(item.reason, item.lostTurn, item.idleMinutes), { n: item.idleMinutes ?? "" }),
  ];
  if (item.continued) {
    parts.push(said(`pause.cont.${item.continued.continuity ?? "resumed"}`, item.continued.ts, say, locale, now));
    const levers = [
      item.continued.model,
      item.continued.effort ? say("pause.effort", { effort: item.continued.effort }) : null,
    ]
      .filter(Boolean)
      .join(", ");
    if (levers) parts.push(levers);
  }
  return parts.join(" · ");
}
