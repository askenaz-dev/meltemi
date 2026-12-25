<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The notices float in a corner, outside the flow of the view: one arriving or
  leaving moves nothing else, and the region never sits over where one writes or
  decides (avisos-que-se-van D1, D3). It never takes the focus. Their clocks
  live in the module, not here.
-->
<script lang="ts">
  import { untrack, type Snippet } from "svelte";
  import { locale, t } from "../i18n";
  import type { MessageKey } from "../messages";
  import { placeRegion, sharesColumn, type Band, type NoticeCorner } from "../notice-place";
  import {
    NOTICE_ICON,
    VISIBLE_NOTICES,
    dismissNotice,
    holdNotices,
    notices,
    openTray,
    releaseNotices,
    type Notice,
    type NoticeKind,
    type NoticeTarget,
  } from "../notices";
  import { relativeTime } from "../time";
  import Icon from "./Icon.svelte";

  let {
    corner = "bottom",
    frame,
    avoid = ".composer, .ask",
    touch = false,
    hasTray = true,
    onGo,
    update,
  }: {
    /** The corner the person chose. */
    corner?: NoticeCorner;
    /** What lies between the surface's bars: the room the region may take. */
    frame: () => Band;
    /** What the region never covers: where one writes and where one decides. */
    avoid?: string;
    /** A phone: the region spans the width and its controls are touch targets. */
    touch?: boolean;
    /** Whether the surface has a tray the counter can open. */
    hasTray?: boolean;
    /** Goes to what a notice names. The notice leads there; it never decides. */
    onGo: (target: NoticeTarget) => void;
    /** How the notice of a new version is drawn, on the surface that has one. */
    update?: Snippet;
  } = $props();

  /** What the control of a notice that names something says. */
  const GO: Record<NoticeKind, MessageKey> = {
    waiting: "notices.go.answer",
    turn: "notices.go.open",
    failed: "notices.go.see",
    expired: "notices.go.see",
    update: "notices.go.see",
    info: "notices.go.see",
    warn: "notices.go.see",
    danger: "notices.go.see",
  };
  /** What interrupts a screen reader: a failure and something that was lost. */
  const ALERT: ReadonlySet<NoticeKind> = new Set(["failed", "expired", "danger"]);
  const GAP = 8;

  const ordered = $derived([...$notices].reverse());
  const shown = $derived(ordered.slice(0, VISIBLE_NOTICES));
  const hidden = $derived(ordered.length - shown.length);
  const any = $derived($notices.length > 0);

  let region: HTMLElement | undefined = $state();
  let bandTop = $state(0);
  let bandBottom = $state(0);
  let viewport = $state(0);
  let room = $state(true);

  /** What the region must not cover, when it shares the region's column. */
  function obstacles(column: DOMRect): { nodes: Element[]; bands: Band[] } {
    const nodes: Element[] = [];
    const bands: Band[] = [];
    for (const node of document.querySelectorAll(avoid)) {
      if (region?.contains(node)) continue;
      const box = node.getBoundingClientRect();
      // Mounted and hidden: a tab that is not in front.
      if (box.width === 0 || box.height === 0) continue;
      nodes.push(node);
      if (sharesColumn(column, box)) bands.push({ top: box.top, bottom: box.bottom });
    }
    return { nodes, bands };
  }

  /** Measures and obeys; the rule itself is `placeRegion`. */
  function measure(): Element[] {
    if (!region) return [];
    const found = obstacles(region.getBoundingClientRect());
    const band = placeRegion(corner, frame(), found.bands, GAP);
    viewport = window.innerHeight;
    room = band !== null;
    if (band) {
      bandTop = band.top;
      bandBottom = band.bottom;
    }
    return found.nodes;
  }

  // The hand on the region: the pointer or the focus, on any notice of it.
  let pointerIn = false;
  let focusIn = false;
  let holding = false;
  function hold() {
    const want = pointerIn || focusIn;
    if (want === holding) return;
    holding = want;
    if (want) holdNotices();
    else releaseNotices();
  }

  // Placed as soon as the list changes, before it is painted.
  $effect(() => {
    void shown;
    void corner;
    untrack(() => {
      measure();
      if (!region) return;
      // A notice that left took the pointer's or the focus's ground with it,
      // and no event says so.
      if (pointerIn && !region.matches(":hover")) pointerIn = false;
      if (focusIn && !region.contains(document.activeElement)) focusIn = false;
      hold();
    });
  });

  // And again whenever what it must not cover moves: the window resizes, the
  // composer grows because a permission is asked in it, another tab comes to
  // the front. Watched only while there is a notice to place.
  $effect(() => {
    if (!any) return;
    let queued = 0;
    const watched = new WeakSet<Element>();
    const sizes = new ResizeObserver(() => again());
    const again = () => {
      if (queued) return;
      queued = requestAnimationFrame(() => {
        queued = 0;
        for (const node of measure()) {
          if (watched.has(node)) continue;
          watched.add(node);
          sizes.observe(node);
        }
      });
    };
    const tree = new MutationObserver(again);
    tree.observe(document.body, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ["hidden"],
    });
    window.addEventListener("resize", again);
    document.addEventListener("scroll", again, true);
    again();
    return () => {
      if (queued) cancelAnimationFrame(queued);
      sizes.disconnect();
      tree.disconnect();
      window.removeEventListener("resize", again);
      document.removeEventListener("scroll", again, true);
    };
  });

  function go(notice: Notice) {
    const target = notice.target;
    dismissNotice(notice.id);
    if (target) onGo(target);
  }

  /** A press anywhere on the card leads to what it names; its controls answer for themselves. */
  function press(event: MouseEvent, notice: Notice) {
    if (!notice.target || (event.target as Element).closest("button")) return;
    go(notice);
  }
