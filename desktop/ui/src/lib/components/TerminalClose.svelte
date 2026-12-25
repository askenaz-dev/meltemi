<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The question a terminal's X asks when something runs in it, or when the host
  cannot tell (terminal-en-el-panel D5): closing ends it, and Cancel keeps it.
  Its own component so that the session's one confirmation, the one that
  stops the agent, stays the only one the session view draws.
-->
<script lang="ts">
  import { t } from "../i18n";
  import ConfirmDialog from "./ConfirmDialog.svelte";

  let {
    known,
    onConfirm,
    onCancel,
  }: {
    /** Whether the host said something runs; otherwise it could not tell. */
    known: boolean;
    onConfirm: () => void;
    onCancel: () => void;
  } = $props();
</script>

<ConfirmDialog
  title={$t("terminal.close.title")}
  message={$t(known ? "terminal.close.running" : "terminal.close.unknown")}
  confirmLabel={$t("terminal.close.confirm")}
  {onConfirm}
  {onCancel}
/>
