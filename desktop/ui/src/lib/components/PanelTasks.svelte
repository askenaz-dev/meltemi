<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The Tasks tab of a session's panel (paneles-a-un-gesto D6): what the session
  has running besides its own turn. The workers a coordinator launched, the
  other participants of a work with several agents, and the messages that wait
  for the turn to end. The session's header counts the same things and leads
  here.
-->
<script lang="ts">
  import { conn, request } from "../daemon";
  import { t } from "../i18n";
  import { type Lane, type LeadStatus } from "../session-tasks";
  import type { SessionInfo } from "../stores";
  import { agentNameOf, configurationOf } from "../tree";
  import LeadPanel from "./LeadPanel.svelte";
  import StatusBadge from "./StatusBadge.svelte";
  import { shownState } from "../conversations";

  let {
    sessionId,
    projectRoot,
    shown,
    lead,
    participants,
    queued,
    onOpenSession,
  }: {
    sessionId: string;
    projectRoot: string | null;
    /** Whether this tab is the one in front. */
    shown: boolean;
    /** The team of a session that coordinates one; null for any other. */
    lead: LeadStatus | null;
    /** The sessions of the work this one belongs to, itself included. */
    participants: SessionInfo[];
    /** The messages waiting for the turn to end, in order. */
    queued: string[];
    onOpenSession: (sessionId: string) => void;
  } = $props();

  /** The project's worktrees, which is where a worker's branch is said. */
  let lanes = $state<Lane[]>([]);
  const housed = $derived((lead?.workers ?? []).filter((worker) => worker.worktree).length);
  // Asked when the tab is looked at and a worker has a worktree to name, and
  // again when their number changes. Never before, and never on a clock.
  $effect(() => {
    const root = projectRoot;
    if (!shown || !root || housed === 0 || $conn.state !== "connected") return;
    let closed = false;
    void request<{ worktrees: Lane[] }>("worktree/list", { projectRoot: root })
      .then((answer) => {
        if (!closed) lanes = answer.worktrees ?? [];
      })
      .catch(() => {
        // Without the list a worker is shown without its branch, not without itself.
      });
    return () => {
      closed = true;
    };
  });

  const many = $derived(participants.length > 1);
  const nothing = $derived(!lead && !many && queued.length === 0);
  /** What the tab holds, in a line. */
  const sum = $derived(
    [
      lead
        ? lead.workers.length === 1
          ? $t("panel.tasks.workers.one")
          : $t("panel.tasks.workers.many", { n: lead.workers.length })
        : "",
      many ? $t("panel.tasks.participants.many", { n: participants.length }) : "",
      queued.length === 1
        ? $t("panel.tasks.queued.one")
        : queued.length > 1
          ? $t("panel.tasks.queued.many", { n: queued.length })
          : "",
    ]
      .filter(Boolean)
      .join(" · "),
  );
</script>

<div class="tasks">
  <div class="head" role="status">{nothing ? $t("panel.tab.tasks") : sum}</div>
  {#if nothing}
    <p class="empty">{$t("panel.tasks.empty")}</p>
  {/if}
  {#if lead && projectRoot}
    <LeadPanel {sessionId} {projectRoot} {lead} {lanes} {onOpenSession} />
  {/if}
  {#if many}
    <section aria-labelledby="ptasks-who-{sessionId}">
      <h3 id="ptasks-who-{sessionId}">{$t("panel.tasks.participants")} · {participants.length}</h3>
      <ul class="participants">
        {#each participants as member (member.sessionId)}
          <li aria-current={member.sessionId === sessionId ? "true" : undefined}>
            <!-- A participant is a conversation: paused, never ended
                 (conversacion-que-continua D10). -->
            <StatusBadge state={shownState(member)} />
            <span class="who">
              <strong>{agentNameOf(member)}{member.profile ? " · " + configurationOf(member) : ""}</strong>
              <span class="small">{member.title || member.sessionId}</span>
            </span>
            {#if member.sessionId === sessionId}
              <span class="small here">{$t("panel.tasks.thisSession")}</span>
            {:else}
              <button class="link" onclick={() => onOpenSession(member.sessionId)}>{$t("lead.openWorker")}</button>
            {/if}
          </li>
        {/each}
      </ul>
    </section>
  {/if}
  {#if queued.length > 0}
    <section aria-labelledby="ptasks-queue-{sessionId}">
      <h3 id="ptasks-queue-{sessionId}">{$t("panel.tasks.queue")} · {queued.length}</h3>
      <ol class="queue">
        {#each queued as text, at (at)}
          <li>{text}</li>
        {/each}
      </ol>
      <p class="small">{$t("panel.tasks.queue.note")}</p>
    </section>
  {/if}
</div>

<style>
  .tasks {
    flex: 1 1 0;
    min-height: 0;
    overflow: auto;
    display: flex;
    flex-direction: column;
  }
  .head {
    flex: none;
    display: flex;
    align-items: center;
    min-height: var(--row-h);
    padding: var(--sp-1) var(--sp-3);
    border-bottom: 1px solid var(--hair);
    font-size: var(--fs-dense);
    color: var(--text);
  }
  .empty {
    margin: 0;
    padding: var(--sp-3);
    font-size: var(--fs-dense);
    color: var(--text-muted);
  }
  section {
    padding: var(--sp-2) var(--sp-3);
    border-bottom: 1px solid var(--hair);
  }
  h3 {
    margin: 0;
    font-size: var(--fs-dense);
    font-weight: 500;
  }
  .participants,
  .queue {
    list-style: none;
    margin: var(--sp-2) 0 0;
    padding: 0;
    display: grid;
    gap: var(--sp-2);
    font-size: var(--fs-dense);
  }
  .participants li {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    gap: var(--sp-2);
    align-items: baseline;
  }
  .who {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .who strong {
    font-weight: 500;
  }
  .small {
    font-size: var(--fs-caption);
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }
  p.small {
    margin: var(--sp-2) 0 0;
  }
  .here {
    white-space: nowrap;
  }
  .participants button {
    font-size: var(--fs-caption);
    white-space: nowrap;
  }
  /* A message that waits, as it was written. */
  .queue li {
    padding: var(--sp-1) var(--sp-2);
    background: var(--surface);
    border: 1px solid var(--hair);
    border-radius: var(--radius-control);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
