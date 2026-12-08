<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { t } from "../i18n";
  import { pending } from "../stores";
  import Icon from "./Icon.svelte";

  let {
    title,
    meta,
    onOpenPalette,
    onNewSession,
    composing = false,
    onOpenPermissions,
    urgent = false,
    trail = [],
    children,
  }: {
    title: string;
    meta?: string;
    /**
     * The drill-in trail. One entry is a plain title; more than one renders as a
     * breadcrumb, so the user can see where inside a view they are.
     */
    trail?: string[];
    onOpenPalette: () => void;
    onNewSession: () => void;
    composing?: boolean;
    onOpenPermissions: () => void;
    /**
     * True when a pending permission is the TOP signal — that is, when the
     * daemon is reachable. With the daemon down its banner outranks the tray,
     * so the tray must not also shout (shell design D4).
     */
    urgent?: boolean;
    children?: Snippet;
  } = $props();
</script>

<header>
  {#if trail.length > 1}
    <nav class="crumbs" aria-label={$t("nav.breadcrumb")}>
      {#each trail as step, index (index)}
        {#if index > 0}<span class="sep" aria-hidden="true">/</span>{/if}
        <span class="crumb" aria-current={index === trail.length - 1 ? "page" : undefined}>
          {step}
        </span>
      {/each}
    </nav>
  {:else}
    <h1>{title}</h1>
  {/if}
  {#if meta}
    <span class="meta">{meta}</span>
  {/if}

  <div class="right">
    {#if children}{@render children()}{/if}

    <button class="search ghost" aria-label={$t("palette.open")} onclick={onOpenPalette}>
      <Icon name="search" size={14} />
      <span>{$t("palette.open")}</span>
      <kbd>Ctrl K</kbd>
    </button>

    <!-- The always-visible permission signal: symbol + counter + word. It
         announces itself only while it is the top signal. -->
    <button
      class="tray ghost"
      class:waiting={$pending.length > 0}
      aria-live={urgent ? "polite" : "off"}
      onclick={onOpenPermissions}
    >
      {#if $pending.length > 0}
        <span aria-hidden="true">●</span>
        <span class="pill warn counter">{$pending.length}</span>
        <span>{$t("permissions.waitingWord")}</span>
      {:else}
        <Icon name="permissions" size={16} />
        <span>{$t("nav.permissions")}</span>
      {/if}
    </button>

    {#if !composing}
    <button class="primary" onclick={onNewSession}>
      <Icon name="plus" size={14} />
      {$t("session.new")}
    </button>
    {/if}
  </div>
</header>

<style>
  @media (max-width: 1080px) {
    .crumbs > :not(:last-child), .right .search span, .right .search kbd { display: none; }
  }
  .crumbs {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    flex: 1 1 0;
    font-size: var(--fs-section);
  }
  .crumbs .crumb {
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .crumbs .crumb[aria-current="page"] {
    color: var(--text);
    font-weight: 500;
  }
  .crumbs .sep {
    color: var(--text-faint);
  }
  header {
    display: flex;
    align-items: center;
    gap: var(--sp-3);
    padding: var(--sp-2) var(--sp-4);
    border-bottom: 1px solid var(--hair);
    flex-wrap: wrap;
  }
  h1 {
    margin: 0;
    font-size: var(--fs-section);
    font-weight: 500;
  }
  .meta {
    font-size: var(--fs-dense);
    color: var(--text-muted);
  }
  .right {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: var(--sp-2);
  }
  .search,
  .tray,
  .primary {
    font-size: var(--fs-dense);
  }
  .search {
    min-width: clamp(210px, 19vw, 320px);
    border-color: var(--hair);
    background: var(--surface);
    color: var(--text-muted);
  }
  .tray {
    border-color: transparent;
    color: var(--text-muted);
  }
  .tray.waiting {
    color: var(--warn);
    border-color: var(--warn);
    font-weight: 500;
  }
  kbd {
    margin-left: auto;
    font: inherit;
    font-size: var(--fs-caption);
    border: 1px solid var(--border);
    border-radius: 3px;
    padding: 0 4px;
    color: var(--text-faint);
  }
  header { min-height: 54px; padding-inline: var(--panel-pad); }
  h1 { font-weight: 600; letter-spacing: -.015em; }
  @media (max-width: 1080px) { .search { min-width: 0; } }
</style>
