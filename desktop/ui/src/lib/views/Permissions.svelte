<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { tick } from "svelte";
  import { t } from "../i18n";
  import {
    allSessions,
    decidePending,
    decidingPermissions,
    pending,
    pendingStatus,
    pushNotice,
    refreshPending,
    type PermissionRule,
  } from "../stores";
  import { inWords, kindWord, optionWord } from "../permission-words";
  import EmptyState from "../components/EmptyState.svelte";

  let { target, onShowAll }: {
    target?: { sessionId: string; requestId?: string };
    onShowAll?: () => void;
  } = $props();
  let heading: HTMLHeadingElement | undefined = $state();
  let persistRules: Record<string, boolean> = $state({});
  const visible = $derived(target
    ? $pending.filter((item) => item.sessionId === target?.sessionId &&
        (!target.requestId || item.requestId === target.requestId))
    : $pending);
  const session = $derived($allSessions.find((item) => item.sessionId === target?.sessionId));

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

  function ruleLabel(rule: PermissionRule): string {
    const match = rule.tool ?? rule.commandPrefix ?? rule.pathPrefix ?? "*";
    return `${rule.effect}: ${match}`;
  }

  async function decide(
    requestId: string,
    optionId: string,
    persistRule?: PermissionRule,
  ) {
    try {
      await decidePending(requestId, optionId, persistRule);
    } catch (raw) {
      const e = raw as { message?: string };
      pushNotice(`${$t("common.error")}: ${e?.message ?? String(raw)}`, "danger");
    }
  }
</script>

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
        <div class="head">
          <strong>{item.summary}</strong>
          {#if item.expired}
            <span class="expiredTag">! {$t("permissions.expired")}</span>
          {:else if item.expiresInSeconds !== undefined}
            <span class="timer">
              {$t("permissions.expiresIn", { s: item.expiresInSeconds })}
            </span>
          {:else}
            <span class="timer">{$t("permissions.waitingHuman")}</span>
          {/if}
        </div>
        <p class="meta">
          {$t("permissions.tool")}: {inWords($t, kindWord(item.tool), item.tool)} ·
          {$t("permissions.session")}: <span title={item.sessionId}>{owner?.title || owner?.profile || owner?.agentId || $t("conv.agent")}</span>
          {#if item.coordinatorSessionId} · {$t("lead.title")} {coordinator?.title ?? item.coordinatorSessionId.slice(0, 8)}{/if} ·
          {$t("permissions.waitingFor", { s: item.waitingSeconds })}
        </p>
        {#if !item.expired}
          {#if item.suggestedRule}
            <label class="rule">
              <input type="checkbox" bind:checked={persistRules[item.requestId]} disabled={busy} />
              {$t("permissions.persistRule")}
              <code>{ruleLabel(item.suggestedRule)}</code>
            </label>
          {/if}
          <div class="options" aria-busy={busy}>
            {#each item.options as option (option.optionId)}
              <button
                data-autofocus={index === 0 ? "true" : undefined}
                disabled={busy}
                onclick={() =>
                  void decide(
                    item.requestId,
                    option.optionId,
                    persistRules[item.requestId] ? item.suggestedRule : undefined,
                  )}
              >
                {inWords($t, optionWord(option), option.name)}
              </button>
            {/each}
          </div>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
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
    overflow: auto;
    height: 100%;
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
  .head {
    display: flex;
    justify-content: space-between;
    gap: var(--sp-3);
    align-items: baseline;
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
  .rule {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    color: var(--text-muted);
    font-size: 0.8125rem;
  }
  code {
    font-family: var(--font-mono);
  }
  .options {
    display: flex;
    gap: var(--sp-2);
    flex-wrap: wrap;
  }
  /* Hard rule: the tray never animates its layout — nothing moves under
     the cursor while a permission is being decided. */
  li,
  .options {
    transition: none !important;
  }
  .rule input {
    width: auto;
  }
</style>
