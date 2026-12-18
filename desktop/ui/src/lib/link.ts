// SPDX-License-Identifier: Apache-2.0
// Whether a connection report says anything new. The bridge asks the daemon for
// its status every two seconds and reports the answer each time; a report of the
// same link is not news, and a store that published it again re-ran everything
// that reads it: the pending permissions were emptied and asked for again every
// two seconds, under the hand about to decide one (pulido-de-la-sesion D1).

import type { ConnState } from "./daemon";

/**
 * Two connected reports of the same daemon at the same endpoint. Only a live
 * link can be "the same": a failure is always news, because the companion counts
 * its attempts by how many times it is told.
 */
export function sameLink(held: ConnState, next: ConnState): boolean {
  return (
    held.state === "connected" &&
    next.state === "connected" &&
    held.version === next.version &&
    held.endpoint === next.endpoint
  );
}

/**
 * How often what the daemon does not announce is asked for again: the project
 * registry and the changes. A gate waiting for a person is noticed here, so this
 * is the longest one can wait unannounced (D2).
 */
export const QUIET_REFRESH_MS = 10_000;
