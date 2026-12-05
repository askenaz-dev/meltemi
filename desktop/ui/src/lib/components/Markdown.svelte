<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  // An agent's message, drawn from a tree of data and never from HTML
  // (markdown-que-se-lee design D1). The inline pieces are written without
  // whitespace between them on purpose: here a line break is content.
  import { t } from "../i18n";
  import { parseMarkdown, type Block, type Inline } from "../markdown";
  import Icon from "./Icon.svelte";

  let {
    text,
    flowing = false,
  }: {
    text: string;
    /** Whether the words are still arriving: the cursor marks their edge. */
    flowing?: boolean;
  } = $props();

  const blocks = $derived(parseMarkdown(text));

  /** Whether a link's words are already its address. */
  function says(parts: Inline[], href: string): boolean {
    const [only] = parts;
    return parts.length === 1 && only.kind === "text" && only.text === href;
  }

  /** The block just copied, said on its own button: a notice would move the view. */
  let copied: Block | null = $state.raw(null);
  async function copy(block: Block & { kind: "code" }) {
    try {
      await navigator.clipboard.writeText(block.text);
      copied = block;
      setTimeout(() => (copied = null), 1500);
    } catch {
      // The text is still there to select.
    }
  }
</script>

{#snippet words(parts: Inline[])}{#each parts as part, index (index)}{#if part.kind === "text"}{part.text}{:else if part.kind === "code"}<code>{part.text}</code>{:else if part.kind === "strong"}<strong>{@render words(part.children)}</strong>{:else if part.kind === "em"}<em>{@render words(part.children)}</em>{:else if part.kind === "strike"}<s>{@render words(part.children)}</s>{:else if part.kind === "link"}{@render words(part.children)}{#if !says(part.children, part.href)}<span class="href">{` (${part.href})`}</span>{/if}{/if}{/each}{/snippet}

<!-- A fixed cursor, never a blinking one, which would be a second ambient loop in the
     view (senales-de-vida D4). -->
{#snippet edge(here: boolean)}{#if here}<span class="cursor" aria-hidden="true">▍</span>{/if}{/snippet}

{#snippet drawn(list: Block[], last: boolean)}
  {#each list as block, index (index)}
    {@const here = last && index === list.length - 1}
    {#if block.kind === "paragraph"}
      <p>{@render words(block.children)}{@render edge(here)}</p>
    {:else if block.kind === "heading"}
      <!-- A heading of the message, not of the window: its level is for the eye and
           for whoever reads by headings, below the view's own. -->
      <p class="heading" role="heading" aria-level={Math.min(6, block.level + 2)}>{@render words(block.children)}{@render edge(here)}</p>
    {:else if block.kind === "code"}
      <div class="code">
        <pre><code>{block.text}</code>{@render edge(here)}</pre>
        <button class="ghost" aria-label={$t("md.copy")} title={$t("md.copy")} onclick={() => void copy(block)}>
          {#if copied === block}<span aria-hidden="true">✓</span>{:else}<Icon name="copy" size={12} />{/if}
        </button>
      </div>
    {:else if block.kind === "list"}
      <svelte:element this={block.start === null ? "ul" : "ol"} start={block.start ?? undefined}>
        {#each block.items as item, at (at)}
          <li>{@render drawn(item, here && at === block.items.length - 1)}</li>
        {/each}
      </svelte:element>
    {:else if block.kind === "quote"}
      <blockquote>{@render drawn(block.children, here)}</blockquote>
    {:else if block.kind === "table"}
      <div class="table">
        <table>
          <thead>
            <tr>{#each block.head as cell, at (at)}<th scope="col">{@render words(cell)}</th>{/each}</tr>
          </thead>
          <tbody>
            {#each block.rows as row, line (line)}
              <tr>{#each row as cell, at (at)}<td>{@render words(cell)}</td>{/each}</tr>
            {/each}
          </tbody>
        </table>
        {@render edge(here)}
      </div>
    {:else}
      <hr />
    {/if}
  {/each}
{/snippet}

<div class="md">{@render drawn(blocks, flowing)}</div>

<style>
  .md {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--sp-2);
    width: 100%;
  }
  p {
    margin: 0;
    /* The agent's own line breaks, without its indentation. */
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
  .heading {
    font-weight: 600;
  }
  code {
    font-family: var(--font-mono);
    font-size: 0.92em;
  }
  p code,
  td code,
  th code {
    background: var(--surface);
    border-radius: var(--radius-control);
    padding: 0 3px;
  }
  .code {
    position: relative;
  }
  pre {
    margin: 0;
    padding: var(--sp-2) var(--sp-3);
    overflow-x: auto;
    background: var(--surface);
    border: 1px solid var(--hair);
    border-radius: var(--radius-control);
    font-size: var(--fs-dense);
  }
  .code button {
    position: absolute;
    top: 2px;
    right: 2px;
    padding: 2px 4px;
    background: var(--surface);
    color: var(--text-faint);
  }
  ul,
  ol {
    margin: 0;
    padding-left: var(--sp-6);
  }
  li {
    padding-left: 2px;
  }
  blockquote {
    display: grid;
    gap: var(--sp-2);
    margin: 0;
    padding-left: var(--sp-3);
    border-left: 2px solid var(--border);
    color: var(--text-muted);
  }
  .table {
    overflow-x: auto;
  }
  table {
    border-collapse: collapse;
    font-size: var(--fs-dense);
  }
  th,
  td {
    padding: 2px var(--sp-2);
    border: 1px solid var(--hair);
    text-align: left;
    vertical-align: top;
  }
  hr {
    width: 100%;
    margin: 0;
    border: 0;
    border-top: 1px solid var(--hair);
  }
  .href {
    color: var(--text-faint);
    font-size: var(--fs-caption);
  }
  .cursor {
    color: var(--text-faint);
    margin-left: 1px;
  }
</style>
