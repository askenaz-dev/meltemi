<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The autonomy of a live session, from the phone (permisos-sin-ruido D7).
  Asking for more questions is immediate; letting more through is said first and
  confirmed, because a thumb in a pocket also taps.
-->
<script lang="ts">
  import { t } from "../i18n";
  import type { MessageKey } from "../messages";
  import { AUTONOMY_MODES, setAutonomy, type AutonomyMode, type SessionInfo } from "../stores";

  let { session, who, onError }: {
    session: SessionInfo;
    who: string;
    onError: (raw: unknown) => void;
  } = $props();

  type Choice = AutonomyMode | null;
  /** From the one that asks most to the one that asks least. */
  const CHOICES: Choice[] = [AUTONOMY_MODES[0], null, ...AUTONOMY_MODES.slice(1)];
  const named = (one: Choice) => $t(`mode.${one ?? "none"}` as MessageKey);

  let confirming: { mode: Choice } | null = $state(null);
  let busy = $state(false);
  const current = $derived<Choice>(session.mode ?? null);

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
    if (mode === current) {
      confirming = null;
    } else if (CHOICES.indexOf(mode) > CHOICES.indexOf(current)) {
      confirming = { mode };
    } else {
      void put(mode);
    }
  }
</script>

<details class="autonomy">
  <summary>
    <span>{$t("mode.label")}</span>
    <strong>{named(current)}</strong>
  </summary>
  <ul aria-label={$t("mode.label")} aria-busy={busy}>
    {#each CHOICES as one (one ?? "none")}
      <li>
        <button
          class="mode"
          disabled={busy}
          aria-current={one === current ? "true" : undefined}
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
  </ul>
</details>

<style>
  .autonomy {
    border: 1px solid var(--hair);
    border-radius: var(--radius-control);
    margin-block: var(--sp-2);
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
