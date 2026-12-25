<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  What a session changed, on the phone (paneles-a-un-gesto D8): the files that
  changed since its restore point and, on a tap, the diff of one, read with the
  companion's own reader. The answers are the ones the desktop's tab reads
  (`session/changes`, `session/diff`), and so are the words. Nothing here
  writes: there is nothing to open, mention or adopt.
-->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { conn, request } from "../daemon";
  import { locale, t } from "../i18n";
  import {
    countsOf,
    diffState,
    kindSign,
    kindWord,
    readableDiff,
    sinceWords,
    whyNoPoint,
    type SessionChanges,
    type SessionDiff,
  } from "../session-changes";
  import type { ReadStatus, SessionInfo } from "../stores";
  import MobileDiffReader from "./MobileDiffReader.svelte";

  let { session }: { session: SessionInfo } = $props();

  let changes = $state<SessionChanges | null>(null);
  let status: ReadStatus = $state("loading");
  let retry = $state(0);
  let chosen = $state<string | null>(null);
  let diff = $state<SessionDiff | null>(null);
  let diffStatus: ReadStatus = $state("loading");
  let again = $state(0);

  const params = $derived({ projectRoot: session.projectRoot, sessionId: session.sessionId });

  $effect(() => {
    if ($conn.state !== "connected") return;
    const asked = params;
    void retry;
    let disposed = false;
    // Asked again with a list on screen, the list stays while the answer
    // comes. Read apart from this effect: the answer is not a reason to ask.
    if (untrack(() => changes === null)) status = "loading";
    void request<SessionChanges>("session/changes", asked)
      .then((answer) => {
        if (disposed) return;
        changes = answer;
        status = "ready";
        const open = untrack(() => chosen);
        if (open && !answer.files.some((file) => file.path === open)) chosen = null;
      })
      .catch(() => { if (!disposed) status = "error"; });
    return () => { disposed = true; };
  });

  $effect(() => {
    const path = chosen;
    if (!path || $conn.state !== "connected") return;
    const asked = params;
    void again;
    let disposed = false;
    diffStatus = "loading";
    void request<SessionDiff>("session/diff", { ...asked, path })
      .then((answer) => {
        if (disposed) return;
        diff = answer;
        diffStatus = "ready";
      })
      .catch(() => { if (!disposed) diffStatus = "error"; });
    return () => { disposed = true; };
  });

  const file = $derived(changes?.files.find((entry) => entry.path === chosen) ?? null);
  const pane = $derived(diff && diff.path === chosen ? diffState(diff) : null);

  async function open(path: string) {
    chosen = path;
    await tick();
    document.getElementById("mobile-changes-file")?.focus({ preventScroll: true });
  }

  /** Back to the list, on the line that was opened. */
  async function close() {
    const path = chosen;
    chosen = null;
    diff = null;
    await tick();
    [...document.querySelectorAll<HTMLButtonElement>("button[data-changed]")]
      .find((row) => row.dataset.changed === path)
      ?.focus({ preventScroll: true });
  }
</script>

