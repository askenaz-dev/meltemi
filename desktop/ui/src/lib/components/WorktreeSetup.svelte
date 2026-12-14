<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { request } from "../daemon";
  import { t } from "../i18n";
  import { pushNotice } from "../stores";

  let { projectRoot }: { projectRoot: string } = $props();
  type Plan = { command: string[]; copy: string[] };
  type Inspection = { plan: Plan | null; commit: string; fingerprint: string; trusted: boolean };
  let panel: HTMLDialogElement;
  let inspection = $state<Inspection | null>(null);
  let busy = $state(false);

  async function inspect() {
    const root = projectRoot;
    busy = true;
    try {
      const result = await request<Inspection>("worktree/setup", { projectRoot: root });
      if (root !== projectRoot) return;
      if (!result.plan) {
        pushNotice($t("lead.setup.noPlan"), "info");
        return;
      }
      inspection = result;
      panel.showModal();
    } catch (error) {
      pushNotice((error as { message?: string }).message ?? String(error), "danger");
    } finally {
      busy = false;
    }
  }

  async function decide(action: "trust" | "revoke") {
    if (!inspection) return;
    busy = true;
    try {
      inspection = await request<Inspection>("worktree/setup", {
        projectRoot, action, fingerprint: inspection.fingerprint,
      });
    } catch (error) {
      panel.close();
      pushNotice((error as { message?: string }).message ?? String(error), "danger");
    } finally {
      busy = false;
    }
  }
</script>

<button class="ghost" disabled={busy} onclick={() => void inspect()}>{$t("lead.setup.open")}</button>
<dialog bind:this={panel} aria-label={$t("lead.setup.open")}>
  {#if inspection?.plan}
    <h2>{$t("lead.setup.open")}</h2>
    <p><code title={inspection.commit}>{inspection.commit.slice(0, 12)}</code> ·
      {$t(inspection.trusted ? "lead.setup.trusted" : "lead.setup.untrusted")}</p>
    {#if inspection.plan.command.length}
      <h3>{$t("lead.setup.command")}</h3>
      <pre>{JSON.stringify(inspection.plan.command, null, 2)}</pre>
    {/if}
    {#if inspection.plan.copy.length}
      <h3>{$t("lead.setup.copy")}</h3>
      <ul>{#each inspection.plan.copy as file}<li><code>{file}</code></li>{/each}</ul>
    {/if}
    <div class="actions">
      <!-- svelte-ignore a11y_autofocus -->
      <button autofocus onclick={() => panel.close()}>{$t("common.close")}</button>
      {#if inspection.trusted}
        <button disabled={busy} onclick={() => void decide("revoke")}>{$t("lead.setup.revoke")}</button>
      {:else}
        <button disabled={busy} onclick={() => void decide("trust")}>{$t("lead.setup.approve")}</button>
      {/if}
    </div>
  {/if}
</dialog>

<style>
  dialog { color: var(--text); background: var(--panel); border: 1px solid var(--hair); border-radius: var(--radius-panel); padding: var(--sp-4); max-width: min(48rem, 85vw); }
  dialog::backdrop { background: rgb(0 0 0 / 0.4); }
  pre { white-space: pre-wrap; overflow-wrap: anywhere; }
  .actions { display: flex; justify-content: flex-end; gap: var(--sp-2); margin-top: var(--sp-4); }
</style>
