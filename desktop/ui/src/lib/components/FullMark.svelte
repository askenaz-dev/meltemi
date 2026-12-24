<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The mark of a session that runs with no questions, wherever a session is a
  row: the sidebar, a tab, a list (modo-sin-preguntas D7). A symbol with its
  name for whoever does not see it, in the tone of the mode, and still.
-->
<script lang="ts">
  import { t } from "../i18n";
  import Icon from "./Icon.svelte";

  let { size = 14 }: { size?: number } = $props();
</script>

<span class="fullMark" title={$t("full.mark")}>
  <Icon name="warning" {size} label={$t("full.mark")} />
</span>

<style>
  .fullMark {
    flex: none;
    display: inline-flex;
    color: var(--danger);
  }
</style>
