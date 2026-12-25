<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  A session's log, on the phone (paneles-a-un-gesto D8): the events as they
  were recorded, each with its time, its kind and what it carries. The session
  screen shows what was said and done; this is the record under it, the one the
  desktop reads in its log tab, read with the same lines. A phone holds the
  latest of them and says how many there are in all.
-->
<script lang="ts">
  import { conn, request } from "../daemon";
  import { locale, t } from "../i18n";
  import { logLine, type LogLine } from "../log-line";
  import { tailLog, type LogPage, type LogTail } from "../log-tail";
  import { isLive, onSessionEvent, type ReadStatus, type SessionInfo } from "../stores";
  import { absoluteTime, clockTime } from "../time";

  /** How many of the latest events a phone holds. */
  const RECENT_EVENTS = 300;
  let { session }: { session: SessionInfo } = $props();
  let status: ReadStatus = $state("loading");
  let lines: LogLine[] = $state([]);
  let total = $state(0);
  let restart = $state(0);

  $effect(() => {
    const connection = $conn;
    const sessionId = session.sessionId;
    const projectRoot = session.projectRoot;
    void restart;
    if (connection.state !== "connected") return;
    let disposed = false;
    let tail: LogTail | undefined;
    const read = async (offset: number, limit: number) => {
      const page = await request<LogPage>("session/log", { sessionId, projectRoot, offset, limit });
      if (!disposed) total = page.total;
      return page;
    };
    // The session's screen is still under this sheet and keeps the session
    // watched: an event rings this reader as it rings that one.
    const removeListener = onSessionEvent((message) => {
      if (message.sessionId === sessionId) tail?.ring();
    });
    status = "loading";
    lines = [];
    void (async () => {
      const startOffset = Math.max(0, (await read(0, 1)).total - RECENT_EVENTS);
      if (disposed) return;
      tail = tailLog({
        read,
        startOffset,
        onRead: (received) => (status = received ? "ready" : "error"),
        admit(raw, first) {
          lines = [...lines, ...raw.map((line, at) => logLine(line, first + at))].slice(-RECENT_EVENTS);
        },
        pause: () => 120,
        growing: () => isLive(session.state),
      });
      await tail.pull();
    })().catch(() => { if (!disposed) status = "error"; });

    return () => {
      disposed = true;
      tail?.stop();
      removeListener();
    };
  });
</script>

{#if $conn.state !== "connected" && lines.length === 0}
  <p role="status">{$t("mobile.history.stale")}</p>
{:else if status === "loading" && lines.length === 0}
  <p role="status">{$t("mobile.sync.loading")}</p>
{:else if status === "error" && lines.length === 0}
  <div role="status">
    {$t("mobile.sync.failed")}
    <button onclick={() => restart += 1}>{$t("mobile.sync.retry")}</button>
  </div>
{:else}
  <!-- What the log holds is what was received, and it is counted on screen. -->
  <p class="hint" role="status">
    {total > lines.length
      ? $t("mobile.record.recent", { n: lines.length, total })
      : $t("conv.events", { n: String(total) })}
  </p>
  {#if lines.length === 0}
    <p>{$t("transcript.empty")}</p>
  {/if}
  <ol aria-label={$t("panel.log.title")}>
    {#each lines as line (line.id)}
      <li data-line={line.id}>
        <span class="head">
          {#if line.ts}<time datetime={line.ts} title={absoluteTime(line.ts, $locale)}>{clockTime(line.ts)}</time>{/if}
          <span class="kind">{line.kind}</span>
        </span>
        {#if line.text}<span class="text">{line.text}</span>{/if}
      </li>
    {/each}
  </ol>
{/if}

<style>
  button {
    min-height: var(--touch-min);
    min-width: var(--touch-min);
    background: var(--surface);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    padding: var(--sp-2) var(--sp-3);
  }
  p {
    margin: var(--sp-2) 0;
  }
  .hint {
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  ol {
    list-style: none;
    margin: var(--sp-2) 0 0;
    padding: 0;
    display: grid;
    gap: var(--sp-1);
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
  }
  li {
    display: grid;
    gap: 2px;
    padding: var(--sp-2);
    background: var(--surface);
    border: 1px solid var(--hair);
    border-radius: var(--radius-control);
  }
  .head {
    display: flex;
    gap: var(--sp-2);
    color: var(--text-muted);
  }
  .kind {
    color: var(--text);
    font-weight: 600;
  }
  .text {
    overflow-wrap: anywhere;
  }
</style>
