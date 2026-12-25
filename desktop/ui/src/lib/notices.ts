// SPDX-License-Identifier: Apache-2.0
// The notice policy: every notice has a life and leaves the corner by itself,
// and what left stays in a tray until somebody looks (avisos-que-se-van D1, D2,
// D4). A pure module — only the store library — because the two halves are a
// spec obligation (a timeout that expires or an operation that fails goes away
// like any other notice, and is never discarded silently) and obligations are
// driven by an executed test.

import { derived, get, writable, type Readable } from "svelte/store";
import type { IconName } from "./icons";

/**
 * What a notice is about. The class says the consequence, with its icon and
 * its word; it no longer says whether the notice stays (design D1, D5).
 */
export type NoticeKind =
  /** Something waits for a decision: a permission, a question or a gate. */
  | "waiting"
  /** A turn finished and the session is ready for the next instruction. */
  | "turn"
  /** A session failed or ended on its own. */
  | "failed"
  /** A permission timed out and was denied. */
  | "expired"
  /** A new version can be applied. */
  | "update"
  /** The confirmation of something the person just did. */
  | "info"
  /** A warning about something the person just did. */
  | "warn"
  /** An action that failed. */
  | "danger";

export type NoticeTone = "warn" | "danger" | "info" | "ok" | "accent";

/** What a notice names, and so where activating it leads. */
export type NoticeTarget =
  | { type: "session"; sessionId: string; ask?: boolean }
  | { type: "gate"; change: string; artifact?: string }
  /** The rules a project brings that wait for acceptance. */
  | { type: "rules"; projectRoot: string }
  | { type: "update" };

export interface Notice {
  id: number;
  kind: NoticeKind;
  tone: NoticeTone;
  text: string;
  /** A second line: who and where, never what was asked or answered. */
  detail?: string;
  target?: NoticeTarget;
  /** What makes two notices the same one: the class and the session, or the class and the words. */
  key: string;
  /** How many of it there are, for the classes that arrive in a burst. */
  count: number;
  /** Unix ms, for the relative timestamp. */
  at: number;
  /** Whether it is still in the corner. */
  live: boolean;
  /** Whether somebody looked: the tray was opened, or what it names was visited. */
  seen: boolean;
}

export interface NoticeInput {
  kind: NoticeKind;
  text: string;
  detail?: string;
  target?: NoticeTarget;
  key?: string;
  count?: number;
  /** A tone other than its class's own, for a class that covers two consequences. */
  tone?: NoticeTone;
  /** Runs when the clock retires it, and only then. */
  onExpire?: () => void;
}

const TONES: Record<NoticeKind, NoticeTone> = {
  waiting: "warn",
  turn: "ok",
  failed: "danger",
  expired: "warn",
  update: "accent",
  info: "info",
  warn: "warn",
  danger: "danger",
};

/** The consequence, said with an icon beside its word: the colour is never alone. */
export const NOTICE_ICON: Record<NoticeKind, IconName> = {
  waiting: "alert",
  turn: "check",
  failed: "warning",
  expired: "warning",
  update: "refresh",
  info: "info",
  warn: "warning",
  danger: "warning",
};

/**
 * The classes that leaving the corner does not make seen: what waits, what was
 * lost and what failed. They are counted in the status bar until somebody
 * looks, which is what keeps them from being discarded silently (design D4).
 */
const UNSEEN_UNTIL_LOOKED: ReadonlySet<NoticeKind> = new Set([
  "waiting",
  "failed",
  "expired",
  "warn",
  "danger",
]);

/** How long a CONFIRMATION stays, whatever life the person chose (design D2). */
export const NOTICE_TTL_MS = 6000;
/** The lives a person can choose, in seconds. Zero is "until I close it". */
export const NOTICE_LIVES = [10, 15, 20, 0] as const;
export const DEFAULT_LIFE_S = 10;
/** How many the corner shows; the rest are counted (design D1). */
export const VISIBLE_NOTICES = 3;
/** How many the tray remembers of this run (design D4). */
export const TRAY_CAP = 50;

let lifeSeconds: number = DEFAULT_LIFE_S;

/**
 * The life the person chose. It rules from the next notice on: one already in
 * the corner keeps the clock it was given.
 */
export function setNoticeLife(seconds: number | null | undefined): void {
  lifeSeconds = (NOTICE_LIVES as readonly number[]).includes(seconds ?? -1)
    ? (seconds as number)
    : DEFAULT_LIFE_S;
}

/** How long a notice of this class stays, in ms. Zero means no clock at all. */
export function lifeOf(kind: NoticeKind): number {
  return kind === "info" ? NOTICE_TTL_MS : lifeSeconds * 1000;
}

/**
 * A board of notices: what is in a corner, with its clocks, and what left it.
 * There are two, with the same rules and the same life: the one inside the
 * window, with its tray, and the one the popup shows outside it, where a
 * session has one notice too and a hand on it stops every clock (design D6).
 */
