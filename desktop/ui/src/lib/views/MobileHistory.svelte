<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { get } from "svelte/store";
  import { fold, type FoldEvent } from "../conversation";
  import { conn, request } from "../daemon";
  import { t } from "../i18n";
  import { tailLog } from "../log-tail";
  import { isLive, onSessionEvent, type SessionInfo } from "../stores";

  let { session }: { session: SessionInfo } = $props();
  let events: FoldEvent[] = $state([]);
  let loadState: "loading" | "ready" | "error" = $state("loading");
  const items = $derived(fold(events));

  const tail = tailLog({
    read: (offset, limit) => request("session/log", {
      projectRoot: session.projectRoot, sessionId: session.sessionId, offset, limit,
    }),
    admit: (lines, first) => {
      events = [...events, ...lines.map((line, index) => {
        const id = first + index;
        try {
          const event = JSON.parse(line) as Omit<FoldEvent, "id">;
          return { id, ts: event.ts ?? "", type: event.type ?? "event", payload: event.payload };
        } catch {
          return { id, ts: "", type: "raw", payload: line };
        }
      })];
    },
    pause: () => 80,
    growing: () => isLive(session.state),
    onRead: (ok) => { loadState = ok ? "ready" : "error"; },
  });

  $effect(() => tail.stop);

  $effect(() => {
    const connection = $conn;
    if (connection.state !== "connected") return;
    const sessionId = session.sessionId;
    loadState = "loading";
    void request("session/watch", { sessionId, watch: true })
      .catch(() => {})
      .then(() => {
        if (get(conn) === connection) return tail.pull();
      });
    return () => {
      if (get(conn) === connection) {
        void request("session/watch", { sessionId, watch: false }).catch(() => {});
      }
    };
  });

  $effect(() => onSessionEvent(({ sessionId }) => {
    if (sessionId === session.sessionId && get(conn).state === "connected") tail.ring();
  }));
</script>

{#if $conn.state !== "connected"}
  <p role="status">{$t("mobile.history.stale")}</p>
{:else if loadState === "loading"}
  <p role="status">{$t("mobile.sync.loading")}</p>
{:else if loadState === "error"}
  <p role="alert">{$t("mobile.sync.error")}</p>
  <button onclick={() => void tail.pull()}>{$t("mobile.refused.retry")}</button>
{:else if items.length === 0}
  <p>{$t("mobile.history.none")}</p>
{/if}
<ol aria-label={$t("mobile.history.label")}>
  {#each items as item (item.id)}
    <li>
      {#if item.kind === "human"}
        <strong>{$t("conv.you")}</strong>
        <p>{item.text}</p>
      {:else if item.kind === "agent"}
        <strong>{session.agentId ?? $t("conv.agent")}</strong>
        {#each item.parts as part}
          {#if part.kind === "text"}
            <p>{part.text}</p>
          {:else if part.kind === "tool"}
            <p>{part.title}</p>
          {:else if part.kind === "plan"}
            <ul>{#each part.entries as entry}<li>{entry}</li>{/each}</ul>
          {/if}
        {/each}
      {:else if item.kind === "permission"}
        <strong>{$t("mobile.nav.permissions")}</strong>
        <p>{item.title}</p>
      {:else if item.kind === "system" && item.text}
        <details><summary>{item.type}</summary><p>{item.text}</p></details>
      {/if}
    </li>
  {/each}
</ol>

<style>
  p {
    margin: var(--sp-2) 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  ol {
    display: grid;
    gap: var(--sp-3);
    padding: 0;
    list-style: none;
    font-size: max(1rem, var(--fs-body));
  }
  ol > li:empty {
    display: none;
  }
  ol > li {
    overflow-wrap: anywhere;
  }
</style>
