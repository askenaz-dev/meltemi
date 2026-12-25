<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { conn, request } from "../daemon";
  import { locale, t } from "../i18n";
  import type { MessageKey } from "../messages";
  import { absoluteTime, clockTime, durationLabel } from "../time";
  import { binaryName } from "../agents";
  import {
    allSessions,
    decidePending,
    decidingPermissions,
    isLive,
    LIVE_STATE,
    onSessionEvent,
    askFocus,
    pending,
    pendingStatus,
    pushNotice,
    refreshSessions,
    reviewRules,
    setAutonomy,
    type PermissionRule,
    type SessionState,
  } from "../stores";
  import { agentLabelOf, agentNameOf, configurationOf, projectName } from "../tree";
  import { scopeKey } from "../work-groups";
  import { sendAct } from "../send-key";
  import { sessionFailure } from "../session-failure";
  import {
    inheritPanel,
    linkParticipant,
    rememberPanel,
    setSidePanelWidth,
    uiState,
  } from "../ui-state";
  import { followLead } from "../lead-status";
  import { logLine as lineOf } from "../log-line";
  import { queuedOf, taskTotal, workerRuns, type LeadStatus } from "../session-tasks";
  import { editsEnded, mentioned } from "../session-changes";
  import {
    PANEL_DEFAULT_PX,
    clampPanelWidth,
    closePanelTab,
    fitsBeside,
    isTerminalTab,
    nextTerminalTab,
    offeredEntries,
    openPanelTab,
    panelOf,
    projectFile,
    terminalToShow,
    togglePanel,
    type PanelMemory,
    type PanelTab,
  } from "../side-panel";
  import { get } from "svelte/store";
  import { endTerminal, keyOf as terminalKey, moveTerminals, terminalCount, terminalRunning } from "../live-terminals";
  import { TERMINAL_LIMIT, inTerminal, quoted } from "../terminal";
  import Home from "./Home.svelte";
  import type { SessionInfo } from "../stores";
  import {
    fold,
    openPermissions,
    type LeverRefused,
    type Permission,
    type SystemLine,
  } from "../conversation";
  import { decidedWithoutAsking, eventDetail, ruleCovers, ruleReach, toolLabel } from "../event-words";
  import { changeOf, changeWords, enters, leaves } from "../full-mode";
  import { inWords, kindWord } from "../permission-words";
  import { tailLog } from "../log-tail";
  import { elapsedClock, lifeSignal } from "../turn-signal";
  import ForgeSession from "../components/ForgeSession.svelte";
  import AutonomyMenu from "../components/AutonomyMenu.svelte";
  import Avatar from "../components/Avatar.svelte";
  import ConfirmDialog from "../components/ConfirmDialog.svelte";
  import Icon from "../components/Icon.svelte";
  import Markdown from "../components/Markdown.svelte";
  import PanelChanges from "../components/PanelChanges.svelte";
  import PanelFiles from "../components/PanelFiles.svelte";
  import PanelMenu from "../components/PanelMenu.svelte";
  import PanelTasks from "../components/PanelTasks.svelte";
  import PanelTerminal from "../components/PanelTerminal.svelte";
  import TerminalClose from "../components/TerminalClose.svelte";
  import PermissionAsk from "../components/PermissionAsk.svelte";
  import SidePanel from "../components/SidePanel.svelte";
  import StatusBadge from "../components/StatusBadge.svelte";
  // The conversation that goes on (conversacion-que-continua).
  import FailureNote from "../components/FailureNote.svelte";
  import PauseComposer from "../components/PauseComposer.svelte";
  import PauseLine from "../components/PauseLine.svelte";
  import { readThread, stretches, watchThread } from "../conversation-store";
  import { conversationIdOf, conversationMembers, conversationOf, rowOf, shownState, startOf } from "../conversations";
  import { canResend, type HumanTurn } from "../conversation";
  import { reasonKey } from "../pause-words";
  import { dayTime, isToday, relativeTime } from "../time";
  import type { ListedMode } from "../stores";

  let {
    // The tab names a conversation, by its id or by any of its stretches; the
    // `sessionId` below is its current stretch, which every live verb needs
    // (conversacion-que-continua D2).
    sessionId: named,
    onOpenSession,
    active = true,
    onActivity = () => {},
    onNewConversation,
    onOpenFile = () => {},
  }: {
    sessionId: string;
    /** Resuming makes a NEW session; the conversation follows it there. */
    onOpenSession: (sessionId: string) => void;
    /** Leads to the Editor, on a file of the session's project. */
    onOpenFile?: (root: string, file: string, line?: number) => void;
    /** Whether this session is the tab in front. Alone, it is always true. */
    active?: boolean;
    /** Something arrived while this session was not on screen. */
    onActivity?: () => void;
    /** A new conversation in the same project, with this text in its field. */
    onNewConversation?: (projectRoot: string, text: string) => void;
  } = $props();

  interface Line {
    /** Its position in the session's log, from 1; negative for a cut marker. */
    id: number;
    ts: string;
    kind: string;
    text: string;
    /** The full payload, revealed on expand. */
    full: string;
    /** The event's payload as received, which the fold reads (design D4). */
    payload?: unknown;
    cut?: boolean;
  }

  /** One selectable value of an announced `select` option. */
  interface ConfigValue {
    id: string;
    name: string;
    description?: string;
  }

  /**
   * One option the AGENT announced for this session. Meltemi contributes
   * nothing to this shape and nothing to its contents: the list is read off the
   * agent's own announcement in the transcript.
   */
  interface ConfigOption {
    id: string;
    name: string;
    description?: string;
    category?: string;
    type: "select" | "boolean";
    currentValue?: string | boolean;
    values?: ConfigValue[];
  }

  /** Glyph + tone per known event type; unknown types stay neutral. */
  const EVENT_STYLE: Record<string, { glyph: string; tone: string }> = {
    session_started: { glyph: "◌", tone: "info" },
    lead_started: { glyph: "◎", tone: "accent" },
    lead_worker: { glyph: "▸", tone: "info" },
    lead_question: { glyph: "?", tone: "warn" },
    worktree_setup: { glyph: "◇", tone: "info" },
    prompt_sent: { glyph: "▸", tone: "accent" },
    agent_update: { glyph: "·", tone: "text" },
    refs_expanded: { glyph: "·", tone: "faint" },
    permission_requested: { glyph: "●", tone: "warn" },
    permission_decided: { glyph: "●", tone: "warn" },
    permission_rule_added: { glyph: "●", tone: "info" },
    permission_rule_removed: { glyph: "●", tone: "info" },
    permission_rules_accepted: { glyph: "●", tone: "info" },
    permission_rules_withdrawn: { glyph: "●", tone: "info" },
    autonomy_changed: { glyph: "◎", tone: "info" },
    mcp_injected: { glyph: "·", tone: "faint" },
    mcp_not_delivered: { glyph: "▲", tone: "warn" },
    config_options_announced: { glyph: "◎", tone: "faint" },
    levers_applied: { glyph: "◎", tone: "info" },
    lever_refused: { glyph: "⊘", tone: "warn" },
    turn_completed: { glyph: "■", tone: "ok" },
    turn_interrupted: { glyph: "⤳", tone: "accent" },
    turn_empty: { glyph: "∅", tone: "warn" },
    checkpoint_created: { glyph: "·", tone: "info" },
    checkpoint_restored: { glyph: "·", tone: "info" },
    agent_resolved: { glyph: "·", tone: "faint" },
    agent_process: { glyph: "·", tone: "faint" },
    agent_session_opened: { glyph: "·", tone: "faint" },
    task_started: { glyph: "▸", tone: "accent" },
    task_committed: { glyph: "■", tone: "ok" },
    instruction_queued: { glyph: "▸", tone: "info" },
    instruction_unsent: { glyph: "▸", tone: "warn" },
    usage_reported: { glyph: "∑", tone: "info" },
    human_edit: { glyph: "✎", tone: "info" },
    session_cancelled: { glyph: "▲", tone: "danger" },
    session_ended: { glyph: "■", tone: "faint" },
    error: { glyph: "▲", tone: "danger" },
  };

  // Replaced, never mutated: the whole log lives here, and observing each field
  // of each event would cost more than drawing it (pantalla-quieta D3).
  let lines: Line[] = $state.raw([]);
  // The log is the truth and the conversation is a view of it (design D4).
  // The conversation is what this column reads; the log is read beside it, in
  // the panel, and neither reading ever drops an event (paneles-a-un-gesto D5).
  let showTimestamps = $state(true);
  let expanded: Record<number, boolean> = $state({});
  /** The turns being read as the agent wrote them, without their formatting. */
  let plain: Record<number, boolean> = $state({});
  let search = $state("");
  let searchOpen = $state(false);
  /** Index into the ordered match list, for next/previous navigation. */
  let matchAt = $state(0);
  let confirmCancel = $state(false);
  /** Why the last live change was refused, shown where it was attempted. */
  let optionRefusal: string | null = $state(null);
  /** The option a change is in flight for, so its control alone is disabled. */
  let optionBusy: string | null = $state(null);
  let gone = $state(false);
  let atBottom = $state(true);
  let newLines = $state(0);
  let scroller: HTMLDivElement | undefined = $state();
  let content: HTMLDivElement | undefined = $state();
  let wasStreaming = false;
  let wasUnreachable = false;
  let cuts = 0;

  // Looked up in EVERY session, not in the project-scoped list: the sidebar
  // tree offers sessions of every known project, and the composer can launch on
  // a project without moving the scope — either way the drill-in would have
  // rendered a bare id for a session the shell was holding all along.
  const session = $derived(rowOf($allSessions, named, $stretches));
  const sessionId = $derived(session?.sessionId ?? named);
  const conversationId = $derived(session ? conversationIdOf(session) : conversationOf($stretches, named));
  /** When the conversation began, which the header says with its day. */
  const begun = $derived(startOf($stretches, conversationId) ?? session?.startedAt ?? "");
  // Strings and booleans, so a refreshed session that says the same thing does
  // not re-run what depends on it.
  const projectRoot = $derived(session?.projectRoot ?? null);
  const linked = $derived($conn.state === "connected");
  let scope = $state("");
  $effect(() => {
    let cancelled = false;
    const root = projectRoot;
    scope = "";
    if ($conn.state === "connecting") return;
    if (root) void scopeKey($conn.endpoint, root).then(key => {
      if (!cancelled) scope = key;
    });
    return () => { cancelled = true; };
  });
  const group = $derived(conversationMembers($uiState.workGroups, scope, conversationId, $stretches));
  const members = $derived(group.map(id => rowOf($allSessions, id, $stretches)).filter(s => s?.projectRoot === projectRoot)
    .filter((s): s is SessionInfo => !!s));
  const workTitle = $derived(members[0]?.title || session?.title || (session && projectName(session.projectRoot)));
  let participantDialog = $state<HTMLDialogElement>();
  let turnOptions = $state(false);
  let variant = $state(false);
  let composing = $state(false);
  let installation = $state<string>();
  async function addParticipant(adjust: boolean) {
    variant = adjust;
    composing = true;
    await tick();
    participantDialog?.showModal();
    participantDialog?.querySelector("textarea")?.focus();
  }
  function followParticipant(id: string) {
    linkParticipant(scope, conversationId, id);
    // The conversation goes on in another session, and its panel with it.
    inheritPanel(conversationId, id);
    moveTerminals(conversationId, id);
    participantDialog?.close();
    if (active) onOpenSession(id);
  }
  function choice(category: string, fallback: string | null): string | undefined {
    const value = announced.find(o => o.category === category)?.currentValue;
    return typeof value === "string" ? value : fallback ?? undefined;
  }


  /**
   * The events actually received. The "cut" marker the surface injects when the
   * daemon drops is NOT one of them, so it is excluded from both the fold and
   * the count the invariant is about.
   */
  const events = $derived(lines.filter((line) => !line.cut));
  const latestPreview = $derived.by(() => {
    for (let i = lines.length - 1; i >= 0; i--) {
      if (lines[i].kind !== "agent_update") continue;
      const update = (lines[i].payload as { update?: { rawOutput?: { meltemiDiagramPreview?: {path: string; diagram: string; revision: number} } } })?.update;
      if (update?.rawOutput?.meltemiDiagramPreview) return update.rawOutput.meltemiDiagramPreview;
    }
    return null;
  });

  /** The catalogue's word for `key`, or `null` when it has none. */
  function word(key: string): string | null {
    const said = $t(key as MessageKey);
    return said === key ? null : said;
  }

  /**
   * What a system line says after its name: the data worth saying, in words when
   * the payload carries an identifier rather than prose.
   *
   * `session_ended` carries a stable English reason — `idle_timeout`,
   * `no_client`, `completed` — because the contract needs one word that does
   * not change with the reader's language. Printing it raw is what the
   * transcript did before there was more than one reason, and §11 asks for
   * better (sesion-que-espera design D5). An unknown reason, like an unknown
   * event, falls through verbatim: an untranslated fact beats a swallowed one.
   */
  function systemText({ type, text, payload }: SystemLine): string {
    // What the agent confirmed on its announcement, in the surface's words
    // (modelo-por-opcion-anunciada design D6).
    if (type === "levers_applied") {
      const set = (payload ?? {}) as { model?: string; effort?: string };
      return [
        set.model ? `${$t("model.label")}: ${set.model}` : null,
        set.effort ? `${$t("effort.label")}: ${set.effort}` : null,
      ]
        .filter((part) => part !== null)
        .join(" · ");
    }
    if (type === "autonomy_changed") return changeWords(changeOf(payload), $t, $locale).text;
    if (type === "error") {
      const key = sessionFailure(String((payload as { detail?: string })?.detail ?? text));
      if (key) return (session ? agentNameOf(session) : $t("conv.agent")) + " · " + $t(key);
    }
    if (type === "session_ended") return word(`end.${text}`) ?? text;
    return eventDetail(type, payload) ?? text;
  }

  /** How a tool call stands: the glyph, and the word that says the same. */
  const TOOL_STATE: Record<string, string> = {
    pending: "○",
    in_progress: "◔",
    completed: "✓",
    failed: "✕",
  };

  /** A tool call's title in one sentence, for where it stands alone. */
  function toolText(title: string): string {
    const { name, target, server } = toolLabel(title, projectRoot);
    return [name, target, server && `(${server})`].filter(Boolean).join(" ");
  }

  /** Who decided a permission, in words; an unknown decider keeps its own. */
  function decider(by: string): string {
    return word(`conv.by.${by}`) ?? by;
  }

  /** Whether the agent was already speaking: its name is said once per stretch. */
  function goesOn(at: number): boolean {
    for (let index = at - 1; index >= 0; index -= 1) {
      if (conversation[index].kind === "agent") return true;
      if (conversation[index].kind === "human") return false;
    }
    return false;
  }

  /**
   * What the agent announced it can change without being relaunched, read off
   * the LAST announcement in the transcript — the handshake's, or the refreshed
   * one the daemon logs after a change.
   *
   * An empty list is the whole answer, not a missing piece: an agent that
   * announced nothing gets no selector invented in its name
   * (modelo-y-esfuerzo-por-sesion design D2). Derived rather than mirrored so
   * the control can never disagree with the log it came from.
   */
  const announced: ConfigOption[] = $derived.by(() => {
    for (let index = lines.length - 1; index >= 0; index -= 1) {
      if (lines[index].kind !== "config_options_announced") continue;
      const payload = lines[index].payload as { options?: ConfigOption[] } | undefined;
      return payload?.options ?? [];
    }
    return [];
  });

  /**
   * What governed this session: what the agent confirmed on its announcement
   * before the first prompt — read off the log, because the session's record
   * learns it only when the session closes — else what the record says went by
   * flag (modelo-por-opcion-anunciada design D6).
   */
  const governed: { model: string | null; effort: string | null } = $derived.by(() => {
    for (let index = lines.length - 1; index >= 0; index -= 1) {
      if (lines[index].kind !== "levers_applied") continue;
      const payload = lines[index].payload as { model?: string; effort?: string } | undefined;
      return {
        model: payload?.model ?? session?.model ?? null,
        effort: payload?.effort ?? session?.effort ?? null,
      };
    }
    return { model: session?.model ?? null, effort: session?.effort ?? null };
  });

  /**
   * A refused lever's reason in words. What the agent left, when it left
   * something, is the more useful half of the sentence.
   */
  function leverReason(item: LeverRefused): string {
    if (item.reason === "not_confirmed" && item.left) {
      return $t("conv.lever.kept", { left: item.left });
    }
    if (item.reason === "mode_changed" && item.left) {
      return $t("conv.lever.movedMode", { left: item.left });
    }
    const key = `conv.lever.reason.${item.reason}` as MessageKey;
    const said = $t(key);
    return said === key ? item.reason : said;
  }

  /** Whether any announced option is about the model, which is what the cache
   *  and cost warning is actually about. */
  const announcesModel = $derived(
    announced.some((option) => option.category === "model"),
  );

  /**
   * Send the choice as ACP's own `session/set_config_option`. Nothing is
   * relaunched, and nothing is mirrored locally: the daemon logs what the AGENT
   * reports back, that event re-derives `announced`, and the control follows an
   * agent that clamped or renamed instead of showing what we asked for.
   */
  const staticModel = $derived(announcesModel && session && isLive(session.state) ? null : choice("model", governed.model));
  const staticEffort = $derived(announced.some(o => o.category === "thought_level") && session && isLive(session.state) ? null : choice("thought_level", governed.effort));

  async function setOption(option: ConfigOption, control: HTMLInputElement | HTMLSelectElement) {
    const value = control instanceof HTMLInputElement ? String(control.checked) : control.value;
    // Native controls change before the event fires. Only an ACP confirmation
    // should replace the previously accepted value, including after a refusal.
    if (control instanceof HTMLInputElement) control.checked = option.currentValue === true;
    else control.value = String(option.currentValue ?? "");
    optionRefusal = null;
    optionBusy = option.id;
    try {
      await request("session/set-config-option", {
        sessionId,
        optionId: option.id,
        value,
      });
    } catch (error) {
      const reason = error as { detail?: string; message?: string };
      optionRefusal = reason?.detail ?? reason?.message ?? String(error);
    } finally {
      optionBusy = null;
    }
  }

  /** The conversational reading of exactly the events the log holds. */
  const conversation = $derived(
    fold(
      events.map((line) => ({
        id: line.id,
        ts: line.ts,
        type: line.kind,
        payload: line.payload,
      })),
    ),
  );

  /**
   * Where the stretch of the mode that stops asking began, for the line that
   * closes it: the last time the session entered the mode before that line.
   */
  function stretchStart(exit: number): number | null {
    let start: number | null = null;
    for (const item of conversation) {
      if (item.id === exit) return start;
      if (item.kind === "system" && item.type === "autonomy_changed" && enters(changeOf(item.payload))) {
        start = item.id;
      }
    }
    return null;
  }

  /** Goes to where a stretch began: every call it granted says so from there. */
  function seeStretch(exit: number): void {
    const start = stretchStart(exit);
    const line =
      start === null ? null : content?.querySelector<HTMLElement>(`[data-event="${start}"]`);
    if (!line) return;
    line.scrollIntoView({ block: "start" });
    line.focus({ preventScroll: true });
  }

  // Walked in on from the composer, this session is younger than the last
  // `session/list` the shell asked for, so the header would render an id and
  // nothing else. Ask once — a plain variable, not state, so a session that
  // genuinely is not there does not turn into a refresh loop.
  let askedFor: string | null = null;
  $effect(() => {
    if (session || askedFor === sessionId) return;
    askedFor = sessionId;
    void refreshSessions().catch(() => {});
  });
  /** The matching line ids in transcript order: a Set cannot be navigated. */
  const matchList = $derived.by<number[]>(() => {
    const needle = search.trim().toLowerCase();
    if (!needle) return [];
    return lines
      .filter(
        (line) =>
          line.kind.toLowerCase().includes(needle) ||
          line.full.toLowerCase().includes(needle),
      )
      .map((line) => line.id);
  });

  $effect(() => {
    void search;
    matchAt = 0;
  });

  const matches = $derived.by(() => {
    const needle = search.trim().toLowerCase();
    if (!needle) return new Set<number>();
    return new Set(
      lines
        .filter(
          (line) =>
            line.kind.toLowerCase().includes(needle) ||
            line.full.toLowerCase().includes(needle),
        )
        .map((line) => line.id),
    );
  });

  function append(added: Line[]) {
    // The first lines are the log being opened, not something arriving.
    const opening = lines.length === 0;
    lines = [...lines, ...added];
    if (opening) return;
    // Off screen, the tab is the only place this can be reported.
    if (!active) onActivity();
    if (!atBottom) newLines += added.length;
  }

  // A hidden subtree reports scrollHeight 0, so the tail pin below is a silent
  // no-op while this tab is in the background — and the tab would open at line
  // 1. Re-pin when it comes to the front, and only then.
  $effect(() => {
    if (!active || !atBottom || !scroller) return;
    queueMicrotask(() => scroller?.scrollTo({ top: scroller.scrollHeight }));
  });

  // A reader at the end stays at the end, whatever changed height: a new turn, a
  // thought folding, or the composer taking room from the transcript. Nobody
  // else is moved (pantalla-quieta D6).
  $effect(() => {
    if (!scroller || !content) return;
    const box = scroller;
    const watch = new ResizeObserver(() => {
      if (atBottom) box.scrollTo({ top: box.scrollHeight });
    });
    watch.observe(box);
    watch.observe(content);
    return () => watch.disconnect();
  });

  // The transcript IS the log, read from where the last read ended. Live events
  // only say there is more of it (pantalla-quieta D1).
  const tail = tailLog({
    read: (offset, limit) => readThread(conversationId, sessionId, projectRoot, offset, limit),
    admit: (raw, first) => append(raw.map((line, at) => lineOf(line, first + at))),
    // A tab behind another one catches up without hurry.
    pause: () => (active ? 80 : 1000),
    growing: () => session !== undefined && isLive(session.state),
  });
  $effect(() => tail.stop);

  // Ask the daemon for this session's live stream, and only then read. The
  // connection that started the session already receives it; for any other — a
  // second window, a tunnelled phone — this is what turns the detail view live
  // instead of a snapshot (eventos-para-tardios). Interest belongs to a
  // connection, so a new one asks again and reads what it missed.
  $effect(() => {
    if (!projectRoot || !linked) return;
    // The conversation, not one stretch: its next stretch is followed too,
    // without asking again (conversacion-que-continua D2).
    const watched = conversationId;
    const stretch = sessionId;
    void watchThread(watched, stretch, true)
      .catch(() => {
        // The log is still readable; it is only not live.
      })
      .then(() => tail.pull());
    return () => {
      void watchThread(watched, stretch, false).catch(() => {});
    };
  });

  $effect(() =>
    onSessionEvent((message) => {
      const opened = message.event.payload as { conversationId?: string } | undefined;
      if (
        message.sessionId !== sessionId &&
        conversationOf($stretches, message.sessionId) !== conversationId &&
        opened?.conversationId !== conversationId
      ) return;
      // A stretch this list has not seen yet: its row is fetched once.
      if (message.sessionId !== sessionId) void refreshSessions().catch(() => {});
      wasStreaming = true;
      if (projectRoot) tail.ring();
    }),
  );

  // Honest cut on daemon loss, honest "gone" after reconnection.
  $effect(() => {
    const state = $conn.state;
    if (state === "unreachable" && !wasUnreachable) {
      wasUnreachable = true;
      if (wasStreaming) {
        cuts += 1;
        append([
          {
            id: -cuts,
            ts: new Date().toISOString(),
            kind: "cut",
            text: $t("sessions.detail.cut"),
            full: "",
            cut: true,
          },
        ]);
      }
    } else if (state === "connected" && wasUnreachable) {
      wasUnreachable = false;
      void refreshSessions().then(() => {
        if (!session) gone = true;
      });
    }
  });

  let lastTop = 0;
  function onScroll() {
    if (!scroller) return;
    const top = scroller.scrollTop;
    if (top + scroller.clientHeight >= scroller.scrollHeight - 8) {
      atBottom = true;
      newLines = 0;
    } else if (top < lastTop) {
      // Only going up lets go of the end. Being short of it is also what a
      // transcript that just grew looks like, before the pin catches up.
      atBottom = false;
    }
    lastTop = top;
  }

  // ---- the side panel ------------------------------------------------------

  /** The session's whole area: what the conversation and the panel share. */
  let areaEl: HTMLDivElement | undefined = $state();
  /** The last width the area really had: a tab behind another measures zero. */
  let area = $state(0);
  // Measured on the next frame, never inside the observer: what it decides
  // changes the layout that is being observed.
  $effect(() => {
    if (!areaEl) return;
    const whole = areaEl;
    let frame = 0;
    const read = () => {
      const width = whole.clientWidth;
      if (width > 0 && width !== area) area = width;
    };
    const watch = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(read);
    });
    watch.observe(whole);
    // The window's own resize is read at once: it is the usual reason.
    window.addEventListener("resize", read);
    read();
    return () => {
      cancelAnimationFrame(frame);
      watch.disconnect();
      window.removeEventListener("resize", read);
    };
  });

  /** What this conversation remembers of its panel. It is born closed. */
  // Keyed by the conversation, so a stretch that continues it keeps its panel
  // (conversacion-que-continua D2).
  const panel = $derived(panelOf($uiState.sidePanels, conversationId));
  /** What this installation can show in it. */
  const panelEntries = offeredEntries();
  const mac = /Mac|iPhone|iPad/.test(navigator.platform);

  /** Where the two minimums do not fit, the panel sits over the conversation. */
  const over = $derived(area > 0 && !fitsBeside(area));
  /** The width as its edge left it, for the whole application. */
  let panelWidth = $state($uiState.sidePanelWidth ?? PANEL_DEFAULT_PX);
  /** What is drawn is what the area admits: a narrow one borrows the room. */
  const shownWidth = $derived(clampPanelWidth(panelWidth, area));

  function setPanel(next: PanelMemory) {
    rememberPanel(conversationId, next);
  }

  function panelBody(tab: PanelTab): HTMLElement | null {
    return areaEl?.querySelector<HTMLElement>(`[id="ppanel-${sessionId}-${tab}"]`) ?? null;
  }

  function focusInPanel(): boolean {
    const side = areaEl?.querySelector("[data-side-panel]");
    return !!side && side.contains(document.activeElement);
  }

  /** Back to where one writes; with no field, to the conversation itself. */
  function focusWriting() {
    if (field) field.focus();
    else scroller?.focus();
  }

  /**
   * Opens a tab and gives it the focus. Asked for again with the focus already
   * in it, the focus goes back to the composer and the tab stays: closing is
   * its own gesture (design D2).
   */
  async function showTab(tab: PanelTab) {
    const body = panelBody(tab);
    if (panel.open && panel.front === tab && body?.contains(document.activeElement)) {
      focusWriting();
      return;
    }
    setPanel(openPanelTab(panel, tab));
    await tick();
    const shown = panelBody(tab);
    (shown?.querySelector<HTMLElement>("[data-panel-focus]") ?? shown)?.focus({ preventScroll: true });
  }

  /**
   * The terminal's chord (terminal-en-el-panel D5): to the terminal in front,
   * or the last one opened, with the focus; pressed again with the focus in
   * it, back to the composer. A conversation with none opens one.
   */
  async function showTerminal() {
    const existing = terminalToShow(panel);
    if (!existing) {
      await newTerminal();
      return;
    }
    const inside = panel.tabs.filter(isTerminalTab).some((tab) => panelBody(tab)?.contains(document.activeElement));
    if (panel.open && inside) {
      focusWriting();
      return;
    }
    await showTab(existing);
  }

  /**
   * A new terminal, from the menu: the next number this conversation has
   * free, within the window's cap, which is said when it is reached.
   */
  async function newTerminal() {
    const tab = nextTerminalTab(panel.tabs);
    if (!tab || get(terminalCount) >= TERMINAL_LIMIT) {
      pushNotice($t("terminal.refused.limit", { n: TERMINAL_LIMIT }), "warn");
      return;
    }
    await showTab(tab);
  }

  /** What the "+" menu opens: a terminal is always a new one. */
  function openFromMenu(tab: PanelTab) {
    if (isTerminalTab(tab)) void newTerminal();
    else void showTab(tab);
  }

  /** A file somebody activated in the conversation, for the Files tab to open. */
  let fileAsked: { file: string; line?: number; nonce: number } | null = $state(null);

  /** Opens a file of the project in the Files tab, beside the conversation. */
  function openInFiles(file: string, line?: number) {
    fileAsked = { file, line, nonce: (fileAsked?.nonce ?? 0) + 1 };
    setPanel(openPanelTab(panel, "files"));
  }

  // ---- what the session changed ------------------------------------------------

  /** How many tools that change files have ended: the list of changes is out
      of date each time this grows (design D3). */
  const edits = $derived(
    editsEnded(events.map((line) => ({ type: line.kind, payload: line.payload }))),
  );

  /** The session this one continues, when it says so as it starts. */
  const continues = $derived.by(() => {
    // The thread holds every stretch's start: the last is the current one's.
    const started = [...events].reverse().find((line) => line.kind === "session_started");
    const earlier = (started?.payload as { resumedFrom?: unknown } | undefined)?.resumedFrom;
    return typeof earlier === "string" ? earlier : null;
  });
  // ---- what runs besides the turn -------------------------------------------

  /** The team of a session that coordinates one; null for any other. */
  let lead = $state<LeadStatus | null>(null);
  $effect(() => {
    const root = projectRoot;
    if (!root || $conn.state !== "connected") return;
    // A session that changes state may have gained or lost its team.
    void session?.state;
    return followLead({ sessionId, projectRoot: root }, (status) => {
      lead = status;
    });
  });
  /** The messages that wait for the turn to end, in the order they will go. */
  const queued = $derived(queuedOf(conversation));
  /** Everything the session has running besides its turn: what its header counts. */
  const tasks = $derived(
    taskTotal({
      workers: (lead?.workers ?? []).filter(workerRuns).length,
      participants: members.filter((member) => member.sessionId !== sessionId && isLive(member.state)).length,
      queued: queued.length,
    }),
  );

  /**
   * Takes what the person selected in a terminal to the composer, as a quote
   * that waits there: nothing is sent to the agent (terminal-en-el-panel D1).
   */
  async function quote(text: string) {
    draft = quoted(draft, text);
    await tick();
    if (!field) return;
    field.focus();
    field.setSelectionRange(draft.length, draft.length);
  }

  /** Takes a file's path to the composer, where it waits to be sent or not. */
  async function mention(path: string) {
    draft = mentioned(draft, path);
    await tick();
    if (!field) return;
    field.focus();
    field.setSelectionRange(draft.length, draft.length);
  }

  function hidePanel() {
    const inside = focusInPanel();
    setPanel({ ...panel, open: false });
    if (inside) focusWriting();
  }

  /** A terminal whose X waits for the person: something runs in it (D5). */
  let closingTerminal: { tab: PanelTab; known: boolean } | null = $state(null);

  async function closeTabOf(tab: PanelTab, confirmed = false) {
    // A terminal with something running asks first; one whose host cannot
    // tell asks every time (terminal-en-el-panel D5).
    if (isTerminalTab(tab) && !confirmed) {
      const running = await terminalRunning(terminalKey(conversationId, tab));
      if (running !== false) {
        closingTerminal = { tab, known: running === true };
        return;
      }
    }
    const inside = focusInPanel();
    // A terminal's X ends its shell and what it launched (D5).
    if (isTerminalTab(tab)) await endTerminal(terminalKey(conversationId, tab));
    const next = closePanelTab(panel, tab);
    setPanel(next);
    if (!inside) return;
    await tick();
    if (!next.open || !next.front) focusWriting();
    else areaEl?.querySelector<HTMLElement>(`[data-tab="${next.front}"]`)?.focus();
  }

  function onPanelWidth(px: number, settled: boolean) {
    panelWidth = px;
    // Remembered on release and never mid-drag, like the sidebar's.
    if (settled) setSidePanelWidth(px);
  }

  // The chords, the "View" menu and the palette ask the session in front.
  $effect(() => {
    if (!active) return;
    const asked = (event: Event) => {
      const what = (event as CustomEvent<PanelTab | "toggle">).detail;
      if (what === "toggle") {
        const inside = focusInPanel();
        setPanel(togglePanel(panel, panelEntries[0].id as PanelTab));
        if (inside) focusWriting();
      } else if (isTerminalTab(what)) {
        void showTerminal();
      } else if (panelEntries.some((entry) => entry.id === what)) {
        void showTab(what);
      }
    };
    window.addEventListener("meltemi:panel", asked);
    return () => window.removeEventListener("meltemi:panel", asked);
  });

  // Over the conversation, Escape closes the panel. Whatever is open on top of
  // it — a menu, a dialog, the palette — closes first and by itself.
  $effect(() => {
    if (!active || !panel.open || !over) return;
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      // In the person's terminal, Escape is the program's (terminal-en-el-panel D5).
      if (inTerminal(event.target)) return;
      if (document.querySelector('[role="menu"], dialog[open], [aria-modal="true"]')) return;
      event.preventDefault();
      event.stopPropagation();
      hidePanel();
    };
    window.addEventListener("keydown", escape, true);
    return () => window.removeEventListener("keydown", escape, true);
  });

  /** Beside the conversation, Escape inside the panel goes back to writing. */
  function onPanelKeys(event: KeyboardEvent) {
    if (event.key !== "Escape" || event.defaultPrevented || over || inTerminal(event.target)) return;
    event.preventDefault();
    event.stopPropagation();
    focusWriting();
  }

  // Where the panel sits when it is over the conversation: exactly the
  // conversation's own room, measured, so the composer and a question that
  // waits in it are never under it.
  let overBox = $state({ top: 0, right: 0, bottom: 0, left: 0 });
  $effect(() => {
    if (!over || !panel.open || !areaEl || !scroller) return;
    const whole = areaEl;
    const room = scroller;
    let frame = 0;
    const measure = () => {
      const a = whole.getBoundingClientRect();
      const r = room.getBoundingClientRect();
      if (a.width === 0) return;
      const next = { top: r.top - a.top, right: a.right - r.right, bottom: a.bottom - r.bottom, left: r.left - a.left };
      if (next.top !== overBox.top || next.right !== overBox.right ||
          next.bottom !== overBox.bottom || next.left !== overBox.left) overBox = next;
    };
    const watch = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(measure);
    });
    watch.observe(whole);
    watch.observe(room);
    window.addEventListener("resize", measure);
    untrack(measure);
    return () => {
      cancelAnimationFrame(frame);
      watch.disconnect();
      window.removeEventListener("resize", measure);
    };
  });

  function jumpDown() {
    scroller?.scrollTo({ top: scroller.scrollHeight });
    atBottom = true;
    newLines = 0;
  }

  async function copyAll() {
    const text = lines
      .map((line) => `${line.ts} ${line.kind} ${line.full || line.text}`)
      .join("\n");
    try {
      await navigator.clipboard.writeText(text);
      pushNotice($t("transcript.copiedAll"), "info");
    } catch {
      pushNotice($t("banner.copyFailed"), "danger");
    }
  }

  async function copyLine(line: Line) {
    try {
      await navigator.clipboard.writeText(`${line.ts} ${line.kind} ${line.full || line.text}`);
      pushNotice($t("transcript.copiedLine"), "info");
    } catch {
      pushNotice($t("banner.copyFailed"), "danger");
    }
  }

  /** Moves to the next (or previous) match and brings it into view. */
  function stepMatch(delta: number) {
    if (matchList.length === 0) return;
    matchAt = (matchAt + delta + matchList.length) % matchList.length;
    focusMatch();
  }

  function focusMatch() {
    const id = matchList[matchAt];
    if (id === undefined) return;
    // Scrolls the transcript to the current hit only: no layout is animated and
    // nothing else on screen moves.
    document
      .querySelector(`[data-line="${id}"]`)
      ?.scrollIntoView({ block: "nearest", behavior: "auto" });
  }

  // ---- the persistent composer -------------------------------------------

  // Alive: the composer sends, and it sends rather than resumes. The list is no
  // longer written here — it is the contract's own answer, so a state added
  // later cannot leave this composer offering "Resume" for a session whose
  // agent is running (sesion-que-espera design D6).
  const LIVE = (Object.keys(LIVE_STATE) as SessionState[]).filter(isLive);
  /**
   * Narrower than LIVE on purpose: a turn you can interrupt is a turn that is
   * running. A session stopped on your own decision has no turn of its own to
   * relay — answering the permission is what moves it, not interrupting it.
   */
  const WORKING = ["active", "starting"];

  let draft = $state("");
  let sending = $state(false);
  /** The daemon's own diagnosis when it refused to take direction. */
  let refused: { detail: string; remedy: string | null } | null = $state(null);
  /** What became of the last instruction, in the daemon's terms, never ours. */
  let outcome: { queuePosition?: number; relayed?: boolean } | null = $state(null);
  let field: HTMLTextAreaElement | undefined = $state();

  /** The permission this session is stopped on, when it is stopped on one. */
  const waitingOn = $derived($pending.find((item) => item.sessionId === sessionId && !item.expired));
  const permissionUnavailable = $derived($pendingStatus !== "ready" ||
    (waitingOn !== undefined && $decidingPermissions.has(waitingOn.requestId)));

  /**
   * Which card, if any, may still be acted on. The log's
   * `permission_requested` carries no request id — the proxy's queue owns
   * those — so the live card is the last undecided one WHILE the queue holds a
   * request for this session. Everything else renders resolved: a button that
   * decides nothing is a simulation of control.
   */
  const liveCard = $derived.by<number | null>(() => {
    if (!waitingOn || waitingOn.expired) return null;
    const open = openPermissions(conversation);
    return open.length > 0 ? open[open.length - 1].id : null;
  });

  function failed(raw: unknown) {
    const e = raw as { message?: string; detail?: string | null };
    pushNotice(`${$t("common.error")}: ${e?.detail ?? e?.message ?? String(raw)}`, "danger");
  }

  async function decide(optionId: string, rule?: PermissionRule) {
    if (!waitingOn || permissionUnavailable) return;
    await decidePending(waitingOn.requestId, optionId, rule).catch(failed);
  }

  /**
   * Whether the surface may offer to send at all. A refusal the daemon already
   * gave outranks everything: a session that answered `session_not_directable`
   * will answer it again, and re-offering the button would be the surface
   * arguing with the daemon.
   */
  const canSend = $derived.by(() => {
    if (refused) return false;
    if (!session) return false;
    if (LIVE.includes(session.state)) return true;
    // A paused conversation keeps its field: writing continues it, by what the
    // daemon declared (conversacion-que-continua D5). Only one a flow opened
    // is continued from its flow.
    if (session.pause) return session.pause.continuation !== "none" && !configMissing;
    return session.resumable;
  });

  /** A paused conversation is continued, not sent to. */
  const resumes = $derived(
    session !== undefined && !LIVE.includes(session.state) && (session.pause !== undefined || session.resumable),
  );

  // ---- the pause (conversacion-que-continua D5, D6, D8) -------------------
  /** The autonomy chosen for the next stretch; `undefined` keeps the one it had. */
  let pauseMode: ListedMode | undefined = $state();
  /** The report as the person left it; `undefined` lets the daemon decide. */
  let pauseReport: string | undefined = $state();
  /** The configuration the daemon said no longer launches this agent. */
  let configMissing: string | null = $state(null);
  $effect(() => {
    // A new stretch starts from nothing chosen.
    void session?.sessionId;
    pauseMode = undefined;
    pauseReport = undefined;
  });
  /** The last instruction that did not go out, while nothing went out after it. */
  const resendable = $derived.by<HumanTurn | null>(() => {
    for (let index = conversation.length - 1; index >= 0; index -= 1) {
      const item = conversation[index];
      if (item.kind === "human" && item.unsent) return canResend(conversation, item) ? item : null;
    }
    return null;
  });
  /** What the send control is named in a pause: the action it takes. */
  const continueLabel = $derived(
    session?.pause?.continuation === "handoff"
      ? $t("compose.handoff.button")
      : session?.pause?.continuation === "retry"
        ? $t("compose.retry.button")
        : $t("compose.resume.button"),
  );

  /** Brings an instruction that did not go out to the field, to be edited. */
  async function editUnsent(text: string) {
    draft = draft.trim() ? `${draft}\n${text}` : text;
    await tick();
    field?.focus();
  }

  /** Sends an instruction again as it was written; what is in the field stays. */
  function resend(text: string, handoff?: string) {
    void direct(false, text, handoff);
  }

  /**
   * Whether the agent is working RIGHT NOW, which is not the same as the
   * session being alive: `LIVE` includes `waiting_permission`, and a session
   * waiting on the user is a session whose agent has stopped. Reusing `LIVE`
   * here would light the composer exactly where it must go dark
   * (compositor-que-trabaja design D2).
   */
  const working = $derived(
    session?.state === "active" || session?.state === "starting",
  );

  // What the transcript says of the turn in flight: waiting for the agent's
  // first words, or where they are arriving (senales-de-vida D4).
  const signal = $derived(lifeSignal(conversation, working));

  // One clock for the header and the transcript. It ticks each second while
  // the session lives and its tab is in front, and not otherwise: a hidden
  // panel or an ended session has nothing to count.
  let now = $state(Date.now());
  $effect(() => {
    if (!active || !session || !LIVE.includes(session.state)) return;
    now = Date.now();
    const tick = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(tick);
  });

  // Arriving at a conversation puts the caret where the next instruction goes —
  // once per session, so a state change mid-read never steals the focus back.
  let focusedFor: string | null = null;
  $effect(() => {
    // The `active` guard is not cosmetic. Without it every background panel
    // runs this from inside a hidden subtree — where `.focus()` does nothing —
    // and marks the session as focused, so that tab would NEVER focus its
    // composer when it later comes to the front.
    if (!active || !field || focusedFor === sessionId) return;
    focusedFor = sessionId;
    field.focus();
  });

  /**
   * Whether `Ctrl+Enter` would relay rather than simply send: a turn is in
   * flight and there is something to relay with. The same condition the pair of
   * buttons is drawn under, so the keys and the labels cannot disagree.
   */
  const relays = $derived(
    Boolean(canSend && session && WORKING.includes(session.state) && draft.trim() !== ""),
  );

  /**
   * What `Enter` will do here and now, said where it is pressed. While a question
   * is open, how to reach it: it took no focus when it arrived.
   */
  const keyHint = $derived(
    "\n" +
      $t(waitingOn ? "conv.ask.up" : working ? "composer.newline.queue" : "composer.newline"),
  );

  async function direct(interrupt = false, again?: string, report?: string) {
    const instruction = again ?? draft.trim();
    if (!instruction || sending || optionBusy || !canSend || !session) return;
    sending = true;
    outcome = null;
    // Continuing a paused conversation opens its next stretch IN this tab: the
    // daemon answers as soon as the stretch exists (`detach`), and the thread
    // follows it by conversation (conversacion-que-continua D4).
    const paused = session.pause !== undefined && !LIVE.includes(session.state);
    const handoff = report ?? (paused ? pauseReport : undefined);
    try {
      const result = await request<{
        disposition: string;
        sessionId: string;
        queuePosition?: number;
      }>("session/direct", {
        projectRoot: session.projectRoot,
        sessionId,
        instruction,
        ...(interrupt ? { interrupt: true } : {}),
        ...(paused && pauseMode !== undefined ? { mode: pauseMode } : {}),
        ...(paused && handoff !== undefined ? { handoff } : {}),
        // This surface is staying, so a session it resumes stays alive between
        // turns too. Without this the resumed conversation would die at its
        // first reply — which is the exact complaint this change exists to fix,
        // just moved one step later (sesion-que-espera design D2).
        detach: true,
      });
      if (again === undefined && draft.trim() === instruction) draft = "";
      if (result.disposition === "queued") {
        // Queued is NOT attended: say so with its position and let the
        // transcript show it arrive.
        outcome = { queuePosition: result.queuePosition ?? 0 };
      } else if (result.disposition === "relayed") {
        // A different fact, and it gets its own sentence: a turn was stopped,
        // and the user is the one who asked for it.
        outcome = { relayed: true };
      }
    } catch (raw) {
      const e = raw as { message?: string; detail?: string | null; remedy?: string | null };
      const detail = e?.detail ?? e?.message ?? String(raw);
      // The configuration a conversation ran under is gone: said with its name,
      // and the way out is a new conversation (D5).
      const gone = /configuration `([^`]+)`[^]*no longer/.exec(detail);
      if (paused && gone) configMissing = gone[1];
      else refused = { detail, remedy: e?.remedy ?? null };
    } finally {
      sending = false;
      void refreshSessions().catch(() => {});
    }
  }

  let question: PermissionAsk | undefined = $state();
  // A notice led here to answer: the focus lands on the question, the same
  // place the up arrow reaches from an empty field. The notice only leads; the
  // decision is taken here, with what is approved in sight (avisos-que-se-van D7).
  $effect(() => {
    if ($askFocus !== sessionId || !active || !question || permissionUnavailable) return;
    askFocus.set(null);
    question.focusFirst();
  });
  /** Whether the free-text escape is open for the question on screen. */
  let freeText = $state(false);
  $effect(() => {
    // Keyed on the request id: a repaint of the same question keeps the text
    // the person is writing.
    void waitingOn?.requestId;
    freeText = false;
  });

  async function speakFreely() {
    freeText = true;
    await tick();
    field?.focus();
  }

  /**
   * The keys of the composer, read in `send-key.ts` (pulido-de-la-sesion D6).
   *
   * `Enter` sends the next turn; with one in flight it QUEUES, like
   * `Ctrl+Shift+Enter`: neither ever carries `interrupt`, so a turn in flight
   * finishes. `Ctrl+Enter` dispatches NOW: with a turn in flight and something
   * written it relays — interrupts and sends — which is the only way "now" can
   * differ from "queued". With the box empty nothing happens, which is the
   * standing rule of `redirigir-turno`: there is nothing to relay with.
   *
   * With a turn in flight no control is labelled "Send": "sending does not
   * interrupt" stays true word for word.
   */
  function onDraftKeydown(event: KeyboardEvent) {
    event.stopPropagation();
    // From an empty box, up is where the question is.
    if (event.key === "ArrowUp" && waitingOn && !freeText && draft === "") {
      event.preventDefault();
      question?.focusFirst();
      return;
    }
    const act = sendAct(event);
    if (!act) return;
    event.preventDefault();
    // While a question is open, the box answers the question rather than
    // queueing a turn — that is what the user was told it would do.
    if (waitingOn && freeText && act !== "queue") {
      void answerFreely();
      return;
    }
    void direct(act === "dispatch" && relays);
  }

  /**
   * The free-text escape: interrupt the turn and relay it with the text.
   *
   * The design said this depended on the channel — an answer through the
   * provider's adapter, a relay on native ACP. Reading the adapter settled it
   * the other way: the daemon→adapter leg is ACP in BOTH cases, and an ACP
   * permission outcome is `Selected(optionId)` or `Cancelled`
   * (`claude/mod.rs:576-582`). There is no field for free text on the leg that
   * would have to carry it, so the text cannot reach the adapter to be put into
   * `updatedInput` at all.
   *
   * So there is one behaviour, not two, and it is the honest one: the question
   * is left unanswered, the turn is interrupted, and the text becomes the next
   * turn. Extending ACP to carry a typed answer is a change of its own with the
   * proof §6 demands, not something to smuggle in behind a text box.
   */
  async function answerFreely() {
    if (!draft.trim() || !waitingOn) return;
    freeText = false;
    // The daemon resolves the in-flight question as cancelled when the turn is
    // interrupted — the arm `redirigir-turno` added — so nothing is left
    // pending behind this.
    await direct(true);
  }

  function cancelSession() {
    confirmCancel = false;
    void invoke("daemon_notify", { method: "session/cancel", params: { sessionId } });
    setTimeout(() => void refreshSessions().catch(() => {}), 500);
  }
</script>

<!-- A permission being asked, or one with no tool in view to be read with. -->
{#snippet asked(permission: Permission)}
  {@const live = permission.id === liveCard}
  <div class="card" class:resolved={permission.decided !== null || !live}>
    <span class="cardHead">
      <span aria-hidden="true">●</span>
      {$t("conv.permission")}
    </span>
    <p class="prose">
      {toolText(permission.title) || (live && waitingOn ? waitingOn.summary : "")}
    </p>
    {#if permission.decided}
      {@render resolved(permission, permission.title)}
    {:else if live && waitingOn}
      <p class="cardMeta">{$t("conv.waitsForYou")}</p>
    {:else}
      <!-- Decided elsewhere, expired, or denied for want of a client: the card says
           so and offers nothing that no longer decides. -->
      <p class="cardMeta">{$t("conv.permissionStale")}</p>
    {/if}
  </div>
{/snippet}

<!-- A resolved permission: what came of it and who decided, in one line. It names
     what it granted when that is not the call beside it, because the two can differ. -->
{#snippet resolved(permission: Permission, beside: string)}
  {@const decided = permission.decided}
  {#if decided}
    {@const covers = decided.rule ? ruleCovers(decided.rule, projectRoot) : ""}
    {@const unasked = decidedWithoutAsking(decided.rule)}
    <span class="outcome" class:denied={decided.denied === true}>
      {#if permission.title && permission.title !== beside}
        {toolText(permission.title)} ·
      {/if}
      {#if decided.denied !== null && !unasked}
        {decided.denied ? $t("conv.denied") : $t("conv.allowed")}
      {/if}
      {#if unasked?.by === "mode" && unasked.mode === "full"}
        <!-- Said on every call it granted, in the tone of the mode and with
             its word: the stretch is read off the conversation. -->
        <span class="byFull">{$t("conv.by.full")}</span>
      {:else if unasked?.by === "internal"}
        {$t("conv.by.internal", { who: session ? agentNameOf(session) : $t("conv.agent") })}
      {:else if unasked}
        {unasked.by === "read"
          ? $t("conv.by.read")
          : $t("conv.by.mode", { mode: word(`conv.by.mode.${unasked.mode}`) ?? unasked.mode })}
      {:else if decided.rule}
        <details>
          <summary>{decider(decided.by)}</summary>
          {word(`conv.rule.${decided.rule.scope}`) ?? decided.rule.scope}{covers ? `: ${covers}` : ""}
        </details>
      {:else}
        {decider(decided.by)}{#if permission.made}
          · {$t(permission.made.scope === "session" ? "conv.made.session" : "conv.made.project", {
            reach: ruleReach(permission.made, projectRoot),
          })}
        {/if}
      {/if}
    </span>
  {/if}
{/snippet}

{#snippet systemLine(line: SystemLine)}
  <span class="sysText">
    <span class="glyph" aria-hidden="true">{EVENT_STYLE[line.type]?.glyph ?? "·"}</span>
    <span class="kind">{word(`event.${line.type}`) ?? line.type}</span>
    <span class="text">{systemText(line)}</span>
  </span>
{/snippet}

<!-- The session's area: the conversation, and beside it the panel when the
     person opened one. The area measures itself, and that is what decides
     whether the two fit side by side. -->
<div
  class="session"
  class:beside={panel.open && !over}
  bind:this={areaEl}
  style:--over-top="{overBox.top}px"
  style:--over-right="{overBox.right}px"
  style:--over-bottom="{overBox.bottom}px"
  style:--over-left="{overBox.left}px"
>
<!-- The session's log, read beside the conversation: the same lines the
     conversation is a view of, with what was received counted on screen. -->
{#snippet logTab()}
  <div class="tabHead">
    <strong>{$t("panel.log.title")}</strong>
    <!-- What the log holds is what was received: the invariant is not a claim
         in a design note, it is something the user can count. -->
    <span class="faint count total">{$t("conv.events", { n: String(events.length) })}</span>
    <span class="tabActions">
      <button
        class="ghost times"
        aria-pressed={showTimestamps}
        onclick={() => (showTimestamps = !showTimestamps)}
      >
        {$t("transcript.timestamps")}
      </button>
      <button
        class="ghost copyAll"
        aria-label={$t("transcript.copyAll")}
        title={$t("transcript.copyAll")}
        onclick={() => void copyAll()}
      >
        <Icon name="copy" size={14} />
        <span class="label">{$t("transcript.copyAll")}</span>
      </button>
    </span>
  </div>
  <div class="logList" role="log" aria-label={$t("panel.log.title")} data-panel-focus tabindex="-1">
    {#each lines as line (line.id)}
      {@const style = EVENT_STYLE[line.kind] ?? { glyph: "·", tone: "faint" }}
      <div
        class="line tone-{style.tone}"
        data-line={line.id}
        class:cut={line.cut}
        class:hit={matches.has(line.id)}
        class:current={matchList[matchAt] === line.id}
      >
        {#if showTimestamps && line.ts}
          <span class="ts faint" title={absoluteTime(line.ts, $locale)}>{clockTime(line.ts)}</span>
        {/if}
        <span class="glyph" aria-hidden="true">{style.glyph}</span>
        <span class="kind">{line.kind}</span>
        <span class="text">
          {expanded[line.id] && line.full ? line.full : line.text}
        </span>
        {#if line.full && line.full !== line.text}
          <button
            class="link expand"
            onclick={() => (expanded[line.id] = !expanded[line.id])}
          >
            {expanded[line.id] ? $t("transcript.collapse") : $t("transcript.expand")}
          </button>
        {/if}
        <button
          class="link copyOne"
          aria-label={$t("transcript.copyLine")}
          onclick={() => void copyLine(line)}
        >
          <Icon name="copy" size={11} />
        </button>
      </div>
    {/each}
    {#if lines.length === 0}
      <p class="faint empty">{$t("transcript.empty")}</p>
    {/if}
  </div>
{/snippet}

<!-- What the session is and who works in it: adding an agent, a variant of
     its profile, its Forge profile and its details. It was a second row of the
     header; the header keeps one (paneles-a-un-gesto D7). -->
{#snippet sessionTab()}
  {#if session}
    <div class="sessionTab">
      <div class="participants">
        <button class="ghost add" data-panel-focus disabled={!scope || !linked} onclick={() => void addParticipant(false)}><Icon name="plus" size={14}/>{$t("work.add")}</button>
        <button class="ghost" disabled={!scope || !linked} title={$t("work.variantHint")} onclick={() => void addParticipant(true)}>{$t("work.variant")}</button>
      </div>
      <ForgeSession {sessionId} projectRoot={session.projectRoot} {latestPreview} bind:installation />
      <dl class="facts" aria-label={$t("work.details")}>
        <dt>{$t("panel.session.folder")}</dt>
        <dd>{session.projectRoot}</dd>
        <dt>{$t("panel.session.agent")}</dt>
        <dd><code>{binaryName(session.agentCommand)}</code></dd>
        <dt>{$t("panel.session.id")}</dt>
        <dd><code>{sessionId}</code></dd>
        <dt>{$t("panel.session.started")}</dt>
        <dd>{absoluteTime(session.startedAt, $locale)}</dd>
      </dl>
    </div>
  {/if}
{/snippet}

<section aria-label={$t("sessions.detail.transcript")}>
  <header>
  <div class="row">
    <div class="who">
      {#if session}
        <Avatar id={agentLabelOf(session)} name={agentLabelOf(session)} size={26} />
        <!-- What the row may have to give up is still here, whole. -->
        <div
          class="ids"
          title={[
            sessionId,
            session.projectRoot,
            binaryName(session.agentCommand),
            session.profile,
            absoluteTime(session.startedAt, $locale),
          ]
            .filter(Boolean)
            .join(" · ")}
        >
          <span class="title">{workTitle}</span>
          <span class="identity">
            <StatusBadge state={shownState(session)} />
            {#if session.pause && !LIVE.includes(session.state)}
              <span class="agentName" title={absoluteTime(session.pause.since, $locale)}
                >· {$t("thread.pausedFor", { when: relativeTime(session.pause.since, $locale) })}</span
              >
            {/if}
            <span class="agentName">{agentNameOf(session)}{session.profile ? " · " + configurationOf(session) : ""}</span>
          </span>
        </div>
        <span class="faint clock">{durationLabel(session.startedAt, session.endedAt, now)}</span>
        <span class="faint since" title={absoluteTime(begun, $locale)}
          >{$t(isToday(begun) ? "thread.started.today" : "thread.started.day", {
            when: dayTime(begun, $locale),
          })}</span
        >
      {:else}
        <div class="ids">
          <span class="title" aria-busy="true">{$t("conv.agent")}</span>
          <span class="identity"> </span>
        </div>
      {/if}
    </div>

    <div class="tools" class:searching={searchOpen}>
      {#if searchOpen}
        <input
          bind:value={search}
          placeholder={$t("transcript.search")}
          aria-label={$t("transcript.search")}
          onkeydown={(event) => {
            event.stopPropagation();
            if (event.key === "Escape") {
              search = "";
              searchOpen = false;
            }
            if (event.key === "Enter") {
              event.preventDefault();
              stepMatch(event.shiftKey ? -1 : 1);
            }
          }}
        />
        <span class="faint count" aria-live="polite">
          {matchList.length === 0
            ? matches.size
            : $t("transcript.match", {
                n: String(matchAt + 1),
                total: String(matchList.length),
              })}
        </span>
        <button
          class="ghost"
          aria-label={$t("transcript.prev")}
          disabled={matchList.length === 0}
          onclick={() => stepMatch(-1)}>↑</button
        >
        <button
          class="ghost"
          aria-label={$t("transcript.next")}
          disabled={matchList.length === 0}
          onclick={() => stepMatch(1)}>↓</button
        >
      {:else}
        <!-- Searching highlights lines of the operator log, so opening it opens
             the log beside the conversation: the alternative is a field that
             finds matches nothing on screen can show, which is a control that
             quietly does nothing. The field keeps the focus: one is typing. -->
        <button
          class="ghost"
          aria-label={$t("transcript.search")}
          title={$t("transcript.search")}
          onclick={() => {
            searchOpen = true;
            setPanel(openPanelTab(panel, "log"));
          }}
        >
          <Icon name="search" size={14} />
        </button>
      {/if}
      {#if tasks > 0}
        <!-- What runs besides the turn, counted: the way to the tab that lists it. -->
        <button class="ghost tasks" title={$t("panel.tab.tasks")} onclick={() => void showTab("tasks")}>
          <Icon name="tasks" size={14} />
          {tasks === 1 ? $t("panel.tasks.count.one") : $t("panel.tasks.count.many", { n: tasks })}
        </button>
      {/if}
      {#if !panel.open}
        <!-- The way into the panel while it is closed; open, its strip carries
             the same control. -->
        <PanelMenu entries={panelEntries} {mac} onOpen={openFromMenu} />
      {/if}
    </div>
  </div>
  </header>

  {#if gone}
    <p class="danger" role="alert">{$t("sessions.detail.goneAfterReconnect")}</p>
  {/if}

  <!-- Under a panel that sits over it, the conversation is still there and is
       not reachable: nothing takes the focus behind what covers it. -->
  <div
    class="transcript"
    bind:this={scroller}
    onscroll={onScroll}
    role="log"
    aria-live="polite"
    tabindex="-1"
    inert={panel.open && over}
  >
  <!-- What the end pin measures: the box above keeps its height while this one
       grows inside it. -->
  <div bind:this={content}>
      {#each conversation as item, at (item.id)}
        {#if item.kind === "human"}
          <div class="turn human arrive">
            <span class="who">{$t("conv.you")}</span>
            <div class="bubble" class:pending={item.pending || item.unsent !== undefined}>
              <p class="prose">{item.text}</p>
              {#if item.handoff}
                <!-- What the new session of the agent was told, folded under
                     the message: not something the agent remembers (D9). -->
                <details class="thought">
                  <summary>{$t("report.folded")}</summary>
                  <p class="prose" translate="no">{item.handoff}</p>
                </details>
              {/if}
              {#if item.unsent}
                <!-- Accepted and never sent: said so, with why, and never as
                     queued. Sent again or edited while nothing went out after
                     it (conversacion-que-continua D6). -->
                <span class="pill warn">{$t("unsent.label", { reason: $t(reasonKey(item.unsent.reason) as MessageKey) })}</span>
                {#if canResend(conversation, item)}
                  <span class="unsentWays">
                    <button class="link" disabled={sending || !canSend} onclick={() => resend(item.text)}>{$t("unsent.resend")}</button>
                    <button class="link" onclick={() => editUnsent(item.text)}>{$t("unsent.edit")}</button>
                  </span>
                {/if}
              {:else if item.pending}
                <span class="pill info">{$t("conv.pendingTurn")}</span>
              {/if}
            </div>
          </div>
        {:else if item.kind === "agent"}
          {@const flowing = signal.kind === "streaming" && signal.itemId === item.id}
          <div class="turn agent arrive">
            {#if !goesOn(at)}
              <span class="who">{session ? agentNameOf(session) : $t("conv.agent")}</span>
            {/if}
            <div class="bubble">
              {#each item.parts as part, index (index)}
                {#if part.kind === "text"}
                  {@const edge = flowing && index === item.parts.length - 1}
                  {#if plain[item.id]}
                    <p class="prose">
                      {part.text}{#if edge}<span class="cursor" aria-hidden="true">▍</span>{/if}
                    </p>
                  {:else}
                    <Markdown text={part.text} flowing={edge} />
                  {/if}
                {:else if part.kind === "thought"}
                  <!-- Open while the turn is in flight: the thinking is worth
                       seeing as it happens, not one click per turn. Svelte only
                       writes the attribute when the expression changes, so a
                       user who folds it mid-turn does not get it reopened by
                       the next chunk; the one automatic move is the fold when
                       the turn closes (pensamiento-a-la-vista design D1). -->
                  <details class="thought" open={!item.closed}>
                    <summary>{$t("conv.thought")}</summary>
                    <p class="prose">{part.text}</p>
                  </details>
                {:else if part.kind === "tool"}
                  {@const label = toolLabel(part.title, projectRoot)}
                  {@const state = part.status ?? "pending"}
                  {@const file = part.path ? projectFile(part.path, projectRoot) : null}
                  <div class="tool" class:failed={state === "failed"}>
                    <span class="glyph" aria-hidden="true">{TOOL_STATE[state] ?? "·"}</span>
                    <span class="toolName" class:sentence={!label.target}>{label.name || $t("conv.tool")}</span>
                    {#if file}
                      <!-- The file the call acts on, when the agent said which
                           and it is one of the project's: activating it reads
                           it beside the conversation. -->
                      <button
                        class="link target path"
                        title={$t("panel.files.openHere", { file })}
                        onclick={() => openInFiles(file)}
                      >{label.target || file}</button>
                    {:else if label.target}<span class="target" title={label.target}>{label.target}</span>{/if}
                    {#if label.server}<span class="faint">{label.server}</span>{/if}
                    <span class={state === "failed" ? "" : "spoken"}>
                      {word(`conv.tool.${state}`) ?? state}{part.reason ? `: ${part.reason}` : ""}
                    </span>
                    {#if part.permission?.decided}
                      {@render resolved(part.permission, part.title)}
                    {:else if part.permission && part.permission.id === liveCard}
                      <span class="outcome waits"><span aria-hidden="true">●</span> {$t("conv.waitsForYou")}</span>
                    {/if}
                  </div>
                {:else}
                  <ul class="plan">
                    {#each part.entries as entry, at (at)}
                      <li>{entry}</li>
                    {/each}
                  </ul>
                {/if}
              {/each}
              {#if flowing && item.parts[item.parts.length - 1]?.kind !== "text"}
                <span class="cursor" aria-hidden="true">▍</span>
              {/if}
              <!-- "No output" is a verdict on a turn that ENDED: while it is
                   open, the signal below says it is working instead. -->
              {#if item.parts.length === 0 && item.closed}
                <p class="prose faint">{$t("conv.noOutput")}</p>
              {/if}
              {#if item.parts.some((part) => part.kind === "text")}
                <button
                  class="ghost asText"
                  aria-pressed={plain[item.id] === true}
                  onclick={() => (plain[item.id] = !plain[item.id])}
                >
                  {$t("md.asText")}
                </button>
              {/if}
            </div>
            {#if item.closed && item.stopReason}
              <span class="stop">
                {word(`conv.stop.${item.stopReason}`) ?? item.stopReason}
              </span>
            {/if}
          </div>
        {:else if item.kind === "empty"}
          <!-- The agent closed its turn having said and done nothing: a state
               of the turn, told with a glyph and a word, never colour alone,
               and with a remedy that stays conditional (turno-vacio-es-error
               design D5). -->
          <div class="emptyTurn arrive" role="note">
            <span class="glyph" aria-hidden="true">∅</span>
            <div>
              <p class="emptyHead">{$t("conv.emptyTurn")}</p>
              <p class="cardMeta">{$t("conv.emptyTurn.remedy")}</p>
            </div>
          </div>
        {:else if item.kind === "lever"}
          <!-- A lever refused as the session opened, before any prompt: its
               own item, said in words — the lever, what was asked, why, and
               what the agent announced — never the contract's identifiers
               (modelo-por-opcion-anunciada design D4). -->
          <div class="emptyTurn arrive" role="note">
            <span class="glyph" aria-hidden="true">⊘</span>
            <div>
              <p class="emptyHead">
                {$t("conv.lever.refused", {
                  lever: $t(item.lever === "effort" ? "conv.lever.effort" : "conv.lever.model"),
                  requested: item.requested,
                })}
              </p>
              <p class="cardMeta">{leverReason(item)}</p>
              {#if item.announced.length > 0}
                <p class="cardMeta">
                  {$t("conv.lever.announced", { list: item.announced.join(", ") })}{item.more > 0
                    ? ` ${$t("conv.lever.more", { count: item.more })}`
                    : ""}
                </p>
              {/if}
            </div>
          </div>
        {:else if item.kind === "failure"}
          <FailureNote
            failure={item.failure}
            agent={session ? agentNameOf(session) : $t("conv.agent")}
            onOpenLog={() => void showTab("log")}
          />
        {:else if item.kind === "pause"}
          <PauseLine {item} />
        {:else if item.kind === "permission"}
          {@render asked(item)}
        {:else if item.kind === "facts"}
          <details class="facts">
            <summary>{$t("conv.facts")}</summary>
            {#each item.lines as line (line.id)}
              {@render systemLine(line)}
            {/each}
          </details>
        {:else if item.type === "autonomy_changed"}
          {@const change = changeOf(item.payload)}
          {@const said = changeWords(change, $t, $locale)}
          <!-- Entering the mode that stops asking is said in its tone; leaving
               it leaves the account the daemon composed, with the files that
               govern the agent named and a way to where the stretch began. -->
          <div
            class="sysLine arrive"
            class:tone-danger={enters(change)}
            class:tone-info={!enters(change)}
            class:account={said.left}
            data-autonomy={enters(change) ? "entered" : leaves(change) ? "left" : "changed"}
            data-event={item.id}
            tabindex="-1"
          >
            <span class="sysText">
              <span class="glyph" aria-hidden="true">{enters(change) ? "▲" : "◎"}</span>
              <span class="kind">{$t("event.autonomy_changed")}</span>
              <span class="text">{said.text}</span>
            </span>
            {#if said.files.length > 0}
              <span class="governing">
                {$t("full.files")}
                {#each said.files as file (file)}<code>{file}</code>{/each}
              </span>
            {/if}
            {#if said.left && stretchStart(item.id) !== null}
              <button class="link" title={$t("full.see.hint")} onclick={() => seeStretch(item.id)}>
                {$t("full.see")}
              </button>
            {/if}
          </div>
        {:else}
          {@const style = EVENT_STYLE[item.type] ?? { glyph: "·", tone: "faint" }}
          <div class="sysLine arrive tone-{style.tone}">
            {@render systemLine(item)}
          </div>
        {/if}
      {/each}
      {#if signal.kind === "waiting"}
        <!-- The agent works and has not said anything yet: a glyph, a word,
             and the time since the instruction. The time is hidden from the
             live region, which would otherwise read it out every second
             (senales-de-vida D4). -->
        <p class="working arrive">
          <span aria-hidden="true">◔</span>
          {$t("conv.working")}
          {#if signal.since}
            <span class="clock" aria-hidden="true"
              >{elapsedClock(now - Date.parse(signal.since))}</span
            >
          {/if}
        </p>
      {/if}
      {#if conversation.length === 0 && signal.kind === "none"}
        <p class="faint empty">{$t("transcript.empty")}</p>
      {/if}
  </div>
  </div>

  <!-- The persistent composer: the conversation is where the next instruction
       is written, not a round trip through a modal. -->
  <div class="composer" class:busy={working} class:full={session?.mode === "full"}>
    <!-- Decorative to a screen reader: the state it signals is spoken by the
         status row below and by the badge in the header. -->
    {#if working}<span class="wind" aria-hidden="true"></span>{/if}
    <!-- A question is answered where you write, not by scrolling up to find the
         card that asked it. It decides through `permission/decide` — the very
         verb the tray uses — so this is another access to one queue and never a
         second one (preguntas-del-agente design D4). It appears with no layout
         animation: nothing moves under the cursor while a permission is being
         decided, which is the standing rule, not a new one. -->
    {#if waitingOn && !freeText}
      <PermissionAsk
        bind:this={question}
        item={waitingOn}
        who={session ? agentNameOf(session) : $t("conv.agent")}
        busy={permissionUnavailable}
        onDecide={(optionId, rule) => void decide(optionId, rule)}
        onMode={(mode) => void setAutonomy(sessionId, mode).catch(failed)}
        onFree={canSend ? () => void speakFreely() : undefined}
        onReviewRules={session ? () => reviewRules(session.projectRoot) : undefined}
      />
    {/if}

    {#if session?.pause && !LIVE.includes(session.state)}
      <!-- What writing will do, said before anything is sent; the field stays
           below it (conversacion-que-continua D5). -->
      <PauseComposer
        {session}
        agent={agentNameOf(session)}
        bind:mode={pauseMode}
        bind:handoff={pauseReport}
        {configMissing}
        canRetry={resendable !== null && !sending}
        onRetry={() => resendable && resend(resendable.text)}
        onContinueWithReport={(report) => {
          const text = draft.trim() || resendable?.text;
          if (text) void direct(false, text, report);
          else field?.focus();
        }}
        onNewConversation={onNewConversation && session
          ? (report) => session && onNewConversation?.(session.projectRoot, report)
          : undefined}
      />
    {/if}
    {#if canSend}
      <textarea
        bind:this={field}
        bind:value={draft}
        onkeydown={onDraftKeydown}
        rows="2"
        spellcheck="false"
        aria-label={$t("conv.placeholder")}
        placeholder={waitingOn && freeText
          ? $t("conv.ask.relayPlaceholder")
          : session?.pause?.continuation === "retry" && resendable
            ? $t("compose.retry.placeholder") + keyHint
            : $t("conv.placeholder") + keyHint}
      ></textarea>
    {:else if !session && !gone}
      <!-- A session just started is not in the list yet. Its field will be, so
           the room is already taken and the transcript does not give it up in
           front of the reader. -->
      <div class="fieldRoom"></div>
    {/if}

    <div class="composerRow">
      <!-- What this session is allowed to decide on its own, where the person
           deciding can see it. A mode that governs invisibly is a mode nobody
           can hold responsible (modos-de-autonomia design D7). -->
      {#if session && LIVE.includes(session.state)}
        <AutonomyMenu {sessionId} mode={session.mode} {session} />
      {:else if session?.mode && !session.pause}
        <span class="modeChip" title={$t(`mode.${session.mode}.hint` as MessageKey)}>
          {$t("mode.label")}: {$t(`mode.${session.mode}` as MessageKey)}
        </span>
      {/if}

      {#if session && (LIVE.includes(session.state) || staticModel || staticEffort)}
        <button class="ghost adjust" aria-expanded={turnOptions} onclick={() => turnOptions = !turnOptions}>
          <Icon name="adjust" size={16}/>{$t("desk.options")}
        </button>
      {/if}
      {#if turnOptions}
      <div class="advanced">
      <!-- What actually governed this session, beside what it was allowed to
           decide. Absent means none was declared: shown as absent rather than
           as a guess (modelo-y-esfuerzo-por-sesion design D5). -->
      {#if staticModel || staticEffort}
        <span class="modeChip" title={$t("model.label")}>
          {[staticModel, staticEffort].filter(Boolean).join(" · ")}
        </span>
      {/if}

      <!-- The live change, offered ONLY where the agent announced the option.
           `announced` is empty for an agent that announced nothing, and the
           whole block disappears — Meltemi never promises a selector in the
           agent's name (design D2). Where it is offered it is never offered
           silently: resetting the provider's cache is a real cost and saying so
           is a technical fact, not caution (design D8). -->
      {#if announced.length > 0 && session && LIVE.includes(session.state)}
        {#each announced as option (option.id)}
          <span class="liveOption">
            <label for={`opt-${sessionId}-${option.id}`}>{option.category === "model" ? $t("model.label") : option.category === "thought_level" ? $t("effort.label") : option.name}</label>
            {#if option.type === "select"}
              <select
                id={`opt-${sessionId}-${option.id}`}
                title={option.description ?? ""}
                disabled={!linked || optionBusy !== null || session.state !== "waiting_instruction"}
                value={String(option.currentValue ?? "")}
                onchange={(e) =>
                  setOption(option, e.currentTarget)}
              >
                {#each option.values ?? [] as value (value.id)}
                  <option value={value.id} title={value.description ?? ""}>
                    {value.name}
                  </option>
                {/each}
              </select>
            {:else}
              <input
                id={`opt-${sessionId}-${option.id}`}
                type="checkbox"
                title={option.description ?? ""}
                disabled={!linked || optionBusy !== null || session.state !== "waiting_instruction"}
                checked={option.currentValue === true}
                onchange={(e) =>
                  setOption(option, e.currentTarget)}
              />
            {/if}
          </span>
        {/each}
        {#if announcesModel && !working}<span class="hint">{$t("work.live")}</span>{/if}
        {#if announcesModel}
          <span class="modeWarn">{$t("model.live.warn")}</span>
        {/if}
        {#if optionRefusal}
          <span class="modeWarn">{$t("model.live.refused", { reason: optionRefusal })}</span>
        {/if}
      {/if}
      {#if session?.state === "waiting_instruction" && (!announcesModel || !announced.some(option => option.category === "thought_level"))}
        <span class="hint">{$t("work.launchOnly")}</span>
      {/if}

        {#if session?.state === "waiting_instruction"}
          <button class="ghost end" onclick={() => confirmCancel = true}>{$t("pause.action")}</button>
        {/if}
      </div>
      {/if}
      <span class="state" aria-live="polite">
        {#if refused}
          <span class="refusedText">{$t("conv.refused")} — {refused.detail}</span>
          {#if refused.remedy}
            <span class="remedy">{$t("common.remedy")}: {refused.remedy}</span>
          {/if}
        {:else if waitingOn}
          <span class="waiting">{$t("conv.waiting", { tool: inWords($t, kindWord(waitingOn.tool), waitingOn.tool) })}</span>
        {:else if outcome?.relayed}
          <span class="queued">{$t("conv.relayed")}</span>
        {:else if outcome}
          <span class="queued">{$t("conv.queued", { n: String(outcome.queuePosition ?? 0) })}</span>
        {:else if resumes && !session?.pause}
          <span class="faint">{$t("conv.resumeHint")}</span>
        {/if}
      </span>

      <div class="turnActions">
      {#if session && LIVE.includes(session.state) && session.state !== "waiting_instruction"}
        <button class="ghost destructive stop" title={$t("pause.stopConfirm")} onclick={() => (confirmCancel = true)}>
          ■ {$t("pause.stop")}
        </button>
      {/if}

      <!-- Interrupting is a THIRD verb, between queueing and stopping: it ends
           the turn, not the session. Offered only while a turn is actually
           running (WORKING, narrower than LIVE — a session already waiting on
           your decision has no turn of its own to relay) and only with text,
           because there is nothing to relay with an empty box. It carries no
           confirmation on purpose: what it costs is the turn in flight, the
           session survives, and the label says so
           (redirigir-turno design D2). -->
      {#if relays}
        <!-- A turn is in flight and there is something to relay with. The pair
             the requirement names, each labelled by what it does and each
             carrying its chord: nobody interrupts out of habit without having
             read the word first (design D5). No control here is called "Send",
             which is what keeps "sending does not interrupt" literally true. -->
        <button
          class="ghost"
          disabled={sending}
          title={$t("conv.queueHint")}
          onclick={() => void direct()}
        >
          {$t("conv.queue")} <kbd>{$t("conv.chord.queue")}</kbd>
        </button>
        <button
          class="primary relay"
          disabled={sending}
          title={$t("conv.relayHint")}
          onclick={() => void direct(true)}
        >
          ⤳ <span class="steady">
            <span hidden={sending}>{$t("conv.relay")}</span>
            <span hidden={!sending}>{$t("common.loading")}</span>
          </span>
          <kbd>{$t("conv.chord.dispatch")}</kbd>
        </button>
      {:else if canSend}
        {@const label = session?.pause && resumes ? continueLabel : resumes ? $t("sessions.resume") : $t("home.send")}
        <button class="primary send" aria-busy={sending} aria-label={label} title={label + " · " + $t("home.sendHint")}
          disabled={sending || !!optionBusy || draft.trim() === ""}
          onclick={() => waitingOn && freeText ? void answerFreely() : void direct()}>
          <Icon name={sending ? "refresh" : resumes ? "redo" : "send"} size={19}/>
        </button>
      {/if}
      </div>
    </div>
  </div>

  {#if !atBottom && newLines > 0}
    <button class="follow" onclick={jumpDown}>↓ {newLines}</button>
  {/if}
</section>

{#if panel.open}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="panelHost" class:over onkeydown={onPanelKeys}>
    <SidePanel
      host={sessionId}
      tabs={panel.tabs}
      front={panel.front}
      {over}
      width={shownWidth}
      {area}
      entries={panelEntries}
      {mac}
      onFront={(tab) => setPanel({ ...panel, front: tab })}
      onOpen={openFromMenu}
      onCloseTab={(tab) => void closeTabOf(tab)}
      onHide={hidePanel}
      onWidth={onPanelWidth}
    >
      {#snippet tab(id: PanelTab)}
        {#if id === "log"}
          {@render logTab()}
        {:else if id === "changes"}
          <PanelChanges
            {sessionId}
            {projectRoot}
            shown={active && panel.open && panel.front === "changes"}
            {edits}
            {continues}
            onMention={(path) => void mention(path)}
          />
        {:else if id === "session"}
          {@render sessionTab()}
        {:else if id === "tasks"}
          <PanelTasks
            {sessionId}
            {projectRoot}
            shown={active && panel.open && panel.front === "tasks"}
            {lead}
            participants={members}
            {queued}
            {onOpenSession}
          />
        {:else if isTerminalTab(id) && projectRoot}
          <PanelTerminal
            host={conversationId}
            tab={id}
            folder={projectRoot}
            shown={active && panel.open && panel.front === id}
            onQuote={(text) => void quote(text)}
          />
        {:else if id === "files" && projectRoot}
          <PanelFiles
            root={projectRoot}
            shown={active && panel.open && panel.front === "files"}
            asked={fileAsked}
            onOpenEditor={(file, line) => onOpenFile(projectRoot, file, line)}
          />
        {/if}
      {/snippet}
    </SidePanel>
  </div>
{/if}
</div>

{#if session && composing}
  <dialog bind:this={participantDialog} aria-label={$t(variant ? "work.variant" : "work.add")} onclose={() => { composing = false; }}>
    <button class="ghost dismiss" aria-label={$t("common.close")} onclick={() => participantDialog?.close()}>×</button>
    <Home initialProject={session.projectRoot} participant={{
      variant, agent: variant ? session.profile ?? session.agentId ?? "" : "",
      model: variant ? choice("model", governed.model) : undefined,
      effort: variant ? choice("thought_level", governed.effort) : undefined,
      // A session that is born of another does not start with no questions:
      // that mode is asked of each session, with its warning.
      mode: variant && session.mode !== "full" ? session.mode : undefined,
      installation: variant ? installation : undefined,
    }} onOpenSession={followParticipant} />
  </dialog>
{/if}

{#if closingTerminal}
  {@const closing = closingTerminal}
  <TerminalClose
    known={closing.known}
    onConfirm={() => {
      // Read before it is let go: `closing` follows `closingTerminal`.
      const tab = closing.tab;
      closingTerminal = null;
      void closeTabOf(tab, true);
    }}
    onCancel={() => {
      const tab = closing.tab;
      closingTerminal = null;
      panelBody(tab)?.querySelector<HTMLElement>("[data-panel-focus]")?.focus();
    }}
  />
{/if}

{#if confirmCancel}
  <ConfirmDialog
    title={$t("confirm.title")}
    message={session?.state === "waiting_instruction"
      ? $t("pause.confirm", { agent: agentNameOf(session) })
      : $t("pause.stopConfirm")}
    confirmLabel={$t(session?.state === "waiting_instruction" ? "pause.action" : "pause.stop")}
    onConfirm={cancelSession}
    onCancel={() => (confirmCancel = false)}
  />
{/if}

<style>
  /* The session's area. The conversation takes what the panel leaves, and the
     panel takes the width its edge was left at. Nothing here animates: opening,
     closing and resizing the panel change the layout at once. */
  .session {
    display: flex;
    height: 100%;
    min-height: 0;
    min-width: 0;
    position: relative;
    /* Where the conversation's room is inside the area, in px: measured, and
       read by the panel when it sits over it. */
    --over-top: 0px;
    --over-right: 0px;
    --over-bottom: 0px;
    --over-left: 0px;
  }
  .session > section {
    flex: 1 1 0;
    min-width: 0;
  }
  .panelHost {
    display: flex;
    flex: none;
    min-height: 0;
  }
  /* Where the two do not fit side by side the panel takes the conversation's
     own room, and only that: the header stays, and so does the composer with
     whatever it is asking. */
  .panelHost.over {
    position: absolute;
    z-index: 2;
    top: var(--over-top);
    right: var(--over-right);
    bottom: var(--over-bottom);
    left: var(--over-left);
  }
  .panelHost.over > :global(.sidePanel) {
    position: static;
    flex: 1 1 auto;
    border: 1px solid var(--hair);
    border-radius: var(--radius-panel);
    overflow: hidden;
  }
  /* The Session tab: what the header's second row held, with room to wrap. */
  .sessionTab {
    flex: 1 1 0;
    min-height: 0;
    overflow: auto;
    display: grid;
    align-content: start;
    gap: var(--sp-3);
    padding: var(--sp-3);
    font-size: var(--fs-dense);
  }
  .facts {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: var(--sp-1) var(--sp-3);
    margin: 0;
    font-size: var(--fs-caption);
    user-select: text;
  }
  .facts dt {
    color: var(--text-muted);
  }
  .facts dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  /* The head of a tab of the panel: what it is and what can be done with it. */
  .tabHead {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--sp-2);
    min-height: var(--row-h);
    padding: var(--sp-1) var(--sp-3);
    border-bottom: 1px solid var(--hair);
    font-size: var(--fs-dense);
    color: var(--text-muted);
  }
  .tabHead strong {
    color: var(--text);
    font-weight: 500;
  }
  .tabActions {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: var(--sp-1);
  }
  .tabActions button {
    font-size: var(--fs-caption);
    gap: var(--sp-1);
  }
  /* The operator log is monospaced because it is data. */
  .logList {
    flex: 1 1 0;
    min-height: 0;
    overflow: auto;
    padding: var(--sp-2) 0;
    font-family: var(--font-mono);
    font-size: var(--fs-dense);
    background: var(--surface);
  }
  .logList:focus-visible {
    outline-offset: -2px;
  }
  /* In a column this narrow a long payload goes under its line's head rather
     than being squeezed beside it. */
  .logList .line {
    flex-wrap: wrap;
  }
  .logList .line .text {
    flex: 1 1 28ch;
    min-width: 0;
  }
  .line.current {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  /* A column whose child count varies: the "gone" notice is conditional and a
     composer is about to join. A fixed row template cannot express that — with
     one conditional child absent, auto-placement drops the transcript into an
     `auto` track and the 1fr track stays empty, so the panel stops filling the
     window and starts overflowing it instead. This is the same defect the
     archived `gui-acabado-y-cierre-sdd` found in the shell column, and the same
     fix: every bar keeps its natural height, the transcript takes the rest. */
  section {
    display: flex;
    flex-direction: column;
    gap: var(--sp-2);
    height: 100%;
    min-height: 0;
    padding: var(--sp-2) var(--sp-4) var(--sp-4);
    position: relative;
  }
  section > :not(.transcript) {
    flex: 0 0 auto;
  }
  /* One row at every width the window allows: pieces arrive late — the state,
     the clock, a longer badge — and a row that could become two moved the whole
     transcript each time. What yields, yields by the header's own width. Nothing
     here clips: a menu may hang from the header (pantalla-quieta D7). */
  header {
    container-type: inline-size;
    position: relative;
    z-index: 1;
  }
  .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--sp-3);
  }
  .who {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    min-width: 0;
    white-space: nowrap;
  }
  .who > :global(*) {
    flex: none;
  }
  .row .who { flex: 1; }
  .who > .ids { display: grid; flex: 1; min-width: 0; }
  .ids .title, .agentName { overflow: hidden; text-overflow: ellipsis; }
  .ids .title { font-weight: 600; font-size: var(--fs-body); }
  .ids .identity { display: flex; align-items: center; gap: var(--sp-2); min-width: 0; font-size: var(--fs-caption); }
  .agentName, .hint { color: var(--text-muted); }
  .hint { font-size: var(--fs-caption); }
  .row .clock { width: 10ch; text-align: right; font-variant-numeric: tabular-nums; }
  .participants { display: flex; gap: var(--sp-2); align-items: center; font-size: var(--fs-caption); }
  .participants button { font-size: inherit; white-space: nowrap; }
  .participants .add { color: var(--accent); }
  dialog { max-height: 94vh; overflow: visible; width: min(820px, 92vw); padding: var(--sp-3); background: var(--panel); color: var(--text); border: 1px solid var(--border); border-radius: var(--radius-panel); box-shadow: var(--shadow-overlay); }
  dialog::backdrop { background: rgb(0 0 0 / .52); }
  .dismiss { position: absolute; top: var(--sp-2); right: var(--sp-2); font-size: var(--fs-view); }
  @container (max-width: 760px) {
    .row .clock { display: none; }
  }
  .tools {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    flex: none;
    white-space: nowrap;
  }
  @container (max-width: 1000px) {
    .since {
      display: none;
    }
  }
  /* The narrowest window, with the sidebar open, and the conversation at its
     minimum beside the panel. Who it is and how it stands remain; the rest is
     in the tooltip of the id. */
  @container (max-width: 700px) {
    .who > :global(.avatar) {
      display: none;
    }
  }
  .tools button {
    font-size: var(--fs-caption);
    /* Deliberately tighter than the skin's --sp-2 (design D1). */
    gap: 4px;
  }
  .tools input {
    font-size: var(--fs-caption);
    width: 16ch;
  }
  .count {
    font-size: var(--fs-caption);
  }
  /* The conversation is prose and is read in the UI face. */
  .transcript {
    flex: 1 1 0;
    overflow: auto;
    background: var(--bg);
    border: 1px solid var(--hair);
    border-inline-color: transparent;
    padding: var(--sp-2) 0;
    padding-inline: max(0px, (100% - 980px) / 2);
    font-size: var(--fs-body);
    line-height: 1.55;
    min-height: 0;
  }
  .transcript:focus-visible {
    outline-offset: -2px;
  }
  .turn {
    font-size: var(--fs-body);
    line-height: 1.55;
    display: grid;
    gap: 2px;
    padding: var(--sp-1) var(--sp-3);
  }
  .turn .who {
    font-size: var(--fs-caption);
    color: var(--text-muted);
  }
  .bubble {
    display: grid;
    /* Its rows shorten before they widen it. */
    grid-template-columns: minmax(0, auto);
    gap: var(--sp-1);
    justify-items: start;
    border-radius: var(--radius-panel);
    padding: var(--sp-2) var(--sp-3);
    background: var(--surface-2);
    max-width: 72ch;
  }
  /* Under the pointer or with the focus inside, and over the bubble's own edge: it
     takes no room, so revealing it moves nothing. */
  .turn.agent .bubble {
    position: relative;
  }
  .asText {
    position: absolute;
    top: 0;
    right: 0;
    transform: translateY(-50%);
    padding: 0 var(--sp-1);
    font-size: var(--fs-caption);
    background: var(--surface-2);
    border-color: var(--hair);
    opacity: 0;
  }
  .bubble:hover > .asText,
  .asText:focus-visible,
  .asText[aria-pressed="true"] {
    opacity: 1;
  }
  @media (hover: none) {
    .asText {
      opacity: 1;
    }
  }
  .turn.human {
    justify-items: end;
  }
  .turn.human .bubble {
    background: var(--tint-info);
    color: var(--text);
  }
  /* A queued instruction has NOT been attended: it reads as an outline, and it
     says so in words beside the shape. */
  .bubble.pending {
    background: transparent;
    border: 1px dashed var(--border);
  }
  .prose {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .thought {
    width: 100%;
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  .thought summary {
    cursor: pointer;
    color: var(--text-faint);
  }
  /* One line per call: what it acts on gives up its width first, and how it
     stands never does. */
  .tool {
    display: flex;
    align-items: baseline;
    gap: var(--sp-2);
    width: 100%;
    font-size: var(--fs-dense);
    color: var(--text-muted);
    white-space: nowrap;
  }
  .tool > * {
    flex: none;
  }
  .toolName {
    color: var(--text);
  }
  .tool .target {
    flex: 0 1 auto;
    min-width: 4ch;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* A title that names no target is the agent's own sentence: what an adapter
     says it cannot gate is said this way, and it is read whole. */
  .tool .sentence {
    flex: 0 1 auto;
    white-space: normal;
    overflow-wrap: anywhere;
  }
  .target {
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
  }
  /* A target that is a file of the project is a control: it reads as the link
     it is, underlined so that it is not colour alone that says so. */
  .tool .path {
    display: inline-block;
    min-height: 0;
    border-radius: 2px;
    text-align: left;
    text-decoration: underline;
    text-decoration-color: var(--hair);
    text-underline-offset: 2px;
    white-space: nowrap;
  }
  .tool .path:hover {
    text-decoration-color: currentColor;
  }
  /* A failure is read whole, however long its reason. */
  .tool.failed {
    flex-wrap: wrap;
    white-space: normal;
    overflow-wrap: anywhere;
    color: var(--danger);
  }
  .tool.failed > * {
    flex: 0 1 auto;
  }
  /* Said by the glyph to the eye, and by the word to everyone else. */
  .spoken {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  .outcome {
    display: inline-flex;
    align-items: baseline;
    gap: 0.5ch;
    width: fit-content;
    border: 1px solid var(--hair);
    border-radius: var(--radius-control);
    padding: 0 var(--sp-1);
    font-size: var(--fs-caption);
    color: var(--text-faint);
  }
  .outcome.denied {
    border-color: var(--danger);
    color: var(--danger);
  }
  .byFull {
    color: var(--danger);
  }
  .sysLine.account {
    flex-wrap: wrap;
    color: var(--text);
  }
  .sysLine .governing {
    display: inline-flex;
    flex-wrap: wrap;
    gap: var(--sp-1);
    align-items: baseline;
  }
  .sysLine .governing code {
    font-family: var(--font-mono);
    background: var(--surface-2);
    border-radius: var(--radius-control);
    padding: 0 var(--sp-1);
  }
  .sysLine[data-autonomy]:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  /* Opens to the rule, and says so without a marker on every row. */
  .outcome summary {
    cursor: pointer;
    list-style: none;
    text-decoration: underline dotted;
  }
  .outcome.waits {
    color: var(--warn);
  }
  .outcome summary::-webkit-details-marker {
    display: none;
  }
  .facts {
    padding: 0 var(--sp-3);
    font-size: var(--fs-caption);
    color: var(--text-faint);
  }
  .facts summary {
    cursor: pointer;
  }
  .sysText {
    display: flex;
    gap: var(--sp-2);
    align-items: baseline;
    min-width: 0;
  }
  .plan {
    margin: 0;
    padding-left: var(--sp-4);
    color: var(--text-muted);
  }
  .turn .stop {
    font-size: var(--fs-caption);
    color: var(--text-faint);
  }
  .card {
    margin: var(--sp-1) var(--sp-3);
    display: grid;
    gap: var(--sp-1);
    border: 1px solid var(--warn);
    border-radius: var(--radius-panel);
    padding: var(--sp-2) var(--sp-3);
    /* Hard rule: a permission never animates its layout. */
    transition: none !important;
  }
  .card.resolved {
    border-color: var(--hair);
  }
  .emptyTurn {
    margin: var(--sp-1) var(--sp-3);
    display: flex;
    gap: var(--sp-2);
    align-items: baseline;
    border: 1px dashed var(--warn);
    border-radius: var(--radius-panel);
    padding: var(--sp-2) var(--sp-3);
  }
  .emptyTurn .glyph {
    color: var(--warn);
  }
  .emptyHead {
    margin: 0;
    font-size: var(--fs-caption);
    font-weight: 600;
    color: var(--warn);
  }
  .cardHead {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    font-size: var(--fs-caption);
    color: var(--warn);
  }
  .card.resolved .cardHead {
    color: var(--text-faint);
  }
  .cardMeta {
    margin: 0;
    font-size: var(--fs-caption);
    color: var(--text-muted);
  }
  .sysLine {
    display: flex;
    gap: var(--sp-2);
    align-items: baseline;
    padding: 1px var(--sp-3);
    font-size: var(--fs-caption);
    color: var(--text-muted);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .line {
    /* The log is listed whole, and only the rows in view are laid out. */
    content-visibility: auto;
    contain-intrinsic-height: auto calc(1.45em + 2px);
    display: flex;
    gap: var(--sp-2);
    align-items: baseline;
    padding: 1px var(--sp-3);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .line:hover {
    background: var(--surface-2);
  }
  .line.hit {
    background: var(--tint-info);
  }
  .line.cut {
    color: var(--danger);
    font-style: italic;
  }
  .ts {
    flex: none;
  }
  .glyph {
    flex: none;
  }
  .kind {
    flex: none;
    color: var(--text-muted);
  }
  .text {
    flex: 1;
  }
  .expand,
  .copyOne {
    flex: none;
    font-size: var(--fs-caption);
    opacity: 0.7;
  }
  .tone-accent .glyph {
    color: var(--accent);
  }
  .tone-ok .glyph {
    color: var(--ok);
  }
  .tone-warn .glyph {
    color: var(--warn);
  }
  .tone-danger .glyph {
    color: var(--danger);
  }
  .tone-info .glyph {
    color: var(--info);
  }
  .tone-faint .glyph,
  .faint {
    color: var(--text-faint);
  }
  .danger {
    margin: 0;
    color: var(--danger);
  }
  .composer {
    width: 100%;
    max-width: 980px;
    margin-inline: auto;
    display: grid;
    gap: var(--sp-1);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-panel);
    padding: var(--sp-2);
    /* So the working light can sit behind the frame. */
    position: relative;
  }
  .composer:focus-within {
    border-color: var(--accent);
  }
  /* The session runs with no questions: an edge of the mode's tone, still. The
     chip inside says it in words; this only keeps it from being overlooked. */
  .composer.full {
    box-shadow: inset 3px 0 0 var(--danger);
  }

  .modeChip {
    font-size: var(--fs-caption);
    color: var(--text-muted);
    border: 1px solid var(--hair);
    border-radius: var(--radius-control);
    padding: 0 var(--sp-1);
    white-space: nowrap;
  }
  .modeWarn {
    font-size: var(--fs-caption);
    color: var(--warn);
  }
  /* The live-change controls. Inline with the chips they sit beside, and
     static: nothing here may move under the cursor while a permission is being
     decided, which is the standing rule of this whole region. */
  .liveOption {
    display: inline-flex;
    align-items: center;
    gap: var(--sp-1);
    font-size: var(--fs-caption);
    color: var(--text-muted);
  }
  .liveOption select { max-width: 24ch; min-height: 28px; }
  .liveOption select,
  .liveOption input {
    font: inherit;
    color: var(--text);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    padding: 0 var(--sp-1);
  }
  .liveOption select:disabled,
  .liveOption input:disabled {
    opacity: 0.6;
  }
  /* The ambient working indicator (design-system.md, "Ambient working
     indicator"): a clipped layer behind an opaque composer, so only the pixels
     that overflow its frame are seen. */
  .wind {
    position: absolute;
    inset: -2px;
    z-index: -1;
    border-radius: inherit;
    overflow: hidden;
    pointer-events: none;
  }
  .wind::before {
    content: "";
    position: absolute;
    top: 50%;
    left: 50%;
    width: 200%;
    aspect-ratio: 1;
    background: conic-gradient(
      from 0deg,
      transparent 0deg,
      var(--mel-aegean) 60deg,
      var(--mel-wind) 110deg,
      transparent 170deg
    );
    animation: composer-wind var(--dur-ambient) linear infinite;
  }
  @keyframes composer-wind {
    from {
      transform: translate(-50%, -50%) rotate(0turn);
    }
    to {
      transform: translate(-50%, -50%) rotate(1turn);
    }
  }
  /* E flow: the words arrive as they arrive; the cursor marks their edge
     and stays still (senales-de-vida D4). */
  .cursor {
    color: var(--text-faint);
    margin-left: 1px;
  }
  .working {
    display: flex;
    align-items: baseline;
    gap: var(--sp-1);
    color: var(--text-faint);
    font-size: var(--fs-dense);
  }
  /* Clocks count in tabular figures, so a ticking second never shifts what
     follows it. */
  .clock {
    font-variant-numeric: tabular-nums;
  }
  /* B arrival: a new item of the conversation fades in and nothing moves.
     The permission card is not one of them: it is where a decision is made,
     and it arrives still (senales-de-vida D1). */
  .arrive {
    animation: arrive var(--dur-1) var(--ease-out);
  }
  /* Removed, not frozen (design D3). */
  @media (prefers-reduced-motion: reduce) {
    .wind {
      display: none;
    }
    .composer.busy {
      border-color: var(--accent);
    }
    .arrive {
      animation: none;
    }
  }
  .composer textarea {
    border: 0;
    background: transparent;
    resize: none;
    padding: var(--sp-1) var(--sp-2);
    font-family: var(--font-ui);
    font-size: var(--fs-body);
  }
  .fieldRoom {
    height: calc(2lh + 2 * var(--sp-1));
    font-size: var(--fs-body);
  }
  .composer textarea:focus-visible {
    outline: none;
  }
  .adjust { font-size: var(--fs-dense); color: var(--text-muted); gap: 6px; padding: 3px 8px; }
  .adjust[aria-expanded=true] { color: var(--accent); }
  .advanced { display:flex; gap:8px; align-items:center; flex-wrap:wrap; order:5; width:100%; border-top:1px solid var(--hair); padding-top:8px; }
  .advanced .end { color:var(--danger); font-size:var(--fs-dense); margin-left:auto; }
  .composerRow {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--sp-2);
    /* As tall as the buttons it will hold, before it holds them. */
    min-height: calc(1.45 * var(--fs-dense) + 2 * var(--sp-1) + 2px);
  }
  .state {
    flex: 1 1 max-content;
    min-width: 0;
    display: flex;
    gap: var(--sp-2);
    flex-wrap: wrap;
    font-size: var(--fs-caption);
    overflow-wrap: anywhere;
  }
  .queued {
    color: var(--info);
  }
  .waiting {
    color: var(--warn);
  }
  .refusedText {
    color: var(--danger);
  }
  .remedy {
    color: var(--info);
  }
  .turnActions {
    margin-left: auto;
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--sp-2);
  }
  .turnActions .stop { color: var(--danger); font-size: var(--fs-dense); }
  .composerRow .primary {
    font-size: var(--fs-dense);
  }
  /* The key beside the word it performs, as the palette's is in the top bar. */
  .turnActions button:has(kbd) {
    align-items: center;
  }
  .turnActions kbd {
    font: inherit;
    font-size: var(--fs-caption);
    font-weight: 400;
    padding: 0 5px;
    border: 1px solid color-mix(in srgb, currentColor 40%, transparent);
    border-radius: 3px;
    white-space: nowrap;
  }
  .empty {
    margin: var(--sp-3);
  }
  .follow {
    position: absolute;
    right: var(--sp-6);
    bottom: var(--sp-6);
    border-color: var(--accent);
    color: var(--accent);
    background: var(--surface);
  }
</style>
