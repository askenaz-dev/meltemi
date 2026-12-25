<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  One permission request: what it would do, and the answers to it. The same
  component in the conversation, the tray and the companion, so a person learns
  one thing (permisos-sin-ruido D8, D9).

  Nothing here animates and nothing moves on its own: the only change of layout
  is the one the person asks for, by opening "always".
-->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { t } from "../i18n";
  import type { MessageKey } from "../messages";
  import {
    agentMemories,
    askTitle,
    choices,
    isInternal,
    isQuestion,
    lineTone,
    READABLE_MS,
    reachOf,
    remembered,
    type Choice,
    type Reach,
  } from "../permission-ask";
  import { inWords, optionWord, persists } from "../permission-words";
  import { waitsOnARule } from "../project-rules";
  import { dismissedModes, dismissMode, type PendingPermission, type PermissionRule } from "../stores";

  let {
    item,
    who,
    busy = false,
    touch = false,
    autofocus = false,
    onDecide,
    onMode,
    onFree,
    onReviewRules,
  }: {
    item: PendingPermission;
    /** The agent, as the person knows it. */
    who: string;
    busy?: boolean;
    /** The companion: controls a thumb can hit. */
    touch?: boolean;
    /** Marks the first answer as the one to focus when its view opens. */
    autofocus?: boolean;
    onDecide: (optionId: string, rule?: PermissionRule) => void;
    /** Takes the mode the request offers. */
    onMode?: (mode: NonNullable<PendingPermission["offeredMode"]>) => void;
    /** Stops the turn to say something else. */
    onFree?: () => void;
    /**
     * Opens the rules the project brings. Never on the companion: rules are
     * accepted on the computer, with the file at hand (design D7).
     */
    onReviewRules?: () => void;
  } = $props();

  let host: HTMLDivElement | undefined = $state();
  let remembering = $state(false);
  let reachAt = $state(0);
  let where: "session" | "project" = $state("project");
  let shownAt = 0;

  // Keyed on the request: a repaint of the same one moves nothing, and a new one
  // never arrives half answered.
  $effect.pre(() => {
    void item.requestId;
    untrack(() => {
      remembering = false;
      shownAt = performance.now();
    });
  });

  const question = $derived(isQuestion(item));
  const internal = $derived(isInternal(item));
  /** A rule of the project would have granted it, had somebody accepted it here. */
  const waits = $derived(waitsOnARule(item));
  const answers = $derived(choices(item));
  const memories = $derived(agentMemories(item));
  const reaches = $derived(remembered(item));
  const chosen = $derived(reaches[Math.min(reachAt, reaches.length - 1)]);
  const allow = $derived(item.options.find((option) => option.kind === "allow_once"));
  const rule = $derived(chosen?.[where] ?? chosen?.session ?? chosen?.project);
  const offered = $derived(
    onMode && item.offeredMode && !$dismissedModes.has(item.sessionId) ? item.offeredMode : null,
  );

  /** A request that has just appeared has not been read yet. */
  const readable = () => performance.now() - shownAt >= READABLE_MS;

  function answer(choice: Choice) {
    if (busy || !readable()) return;
    if (choice.act === "always") void remember();
    else onDecide(choice.option.optionId, choice.act === "session" ? choice.rule : undefined);
  }

  async function remember() {
    reachAt = 0;
    where = reaches[0]?.project ? "project" : "session";
    remembering = true;
    await tick();
    host?.querySelector<HTMLElement>(".always input, .always button")?.focus();
  }

  async function back() {
    remembering = false;
    await tick();
    focusFirst();
  }

  /** Puts the keyboard on the first answer. */
  export function focusFirst() {
    host?.querySelector<HTMLButtonElement>(".answers button:not(:disabled)")?.focus();
  }

  /**
   * Answers with a key, with the focus on the request: a digit picks, the arrows
   * walk, Escape goes back. Only there — everywhere else the digits are the
   * shell's own, and a key meant to change the view must not allow a command.
   */
  function onkeydown(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    if (remembering) {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      void back();
      return;
    }
    const forward = event.key === "ArrowDown" || event.key === "ArrowRight";
    if (forward || event.key === "ArrowUp" || event.key === "ArrowLeft") {
      const buttons = [...(host?.querySelectorAll<HTMLButtonElement>(".answers button") ?? [])];
      const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
      if (at === -1) return;
      event.preventDefault();
      buttons[(at + (forward ? 1 : -1) + buttons.length) % buttons.length].focus();
      return;
    }
    if (!/^[1-9]$/.test(event.key)) return;
    // Handled even when it picks nothing: it was pressed on the request.
    event.preventDefault();
    const choice = answers[Number(event.key) - 1];
    if (choice) answer(choice);
  }

  const titleOf = $derived(question ? item.summary : $t(askTitle(item), { who }));

  function reachWords(reach: Reach): MessageKey {
    if (reach.kind === "command") return reach.wider ? "ask.reach.prefix" : "ask.reach.command";
    return reach.kind === "folder" ? "ask.reach.folder" : "ask.reach.file";
  }
