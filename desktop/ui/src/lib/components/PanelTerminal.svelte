<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  A Terminal tab of a session's panel (terminal-en-el-panel D1, D5): the
  person's own shell, in the session's folder, drawn by the packaged emulator
  with the design system's colours. The shell runs in the desktop host and
  the daemon does not know it exists.

  The terminal itself lives in `live-terminals.ts`: this component lends it a
  place while the tab is on screen, fits it to the panel's width and says how
  it stands. Hiding the panel leaves the shell running; the tab's X ends it.
-->
<script lang="ts">
  import { onDestroy, onMount, untrack } from "svelte";
  import { t } from "../i18n";
  import { attach, detach, fitTerminal, keyOf, liveTerminal, retheme } from "../live-terminals";
  import { TERMINAL_LIMIT, folderName } from "../terminal";
  import type { TerminalTab } from "../side-panel";

  let {
    host,
    tab,
    folder,
    shown,
  }: {
    /** The conversation the tab belongs to. */
    host: string;
    tab: TerminalTab;
    /** The session's tree: its worktree, or the project's root. */
    folder: string;
    /** Whether the tab is the one in front, with the panel showing. */
    shown: boolean;
  } = $props();

  // The terminal of this conversation's tab, made the first time it is shown
  // and found again every time after. Its key and folder are fixed for the
  // life of the tab, so they are read once.
  const live = untrack(() => liveTerminal(keyOf(host, tab), folder));
  const phase = live.state;
  let screen: HTMLDivElement | undefined = $state();

  onMount(() => {
    if (!screen) return;
    attach(live, screen);
    // The emulator's own keyboard surface is what the panel focuses.
    live.term.textarea?.setAttribute("data-panel-focus", "");
    const watch = new ResizeObserver(() => fitTerminal(live));
    watch.observe(screen);
    return () => watch.disconnect();
  });

  // Fitted when it comes to the front: behind another tab it measures nothing.
  $effect(() => {
    if (shown) queueMicrotask(() => fitTerminal(live));
  });

  // The colours follow the theme: chosen in Settings, or the system's.
  onMount(() => {
    const scheme = window.matchMedia("(prefers-color-scheme: dark)");
    const again = () => retheme();
    scheme.addEventListener("change", again);
    const theme = new MutationObserver(again);
    theme.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
    return () => {
      scheme.removeEventListener("change", again);
      theme.disconnect();
    };
  });

  onDestroy(() => detach(live));

  /** What the head says of how it stands. */
  const standing = $derived.by(() => {
    const now = $phase;
    if (now.phase === "ended") {
      return now.code === null ? $t("terminal.ended") : $t("terminal.endedCode", { code: now.code });
    }
    return "";
  });

  const refusal = $derived.by(() => {
    const now = $phase;
    if (now.phase !== "refused") return "";
    const why = now.refusal;
    if (why.kind === "limit") return $t("terminal.refused.limit", { n: why.limit ?? TERMINAL_LIMIT });
    if (why.kind === "folder") return $t("terminal.refused.folder");
    if (why.kind === "shell") return $t("terminal.refused.shell");
    return $t("terminal.refused.other", { detail: why.detail });
  });
</script>

<div class="terminalTab" data-terminal={tab}>
  <div class="head">
    <strong class="folder" title={folder}>{folderName(folder)}</strong>
    {#if standing}<span class="standing">{standing}</span>{/if}
  </div>
  {#if refusal}
    <p class="refused" role="alert">{refusal}</p>
  {/if}
  <div class="screen" role="group" bind:this={screen} aria-label={$t("terminal.label")}></div>
</div>

<style>
  .terminalTab {
    flex: 1 1 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .head {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    min-height: var(--row-h);
    padding: var(--sp-1) var(--sp-3);
    border-bottom: 1px solid var(--hair);
    font-size: var(--fs-dense);
    color: var(--text-muted);
  }
  .folder {
    color: var(--text);
    font-weight: 500;
    font-family: var(--font-mono);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .standing {
    color: var(--text-faint);
    white-space: nowrap;
  }
  .refused {
    flex: none;
    margin: 0;
    padding: var(--sp-2) var(--sp-3);
    background: var(--tint-warn);
    color: var(--text);
    border-bottom: 1px solid var(--hair);
    font-size: var(--fs-dense);
  }
  /* The emulator's place. Its padding is the panel's own, in the terminal's
     background, so the text never touches the edge. */
  .screen {
    flex: 1 1 0;
    min-height: 0;
    padding: var(--sp-1) 0 0 var(--sp-2);
    background: var(--bg);
    overflow: hidden;
  }
  /* The focus ring is drawn around the whole terminal, where the eye is, and
     not on the emulator's hidden keyboard surface. */
  .screen:focus-within {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
  .screen :global(.terminalScreen) {
    width: 100%;
    height: 100%;
  }
  .screen :global(.xterm textarea:focus-visible) {
    outline: none;
  }
</style>
