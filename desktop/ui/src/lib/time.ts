// SPDX-License-Identifier: Apache-2.0
// Human time: localized relative labels with the absolute instant kept
// accessible (spec "Tiempos relativos con absoluto accesible").

import type { Locale } from "./messages";

/** `hace 3 min` / `3 min ago`, via Intl.RelativeTimeFormat. */
export function relativeTime(iso: string, locale: Locale): string {
  const then = Date.parse(iso);
  if (Number.isNaN(then)) return iso;
  const seconds = Math.round((then - Date.now()) / 1000);
  const format = new Intl.RelativeTimeFormat(locale, { numeric: "auto" });
  const steps: [Intl.RelativeTimeFormatUnit, number][] = [
    ["second", 60],
    ["minute", 60],
    ["hour", 24],
    ["day", 7],
    ["week", 4.35],
    ["month", 12],
  ];
  let value = seconds;
  for (const [unit, span] of steps) {
    if (Math.abs(value) < span) return format.format(Math.round(value), unit);
    value /= span;
  }
  return format.format(Math.round(value), "year");
}

/** The full local timestamp, for the accessible/title attribute. */
export function absoluteTime(iso: string, locale: Locale): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return new Intl.DateTimeFormat(locale, {
    dateStyle: "medium",
    timeStyle: "medium",
  }).format(date);
}

/**
 * An instant of a conversation as a person says it: the time alone when it is
 * today, the day and the month when it is this year, and the year as well when
 * it is not (conversacion-que-continua, Pantallas). Always through `Intl`, with
 * the app's locale; `now` is explicit so a test can say what today is.
 */
export function dayTime(iso: string, locale: Locale, now = Date.now()): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  const today = new Date(now);
  const clock: Intl.DateTimeFormatOptions = { hour: "2-digit", minute: "2-digit" };
  if (date.toDateString() === today.toDateString()) {
    return new Intl.DateTimeFormat(locale, clock).format(date);
  }
  const day: Intl.DateTimeFormatOptions = { ...clock, day: "numeric", month: "short" };
  if (date.getFullYear() !== today.getFullYear()) day.year = "numeric";
  return new Intl.DateTimeFormat(locale, day).format(date);
}

/** Whether an instant fell on the day of `now`, in local time. */
export function isToday(iso: string, now = Date.now()): boolean {
  const date = new Date(iso);
  return !Number.isNaN(date.getTime()) && date.toDateString() === new Date(now).toDateString();
}

/** `hh:mm:ss` of an ISO instant, for transcript lines. */
export function clockTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso.slice(11, 19);
  return date.toTimeString().slice(0, 8);
}

/**
 * A compact duration between two instants, or until `now` while it has not
 * ended. `now` is explicit so a caller that ticks can make it run
 * (senales-de-vida D4).
 */
export function durationLabel(startedAt: string, endedAt?: string, now = Date.now()): string {
  const start = Date.parse(startedAt);
  const end = endedAt ? Date.parse(endedAt) : now;
  if (Number.isNaN(start) || Number.isNaN(end)) return "";
  const seconds = Math.max(0, Math.round((end - start) / 1000));
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ${seconds % 60}s`;
  return `${Math.floor(minutes / 60)}h ${minutes % 60}m`;
}
