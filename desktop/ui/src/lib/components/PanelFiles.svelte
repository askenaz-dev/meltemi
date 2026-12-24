<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The Files tab of a session's panel (paneles-a-un-gesto D4): the project's
  tree, a search and a reader, beside the conversation. It only reads. The tree
  is the one the Editor draws (`repo/map`) and a file is read the way the
  Editor reads it, contained to the project's root; to edit, it leads to the
  Editor or to the person's own editor.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { conn } from "../daemon";
  import {
    loadTree,
    openWith,
    readFile,
    searchProject,
    type SearchMatch,
    type TreeNode,
  } from "../editor/files";
  import { t } from "../i18n";
  import { pushNotice } from "../stores";
  import Icon from "./Icon.svelte";
  import Skeleton from "./Skeleton.svelte";

  /** How many lines of a file the reader draws. Past it, the Editor has the rest. */
  const MOST_LINES = 5000;

  let {
    root,
    shown,
    asked = null,
    onOpenEditor,
  }: {
    /** The project the session works in. */
    root: string;
    /** Whether this tab is the one in front: nothing is read before it is. */
    shown: boolean;
    /** A file somebody activated elsewhere, to open here. */
    asked?: { file: string; line?: number; nonce: number } | null;
    /** Leads to the Editor, on that file. */
    onOpenEditor: (file: string, line?: number) => void;
  } = $props();

  let nodes: TreeNode[] = $state([]);
  let treeTruncated = $state(false);
  let treeState: "idle" | "loading" | "ready" | "error" = $state("idle");
  /** The folders that are open. They start closed: a panel is narrow. */
  let open: Record<string, boolean> = $state({});
  let query = $state("");
  let searched = $state(false);
  let matches: SearchMatch[] = $state([]);
  let searchTruncated = $state(false);
  let file: { path: string; lines: string[]; total: number; line: number | null } | null = $state(null);
  let reading = $state(false);
  let failed: string | null = $state(null);
  let reader: HTMLDivElement | undefined = $state();
  let loadedFor: string | null = null;

  async function load() {
    treeState = "loading";
    try {
      const result = await loadTree(root);
      nodes = result.nodes;
      treeTruncated = result.truncated;
      treeState = "ready";
    } catch {
      nodes = [];
      treeState = "error";
    }
  }

  // Read the first time the tab is in front, and again for another project or
  // another connection. Never before anybody looks.
  $effect(() => {
    if (!shown || $conn.state !== "connected" || loadedFor === root) return;
    loadedFor = root;
    void load();
  });

  /** Opens every folder on the way to a file, so the tree shows where it is. */
  function reveal(path: string) {
    const parts = path.split("/");
    const next = { ...open };
    for (let at = 1; at < parts.length; at += 1) next[parts.slice(0, at).join("/")] = true;
    open = next;
  }

  async function read(path: string, line?: number, focus = false) {
    reading = true;
    failed = null;
    try {
      const all = (await readFile(root, path)).content.split("\n");
      file = { path, lines: all.slice(0, MOST_LINES), total: all.length, line: line ?? null };
      reveal(path);
      await tick();
      // Shown from its first line, or from the line somebody asked for.
      const row = line ? reader?.querySelector<HTMLElement>(`[data-line="${line}"]`) : null;
      if (row) row.scrollIntoView({ block: "center" });
      else reader?.scrollTo({ top: 0 });
      if (focus) reader?.focus({ preventScroll: true });
    } catch (raw) {
      file = null;
      const said = raw as { detail?: string; message?: string };
      failed = `${path}: ${said?.detail ?? said?.message ?? String(raw)}`;
    } finally {
      reading = false;
    }
  }

  // A path activated in the conversation is opened here. Keyed on the nonce, so
  // the same file asked for twice is opened twice.
  let answered = 0;
  $effect(() => {
    if (!asked || asked.nonce === answered) return;
    answered = asked.nonce;
    // Somebody followed a path to get here: the focus goes with them, to what
    // they came to read.
    void read(asked.file.replaceAll("\\", "/"), asked.line, true);
  });

  async function search() {
    searched = true;
    try {
      const result = await searchProject(root, query);
      matches = result.matches;
      searchTruncated = result.truncated;
    } catch {
      matches = [];
      searchTruncated = false;
    }
  }

  async function openOutside() {
    if (!file) return;
    try {
      const editor = await openWith(root, file.path, file.line ?? undefined);
      pushNotice($t("editor.openedWith", { editor }), "info");
    } catch (raw) {
      const said = raw as { detail?: string; message?: string };
      pushNotice(`${$t("common.error")}: ${said?.detail ?? said?.message ?? String(raw)}`, "danger");
    }
  }

  function rows(list: TreeNode[], depth: number): { node: TreeNode; depth: number }[] {
    const out: { node: TreeNode; depth: number }[] = [];
    for (const node of list) {
      out.push({ node, depth });
      if (node.isDir && open[node.path]) out.push(...rows(node.children, depth + 1));
    }
    return out;
  }
  const visible = $derived(rows(nodes, 0));

  /** The arrows walk the tree, as they do a list: the rows are its only stops. */
  function onTreeKeys(event: KeyboardEvent) {
    const row = event.currentTarget as HTMLButtonElement;
    const list = [...(row.closest('[role="tree"]')?.querySelectorAll<HTMLButtonElement>('[role="treeitem"]') ?? [])];
    const at = list.indexOf(row);
    if (at === -1) return;
    const node = visible[at]?.node;
    let next: number | null = null;
    if (event.key === "ArrowDown") next = Math.min(at + 1, list.length - 1);
    else if (event.key === "ArrowUp") next = Math.max(at - 1, 0);
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = list.length - 1;
    else if (event.key === "ArrowRight" && node?.isDir && !open[node.path]) open[node.path] = true;
    else if (event.key === "ArrowLeft" && node?.isDir && open[node.path]) open[node.path] = false;
    else return;
    event.preventDefault();
    event.stopPropagation();
    if (next !== null) list[next]?.focus();
  }