{#if $conn.state !== "connected" && !changes}
  <p role="status">{$t("mobile.history.stale")}</p>
{:else if status === "loading" && !changes}
  <p role="status">{$t("mobile.sync.loading")}</p>
{:else if status === "error" && !changes}
  <p role="status">{$t("mobile.sync.failed")}</p>
  <button onclick={() => retry += 1}>{$t("mobile.sync.retry")}</button>
{:else if changes && file}
  <button onclick={() => void close()}>{$t("mobile.changes.back")}</button>
  <h2 id="mobile-changes-file" tabindex="-1">
    <span aria-hidden="true">{kindSign(file.kind)}</span>
    <span class="path">{file.path}</span>
  </h2>
  <p class="hint">{$t(kindWord(file.kind))}{file.oldPath ? ` · ${$t("panel.changes.renamedFrom", { path: file.oldPath })}` : ""}</p>
  {#if diffStatus === "loading"}
    <p role="status">{$t("mobile.sync.loading")}</p>
  {:else if diffStatus === "error"}
    <p role="status">{$t("mobile.sync.failed")}</p>
    <button onclick={() => again += 1}>{$t("mobile.sync.retry")}</button>
  {:else if pane === "diff" && diff}
    {#if diff.truncated}
      <p class="hint">{$t("panel.changes.diff.cut")}</p>
    {/if}
    <!-- The same reader the review of a lane uses. -->
    <MobileDiffReader diff={readableDiff(diff.diff)} pick={false} />
  {:else if pane}
    <p data-diff-state={pane}>
      {$t(
        pane === "binary"
          ? "panel.changes.diff.binary"
          : pane === "secret"
            ? "panel.changes.diff.secret"
            : pane === "no-point"
              ? "panel.changes.diff.none"
              : "panel.changes.diff.same",
      )}
    </p>
  {/if}
{:else if changes}
  <p class="sum" role="status">
    {changes.total === 1 ? $t("panel.changes.sum.one") : $t("panel.changes.sum.many", { n: changes.total })}
    {#if changes.point}
      · <span class="plus">+{changes.added}</span> <span class="minus">−{changes.removed}</span>
      · {sinceWords(changes.point, $t, $locale)}
    {/if}
  </p>
  {#if changes.point}
    <p class="hint">{$t("panel.changes.note")}</p>
  {:else}
    <p class="hint" data-no-point={changes.noPoint ?? "not_taken"}>
      {$t("panel.changes.noPoint", { why: $t(whyNoPoint(changes.noPoint)) })}
      {changes.files.length > 0 ? $t("panel.changes.noPoint.listed") : $t("panel.changes.noPoint.none")}
    </p>
  {/if}
  <button onclick={() => retry += 1}>{$t("common.refresh")}</button>
  {#if changes.files.length === 0 && changes.point}
    <p>{$t("panel.changes.empty")}</p>
  {:else if changes.files.length > 0}
    <ul aria-label={$t("panel.changes.list")}>
      {#each changes.files as entry (entry.path)}
        {@const counts = countsOf(entry)}
        <li>
          <button class="file" data-changed={entry.path} onclick={() => void open(entry.path)}>
            <span class="sign" aria-hidden="true">{kindSign(entry.kind)}</span>
            <span class="path">{entry.path}</span>
            <span class="word">
              {$t(kindWord(entry.kind))}
              {#if counts.kind === "lines"}
                · <span class="plus">+{counts.added}</span> <span class="minus">−{counts.removed}</span>
              {:else if counts.kind === "binary"}
                · {$t("panel.changes.binary")}
              {:else if counts.kind === "uncounted"}
                · {$t("panel.changes.uncounted")}
              {/if}
            </span>
          </button>
        </li>
      {/each}
    </ul>
    {#if changes.truncated}
      <p class="hint">{$t("panel.changes.cutList", { n: changes.files.length, total: changes.total })}</p>
    {/if}
  {/if}
{/if}

<style>
  button {
    min-height: var(--touch-min);
    min-width: var(--touch-min);
    background: var(--surface);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    padding: var(--sp-2) var(--sp-3);
  }
  h2 {
    display: flex;
    gap: var(--sp-2);
    margin: var(--sp-3) 0 0;
    font-size: var(--fs-body);
    font-weight: 500;
  }
  p {
    margin: var(--sp-2) 0;
  }
  .hint {
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  ul {
    list-style: none;
    margin: var(--sp-2) 0 0;
    padding: 0;
    display: grid;
    gap: var(--sp-2);
  }
  /* A line of the list is the whole target: the sign, the path, and under it
     the word of its kind with its lines. */
  .file {
    display: grid;
    grid-template-columns: 1.4ch minmax(0, 1fr);
    column-gap: var(--sp-2);
    row-gap: 2px;
    width: 100%;
    text-align: left;
  }
  .sign {
    font-family: var(--font-mono);
    font-weight: 600;
    color: var(--text-muted);
  }
  .path {
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
    overflow-wrap: anywhere;
  }
  .word {
    grid-column: 2;
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  /* The sign in front of each figure says which is which; the colour repeats it. */
  .plus { color: var(--ok); }
  .minus { color: var(--danger); }
</style>
