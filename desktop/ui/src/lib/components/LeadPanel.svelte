<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  A coordinator's team, in the Tasks tab of its session (paneles-a-un-gesto
  D6): the tasks it delegated, each with its state in a glyph and a word, its
  agent and its branch, and with opening its session and stopping it; what it
  asks the person; and stopping the coordinator itself. It was a strip between
  the header and the conversation, and took height from both; now it is read
  beside them. The session follows the team (`lead/status`) and hands it here.
-->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { request } from "../daemon";
  import { t } from "../i18n";
  import {
    branchOf,
    stoppable,
    workerGlyph,
    workerState,
    workerTree,
    workerWord,
    type Lane,
    type LeadStatus,
    type LeadWorker,
  } from "../session-tasks";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import { fleet, pending, pushNotice, refreshSessions } from "../stores";

  let { sessionId, projectRoot, lead, lanes = [], onOpenSession }: {
    sessionId: string;
    projectRoot: string;
    /** The coordinator's own account of its team. */
    lead: LeadStatus;
    /** The worktrees of the project, which is where a worker's branch is said. */
    lanes?: Lane[];
    onOpenSession: (sessionId: string) => void;
  } = $props();

  let stopping = $state(false);
  /** The whole team was told to stop: said until the team's own account says so. */
  let toldAll = $state(false);
  let confirmStop = $state(false);
  const tree = $derived(workerTree(lead.workers));

  async function stop(keepWorkers: boolean) {
    confirmStop = false;
    stopping = true;
    try {
      await request("lead/stop", { sessionId, projectRoot, keepWorkers });
      if (!keepWorkers) toldAll = true;
    } catch (error) {
      pushNotice((error as { message?: string })?.message ?? String(error), "danger");
    } finally {
      stopping = false;
    }
  }

  /** Tells one worker to stop: its turn is cancelled, as any turn is. */
  async function stopWorker(worker: LeadWorker) {
    if (!worker.sessionId) return;
    try {
      await invoke("daemon_notify", { method: "session/cancel", params: { sessionId: worker.sessionId } });
    } catch (error) {
      pushNotice((error as { message?: string })?.message ?? String(error), "danger");
    }
  }
</script>

<section class="lead" aria-label={$t("lead.title")}>
  <div class="lead-head">
    <h3>
      {$t("lead.workers")} · {lead.workers.length}
    </h3>
    {#if lead.running}
      <button class="ghost" disabled={stopping || toldAll || lead.stopping} onclick={() => { confirmStop = true; }}>
        {$t("lead.stop")}
      </button>
    {/if}
  </div>
  {#if lead.limits}
    <p class="faint">{$t("lead.limits", { depth: lead.limits.depth, parallel: lead.limits.parallel, attempts: lead.limits.attempts })}</p>
  {/if}
  {#if lead.questions.length}
    <div class="questions">
      <strong>{$t("lead.questions")} · {lead.questions.length}</strong>
      <ul>{#each lead.questions as question}<li>{question}</li>{/each}</ul>
    </div>
  {/if}
  {#if lead.workers.length}
    <ul class="workers">
      {#each tree as worker (worker.id)}
        {@const state = workerState(worker, $pending.some((request) => request.sessionId === worker.sessionId))}
        {@const word = workerWord(state)}
        {@const branch = branchOf(worker, lanes)}
        <li class="worker" data-state={state} style:margin-inline-start={Math.max(0, (worker.depth ?? 1) - 1) + 'rem'}>
          <span class="glyph" aria-hidden="true">{workerGlyph(state)}</span>
          <div class="what">
            <strong>{worker.task}</strong>
            <span class="small">
              <span>{$fleet.find((agent) => agent.id === worker.agent)?.displayName ?? worker.agent}</span>
              {#if worker.specification}<code>{worker.specification.change}/{worker.specification.task}</code>{/if}
              {#if branch}<code class="branch" title={worker.worktree}>{branch}</code>{/if}
              <span class="state">{word ? $t(word) : state}</span>
              {#if worker.sha}<code title={worker.sha}>{worker.sha.slice(0, 8)}</code>{/if}
            </span>
            {#if worker.summary}<p>{worker.summary}</p>{/if}
          </div>
          <span class="acts">
            {#if worker.sessionId}
              <button class="link" title={worker.worktree} onclick={() => {
                const id = worker.sessionId!;
                void refreshSessions().catch(() => {}).then(() => onOpenSession(id));
              }}>{$t("lead.openWorker")}</button>
            {/if}
            {#if stoppable(worker)}
              <button class="link stop" aria-label={$t("panel.tasks.stopWorker.named", { task: worker.task })}
                onclick={() => void stopWorker(worker)}>{$t("panel.tasks.stopWorker")}</button>
            {/if}
          </span>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="faint">{$t("lead.empty")}</p>
  {/if}
</section>

<style>
  .lead {
    padding: var(--sp-2) var(--sp-3);
    border-bottom: 1px solid var(--hair);
  }
  .lead-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--sp-2);
  }
  h3 {
    margin: 0;
    font-size: var(--fs-dense);
    font-weight: 500;
    color: var(--text);
  }
  .lead-head button {
    font-size: var(--fs-caption);
  }
  .faint {
    margin: var(--sp-1) 0;
    color: var(--text-faint);
    font-size: var(--fs-caption);
  }
  .questions {
    margin: var(--sp-2) 0;
    font-size: var(--fs-dense);
  }
  .questions ul {
    margin: var(--sp-1) 0 0;
    padding-inline-start: var(--sp-4);
  }
  .workers {
    list-style: none;
    margin: var(--sp-2) 0 0;
    padding: 0;
    display: grid;
    gap: var(--sp-2);
  }
  /* One task: its glyph, what it is, and what can be done with it. */
  .worker {
    display: grid;
    grid-template-columns: 1.4ch minmax(0, 1fr) auto;
    gap: var(--sp-2);
    align-items: baseline;
    font-size: var(--fs-dense);
  }
  /* The glyph repeats in a shape what the word beside it says; its colour
     only repeats both. */
  .glyph {
    color: var(--text-muted);
  }
  .worker[data-state="running"] .glyph,
  .worker[data-state="completed"] .glyph {
    color: var(--ok);
  }
  .worker[data-state="permission"] .glyph {
    color: var(--warn);
  }
  .worker[data-state="failed"] .glyph,
  .worker[data-state="refused"] .glyph,
  .worker[data-state="interrupted"] .glyph {
    color: var(--danger);
  }
  .what {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .what strong {
    font-weight: 500;
    overflow-wrap: anywhere;
  }
  .small {
    display: flex;
    flex-wrap: wrap;
    column-gap: var(--sp-2);
    font-size: var(--fs-caption);
    color: var(--text-muted);
  }
  .small code {
    font-family: var(--font-mono);
    overflow-wrap: anywhere;
  }
  .state {
    color: var(--text);
  }
  .what p {
    margin: 0;
    font-size: var(--fs-caption);
    color: var(--text-muted);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .acts {
    display: flex;
    gap: var(--sp-3);
    font-size: var(--fs-caption);
    white-space: nowrap;
  }
  .acts .stop {
    color: var(--danger);
  }
</style>

{#if confirmStop}
  <ConfirmDialog title={$t("lead.stop")} message={$t("lead.stopPrompt")}
    confirmLabel={$t("lead.stopAll")} extraLabel={$t("lead.stopOnly")}
    onConfirm={() => void stop(false)} onExtra={() => void stop(true)}
    onCancel={() => { confirmStop = false; }} />
{/if}
