<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { tick } from "svelte";
  import { t } from "../i18n";
  import {
    activeProject,
    allSessions,
    decidePending,
    decidingPermissions,
    pending,
    pendingStatus,
    projects,
    pushNotice,
    refreshPending,
    reviewingRules,
    reviewRules,
    setAutonomy,
    type PermissionRule,
  } from "../stores";
  import { agentNameOf, configurationOf } from "../tree";
  import EmptyState from "../components/EmptyState.svelte";
  import PermissionAsk from "../components/PermissionAsk.svelte";
  import ProjectRules from "../components/ProjectRules.svelte";

  let { target, onShowAll }: {
    target?: { sessionId: string; requestId?: string };
    onShowAll?: () => void;
  } = $props();
  let heading: HTMLHeadingElement | undefined = $state();
  const visible = $derived(target
    ? $pending.filter((item) => item.sessionId === target?.sessionId &&
        (!target.requestId || item.requestId === target.requestId))
    : $pending);
  const session = $derived($allSessions.find((item) => item.sessionId === target?.sessionId));
  /** The project a person asked to review, which comes first and takes the keyboard. */
  const reviewing = $derived($reviewingRules);
  /**
   * A section for every project whose file has rules that wait, and for the
   * active one, which shows what it accepted and its restrictions too
   * (reglas-de-un-repositorio-ajeno, design "Pantallas"). A project without
   * rules draws nothing.
   */
  const ruled = $derived.by(() => {
    const roots = $projects
      .filter((project) => project.exists && (project.rulesWaiting ?? 0) > 0)
      .map((project) => project.root);
    if ($activeProject && !roots.includes($activeProject)) roots.push($activeProject);
    return roots.filter((root) => root !== reviewing);
  });

  // Leaving the view answers the request to review: coming back shows the tray.
  $effect(() => () => reviewingRules.set(null));

  $effect(() => {
    if (target) void tick().then(() => heading?.focus());
  });

  $effect(() => {
    void refreshPending().catch(() => {});
    const timer = setInterval(() => {
      void refreshPending().catch(() => {});
    }, 5000);
    return () => clearInterval(timer);
  });

  function failed(raw: unknown) {
    const e = raw as { message?: string };
    pushNotice(`${$t("common.error")}: ${e?.message ?? String(raw)}`, "danger");
  }

  async function decide(requestId: string, optionId: string, persistRule?: PermissionRule) {
    try {
      await decidePending(requestId, optionId, persistRule);
    } catch (raw) {
      failed(raw);
    }
  }
</script>

<div class="page">
{#if reviewing}
  <div class="sections">
    <ProjectRules projectRoot={reviewing} focus />
  </div>
{/if}

{#if target}
  <header class="scope">
    <h2 bind:this={heading} tabindex="-1">{$t("permissions.focusTitle", { session: session?.title || target.sessionId })}</h2>
    <button onclick={onShowAll}>{$t("permissions.showAll")}</button>
  </header>
{/if}

{#if $pendingStatus === "error"}
  <div class="scope" role="status">
    <span>{$t("mobile.sync.failed")}</span>
    <button onclick={() => void refreshPending().catch(() => {})}>{$t("mobile.sync.retry")}</button>
  </div>
{:else if $pendingStatus === "loading"}
  <p class="scope" role="status">{$t("mobile.sync.loading")}</p>
{:else if visible.length === 0}
  <EmptyState
    glyph="permissions"
    title={$t(target ? "permissions.selectedUnavailable" : "permissions.empty.title")}
    hint={$t(target ? "permissions.selectedUnavailable.hint" : "permissions.empty.hint")}
  />
{:else}
  <ul aria-label={$t("permissions.title")}>
    {#each visible as item, index (item.requestId)}
      {@const busy = $decidingPermissions.has(item.requestId)}
      {@const owner = $allSessions.find((session) => session.sessionId === item.sessionId)}
      {@const coordinator = $allSessions.find((session) => session.sessionId === item.coordinatorSessionId)}
      <li class:expired={item.expired}>
        <p class="meta">
          <span title={item.sessionId}>{owner?.title || (owner && configurationOf(owner)) || owner?.agentId || $t("conv.agent")}</span>
          {#if item.coordinatorSessionId} · {$t("lead.title")} {coordinator?.title ?? item.coordinatorSessionId.slice(0, 8)}{/if} ·
          {$t("permissions.waitingFor", { s: item.waitingSeconds })}
          {#if item.expired}
            · <span class="expiredTag">! {$t("permissions.expired")}</span>
          {:else if item.expiresInSeconds !== undefined}
            · <span class="timer">{$t("permissions.expiresIn", { s: item.expiresInSeconds })}</span>
          {/if}
        </p>
        {#if item.expired}
          <strong>{item.summary}</strong>
        {:else}
          <PermissionAsk
            {item}
            who={owner ? agentNameOf(owner) : $t("conv.agent")}
            {busy}
            autofocus={index === 0}
            onDecide={(optionId, rule) => void decide(item.requestId, optionId, rule)}
            onMode={(mode) => void setAutonomy(item.sessionId, mode).catch(failed)}
            onReviewRules={owner ? () => reviewRules(owner.projectRoot) : undefined}
          />
        {/if}
      </li>
    {/each}
  </ul>
{/if}

{#if ruled.length > 0}
  <div class="sections">
    {#each ruled as root (root)}
      <ProjectRules projectRoot={root} />
    {/each}
  </div>
{/if}
</div>

<style>
  .page {
    height: 100%;
    overflow: auto;
  }
  .sections {
    margin: 0 auto;
    max-width: 1000px;
    padding: var(--panel-pad);
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--sp-3);
  }
  .scope {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--sp-2);
    padding: var(--panel-pad);
  }
  .scope h2 {
    margin: 0;
    overflow-wrap: anywhere;
  }
  ul {
    list-style: none;
    margin: 0 auto;
    max-width: 1000px;
    grid-template-columns: minmax(0,1fr);
    padding: var(--panel-pad);
    display: grid;
    gap: var(--sp-3);
    align-content: start;
  }
  li {
    background: var(--surface);
    border: 1px solid var(--hair);
    border-radius: var(--radius-panel);
    padding: var(--panel-pad);
    overflow-wrap: anywhere;
    grid-template-columns: minmax(0,1fr);
    display: grid;
    gap: var(--sp-2);
  }
  li.expired {
    border-color: var(--warn);
  }
  .expiredTag {
    color: var(--warn);
    white-space: nowrap;
  }
  .timer {
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .meta {
    margin: 0;
    color: var(--text-muted);
    font-size: 0.8125rem;
  }
  /* Hard rule: the tray never animates its layout — nothing moves under
     the cursor while a permission is being decided. */
  li {
    transition: none !important;
  }
</style>
