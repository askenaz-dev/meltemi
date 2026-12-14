<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { conn, request } from "../daemon";
  import { t } from "../i18n";
  import type { MessageKey } from "../messages";
  import { allSessions, fleet, onSessionEvent, pending, pushNotice, refreshSessions } from "../stores";

  let { sessionId, projectRoot, onOpenSession }: {
    sessionId: string;
    projectRoot: string;
    onOpenSession: (sessionId: string) => void;
  } = $props();

  type Worker = {
    id: string; task: string; agent: string; status: string; sessionId?: string;
    worktree?: string; sha?: string; summary?: string;
  };
  type Lead = {
    enabled: boolean; running: boolean; stopping: boolean;
    workers: Worker[]; questions: string[];
  };
  let lead = $state<Lead | null>(null);
  let stopping = $state(false);
  const sessionState = $derived($allSessions.find((session) => session.sessionId === sessionId)?.state);

  $effect(() => {
    const scope = { sessionId, projectRoot };
    if ($conn.state !== "connected") return;
    void sessionState;
    let generation = 0;
    let closed = false;
    async function refresh() {
      const current = ++generation;
      try {
        const status = await request<Lead>("lead/status", scope);
        if (!closed && current === generation) lead = status.enabled ? status : null;
      } catch {
        if (!closed && current === generation) lead = null;
      }
    }
    void refresh();
    const unsubscribe = onSessionEvent(({ sessionId: id, event }) => {
      if (id === scope.sessionId && (event.type.startsWith("lead_") || event.type === "session_ended")) {
        void refresh();
      }
    });
    return () => { closed = true; unsubscribe(); };
  });

  async function stop() {
    stopping = true;
    try {
      await request("lead/stop", { sessionId, projectRoot });
      if (lead) lead = { ...lead, stopping: true };
    } catch (error) {
      pushNotice((error as { message?: string })?.message ?? String(error), "danger");
    } finally {
      stopping = false;
    }
  }
</script>

{#if lead}
  <aside aria-label={$t("lead.title")}>
    <div class="lead-head">
      <strong>{$t("lead.title")}</strong>
      {#if lead.running}
        <button class="ghost" disabled={stopping || lead.stopping} onclick={() => void stop()}>
          {$t("lead.stop")}
        </button>
      {/if}
    </div>
    {#if lead.questions.length}
      <details open>
        <summary>{$t("lead.questions")} · {lead.questions.length}</summary>
        <ul>{#each lead.questions as question}<li>{question}</li>{/each}</ul>
      </details>
    {/if}
    <details open>
      <summary>{$t("lead.workers")} · {lead.workers.length}</summary>
      {#if lead.workers.length}
        <ul>
          {#each lead.workers as worker (worker.id)}
            <li>
              <div class="worker">
                <strong>{worker.task}</strong>
                <span>{$fleet.find((agent) => agent.id === worker.agent)?.displayName ?? worker.agent}</span>
                <span>{$t($pending.some((request) => request.sessionId === worker.sessionId)
                  ? "lead.status.permission" : ("lead.status." + worker.status) as MessageKey)}</span>
                {#if worker.sha}<code title={worker.sha}>{worker.sha.slice(0, 8)}</code>{/if}
                {#if worker.sessionId}
                  <button class="ghost" title={worker.worktree} onclick={() => {
                    const id = worker.sessionId!;
                    void refreshSessions().catch(() => {}).then(() => onOpenSession(id));
                  }}>{$t("lead.openWorker")}</button>
                {/if}
              </div>
              {#if worker.summary}<p>{worker.summary}</p>{/if}
            </li>
          {/each}
        </ul>
      {:else}
        <p>{$t("lead.empty")}</p>
      {/if}
    </details>
  </aside>
{/if}

<style>
  aside { border-bottom: 1px solid var(--hair); padding: 0.5rem 1rem; max-height: 35vh; overflow: auto; }
  .lead-head, .worker { display: flex; align-items: center; gap: 0.65rem; flex-wrap: wrap; }
  .lead-head { justify-content: space-between; }
  details { margin: 0.35rem 0; }
  summary { cursor: pointer; }
  ul { padding-inline-start: 1.25rem; margin-block: 0.3rem; }
  li { padding-block: 0.25rem; overflow-wrap: anywhere; }
  p { margin: 0.3rem 0; white-space: pre-wrap; overflow-wrap: anywhere; }
</style>
