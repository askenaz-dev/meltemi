// SPDX-License-Identifier: Apache-2.0
// What the daemon says of conversations (conversacion-que-continua D2, D5, D9):
// the list with its pauses, every stretch the session list holds, and the
// hand-off report. A store of its own, read alongside `session/list`, so the
// session stores keep the shape every view already reads.

import { writable } from "svelte/store";
import { request } from "./daemon";
import type { ConversationInfo } from "./conversations";
import type { LogPage } from "./log-tail";
import type { SessionInfo } from "./stores";

/** One entry per conversation, as `conversation/list` answered last. */
export const conversations = writable<ConversationInfo[]>([]);

/** Every stretch `session/list` answered, a row per session: for ids a daemon names. */
export const stretches = writable<SessionInfo[]>([]);

/**
 * `conversation/list`, or nothing from a daemon that does not know it: the
 * lists then stay one row per session, as they were.
 */
export async function readConversations(): Promise<ConversationInfo[]> {
  try {
    const result = await request<{ conversations?: ConversationInfo[] }>("conversation/list", {});
    return Array.isArray(result?.conversations) ? result.conversations : [];
  } catch {
    return [];
  }
}

/** A daemon that does not know the method: one from before conversations. */
function unknownMethod(error: unknown): boolean {
  return (error as { code?: unknown } | null)?.code === -32601;
}

/**
 * A page of the whole thread (`conversation/log`). A daemon from before
 * conversations, which does not know the verb, is read by session, as it was:
 * its sessions are each a thread of one stretch.
 */
export async function readThread(
  conversationId: string,
  sessionId: string,
  projectRoot: string | null,
  offset: number,
  limit: number,
): Promise<LogPage> {
  try {
    const page = await request<LogPage>("conversation/log", { conversationId, projectRoot, offset, limit });
    if (Array.isArray(page?.lines) && typeof page.total === "number") return page;
  } catch (error) {
    if (!unknownMethod(error)) throw error;
  }
  return request<LogPage>("session/log", { sessionId, projectRoot, offset, limit });
}

/**
 * Follows the conversation, and every stretch that opens after
 * (`conversation/watch`); a daemon from before conversations follows the session.
 */
export async function watchThread(conversationId: string, sessionId: string, watch: boolean): Promise<void> {
  try {
    const answer = await request<{ watching?: unknown }>("conversation/watch", { conversationId, watch });
    if (typeof answer?.watching === "boolean") return;
  } catch (error) {
    if (!unknownMethod(error)) throw error;
  }
  await request("session/watch", { sessionId, watch });
}

/** The report a conversation is continued with, as the daemon composes it (D9). */
export interface HandoffReport {
  conversationId: string;
  report: string;
  lines: number;
  omitted: number;
}

/** `conversation/handoff-report`: reading it opens nothing and launches nothing. */
export function handoffReport(conversationId: string, projectRoot?: string): Promise<HandoffReport> {
  return request<HandoffReport>("conversation/handoff-report", {
    conversationId,
    ...(projectRoot ? { projectRoot } : {}),
  });
}
