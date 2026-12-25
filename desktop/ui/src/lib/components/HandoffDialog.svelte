<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The hand-off report, seen before it is sent (conversacion-que-continua D9).
  A dialog until the side panel of `paneles-a-un-gesto` exists, where it
  becomes its "Report" tab. On the desktop it is edited; on the phone it is
  read and nothing else (mobile-companion).
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { t } from "../i18n";

  let {
    report,
    value = $bindable(),
    readOnly = false,
    onClose,
  }: {
    /** What the daemon composed. */
    report: string;
    /** What will travel: the report as the person left it, or "" for none. */
    value: string | undefined;
    readOnly?: boolean;
    onClose: () => void;
  } = $props();

  let dialog: HTMLDialogElement | undefined = $state();
  let field: HTMLTextAreaElement | undefined = $state();
  // Read once: from here on the field is the person's.
  let text = $state(untrack(() => value ?? report));

  $effect(() => {
    dialog?.showModal();
    (field ?? dialog?.querySelector<HTMLButtonElement>("button.done"))?.focus();
  });

  function done() {
    if (!readOnly) value = text === report ? undefined : text;
    dialog?.close();
  }
</script>

<dialog
  bind:this={dialog}
  class="handoff"
  class:readOnly
  aria-labelledby="handoff-title"
  onclose={onClose}
  onkeydown={(event) => event.stopPropagation()}
>
  <h2 id="handoff-title">{$t("report.title")}</h2>
  <p class="lead">{readOnly ? $t("report.leadReadOnly") : $t("report.lead")}</p>
  {#if readOnly}
    <pre class="text" translate="no">{report}</pre>
  {:else}
    <textarea
      bind:this={field}
      bind:value={text}
      rows="16"
      spellcheck="false"
      aria-label={$t("report.title")}
    ></textarea>
  {/if}
  <div class="actions">
    {#if !readOnly}
      <button class="ghost" disabled={text === report} onclick={() => (text = report)}>
        {$t("report.reset")}
      </button>
      <button
        class="ghost"
        onclick={() => {
          value = "";
          dialog?.close();
        }}
      >
        {$t("report.without")}
      </button>
    {/if}
    <button class="primary done" onclick={done}>{readOnly ? $t("common.close") : $t("report.done")}</button>
  </div>
</dialog>

<style>
  dialog {
    width: min(760px, 92vw);
    max-height: 90vh;
    padding: var(--sp-4);
    background: var(--panel);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: var(--radius-panel);
    box-shadow: var(--shadow-overlay);
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 0.52);
  }
  h2 {
    margin: 0 0 var(--sp-2);
    font-size: var(--fs-section, 1rem);
  }
  .lead {
    margin: 0 0 var(--sp-3);
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  textarea,
  .text {
    box-sizing: border-box;
    width: 100%;
    max-height: 60vh;
    overflow: auto;
    padding: var(--sp-2);
    background: var(--surface);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-caption);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--sp-2);
    margin-top: var(--sp-3);
  }
  .readOnly .actions button {
    min-height: var(--touch-min);
  }
</style>
