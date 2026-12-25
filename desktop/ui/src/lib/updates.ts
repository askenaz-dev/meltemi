// SPDX-License-Identifier: Apache-2.0
// The updater as the surface sees it (actualizar-desde-el-cliente design D9).
// Nothing here touches the network: every question goes to the host's
// `updates_*` commands, which ask the system's curl.

import { invoke } from "@tauri-apps/api/core";
import { get, writable } from "svelte/store";
import { dirtyFiles, requestSaveAll } from "./editor/dirty";
import { t } from "./i18n";
import type { MessageKey } from "./messages";
import { classOn, noticeSettings } from "./notice-settings";
import { notify, pinNotice, withdrawNotice } from "./notices";
import { uiState } from "./ui-state";
import { opensCard } from "./update-rows";

export type Piece = "core" | "desktop" | "diagramsCli";

/** Each piece's name in the catalog. */
export const PIECE_NAME: Record<Piece, MessageKey> = {
  core: "updates.piece.core",
  desktop: "updates.piece.desktop",
  diagramsCli: "updates.piece.diagramsCli",
};
export type PieceState = "upToDate" | "newer" | "unknownVersion" | "unchecked";
export type PieceAction = "apply" | "command" | "withBundle" | "fromSource" | "releasesPage";

export interface UpdateRow {
  piece: Piece;
  path: string;
  channel: string;
  installed: string | null;
  latest: string | null;
  tag?: string;
  state: PieceState;
  reason?: string;
  action: PieceAction;
  command?: string;
  notes?: string;
}

export interface UpdateReport {
  checkedAt: number | null;
  rows: UpdateRow[];
  selfUpdating: string[];
}

export interface UpdatesView {
  report: UpdateReport;
  notice: UpdateRow[];
  switchOn: boolean;
  configOff: boolean;
}

export type Outcome =
  | { kind: "done"; message: string }
  | { kind: "installerOpened"; message: string }
  | { kind: "runThis"; message: string; command: string }
  | { kind: "notHere"; message: string; command?: string };

interface ApplyView {
  outcome?: Outcome;
  sessions?: string[];
  error?: string;
}

/** One piece's result, for the notice and Settings to say. */
export interface UpdateResult {
  piece: Piece;
  version: string | null;
  outcome?: Outcome;
  error?: string;
  /** Live sessions held it back: the person said no. */
  held?: boolean;
}

/** Where an update stands. */
export type Flow =
  | { step: "idle" }
  | { step: "guard"; pieces: Piece[] }
  | { step: "sessions"; pieces: Piece[]; sessions: string[] }
  | { step: "running"; piece: Piece };

export const updates = writable<UpdatesView | null>(null);
export const checking = writable(false);
export const checkFailed = writable(false);
export const noticeOpen = writable(false);
export const flow = writable<Flow>({ step: "idle" });
export const results = writable<UpdateResult[]>([]);

/** The key of the one notice that says there are new versions. */
export const UPDATE_NOTICE = "update";

// The card is a notice like the others (avisos-que-se-van D8): it floats in
// their region, lives what they live and, when its life ends with nobody
// having touched it, it counts as "Later".
noticeOpen.subscribe((open) => {
  if (!open) {
    withdrawNotice(UPDATE_NOTICE);
    return;
  }
  notify({
    kind: "update",
    key: UPDATE_NOTICE,
    text: get(t)("updates.notice.title"),
    target: { type: "update" },
    onExpire: () => void dismissNotice(),
  });
});

// While an update runs, and while its result is still to be read, the card
// stays: its clock comes back when there is nothing left to say.
const keepCard = () =>
  pinNotice(UPDATE_NOTICE, get(flow).step !== "idle" || get(results).length > 0);
flow.subscribe(keepCard);
results.subscribe(keepCard);

/** Only a standalone GUI installer can be prepared on an opted-in exit. */
export function installerChannel(row: UpdateRow | undefined): boolean {
  return row?.piece === "desktop" && (row.channel === "msi" || row.channel === "macApp");
}

export function updateOnExit(rows: UpdateRow[]): boolean {
  return rows.some(row => installerChannel(row) && row.action === "apply" && row.state === "newer" && !!row.latest);
}

/** The desktop installer closes the app, so it always goes last. */
export function inOrder(pieces: Piece[]): Piece[] {
  return [...pieces.filter((p) => p !== "desktop"), ...pieces.filter((p) => p === "desktop")];
}

