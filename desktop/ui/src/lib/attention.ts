// SPDX-License-Identifier: Apache-2.0
// What deserves the user's attention, and what may be said outside the window.
//
// Pure on purpose (avisos-de-escritorio design D2, D3): the decision is a
// function of the transition, not of the state, so a repaint cannot ring twice
// and an executed test can hold the rule. Nothing here talks to the OS.

/**
 * The moments a person is actually needed: something waits for a decision, a
 * turn finished and the next instruction is theirs, a session ended or stopped
 * on its own, or a permission was lost for lack of an answer.
 */
export type Reason = "permission" | "gate" | "session" | "turn" | "expired";

export interface Moment {
  reason: Reason;
  /** How many of them, for the moments that can arrive in a burst. */
  count: number;
  /**
   * What the moment is about, as the surface composed it — a change's name, a
   * project and a count. Never turn text, and outside the window never a
   * session's title either: a title is made of the instruction.
   */
  subject?: string;
  /** The session it is about, when it is about one: each has a notice of its own. */
  sessionId?: string;
  /** Who is waiting or finished: the agent's name. */
  who?: string;
}

/** What the surface should do about a moment, if anything. */
export interface Attention {
  /** The window title while the moment stands. */
  title: string;
  /** The notice to raise, or null when there is nothing new to say. */
  notice: { title: string; body: string } | null;
}

/**
 * The last moment announced, so the same one is not announced twice. A burst of
 * permissions from one session is one moment with a count, not five notices —
 * ringing again for what is already ringing is ringing in vain.
 */
export interface Announced {
  reason: Reason;
  count: number;
  subject?: string;
  sessionId?: string;
}

/** The window title: the product's name, with how much waits when something does. */
export function windowTitle(
  waiting: number,
  translate: (key: string, vars?: Record<string, string>) => string,
): string {
  return waiting > 0
    ? translate("window.title.pending", { n: String(waiting) })
    : translate("window.title", {});
}

/** Whether a moment is new, or the same one the user was already told about. */
export function isNew(moment: Moment, last: Announced | null): boolean {
  if (moment.count === 0) return false;
  if (!last) return true;
  return (
    last.reason !== moment.reason ||
    last.subject !== moment.subject ||
    last.sessionId !== moment.sessionId ||
    last.count !== moment.count
  );
}

/**
 * Decides what to say. `focused` is the whole gate for the notice: with the
 * window in front, the tray and the states already on screen ARE the notice,
 * and doing both is doing neither well.
 *
 * `translate` is the surface's catalogue (§11): the host never composes prose.
 *
 * What travels is the reason and the count. Never the instruction, never the
 * agent's answer — the window manager and the OS notification centre keep that
 * text outside the governed log, and an instruction can carry exactly what must
 * not leave the repository (design D3).
 */
export function decide(
  moment: Moment,
  opts: {
    focused: boolean;
    last: Announced | null;
    /** Whether this class of moment says anything outside, by the person's choice. */
    enabled: boolean;
    /**
     * Everything that waits for a decision, in every session: what the window
     * title counts. Absent, it is the moment's own count.
     */
    pending?: number;
    translate: (key: string, vars?: Record<string, string>) => string;
  },
): Attention {
  const { focused, last, enabled, translate } = opts;
  const title = windowTitle(opts.pending ?? moment.count, translate);

  if (focused || !enabled || !isNew(moment, last)) {
    return { title, notice: null };
  }
  return {
    title,
    notice: {
      title: translate(`attention.${moment.reason}` as string, {
        n: String(moment.count),
        who: moment.who ?? translate("attention.who", {}),
      }),
      body: moment.subject ?? translate("attention.body", {}),
    },
  };
}

// ---- inside the window: one notice per session (avisos-que-se-van D5) -------

/** How many requests wait in each session. One that expired waits for nobody. */
export function waitingBySession(
  queue: { sessionId: string; expired?: boolean }[],
): Map<string, number> {
  const counts = new Map<string, number>();
  for (const item of queue) {
    if (item.expired) continue;
    counts.set(item.sessionId, (counts.get(item.sessionId) ?? 0) + 1);
  }
  return counts;
}

/** What the corner has to do about a queue that changed. */
export interface WaitingChange {
  /** Sessions with more waiting than before: their notice arrives, or comes back with its count. */
  raise: { sessionId: string; count: number }[];
  /** Sessions with less waiting than before, and still some: the count changes in place. */
  amend: { sessionId: string; count: number }[];
  /** Sessions where nothing waits any more: their notice stopped being true. */
  withdraw: string[];
}

/**
 * Decides it from the transition, like the attention outside the window: the
 * same queue read twice raises nothing. A session in view gets no notice at
 * all —the question is already in its composer— and every other session gets
 * one, whatever the number of requests: twelve permissions are one notice that
 * comes back with its count.
 */
export function waitingTransitions(
  before: ReadonlyMap<string, number>,
  now: ReadonlyMap<string, number>,
  viewed: string | null,
): WaitingChange {
  const change: WaitingChange = { raise: [], amend: [], withdraw: [] };
  for (const [sessionId, count] of now) {
    const had = before.get(sessionId) ?? 0;
    if (count === had || sessionId === viewed) continue;
    if (count > had) change.raise.push({ sessionId, count });
    else change.amend.push({ sessionId, count });
  }
  for (const sessionId of before.keys()) {
    if (!now.has(sessionId)) change.withdraw.push(sessionId);
  }
  return change;
}

// ---- what a session's state says happened -------------------------------------

/** Where a session stands, as the contract names it. */
type State =
  | "starting"
  | "active"
  | "waiting_permission"
  | "waiting_instruction"
  | "ended"
  | "interrupted";

/**
 * What a change of state means for a person, or `null` when it means nothing.
 *
 * A turn finished when a session that was working —or stopped on a question—
 * comes to wait for the next instruction: "I am done, your move". A session
 * that starts straight into waiting has finished nothing. A session ended on
 * its own when it leaves life by any door; `interrupted` is the door nobody
 * closed. Decided from the transition, so a state affirmed twice says it once.
 */
export function sessionMoment(
  before: State | undefined,
  now: State,
): "turn" | "ended" | "interrupted" | null {
  if (before === undefined || before === now) return null;
  const alive = before !== "ended" && before !== "interrupted";
  if (!alive) return null;
  if (now === "ended" || now === "interrupted") return now;
  if (now === "waiting_instruction" && (before === "active" || before === "waiting_permission")) {
    return "turn";
  }
  return null;
}