</script>

<!-- The group handles the keys of the buttons inside it. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="ask" class:touch bind:this={host} role="group" aria-label={titleOf} {onkeydown}>
  <p class="title">{titleOf}</p>
  {#if !question}
    {#if item.command}
      <pre class="command"><code>{item.command}</code></pre>
    {:else}
      <p class="target"><code>{item.path ?? item.summary}</code></p>
    {/if}
    {#each item.morePaths ?? [] as path, at (at)}
      <p class="target"><code>{path}</code></p>
    {/each}
    {#if item.preview}
      <div class="change" role="figure" aria-label={$t("ask.change")}>
        {#each item.preview.lines as line, at (at)}
          <span class={lineTone(line)}>{line}</span>
        {/each}
        {#if item.preview.omittedLines > 0}
          <span class="more">{$t("ask.more", { n: item.preview.omittedLines })}</span>
        {/if}
      </div>
    {/if}
    {#if item.governs}
      <p class="governs"><span aria-hidden="true">▲</span> {$t("ask.governs")}</p>
    {/if}
    {#if internal}
      <!-- Why it is asked about at all is the session's: what it is, is said. -->
      <p class="internal">{$t("ask.internal.what")}</p>
    {/if}
    {#if waits}
      <!-- The daemon's word on the waiting entry: why a person is asked what a
           teammate with the same repository is not. -->
      <p class="waits">
        <span>{$t("rules.ask.waiting")}{touch ? ` ${$t("rules.ask.phone")}` : ""}</span>
        {#if onReviewRules && !touch}
          <button class="link" onclick={() => onReviewRules?.()}>{$t("rules.ask.review")}</button>
        {/if}
      </p>
    {/if}
  {/if}

  {#if remembering}
    <div class="always" aria-busy={busy}>
      {#if chosen && allow}
        <div class="picks">
          <fieldset disabled={busy}>
            <legend>{$t("ask.always.what")}</legend>
            {#each reaches as one, at (`${one.reach.text}\n${one.reach.wider}`)}
              <label>
                <input type="radio" name={`reach-${item.requestId}`} value={at} bind:group={reachAt} />
                <span>{$t(reachWords(one.reach))} <code>{one.reach.text}</code>
                  {#if one.reach.kind === "command" && one.reach.wider}<small>{$t("ask.reach.chained")}</small>{/if}
                </span>
              </label>
            {/each}
          </fieldset>
          <fieldset disabled={busy}>
            <legend>{$t("ask.always.where")}</legend>
            {#if chosen.session}
              <label>
                <input type="radio" name={`where-${item.requestId}`} value="session" bind:group={where} />
                <span>{$t("ask.where.session")}<small>{$t("ask.where.session.hint")}</small></span>
              </label>
            {/if}
            {#if chosen.project}
              <label>
                <input type="radio" name={`where-${item.requestId}`} value="project" bind:group={where} />
                <span>{$t("ask.where.project")}
                  <small>{$t("ask.where.project.hint")} <code>.meltemi/permissions.toml</code></small>
                </span>
              </label>
            {/if}
          </fieldset>
        </div>
      {/if}
      <div class="answers">
        {#if rule && allow}
          {@const optionId = allow.optionId}
          <button class="primary" disabled={busy} onclick={() => onDecide(optionId, rule)}>
            {$t(rule.scope === "project" ? "ask.save" : "ask.saveSession")}
          </button>
        {/if}
        {#each memories as option (option.optionId)}
          <button disabled={busy} onclick={() => onDecide(option.optionId)}>
            <span>{inWords($t, optionWord(option), option.name)}
              <small>{persists(option) ? `${$t("mobile.permissions.persistent")}. ` : ""}{$t("ask.agentRemembers", { who })}</small>
            </span>
          </button>
        {/each}
        <button disabled={busy} onclick={() => void back()}>{$t("ask.back")}</button>
      </div>
    </div>
  {:else}
    <div class="answers" aria-busy={busy}>
      {#each answers as choice, at (at)}
        <button
          class:primary={at === 0 && !question}
          data-autofocus={autofocus && at === 0 ? "true" : undefined}
          disabled={busy}
          onclick={() => answer(choice)}
        >
          {#if !touch}<span class="key" aria-hidden="true">{at + 1}</span>{/if}
          {#if choice.act === "option"}
            <span>{inWords($t, optionWord(choice.option), choice.option.name)}
              {#if persists(choice.option)}<small>{$t("mobile.permissions.persistent")}</small>{/if}
            </span>
          {:else if choice.act === "always"}
            <span>{$t("ask.always")}</span>
          {:else}
            {@const reach = reachOf(choice.rule)}
            <span>
              {#if reach.kind === "command" && !reach.wider}
                {$t("ask.session.command")}
              {:else}
                {$t("ask.session.allow")} <code>{reach.text}</code> {$t("ask.session.until")}
              {/if}
            </span>
          {/if}
        </button>
      {/each}
      {#if onFree}
        <button class="free" onclick={() => onFree?.()}>{$t("ask.free")}</button>
      {/if}
    </div>
  {/if}

  {#if offered && !remembering}
    {@const mode = offered}
    <p class="offer">
      <span>{$t(mode === "semi" ? "ask.offer.semi" : "ask.offer.autonomous")}</span>
      <button disabled={busy} onclick={() => onMode?.(mode)}>
        {$t(mode === "semi" ? "ask.offer.semi.take" : "ask.offer.autonomous.take")}
      </button>
      <button class="quiet" onclick={() => dismissMode(item.sessionId)}>{$t("ask.offer.dismiss")}</button>
    </p>
  {/if}
</div>

<style>
  .ask {
    display: grid;
    /* A long command or path wraps inside; it never widens the column. */
    grid-template-columns: minmax(0, 1fr);
    gap: var(--sp-2);
  }
  .title {
    margin: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .target {
    margin: 0;
    overflow-wrap: anywhere;
  }
  code {
    font-family: var(--font-mono);
    font-size: 0.95em;
  }
  .command,
  .change {
    margin: 0;
    padding: var(--sp-2);
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
    line-height: 1.5;
    background: var(--bg);
    border: 1px solid var(--hair);
    border-radius: var(--radius-control);
    /* Its own scroll, bounded: a long change never pushes the answers away. */
    max-height: 11rem;
    overflow: auto;
    overflow-wrap: anywhere;
  }
  /* On the text alone: on the box it would draw the markup's own line breaks. */
  .command,
  .change span {
    white-space: pre-wrap;
  }
  .change span {
    display: block;
    color: var(--text-muted);
    min-height: 1.5em;
  }
  .change .added {
    color: var(--ok);
  }
  .change .removed {
    color: var(--danger);
  }
  .change .file {
    color: var(--text);
  }
  .change .more {
    font-family: var(--font-ui);
    color: var(--text-faint);
  }
  .governs {
    margin: 0;
    color: var(--warn);
    font-size: var(--fs-caption);
  }
  .internal {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-caption);
    overflow-wrap: anywhere;
  }
  .waits {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--sp-1) var(--sp-2);
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-caption);
    overflow-wrap: anywhere;
  }
  .waits .link {
    background: none;
    border-color: transparent;
    color: var(--accent);
    font-size: inherit;
    padding: 0 var(--sp-1);
    min-height: 26px;
  }
  .answers {
    display: flex;
    flex-wrap: wrap;
    gap: var(--sp-2);
    align-items: center;
  }
  .answers button {
    display: inline-flex;
    align-items: center;
    gap: var(--sp-2);
    min-height: 34px;
    max-width: 100%;
    text-align: left;
    overflow-wrap: anywhere;
  }
  .answers small,
  .picks small {
    display: block;
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  .key {
    min-width: 1.4em;
    text-align: center;
    font-size: var(--fs-caption);
    font-variant-numeric: tabular-nums;
    border: 1px solid currentColor;
    border-radius: 4px;
    opacity: 0.75;
  }
  .answers .free {
    background: none;
    border-color: transparent;
    color: var(--accent);
  }
  .picks {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(15rem, 100%), 1fr));
    gap: var(--sp-3);
  }
  .always {
    display: grid;
    gap: var(--sp-2);
  }
  fieldset {
    border: 0;
    margin: 0;
    padding: 0;
    display: grid;
    align-content: start;
    gap: var(--sp-1);
    min-width: 0;
  }
  legend {
    padding: 0 0 var(--sp-1);
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  label {
    display: flex;
    align-items: baseline;
    gap: var(--sp-2);
    min-width: 0;
    cursor: pointer;
  }
  label span {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  label input {
    width: auto;
    flex: none;
    margin: 0;
  }
  .offer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--sp-1) var(--sp-2);
    margin: 0;
    padding-top: var(--sp-2);
    border-top: 1px solid var(--hair);
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  .offer button {
    background: none;
    border-color: transparent;
    color: var(--accent);
    font-size: inherit;
    padding-inline: var(--sp-1);
  }
  .offer .quiet {
    color: var(--text-muted);
  }
  /* A thumb: 48 px tall, 8 px apart, one under the other. */
  .touch .answers {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
  }
  .touch .answers button,
  .touch .offer button {
    min-height: 48px;
    justify-content: center;
    text-align: center;
  }
  .touch label {
    min-height: 48px;
    align-items: center;
  }
  .ask,
  .ask :global(*) {
    transition: none !important;
  }
</style>
