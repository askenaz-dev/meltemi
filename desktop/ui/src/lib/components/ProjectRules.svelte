<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The rules a project brings in its own file, and what a person does with them
  on this machine (reglas-de-un-repositorio-ajeno, design "Pantallas"): those
  that wait, those accepted here, the restrictions that always govern, and the
  accepted ones the file no longer has.

  What is accepted is what was shown: every change travels with the
  fingerprint of the listing on screen, and when the daemon says the file
  changed since, the listing is read again and nothing figures as accepted.
  Nothing here animates.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { t } from "../i18n";
  import { projectName } from "../tree";
  import {
    broadWaiting,
    rowsIn,
    ruleSentence,
    ruleWords,
    rulesChanged,
    type ProjectRuleRow,
    type ProjectRules,
    type RulesAction,
  } from "../project-rules";
  import { acceptRules, projectRules, pushNotice, type PermissionRule } from "../stores";
  import ConfirmDialog from "./ConfirmDialog.svelte";

  let {
    projectRoot,
    focus = false,
  }: {
    projectRoot: string;
    /** Puts the keyboard on the section when it opens: somebody asked to review it. */
    focus?: boolean;
  } = $props();

  let listing = $state<ProjectRules | null>(null);
  let failed = $state(false);
  let busy = $state(false);
  let reviewing = $state(false);
  let changed = $state(false);
  let confirming = $state(false);
  let heading: HTMLHeadingElement | undefined = $state();

  const name = $derived(projectName(projectRoot));
  const waiting = $derived(rowsIn(listing, "waiting"));
  const accepted = $derived(rowsIn(listing, "accepted"));
  const restrictions = $derived(rowsIn(listing, "restriction"));
  const broad = $derived(broadWaiting(listing));
  const shown = $derived(
    listing !== null && (listing.rules.length > 0 || listing.gone.length > 0),
  );
  /** The file, from the project's root, with `/`. */
  const file = $derived(".meltemi/permissions.toml");

  async function read(): Promise<void> {
    const asked = projectRoot;
    try {
      const read = await projectRules(asked);
      if (asked !== projectRoot) return;
      listing = read;
      failed = false;
    } catch {
      if (asked === projectRoot) failed = true;
    }
  }

  $effect(() => {
    void projectRoot;
    listing = null;
    reviewing = false;
    changed = false;
    void read();
  });

  $effect(() => {
    if (focus && shown) void tick().then(() => heading?.focus());
  });

  async function act(action: RulesAction, rules?: PermissionRule[]): Promise<void> {
    if (!listing || busy) return;
    busy = true;
    changed = false;
    try {
      const said = await acceptRules(projectRoot, listing.fingerprint, action, rules);
      listing = said.listing;
      if (rowsIn(said.listing, "waiting").length === 0) reviewing = false;
      const n = said.accepted.length;
      if (action === "accept" && n > 0) {
        pushNotice($t("rules.done.accepted", { n, project: name }), "info");
      } else if (action === "leave") {
        pushNotice($t("rules.done.left", { project: name }), "info");
      } else if (action === "withdraw") {
        pushNotice($t("rules.done.withdrawn", { project: name }), "info");
      }
    } catch (raw) {
      if (rulesChanged(raw)) {
        // What was on screen is not what the file says: read it again, and
        // say so where the person is looking.
        changed = true;
        reviewing = false;
        await read();
      } else {
        const e = raw as { message?: string; detail?: string | null };
        pushNotice(`${$t("common.error")}: ${e?.detail ?? e?.message ?? String(raw)}`, "danger");
      }
    } finally {
      busy = false;
    }
  }

  /** "Accept all": a rule that names nothing is named before anything happens. */
  function acceptAll(): void {
    if (broad.length > 0) confirming = true;
    else void act("accept");
  }

  function confirmMessage(): string {
    const lines = [$t("rules.confirm.body")];
    for (const row of broad) {
      lines.push($t("rules.confirm.broad", { rule: ruleSentence(row.rule, $t) }));
    }
    return lines.join(" ");
  }

  const acceptLabel = $derived(
    waiting.length === 1 ? $t("rules.acceptTheOne") : $t("rules.acceptAll", { n: waiting.length }),
  );
</script>

