<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  A failure, said by the class and the phase the daemon recorded, with the
  agent's own text one gesture away, in its place (conversacion-que-continua
  D7). The text is the agent's: shown whole, marked as not translated, and
  escaped like any text the agent writes. The desktop and the phone draw the
  same note; the phone names its gesture "See detail".
-->
<script lang="ts">
  import { t } from "../i18n";
  import type { MessageKey } from "../messages";
  import { failureHeadline, type Failure } from "../failure-words";

  let {
    failure,
    agent,
    onOpenLog,
    short = false,
    headless = false,
  }: {
    failure: Failure;
    agent: string;
    /** Where the whole record is read; absent where there is none to open. */
    onOpenLog?: () => void;
    /** The phone's word for the gesture. */
    short?: boolean;
    /** Only the gesture and the agent's text: the sentence is said beside it. */
    headless?: boolean;
  } = $props();

  let open = $state(false);
  const say = (key: string, vars?: Record<string, string | number>) => $t(key as MessageKey, vars);
  const headline = $derived(failureHeadline(failure, agent, say));
  const rows = $derived(
    failure.cause
      ? ([
          ["fail.kind", failure.cause.kind],
          ["fail.layer", failure.cause.layer],
          ["fail.detail", failure.cause.detail],
          ["fail.remedy", failure.cause.remedy],
        ] as [MessageKey, string | null][]).filter((row) => row[1])
      : ([["fail.detail", failure.stored]] as [MessageKey, string | null][]).filter((row) => row[1]),
  );
</script>

<div class="failure" class:arrive={!headless} class:headless class:short role="note" data-failure={failure.sentence}>
  {#if !headless}<span class="glyph" aria-hidden="true">▲</span>{/if}
  <div class="body">
    {#if !headless}<p class="head">{headline}</p>{/if}
    {#if rows.length > 0}
      <button class="link see" aria-expanded={open} onclick={() => (open = !open)}>
        {open ? $t("fail.hide") : short ? $t("fail.seeShort") : $t("fail.see")}
      </button>
    {/if}
    {#if open}
      <div class="agentText">
        <p class="label">{failure.cause ? $t("fail.agentText") : $t("fail.stored")}</p>
        <dl translate="no">
          {#each rows as [label, value] (label)}
            <dt>{$t(label)}</dt>
            <dd>{value}</dd>
          {/each}
        </dl>
        {#if onOpenLog}
          <button class="link" onclick={onOpenLog}>{$t("fail.openLog")}</button>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .failure {
    display: flex;
    gap: var(--sp-2);
    align-items: flex-start;
    padding: var(--sp-2) var(--sp-3);
    border-left: 3px solid var(--danger);
    background: var(--tint-danger);
    border-radius: var(--radius-control);
    font-size: var(--fs-caption);
  }
  .headless {
    padding: 0;
    border: 0;
    background: none;
  }
  .glyph {
    color: var(--danger);
    font-weight: 700;
  }
  .body {
    display: grid;
    gap: var(--sp-1);
    min-width: 0;
  }
  .head {
    margin: 0;
    color: var(--text);
    font-weight: 600;
  }
  .see {
    justify-self: start;
  }
  /* On the phone every control is a touch target (mobile-companion). */
  .short .see,
  .short .agentText button {
    min-height: var(--touch-min);
  }
  .agentText {
    display: grid;
    gap: var(--sp-1);
    padding: var(--sp-2);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
  }
  .label {
    margin: 0;
    color: var(--text-muted);
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--sp-1) var(--sp-2);
    margin: 0;
  }
  dt {
    color: var(--text-muted);
  }
  dd {
    margin: 0;
    font-family: var(--font-mono, monospace);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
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
