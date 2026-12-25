<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The side panel of a session (paneles-a-un-gesto D1): a strip of tabs, the
  menu that opens another one, and the tab in front. Beside the conversation
  its left edge moves its width, with the pointer and with the keyboard; where
  the two do not fit, it sits over the conversation and offers the way back.

  It never animates: opening it, closing it and moving its edge change the
  layout at once. What each tab shows is the session's business and comes in
  as a snippet; this component owns the frame.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { t } from "../i18n";
  import {
    PANEL_MIN_PX,
    clampPanelWidth,
    entryOf,
    maxPanelWidth,
    stepPanelWidth,
    stripTarget,
    tabLabel,
    type PanelEntry,
    type PanelTab,
  } from "../side-panel";
  import Icon from "./Icon.svelte";
  import PanelMenu from "./PanelMenu.svelte";

  let {
    host,
    tabs,
    front,
    over,
    width,
    area,
    entries,
    mac = false,
    onFront,
    onOpen,
    onCloseTab,
    onHide,
    onWidth,
    tab,
  }: {
    /** What tells the session's panels apart in the document: the session's id. */
    host: string;
    tabs: PanelTab[];
    front: PanelTab | null;
    /** Whether it sits over the conversation instead of beside it. */
    over: boolean;
    /** Its width beside the conversation, in px. */
    width: number;
    /** The session's area, which is what bounds that width. */
    area: number;
    entries: PanelEntry[];
    mac?: boolean;
    onFront: (tab: PanelTab) => void;
    onOpen: (tab: PanelTab) => void;
    onCloseTab: (tab: PanelTab) => void;
    onHide: () => void;
    /** A new width; `settled` when the gesture that moved it is over. */
    onWidth: (px: number, settled: boolean) => void;
    /** What a tab shows. */
    tab: Snippet<[PanelTab]>;
  } = $props();

  let strip: HTMLDivElement | undefined = $state();

  /** A tab's name, with the number of a terminal after the first. */
  function nameOf(id: PanelTab): string {
    const label = tabLabel(id);
    return label.n === undefined ? $t(label.key) : $t(label.key, { n: label.n });
  }
  /** Plain, not reactive: only the pointer handlers read it, mid-drag. */
  let edgeFrom: { x: number; width: number } | null = null;

  function startEdge(event: PointerEvent) {
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    edgeFrom = { x: event.clientX, width };
    event.preventDefault();
  }

  function onEdgeMove(event: PointerEvent) {
    if (!edgeFrom) return;
    // The edge is the panel's left side: towards the conversation is wider.
    onWidth(clampPanelWidth(edgeFrom.width - (event.clientX - edgeFrom.x), area), false);
  }

  function endEdge() {
    if (!edgeFrom) return;
    const moved = width !== edgeFrom.width;
    edgeFrom = null;
    // A press that moved nothing chose nothing.
    if (moved) onWidth(width, true);
  }

  function onEdgeKeys(event: KeyboardEvent) {
    const next = stepPanelWidth(width, event.key, area);
    if (next === null) return;
    event.preventDefault();
    event.stopPropagation();
    onWidth(next, true);
  }

  /** Selection and focus move together along the strip. */
  function onTabKeys(event: KeyboardEvent, from: PanelTab) {
    if (event.key === "Delete") {
      event.preventDefault();
      event.stopPropagation();
      onCloseTab(from);
      return;
    }
    const to = stripTarget(tabs, from, event.key);
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    event.stopPropagation();
    onFront(to);
    queueMicrotask(() => strip?.querySelector<HTMLButtonElement>(`[data-tab="${to}"]`)?.focus());
  }
</script>

<aside
  class="sidePanel"
  class:over
  data-side-panel={host}
  aria-label={$t("panel.label")}
  style:width={over ? null : width + "px"}
