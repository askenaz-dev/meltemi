<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  What an update has to ask before it runs: unsaved editor work, and sessions
  that are still alive. Mounted by the shell for as long as it lives, apart from
  the card that starts the update, because that card is a notice and a notice
  leaves (avisos-que-se-van D8).
-->
<script lang="ts">
  import { t } from "../i18n";
  import { afterGuard, afterSessions, cancelFlow, flow } from "../updates";
  import { dirtyFiles } from "../editor/dirty";
  import ConfirmDialog from "./ConfirmDialog.svelte";
</script>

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