{#snippet said(row: ProjectRuleRow | { rule: PermissionRule; broad?: boolean })}
  {@const words = ruleWords(row.rule)}
  <span class="said">
    {#if row.broad}<span class="mark" aria-hidden="true">!</span>{/if}
    {$t(words.lead, { tool: words.tool ?? "" })}
    {#if words.before}{$t(words.before)}{/if}
    {#if words.code !== undefined}<code>{words.code}</code>{/if}
    {#if words.after}{$t(words.after)}{/if}
    {#if row.broad}<span class="broad">— {$t("rules.broad")}</span>{/if}
  </span>
{/snippet}

{#if failed}
  <section class="rules" aria-label={$t("rules.title", { project: name })}>
    <p class="quiet" role="status">{$t("rules.failed")}</p>
  </section>
{:else if shown && listing}
  <section class="rules" aria-labelledby={`rules-${listing.fingerprint}`}>
    <header>
      <h3 id={`rules-${listing.fingerprint}`} bind:this={heading} tabindex="-1">
        {$t("rules.title", { project: name })}
      </h3>
      <code class="file" title={listing.file}>{file}</code>
    </header>

    {#if changed}
      <p class="changed" role="alert">{$t("rules.changed")}</p>
    {/if}

    {#if listing.diagnostics && listing.diagnostics.length > 0}
      <div class="diagnostics" role="status">
        <p>{$t("rules.unreadable")}</p>
        <ul>
          {#each listing.diagnostics as line, at (at)}<li><code>{line}</code></li>{/each}
        </ul>
      </div>
    {/if}

    {#if waiting.length > 0}
      <div class="group">
        <h4>{$t("rules.waiting", { n: waiting.length })}</h4>
        <ul>
          {#each waiting as row (row.number)}
            <li class:wide={row.broad}>
              {@render said(row)}
              {#if row.new}<span class="pill">{$t("rules.new")}</span>{/if}
              {#if reviewing}
                <span class="one">
                  <button disabled={busy} onclick={() => void act("accept", [row.rule])}>{$t("rules.accept")}</button>
                  <button disabled={busy} onclick={() => void act("leave", [row.rule])}>{$t("rules.leave")}</button>
                </span>
              {/if}
            </li>
          {/each}
        </ul>
        <p class="exits">
          <button class="primary" disabled={busy} onclick={acceptAll}>{acceptLabel}</button>
          {#if !reviewing && waiting.length > 1}
            <button disabled={busy} onclick={() => (reviewing = true)}>{$t("rules.review")}</button>
          {/if}
          <button disabled={busy} onclick={() => void act("leave")}>{$t("rules.leaveAll")}</button>
        </p>
      </div>
    {/if}

    {#if accepted.length > 0}
      <div class="group">
        <h4>{$t("rules.accepted", { n: accepted.length })}</h4>
        <ul>
          {#each accepted as row (row.number)}
            <li class:wide={row.broad}>
              {@render said(row)}
              <span class="one">
                <button disabled={busy} onclick={() => void act("withdraw", [row.rule])}>{$t("rules.withdraw")}</button>
              </span>
            </li>
          {/each}
        </ul>
      </div>
    {/if}

    {#if restrictions.length > 0}
      <div class="group">
        <h4>{$t("rules.restrictions", { n: restrictions.length })} <small>· {$t("rules.restrictions.hint")}</small></h4>
        <ul>
          {#each restrictions as row (row.number)}
            <li>{@render said(row)}</li>
          {/each}
        </ul>
      </div>
    {/if}

    {#if listing.gone.length > 0}
      <div class="group">
        <h4>{$t("rules.gone", { n: listing.gone.length })} <small>· {$t("rules.gone.hint")}</small></h4>
        <ul>
          {#each listing.gone as gone, at (at)}
            <li class="gone">{@render said(gone)}</li>
          {/each}
        </ul>
      </div>
    {/if}

    <p class="note">{$t("rules.note")}</p>
  </section>
{/if}

{#if confirming}
  <ConfirmDialog
    title={$t("rules.confirm.title", { n: waiting.length, project: name })}
    message={confirmMessage()}
    confirmLabel={$t("rules.accept")}
    onConfirm={() => {
      confirming = false;
      void act("accept");
    }}
    onCancel={() => (confirming = false)}
  />
{/if}

<style>
  .rules {
    background: var(--surface);
    border: 1px solid var(--hair);
    border-radius: var(--radius-panel);
    padding: var(--panel-pad);
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--sp-3);
    overflow-wrap: anywhere;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--sp-1) var(--sp-3);
  }
  h3 {
    margin: 0;
    font-size: 1rem;
  }
  h4 {
    margin: 0 0 var(--sp-1);
    font-size: var(--fs-dense);
    font-weight: 600;
  }
  h4 small {
    font-weight: 400;
    color: var(--text-muted);
  }
  .file {
    color: var(--text-faint);
    font-size: var(--fs-caption);
  }
  code {
    font-family: var(--font-mono);
    font-size: 0.95em;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: var(--sp-1);
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--sp-1) var(--sp-2);
    min-height: var(--row-h);
    padding: 0 var(--sp-2);
    border-left: 3px solid transparent;
  }
  /* A rule that names nothing: the mark, the tone and its sentence, never the
     colour alone. */
  li.wide {
    border-left-color: var(--warn);
    background: var(--tint-warn);
    border-radius: var(--radius-control);
  }
  .said {
    flex: 1 1 18rem;
    min-width: 0;
  }
  .mark {
    font-weight: 700;
    color: var(--warn);
    margin-right: var(--sp-1);
  }
  .broad {
    color: var(--warn);
  }
  li.gone .said {
    color: var(--text-muted);
  }
  .one {
    display: inline-flex;
    gap: var(--sp-1);
  }
  .one button {
    min-height: 32px;
  }
  .exits {
    display: flex;
    flex-wrap: wrap;
    gap: var(--sp-2);
    margin: var(--sp-2) 0 0;
  }
  .changed {
    margin: 0;
    padding: var(--sp-2);
    border-left: 3px solid var(--warn);
    background: var(--tint-warn);
    border-radius: var(--radius-control);
  }
  .diagnostics p {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  .diagnostics li {
    min-height: 0;
    font-size: var(--fs-caption);
  }
  .note,
  .quiet {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  .rules,
  .rules :global(*) {
    transition: none !important;
  }
</style>
