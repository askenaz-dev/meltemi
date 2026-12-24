<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The Changes tab of a session's panel (paneles-a-un-gesto D3): the files that
  changed in the session's folder since its restore point, and the diff of the
  one the person chooses. The daemon compares (`session/changes`,
  `session/diff`); this tab asks when it is looked at, when a tool that changes
  files ends, and when the person says so. It never watches the disk, and it
  stages and commits nothing.
-->
<script lang="ts">
  import { conn, request } from "../daemon";
  import { fileSections, hunksOf } from "../diff";
  import { openWith } from "../editor/files";
  import { locale, t } from "../i18n";
  import {
    countsOf,
    diffState,
    kindSign,
    kindWord,
    reachable,
    stretchesOf,
    whyNoPoint,
    type ChangedFile,
    type LoggedEvent,
    type SessionChanges,
    type SessionDiff,
    type Stretch,
  } from "../session-changes";
  import { pushNotice } from "../stores";
  import { absoluteTime } from "../time";
  import Icon from "./Icon.svelte";
  import Skeleton from "./Skeleton.svelte";

  let {
    sessionId,
    projectRoot,
    shown,
    edits,
    continues = null,
    onMention,
  }: {
    sessionId: string;
    projectRoot: string | null;
    /** Whether this tab is the one in front: nothing is asked before it is. */
    shown: boolean;
    /** Grows each time a tool that changes files ends. */
    edits: number;
    /** The session this one continues, when it continues one. */
    continues?: string | null;
    /** Takes a path to the composer. Nothing is sent. */
    onMention: (path: string) => void;
  } = $props();

  let changes = $state<SessionChanges | null>(null);
  let status: "idle" | "loading" | "ready" | "error" = $state("idle");
  let refusal = $state("");
  /** The stretch compared from; null is the session's own answer. */
  let from = $state<string | null>(null);
  let chosen = $state<string | null>(null);
  let diff = $state<SessionDiff | null>(null);
  let diffStatus: "idle" | "loading" | "ready" | "error" = $state("idle");
  let list: HTMLUListElement | undefined = $state();

  const asked = $derived(from ?? sessionId);
  const said = (raw: unknown) => {
    const error = raw as { detail?: string; message?: string };
    return error?.detail ?? error?.message ?? String(raw);
  };

  /** The stretches of the conversation that took a restore point of their own. */
  let stretches = $state<Stretch[]>([]);
  let walked: string | null = null;
  // A conversation that continues an earlier one is walked back once, the
  // first time its changes are looked at: the beginning of each stretch's log
  // says what it continues and whether it took a point. One that continues
  // nothing has a single stretch, and nothing is read for it.
  $effect(() => {
    const root = projectRoot;
    if (!shown || !continues || !root || walked === sessionId) return;
    walked = sessionId;
    void stretchesOf(sessionId, async (id) => {
      const page = await request<{ lines: string[] }>("session/log", {
        projectRoot: root,
        sessionId: id,
        offset: 0,
        limit: 40,
      });
      return page.lines.map((line) => JSON.parse(line) as LoggedEvent);
    }).then((found) => {
      stretches = found;
    });
  });

  let refreshing = $state(false);
  /** Only the latest question is answered: an earlier one is out of date. */
  let run = 0;
  async function load() {
    const mine = (run += 1);
    status = changes ? status : "loading";
    refreshing = true;
    try {
      const answer = await request<SessionChanges>("session/changes", {
        ...(projectRoot ? { projectRoot } : {}),
        sessionId: asked,
      });
      if (mine !== run) return;
      changes = answer;
      status = "ready";
      refusal = "";
      // The diff on screen is of a file that may have changed again, or left.
      if (chosen && answer.files.some((file) => file.path === chosen)) void read(chosen);
      else {
        chosen = null;
        diff = null;
      }
    } catch (raw) {
      if (mine !== run) return;
      status = "error";
      refusal = said(raw);
    } finally {
      if (mine === run) refreshing = false;
    }
  }

  // Asked when the tab is looked at, and again whenever what it would answer
  // has changed since: another stretch, or a tool that wrote and ended. A tab
  // nobody is looking at asks nothing; it catches up when it comes to the front.
  let answered = "";
  $effect(() => {
    if (!shown || $conn.state !== "connected") return;
    const wanted = `${asked}:${edits}`;
    if (wanted === answered) return;
    answered = wanted;
    void load();
  });

  let reading = 0;
  async function read(path: string) {
    const mine = (reading += 1);
    chosen = path;
    diffStatus = diff?.path === path ? diffStatus : "loading";
    try {
      const answer = await request<SessionDiff>("session/diff", {
        ...(projectRoot ? { projectRoot } : {}),
        sessionId: asked,
        path,
      });
      if (mine !== reading) return;
      diff = answer;
      diffStatus = "ready";
    } catch (raw) {
      if (mine !== reading) return;
      diff = null;
      diffStatus = "error";
      refusal = said(raw);
    }
  }

  function closeDiff() {
    const path = chosen;
    chosen = null;
    diff = null;
    diffStatus = "idle";
    // Back to the line it was opened from.
    queueMicrotask(() =>
      [...(list?.querySelectorAll<HTMLButtonElement>("button.file") ?? [])]
        .find((row) => row.dataset.path === path)
        ?.focus(),
    );
  }

  const file = $derived(changes?.files.find((entry) => entry.path === chosen) ?? null);
  /** What the pane of the chosen file shows: its diff, or why there is none. */
  const pane = $derived(diff && diff.path === chosen ? diffState(diff) : null);
  const hunks = $derived.by(() => {
    if (!diff || pane !== "diff") return [];
    const section = fileSections(diff.diff)[0];
    if (!section) return [];
    // The line that names the two blobs says nothing to a reader; what says
    // that a file is new, gone or moved stays.
    return hunksOf(section)
      .map((hunk) =>
        hunk.header ? hunk : { ...hunk, lines: hunk.lines.filter((line) => !line.text.startsWith("index ")) },
      )
      .filter((hunk) => hunk.header || hunk.lines.length > 0);
  });

  /** Since when it compares, in words: a time today, a date before. */
  const since = $derived.by(() => {
    const point = changes?.point;
    if (!point) return "";
    if (point.kind === "lane_base" || !point.takenAt) return $t("panel.changes.sinceLane");
    const date = new Date(point.takenAt);
    if (Number.isNaN(date.getTime())) return $t("panel.changes.sinceLane");
    return date.toDateString() === new Date().toDateString()
      ? $t("panel.changes.sinceTime", {
          time: new Intl.DateTimeFormat($locale, { hour: "2-digit", minute: "2-digit" }).format(date),
        })
      : $t("panel.changes.sinceDate", {
          date: new Intl.DateTimeFormat($locale, { dateStyle: "medium", timeStyle: "short" }).format(date),
        });
  });

  async function openOutside(entry: ChangedFile) {
    if (!changes) return;
    try {
      const editor = await openWith(changes.tree, entry.path);
      pushNotice($t("editor.openedWith", { editor }), "info");
    } catch (raw) {
      pushNotice(`${$t("common.error")}: ${said(raw)}`, "danger");
    }
  }

  async function copyPath(entry: ChangedFile) {
    try {
      await navigator.clipboard.writeText(entry.path);
      pushNotice($t("panel.changes.copied"), "info");
    } catch {
      pushNotice($t("banner.copyFailed"), "danger");
    }
  }

  /** The arrows walk the list, as they walk the tree of the files. */
  function onListKeys(event: KeyboardEvent) {
    const row = event.currentTarget as HTMLButtonElement;
    const rows = [...(list?.querySelectorAll<HTMLButtonElement>("button.file") ?? [])];
    const at = rows.indexOf(row);
    let next: number;
    if (event.key === "ArrowDown") next = Math.min(at + 1, rows.length - 1);
    else if (event.key === "ArrowUp") next = Math.max(at - 1, 0);
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = rows.length - 1;
    else return;
    event.preventDefault();
    event.stopPropagation();
    rows[next]?.focus();
  }
