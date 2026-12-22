<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The autonomy of a live session, from the phone (permisos-sin-ruido D7).
  Asking for more questions is immediate; letting more through is said first and
  confirmed, because a thumb in a pocket also taps.

  The mode that stops asking is the last entry. It opens the whole warning, and
  the yes takes a second press on a control that names the mode. Leaving it is
  immediate, like every way of being asked more (modo-sin-preguntas D9).
-->
<script lang="ts">
  import { t } from "../i18n";
  import type { MessageKey } from "../messages";
  import { deniesIn, reachWords, type AutonomyUntil } from "../full-mode";
  import {
    AUTONOMY_MODES,
    enterFull,
    restorePointOf,
    sessionGoverning,
    setAutonomy,
    type ListedMode,
    type SessionGoverning,
    type SessionInfo,
  } from "../stores";
  import FullModeDialog from "./FullModeDialog.svelte";
  import Icon from "./Icon.svelte";

  let { session, who, onError }: {
    session: SessionInfo;
    who: string;
    onError: (raw: unknown) => void;
  } = $props();

  type Choice = ListedMode | null;
  /** From the one that asks most to the one that asks least. */
  const CHOICES: Choice[] = [AUTONOMY_MODES[0], null, ...AUTONOMY_MODES.slice(1)];
  const named = (one: Choice) => $t(`mode.${one ?? "none"}` as MessageKey);

  let confirming: { mode: Choice } | null = $state(null);
  let busy = $state(false);
  let governing = $state<SessionGoverning | null>(null);
  /** The warning that is open, with what it says: nothing changed yet. */
  let asking = $state<{ denies: number | null; restoredAt: string | null } | null>(null);

  const full = $derived(session.mode === "full");
  const current = $derived<Choice>(session.mode && session.mode !== "full" ? session.mode : null);
  const until = $derived(full ? (governing?.until as AutonomyUntil | undefined) : undefined);
  /** Where the session goes back to: the mode it had, or its rules alone. */
  const back = $derived<Choice>((governing?.returnsTo as ListedMode | undefined) ?? null);

  // The header says until when, so it is read whenever the mode is in force.
  $effect(() => {
    if (!full) return;
    const asked = session.sessionId;
    sessionGoverning(asked)
      .then((read) => {
        if (asked === session.sessionId) governing = read;
      })
      .catch(() => {});
  });

  async function put(mode: Choice) {
    confirming = null;
    busy = true;
    try {
      await setAutonomy(session.sessionId, mode);
    } catch (raw) {
      onError(raw);
    } finally {
      busy = false;
    }
  }

  function choose(mode: Choice) {
    // Out of the mode that stops asking, every choice asks more: none waits.
    if (full) {
      void put(mode);
    } else if (mode === current) {
      confirming = null;
    } else if (CHOICES.indexOf(mode) > CHOICES.indexOf(current)) {
      confirming = { mode };
    } else {
      void put(mode);
    }
  }

  /** Opens the warning with what it has to say. Nothing is changed here. */
  async function ask() {
    confirming = null;
    busy = true;
    const [reaching, restoredAt] = await Promise.all([
      sessionGoverning(session.sessionId).catch(() => null),
      restorePointOf(session).catch(() => null),
    ]);
    busy = false;
    asking = { denies: reaching ? deniesIn(reaching.rules) : null, restoredAt };
  }

  /** The person said yes twice, to this reach. */
  async function enter(reach: AutonomyUntil) {
    asking = null;
    busy = true;
    try {
      await enterFull(session.sessionId, reach);
      governing = await sessionGoverning(session.sessionId);
    } catch (raw) {
      onError(raw);
    } finally {
      busy = false;
    }
  }
</script>

<details class="autonomy" class:full>
  <summary>
    <span>{$t("mode.label")}</span>
    {#if full}
      <strong class="np"><Icon name="warning" size={16} />{reachWords(until, $t)}</strong>
    {:else}
      <strong>{named(current)}</strong>
    {/if}
  </summary>
  <ul aria-label={$t("mode.label")} aria-busy={busy}>
    {#if full}
      <li>
        <button class="mode" disabled={busy} onclick={() => void put(back)}>
          <span class="name">{$t("mode.back", { mode: named(back) })}</span>
          <span class="hint">{$t(`mode.${back ?? "none"}.hint` as MessageKey)}</span>
        </button>
      </li>
    {/if}
    {#each CHOICES as one (one ?? "none")}
      <li>
        <button
          class="mode"
          disabled={busy}
          aria-current={!full && one === current ? "true" : undefined}
          onclick={() => choose(one)}
        >
          <span class="name">{named(one)}</span>
          <span class="hint">{$t(`mode.${one ?? "none"}.hint` as MessageKey)}</span>
        </button>
        {#if confirming?.mode === one && confirming}
          {@const mode = confirming.mode}
          <div class="sure" role="group" aria-label={named(one)}>
            <p>{$t(`mobile.autonomy.sure.${mode ?? "none"}` as MessageKey, { who })}</p>
            <button class="primary" onclick={() => void put(mode)}>{$t("mobile.autonomy.confirm")}</button>
            <button onclick={() => (confirming = null)}>{$t("common.cancel")}</button>
          </div>
        {/if}
      </li>
    {/each}
    <li class="apart">
      <button
        class="mode"
        disabled={busy}
        aria-current={full ? "true" : undefined}
        aria-haspopup="dialog"
        onclick={() => void ask()}
      >
        <span class="name np">{$t("mode.full.item")}</span>
        <span class="hint">{$t("mode.full.hint")}</span>
      </button>
    </li>
  </ul>
</details>

{#if asking}
  <FullModeDialog
    denies={asking.denies}
    restoredAt={asking.restoredAt}
    twoSteps
    onConfirm={(reach) => void enter(reach)}
    onCancel={() => (asking = null)}
  />
{/if}

<style>
  .autonomy {
    border: 1px solid var(--hair);
    border-radius: var(--radius-control);
    margin-block: var(--sp-2);
  }
  /* The session runs with no questions: said by the word and its symbol, and
     held by the frame so that it is not scrolled past. */
  .autonomy.full {
    border-color: var(--danger);
  }
  .np {
    color: var(--danger);
  }
  strong.np {
    display: inline-flex;
    align-items: center;
    gap: var(--sp-1);
  }
  .apart {
    border-top: 1px solid var(--hair);
    padding-top: var(--sp-2);
  }
  summary {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    min-height: var(--touch-min);
    padding: 0 var(--sp-3);
    cursor: pointer;
  }
  summary span {
    color: var(--text-muted);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0 var(--sp-2) var(--sp-2);
    display: grid;
    gap: var(--sp-2);
  }
  button {
    width: 100%;
    min-height: var(--touch-min);
    border-radius: var(--radius-control);
  }
  .mode {
    display: grid;
    gap: 2px;
    justify-items: start;
    text-align: left;
    padding: var(--sp-2);
    background: transparent;
    border-color: transparent;
  }
  .mode[aria-current="true"] {
    background: var(--surface-2);
    border-color: var(--border);
  }
  .name {
    font-weight: 600;
  }
  .mode[aria-current="true"] .name::before {
    content: "▸ ";
    color: var(--accent);
  }
  .hint {
    color: var(--text-muted);
    font-size: var(--fs-caption);
    white-space: normal;
  }
  .sure {
    display: grid;
    gap: var(--sp-2);
    margin: var(--sp-2) 0;
    padding: var(--sp-3);
    border: 1px solid var(--warn);
    border-radius: var(--radius-control);
  }
  .sure button {
    justify-content: center;
    text-align: center;
  }
  .sure p {
    margin: 0;
  }
</style>
