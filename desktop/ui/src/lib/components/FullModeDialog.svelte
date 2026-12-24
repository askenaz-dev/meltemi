<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The warning of the mode that stops asking (modo-sin-preguntas D3, D7). It says
  in words what the agent will do without asking, what stays the same, and lets
  the person choose until when. Nothing changes until they say yes here.

  It is built so that saying yes takes meaning it: the focus starts on Cancel,
  Enter never turns the mode on wherever the focus is, a press in the first half
  second does not count, and on the phone the yes takes a second press on a
  control that names the mode. Nothing in it moves.
-->
<script lang="ts">
  import { locale, t } from "../i18n";
  import type { AutonomyUntil } from "../full-mode";
  import Icon from "./Icon.svelte";

  let {
    denies,
    restoredAt,
    twoSteps = false,
    onConfirm,
    onCancel,
  }: {
    /** How many written `deny` rules reach the session; `null` when unknown. */
    denies: number | null;
    /**
     * When the session's restore point was taken; `null` when it has none, and
     * `"pending"` for a session that has not started and will take one if it
     * can.
     */
    restoredAt: string | null;
    /** Whether the yes takes a second press (the phone). */
    twoSteps?: boolean;
    onConfirm: (until: AutonomyUntil) => void;
    onCancel: () => void;
  } = $props();

  /** How long after it opens a press on the yes does not count. */
  const SETTLE_MS = 500;

  let until: AutonomyUntil = $state("turn");
  let armed = $state(false);
  let cancelButton: HTMLButtonElement | undefined = $state();
  let dialog: HTMLDivElement | undefined = $state();
  const opened = performance.now();

  $effect(() => {
    cancelButton?.focus();
  });

  const deniesLine = $derived(
    denies === null
      ? $t("full.ask.denies")
      : denies === 0
        ? $t("full.ask.denies.none")
        : $t(denies === 1 ? "full.ask.denies.one" : "full.ask.denies.many", { n: denies }),
  );

  /** The restore point's moment: the hour today, the day too when it is older. */
  const restoreLine = $derived.by(() => {
    if (!restoredAt) return $t("full.ask.restore.none");
    if (restoredAt === "pending") return $t("full.ask.restore.pending");
    const at = new Date(restoredAt);
    const today = at.toDateString() === new Date().toDateString();
    const time = today
      ? at.toLocaleTimeString($locale, { hour: "2-digit", minute: "2-digit" })
      : at.toLocaleString($locale, { dateStyle: "short", timeStyle: "short" });
    return $t("full.ask.restore.at", { time });
  });

  function confirm(): void {
    // A press that lands as the dialog appears was aimed at what was there
    // before it.
    if (performance.now() - opened < SETTLE_MS) return;
    if (twoSteps && !armed) {
      armed = true;
      return;
    }
    onConfirm(until);
  }

  function onKeydown(event: KeyboardEvent): void {
    event.stopPropagation();
    // Enter is the key a hand presses without reading. Here it only ever
    // closes: turning the mode on takes a click, or the space bar on its button.
    if (event.key === "Escape" || event.key === "Enter") {
      event.preventDefault();
      onCancel();
      return;
    }
    if (event.key === "Tab" && dialog) {
      const focusables = [...dialog.querySelectorAll<HTMLElement>("button, input")];
      const first = focusables[0];
      const last = focusables[focusables.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last?.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first?.focus();
      }
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<!-- A click away cancels; it can never confirm. -->
<div class="scrim" role="presentation" onkeydown={onKeydown} onclick={onCancel}>
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    class="dialog"
    role="alertdialog"
    aria-modal="true"
    aria-labelledby="full-title"
    aria-describedby="full-body"
    tabindex="-1"
    bind:this={dialog}
    onclick={(event) => event.stopPropagation()}
  >
    <h2 id="full-title"><Icon name="warning" size={18} />{$t("full.ask.title")}</h2>
    <p id="full-body">{$t("full.ask.body")}</p>

    <section aria-labelledby="full-same">
      <h3 id="full-same">{$t("full.ask.same")}</h3>
      <ul>
        <li>{deniesLine}</li>
        <li>{$t("full.ask.rules")}</li>
        <li>{$t("full.ask.log")}</li>
        <li>{restoreLine}</li>
        <li>{$t("full.ask.questions")}</li>
        <li>{$t("full.ask.window")}</li>
      </ul>
    </section>

    <fieldset>
      <legend>{$t("full.ask.until")}</legend>
      <label>
        <input type="radio" name="full-until" value="turn" bind:group={until} />
        {$t("full.ask.until.turn")}
      </label>
      <label>
        <input type="radio" name="full-until" value="session" bind:group={until} />
        {$t("full.ask.until.session")}
      </label>
    </fieldset>

    <div class="actions">
      <button bind:this={cancelButton} onclick={onCancel}>{$t("common.cancel")}</button>
      <button class="go" class:armed onclick={confirm} aria-live="polite">
        {armed ? $t("full.ask.again") : $t("full.ask.confirm")}
      </button>
    </div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.45);
    display: grid;
    place-items: center;
    padding: var(--sp-4);
    z-index: 40;
  }
  .dialog {
    background: var(--surface);
    border: 1px solid var(--danger);
    border-radius: var(--radius-panel);
    box-shadow: var(--shadow-overlay);
    padding: var(--sp-6);
    width: min(56ch, 100%);
    max-height: 100%;
    overflow-y: auto;
    display: grid;
    gap: var(--sp-3);
    /* It appears and stays: a warning that slides in is read as decoration. */
    transition: none !important;
  }
  h2 {
    margin: 0;
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    font-size: var(--fs-section);
    color: var(--danger);
  }
  h3,
  legend {
    margin: 0 0 var(--sp-1);
    padding: 0;
    font-size: var(--fs-caption);
    font-weight: 600;
    color: var(--text-muted);
  }
  p {
    margin: 0;
    color: var(--text);
  }
  ul {
    margin: 0;
    padding-left: var(--sp-4);
    display: grid;
    gap: var(--sp-1);
    font-size: var(--fs-dense);
    color: var(--text-muted);
  }
  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
    display: grid;
    gap: var(--sp-1);
  }
  label {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    min-height: 32px;
    font-size: var(--fs-dense);
    cursor: pointer;
  }
  input {
    accent-color: var(--accent);
    margin: 0;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    flex-wrap: wrap;
    gap: var(--sp-2);
    margin-top: var(--sp-1);
  }
  button {
    font: inherit;
    min-height: 36px;
    padding: var(--sp-1) var(--sp-3);
    border-radius: var(--radius-control);
    border: 1px solid var(--border);
    background: var(--surface-2);
    color: var(--text);
    cursor: pointer;
  }
  .go {
    border-color: var(--danger);
    background: var(--tint-danger);
    color: var(--danger);
    font-weight: 600;
  }
  /* The second press is the same control saying what it will do. */
  .go.armed {
    background: var(--danger);
    color: var(--surface);
  }
  @media (max-width: 520px) {
    .dialog {
      padding: var(--sp-4);
    }
    .actions > button {
      flex: 1 1 100%;
      min-height: 44px;
    }
    label {
      min-height: 44px;
    }
  }
</style>
