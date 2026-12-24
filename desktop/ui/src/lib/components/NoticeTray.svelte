<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The tray of notices: what this run said, the most recent first, with a way to
  what each one names (avisos-que-se-van D4). It is not the permission tray:
  that one says what has to be decided now; this one, what happened.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { locale, t } from "../i18n";
  import type { MessageKey } from "../messages";
  import {
    NOTICE_ICON,
    clearSeen,
    closeTray,
    openTray,
    tray,
    trayFresh,
    trayOpen,
    unseenCount,
    type Notice,
    type NoticeTarget,
  } from "../notices";
  import { absoluteTime, relativeTime } from "../time";
  import Icon from "./Icon.svelte";

  let { onGo }: {
    /** Goes to what a notice names. */
    onGo: (target: NoticeTarget) => void;
  } = $props();

  let bell: HTMLButtonElement | undefined = $state();
  let panel: HTMLElement | undefined = $state();

  /** What "empty the seen ones" would take: seen before this opening, and gone from the corner. */
  const clearable = $derived($tray.some((n) => n.seen && !n.live && !$trayFresh.has(n.id)));

  // Opened from the bell, from the corner's counter, from the palette or by
  // its key: wherever from, the focus lands on the tray, which is a dialog.
  $effect(() => {
    if ($trayOpen) void tick().then(() => panel?.focus({ preventScroll: true }));
  });

  async function close(restoreFocus: boolean) {
    closeTray();
    if (!restoreFocus) return;
    await tick();
    bell?.focus({ preventScroll: true });
  }

  function go(notice: Notice) {
    const target = notice.target;
    void close(false);
    if (target) onGo(target);
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    // The tray owns its Escape: the shell must not also go back a view.
    event.preventDefault();
    event.stopPropagation();
    void close(true);
  }

  function onOutside(event: PointerEvent) {
    if (!$trayOpen) return;
    const target = event.target as Node;
    if (panel?.contains(target) || bell?.contains(target)) return;
    // The counter of the corner opens it; its own press must not close it again.
    if (target instanceof Element && target.closest(".notices")) return;
    void close(false);
  }

  const iso = (notice: Notice) => new Date(notice.at).toISOString();
</script>

<svelte:window onpointerdown={onOutside} />

<button
  class="bell"
  bind:this={bell}
  aria-haspopup="dialog"
  aria-expanded={$trayOpen}
  aria-label={$unseenCount > 0 ? $t("notices.bell", { n: $unseenCount }) : $t("notices.title")}
  onclick={() => ($trayOpen ? void close(false) : openTray())}
>
  <Icon name="bell" size={12} />
  <span>{$t("notices.title")}</span>
  {#if $unseenCount > 0}<span class="count">{$unseenCount}</span>{/if}
</button>

{#if $trayOpen}
  <div
    class="tray"
    role="dialog"
    aria-label={$t("notices.tray")}
    tabindex="-1"
    bind:this={panel}
    onkeydown={onKeydown}
  >
    <header>
      <strong>{$t("notices.title")}</strong>
      {#if $trayFresh.size > 0}
        <span class="faint">{$t("notices.unseen", { n: $trayFresh.size })}</span>
      {/if}
      <button class="link" disabled={!clearable} onclick={clearSeen}>{$t("notices.clearSeen")}</button>
    </header>
    {#if $tray.length === 0}
      <p class="none">{$t("notices.none")}</p>
    {:else}
      <ul>
        {#each $tray as notice (notice.id)}
          <li class="tone-{notice.tone}" class:fresh={$trayFresh.has(notice.id)}>
            <span class="glyph"><Icon name={NOTICE_ICON[notice.kind]} size={14} /></span>
            <span class="text">{notice.text}</span>
            {#if notice.target}
              <button class="link" onclick={() => go(notice)}>{$t("notices.go")}</button>
            {/if}
            <span class="meta">
              <span class="kind">{$t(("notices.kind." + notice.kind) as MessageKey)}</span>
              {#if notice.detail}<span>{notice.detail}</span>{/if}
              <time datetime={iso(notice)} title={absoluteTime(iso(notice), $locale)}>
                {relativeTime(iso(notice), $locale)}
              </time>
              {#if $trayFresh.has(notice.id)}<span class="new">{$t("notices.fresh")}</span>{/if}
            </span>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
{/if}

<style>
  /* A segment of the status bar: it reads as text and behaves as a control. */
  .bell {
    flex: none;
    border: 0;
    background: transparent;
    padding: 0;
    font: inherit;
    color: inherit;
    gap: var(--sp-1);
  }
  .bell:hover {
    color: var(--text);
  }
  .count {
    min-width: 16px;
    padding: 0 5px;
    border-radius: 8px;
    background: var(--tint-warn);
    color: var(--warn);
    font-weight: 600;
    text-align: center;
  }
  /* Over the bar's corner, and over the notices: opening it is a gesture. It
     scrolls only down, and its words wrap instead of widening it. */
  .tray {
    position: absolute;
    right: var(--sp-2);
    bottom: calc(100% + var(--sp-1));
    z-index: 26;
    width: min(340px, calc(100vw - 2 * var(--sp-4)));
    max-height: min(330px, 60vh);
    overflow-y: auto;
    overflow-x: hidden;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-panel);
    box-shadow: var(--shadow-overlay);
    color: var(--text);
    font-size: var(--fs-dense);
    white-space: normal;
  }
  header {
    display: flex;
    align-items: baseline;
    gap: var(--sp-2);
    padding: var(--sp-2) var(--sp-3);
    border-bottom: 1px solid var(--hair);
  }
  header .link {
    margin-left: auto;
    font-size: var(--fs-caption);
  }
  .faint {
    color: var(--text-faint);
    font-size: var(--fs-caption);
  }
  .none {
    margin: 0;
    padding: var(--sp-3);
    color: var(--text-muted);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: grid;
    grid-template-columns: 14px 1fr auto;
    gap: 2px var(--sp-2);
    align-items: start;
    padding: var(--sp-2) var(--sp-3);
    border-bottom: 1px solid var(--hair);
  }
  li:last-child {
    border-bottom: 0;
  }
  .glyph {
    margin-top: 2px;
    color: var(--text-faint);
  }
  .text {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  li.fresh .text {
    font-weight: 600;
  }
  li .link {
    font-size: var(--fs-caption);
  }
  .meta {
    grid-column: 2 / -1;
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--sp-2);
    color: var(--text-faint);
    font-size: var(--fs-caption);
    overflow-wrap: anywhere;
  }
  .kind,
  .new {
    color: var(--text-muted);
  }
  .tone-warn .glyph {
    color: var(--warn);
  }
  .tone-danger .glyph {
    color: var(--danger);
  }
  .tone-info .glyph {
    color: var(--info);
  }
  .tone-ok .glyph {
    color: var(--ok);
  }
  .tone-accent .glyph {
    color: var(--accent);
  }
</style>