>
  {#if !over}
    <!-- The panel's own edge, which is what moves it: the ARIA window-splitter,
         like the sidebar's. -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      class="edge"
      role="separator"
      tabindex="0"
      aria-orientation="vertical"
      aria-label={$t("panel.width.label")}
      aria-valuenow={Math.round(width)}
      aria-valuemin={PANEL_MIN_PX}
      aria-valuemax={maxPanelWidth(area)}
      title={$t("panel.width.hint")}
      onpointerdown={startEdge}
      onpointermove={onEdgeMove}
      onpointerup={endEdge}
      onpointercancel={endEdge}
      onkeydown={onEdgeKeys}
    ></div>
  {/if}
  <div class="strip">
    {#if over}
      <button class="ghost back" onclick={onHide}>
        <Icon name="chevronLeft" size={14} />
        {$t("panel.back")}
      </button>
    {/if}
    <div class="tabs" role="tablist" aria-label={$t("panel.tabs")} bind:this={strip}>
      {#each tabs as id (id)}
        {@const entry = entryOf(id)}
        {@const name = nameOf(id)}
        <span class="tab" class:active={id === front}>
          <button
            role="tab"
            id="ptab-{host}-{id}"
            data-tab={id}
            aria-controls="ppanel-{host}-{id}"
            aria-selected={id === front}
            tabindex={id === front ? 0 : -1}
            title={name}
            onclick={() => onFront(id)}
            onkeydown={(event) => onTabKeys(event, id)}
          >
            <Icon name={entry.icon} size={14} />
            <span class="text">{name}</span>
          </button>
          <button
            class="x ghost"
            aria-label={$t("panel.closeTab", { name })}
            title={$t("panel.closeTab", { name })}
            onclick={() => onCloseTab(id)}
          >
            <Icon name="close" size={11} />
          </button>
        </span>
      {/each}
    </div>
    <PanelMenu {entries} {mac} {onOpen} />
    {#if !over}
      <button class="ghost hide" aria-label={$t("panel.hide")} title={$t("panel.hide")} onclick={onHide}>
        <Icon name="close" size={14} />
      </button>
    {/if}
  </div>
  {#each tabs as id (id)}
    <!-- Hidden rather than unmounted, like the session's own tabs: what a tab
         was showing is still there when it comes back to the front. -->
    <div
      class="body"
      role="tabpanel"
      id="ppanel-{host}-{id}"
      aria-labelledby="ptab-{host}-{id}"
      tabindex="-1"
      hidden={id !== front}
    >
      {@render tab(id)}
    </div>
  {/each}
</aside>

<style>
  .sidePanel {
    position: relative;
    flex: none;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--bg);
    border-left: 1px solid var(--hair);
    /* Hard rule: opening, closing and resizing the panel never animate. */
    transition: none !important;
  }
  /* Over the conversation: the whole of its room, and nothing of the composer's. */
  .sidePanel.over {
    position: absolute;
    inset: 0;
    z-index: 2;
    border-left: 0;
  }
  /* A 9px grab area straddling the panel's border, like the sidebar's. */
  .edge {
    position: absolute;
    z-index: 3;
    inset-block: 0;
    left: -5px;
    width: 9px;
    cursor: col-resize;
    touch-action: none;
  }
  .edge::after {
    content: "";
    position: absolute;
    inset-block: 0;
    left: 4px;
    width: 2px;
  }
  .edge:hover::after,
  .edge:focus-visible::after {
    background: var(--accent);
  }
  .edge:focus-visible {
    outline-offset: -3px;
    border-radius: 2px;
  }
  .strip {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    min-height: calc(var(--row-h) + var(--sp-1));
    padding: 0 var(--sp-1);
    background: var(--panel);
    border-bottom: 1px solid var(--hair);
  }
  .back {
    flex: none;
    font-size: var(--fs-caption);
    color: var(--accent);
    white-space: nowrap;
  }
  /* One row that never scrolls: a tab gives up its words before its icon, and
     there are few enough of them for the icons to fit the narrowest panel. */
  .tabs {
    display: flex;
    align-items: center;
    gap: 2px;
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
  }
  .tab {
    display: inline-flex;
    align-items: center;
    flex: 0 1 auto;
    min-width: 0;
    border-radius: var(--radius-control);
  }
  /* The tab in front is said by its surface and by a rule under it, never by
     colour alone: it is also the one `aria-selected`. */
  .tab.active {
    background: var(--bg);
    box-shadow: inset 0 -2px 0 var(--focus);
  }
  .tab [role="tab"] {
    flex: 0 1 auto;
    min-width: 0;
    gap: var(--sp-1);
    padding: var(--sp-1) var(--sp-1) var(--sp-1) var(--sp-2);
    background: transparent;
    border-color: transparent;
    color: var(--text-muted);
    font-size: var(--fs-dense);
    white-space: nowrap;
  }
  .tab.active [role="tab"] {
    color: var(--text);
  }
  .tab [role="tab"]:focus-visible {
    outline-offset: -2px;
  }
  .text {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .x {
    flex: none;
    padding: 2px;
    color: var(--text-faint);
  }
  .hide {
    flex: none;
    padding: var(--sp-1);
    color: var(--text-muted);
  }
  .body {
    flex: 1 1 0;
    min-height: 0;
    overflow: auto;
    display: flex;
    flex-direction: column;
  }
  .body[hidden] {
    display: none;
  }
  .body:focus-visible {
    outline-offset: -2px;
  }
</style>
