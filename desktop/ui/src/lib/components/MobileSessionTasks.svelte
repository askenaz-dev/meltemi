<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  What a session has running besides its turn, on the phone (paneles-a-un-gesto
  D8): the workers a coordinator launched and the messages that wait. It reads,
  with one exception: a worker that runs can be told to stop, and the phone
  asks before it does. The answers and the words are the desktop's
  (`lead/status`; the queue is what the log holds as written and not sent).
-->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { conn, request } from "../daemon";
  import { fold, type FoldEvent } from "../conversation";
  import { t } from "../i18n";
  import { followLead } from "../lead-status";
  import { tailLog, type LogPage, type LogTail } from "../log-tail";
  import {
    queuedOf,
    stoppable,
    workerGlyph,
    workerState,
    workerTree,
    workerWord,
    type LeadStatus,
    type LeadWorker,
  } from "../session-tasks";
  import { fleet, isLive, onSessionEvent, pending, pushNotice, type SessionInfo } from "../stores";
  import ConfirmDialog from "./ConfirmDialog.svelte";

  /** How many of the latest events are looked at for messages that wait. */
  const RECENT_EVENTS = 500;
  let { session }: { session: SessionInfo } = $props();

  let lead = $state<LeadStatus | null>(null);
  let events: FoldEvent[] = $state([]);
  let total = $state(0);
  /** The worker the person asked to stop, while the phone asks whether to. */
  let stopping = $state<LeadWorker | null>(null);

  $effect(() => {
    if ($conn.state !== "connected") return;
    void session.state;
    return followLead({ sessionId: session.sessionId, projectRoot: session.projectRoot }, (status) => {
      lead = status;
    });
  });

  // The queue is read from the session's own log: what was written and has
  // not been sent. A phone looks at the latest events, and says so when the
  // log holds more.
  $effect(() => {
    const connection = $conn;
    const sessionId = session.sessionId;
    const projectRoot = session.projectRoot;
    if (connection.state !== "connected") return;
    let disposed = false;
    let tail: LogTail | undefined;
    const read = async (offset: number, limit: number) => {
      const page = await request<LogPage>("session/log", { sessionId, projectRoot, offset, limit });
      if (!disposed) total = page.total;
      return page;
    };
    const removeListener = onSessionEvent((message) => {
      if (message.sessionId === sessionId) tail?.ring();
    });
    events = [];
    void (async () => {
      const startOffset = Math.max(0, (await read(0, 1)).total - RECENT_EVENTS);
      if (disposed) return;
      tail = tailLog({
        read,
        startOffset,
        admit(lines, first) {
          const parsed = lines.flatMap((line, index) => {
            try {
              const event = JSON.parse(line) as Omit<FoldEvent, "id">;
              if (typeof event?.type !== "string" || typeof event.ts !== "string") return [];
              return [{ ...event, id: first + index }];
            } catch {
              return [];
            }
          });
          events = [...events, ...parsed].slice(-RECENT_EVENTS);
        },
        pause: () => 120,
        growing: () => isLive(session.state),
      });
      await tail.pull();
    })().catch(() => {
      // Without the log the sheet shows the team and no queue, not nothing.
    });
    return () => {
      disposed = true;
      tail?.stop();
      removeListener();
    };
  });

  const queued = $derived(queuedOf(fold(events)));
  const workers = $derived(workerTree(lead?.workers ?? []));
  const nothing = $derived(workers.length === 0 && queued.length === 0);

  async function stop(worker: LeadWorker) {
    stopping = null;
    if (!worker.sessionId) return;
    try {
      await invoke("daemon_notify", { method: "session/cancel", params: { sessionId: worker.sessionId } });
    } catch (raw) {
      const error = raw as { message?: string };
      pushNotice(`${$t("common.error")}: ${error?.message ?? String(raw)}`, "danger");
    }
  }
</script>

{#if nothing}
  <p>{$t("panel.tasks.empty")}</p>
{/if}
{#if workers.length > 0}
  <section aria-labelledby="mobile-tasks-workers">
    <h2 id="mobile-tasks-workers">{$t("lead.workers")} · {workers.length}</h2>
    <ul>
      {#each workers as worker (worker.id)}
        {@const state = workerState(worker, $pending.some((request) => request.sessionId === worker.sessionId))}
        {@const word = workerWord(state)}
        <li data-worker={worker.id}>
          <span class="what">
            <span class="glyph" aria-hidden="true">{workerGlyph(state)}</span>
            <strong>{worker.task}</strong>
          </span>
          <span class="hint">
            {$fleet.find((agent) => agent.id === worker.agent)?.displayName ?? worker.agent} · {word ? $t(word) : state}
          </span>
          {#if worker.summary}<span class="hint">{worker.summary}</span>{/if}
          {#if stoppable(worker)}
            <!-- Away from where the thumb rests, and asked about before it acts. -->
            <span class="acts">
              <button onclick={() => (stopping = worker)}>
                {$t("panel.tasks.stopWorker.named", { task: worker.task })}
              </button>
            </span>
          {/if}
        </li>
      {/each}
    </ul>
  </section>
{/if}
{#if queued.length > 0}
  <section aria-labelledby="mobile-tasks-queue">
    <h2 id="mobile-tasks-queue">{$t("panel.tasks.queue")} · {queued.length}</h2>
    <ol>
      {#each queued as text, at (at)}
        <li>{text}</li>
      {/each}
    </ol>
    <p class="hint">{$t("panel.tasks.queue.note")}</p>
  </section>
{/if}
{#if total > RECENT_EVENTS}
  <p class="hint">{$t("mobile.tasks.recent", { n: RECENT_EVENTS })}</p>
{/if}

{#if stopping}
  {@const worker = stopping}
  <ConfirmDialog
    title={$t("mobile.tasks.stop.ask", { task: worker.task })}
    message={$t("mobile.tasks.stop.scope")}
    confirmLabel={$t("panel.tasks.stopWorker")}
    onCancel={() => (stopping = null)}
    onConfirm={() => void stop(worker)}
  />
{/if}

<style>
  button {
    min-height: var(--touch-min);
    min-width: var(--touch-min);
    background: var(--surface);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    padding: var(--sp-2) var(--sp-3);
    text-align: left;
  }
  h2 {
    margin: var(--sp-3) 0 0;
    font-size: var(--fs-caption);
  }
  p {
    margin: var(--sp-2) 0;
  }
  ul,
  ol {
    list-style: none;
    margin: var(--sp-2) 0 0;
    padding: 0;
    display: grid;
    gap: var(--sp-2);
  }
  li {
    display: grid;
    gap: var(--sp-1);
    padding: var(--sp-2);
    background: var(--surface);
    border: 1px solid var(--hair);
    border-radius: var(--radius-control);
    overflow-wrap: anywhere;
  }
  .what {
    display: flex;
    gap: var(--sp-2);
    align-items: baseline;
  }
  .what strong {
    font-weight: 500;
  }
  .glyph {
    flex: none;
    color: var(--text-muted);
  }
  .hint {
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  .acts {
    display: flex;
    margin-top: var(--sp-1);
  }
  /* A destructive control reads as one, by its word and by its border. */
  .acts button {
    border-color: var(--danger);
    color: var(--danger);
  }
</style>
