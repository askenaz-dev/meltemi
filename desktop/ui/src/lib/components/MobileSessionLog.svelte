<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { get } from "svelte/store";
  import { conn } from "../daemon";
  import { canResend, fold, type AgentTool, type FoldEvent, type HumanTurn, type SystemLine } from "../conversation";
  import { conversationIdOf } from "../conversations";
  import { readThread, watchThread } from "../conversation-store";
  import { decidedWithoutAsking } from "../event-words";
  import { reasonKey } from "../pause-words";
  import FailureNote from "./FailureNote.svelte";
  import PauseLine from "./PauseLine.svelte";
  import { changeOf, changeWords, enters, leaves, type AutonomyChange } from "../full-mode";
  import { locale, t } from "../i18n";
  import type { MessageKey } from "../messages";
  import { sessionFailure } from "../session-failure";
  import { tailLog, type LogTail } from "../log-tail";
  import { isLive, onSessionEvent, type ReadStatus, type SessionInfo } from "../stores";
  import Icon from "./Icon.svelte";
  import Markdown from "./Markdown.svelte";

  const RECENT_LINES = 160;
  let {
    session,
    who,
    resendable = $bindable(null),
    onResend,
  }: {
    session: SessionInfo;
    /** The agent, as the person knows it. */
    who: string;
    /** The instruction that did not go out and may be sent again. */
    resendable?: string | null;
    onResend?: (text: string) => void;
  } = $props();
  let status: ReadStatus = $state("loading");
  let events: FoldEvent[] = $state([]);
  let restart = $state(0);
  let nextOffset: number | undefined;
  // A phone shows what was said and done. A turn that so far only thought has
  // nothing of either, and a card with a name and no content is not news
  // (pulido-de-la-sesion D9).
  const thread = $derived(fold(events));
  // The last instruction that did not go out, while nothing went out after it
  // (conversacion-que-continua D6): the screen offers to send it again.
  $effect(() => {
    const last = [...thread].reverse().find((item): item is HumanTurn => item.kind === "human" && !!item.unsent);
    resendable = last && canResend(thread, last) ? last.text : null;
  });
  const activity = $derived(thread.filter((item) =>
    item.kind === "human" || item.kind === "empty" ||
    // Every pause of the thread, and every failure in words (D2, D7).
    item.kind === "pause" || item.kind === "failure" ||
    (item.kind === "agent" && item.parts.some((part) =>
      part.kind === "tool" || (part.kind === "text" && part.text.trim() !== ""))) ||
    (item.kind === "system" && ["error", "session_ended"].includes(item.type)) ||
    // The mode that stops asking is said when it starts and when it ends, with
    // the account of what it granted (modo-sin-preguntas D9).
    (item.kind === "system" && item.type === "autonomy_changed" && aboutFull(changeOf(item.payload))),
  ));

  /**
   * Whether a tool passed for being one of the agent's own. It never reached
   * this phone as a request, so the activity is where it is said
   * (herramientas-internas-del-agente, Pantallas).
   */
  function passedAsInternal(tool: AgentTool): boolean {
    return decidedWithoutAsking(tool.permission?.decided?.rule ?? null)?.by === "internal";
  }

  /** Whether a change of autonomy is about the mode that stops asking. */
  function aboutFull(change: AutonomyChange): boolean {
    return enters(change) || leaves(change);
  }

  /** How it ended or failed, in words; an unknown reason keeps its own. */
  function outcome({ type, text }: SystemLine): string {
    if (type === "error") {
      const failure = sessionFailure(text);
      return failure ? $t(failure) : text || $t("common.error");
    }
    const key = `end.${text}`;
    const said = $t(key as MessageKey);
    return said === key ? text || $t("state.ended") : said;
  }

  // Strings, so a list that hands back the same session as a new object does
  // not read the log again (pantalla-quieta).
  const conversation = $derived(conversationIdOf(session));
  const stretch = $derived(session.sessionId);
  const root = $derived(session.projectRoot);

  $effect(() => {
    const connection = $conn;
    // The whole conversation, every stretch, and the next one as it opens.
    const sessionId = conversation;
    const projectRoot = root;
    void restart;
    if (connection.state !== "connected") return;
    let disposed = false;
    let tail: LogTail | undefined;
    const read = (offset: number, limit: number) =>
      readThread(sessionId, stretch, projectRoot, offset, limit);
    const removeListener = onSessionEvent((message) => {
      const opened = message.event.payload as { conversationId?: string } | undefined;
      if (message.sessionId === stretch || message.sessionId === sessionId ||
          opened?.conversationId === sessionId) tail?.ring();
    });
    status = "loading";
    void (async () => {
      await watchThread(sessionId, stretch, true).catch(() => {});
      if (disposed) return;
      const offset = nextOffset ?? Math.max(0, (await read(0, 1)).total - RECENT_LINES);
      if (disposed) return;
      tail = tailLog({
        read,
        startOffset: offset,
        onRead: (received) => (status = received ? "ready" : "error"),
        admit(lines, first) {
          nextOffset = first - 1 + lines.length;
          const parsed = lines.flatMap((line, index) => {
            try {
              const event = JSON.parse(line) as Omit<FoldEvent, "id">;
              if (typeof event?.type !== "string" || typeof event.ts !== "string") return [];
              return [{ ...event, id: first + index }];
            } catch {
              return [];
            }
          });
          events = [...events, ...parsed].slice(-RECENT_LINES);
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
      if (get(conn) === connection) {
        void watchThread(sessionId, stretch, false).catch(() => {});
      }
    };
  });
</script>

<section aria-labelledby="mobile-activity">
  <h2 id="mobile-activity">{$t("mobile.session.activity")}</h2>
  {#if $conn.state !== "connected"}
    <p role="status">{$t("mobile.history.stale")}</p>
  {:else if status === "loading"}
    <p role="status">{$t("mobile.sync.loading")}</p>
  {:else if status === "error"}
    <div role="status">
      {$t("mobile.sync.failed")}
      <button onclick={() => restart += 1}>{$t("mobile.sync.retry")}</button>
    </div>
  {:else if activity.length === 0}
    <p>{$t("mobile.session.noActivity")}</p>
  {/if}
  {#each activity as item (item.id)}
    <article>
      {#if item.kind === "human"}
        <h3>{$t("mobile.session.instruction")}</h3>
        <p>{item.text}</p>
        {#if item.unsent}
          <p class="unsent">{$t("unsent.label", { reason: $t(reasonKey(item.unsent.reason) as MessageKey) })}</p>
          {#if onResend && canResend(thread, item)}
            <button onclick={() => onResend?.(item.text)}>{$t("unsent.resend")}</button>
          {/if}
        {/if}
      {:else if item.kind === "pause"}
        <PauseLine {item} />
      {:else if item.kind === "failure"}
        <FailureNote failure={item.failure} agent={who} short />
      {:else if item.kind === "agent"}
        <h3>{$t("mobile.permissions.agent")}</h3>
        {#each item.parts as part}
          {#if part.kind === "text"}
            <Markdown text={part.text} />
          {:else if part.kind === "tool"}
            <!-- The title and the reason are the agent's words, and the reason is
                 said as one: what failed, after the surface's own word for it. -->
            <p>
              <code>{part.title}</code>{#if part.reason}<span class="reason"
                  >{` · ${$t("conv.tool.failed")}: ${part.reason}`}</span>{/if}
            </p>
            {#if passedAsInternal(part)}
              <!-- The daemon's line is its own, with a mark no text can draw:
                   nothing the agent wrote above can read as it. -->
              <p class="by" data-provenance="internal">
                <Icon name="check" size={14} />{$t("conv.by.internal", { who })}
              </p>
            {/if}
          {/if}
        {/each}
      {:else if item.kind === "empty"}
        <p>{$t("mobile.session.emptyTurn")}</p>
      {:else if item.kind === "system" && item.type === "autonomy_changed"}
        {@const change = changeOf(item.payload)}
        {@const said = changeWords(change, $t, $locale)}
        <p class:np={enters(change)} data-autonomy={enters(change) ? "entered" : "left"}>{said.text}</p>
        {#if said.files.length > 0}
          <p>{$t("full.files")} {#each said.files as file (file)}<code>{file}</code> {/each}</p>
        {/if}
      {:else if item.kind === "system"}
        <p>{outcome(item)}</p>
      {/if}
    </article>
  {/each}
</section>

<style>
  h2, h3 { font-size: var(--fs-caption); }
  article {
    padding: var(--sp-2) var(--sp-3);
    border: 1px solid var(--hair);
    border-radius: var(--radius-control);
    margin-block: var(--sp-2);
    overflow-wrap: anywhere;
  }
  article p { white-space: pre-wrap; }
  .reason { color: var(--text-muted); }
  .by {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    margin: 0;
    white-space: normal;
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  .np { color: var(--danger); }
  .unsent { color: var(--warn); }
  button { min-height: var(--touch-min); }
</style>
