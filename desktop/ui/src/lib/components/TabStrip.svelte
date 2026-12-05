<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  A tab strip that follows the WAI-ARIA tabs pattern: one tab in the tab order
  at a time, arrows to move between them, Home and End for the ends, Delete to
  close a closable one. Generic on purpose — it knows about items, not about
  sessions — so the surface has one correct implementation instead of one per
  view (sidebar-ajustable-y-pestanas design D5).
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import {
    GROUP_BAND_PX,
    MAX_TAB_PX,
    MIN_TAB_PX,
    SCROLL_STEP_PX,
    TAB_JOIN_PX,
    canScroll,
    overflows,
  } from "../tab-strip";
  import Icon from "./Icon.svelte";

  export interface TabItem {
    id: string;
    label: string;
    /** The full story the label had to shorten. */
    title?: string;
    /**
     * A word the tab shows as a glyph and must still say out loud — the
     * session's state. It joins the accessible name so compressing the mark
     * costs nothing to whoever cannot see it (design D6).
     */
    state?: string;
    closable: boolean;
    /** The group this tab belongs to, when it belongs to one. */
    group?: { id: string; name: string; color: string; collapsed: boolean; size: number };
  }

  let {
    items,
    activeId,
    label,
    closeLabel,
    scrollLeftLabel,
    scrollRightLabel,
    onSelect,
    onClose,
    onToggleGroup = () => {},
    collapsedLabel = (g) => `${g.name} (${g.size})`,
    mark,
    menu,
  }: {
    items: TabItem[];
    /**
     * The tab in front, or `null` when the strip's own content is not what is
     * on screen. A tablist may legitimately have nothing selected; what it may
     * NOT have is nothing focusable, which is what `focusIndex` answers.
     */
    activeId: string | null;
    label: string;
    closeLabel: string;
    scrollLeftLabel: string;
    scrollRightLabel: string;
    onSelect: (id: string) => void;
    onClose: (id: string) => void;
    /** Collapses or expands a group from its own label. */
    onToggleGroup?: (groupId: string, collapsed: boolean) => void;
    collapsedLabel?: (group: { name: string; size: number }) => string;
    /** Rendered inside each tab, before its label: a badge, a count, a glyph. */
    mark?: Snippet<[TabItem]>;
    /** Rendered inside the ACTIVE tab: the caller's own per-tab actions. */
    menu?: Snippet<[TabItem]>;
  } = $props();

  let strip: HTMLDivElement | null = $state(null);

  /**
   * Overflow is measured, never assumed: the controls exist only while there is
   * something to scroll. A control that is always there and sometimes inert
   * teaches people to ignore it.
   */
  let visibleWidth = $state(0);
  let contentWidth = $state(0);
  let offset = $state(0);
  const overflowing = $derived(overflows(visibleWidth, contentWidth));
  const reach = $derived(canScroll(offset, visibleWidth, contentWidth));

  function measure() {
    if (!strip) return;
    visibleWidth = strip.clientWidth;
    contentWidth = strip.scrollWidth;
    offset = strip.scrollLeft;
  }

  $effect(() => {
    if (!strip) return;
    // Reading the layout during render is how a read/write loop starts, so the
    // observer is what tells us the size changed.
    // Overflow controls change the observed width themselves. Defer that
    // feedback to the next frame rather than resizing during notification.
    let frame = 0;
    const observer = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(measure);
    });
    observer.observe(strip);
    measure();
    return () => {
      observer.disconnect();
      cancelAnimationFrame(frame);
    };
  });

  // The list of items changing is the other thing that changes the content
  // width, and a ResizeObserver on the strip does not see it.
  $effect(() => {
    void items.length;
    queueMicrotask(measure);
  });

  function scrollBy(direction: -1 | 1) {
    strip?.scrollBy({ left: direction * SCROLL_STEP_PX, behavior: "auto" });
    queueMicrotask(measure);
  }

  /**
   * The active tab is brought into view with `nearest`, deliberately: it moves
   * the minimum, so a tab already visible does not jump. Without this the ARIA
   * arrows move focus to a tab off screen and the user types into something
   * they cannot see — an accessibility failure, not a cosmetic one.
   */
  /**
   * Which tab the keyboard enters the strip on. The selected one, and the first
   * one when nothing is selected: ARIA asks for exactly one tab in the tab
   * order, never for one to be selected.
   */
  const focusIndex = $derived(
    Math.max(
      0,
      items.findIndex((item) => item.id === activeId),
    ),
  );

  $effect(() => {
    const id = activeId;
    if (!strip || id === null) return;
    queueMicrotask(() => {
      const el = strip?.querySelector<HTMLElement>(`[id="tab-${CSS.escape(id)}"]`);
      el?.scrollIntoView({ block: "nearest", inline: "nearest" });
      measure();
    });
  });

  /** Selection and DOM focus move together, or the arrows lie about where you are. */
  function focusTab(index: number) {
    const id = items[index]?.id;
    if (id === undefined) return;
    onSelect(id);
    queueMicrotask(() => {
      strip?.querySelectorAll<HTMLButtonElement>('[role="tab"]')[index]?.focus();
    });
  }

  function onKeys(event: KeyboardEvent) {
    if (items.length === 0) return;
    // Where the arrows move FROM: the selected tab, or the one the keyboard
    // entered on when the strip's content is not what is on screen.
    const current = focusIndex;
    let next: number | null = null;
    if (event.key === "ArrowRight") next = (current + 1) % items.length;
    else if (event.key === "ArrowLeft") next = (current - 1 + items.length) % items.length;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = items.length - 1;
    else if (event.key === "Delete") {
      if (!items[current].closable) return;
      event.preventDefault();
      event.stopPropagation();
      onClose(items[current].id);
      return;
    }
    if (next === null) return;
    event.preventDefault();
    event.stopPropagation();
    focusTab(next);
  }

  /**
   * What the tab says to someone who cannot see it: everything the visible
   * label carries, plus what the tab compressed into a glyph or a colour.
   * Returns undefined when there is nothing to add, so the tab keeps deriving
   * its name from its own content rather than repeating it.
   */
  function accessibleName(item: TabItem): string | undefined {
    const carried = [item.state, item.group?.name].filter(Boolean);
    return carried.length > 0 ? [item.label, ...carried].join(" — ") : undefined;
  }