</script>

<div class="changes">
  <div class="head">
    <!-- What the list holds, said in a line and announced when it changes. -->
    <span class="sum" role="status">
      {#if changes}
        {changes.total === 1
          ? $t("panel.changes.sum.one")
          : $t("panel.changes.sum.many", { n: changes.total })}
        {#if changes.point}
          <span class="lines">
            <span class="plus">+{changes.added}</span>
            <span class="minus">−{changes.removed}</span>
          </span>
          <span class="since">· {since}</span>
        {/if}
      {:else}
        {$t("panel.tab.changes")}
      {/if}
    </span>
    <button
      class="ghost"
      data-panel-focus
      aria-label={$t("common.refresh")}
      title={$t("common.refresh")}
      aria-busy={refreshing}
      onclick={() => void load()}
    >
      <Icon name="refresh" size={14} />
    </button>
  </div>

  {#if stretches.length > 1}
    <!-- A conversation with several stretches, each with its own restore
         point: it can be compared from any of them. -->
    <label class="from">
      <span>{$t("panel.changes.from")}</span>
      <select
        value={from ?? changes?.point?.sessionId ?? sessionId}
        onchange={(event) => {
          from = event.currentTarget.value;
        }}
      >
        {#each stretches as stretch (stretch.sessionId)}
          <option value={stretch.sessionId}>{absoluteTime(stretch.takenAt, $locale)}</option>
        {/each}
      </select>
    </label>
  {/if}

  {#if status === "loading" && !changes}
    <div class="waiting"><Skeleton rows={4} /></div>
  {:else if status === "error" && !changes}
    <p class="said" role="alert">{$t("panel.changes.error")} · {refusal}</p>
  {:else if changes}
    {#if status === "error"}
      <p class="said" role="alert">{$t("panel.changes.error")} · {refusal}</p>
    {/if}
    {#if changes.point}
      <p class="note">{$t("panel.changes.note")}</p>
    {:else}
      <!-- No restore point: there is no diff, and the tab says why. -->
      <p class="note" data-no-point={changes.noPoint ?? "not_taken"}>
        {$t("panel.changes.noPoint", { why: $t(whyNoPoint(changes.noPoint)) })}
        {changes.files.length > 0 ? $t("panel.changes.noPoint.listed") : $t("panel.changes.noPoint.none")}
      </p>
    {/if}

    {#if changes.files.length === 0 && changes.point}
      <p class="empty">{$t("panel.changes.empty")}</p>
    {:else if changes.files.length > 0}
      <div class="browse" class:reading={chosen !== null}>
        <ul class="list" aria-label={$t("panel.changes.list")} bind:this={list}>
          {#each changes.files as entry (entry.path)}
            {@const counts = countsOf(entry)}
            <li>
              <button
                class="file"
                data-path={entry.path}
                data-kind={entry.kind}
                aria-current={entry.path === chosen ? "true" : undefined}
                title={entry.oldPath
                  ? $t("panel.changes.renamedFrom", { path: entry.oldPath })
                  : entry.path}
                onkeydown={onListKeys}
                onclick={() => void read(entry.path)}
              >
                <span class="sign" aria-hidden="true">{kindSign(entry.kind)}</span>
                <span class="path"><bdi>{entry.path}</bdi></span>
                <span class="word">{$t(kindWord(entry.kind))}</span>
                <span class="counts">
                  {#if counts.kind === "lines"}
                    <span class="plus">+{counts.added}</span>
                    <span class="minus">−{counts.removed}</span>
                  {:else if counts.kind === "binary"}
                    {$t("panel.changes.binary")}
                  {:else if counts.kind === "uncounted"}
                    {$t("panel.changes.uncounted")}
                  {/if}
                </span>
              </button>
            </li>
          {/each}
        </ul>
        {#if changes.truncated}
          <p class="note">
            {$t("panel.changes.cutList", { n: changes.files.length, total: changes.total })}
          </p>
        {/if}
      </div>
    {/if}

    {#if file}
      <div class="diff">
        <div class="diffHead">
          <code class="name" title={file.path}><bdi>{file.path}</bdi></code>
          <span class="actions">
            <button class="link" disabled={!reachable(file)} onclick={() => void openOutside(file)}>
              {$t("panel.changes.openEditor")}
            </button>
            <button class="link" onclick={() => onMention(file.path)}>
              {$t("panel.changes.mention")}
            </button>
            <button
              class="ghost"
              aria-label={$t("panel.changes.copyPath")}
              title={$t("panel.changes.copyPath")}
              onclick={() => void copyPath(file)}
            >
              <Icon name="copy" size={12} />
            </button>
            <button
              class="ghost"
              aria-label={$t("panel.changes.closeDiff")}
              title={$t("panel.changes.closeDiff")}
              onclick={closeDiff}
            >
              <Icon name="close" size={12} />
            </button>
          </span>
        </div>
        {#if diffStatus === "loading"}
          <div class="waiting"><Skeleton rows={5} /></div>
        {:else if diffStatus === "error"}
          <p class="said" role="alert">{$t("panel.changes.error")} · {refusal}</p>
        {:else if pane === "diff"}
          {#if diff?.truncated}
            <p class="note cut">{$t("panel.changes.diff.cut")}</p>
          {/if}
          <!-- The lines are text to read; the focus on them is only for
               scrolling with the keyboard. Each says what it is by its own
               first character, and the tint only repeats it. -->
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          <div class="patch" role="region" aria-label={file.path} tabindex="0">
            {#each hunks as hunk, at (at)}
              {#if hunk.header}<div class="row hunk">{hunk.header}</div>{/if}
              {#each hunk.lines as line, index (index)}
                <div class="row" class:add={line.kind === "add"} class:del={line.kind === "del"}>
                  {line.text || " "}
                </div>
              {/each}
            {/each}
          </div>
        {:else if pane}
          <p class="note" data-diff-state={pane}>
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
      </div>
    {/if}
  {/if}
</div>

<style>
  .changes {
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
  .sum {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    column-gap: var(--sp-2);
    color: var(--text);
  }
  .since {
    color: var(--text-muted);
  }
  .head button {
    flex: none;
    padding: var(--sp-1);
    color: var(--text-muted);
  }
  .lines,
  .counts {
    display: inline-flex;
    gap: var(--sp-2);
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
    white-space: nowrap;
  }
  /* The sign in front of each figure is what says which is which; the colour
     only repeats it. */
  .plus {
    color: var(--ok);
  }
  .minus {
    color: var(--danger);
  }
  .from {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    padding: var(--sp-1) var(--sp-3);
    border-bottom: 1px solid var(--hair);
    font-size: var(--fs-caption);
    color: var(--text-muted);
  }
  .from select {
    flex: 1 1 auto;
    min-width: 0;
    font-size: var(--fs-caption);
  }
  .note,
  .empty,
  .said {
    flex: none;
    margin: 0;
    padding: var(--sp-2) var(--sp-3);
    font-size: var(--fs-caption);
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }
  .note {
    border-bottom: 1px solid var(--hair);
  }
  .empty {
    font-size: var(--fs-dense);
  }
  .said {
    color: var(--danger);
  }
  .waiting {
    padding: var(--sp-2) var(--sp-3);
  }
  /* The list takes the tab until a file is chosen; then it keeps a third and
     the diff takes the rest. */
  .browse {
    flex: 1 1 0;
    min-height: 0;
    overflow: auto;
  }
  .browse.reading {
    flex: 0 1 34%;
    border-bottom: 1px solid var(--hair);
  }
  .list {
    list-style: none;
    margin: 0;
    padding: var(--sp-1) 0;
  }
  .file {
    display: grid;
    grid-template-columns: 1.4ch minmax(0, 1fr) auto auto;
    align-items: baseline;
    gap: var(--sp-2);
    width: 100%;
    padding: 3px var(--sp-3);
    background: transparent;
    border: 0;
    border-radius: 0;
    font-size: var(--fs-dense);
    text-align: left;
  }
  .file:hover {
    background: var(--surface-2);
  }
  /* The file whose diff is on screen: a surface and a mark at its edge, and
     `aria-current`. */
  .file[aria-current="true"] {
    background: var(--surface);
    box-shadow: inset 2px 0 0 var(--focus);
  }
  .file:focus-visible {
    outline-offset: -2px;
  }
  .sign {
    font-family: var(--font-mono);
    font-weight: 600;
    color: var(--text-muted);
  }
  .file[data-kind="added"] .sign {
    color: var(--ok);
  }
  .file[data-kind="deleted"] .sign {
    color: var(--danger);
  }
  .file[data-kind="modified"] .sign,
  .file[data-kind="renamed"] .sign {
    color: var(--warn);
  }
  .path {
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    /* The end of a path says more than its start: it is cut at its
       beginning, and written left to right as it is. */
    direction: rtl;
    text-align: left;
  }
  .path bdi,
  .name bdi {
    direction: ltr;
  }
  .word {
    font-size: var(--fs-caption);
    color: var(--text-muted);
    white-space: nowrap;
  }
  .counts {
    justify-content: flex-end;
    min-width: 7ch;
    color: var(--text-muted);
  }
  .diff {
    flex: 1 1 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .diffHead {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    padding: var(--sp-1) var(--sp-3);
    border-bottom: 1px solid var(--hair);
    background: var(--surface);
  }
  .name {
    flex: 1 1 auto;
    min-width: 0;
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    direction: rtl;
    text-align: left;
  }
  .actions {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    font-size: var(--fs-caption);
    white-space: nowrap;
  }
  .actions .ghost {
    padding: var(--sp-1);
    color: var(--text-muted);
  }
  .patch {
    flex: 1 1 0;
    min-height: 0;
    overflow: auto;
    padding: var(--sp-1) 0;
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
    line-height: 1.5;
    background: var(--surface);
  }
  .patch:focus-visible {
    outline-offset: -2px;
  }
  .row {
    padding: 0 var(--sp-3);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    color: var(--text);
  }
  .row.add {
    background: var(--tint-ok);
  }
  .row.del {
    background: var(--tint-danger);
  }
  .row.hunk {
    color: var(--text-faint);
    padding-block: var(--sp-1);
  }
  .cut {
    color: var(--warn);
  }
</style>
