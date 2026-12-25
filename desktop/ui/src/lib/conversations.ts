// SPDX-License-Identifier: Apache-2.0
// One entry per conversation (conversacion-que-continua D2, D10). The daemon
// lists sessions, one per stretch, and conversations, one per thread; a list
// on screen shows the thread. Pure functions over the two answers, so the rules
// that decide what a row, a tab or a participant is are executed by a test.
//
// The row of a conversation IS its current stretch — the live one, else the
// last — so every verb that needs a live session keeps the id it needs, and it
// carries the id of its conversation, which is what a tab and a group hold.

import type { SessionInfo, SessionState } from "./stores";
import type { Continuation, PauseReason } from "./pause-words.ts";
import type { FailurePhase } from "./failure-words.ts";
import { isLive } from "./session-state.ts";
import type { WorkGroups } from "./work-groups.ts";

/** Why a conversation has no process, and what writing will do (`conversation/list`). */
export interface ConversationPause {
  reason: PauseReason;
  since: string;
  failed: boolean;
  phase?: FailurePhase;
  cause?: { kind?: string; layer?: string; detail: string; remedy?: string };
  continuation: Continuation;
  unsent: number;
}

/** One entry of `conversation/list`. */
export interface ConversationInfo {
  conversationId: string;
  projectRoot: string;
  title?: string;
  agentCommand: string[];
  agentId?: string;
  profile?: string;
  state: SessionState | "paused";
  sessionId: string;
  stretches: number;
  startedAt: string;
  lastActivityAt: string;
  mode?: "manual" | "semi" | "autonomous" | "full";
  model?: string;
  effort?: string;
  pendingPermissions: number;
  pause?: ConversationPause;
}

/** How a conversation stands on screen: a stretch's state, or its pause. */
export type ShownState = SessionState | "paused" | "failed";

/** The conversation a session is a stretch of. A daemon before conversations names none. */
export function conversationIdOf(session: Pick<SessionInfo, "sessionId" | "conversationId">): string {
  return session.conversationId ?? session.sessionId;
}

/**
 * One row per conversation: its live stretch, else the one the daemon names as
 * current, else its latest; with the pause the daemon declared when it has no
 * process. Rows keep the order the session list gave their stretch.
 */
export function onePerConversation(
  stretches: SessionInfo[],
  conversations: ConversationInfo[],
): SessionInfo[] {
  const byConversation = new Map<string, SessionInfo[]>();
  for (const stretch of stretches) {
    const id = conversationIdOf(stretch);
    const list = byConversation.get(id) ?? [];
    list.push(stretch);
    byConversation.set(id, list);
  }
  const declared = new Map(conversations.map((info) => [info.conversationId, info]));
  const chosen = new Set<SessionInfo>();
  const rows = new Map<SessionInfo, SessionInfo>();
  for (const [id, list] of byConversation) {
    const info = declared.get(id);
    const current =
      list.find((stretch) => isLive(stretch.state)) ??
      list.find((stretch) => stretch.sessionId === info?.sessionId) ??
      [...list].sort((a, b) => b.startedAt.localeCompare(a.startedAt))[0];
    chosen.add(current);
    const row: SessionInfo = { ...current, conversationId: id, stretches: info?.stretches ?? list.length };
    if (info?.pause && info.state === "paused" && !isLive(current.state)) row.pause = info.pause;
    // What a conversation is about is what its first instruction said.
    if (!row.title && info?.title) row.title = info.title;
    rows.set(current, row);
  }
  return stretches.filter((stretch) => chosen.has(stretch)).map((stretch) => rows.get(stretch) as SessionInfo);
}

/** How a row stands: alive, it is its stretch's state; without a process, its pause. */
export function shownState(session: Pick<SessionInfo, "state" | "pause">): ShownState {
  if (isLive(session.state)) return session.state;
  if (session.pause) return session.pause.failed ? "failed" : "paused";
  return session.state;
}

/** When a conversation began: the start of its first stretch the list holds. */
export function startOf(stretches: SessionInfo[], conversationId: string): string | null {
  const starts = stretches
    .filter((stretch) => conversationIdOf(stretch) === conversationId)
    .map((stretch) => stretch.startedAt)
    .sort();
  return starts[0] ?? null;
}

/** The conversation an id names: a stretch's id leads to its conversation. */
export function conversationOf(stretches: SessionInfo[], id: string): string {
  const stretch = stretches.find((one) => one.sessionId === id);
  return stretch ? conversationIdOf(stretch) : id;
}

/**
 * The row a tab, a group or a daemon's message names: by its conversation,
 * whichever of its stretches named it.
 */
export function rowOf(rows: SessionInfo[], id: string, stretches: SessionInfo[] = []): SessionInfo | undefined {
  const named = conversationOf(stretches, id);
  return rows.find(
    (row) => row.sessionId === id || conversationIdOf(row) === id || conversationIdOf(row) === named,
  );
}

/**
 * The participants of a piece of work, as conversations. A group saved before
 * conversations holds the id of every stretch a resumption opened; each one
 * leads to its conversation, once, so nothing that was open is lost and a
 * resumed participant is not counted twice (conversacion-que-continua 4.1).
 */
export function conversationMembers(
  groups: WorkGroups,
  scope: string,
  id: string,
  stretches: SessionInfo[],
): string[] {
  const own = conversationOf(stretches, id);
  const group =
    groups[scope]?.find((ids) => ids.some((member) => conversationOf(stretches, member) === own)) ?? [id];
  return [...new Set(group.map((member) => conversationOf(stretches, member)))];
}