/** What Settings shows on opening: the remembered answer, no request. */
export async function loadUpdates(): Promise<void> {
  try {
    updates.set(await invoke<UpdatesView>("updates_state"));
  } catch {
    // An unreadable state is the same as none: Settings offers "Check now".
  }
}

/**
 * Checks. `force` is the person's "Check now"; without it this is the automatic
 * check —at opening, and again while the app stays open—, which the host answers
 * from memory unless a day has passed and the check is on. Only the automatic
 * one opens the notice, and no answer closes it.
 */
export async function checkUpdates(force: boolean): Promise<void> {
  checking.set(true);
  checkFailed.set(false);
  try {
    const view = await invoke<UpdatesView>("updates_check", { force });
    updates.set(view);
    // A person who switched this class off still finds the version in the
    // status bar and in Settings: the card just does not open on its own.
    const says = classOn(noticeSettings(get(uiState)), "update", "inside");
    if (opensCard(force, view.notice) && says) noticeOpen.set(true);
    checkFailed.set(view.report.rows.some((row) => row.state === "unchecked" && row.reason));
  } catch {
    checkFailed.set(true);
  } finally {
    checking.set(false);
  }
}

/** "Later": the card does not open on its own for these versions again. They
    stay one click away in the status bar. */
export async function dismissNotice(): Promise<void> {
  noticeOpen.set(false);
  try {
    await invoke("updates_dismiss");
  } catch {
    // Dismissing is a courtesy; failing it only means seeing the notice again.
  }
}

/** Opens a release's notes in the person's browser, through the host. */
export function openNotes(url: string): void {
  void invoke("open_release_notes", { url }).catch(() => {});
}

/**
 * Starts updating `pieces`. The desktop installer closes the app, so unsaved
 * editor work is asked about first, with the same choices as closing.
 */
export function startUpdate(pieces: Piece[]): void {
  results.set([]);
  if (pieces.includes("desktop") && get(dirtyFiles).length > 0) {
    flow.set({ step: "guard", pieces });
    return;
  }
  void run(pieces, false);
}

/** The unsaved-work guard answered: save first, or go on without saving. */
export async function afterGuard(save: boolean): Promise<void> {
  const current = get(flow);
  if (current.step !== "guard") return;
  if (save) {
    try {
      await requestSaveAll();
    } catch {
      // A refused save keeps the work, and the update waits for the person.
      flow.set({ step: "idle" });
      return;
    }
  }
  void run(current.pieces, false);
}

/** The sessions question answered. */
export function afterSessions(stop: boolean): void {
  const current = get(flow);
  if (current.step !== "sessions") return;
  if (stop) {
    void run(current.pieces, true);
    return;
  }
  const [held, ...rest] = current.pieces;
  results.update((list) => [...list, { piece: held, version: versionOf(held), held: true }]);
  if (rest.length > 0) void run(rest, false);
  else flow.set({ step: "idle" });
}

export function cancelFlow(): void {
  flow.set({ step: "idle" });
}

function versionOf(piece: Piece): string | null {
  return get(updates)?.report.rows.find((row) => row.piece === piece)?.latest ?? null;
}

async function run(pieces: Piece[], sessionsConfirmed: boolean): Promise<void> {
  const ordered = inOrder(pieces);
  for (let index = 0; index < ordered.length; index += 1) {
    const piece = ordered[index];
    flow.set({ step: "running", piece });
    let answer: ApplyView;
    try {
      answer = await invoke<ApplyView>("updates_apply", {
        piece,
        confirmSessions: sessionsConfirmed && piece === "core",
      });
    } catch (error) {
      answer = { error: String(error) };
    }
    if (answer.sessions && answer.sessions.length > 0) {
      flow.set({ step: "sessions", pieces: ordered.slice(index), sessions: answer.sessions });
      return;
    }
    results.update((list) => [
      ...list,
      { piece, version: versionOf(piece), outcome: answer.outcome, error: answer.error },
    ]);
    if (answer.outcome?.kind === "installerOpened") {
      // The installer replaces this app's files: leave it the room, after the
      // person has had a moment to read why the window goes.
      flow.set({ step: "idle" });
      setTimeout(() => void invoke("close_confirmed"), 2500);
      return;
    }
  }
  flow.set({ step: "idle" });
  await loadUpdates();
}
