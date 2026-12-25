<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  How much a live session decides on its own, in the composer: what is in force,
  the other choices with what each lets through, and the rules that reach the
  session, with a way to take back the ones made in it (permisos-sin-ruido D7).

  Always there for a live session, also when no mode was declared: an autonomy
  that is only shown when somebody changed it is one nobody finds.

  The mode that stops asking is offered apart from the others. Choosing it
  changes nothing: it opens its warning, and only a yes there puts it in force.
  While it lasts the chip says so with a symbol, the word and the reach, and the
  first choice is the way back, which never asks (modo-sin-preguntas D3, D7).
-->
<script lang="ts">
  import { t } from "../i18n";
  import type { MessageKey } from "../messages";
  import { deniesIn, reachWords, type AutonomyUntil } from "../full-mode";
  import { reachOf } from "../permission-ask";
  import {
    AUTONOMY_MODES,
    enterFull,
    forgetRule,
    pushNotice,
    restorePointOf,
    reviewRules,
    setAutonomy,
    sessionGoverning,
    type AutonomyMode,
    type ListedMode,
    type ReachingRule,
    type SessionGoverning,
    type SessionInfo,
  } from "../stores";
  import Chip from "./Chip.svelte";
  import FullModeDialog from "./FullModeDialog.svelte";
  import Icon from "./Icon.svelte";

  let {
    sessionId,
    mode,
    session,
  }: {
    sessionId: string;
    mode?: AutonomyMode;
    /** The session, for what its warning has to say of its restore point. */
    session?: SessionInfo;
  } = $props();

  let open = $state(false);
  let busy = $state(false);
  let governing = $state<SessionGoverning | null>(null);
  /** The warning that is open, with what it says: nothing changed yet. */
  let asking = $state<{ denies: number | null; restoredAt: string | null } | null>(null);

  const CHOICES: (ListedMode | null)[] = [AUTONOMY_MODES[0], null, ...AUTONOMY_MODES.slice(1)];
  const named = (one: AutonomyMode | null | undefined) => $t(`mode.${one ?? "none"}` as MessageKey);
  const hint = (one: AutonomyMode | null | undefined) =>
    $t(`mode.${one ?? "none"}.hint` as MessageKey);

  const full = $derived(mode === "full");
  const rules: ReachingRule[] | null = $derived(governing?.rules ?? null);
  /** The project's rules that wait for acceptance and govern nothing here. */
  const waiting = $derived(governing?.waiting?.length ?? 0);
  const until = $derived(full ? (governing?.until as AutonomyUntil | undefined) : undefined);
  /** Where the session goes back to: the mode it had, or its rules alone. */
  const back = $derived((governing?.returnsTo as ListedMode | undefined) ?? null);

  async function read(): Promise<void> {
    const asked = sessionId;
    try {
      const read = await sessionGoverning(asked);
      if (asked === sessionId) governing = read;
    } catch {
      if (asked === sessionId) governing = { rules: [] };
    }
  }

  // Read when it is opened: the rules change while the session runs, and nobody
  // is looking at them until then. And whenever the mode that stops asking is
  // in force, because the chip itself says until when.
  $effect(() => {
    if (!open && !full) return;
    void sessionId;
    void read();
  });

  function failed(raw: unknown) {
    const e = raw as { message?: string; detail?: string | null };
    pushNotice(`${$t("common.error")}: ${e?.detail ?? e?.message ?? String(raw)}`, "danger");
  }

  /** Leaving is one gesture: no mode a list offers is ever asked about. */
  async function choose(next: ListedMode | null, close: () => void) {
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

  /** Opens the warning with what it has to say. Nothing is changed here. */
  async function ask(close: () => void) {
    if (busy) return;
    close();
    busy = true;
    const [reaching, restoredAt] = await Promise.all([
      sessionGoverning(sessionId).catch(() => null),
      session ? restorePointOf(session).catch(() => null) : Promise.resolve(null),
    ]);
    busy = false;
    asking = { denies: reaching ? deniesIn(reaching.rules) : null, restoredAt };
  }

  /** The person said yes, to this reach. */
  async function enter(reach: AutonomyUntil) {
    asking = null;
    busy = true;
    try {
      await enterFull(sessionId, reach);
      await read();
    } catch (raw) {
      failed(raw);
    } finally {
      busy = false;
    }
  }

  async function forget(one: ReachingRule) {
    try {
      await forgetRule(sessionId, one.rule);
      if (governing) {
        governing = { ...governing, rules: governing.rules.filter((other) => other !== one) };
      }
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

{#snippet warned()}<Icon name="warning" size={14} />{/snippet}

<Chip
  bind:open
  label={$t("mode.label")}
  value={full ? reachWords(until, $t) : named(mode)}
  title={hint(mode)}
  tone={full ? "danger" : "plain"}
  lead={full ? warned : undefined}
>
  {#snippet menu(close)}
    {#if full}
      <button class="item back" disabled={busy} onclick={() => void choose(back, close)}>
        <span class="itemName">{$t("mode.back", { mode: named(back) })}</span>
        <span class="itemMeta">{hint(back)}</span>
      </button>
    {/if}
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
    <button
      class="item apart"
      disabled={busy}
      aria-current={full ? "true" : undefined}
      aria-haspopup="dialog"
      onclick={() => void ask(close)}
    >
      <span class="itemName">{$t("mode.full.item")}</span>
      <span class="itemMeta">{$t("mode.full.hint")}</span>
    </button>
    {#if (rules && rules.length > 0) || waiting > 0}
      <div class="rules" role="group" aria-label={$t("mode.rules")}>
        <p>{$t("mode.rules")}</p>
        {#if waiting > 0 && session}
          {@const root = session.projectRoot}
          <p class="waiting">
            <span>{$t("rules.menu.waiting", { n: waiting })}</span>
            <button
              onclick={() => {
                close();
                reviewRules(root);
              }}>{$t("rules.menu.review")}</button
            >
          </p>
        {/if}
        <ul>
          {#each rules ?? [] as one, at (at)}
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

{#if asking}
  <FullModeDialog
    denies={asking.denies}
    restoredAt={asking.restoredAt}
    onConfirm={(reach) => void enter(reach)}
    onCancel={() => (asking = null)}
  />
{/if}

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
  /* The way back comes first, and the mode that stops asking stands apart. */
  .item.back {
    border-bottom: 1px solid var(--hair);
    border-radius: 0;
    margin-bottom: var(--sp-1);
  }
  .item.apart {
    border-top: 1px solid var(--hair);
    border-radius: 0;
    margin-top: var(--sp-1);
  }
  .item.apart .itemName {
    color: var(--danger);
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
  .rules .waiting {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--sp-1) var(--sp-2);
    color: var(--text);
  }
  .waiting button,
  li button {
    background: none;
    border-color: transparent;
    color: var(--accent);
    font-size: inherit;
    padding: 0 var(--sp-1);
    min-height: 26px;
  }
</style>
