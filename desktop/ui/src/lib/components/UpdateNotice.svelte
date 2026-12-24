<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The notice of new versions, as it is drawn inside the region of the notices:
  the same corner and the same life as the others, with its three gestures.
  Leaving it alone until its life ends counts as "Later" (avisos-que-se-van D8).
-->
<script lang="ts">
  import { t } from "../i18n";
  import {
    dismissNotice,
    flow,
    openNotes,
    PIECE_NAME,
    startUpdate,
    updates,
  } from "../updates";
  import { applicable } from "../update-rows";
  import UpdateResults from "./UpdateResults.svelte";

  // What can be applied, put off or not: the card the person asks back from the
  // status bar names the same as the one that opened on its own.
  const rows = $derived(applicable($updates?.report.rows ?? []));
  const running = $derived($flow.step === "running");
</script>

<div class="updateNotice" role="group" aria-labelledby="update-notice-title">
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
    <button onclick={() => startUpdate(rows.map((row) => row.piece))} disabled={running || rows.length === 0}>
      {running ? $t("updates.applying") : $t("updates.apply")}
    </button>
    <button class="ghost" onclick={() => void dismissNotice()} disabled={running}>
      {$t("updates.later")}
    </button>
  </div>
</div>

<style>
  /* No position of its own: the region of the notices places it, above the
     composer or under the top bar, like every other notice. */
  .updateNotice {
    display: grid;
    gap: var(--sp-2);
    min-width: 0;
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
