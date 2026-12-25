<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { tick } from "svelte";
  import { t } from "../i18n";
  import { request } from "../daemon";
  import type { FleetAgent } from "../stores";
  import { missingField, readRefusal, type FormRefusal } from "../fleet-form";
  import Icon from "./Icon.svelte";

  /** What a created configuration brings back: who it is and how to sign in to it. */
  export interface CreatedConfig {
    id: string;
    name: string;
    powershell: string;
    posix: string;
    /** Whether the agent declares no variable, so the gesture only sets the folder. */
    manual: boolean;
  }

  /** What `subscription/link` answers, to the query and to the real link alike. */
  interface LinkAnswer {
    profile: string;
    label?: string;
    reusesContextDir?: boolean;
    dryRun?: boolean;
    gesture: { powershell: string; posix: string };
  }

  let {
    agent,
    onCreated,
    onCancel,
  }: {
    agent: FleetAgent;
    onCreated: (created: CreatedConfig) => void;
    onCancel: () => void;
  } = $props();

  /** An agent that declares no variable of its own is asked for the provider's. */
  const needsVar = $derived(!agent.authContextVar);

  let label = $state("");
  let contextVar = $state("");
  /** The last refusal, shown until the next press. What was written stays. */
  let refusal: FormRefusal | null = $state(null);
  let creating = $state(false);
  /**
   * What the daemon would make of the name: the identifier, and whether a
   * folder left by an earlier configuration would be reused. Asked, never
   * computed here — the rule lives in one place (design D4).
   */
  let preview: { id: string; reuses: boolean } | null = $state(null);

  let dialog: HTMLDivElement | undefined = $state();
  let nameField: HTMLInputElement | undefined = $state();
  let varField: HTMLInputElement | undefined = $state();

  $effect(() => {
    nameField?.focus();
  });

  function params(dryRun: boolean): Record<string, unknown> {
    return {
      agent: agent.id,
      label,
      ...(needsVar && contextVar.trim() ? { contextVar: contextVar.trim() } : {}),
      ...(dryRun ? { dryRun: true } : {}),
    };
  }

  // The identifier, live: the query that creates nothing, a moment after the
  // person stops typing. A refusal here is not said — a name half written is
  // not a mistake — it only leaves the identifier unsaid.
  $effect(() => {
    const asked = params(true);
    if (!label.trim()) {
      preview = null;
      return;
    }
    const timer = setTimeout(() => {
      request<LinkAnswer>("subscription/link", asked)
        .then((answer) => {
          if (asked.label !== label) return;
          // Only an answer that says it was a query is one. A daemon that
          // predates the query cannot have taken this for a link: without an
          // identifier it refuses.
          preview =
            answer.dryRun === true
              ? { id: answer.profile, reuses: answer.reusesContextDir === true }
              : null;
        })
        .catch(() => {
          if (asked.label === label) preview = null;
        });
    }, 180);
    return () => clearTimeout(timer);
  });

  /**
   * Writing in the field a refusal was about withdraws it: it was said about
   * what was there, and what is there now has not been judged.
   */
  function edited(field: "label" | "contextVar") {
    if (refusal?.field === field) refusal = null;
  }

  /** A refusal in this interface's words, or the daemon's when it has none. */
  function words(told: FormRefusal): string {
    if (told.reason) {
      return $t(("fleet.refused." + told.reason) as never, {
        agent: agent.displayName,
        name: label.trim(),
      });
    }
    return told.field ? told.detail : $t("fleet.refused.other", { detail: told.detail });
  }

  /** Shows a refusal beside its field and takes the keyboard there. */
  async function show(told: FormRefusal) {
    refusal = told;
    await tick();
    if (told.field === "label") nameField?.focus();
    else if (told.field === "contextVar") varField?.focus();
  }

  /** Creates the configuration. Validated on the press, never before it. */
  async function create() {
    if (creating) return;
    const missing = missingField({ label, contextVar, needsVar });
    if (missing) {
      await show(missing);
      return;
    }
    creating = true;
    try {
      const result = await request<LinkAnswer>("subscription/link", params(false));
      refusal = null;
      onCreated({
        id: result.profile,
        name: result.label ?? result.profile,
        powershell: result.gesture.powershell,
        posix: result.gesture.posix,
        manual: needsVar,
      });
    } catch (raw) {
      await show(readRefusal(raw));
    } finally {
      creating = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    // The dialog owns its keys while it is open: neither the panel behind it
    // nor the shell hears them.
    event.stopPropagation();
    if (event.key === "Escape") {
      event.preventDefault();
      onCancel();
      return;
    }
    if (event.key === "Tab" && dialog) {
      const stops = dialog.querySelectorAll<HTMLElement>("input, button");
      if (stops.length === 0) return;
      const first = stops[0];
      const last = stops[stops.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    }
  }
</script>

<!-- A press outside cancels, like every veil of this surface: nothing is left
     covering what cannot be clicked away. Only on the veil itself — a press
     inside the form is the form's. -->
<div
  class="scrim"
  role="presentation"
  onkeydown={onKeydown}
  onclick={(event) => {
    if (event.target === event.currentTarget) onCancel();
  }}
>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-labelledby="fleet-new-title"
    bind:this={dialog}
  >
    <h2 id="fleet-new-title">{$t("fleet.new.title", { agent: agent.displayName })}</h2>
    <form
      novalidate
      onsubmit={(event) => {
        event.preventDefault();
        void create();
      }}
    >
      <div class="field">
        <label for="fleet-new-name">{$t("fleet.new.name")}</label>
        <input
          id="fleet-new-name"
          type="text"
          autocomplete="off"
          spellcheck="false"
          bind:this={nameField}
          bind:value={label}
          oninput={() => edited("label")}
          placeholder={$t("fleet.new.name.example")}
          aria-invalid={refusal?.field === "label" ? "true" : undefined}
          aria-describedby={refusal?.field === "label"
            ? "fleet-new-name-error fleet-new-name-help"
            : "fleet-new-name-help"}
        />
        {#if refusal?.field === "label"}
          <p class="error" id="fleet-new-name-error">
            <Icon name="warning" size={13} />
            <span>{words(refusal)}</span>
          </p>
        {/if}
        <p class="help" id="fleet-new-name-help">
          {$t("fleet.new.name.help")}
          {#if preview}
            {$t("fleet.new.id")} <code>{preview.id}</code>
          {/if}
        </p>
        {#if preview?.reuses}
          <p class="help reuses">{$t("fleet.new.reuses")}</p>
        {/if}
      </div>

      {#if needsVar}
        <div class="field">
          <label for="fleet-new-var">{$t("fleet.new.var")}</label>
          <input
            id="fleet-new-var"
            type="text"
            class="mono"
            autocomplete="off"
            spellcheck="false"
            bind:this={varField}
            bind:value={contextVar}
            oninput={() => edited("contextVar")}
            aria-invalid={refusal?.field === "contextVar" ? "true" : undefined}
            aria-describedby={refusal?.field === "contextVar"
              ? "fleet-new-var-error fleet-new-var-help"
              : "fleet-new-var-help"}
          />
          {#if refusal?.field === "contextVar"}
            <p class="error" id="fleet-new-var-error">
              <Icon name="warning" size={13} />
              <span>{words(refusal)}</span>
            </p>
          {/if}
          <p class="help" id="fleet-new-var-help">{$t("fleet.new.var.help")}</p>
        </div>
      {/if}

      <p class="access">{$t("fleet.new.access")}</p>

      {#if refusal && refusal.field === null}
        <p class="error" role="alert">
          <Icon name="warning" size={13} />
          <span>{words(refusal)}</span>
        </p>
      {/if}
      <div class="actions">
        <button type="button" onclick={onCancel}>{$t("common.cancel")}</button>
        <!-- Never born disabled: a button that cannot be pressed cannot say
             what is missing. It answers the press instead (design D5). -->
        <button type="submit" class="create" aria-busy={creating}>{$t("fleet.new.create")}</button>
      </div>
    </form>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.4);
    display: grid;
    place-items: center;
    z-index: 40;
  }
  .dialog {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-panel);
    box-shadow: var(--shadow-overlay);
    padding: var(--sp-6);
    width: min(46ch, calc(100vw - 2 * var(--sp-6)));
    display: grid;
    gap: var(--sp-4);
  }
  h2 {
    margin: 0;
    font-size: var(--fs-section);
  }
  form {
    display: grid;
    gap: var(--sp-3);
  }
  .field {
    display: grid;
    gap: var(--sp-1);
  }
  label {
    font-size: var(--fs-dense);
    color: var(--text-muted);
  }
  input[aria-invalid="true"] {
    border-color: var(--danger);
  }
  p {
    margin: 0;
    font-size: var(--fs-caption);
  }
  .help,
  .access {
    color: var(--text-muted);
  }
  .help code {
    font-family: var(--font-mono);
    color: var(--text);
  }
  /* A symbol and a sentence: the colour is never the only carrier. */
  .error {
    display: flex;
    gap: var(--sp-1);
    align-items: flex-start;
    color: var(--danger);
  }
  .error :global(svg) {
    flex: none;
    margin-top: 2px;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--sp-2);
  }
  .create {
    border-color: var(--accent);
    color: var(--accent);
    font-weight: 500;
  }
</style>
