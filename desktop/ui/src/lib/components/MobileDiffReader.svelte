<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The companion's diff reader: a file of a unified diff at a time, and a hunk
  of that file at a time, each with controls a thumb can hit. The review of a
  lane and the changes of a session read their diffs here, so a diff reads the
  same wherever the phone shows one (paneles-a-un-gesto D8).
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { fileSections, hunksOf } from "../diff";
  import { t } from "../i18n";

  let {
    diff,
    pick = true,
    after,
  }: {
    /** A unified diff, of one file or of several. */
    diff: string;
    /** Whether to offer the choice of file. A diff of one file needs none. */
    pick?: boolean;
    /** What follows the file on screen: what can be done with it. */
    after?: Snippet<[string]>;
  } = $props();

  let selectedFile = $state("");
  let hunkIndex = $state(0);
  const files = $derived(fileSections(diff));
  const current = $derived(files.find((file) => file.file === selectedFile) ?? files[0]);
  const hunks = $derived(current ? hunksOf(current) : []);
  const hunk = $derived(hunks[Math.min(hunkIndex, hunks.length - 1)]);
</script>

{#if current}
  {#if pick}
    <label>
      {$t("mobile.review.file")}
      <select value={current.file} onchange={(event) => {
        selectedFile = event.currentTarget.value;
        hunkIndex = 0;
      }}>
        {#each files as file (file.file)}
          <option value={file.file}>{file.file}</option>
        {/each}
      </select>
    </label>
  {/if}
  {#if hunk}
    <div class="navigation">
      <button aria-label={$t("mobile.review.previousHunk")} disabled={hunkIndex <= 0}
        onclick={() => hunkIndex -= 1}>‹</button>
      <span>{$t("mobile.review.hunkCount", { n: Math.min(hunkIndex + 1, hunks.length), total: hunks.length })}</span>
      <button aria-label={$t("mobile.review.nextHunk")} disabled={hunkIndex >= hunks.length - 1}
        onclick={() => hunkIndex += 1}>›</button>
    </div>
    <div class="patch" aria-label={current.file}>
      {#if hunk.header}<code class="hunk">{hunk.header}</code>{/if}
      {#each hunk.lines as line}
        <code class:add={line.kind === "add"} class:del={line.kind === "del"}>{line.text || " "}</code>
      {/each}
    </div>
  {:else}
    <p>{$t("mobile.review.noTextDiff")}</p>
  {/if}
  {@render after?.(current.file)}
{/if}

<style>
  label { display: grid; gap: var(--sp-2); }
  select, button {
    min-height: var(--touch-min);
    background: var(--surface);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    padding: var(--sp-2);
  }
  select { min-width: 0; width: 100%; }
  button { min-width: var(--touch-min); }
  button:disabled { opacity: 0.5; }
  .navigation {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    margin-block: var(--sp-2);
  }
  .patch {
    border: 1px solid var(--hair);
    border-radius: var(--radius-control);
    overflow: auto;
    margin-block: var(--sp-2);
  }
  code { display: block; white-space: pre-wrap; overflow-wrap: anywhere; padding-inline: var(--sp-2); }
  .add { color: var(--ok); }
  .del { color: var(--danger); }
  .hunk { color: var(--text-muted); }
</style>
