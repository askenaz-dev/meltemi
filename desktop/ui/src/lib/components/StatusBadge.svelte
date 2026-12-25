<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { writable } from "svelte/store";
  import { t } from "../i18n";
  import type { MessageKey } from "../messages";
  import type { ShownState } from "../conversations";

  let {
    state,
    /**
     * Compact form: the glyph alone, with the word carried as the accessible
     * name. For places where the word would be repeated once per row and eat
     * the width the row's own label needs — a tab strip of six sessions of the
     * same agent (piel-de-pestanas design D6). The rule is symbol plus label,
     * visible OR accessible; never colour alone, which the glyph already
     * prevents.
     */
    compact = false,
  }: { state: ShownState; compact?: boolean } = $props();

  // A conversation with no process is paused, never ended: `‖`, in the muted
  // tone, and a failed pause wears the failure's row (conversacion-que-continua
  // D3, P6). Both are said by the surface from `conversation/list`.
  const glyphs: Record<ShownState, string> = {
    starting: "◌",
    active: "▸",
    waiting_permission: "●",
    waiting_instruction: "❯",
    ended: "■",
    interrupted: "▲",
    paused: "‖",
    failed: "▲",
  };
  const tones: Record<ShownState, string> = {
    starting: "info",
    active: "ok",
    waiting_permission: "warn",
    // Alive and yours: not a warning (nothing is owed to the agent) and not
    // muted (the session has not ended). Its own tone, so a glance separates
    // "waiting on you to decide" from "waiting on you to type".
    waiting_instruction: "accent",
    ended: "muted",
    interrupted: "danger",
    paused: "muted",
    failed: "danger",
  };

  // C state change: the glyph fades in when the state CHANGES, not when the
  // badge mounts — a list that appears is not a list of changes
  // (senales-de-vida D1). A store rather than the `$state` rune, which a prop
  // named `state` would turn into a store read of its own.
  const changed = writable(false);
  let seen: ShownState | null = null;
  $effect(() => {
    if (seen !== null && seen !== state) changed.set(true);
    seen = state;
  });
</script>

<!-- Symbol + word, never color alone (design system). -->
{#if compact}
  <span
    class="badge tone-{tones[state]}"
    aria-label={$t(("state." + state) as MessageKey)}
    title={$t(("state." + state) as MessageKey)}
  >
    {#key state}<span class:changed={$changed} aria-hidden="true">{glyphs[state]}</span>{/key}
  </span>
{:else}
  <span class="badge tone-{tones[state]}">
    {#key state}<span class:changed={$changed} aria-hidden="true">{glyphs[state]}</span>{/key}
    {$t(("state." + state) as MessageKey)}
  </span>
{/if}

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    gap: var(--sp-1);
    white-space: nowrap;
  }
  .tone-ok {
    color: var(--ok);
  }
  .tone-warn {
    color: var(--warn);
  }
  .tone-danger {
    color: var(--danger);
  }
  .tone-info {
    color: var(--info);
  }
  .tone-muted {
    color: var(--text-muted);
  }
  .changed {
    animation: arrive var(--dur-2) var(--ease-out);
  }
  @media (prefers-reduced-motion: reduce) {
    .changed {
      animation: none;
    }
  }
</style>
