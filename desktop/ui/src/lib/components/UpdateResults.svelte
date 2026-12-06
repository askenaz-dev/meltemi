<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { t } from "../i18n";
  import { flow, PIECE_NAME, results, type UpdateResult } from "../updates";

  /** What one result says, in the surface's own words; the host's message
      carries only facts the words cannot (a path, a command, an error). */
  function said(result: UpdateResult): string {
    const piece = $t(PIECE_NAME[result.piece]);
    const version = result.version ?? "?";
    if (result.held) return $t("updates.result.held", { piece });
    if (result.error) return $t("updates.result.failed", { piece, error: result.error });
    switch (result.outcome?.kind) {
      case "done":
        return $t("updates.result.done", { piece, version });
      case "installerOpened":
        return $t("updates.result.installer", { piece, version });
      case "runThis":
        return $t("updates.result.runThis", { piece, version });
      case "notHere":
        return $t("updates.result.notHere", { piece });
      default:
        return "";
    }
  }

  function command(result: UpdateResult): string | undefined {
    const outcome = result.outcome;
    if (outcome?.kind === "runThis") return outcome.command;
    if (outcome?.kind === "notHere") return outcome.command;
    return undefined;
  }
</script>

{#if $flow.step === "running"}
  <p class="status" role="status">{$t("updates.running", { piece: $t(PIECE_NAME[$flow.piece]) })}</p>
{/if}
{#if $results.length > 0}
  <ul class="results" role="status">
    {#each $results as result (result.piece)}
      <li class:failed={!!result.error}>
        <span>{said(result)}</span>
        {#if command(result)}
          <code class="mono">{command(result)}</code>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  .status,
  .results {
    margin: 0;
    font-size: var(--fs-dense);
  }
  .results {
    padding: 0;
    list-style: none;
    display: grid;
    gap: var(--sp-1);
  }
  .results li {
    display: grid;
    gap: var(--sp-1);
    overflow-wrap: anywhere;
  }
  .failed {
    color: var(--danger);
  }
</style>
