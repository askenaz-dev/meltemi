<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { conn, request } from "../daemon";
  import { fileSections, hunksOf } from "../diff";
  import { t } from "../i18n";
  import type { ReadStatus } from "../stores";

  interface CompetitorDiff {
    path: string;
    changedFiles: string[];
    diff: string;
  }

  let { projectRoot, change, task, path, onAdopt }: {
    projectRoot: string;
    change: string;
    task: string;
    path: string;
    onAdopt: (file: string) => void;
  } = $props();
  let lane: CompetitorDiff | undefined = $state();
  let status: ReadStatus = $state("loading");
  let retry = $state(0);
  let selectedFile = $state("");
  let hunkIndex = $state(0);
  const files = $derived(fileSections(lane?.diff ?? ""));
  const current = $derived(files.find((file) => file.file === selectedFile) ?? files[0]);
  const hunks = $derived(current ? hunksOf(current) : []);
  const hunk = $derived(hunks[Math.min(hunkIndex, hunks.length - 1)]);

  $effect(() => {
    if ($conn.state !== "connected") return;
    const source = path;
    void retry;
    let disposed = false;
    status = "loading";
    void request<{ competitors: CompetitorDiff[] }>("worktree/diff", { projectRoot, change, task })
      .then((result) => {
        if (disposed) return;
        lane = result.competitors.find((item) => item.path === source);
        status = "ready";
      })
      .catch(() => { if (!disposed) status = "error"; });
    return () => { disposed = true; };
  });
</script>

{#if status === "loading"}
  <p role="status">{$t("mobile.sync.loading")}</p>
{:else if status === "error"}
  <p role="status">{$t("mobile.sync.failed")}</p>
  <button onclick={() => retry += 1}>{$t("mobile.sync.retry")}</button>
{:else if !lane || !current}
  <p>{$t("mobile.review.noDiff")}</p>
{:else}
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
  {#if lane.changedFiles.includes(current.file)}
    <button onclick={() => onAdopt(current.file)}>{$t("mobile.review.adopt")}</button>
  {/if}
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
