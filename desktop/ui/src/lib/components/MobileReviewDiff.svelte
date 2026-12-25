<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { conn, request } from "../daemon";
  import { fileSections } from "../diff";
  import { t } from "../i18n";
  import type { ReadStatus } from "../stores";
  import MobileDiffReader from "./MobileDiffReader.svelte";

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
  /** Whether the lane's diff names any file: one with none has nothing to read. */
  const readable = $derived(fileSections(lane?.diff ?? "").length > 0);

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
{:else if !lane || !readable}
  <p>{$t("mobile.review.noDiff")}</p>
{:else}
  {@const changed = lane.changedFiles}
  <!-- The reader is the companion's one reader of diffs; what this screen adds
       is what can be done with the file on it. -->
  <MobileDiffReader diff={lane.diff}>
    {#snippet after(file: string)}
      {#if changed.includes(file)}
        <button onclick={() => onAdopt(file)}>{$t("mobile.review.adopt")}</button>
      {/if}
    {/snippet}
  </MobileDiffReader>
{/if}

<style>
  button {
    min-height: var(--touch-min);
    min-width: var(--touch-min);
    background: var(--surface);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    padding: var(--sp-2);
  }
</style>
