<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The notice popup: a small window in a corner of the screen, for when Meltemi
  is not in front (avisos-que-se-van design D6). It draws the sheet it is
  handed and reports what a person does on it. It holds no words of its own,
  no clock and no way to decide a permission: following a notice brings the
  app to the front, where what is approved can be seen.
-->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount, tick } from "svelte";
  import Icon from "./lib/components/Icon.svelte";
  import { NOTICE_ICON } from "./lib/notices";
  import type { PopupSheet } from "./lib/popup-sheet";

  let sheet: PopupSheet | null = $state(null);
  let frame: HTMLElement | undefined = $state();

  async function show(next: PopupSheet | null) {
    if (!next) return;
    sheet = next;
    const root = document.documentElement;
    if (next.theme === "system") root.removeAttribute("data-theme");
    else root.setAttribute("data-theme", next.theme);
    root.lang = next.lang;
    await tick();
    // The window takes the height of what it shows, and only then is shown.
    void invoke("notice_popup_fit", { height: frame?.offsetHeight ?? 0 }).catch(() => {});
  }

  onMount(() => {
    const stop = listen<PopupSheet>("popup:sheet", (event) => void show(event.payload));
    // A page that has just loaded asks for what it missed while loading.
    void invoke<PopupSheet | null>("notice_popup_sheet").then(show).catch(() => {});
    return () => void stop.then((unlisten) => unlisten());
  });

  const hold = (held: boolean) => void invoke("notice_popup_hold", { held }).catch(() => {});
  const follow = (id: number) => void invoke("notice_popup_activate", { id }).catch(() => {});
  const close = (id: number) => void invoke("notice_popup_dismiss", { id }).catch(() => {});

  /** A press anywhere on a card follows it; its controls answer for themselves. */
  function press(event: MouseEvent, id: number) {
    if ((event.target as Element).closest("button")) return;
    follow(id);
  }
</script>

{#if sheet}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    class="popup"
    bind:this={frame}
    role="region"
    aria-label={sheet.label}
    aria-live="polite"
    onpointerenter={() => hold(true)}
    onpointerleave={() => hold(false)}
  >
    {#each sheet.cards as card (card.id)}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="notice tone-{card.tone}" onclick={(event) => press(event, card.id)}>
        <span class="glyph"><Icon name={NOTICE_ICON[card.kind]} size={16} /></span>
        <span class="text"><span class="app">{sheet.app}</span> · {card.title}</span>
        <button class="ghost close" aria-label={sheet.close} onclick={() => close(card.id)}>
          <Icon name="close" size={12} />
        </button>
        {#if card.body}<span class="meta">{card.body}</span>{/if}
        {#if card.go}
          <span class="acts">
            <button class="link" onclick={() => follow(card.id)}>{card.go}</button>
          </span>
        {/if}
      </div>
    {/each}
    {#if sheet.more}<span class="more">{sheet.more}</span>{/if}
  </div>
{/if}

<style>
  /* The whole window is the notice: one surface, a hairline between cards.
     Nothing animates, here as in the app. */
  :global(body) {
    overflow: hidden;
    background: var(--surface);
  }
  .popup {
    display: flex;
    flex-direction: column;
    background: var(--surface);
    border: 1px solid var(--border);
  }
  .notice {
    display: grid;
    grid-template-columns: 16px 1fr auto;
    gap: 2px var(--sp-2);
    align-items: start;
    padding: var(--sp-3) var(--sp-2) var(--sp-3) var(--sp-3);
    font-size: var(--fs-dense);
    border-left: 3px solid var(--text-faint);
    cursor: pointer;
  }
  .notice + .notice {
    border-top: 1px solid var(--hair);
  }
  .glyph {
    margin-top: 1px;
    color: var(--text-faint);
  }
  .text {
    font-weight: 500;
    overflow-wrap: anywhere;
  }
  .app {
    color: var(--text-muted);
    font-weight: 400;
  }
  .close {
    padding: 2px;
    color: var(--text-faint);
  }
  .meta {
    grid-column: 2 / -1;
    color: var(--text-faint);
    font-size: var(--fs-caption);
    overflow-wrap: anywhere;
  }
  .acts {
    grid-column: 2 / -1;
    display: flex;
    margin-top: 2px;
  }
  .more {
    padding: var(--sp-1) var(--sp-3);
    border-top: 1px solid var(--hair);
    color: var(--text-muted);
    font-size: var(--fs-caption);
    text-align: right;
  }
  .tone-warn {
    border-left-color: var(--warn);
  }
  .tone-warn .glyph {
    color: var(--warn);
  }
  .tone-danger {
    border-left-color: var(--danger);
  }
  .tone-danger .glyph {
    color: var(--danger);
  }
  .tone-info {
    border-left-color: var(--info);
  }
  .tone-info .glyph {
    color: var(--info);
  }
  .tone-ok {
    border-left-color: var(--ok);
  }
  .tone-ok .glyph {
    color: var(--ok);
  }
</style>