</script>

<div class="files">
  <div class="search">
    <Icon name="search" size={14} />
    <input
      bind:value={query}
      data-panel-focus
      placeholder={$t("panel.files.search")}
      aria-label={$t("panel.files.search")}
      onkeydown={(event) => {
        event.stopPropagation();
        if (event.key === "Enter") void search();
        if (event.key === "Escape" && (query || searched)) {
          event.preventDefault();
          query = "";
          searched = false;
        }
      }}
    />
    <button
      class="ghost"
      aria-label={$t("common.refresh")}
      title={$t("common.refresh")}
      disabled={treeState === "loading"}
      onclick={() => void load()}
    >
      <Icon name="refresh" size={14} />
    </button>
  </div>

  <div class="browse" class:reading={file !== null || failed !== null}>
    {#if searched && query.trim()}
      {#if matches.length === 0}
        <p class="faint" role="status">{$t("editor.search.none")}</p>
      {/if}
      <ul class="results" aria-label={$t("panel.files.results")}>
        {#each matches as match, index (match.file + ":" + match.line + ":" + index)}
          <li>
            <button class="result" onclick={() => void read(match.file, match.line)}>
              <code>{match.file}:{match.line}</code>
              <span>{match.text}</span>
            </button>
          </li>
        {/each}
      </ul>
      {#if searchTruncated}
        <p class="faint">{$t("editor.search.truncated")}</p>
      {/if}
    {:else if treeState === "loading" && nodes.length === 0}
      <div class="waiting"><Skeleton rows={5} /></div>
    {:else if treeState === "error"}
      <p class="faint" role="status">{$t("panel.files.treeError")}</p>
    {:else}
      <div class="tree" role="tree" aria-label={$t("editor.tree")}>
        {#each visible as { node, depth } (node.path)}
          <button
            class="node"
            role="treeitem"
            aria-selected={node.path === file?.path}
            aria-expanded={node.isDir ? open[node.path] === true : undefined}
            style:padding-left="{8 + depth * 14}px"
            onkeydown={onTreeKeys}
            onclick={() => {
              if (node.isDir) open[node.path] = !open[node.path];
              else void read(node.path);
            }}
          >
            <span class="twist" aria-hidden="true">
              {#if node.isDir}<Icon name={open[node.path] ? "chevronDown" : "chevronRight"} size={12} />{/if}
            </span>
            <span class="name">{node.name}</span>
          </button>
        {/each}
        {#if treeTruncated}
          <p class="faint">{$t("editor.tree.truncated")}</p>
        {/if}
      </div>
    {/if}
  </div>

  {#if failed}
    <p class="failed" role="alert">{$t("editor.readError")} · {failed}</p>
  {:else if file}
    <div class="reader">
      <div class="readerHead">
        <code class="path" title={file.path}><bdi>{file.path}</bdi></code>
        <span class="actions">
          <button class="link" onclick={() => file && onOpenEditor(file.path, file.line ?? undefined)}>
            {$t("panel.files.openEditor")}
          </button>
          <button class="link" onclick={() => void openOutside()}>{$t("editor.openWith")}</button>
        </span>
      </div>
      <!-- Read here, never written: the lines are text, and the focus on them
           is only for scrolling with the keyboard. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="lines" bind:this={reader} role="region" aria-label={file.path} tabindex="0" aria-busy={reading}>
        {#each file.lines as text, at (at)}
          <div class="row" class:target={file.line === at + 1} data-line={at + 1}>
            <span class="number" aria-hidden="true">{at + 1}</span>
            <span class="code">{text || " "}</span>
          </div>
        {/each}
      </div>
      {#if file.total > file.lines.length}
        <p class="faint cut">{$t("panel.files.cut", { n: file.lines.length, total: file.total })}</p>
      {/if}
    </div>
  {:else}
    <p class="faint hint">{$t("panel.files.pick")}</p>
  {/if}
</div>

<style>
  .files {
    flex: 1 1 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .search {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    padding: var(--sp-2) var(--sp-3);
    border-bottom: 1px solid var(--hair);
    color: var(--text-muted);
  }
  .search input {
    flex: 1 1 auto;
    min-width: 0;
    font-size: var(--fs-dense);
  }
  .search button {
    padding: var(--sp-1);
    color: var(--text-muted);
  }
  /* The tree takes the whole tab until a file is read; then it keeps a third
     and the reader takes the rest. */
  .browse {
    flex: 1 1 0;
    min-height: 0;
    overflow: auto;
    padding: var(--sp-1) 0;
  }
  .browse.reading {
    flex: 0 1 34%;
    border-bottom: 1px solid var(--hair);
  }
  .node {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    width: 100%;
    /* The Editor's rows: dense, because a tree is scanned and not read. */
    padding: 3px var(--sp-3);
    background: transparent;
    border: 0;
    border-radius: 0;
    font-size: var(--fs-dense);
    color: var(--text-muted);
    text-align: left;
  }
  .node:hover {
    background: var(--surface-2);
  }
  /* The file being read: a surface and a weight, and `aria-selected`. */
  .node[aria-selected="true"] {
    background: var(--surface);
    color: var(--text);
    font-weight: 500;
  }
  .node:focus-visible {
    outline-offset: -2px;
  }
  .twist {
    flex: none;
    width: 12px;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .results {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .result {
    display: grid;
    gap: 2px;
    width: 100%;
    padding: var(--sp-1) var(--sp-3);
    background: transparent;
    border: 0;
    border-radius: 0;
    text-align: left;
    font-size: var(--fs-dense);
  }
  .result:hover {
    background: var(--surface-2);
  }
  .result:focus-visible {
    outline-offset: -2px;
  }
  .result code {
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
    color: var(--accent);
    overflow-wrap: anywhere;
  }
  .result span {
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .reader {
    flex: 1 1 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .readerHead {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    padding: var(--sp-1) var(--sp-3);
    border-bottom: 1px solid var(--hair);
    background: var(--surface);
    font-size: var(--fs-dense);
  }
  .path {
    flex: 1 1 auto;
    min-width: 0;
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    /* The end of a path says more than its start: it is cut at its
       beginning, and written left to right as it is. */
    direction: rtl;
    text-align: left;
  }
  .path bdi {
    direction: ltr;
  }
  .actions {
    flex: none;
    display: flex;
    gap: var(--sp-3);
    font-size: var(--fs-caption);
    white-space: nowrap;
  }
  .lines {
    flex: 1 1 0;
    min-height: 0;
    overflow: auto;
    padding: var(--sp-1) 0;
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
    line-height: 1.5;
    background: var(--surface);
  }
  .lines:focus-visible {
    outline-offset: -2px;
  }
  .row {
    /* The file is listed whole, and only the rows in view are laid out. */
    content-visibility: auto;
    contain-intrinsic-height: auto 1.5em;
    display: flex;
    gap: var(--sp-2);
    padding-right: var(--sp-3);
  }
  /* The line somebody asked for: a mark at its edge, and its number in the
     text colour. */
  .row.target {
    background: var(--tint-info);
    box-shadow: inset 3px 0 0 var(--info);
  }
  .row.target .number {
    color: var(--text);
  }
  .number {
    flex: none;
    width: 5ch;
    text-align: right;
    color: var(--text-faint);
    user-select: none;
  }
  .code {
    flex: 1 1 auto;
    min-width: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    color: var(--text);
  }
  .waiting {
    padding: var(--sp-2) var(--sp-3);
  }
  .faint {
    margin: 0;
    padding: var(--sp-2) var(--sp-3);
    color: var(--text-faint);
    font-size: var(--fs-dense);
  }
  .cut {
    flex: none;
    border-top: 1px solid var(--hair);
  }
  .hint {
    flex: none;
    border-top: 1px solid var(--hair);
  }
  .failed {
    flex: none;
    margin: 0;
    padding: var(--sp-2) var(--sp-3);
    color: var(--danger);
    font-size: var(--fs-dense);
    overflow-wrap: anywhere;
  }
</style>
