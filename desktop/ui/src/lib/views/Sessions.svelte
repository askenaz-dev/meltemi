<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { binaryName } from "../agents";
  import { agentLabelOf, configurationOf } from "../tree";
  import { locale, t } from "../i18n";
  import { absoluteTime, durationLabel, relativeTime } from "../time";
  import {
    fleet,
    isLive,
    pending,
    refreshSessions,
    sessions,
  } from "../stores";
  import type { ViewId } from "../registry";
  import Avatar from "../components/Avatar.svelte";
  import ConfirmDialog from "../components/ConfirmDialog.svelte";
  import EmptyState from "../components/EmptyState.svelte";
  import Icon from "../components/Icon.svelte";
  import StatusBadge from "../components/StatusBadge.svelte";
  import { shownState, type ShownState } from "../conversations";

  let {
    onOpen,
    onNavigate,
    onNewSession,
    onReviewPermission,
  }: {
    onOpen: (sessionId: string) => void;
    onNavigate: (view: ViewId) => void;
    onNewSession: () => void;
    onReviewPermission: (sessionId: string, requestId?: string) => void;
  } = $props();

  type SortKey = "started" | "agent" | "state";

  let filter = $state("");
  let filterOpen = $state(false);
  let sortKey: SortKey = $state("started");
  let ascending = $state(false);
  let stateFilter: ShownState | null = $state(null);
  let cancelTarget: string | null = $state(null);
  let filterInput: HTMLInputElement | undefined = $state();
  let tick = $state(0);

  $effect(() => {
    void refreshSessions().catch(() => {});
    const timer = setInterval(() => {
      void refreshSessions().catch(() => {});
      tick += 1; // keeps relative times honest without re-fetching
    }, 5000);
    return () => clearInterval(timer);
  });

  $effect(() => {
    if (filterOpen) filterInput?.focus();
  });

  // The shell forwards `/` here: the list owns its filter, the shell owns the key.
  $effect(() => {
    const open = () => {
      filterOpen = true;
    };
    window.addEventListener("meltemi:filter", open);
    return () => window.removeEventListener("meltemi:filter", open);
  });

  const counts = $derived.by(() => {
    // A row is a conversation, and one with no process is paused or failed,
    // never ended (conversacion-que-continua D3).
    const map = new Map<ShownState, number>();
    for (const session of $sessions) {
      map.set(shownState(session), (map.get(shownState(session)) ?? 0) + 1);
    }
    return map;
  });

  const names = $derived(new Map($fleet.map(agent => [agent.id, agent.displayName])));
  const displayAgent = (id: string) => names.get(id) || id;

  const rows = $derived.by(() => {
    void tick;
    const needle = filter.trim().toLowerCase();
    let list = $sessions.filter((session) => {
      if (stateFilter && shownState(session) !== stateFilter) return false;
      if (!needle) return true;
      return (
        session.sessionId.toLowerCase().includes(needle) ||
        (session.title ?? "").toLowerCase().includes(needle) ||
        agentLabelOf(session).toLowerCase().includes(needle) ||
        displayAgent(agentLabelOf(session)).toLowerCase().includes(needle) ||
        (configurationOf(session) ?? "").toLowerCase().includes(needle) ||
        (session.profile ?? "").toLowerCase().includes(needle) ||
        session.projectRoot.toLowerCase().includes(needle)
      );
    });
    const direction = ascending ? 1 : -1;
    list = [...list].sort((a, b) => {
      if (sortKey === "agent") {
        return direction * displayAgent(agentLabelOf(a)).localeCompare(displayAgent(agentLabelOf(b)));
      }
      if (sortKey === "state") return direction * shownState(a).localeCompare(shownState(b));
      return direction * a.startedAt.localeCompare(b.startedAt);
    });
    return list;
  });

  function sortBy(key: SortKey) {
    if (sortKey === key) ascending = !ascending;
    else {
      sortKey = key;
      ascending = key !== "started";
    }
  }


  function cancel(sessionId: string) {
    cancelTarget = null;
    void invoke("daemon_notify", { method: "session/cancel", params: { sessionId } });
    setTimeout(() => void refreshSessions().catch(() => {}), 500);
  }

  function ariaSort(key: SortKey): "ascending" | "descending" | "none" {
    if (sortKey !== key) return "none";
    return ascending ? "ascending" : "descending";
  }
</script>

