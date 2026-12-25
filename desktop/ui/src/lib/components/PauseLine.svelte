<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  Where a conversation paused, and how it went on (conversacion-que-continua
  D2, Pantallas): since when, why, how it continued and with what model and
  effort. Drawn by the surface from the `session_ended` of one stretch and the
  `session_started` of the next; the log has no line of its own for it. The
  pause is `‖` and a word, never colour alone.
-->
<script lang="ts">
  import { locale, t } from "../i18n";
  import type { MessageKey } from "../messages";
  import type { PauseItem } from "../conversation";
  import { pauseSentence } from "../pause-sentence";
  import { failedReason } from "../pause-words";
  import { absoluteTime } from "../time";

  let {
    item,
    rules = 0,
  }: {
    item: PauseItem;
    /** Rules of this conversation still in force, said under the last separator. */
    rules?: number;
  } = $props();

  const say = (key: string, vars?: Record<string, string | number>) => $t(key as MessageKey, vars);
  const sentence = $derived(pauseSentence(item, say, $locale));
  const failed = $derived(failedReason(item.reason) || item.lostTurn);
</script>

<div
  class="pauseLine arrive"
  class:failed
  role="separator"
  aria-label={sentence}
  title={absoluteTime(item.since, $locale)}
  data-pause={item.reason}
>
  <span class="glyph" aria-hidden="true">{failed ? "▲" : "‖"}</span>
  <span class="text">{sentence}</span>
  {#if rules > 0}
    <span class="rules">
      {rules === 1 ? $t("pause.rules.one") : $t("pause.rules.many", { n: rules })}
    </span>
  {/if}
</div>

<style>
  .pauseLine {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--sp-1) var(--sp-2);
    margin-block: var(--sp-3);
    padding-block: var(--sp-1);
    border-block: 1px solid var(--hair);
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  .failed .glyph {
    color: var(--danger);
  }
  .text {
    flex: 1 1 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .rules {
    flex-basis: 100%;
    color: var(--text-faint);
  }
  .arrive {
    animation: arrive var(--dur-1) var(--ease-out);
  }
  @media (prefers-reduced-motion: reduce) {
    .arrive {
      animation: none;
    }
  }
</style>