export type NoticeBoard = ReturnType<typeof createBoard>;

function createBoard() {
  const liveStore = writable<Notice[]>([]);
  const trayStore = writable<Notice[]>([]);
  const openStore = writable(false);
  const freshStore = writable<ReadonlySet<number>>(new Set());

  /** What is in the corner, in the order it arrived. */
  const notices: Readable<Notice[]> = liveStore;
  /** What this run said, the most recent first, whether or not it is still in the corner. */
  const tray: Readable<Notice[]> = trayStore;
  /** Whether the tray is open. */
  const trayOpen: Readable<boolean> = openStore;
  /** What was unseen when the tray opened: said as such while it stays open. */
  const trayFresh: Readable<ReadonlySet<number>> = freshStore;
  /** What left the corner and nobody has looked at: the status bar's count. */
  const unseenCount: Readable<number> = derived(
    trayStore,
    (all) => all.filter((n) => !n.seen && !n.live).length,
  );

  let noticeSeq = 0;
  /** Whether the pointer or the focus is on the region: no clock runs meanwhile. */
  let held = false;
  /** Live timers, by notice id, so a dismissal cancels the one that would fire. */
  const timers = new Map<number, ReturnType<typeof setTimeout>>();
  const expiries = new Map<number, () => void>();
  /** The notices, by key, that something still running keeps in the corner. */
  const pinned = new Set<string>();

  function patch(id: number, change: (notice: Notice) => Notice): void {
    const apply = (all: Notice[]) => all.map((n) => (n.id === id ? change(n) : n));
    liveStore.update(apply);
    trayStore.update(apply);
  }

  /**
   * Timers live here rather than in the component: the notices component unmounts
   * on a view change, and a timer that went with it would leave the notice up
   * forever for the sole reason that someone navigated.
   */
  function schedule(notice: Notice): void {
    cancel(notice.id);
    const life = lifeOf(notice.kind);
    // What it started is still running: it stays to say how that ended.
    if (pinned.has(notice.key)) return;
    // Held, or a life the person switched off: nothing will retire it but a gesture.
    if (held || life === 0) return;
    timers.set(
      notice.id,
      setTimeout(() => {
        timers.delete(notice.id);
        const onExpire = expiries.get(notice.id);
        leave(notice.id, !UNSEEN_UNTIL_LOOKED.has(notice.kind));
        onExpire?.();
      }, life),
    );
  }

  function cancel(id: number): void {
    const timer = timers.get(id);
    if (timer !== undefined) {
      clearTimeout(timer);
      timers.delete(id);
    }
  }

  /** Takes a notice out of the corner. It stays in the tray. */
  function leave(id: number, seen: boolean): void {
    cancel(id);
    expiries.delete(id);
    liveStore.update((all) => all.filter((n) => n.id !== id));
    trayStore.update((all) =>
      all.map((n) => (n.id === id ? { ...n, live: false, seen: n.seen || seen } : n)),
    );
  }

  /** Keeps the tray to its cap: what was seen goes first, then the oldest. */
  function capped(all: Notice[]): Notice[] {
    const kept = [...all];
    while (kept.length > TRAY_CAP) {
      let drop = kept.length - 1;
      for (let at = kept.length - 1; at >= 0; at -= 1) {
        if (kept[at].seen && !kept[at].live) {
          drop = at;
          break;
        }
      }
      const [gone] = kept.splice(drop, 1);
      if (gone.live) {
        cancel(gone.id);
        expiries.delete(gone.id);
        liveStore.update((live) => live.filter((n) => n.id !== gone.id));
      }
    }
    return kept;
  }

  /**
   * Says something in the corner. A notice that is the same as another —the same
   * class about the same session, or the same class with the same words— renews
   * it instead of piling a second card: twelve permissions of one session are one
   * notice with its count, and the same failure twice is one fact with a later
   * hour. It comes back to the front, where a new one would have been read.
   */
  function notify(input: NoticeInput): number {
    const key =
      input.key ??
      (input.target?.type === "session"
        ? `${input.kind}:${input.target.sessionId}`
        : `${input.kind}:${input.text}`);
    const before = get(trayStore).find((n) => n.key === key);
    const id = before?.id ?? (noticeSeq += 1);
    const open = get(openStore);
    const notice: Notice = {
      id,
      kind: input.kind,
      tone: input.tone ?? TONES[input.kind],
      text: input.text,
      detail: input.detail,
      target: input.target,
      key,
      count: input.count ?? 1,
      at: Date.now(),
      live: true,
      // With the tray open the person is looking at the list it lands in.
      seen: open,
    };
    if (open) freshStore.update((ids) => new Set([...ids, id]));
    liveStore.update((all) => [...all.filter((n) => n.id !== id), notice]);
    trayStore.update((all) => capped([notice, ...all.filter((n) => n.id !== id)]));
    if (input.onExpire) expiries.set(id, input.onExpire);
    else expiries.delete(id);
    schedule(notice);
    return id;
  }

  /** The short form every view already uses: words and their class. */
  function pushNotice(text: string, kind: NoticeKind = "warn"): void {
    notify({ kind, text });
  }

  /**
   * Changes what a notice in the corner says without bringing it back to the
   * front: its count went down, and that is not news.
   */
  function amendNotice(key: string, change: Pick<NoticeInput, "detail" | "count">): void {
    const same = get(liveStore).find((n) => n.key === key);
    if (!same) return;
    patch(same.id, (n) => ({ ...n, detail: change.detail ?? n.detail, count: change.count ?? n.count }));
  }

  /** The person closed it: a gesture is a look. */
  function dismissNotice(id: number): void {
    leave(id, true);
  }

  /**
   * Takes back a notice that stopped being true —what waited was decided
   * somewhere else— without anybody having to close it.
   */
  function withdrawNotice(key: string): void {
    const same = get(trayStore).find((n) => n.key === key);
    if (!same) return;
    if (same.live) leave(same.id, true);
    else patch(same.id, (n) => ({ ...n, seen: true }));
  }

  /**
   * Keeps a notice in the corner while something it started is still running,
   * and gives it its clock back when that is over. A card that left in the
   * middle of an update would take its result along.
   */
  function pinNotice(key: string, on: boolean): void {
    if (on === pinned.has(key)) return;
    if (on) pinned.add(key);
    else pinned.delete(key);
    const same = get(liveStore).find((n) => n.key === key);
    if (!same) return;
    if (on) cancel(same.id);
    else schedule(same);
  }

  /**
   * Stops every clock while the pointer or the focus is on a notice: nothing
   * moves under the hand, whichever notice it rests on (design D2).
   */
  function holdNotices(): void {
    held = true;
    for (const timer of timers.values()) clearTimeout(timer);
    timers.clear();
  }

  /**
   * Restarts the clocks — restarts rather than resumes, so a notice read again
   * lasts as long as reading it takes.
   */
  function releaseNotices(): void {
    held = false;
    for (const notice of get(liveStore)) schedule(notice);
  }

  /**
   * Opens the tray, which is what makes its notices seen. What was unseen is
   * remembered for as long as it stays open, so it can still be told apart and
   * emptying the seen ones does not take it away unread.
   */
  function openTray(): void {
    const all = get(trayStore);
    freshStore.set(new Set(all.filter((n) => !n.seen).map((n) => n.id)));
    trayStore.set(all.map((n) => (n.seen ? n : { ...n, seen: true })));
    liveStore.update((live) => live.map((n) => (n.seen ? n : { ...n, seen: true })));
    openStore.set(true);
  }

  function closeTray(): void {
    openStore.set(false);
    freshStore.set(new Set());
  }

  /**
   * Empties what was seen. What arrived since the tray was last closed stays:
   * the unseen is never emptied without being looked at.
   */
  function clearSeen(): void {
    const fresh = get(freshStore);
    trayStore.update((all) => all.filter((n) => n.live || !n.seen || fresh.has(n.id)));
  }

  /**
   * The person is looking at a session: what the tray says about it is seen, and
   * what the corner says about it that the conversation already shows leaves.
   */
  function visitSession(sessionId: string): void {
    for (const notice of get(trayStore)) {
      if (notice.target?.type !== "session" || notice.target.sessionId !== sessionId) continue;
      if (notice.live && notice.kind !== "expired") leave(notice.id, true);
      else if (!notice.seen) patch(notice.id, (n) => ({ ...n, seen: true }));
    }
  }

  /** Forgets everything this board holds. */
  function reset(): void {
    for (const timer of timers.values()) clearTimeout(timer);
    timers.clear();
    expiries.clear();
    pinned.clear();
    held = false;
    liveStore.set([]);
    trayStore.set([]);
    openStore.set(false);
    freshStore.set(new Set());
  }

  return {
    notices,
    tray,
    trayOpen,
    trayFresh,
    unseenCount,
    notify,
    pushNotice,
    amendNotice,
    dismissNotice,
    withdrawNotice,
    pinNotice,
    holdNotices,
    releaseNotices,
    openTray,
    closeTray,
    clearSeen,
    visitSession,
    reset,
  };
}

/** The notices inside the window, and their tray. */
const board = createBoard();
/** The notices the popup shows outside the window, while it is not in front. */
export const outside: NoticeBoard = createBoard();

export const {
  notices,
  tray,
  trayOpen,
  trayFresh,
  unseenCount,
  notify,
  pushNotice,
  amendNotice,
  dismissNotice,
  withdrawNotice,
  pinNotice,
  holdNotices,
  releaseNotices,
  openTray,
  closeTray,
  clearSeen,
  visitSession,
} = board;

/** Forgets everything. For a surface that changes machine, and for tests. */
export function resetNotices(): void {
  board.reset();
  outside.reset();
  lifeSeconds = DEFAULT_LIFE_S;
}
