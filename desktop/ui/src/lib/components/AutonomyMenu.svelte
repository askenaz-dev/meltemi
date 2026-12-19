<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  How much a live session decides on its own, in the composer: what is in force,
  the other choices with what each lets through, and the rules that reach the
  session, with a way to take back the ones made in it (permisos-sin-ruido D7).

  Always there for a live session, also when no mode was declared: an autonomy
  that is only shown when somebody changed it is one nobody finds.
-->
<script lang="ts">
  import { t } from "../i18n";
  import type { MessageKey } from "../messages";
  import { reachOf } from "../permission-ask";
  import {
    AUTONOMY_MODES,
    forgetRule,
    pushNotice,
    setAutonomy,
    sessionRules,
    type AutonomyMode,
    type ReachingRule,
  } from "../stores";
  import Chip from "./Chip.svelte";

  let { sessionId, mode }: { sessionId: string; mode?: AutonomyMode } = $props();

  let open = $state(false);
  let busy = $state(false);
  let rules: ReachingRule[] | null = $state(null);

  const CHOICES: (AutonomyMode | null)[] = [AUTONOMY_MODES[0], null, ...AUTONOMY_MODES.slice(1)];
  const named = (one: AutonomyMode | null | undefined) => $t(`mode.${one ?? "none"}` as MessageKey);
  const hint = (one: AutonomyMode | null | undefined) =>
    $t(`mode.${one ?? "none"}.hint` as MessageKey);

  // Read when it is opened: the rules change while the session runs, and nobody
  // is looking at them until then.
  $effect(() => {
    if (!open) return;
    const asked = sessionId;
    rules = null;
    sessionRules(asked)
      .then((all) => {
        if (asked === sessionId) rules = all;
      })
      .catch(() => {
        if (asked === sessionId) rules = [];
      });
  });

  function failed(raw: unknown) {
    const e = raw as { message?: string; detail?: string | null };
    pushNotice(`${$t("common.error")}: ${e?.detail ?? e?.message ?? String(raw)}`, "danger");
  }

  async function choose(next: AutonomyMode | null, close: () => void) {
    if (busy) return;
    close();
    if ((mode ?? null) === next) return;
    busy = true;
    try {
      await setAutonomy(sessionId, next);
    } catch (raw) {
      failed(raw);
    } finally {
      busy = false;
    }
  }

  async function forget(one: ReachingRule) {
    try {
      await forgetRule(sessionId, one.rule);
      rules = rules?.filter((other) => other !== one) ?? null;
    } catch (raw) {
      failed(raw);
    }
  }

  function covers(one: ReachingRule): string {
    const { rule } = one;
    if (rule.commandPrefix === undefined && rule.pathPrefix === undefined) {
      return rule.tool ?? $t("mode.rules.everything");
    }
    const reach = reachOf(rule);
    // The dots say that more words may follow: without them it is that command.
    return reach.kind === "command" && reach.wider ? `${reach.text}\u00a0…` : reach.text;
  }
</script>

<Chip bind:open label={$t("mode.label")} value={named(mode)} title={hint(mode)} tone="plain">
  {#snippet menu(close)}
    {#each CHOICES as one (one ?? "none")}
      <button
        class="item"
        disabled={busy}
        aria-current={(mode ?? null) === one ? "true" : undefined}
        onclick={() => void choose(one, close)}
      >
        <span class="itemName">{named(one)}</span>
        <span class="itemMeta">{hint(one)}</span>
      </button>
    {/each}
    {#if rules && rules.length > 0}
      <div class="rules" role="group" aria-label={$t("mode.rules")}>
        <p>{$t("mode.rules")}</p>
        <ul>
          {#each rules as one, at (at)}
            <li title={one.file}>
              <span class="what">
                {$t(one.rule.effect === "deny" ? "mode.rules.deny" : "mode.rules.allow")}
                <code>{covers(one)}</code>
              </span>
              <span class="where">{$t(`mode.rules.${one.rule.scope}` as MessageKey)}</span>
              {#if one.rule.scope === "session"}
                <button onclick={() => void forget(one)}>{$t("mode.rules.forget")}</button>
              {/if}
            </li>
          {/each}
        </ul>
      </div>
    {/if}
  {/snippet}
</Chip>

<style>
  .item {
    display: grid;
    gap: 2px;
    justify-items: start;
    width: 100%;
    padding: var(--sp-1) var(--sp-2);
    text-align: left;
    background: transparent;
    border-color: transparent;
    font-size: var(--fs-dense);
  }
  .item:hover,
  .item[aria-current="true"] {
    background: var(--surface-2);
  }
  .itemName {
    font-weight: 500;
  }
  /* The one in force is marked, not only tinted. */
  .item[aria-current="true"] .itemName::before {
    content: "▸ ";
    color: var(--accent);
  }
  .itemMeta {
    color: var(--text-muted);
    font-size: var(--fs-caption);
    white-space: normal;
  }
  .rules {
    border-top: 1px solid var(--hair);
    margin-top: var(--sp-1);
    padding: var(--sp-2);
    font-size: var(--fs-caption);
  }
  .rules p {
    margin: 0 0 var(--sp-1);
    color: var(--text-muted);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: var(--sp-1);
  }
  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: center;
    gap: var(--sp-2);
  }
  .what {
    overflow-wrap: anywhere;
  }
  code {
    font-family: var(--font-mono);
  }
  .where {
    color: var(--text-faint);
  }
  li button {
    background: none;
    border-color: transparent;
    color: var(--accent);
    font-size: inherit;
    padding: 0 var(--sp-1);
    min-height: 26px;
  }
</style>
