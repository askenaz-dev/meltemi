// SPDX-License-Identifier: Apache-2.0
// The webview's only door to the daemon: the `daemon_request` Tauri command
// (RPC passthrough) plus the `daemon:state` / `daemon:incoming` events pushed
// by the bridge actor. No fetch, no sockets (CSP enforces it).

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { get, readonly, writable, type Readable } from "svelte/store";
import { sameLink } from "./link";

export type ConnState =
  | { state: "connecting" }
  | {
      state: "connected";
      version: string;
      /** As of the moment the link was made: a later report of the same link is
          not published (link.ts). */
      uptimeSeconds: number;
      sessions: number;
      endpoint: string;
    }
  | { state: "unreachable"; detail: string; endpoint: string }
  /**
   * The far side said no, for good: the actor has stopped and will not dial
   * again until the host restarts it. Only the mobile companion's dialer
   * produces it today (companero-que-conecta D3); the desktop's never
   * refuses, it only waits.
   */
  | {
      state: "refused";
      kind: "hostKeyChanged" | "rejected";
      detail: string;
      endpoint: string;
    };

/**
 * One fleet agent offered as a way out of a resolution refusal (2000/2001).
 * Same vocabulary `fleet/list` publishes, computed by the same detection path,
 * so this list and the Fleet view cannot disagree.
 */
export interface AgentCandidate {
  id: string;
  detected: boolean;
  installState: string;
  remedy?: string;
  remedyCommand?: string;
}

/** The bridge's structured error: contract `ErrorData` or local unreachable. */
export interface DaemonError {
  code: number | null;
  message: string;
  kind: string;
  detail: string | null;
  remedy: string | null;
  /** Present when the refusal was about resolving an agent. */
  candidates?: AgentCandidate[];
  /**
   * Why a configuration was refused (2005), as the daemon sent it: a stable
   * reason and, when the reason is about one, the request field. A reason this
   * build does not know is shown with `detail` (flota-en-arbol design D5).
   */
  subscriptionRefused?: { reason: string; field?: string };
}

export interface IncomingMessage {
  method: string;
  params: unknown;
}

/** Sends one JSON-RPC request to the daemon through the bridge. */
export function request<T = unknown>(
  method: string,
  params: unknown = {},
): Promise<T> {
  return invoke<T>("daemon_request", { method, params });
}

const connStore = writable<ConnState>({ state: "connecting" });

/** Live connection state, fed by the `daemon:state` event. */
export const conn: Readable<ConnState> = readonly(connStore);

/** The companion is replacing or suspending its native bridge. */
export function resetConnection(): void {
  connStore.set({ state: "connecting" });
}

/** Starts the connection-state listener; returns its unlisten handle. */
export function startConnListener(): Promise<UnlistenFn> {
  return listen<ConnState>("daemon:state", (event) => {
    if (sameLink(get(connStore), event.payload)) return;
    connStore.set(event.payload);
  });
}

/** Subscribes to daemon-initiated traffic (session events, permissions). */
export function onIncoming(
  handler: (message: IncomingMessage) => void,
): Promise<UnlistenFn> {
  return listen<IncomingMessage>("daemon:incoming", (event) => {
    handler(event.payload);
  });
}