<div class="view">
  {#if $sessions.length === 0}
    <EmptyState
      glyph="sessions"
      title={$t("sessions.empty.title")}
      hint={$t("sessions.empty.hint")}
    >
      <button class="primary" onclick={onNewSession}>
        <Icon name="plus" size={14} />
        {$t("session.new")}
      </button>
      <button onclick={() => onNavigate("fleet")}>{$t("sessions.empty.fleet")}</button>
    </EmptyState>
  {:else}
    <div class="toolbar">
      <div class="chips" role="group" aria-label={$t("sessions.filterByState")}>
        <button
          class="pill"
          class:sel={stateFilter === null}
          aria-pressed={stateFilter === null}
          onclick={() => (stateFilter = null)}
        >
          {$t("sessions.all")} <span class="counter">{$sessions.length}</span>
        </button>
        {#each [...counts] as [state, count] (state)}
          <button
            class="pill"
            class:sel={stateFilter === state}
            aria-pressed={stateFilter === state}
            onclick={() => (stateFilter = stateFilter === state ? null : state)}
          >
            <StatusBadge {state} />
            <span class="counter">{count}</span>
          </button>
        {/each}
      </div>

      <div class="filter">
        {#if filterOpen}
          <input
            bind:this={filterInput}
            bind:value={filter}
            placeholder={$t("sessions.filterPlaceholder")}
            aria-label={$t("sessions.filterPlaceholder")}
            onkeydown={(event) => {
              event.stopPropagation();
              if (event.key === "Escape") {
                filter = "";
                filterOpen = false;
              }
            }}
          />
        {:else}
          <button class="ghost" onclick={() => (filterOpen = true)}>
            <Icon name="search" size={14} />
            <kbd>/</kbd>
          </button>
        {/if}
      </div>
    </div>

    <div class="tableWrap">
      <table class="dense">
        <thead>
          <tr>
            <th scope="col">{$t("sessions.col.session")}</th>
            <th scope="col" aria-sort={ariaSort("agent")}>
              <button class="ghost sortBtn" onclick={() => sortBy("agent")}>
                {$t("sessions.col.agent")}
              </button>
            </th>
            <th scope="col">{$t("sessions.subscription")}</th>
            <th scope="col" aria-sort={ariaSort("state")}>
              <button class="ghost sortBtn" onclick={() => sortBy("state")}>
                {$t("sessions.col.state")}
              </button>
            </th>
            <th scope="col">{$t("sessions.col.duration")}</th>
            <th scope="col" aria-sort={ariaSort("started")}>
              <button class="ghost sortBtn" onclick={() => sortBy("started")}>
                {$t("sessions.col.started")}
              </button>
            </th>
            <th scope="col" class="right">{$t("sessions.col.actions")}</th>
          </tr>
        </thead>
        <tbody>
          {#each rows as session (session.sessionId)}
            {@const waiting = $pending.find((item) => item.sessionId === session.sessionId && !item.expired)}
            <tr>
              <td>
                <button class="link named" title={session.title || displayAgent(agentLabelOf(session))} onclick={() => onOpen(session.sessionId)}>
                  <span class="title">{session.title || displayAgent(agentLabelOf(session))}</span>
                </button>
              </td>
              <td>
                <span class="agent">
                  <Avatar
                    id={agentLabelOf(session)}
                    name={agentLabelOf(session)}
                    size={20}
                  />
                  <span class="agentText" title={binaryName(session.agentCommand)}>
                    {displayAgent(agentLabelOf(session))}
                  </span>
                </span>
              </td>
              <td>
                {#if session.profile}
                  <span class="pill" title={$t("sessions.subscription")}>{configurationOf(session)}</span>
                {:else}
                  <span class="faint">{$t("sessions.subscription.none")}</span>
                {/if}
              </td>
              <td>
                <StatusBadge state={shownState(session)} />
                {#if session.resumable && !isLive(session.state) && !session.pause}
                  <span class="pill info">{$t("sessions.resumable")}</span>
                {/if}
              </td>
              <td class="faint">{durationLabel(session.startedAt, session.endedAt)}</td>
              <td>
                <time
                  datetime={session.startedAt}
                  title={absoluteTime(session.startedAt, $locale)}
                  aria-label={absoluteTime(session.startedAt, $locale)}
                >
                  {relativeTime(session.startedAt, $locale)}
                </time>
              </td>
              <td class="right actions">
                <!-- Directing and resuming both happen in the conversation now:
                     the button opens it, where the composer is already focused
                     and already knows which of the two this session allows. -->
                {#if isLive(session.state)}
                  {#if waiting || session.state === "waiting_permission"}
                    <button class="primary" onclick={() => onReviewPermission(session.sessionId, waiting?.requestId)}>
                      {$t("sessions.reviewPermission")}
                    </button>
                  {/if}
                  <button class="ghost" onclick={() => onOpen(session.sessionId)}>
                    {$t(session.state === "waiting_permission" ? "sessions.reviewPermission" : "sessions.direct")}
                  </button>
                  <button
                    class="ghost destructive"
                    onclick={() => (cancelTarget = session.sessionId)}
                  >
                    {$t("sessions.cancelShort")}
                  </button>
                {:else if session.pause && session.pause.continuation !== "none"}
                  <!-- Opens the conversation, where writing continues it: the
                       word is the one its composer will use. -->
                  <button class="ghost" onclick={() => onOpen(session.sessionId)}>
                    {$t(session.pause.continuation === "handoff"
                      ? "compose.handoff.button"
                      : session.pause.continuation === "retry"
                        ? "compose.retry.button"
                        : "compose.resume.button")}
                  </button>
                {:else if session.resumable && !session.pause}
                  <button class="ghost" onclick={() => onOpen(session.sessionId)}>
                    {$t("sessions.resume")}
                  </button>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if rows.length === 0}
        <p class="none">{$t("sessions.noMatch")}</p>
      {/if}
    </div>
  {/if}
</div>

{#if cancelTarget}
  <ConfirmDialog
    title={$t("confirm.title")}
    message={$t("sessions.cancel.warning")}
    confirmLabel={$t("sessions.cancel")}
    onConfirm={() => cancelTarget && cancel(cancelTarget)}
    onCancel={() => (cancelTarget = null)}
  />
{/if}

<style>
  .view {
    height: 100%;
    display: grid;
    grid-template-rows: auto 1fr;
    min-height: 0;
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: var(--sp-3);
    padding: var(--panel-pad) var(--panel-pad) 14px;
    flex-wrap: wrap;
  }
  .chips {
    display: flex;
    gap: var(--sp-1);
    flex-wrap: wrap;
  }
  .chips .pill {
    border: 1px solid transparent;
    cursor: pointer;
    background: transparent;
    padding: 6px 10px;
    font-size: var(--fs-dense);
    /* Deliberately tighter than the skin's --sp-2, matching .pill (design D1). */
    gap: var(--sp-1);
  }
  .chips .pill.sel {
    background: var(--surface-2);
    color: var(--text);
  }
  .filter {
    margin-left: auto;
  }
  .filter button {
    /* Deliberately tighter than the skin's --sp-2 (design D1). */
    gap: var(--sp-1);
  }
  kbd {
    font: inherit;
    font-size: var(--fs-caption);
    border: 1px solid var(--border);
    border-radius: 3px;
    padding: 0 4px;
    color: var(--text-faint);
  }
  .tableWrap {
    overflow: auto;
    min-height: 0;
    padding: 0 var(--panel-pad) var(--panel-pad);
  }
  .sortBtn {
    font: inherit;
    font-size: var(--fs-caption);
    text-transform: uppercase;
    letter-spacing: 0.5px;
    color: var(--text-faint);
    padding: 0;
  }
  .named {
    display: inline-flex;
    align-items: baseline;
    gap: var(--sp-2);
    min-width: 0;
    max-width: 100%;
    text-align: left;
  }
  .actions .destructive:not(:hover) { border-color: transparent; color: var(--text-muted); }
  .tableWrap table.dense td { padding-block: var(--nav-y); }
  .named .title {
    font-weight: 500;
    font-size: var(--fs-body);
    max-width: clamp(14ch, 27vw, 54ch);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text);
  }
  .agent {
    display: inline-flex;
    align-items: center;
    gap: var(--sp-2);
  }
  .agentText {
    display: inline-flex;
    flex-direction: column;
    line-height: 1.2;
  }
  .right {
    text-align: right;
  }
  .actions {
    white-space: nowrap;
  }
  .actions button {
    font-size: var(--fs-caption);
  }
  .faint {
    color: var(--text-faint);
  }
  .none {
    margin: var(--sp-4);
    color: var(--text-muted);
    font-size: var(--fs-dense);
  }
</style>
