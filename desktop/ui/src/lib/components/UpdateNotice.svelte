<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { t } from "../i18n";
  import {
    afterGuard,
    afterSessions,
    cancelFlow,
    dismissNotice,
    flow,
    noticeOpen,
    openNotes,
    PIECE_NAME,
    startUpdate,
    updates,
  } from "../updates";
  import { applicable } from "../update-rows";
  import { dirtyFiles } from "../editor/dirty";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import UpdateResults from "./UpdateResults.svelte";

  // What can be applied, put off or not: the card the person asks back from the
  // status bar names the same as the one that opened on its own.
  const rows = $derived(applicable($updates?.report.rows ?? []));
  const running = $derived($flow.step === "running");
</script>

<!-- A card over the corner, outside the document's flow: appearing and leaving
     moves nothing else (gui-shell, "El aviso no mueve la vista"). -->
{#if $noticeOpen && rows.length > 0}
  <aside class="updateNotice" aria-labelledby="update-notice-title">
    <h2 id="update-notice-title">{$t("updates.notice.title")}</h2>
    <ul>
      {#each rows as row (row.piece)}
        <li>
          <span class="piece">{$t(PIECE_NAME[row.piece])}</span>
          <span class="mono">{$t("updates.versions", { installed: row.installed ?? "?", latest: row.latest ?? "?" })}</span>
          {#if row.notes}
            <button class="link" onclick={() => openNotes(row.notes ?? "")}>{$t("updates.notes")}</button>
          {/if}
        </li>
      {/each}
    </ul>
    <UpdateResults />
    <div class="actions">
      <button onclick={() => startUpdate(rows.map((row) => row.piece))} disabled={running}>
        {running ? $t("updates.applying") : $t("updates.apply")}
      </button>
      <button class="ghost" onclick={() => void dismissNotice()} disabled={running}>
        {$t("updates.later")}
      </button>
    </div>
  </aside>
{/if}

{#if $flow.step === "guard"}
  <ConfirmDialog
    title={$t("confirm.title")}
    message={$t("updates.guard", { files: $dirtyFiles.join(", ") })}
    confirmLabel={$t("editor.guard.discard")}
    extraLabel={$t("editor.guard.save")}
    onExtra={() => void afterGuard(true)}
    onConfirm={() => void afterGuard(false)}
    onCancel={cancelFlow}
  />
{/if}

{#if $flow.step === "sessions"}
  <ConfirmDialog
    title={$t("confirm.title")}
    message={$t("updates.sessions", { count: $flow.sessions.length, list: $flow.sessions.join(", ") })}
    confirmLabel={$t("updates.sessions.stop")}
    onConfirm={() => afterSessions(true)}
    onCancel={() => afterSessions(false)}
  />
{/if}

<style>
  .updateNotice {
    position: fixed;
    right: var(--sp-4);
    /* Under the menu strip and the top bar. It can arrive in the middle of a
       session now, and the other corner is where one writes, sends and decides
       a permission (aviso-de-version-en-calma D5). */
    top: calc(34px + 4rem);
    z-index: 40;
    width: min(360px, calc(100vw - 2 * var(--sp-4)));
    display: grid;
    gap: var(--sp-2);
    padding: var(--sp-3) var(--sp-4);
    background: var(--surface);
    border: 1px solid var(--hair);
    border-left: 3px solid var(--accent);
    border-radius: var(--radius-control);
    box-shadow: var(--shadow-overlay, 0 8px 24px rgb(0 0 0 / 0.18));
    font-size: var(--fs-dense);
  }
  h2 {
    margin: 0;
    font-size: var(--fs-body);
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    display: grid;
    gap: var(--sp-1);
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--sp-2);
  }
  .piece {
    font-weight: 600;
  }
  .actions {
    display: flex;
    gap: var(--sp-2);
  }
</style>
