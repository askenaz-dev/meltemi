// SPDX-License-Identifier: Apache-2.0
// A coordinator's team, kept up to date for whoever shows it: asked once, and
// again each time the session says something about its team or ends. The
// session's header counts from it and the Tasks tab lists it, so both read one
// answer (paneles-a-un-gesto D6).

import { request } from "./daemon";
import type { LeadStatus } from "./session-tasks";
import { onSessionEvent } from "./stores";

/**
 * Follows the team of a session. `onChange` gets the coordinator's account, or
 * null for a session that coordinates nobody. Returns what stops following.
 */
export function followLead(
  scope: { sessionId: string; projectRoot: string },
  onChange: (lead: LeadStatus | null) => void,
): () => void {
  let generation = 0;
  let closed = false;
  async function refresh() {
    const current = ++generation;
    try {
      const status = await request<LeadStatus>("lead/status", scope);
      if (!closed && current === generation) onChange(status.enabled ? status : null);
    } catch {
      if (!closed && current === generation) onChange(null);
    }
  }
  void refresh();
  const unsubscribe = onSessionEvent(({ sessionId, event }) => {
    if (sessionId === scope.sessionId && (event.type.startsWith("lead_") || event.type === "session_ended")) {
      void refresh();
    }
  });
  return () => {
    closed = true;
    unsubscribe();
  };
}
