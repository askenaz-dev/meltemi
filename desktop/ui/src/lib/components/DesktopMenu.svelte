<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { inTerminal } from "../terminal";
  import { tick } from "svelte";
  import { t } from "../i18n";
  import type { MessageKey } from "../messages";
  import type { IconName } from "../icons";
  import { chordWords, offeredEntries } from "../side-panel";
  import Icon from "./Icon.svelte";

  let { command, editor, dirty, blocked, panel = false }: {
    command: (action: string, origin: HTMLElement | null) => void;
    editor: boolean;
    dirty: boolean;
    blocked: boolean;
    /** Whether a conversation is in front: only then is there a panel to open. */
    panel?: boolean;
  } = $props();

  const mac = /Mac|iPhone|iPad/.test(navigator.platform);
  /** What the side panel can show, as entries of this menu: the same list its
      own "+" offers, with the same chords (paneles-a-un-gesto D2). */
  const panelItems = $derived<Item[]>([
    ["panel:toggle", "panel.toggle", chordWords($t("panel.chord.toggle"), mac)],
    ...offeredEntries().map((entry): Item => [
      "panel:" + entry.id,
      entry.label,
      entry.chordLabel ? chordWords($t(entry.chordLabel), mac) : "",
      entry.icon,
    ]),
  ]);

  type Item = [string, MessageKey, string?, IconName?];
  const groups = $derived<{title: MessageKey; items: Item[]}[]>([
    {title:"desk.file", items:[
      ["new","desk.new","Ctrl+N","plus"], ["folder","projects.open","","project"],
      ["open","desk.open","Ctrl+P","editor"], ["save","desk.save","Ctrl+S","save"],
      ["saveAll","desk.saveAll"], ["settings","nav.settings","","settings"]
    ]},
    {title:"desk.edit", items:[
      ["undo","desk.undo","Ctrl+Z","undo"], ["redo","desk.redo","Ctrl+Y","redo"],
      ["cut","desk.cut","Ctrl+X"], ["copy","desk.copy","Ctrl+C","copy"],
      ["paste","desk.paste","Ctrl+V"], ["selectAll","desk.selectAll","Ctrl+A"]
    ]},
    {title:"desk.view", items:[
      ["palette","palette.open","Ctrl+K","search"], ["sessions","nav.sessions","1"],
      ["project","nav.project","2"], ["permissions","nav.permissions","3"],
      ["fleet","nav.fleet","4"], ["analytics","nav.analytics","5"], ["editor","nav.editor"],
      ...panelItems
    ]},
    {title:"desk.session", items:[
      ["new","desk.new","Ctrl+N","plus"], ["propose","desk.propose"], ["explore","desk.explore"]
    ]},
    {title:"desk.help", items:[
      ["guide","desk.keys","?"], ["updates","settings.updates","","refresh"], ["about","settings.tabs.about"]
    ]}
  ]);
  const tools = $derived([groups[0].items[0],groups[0].items[1],groups[0].items[3],...groups[1].items.slice(0,2)]);
  let bar: HTMLElement;
  let opened = $state(-1);
  let origin = $state<HTMLElement|null>(null);

  function remember(e: FocusEvent) {
    if (e.target instanceof HTMLElement && !bar?.contains(e.target)) origin = e.target;
  }
  function disabled(id: string) {
    if (id.startsWith("panel:")) return !panel;
    if (id === "save") return !editor;
    if (id === "saveAll") return !dirty;
    if (["undo","redo","cut","paste","selectAll"].includes(id)) {
      if (!origin?.isConnected || !origin.getClientRects().length) return !editor;
      if (origin.matches(":disabled, [readonly]")) return id !== "selectAll";
      return !origin.matches("textarea, input:not([type=checkbox]):not([type=radio]), [contenteditable=true]");
    }
    return false;
  }
  function run(id: string) {
    opened = -1;
    const target = origin?.isConnected && origin.getClientRects().length ? origin : null;
    target?.focus({preventScroll:true});
    command(id, target);
  }
  async function reveal(index: number, last = false) {
    opened = index;
    await tick();
    const items = bar.querySelectorAll<HTMLButtonElement>(".popup button:enabled");
    items[last ? items.length - 1 : 0]?.focus();
  }
  function keys(event: KeyboardEvent) {
    if (blocked || document.querySelector('dialog[open], [aria-modal="true"]')) return;
    // In the person's terminal Ctrl+P, Ctrl+N, Ctrl+K and F10 are the shell's
    // and its programs' (terminal-en-el-panel D5).
    if (opened < 0 && inTerminal(event.target)) return;
    if ((event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey) {
      const shortcut = ({p:"open", k:"palette", n:"new"} as Record<string,string>)[event.key.toLowerCase()];
      if (shortcut && !event.repeat) {
        event.preventDefault();
        event.stopPropagation();
        run(shortcut);
        return;
      }
    }
    if (event.key === "F10" && !event.shiftKey) {
      event.preventDefault();
      void reveal(0);
      return;
    }
    if (opened < 0) return;
    const k = event.key;
    event.stopPropagation();
    if (k === "Tab") { opened = -1; return; }
    if (k === "Escape") {
      event.preventDefault();
      opened = -1;
      origin?.focus();
    } else if (k === "ArrowRight" || k === "ArrowLeft") {
      event.preventDefault();
      void reveal((opened + (k === "ArrowRight" ? 1 : -1) + groups.length) % groups.length);
    } else if (["ArrowDown","ArrowUp","Home","End"].includes(k)) {
      event.preventDefault();
      const list = [...bar.querySelectorAll<HTMLButtonElement>(".popup button:enabled")];
      const current = list.findIndex(item => item === document.activeElement);
      const index = k === "Home" ? 0 : k === "End" ? list.length - 1 :
        (current + (k === "ArrowUp" ? -1 : 1) + list.length) % list.length;
      list[index]?.focus();
    }
  }
  $effect(() => {
    window.addEventListener("keydown",keys,true);
    return () => window.removeEventListener("keydown",keys,true);
  });
</script>

<svelte:window onfocusin={remember} onblur={() => opened = -1}
  onpointerdown={e => { if (!bar.contains(e.target as Node)) opened = -1; }}/>
<nav bind:this={bar} aria-label={$t("desk.bar")} class="desktopMenu">
  {#each groups as group, index}
    <div class="group">
      <button class="ghost trigger" aria-haspopup="menu" aria-expanded={opened === index}
        onpointerenter={() => { if (opened !== -1 && opened !== index) void reveal(index); }}
        onkeydown={e => { if (e.key === "ArrowDown") {e.preventDefault();void reveal(index);} }}
        onclick={() => { if (opened === index) opened = -1; else void reveal(index); }}>
        {$t(group.title)}
      </button>
      {#if opened === index}
        <div class="popup" role="menu" aria-label={$t(group.title)} tabindex="-1">
          {#each group.items as [action,label,chord,icon]}
            <button class="ghost" role="menuitem" disabled={disabled(action)} onclick={() => run(action)}>
              <span>{#if icon}<Icon name={icon} size={15}/>{/if}</span>
              {$t(label)}
              {#if chord}<kbd>{chord}</kbd>{/if}
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {/each}
  <span class="divider"></span>
  {#each tools as [action,label,chord,icon]}
    {#if icon}
      <button class="ghost tool" aria-label={$t(label)} title={$t(label) + (chord ? " · " + chord : "")}
        disabled={disabled(action)} onclick={() => run(action)}><Icon name={icon} size={16}/></button>
    {/if}
  {/each}
</nav>

<style>
  nav {display:flex;align-items:center;height:34px;padding:0 8px;background:var(--panel);border-bottom:1px solid var(--hair);gap:1px;}
  .group {position:relative;}
  nav button {font-size:var(--fs-dense);min-height:26px;padding:2px 9px;border:0;color:var(--text-muted);}
  nav button:hover,button[aria-expanded=true],.popup button:focus-visible {background:var(--surface-2);color:var(--text);}
  .popup {position:absolute;top:calc(100% + 3px);left:0;z-index:60;background:var(--surface);padding:4px;border:1px solid var(--border);border-radius:var(--radius-control);box-shadow:var(--shadow-overlay);min-width:236px;}
  .popup button {width:100%;display:grid;grid-template-columns:18px 1fr auto;gap:9px;text-align:left;white-space:nowrap;min-height:31px;color:var(--text);}
  kbd {color:var(--text-muted);font:inherit;font-size:var(--fs-caption);}
  .divider {height:16px;width:1px;background:var(--border);margin:0 9px;}
  .tool {padding:4px 7px;}
</style>
