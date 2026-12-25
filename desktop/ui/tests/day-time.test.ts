// SPDX-License-Identifier: Apache-2.0
// The day of an instant (conversacion-que-continua, Pantallas): the time alone
// today, the day and the month this year, the year as well otherwise, in both
// languages and always through `Intl`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { dayTime, isToday } from "../src/lib/time.ts";

const now = new Date(2026, 11, 24, 18, 0).getTime();
const august = new Date(2026, 7, 16, 8, 36).toISOString();
const morning = new Date(2026, 11, 24, 8, 36).toISOString();
const lastYear = new Date(2025, 7, 16, 8, 36).toISOString();

// Scenario: Una conversación de otro día lleva su fecha
// Scenario: Una pestaña sin título de otro día lleva la fecha
test("an instant of another day says the day, the month and the time", () => {
  assert.equal(dayTime(august, "es", now), "16 ago, 08:36");
  assert.match(dayTime(august, "en", now), /^Aug 16, 08:36/);
  assert.equal(isToday(august, now), false);
});

// Scenario: Una conversación de hoy lleva solo la hora
test("an instant of today says the time without repeating the day", () => {
  assert.equal(dayTime(morning, "es", now), "08:36");
  assert.match(dayTime(morning, "en", now), /^08:36/);
  assert.equal(isToday(morning, now), true);
});

test("an instant of another year says the year too", () => {
  assert.match(dayTime(lastYear, "es", now), /16 ago 2025, 08:36/);
  assert.match(dayTime(lastYear, "en", now), /Aug 16, 2025/);
});

test("what is not an instant is shown as it came", () => {
  assert.equal(dayTime("not a date", "es", now), "not a date");
});
