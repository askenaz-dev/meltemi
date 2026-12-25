<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  What writing into a paused conversation will do, said before anything is
  sent (conversacion-que-continua D5, Pantallas). The daemon declares it — to
  resume, to try again, or to continue with a report — and this only says it:
  it decides nothing of its own. The field stays where it is, below; this is
  the sentence above it, the ways out a case has, and the autonomy the next
  stretch starts under. The desktop and the phone draw the same component; on
  the phone the report is read and never edited, every control is a touch
  target, and raising the autonomy takes a second tap.
-->
<script lang="ts">
  import { t } from "../i18n";
  import type { MessageKey } from "../messages";
  import { AUTONOMY_MODES, type ListedMode, type SessionInfo } from "../stores";
  import { conversations, handoffReport, type HandoffReport } from "../conversation-store";
  import { conversationIdOf } from "../conversations";
  import { failureKey, failureOf, lowerFirst } from "../failure-words";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import FailureNote from "./FailureNote.svelte";
  import HandoffDialog from "./HandoffDialog.svelte";

  let {
    session,
    agent,
    mode = $bindable(),
    handoff = $bindable(),
    configMissing = null,
    canRetry = false,
    phone = false,
    onRetry,
    onContinueWithReport,
    onSendWithout,
    onNewConversation,
  }: {
    /** The conversation's row: its last stretch, with the pause. */
    session: SessionInfo;
    agent: string;
    /** The autonomy chosen for the next stretch; `undefined` keeps the one it had. */
    mode: ListedMode | undefined;
    /** The report as the person left it; `undefined` lets the daemon decide, "" sends none. */
    handoff: string | undefined;
    /** The configuration the daemon said is gone, by name. */
    configMissing?: string | null;
    /** Whether there is an instruction to send again without writing it. */
    canRetry?: boolean;
    phone?: boolean;
    onRetry: () => void;
    onContinueWithReport: (report: string) => void;
    /** The phone sends without the report with a button of its own. */
    onSendWithout?: () => void;
    onNewConversation?: (report: string) => void;
  } = $props();

  const pause = $derived(session.pause);
  const continuation = $derived(pause?.continuation ?? "resume");
  // A start that failed after a stretch that did open: the load was refused.
  // Meltemi cannot tell a passing failure from a conversation the CLI no longer
  // has, so both ways out are offered (D5).
  const refusedLoad = $derived(continuation === "resume" && pause?.reason === "start_failed");
  const failure = $derived(pause?.failed ? failureOf({ phase: pause.phase, cause: pause.cause }) : null);
  const cause = $derived(failure ? lowerFirst($t(failureKey(failure) as MessageKey)) : "");
  const info = $derived($conversations.find((one) => one.conversationId === conversationIdOf(session)));
  /** What the next stretch starts under when nobody chooses: never `full`. */
  const kept = $derived<ListedMode | null>(
    info?.mode && info.mode !== "full" ? info.mode : session.mode && session.mode !== "full" ? session.mode : null,
  );
  const next = $derived(mode === undefined ? kept : mode);
  const RANK: Record<ListedMode, number> = { manual: 0, semi: 1, autonomous: 2 };

  let report: HandoffReport | null = $state(null);
  let reportError: string | null = $state(null);
  let reading = $state(false);
  let raising: ListedMode | null = $state(null);
  let armed: ListedMode | null = $state(null);

  // The report is read when it is what writing will send, or one of the ways
  // out: reading it opens nothing and launches nothing.
  $effect(() => {
    if (continuation !== "handoff" && !refusedLoad && !configMissing) return;
    const id = conversationIdOf(session);
    let cancelled = false;
    reportError = null;
    void handoffReport(id, session.projectRoot)
      .then((read) => {
        if (!cancelled) report = read;
      })
      .catch((error: { message?: string }) => {
        if (!cancelled) reportError = error?.message ?? String(error);
      });
    return () => {
      cancelled = true;
    };
  });

  /** Lowering never asks; raising is confirmed, as with a live session. */
  function choose(value: ListedMode) {
    const from = next === null ? 0 : RANK[next];
    if (RANK[value] <= from) {
      mode = value;
      armed = null;
      return;
    }
    if (phone) {
      if (armed === value) {
        mode = value;
        armed = null;
      } else {
        armed = value;
      }
      return;
    }
    raising = value;
  }

  function continueWithReport() {
    if (report) onContinueWithReport(handoff ?? report.report);
  }
</script>