</script>

<!-- Always present, so a screen reader hears what arrives in it. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="notices"
  class:top={corner === "top"}
  class:touch
  class:noRoom={!room}
  bind:this={region}
  role="region"
  aria-label={$t("notices.title")}
  aria-live="polite"
  style:top={corner === "top" ? `${bandTop}px` : undefined}
  style:bottom={corner === "top" ? undefined : `${viewport - bandBottom}px`}
  style:max-height={`${Math.max(0, bandBottom - bandTop)}px`}
  onpointerenter={() => { pointerIn = true; hold(); }}
  onpointerleave={() => { pointerIn = false; hold(); }}
  onfocusin={() => { focusIn = true; hold(); }}
  onfocusout={() => { focusIn = false; hold(); }}
>
  {#each shown as notice (notice.id)}
    {#if notice.kind === "update" && update}
      <!-- The new version follows the same rule as the others: this corner and
           this life. Its three gestures are its own, so it has no other. -->
      <div class="notice own tone-{notice.tone}">{@render update()}</div>
    {:else}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div
      class="notice tone-{notice.tone}"
      class:leads={!!notice.target}
      role={ALERT.has(notice.kind) ? "alert" : undefined}
      onclick={(event) => press(event, notice)}
    >
      <span class="glyph"><Icon name={NOTICE_ICON[notice.kind]} size={16} /></span>
      <span class="text">{notice.text}</span>
      <button class="ghost close" aria-label={$t("notices.dismiss")} onclick={() => dismissNotice(notice.id)}>
        <Icon name="close" size={12} />
      </button>
      <span class="meta">
        <span class="kind">{$t(("notices.kind." + notice.kind) as MessageKey)}</span>
        {#if notice.detail}<span>{notice.detail}</span>{/if}
        <time datetime={new Date(notice.at).toISOString()}>
          {relativeTime(new Date(notice.at).toISOString(), $locale)}
        </time>
      </span>
      {#if notice.target}
        <span class="acts">
          <button class="link" onclick={() => go(notice)}>
            {$t(notice.target.type === "rules" ? "rules.notice.review" : GO[notice.kind])}
          </button>
        </span>
      {/if}
    </div>
    {/if}
  {/each}
  {#if hidden > 0}
    {#if hasTray}
      <button class="more" onclick={openTray}>{$t("notices.more", { n: hidden })}</button>
    {:else}
      <span class="more">{$t("notices.more", { n: hidden })}</span>
    {/if}
  {/if}
</div>

<style>
  /* Over the view and under every menu and dialog the person opened on
     purpose. Nothing here animates: a notice arrives and leaves at once, and
     nothing moves under the cursor while a permission is being decided. */
  .notices {
    position: fixed;
    right: var(--sp-4);
    z-index: 15;
    width: min(360px, calc(100vw - 2 * var(--sp-4)));
    display: flex;
    flex-direction: column;
    gap: var(--sp-2);
    overflow-x: hidden;
    overflow-y: auto;
  }
  /* No room that covers nothing: what arrives is read in the tray. */
  .notices.noRoom {
    visibility: hidden;
  }
  @media (max-width: 600px) {
    .notices {
      left: var(--sp-4);
      width: auto;
    }
  }
  .notices.touch {
    left: var(--sp-3);
    right: var(--sp-3);
    width: auto;
  }
  .notice {
    flex: none;
    display: grid;
    grid-template-columns: 16px 1fr auto;
    gap: 2px var(--sp-2);
    align-items: start;
    padding: var(--sp-2) var(--sp-2) var(--sp-2) var(--sp-3);
    font-size: var(--fs-dense);
    background: var(--surface);
    border: 1px solid var(--border);
    /* The tone is a leading edge, not a wash: the text keeps the surface's own
       contrast, and the icon and the word say what the colour says. */
    border-left: 3px solid var(--text-faint);
    border-radius: var(--radius-panel);
    box-shadow: var(--shadow-overlay);
  }
  .notice.leads {
    cursor: pointer;
  }
  /* A notice that draws itself: the card is its frame and nothing else. */
  .notice.own {
    display: block;
    padding: var(--sp-3) var(--sp-4);
  }
  .glyph {
    margin-top: 1px;
    color: var(--text-faint);
  }
  .text {
    font-weight: 500;
    overflow-wrap: anywhere;
  }
  .close {
    padding: 2px;
    color: var(--text-faint);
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
  .kind {
    color: var(--text-muted);
  }
  .acts {
    grid-column: 2 / -1;
    display: flex;
    gap: var(--sp-3);
    margin-top: 2px;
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
  .tone-accent {
    border-left-color: var(--accent);
  }
  .tone-accent .glyph {
    color: var(--accent);
  }
  .more {
    flex: none;
    align-self: flex-end;
    padding: 1px var(--sp-2);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  /* A phone: every control is a touch target, and the words sit level with
     the control beside them. */
  .touch .notice {
    align-items: center;
  }
  .touch .close,
  .touch .acts button,
  .touch button.more {
    min-width: var(--touch-min);
    min-height: var(--touch-min);
    justify-content: center;
  }
</style>
