<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The "+" of a session: a control that opens a menu with what the panel can
  show, each entry with its name and its chord (paneles-a-un-gesto D2). The
  same control sits at the end of the session's header while the panel is
  closed and at the end of the panel's strip while it is open.

  The menu is walked with the arrows, an entry is taken with Enter, and Escape
  closes it and gives the focus back to the control. Nothing here animates.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { t } from "../i18n";
  import { chordWords, type PanelEntry, type PanelTab } from "../side-panel";
  import Icon from "./Icon.svelte";

  let {
    entries,
    onOpen,
    mac = false,
  }: {
    /** What this installation can show: what is not here is not drawn. */
    entries: PanelEntry[];
    onOpen: (tab: PanelTab) => void;
    /** Whether the chords are said with the command key. */
    mac?: boolean;
  } = $props();

  let open = $state(false);
  let host: HTMLDivElement | undefined = $state();
  let face: HTMLButtonElement | undefined = $state();

  const items = () => [...(host?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]') ?? [])];

  async function show(last = false) {
    open = true;
    await tick();
    const list = items();
    list[last ? list.length - 1 : 0]?.focus();
  }

  function close(restore: boolean) {
    open = false;
    if (restore) face?.focus();
  }

  function choose(entry: PanelEntry) {
    close(false);
    onOpen(entry.id as PanelTab);
  }

  function onFaceKeys(event: KeyboardEvent) {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    event.stopPropagation();
    void show(event.key === "ArrowUp");
  }

  function onMenuKeys(event: KeyboardEvent) {
    const list = items();
    const at = list.indexOf(document.activeElement as HTMLButtonElement);
    let next: number | null = null;
    if (event.key === "ArrowDown") next = (at + 1) % list.length;
    else if (event.key === "ArrowUp") next = (at - 1 + list.length) % list.length;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = list.length - 1;
    else if (event.key === "Escape") {
      // Closed here, and it ends here: Escape means something else to the shell.
      event.preventDefault();
      event.stopPropagation();
      close(true);
      return;
    } else if (event.key === "Tab") {
      close(false);
      return;
    } else {
      // Every other key stays in the menu: a letter typed over it is not one
      // of the shell's shortcuts.
      event.stopPropagation();
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    list[next]?.focus();
  }

  // A press outside closes it. Listened for only while it is open.
  $effect(() => {
    if (!open) return;
    const away = (event: MouseEvent) => {
      if (host && !host.contains(event.target as Node)) close(false);
    };
    window.addEventListener("mousedown", away);
    return () => window.removeEventListener("mousedown", away);
  });
</script>

<div class="panelMenu" bind:this={host}>
  <button
    class="ghost face"
    bind:this={face}
    aria-haspopup="menu"
    aria-expanded={open}
    aria-label={$t("panel.open")}
    title={$t("panel.open")}
    onclick={() => (open ? close(true) : void show())}
    onkeydown={onFaceKeys}
  >
    <Icon name="plus" size={14} />
  </button>
  {#if open}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="menu" role="menu" tabindex="-1" aria-label={$t("panel.open")} onkeydown={onMenuKeys}>
      {#each entries as entry (entry.id)}
        {#if entry.ruled}<hr />{/if}
        <button role="menuitem" data-entry={entry.id} onclick={() => choose(entry)}>
          <Icon name={entry.icon} size={14} />
          <span class="name">{$t(entry.label)}</span>
          {#if entry.chordLabel}<kbd>{chordWords($t(entry.chordLabel), mac)}</kbd>{/if}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .panelMenu {
    position: relative;
    flex: none;
  }
  .face {
    padding: var(--sp-1);
    color: var(--text-muted);
  }
  .face[aria-expanded="true"] {
    background: var(--surface-2);
    color: var(--text);
  }
  .menu {
    position: absolute;
    top: calc(100% + var(--sp-1));
    right: 0;
    z-index: 20;
    width: max-content;
    min-width: 240px;
    max-width: min(320px, 80vw);
    padding: var(--sp-1);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-panel);
    box-shadow: var(--shadow-overlay);
    /* Hard rule: a menu never animates its geometry. */
    transition: none !important;
  }
  .menu button {
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) auto;
    gap: var(--sp-2);
    align-items: center;
    width: 100%;
    min-height: var(--row-h);
    padding: var(--sp-1) var(--sp-2);
    background: transparent;
    border-color: transparent;
    text-align: left;
  }
  .menu button:hover,
  .menu button:focus-visible {
    background: var(--surface-2);
  }
  .menu button:focus-visible {
    outline-offset: -2px;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  kbd {
    font: inherit;
    font-size: var(--fs-caption);
    color: var(--text-muted);
    padding: 0 var(--sp-1);
    border: 1px solid var(--hair);
    border-radius: 3px;
    white-space: nowrap;
  }
  hr {
    border: 0;
    border-top: 1px solid var(--hair);
    margin: var(--sp-1);
  }
</style>