</script>

<!-- The strip's numbers have one owner: the module declares them, the element
     publishes them, and the stylesheet consumes them. A literal copy in the CSS
     is a second owner nobody keeps in step (piel-de-pestanas design D8). -->
<div
  class="strip"
  style="--tab-min: {MIN_TAB_PX}px; --tab-max: {MAX_TAB_PX}px; --tab-join: {TAB_JOIN_PX}px; --group-band: {GROUP_BAND_PX}px"
>
  {#if overflowing}
    <button
      class="ghost nudge"
      aria-label={scrollLeftLabel}
      title={scrollLeftLabel}
      disabled={!reach.left}
      onclick={() => scrollBy(-1)}
    >
      <Icon name="chevronLeft" size={14} />
    </button>
  {/if}
  <div
    class="tabs"
    role="tablist"
    aria-label={label}
    aria-orientation="horizontal"
    bind:this={strip}
    onscroll={measure}
  >
    {#each items as item, index (item.id)}
      {@const active = item.id === activeId}
      {@const group = item.group}
      {@const opens = group !== undefined && items[index - 1]?.group?.id !== group.id}
      {#if opens && group}
        <!-- The group's own label: its colour identifies it at a glance, its
             name and count carry the same information as text. -->
        <button
          class="groupTag ghost tone-{group.color}"
          aria-expanded={!group.collapsed}
          aria-label={group.collapsed ? collapsedLabel({ name: group.name, size: group.size }) : group.name}
          title={group.collapsed ? collapsedLabel({ name: group.name, size: group.size }) : group.name}
          onclick={() => onToggleGroup(group.id, !group.collapsed)}
        >
          <span class="swatch" aria-hidden="true"></span>
          <span class="text">
            {group.collapsed ? collapsedLabel({ name: group.name, size: group.size }) : group.name}
          </span>
        </button>
      {/if}
      {#if !group?.collapsed}
      <span
        class="tab {group ? `tone-${group.color}` : ''}"
        class:active
        class:grouped={group !== undefined}
      >
        <button
          role="tab"
        id="tab-{item.id}"
        aria-controls="panel-{item.id}"
        aria-selected={active}
        tabindex={index === focusIndex ? 0 : -1}
        title={item.title ?? item.label}
        aria-label={accessibleName(item)}
        onclick={() => onSelect(item.id)}
        onkeydown={onKeys}
      >
        {#if mark}{@render mark(item)}{/if}
        <span class="text">{item.label}</span>
      </button>
        {#if menu && active}{@render menu(item)}{/if}
        {#if item.closable}
          <button class="x ghost" aria-label={closeLabel} onclick={() => onClose(item.id)}>
            <Icon name="close" size={11} />
          </button>
        {/if}
      </span>
      {/if}
    {/each}
  </div>
  {#if overflowing}
    <button
      class="ghost nudge"
      aria-label={scrollRightLabel}
      title={scrollRightLabel}
      disabled={!reach.right}
      onclick={() => scrollBy(1)}
    >
      <Icon name="chevronRight" size={14} />
    </button>
  {/if}
</div>

<style>
  .strip {
    display: flex;
    align-items: stretch;
    gap: var(--sp-1);
    min-width: 0;
  }
  /* One row, always. Tabs shrink to their minimum first; only then does the
     strip scroll, which is what the overflow controls are for. */
  .tabs {
    display: flex;
    flex-wrap: nowrap;
    align-items: flex-end;
    flex: 1 1 auto;
    min-width: 0;
    /* The strip is its own layer, darker than the panel: that contrast is what
       lets the active tab rise by joining the panel instead of by wearing an
       accent border (design D1). */
    background: var(--surface-2);
    overflow-x: auto;
    overflow-y: hidden;
    /* The strip scrolls by its controls and by the wheel; it never shows a bar
       of its own under a row 28px tall. */
    scrollbar-width: none;
  }
  .tabs::-webkit-scrollbar {
    display: none;
  }
  /* A browser's anatomy: the tabs do not draw a box each, they rest on the
     strip's own layer, and the active one takes the panel's surface and joins
     it. Without that layer the active tab has nothing to rise from
     (piel-de-pestanas design D1). */
  .tab {
    display: inline-flex;
    align-items: center;
    position: relative;
    flex: 0 1 auto;
    min-width: var(--tab-min);
    max-width: var(--tab-max);
    border: 1px solid transparent;
    /* Every tab reserves the group band, transparent when it belongs to none:
       joining a group must not shift a tab against its neighbours (design
       D7). */
    border-top-width: var(--group-band);
    /* Reserved, never `none`: colouring it must not change a tab's height. */
    border-bottom: 1px solid transparent;
    border-radius: var(--radius-control) var(--radius-control) 0 0;
    background: transparent;
  }
  /* The baseline the active tab breaks. Measured on the real binary, the two
     surface tokens sit at 1.14:1 in the dark theme — a difference the eye does
     not register — so the layer alone could not carry the anatomy. This is the
     lever design D1 named for exactly that outcome: a hairline, not a colour
     invented outside the palette. It also keeps a hovered tab, which takes the
     panel's fill, from reading as the active one. */
  .tab:not(.active) {
    border-bottom-color: var(--border);
  }
  /* Membership visible on the tab itself, not only on the label that opens the
     run. The colour identifies; the group's NAME still travels in the tab's
     accessible name, so it is never the only carrier. */
  .tab.grouped.tone-ok {
    border-top-color: var(--ok);
  }
  .tab.grouped.tone-warn {
    border-top-color: var(--warn);
  }
  .tab.grouped.tone-danger {
    border-top-color: var(--danger);
  }
  .tab.grouped.tone-info {
    border-top-color: var(--info);
  }
  .tab.active {
    background: var(--surface);
  }
  /* The pointer gets an answer here and not through the global button rule:
     that rule only moves a border colour, and the inner button declares
     `border: 0`, so hovering a tab changed nothing at all. The fill is the
     panel's surface — the palette has no step between it and the strip's — and
     the active tab stays distinguishable because its mark is the seam, not the
     fill (design D4, D2). */
  .tab:not(.active):hover {
    background: var(--surface);
  }
  /* The seam: two squares filled with the panel's colour and bitten by a
     quarter circle, so the active tab spills into the strip in a curve instead
     of ending in a corner. Composition only — no mask-composite, no @property
     (design D2). */
  .tab.active::before,
  .tab.active::after {
    content: "";
    position: absolute;
    bottom: 0;
    width: var(--tab-join);
    height: var(--tab-join);
    pointer-events: none;
  }
  .tab.active::before {
    left: calc(-1 * var(--tab-join));
    background: radial-gradient(
      circle at top left,
      transparent var(--tab-join),
      var(--surface) var(--tab-join)
    );
  }
  .tab.active::after {
    right: calc(-1 * var(--tab-join));
    background: radial-gradient(
      circle at top right,
      transparent var(--tab-join),
      var(--surface) var(--tab-join)
    );
  }
  /* With no box per tab, the silhouette comes from a hairline between
     neighbours — and it disappears next to the active tab and next to the one
     under the pointer, as a browser's does. It is a pseudo-element, not a
     border, so switching it off never moves a tab (design D3). */
  .tab:not(.active)::before {
    content: "";
    position: absolute;
    left: 0;
    top: 25%;
    bottom: 25%;
    width: 1px;
    background: var(--border);
    pointer-events: none;
  }
  /* Every one of these carries `:not(.active)`, and that is not decoration:
     the active tab spends the SAME pseudo-element on its left seam, these
     selectors have the same specificity, and they come later — so without the
     guard they win and the seam silently disappears whenever the active tab is
     first in the row or follows a group label. The smoke caught it; no source
     test could. */
  .tab:not(.active):first-child::before,
  .groupTag + .tab:not(.active)::before,
  .tab.active + .tab:not(.active)::before,
  .tab:not(.active):hover::before,
  .tab:hover + .tab:not(.active)::before {
    background: transparent;
  }
  /* When the system substitutes its own colours, surfaces and gradients go with
     it — including the seam. Selection cannot ride on a fill the system is
     free to replace, so it falls back to a border in a system colour. The
     focus ring and aria-selected are separate carriers and are untouched
     (design D2). */
  @media (forced-colors: active) {
    .tab.active {
      border-color: Highlight;
    }
  }
  .nudge {
    flex: none;
    padding: 0 var(--sp-1);
    align-self: center;
  }
  /* The group's label sits before its members. Colour identifies; the name and
     the count say the same thing in words, which is what a screen reader and
     anyone who does not separate these hues actually receives. */
  .groupTag {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex: 0 0 auto;
    max-width: 160px;
    align-self: flex-end;
    font-size: var(--fs-caption);
    border: 1px solid var(--border);
    border-bottom: none;
    border-radius: var(--radius-control) var(--radius-control) 0 0;
    background: var(--surface-2);
  }
  .swatch {
    width: 8px;
    height: 8px;
    border-radius: 2px;
    flex: none;
    background: var(--text-faint);
  }
  .groupTag.tone-ok .swatch {
    background: var(--ok);
  }
  .groupTag.tone-warn .swatch {
    background: var(--warn);
  }
  .groupTag.tone-danger .swatch {
    background: var(--danger);
  }
  .groupTag.tone-info .swatch {
    background: var(--info);
  }
  .tab.grouped {
    border-top-left-radius: 0;
  }
  .tab button {
    display: inline-flex;
    align-items: center;
    /* Deliberately tighter than the skin's --sp-2, as the editor's strip is. */
    gap: 4px;
    border: 0;
    background: transparent;
    font-size: var(--fs-dense);
  }
  /* Its label gives up the width, so a long title ends inside its own tab. */
  .tab [role="tab"] {
    min-width: 0;
  }
  .text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* N tabs showing N close buttons is N invitations to lose work. The control
     is revealed under the pointer, revealed when the tab holds focus — so the
     gesture is never pointer-only — and always present on the active tab. It
     is hidden by `visibility`, which keeps its space: revealing it must not
     narrow the label or shift the tabs beside it (design D5). `Delete` closes
     regardless, by the keyboard pattern this change does not touch. */
  .tab .x {
    visibility: hidden;
  }
  .tab:hover .x,
  .tab:focus-within .x,
  .tab.active .x {
    visibility: visible;
  }
</style>