<div class="pauseNote" class:phone aria-live="polite" data-continuation={configMissing ? "config" : refusedLoad ? "refused" : continuation}>
  {#if configMissing}
    <p class="sentence">{$t("compose.config", { name: configMissing })}</p>
    {#if onNewConversation}
      <div class="ways">
        <button class="ghost" disabled={!report} onclick={() => report && onNewConversation?.(report.report)}>
          {$t("compose.config.button")}
        </button>
      </div>
    {/if}
  {:else if continuation === "none"}
    <p class="sentence">{$t("compose.flow")}</p>
  {:else if refusedLoad}
    <p class="sentence"><span class="glyph" aria-hidden="true">▲</span> {$t("compose.refused", { cause })}</p>
    <div class="ways">
      <button class="ghost" disabled={!canRetry} onclick={onRetry}>{$t("compose.retry.button")}</button>
      <button class="ghost" disabled={!report} onclick={continueWithReport}>{$t("compose.handoff.button")}</button>
      {#if failure}<FailureNote {failure} {agent} headless short={phone} />{/if}
    </div>
  {:else if continuation === "retry"}
    <p class="sentence">
      <span class="glyph" aria-hidden="true">▲</span>
      {$t(pause && pause.unsent > 0 ? "compose.retry" : "compose.retry.plain", { agent, cause: cause || lowerFirst($t("fail.class.unknown")) })}
    </p>
    <div class="ways">
      <button class="ghost" disabled={!canRetry} onclick={onRetry}>{$t("compose.retry.button")}</button>
      {#if failure}<FailureNote {failure} {agent} headless short={phone} />{/if}
    </div>
  {:else if continuation === "handoff"}
    <p class="sentence">{$t("compose.handoff", { agent })}</p>
    <div class="ways">
      <button class="link" disabled={!report} onclick={() => (reading = true)}>
        {report ? $t("compose.handoff.see", { n: report.lines }) : $t("compose.handoff.seePlain")}
      </button>
      {#if phone && onSendWithout}
        <button class="ghost" onclick={onSendWithout}>{$t("report.without")}</button>
      {/if}
      {#if handoff === ""}
        <span class="faint">{$t("report.none")}</span>
      {:else if handoff !== undefined}
        <span class="faint">{$t("report.edited")}</span>
      {/if}
    </div>
  {:else}
    <p class="sentence">{$t("compose.resume", { agent })}</p>
  {/if}
  {#if reportError}
    <p class="faint" role="alert">{$t("report.failed", { error: reportError })}</p>
  {/if}

  {#if continuation !== "none" && !configMissing}
    <!-- The autonomy is still visible and still chosen in the pause, and it
         governs from the first request of the next stretch (D8). -->
    <div class="mode">
      <span class="modeSaid">
        {next ? $t("compose.mode", { mode: $t(`mode.${next}` as MessageKey) }) : $t("compose.mode.none")}
      </span>
      <select
        aria-label={$t("compose.mode.label")}
        value={next ?? ""}
        onchange={(event) => {
          const value = event.currentTarget.value as ListedMode;
          event.currentTarget.value = next ?? "";
          choose(value);
        }}
      >
        {#if next === null}<option value="" disabled>{$t("compose.mode.label")}</option>{/if}
        {#each AUTONOMY_MODES as option (option)}
          <option value={option}>{$t(`mode.${option}` as MessageKey)}</option>
        {/each}
      </select>
      {#if armed}
        <button class="ghost again" onclick={() => armed && choose(armed)}>
          {$t("compose.mode.again", { mode: $t(`mode.${armed}` as MessageKey) })}
        </button>
      {/if}
    </div>
  {/if}
</div>

{#if reading && report}
  <HandoffDialog report={report.report} bind:value={handoff} readOnly={phone} onClose={() => (reading = false)} />
{/if}

{#if raising}
  {@const target = raising}
  <ConfirmDialog
    title={$t("compose.mode.label")}
    message={$t("compose.mode.raise", { agent, hint: $t(`mode.${target}.hint` as MessageKey) })}
    confirmLabel={$t(`mode.${target}` as MessageKey)}
    onConfirm={() => {
      mode = target;
      raising = null;
    }}
    onCancel={() => (raising = null)}
  />
{/if}

<style>
  .pauseNote {
    display: grid;
    gap: var(--sp-1);
    padding: var(--sp-2) var(--sp-3) 0;
    font-size: var(--fs-caption);
    color: var(--text-muted);
  }
  .sentence {
    margin: 0;
    color: var(--text);
  }
  .glyph {
    color: var(--danger);
  }
  .ways,
  .mode {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--sp-2);
  }
  .mode select {
    color: var(--text);
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    padding: var(--sp-1);
    font: inherit;
  }
  .faint {
    color: var(--text-faint);
  }
  /* On the phone every control is a touch target, with room between them. */
  .phone {
    padding: 0;
  }
  .phone .ways,
  .phone .mode {
    gap: var(--sp-2);
  }
  .phone button,
  .phone select {
    min-height: var(--touch-min);
  }
</style>
