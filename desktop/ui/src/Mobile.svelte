<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  // The mobile companion: the Agent Boss's remote post (companero-movil D1, D6;
  // companero-que-conecta D4, D7).
  //
  // Not the desktop shell made small. The sidebar, the tabs and the three zones
  // exist because there is a mouse and 1,280 pixels; what is reused is
  // everything below them — the stores, the catalogue, the decision modules —
  // which is almost everything that matters. What is the companion's own is
  // the pairing: the key to authorise, the destination to dial, and the
  // actor's life, which is this app's time in front.
  import { Channel, invoke } from "@tauri-apps/api/core";
  import { onMount, tick, untrack } from "svelte";
  import { get } from "svelte/store";
  import { conn, request, resetConnection, startConnListener } from "./lib/daemon";
  import { t } from "./lib/i18n";
  import RemoteAccount from "./lib/views/RemoteAccount.svelte";
  import Icon from "./lib/components/Icon.svelte";
  import StatusBadge from "./lib/components/StatusBadge.svelte";
  import ConfirmDialog from "./lib/components/ConfirmDialog.svelte";
  import FullMark from "./lib/components/FullMark.svelte";
  import MobileAutonomy from "./lib/components/MobileAutonomy.svelte";
  import MobileSessionChanges from "./lib/components/MobileSessionChanges.svelte";
  import MobileSessionLog from "./lib/components/MobileSessionLog.svelte";
  import MobileSessionRecord from "./lib/components/MobileSessionRecord.svelte";
  import MobileSessionTasks from "./lib/components/MobileSessionTasks.svelte";
  import MobileReviewDiff from "./lib/components/MobileReviewDiff.svelte";
  import PauseComposer from "./lib/components/PauseComposer.svelte";
  import { stretches } from "./lib/conversation-store";
  import { conversationIdOf, conversationOf, rowOf, shownState } from "./lib/conversations";
  import PermissionAsk from "./lib/components/PermissionAsk.svelte";
  import Notices from "./lib/components/Notices.svelte";
  import { NOTICE_LIVES, type NoticeTarget } from "./lib/notices";
  import { noticeSettings } from "./lib/notice-settings";
  import { setNoticeLifeChoice, uiState } from "./lib/ui-state";
  import { agentLabelOf, agentNameOf, configurationOf } from "./lib/tree";
  import { DESTINATIONS, TOUCH_MIN_PX, type MobileView } from "./lib/mobile-nav";
  import { SESSION_SHEETS, sheetLabel, type SessionSheet } from "./lib/mobile-sheets";
  import { actions, pairing, worthSending } from "./lib/mobile-pair";
  import {
    activeProject,
    allSessions,
    decidePending,
    decidingPermissions,
    pending,
    pendingStatus,
    pushNotice,
    refreshPending,
    refreshSessions,
    resetCompanionSnapshots,
    sessionListStatus,
    setAutonomy,
    startIncomingRouter,
    viewedSession,
    isLive,
    type ListedMode,
    type PermissionRule,
    type ReadStatus,
    type SessionInfo,
    type SessionState,
  } from "./lib/stores";

  let view: MobileView = $state("sessions");
  let content: HTMLElement | undefined = $state();
  let confirmHost: { destination: string; detail: string; rescan?: boolean } | null = $state(null);
  let qrBusy = $state(false);
  let qrCode: { destination: string; code: string } | null = $state(null);
  let qrManual = $state(false);
  let qrError = $state("");
  type QrProgress = { stage: "code"; destination: string; code: string }
    | { stage: "hostChanged"; destination: string };
  let sessionScroll = 0;
  let reviewScroll = 0;
  let previousEndpoint: string | undefined;

  /** This app's line for `authorized_keys`, or why there is none. */
  let keyLine: string | null = $state(null);
  let keyError: string | null = $state(null);
  /** The destination the host remembers, as typed; `null` means unpaired. */
  let remembered: string | null = $state(null);
  /** What the destination field holds. */
  let typed = $state("");
  /** How many times the actor said unreachable since the last connect. */
  let attempts = $state(0);
  /**
   * The user cancelled: coming back to the front does not redial until they
   * connect again on purpose. The destination stays remembered on disk.
   */
  let cancelled = $state(false);

  const connected = $derived($conn.state === "connected");
  /** The pairing screen's state, or null once connected. */
  const paired = $derived(pairing(remembered, $conn, attempts));

  /**
   * Reconciling after the app comes back, and never trusting what was on screen.
   *
   * Suspended is not connected (design D4): nothing holds the socket in the
   * background, so what was shown before is a memory of a different moment. The
   * state is asked for again before anything is presented as current.
   */
  async function reconcile() {
    await Promise.all([
      refreshSessions().catch(() => {}),
      refreshPending().catch(() => {}),
    ]);
  }

  /**
   * Dials `destination`. The host parses it first and refuses, with the shape
   * it wanted, anything that is not `user@host[:port]`; what it accepts it
   * remembers, and from then on coming back to the front redials it.
   */
  async function connect(destination: string) {
    destinationError = "";
    cancelled = false;
    const target = destination.trim();
    const invitation = target.startsWith("meltemi-lan:1:");
    if (invitation || (previousEndpoint !== undefined && target !== remembered)) clearHostWork();
    resetConnection();
    try {
      if (invitation) {
        remembered = await invoke<string>("companion_pair", { invitation: target });
      } else {
        await invoke("companion_connect", { destination: target });
        remembered = target;
      }
      typed = remembered;
      attempts = 0;
    } catch (raw) {
      // The destination was refused as written: said beside its field, which
      // is opened so that both are in sight.
      destinationError = `${$t("common.error")}: ${String(raw)}`;
      qrManual = true;
    }
  }

  async function scanQr() {
    if (qrBusy) return;
    qrBusy = true;
    qrError = "";
    const progress = new Channel<QrProgress>();
    progress.onmessage = (step) => {
      if (step.stage === "hostChanged") {
        confirmHost = {
          destination: step.destination,
          detail: $t("mobile.refused.hostKeyChanged", { destination: step.destination }),
          rescan: true,
        };
      } else if (document.visibilityState === "visible") {
        qrCode = step;
      } else {
        void invoke("companion_cancel_pairing").catch(() => {});
      }
    };
    let result: string | null = null;
    try {
      result = await invoke<string | null>("companion_scan_pairing", {
        prompt: $t("mobile.qr.prompt"), progress,
      });
      if (result) {
        remembered = typed = result;
        cancelled = false;
        attempts = 0;
        view = "sessions";
      }
    } catch (cause) {
      if (String(cause) === "Camera unavailable.") {
        qrManual = true;
        qrError = $t("mobile.qr.unavailable");
      } else {
        qrError = String(cause);
      }
    } finally {
      qrCode = null;
      qrBusy = false;
      if (!result && !confirmHost && remembered && !cancelled && !connected
        && document.visibilityState === "visible") {
        void connect(remembered);
      }
    }
  }

  async function confirmHostChange() {
    const target = confirmHost;
    if (!target) return;
    if (!target.rescan) {
      await forgetHostAndConnect(target.destination);
      return;
    }
    confirmHost = null;
    try {
      await invoke("companion_forget_host", { destination: target.destination });
      qrError = $t("mobile.qr.scanAgain");
    } catch (cause) {
      qrError = String(cause);
    }
  }

  /** Ends the actor; the destination stays on disk for a deliberate retry. */
  async function cancel() {
    cancelled = true;
    remembered = null;
    await invoke("companion_disconnect").catch(() => {});
  }

  /** Forgets the destination for good, and ends the actor with it. */
  async function forgetDestination() {
    try {
      await invoke("companion_forget_destination");
      clearHostWork();
      resetConnection();
      remembered = null;
      typed = "";
      attempts = 0;
      pushNotice($t("mobile.pair.forgotten"), "info");
    } catch (raw) {
      pushNotice(`${$t("common.error")}: ${String(raw)}`, "danger");
    }
  }

  /**
   * Forgets a host's key and dials again. The only way past a changed host
   * key, and a person's choice — the actor never takes it by itself.
   */
  async function forgetHostAndConnect(destination: string) {
    confirmHost = null;
    try {
      await invoke("companion_forget_host", { destination });
      clearHostWork();
      await connect(destination);
    } catch (raw) {
      pushNotice(`${$t("common.error")}: ${String(raw)}`, "danger");
    }
  }

  async function dismissHostConfirmation() {
    confirmHost = null;
    await tick();
    document.getElementById("mobile-forget-host")?.focus();
  }

  /** The public half, to the clipboard; the line itself stays selectable. */
  async function copyKey() {
    if (!keyLine) return;
    try {
      await navigator.clipboard.writeText(keyLine);
      pushNotice($t("mobile.pair.copied"), "info");
    } catch {
      pushNotice($t("mobile.pair.copyFailed"), "danger");
    }
  }

  // The actor's reports, counted here: the backoff is its own business, and
  // the honest thing to show is how many times it tried and what it last said.
  $effect(() => {
    const state = $conn;
    untrack(() => {
      if (state.state === "unreachable") attempts += 1;
      else if (state.state === "connected") attempts = 0;
    });
  });

  // A new connection must establish fresh snapshots before it can take decisions.
  $effect(() => {
    const connection = $conn;
    untrack(() => {
      resetCompanionSnapshots();
      if (connection.state !== "connected") return;
      if (previousEndpoint !== undefined && previousEndpoint !== connection.endpoint) {
        clearHostWork();
      }
      previousEndpoint = connection.endpoint;
      void reconcile();
    });
  });

  onMount(() => {
    const cleanups = [
      startConnListener(),
      startIncomingRouter((key, vars) => get(t)(key, vars)),
    ];

    try {
      const kept = localStorage.getItem(LIFE_KEY);
      if (kept !== null) setNoticeLifeChoice(Number(kept));
    } catch {
      // No storage to read: the default life stands.
    }

    let disposed = false;
    void (async () => {
      await Promise.all(cleanups);
      if (disposed) return;
      try {
        keyLine = await invoke<string>("companion_key");
      } catch (raw) {
        keyError = String(raw);
      }
      const known = await invoke<string | null>("companion_destination").catch(() => null);
      if (!disposed && known) {
        typed = known;
        await connect(known);
      }
    })();

    // Suspended is not connected (D4): leaving the front ends the actor, and
    // coming back redials the remembered destination — unless the person
    // cancelled, in which case connecting again is theirs to do.
    const onVisible = () => {
      if (document.visibilityState === "visible") {
        if (remembered && !cancelled && !qrBusy && !confirmHost) void connect(remembered);
      } else {
        resetConnection();
        resetCompanionSnapshots();
        ++laneRevision;
        lanesStatus = "loading";
        void invoke("companion_disconnect").catch(() => {});
      }
    };
    document.addEventListener("visibilitychange", onVisible);

    return () => {
      disposed = true;
      document.removeEventListener("visibilitychange", onVisible);
      for (const cleanup of cleanups) void cleanup.then((unlisten) => unlisten());
    };
  });

  function attentionRank(state: SessionState) {
    if (state === "waiting_permission") return 2;
    return Number(isLive(state));
  }
  const orderedSessions = $derived([...$allSessions].sort(
    (left, right) => attentionRank(right.state) - attentionRank(left.state),
  ));
  const sessionsById = $derived(new Map($allSessions.map((session) => [session.sessionId, session])));

  let openedSessionId: string | null = $state(null);
  let lastOpenedSession: SessionInfo | undefined = $state.raw();
  // The phone holds a conversation, by its id: continuing it opens its next
  // stretch and the same screen follows (conversacion-que-continua D10).
  const currentSession = $derived(openedSessionId ? rowOf($allSessions, openedSessionId, $stretches) : undefined);
  const openedSession = $derived(currentSession ?? (
    $sessionListStatus !== "ready" && lastOpenedSession && conversationIdOf(lastOpenedSession) === openedSessionId
      ? lastOpenedSession : undefined
  ));
  $effect(() => {
    if (currentSession || $sessionListStatus === "ready") lastOpenedSession = currentSession;
  });
  let focusedPermissionId: string | null = $state(null);
  const shownPermissions = $derived(focusedPermissionId
    ? $pending.filter((item) => item.requestId === focusedPermissionId)
    : $pending);
  /** What still waits for a person, said from every destination: the phone has no
      tray in sight and no other sign of it inside the app. */
  const waitingCount = $derived($pending.filter((item) => !item.expired).length);
  const sessionPermission = $derived($pendingStatus === "ready" &&
    $pending.find((item) => item.sessionId === openedSession?.sessionId && !item.expired));
  let drafts: Record<string, string> = $state({});
  let sending = $state(false);
  /** Why the destination was refused, said beside its field. */
  let destinationError = $state("");
  /** Why an instruction could not be sent, said beside where it was written. */
  let directError = $state("");
  /** The autonomy chosen for the next stretch of a paused conversation. */
  let pauseMode: ListedMode | undefined = $state();
  /** The report as it travels: `undefined` lets the daemon decide, "" sends none. */
  let pauseReport: string | undefined = $state();
  /** The instruction that did not go out and may be sent again, as the thread read it. */
  let resendable: string | null = $state(null);

  // ---- the notices of the phone (avisos-que-se-van D10) ---------------------
  // The same region as the desktop's, at the top: below are the navigation and
  // where one writes. It replaces the line that said things and never left.
  let shell: HTMLElement | undefined = $state();

  /** The room the notices may take: under the heading, above the navigation. */
  function noticeFrame() {
    const page = shell?.querySelector("main");
    const bar = shell?.querySelector(":scope > nav");
    const top = page?.getBoundingClientRect().top ?? 0;
    const inset = page ? parseFloat(getComputedStyle(page).paddingTop) || 0 : 0;
    const heading = page?.querySelector("h1")?.getBoundingClientRect();
    return {
      // Under the heading while it is on screen; under the notch otherwise.
      top: Math.max(top + inset - 8, heading && heading.bottom > top ? heading.bottom : 0),
      bottom: bar?.getBoundingClientRect().top ?? window.innerHeight,
    };
  }

  /** A notice that names a session opens it. */
  function goToNotice(target: NoticeTarget) {
    if (target.type !== "session") return;
    view = "sessions";
    void openSession(target.sessionId);
  }

  // The session on screen, said to the stores: the corner says nothing of what
  // its own conversation already shows.
  $effect(() => {
    viewedSession.set(view === "sessions" ? (openedSession?.sessionId ?? openedSessionId) : null);
  });

  // How long a notice lives is the one thing chosen here; the corner is not.
  // The companion has no state file of its own, so the choice is kept where
  // its language is: in this webview's storage.
  const LIFE_KEY = "meltemi.noticeLife";
  const noticeLife = $derived(noticeSettings($uiState).life);
  function chooseLife(seconds: number) {
    setNoticeLifeChoice(seconds);
    try {
      localStorage.setItem(LIFE_KEY, String(seconds));
    } catch {
      // A storage that refuses keeps the choice for this run only.
    }
  }

  function clearHostWork() {
    openedSessionId = null;
    lastOpenedSession = undefined;
    focusedPermissionId = null;
    reviewing = null;
    adopting = null;
    reviewProject = "";
    ++laneRevision;
    lanes = [];
    drafts = {};
  }

  async function openSession(sessionId: string) {
    sessionScroll = content?.scrollTop ?? 0;
    openedSessionId = conversationOf($stretches, sessionId);
    sheet = null;
    sheetMenu = false;
    await tick();
    content?.scrollTo(0, 0);
    document.getElementById("mobile-session-title")?.focus({ preventScroll: true });
  }

  /** What of the opened session is on screen in its place: one of its sheets. */
  let sheet: SessionSheet | null = $state(null);
  let sheetMenu = $state(false);
  let sheetScroll = 0;

  /** Shows or hides what the session offers besides itself. Where one was
      reading is taken before the entries move the page under the thumb. */
  function toggleSheetMenu() {
    if (!sheetMenu) sheetScroll = content?.scrollTop ?? 0;
    sheetMenu = !sheetMenu;
  }

  async function openSheet(which: SessionSheet) {
    sheetMenu = false;
    sheet = which;
    await tick();
    content?.scrollTo(0, 0);
    document.getElementById("mobile-sheet-title")?.focus({ preventScroll: true });
  }

  /** Back to the session, where one was reading it. */
  async function closeSheet() {
    sheet = null;
    await tick();
    content?.scrollTo(0, sheetScroll);
    document.getElementById("mobile-session-more")?.focus({ preventScroll: true });
  }

  async function closeSession() {
    const id = openedSession?.sessionId ?? openedSessionId;
    openedSessionId = null;
    sheet = null;
    sheetMenu = false;
    await tick();
    content?.scrollTo(0, sessionScroll);
    document.getElementById("mobile-session-" + id)?.focus({ preventScroll: true });
  }

  /**
   * Approving or denying one request, explicitly, by request.
   *
   * The same method the desktop and the terminal call, with the same effect —
   * which is the subset rule holding: this surface is not the only consumer of
   * anything (design D5).
   */
  async function decide(requestId: string, optionId: string, rule?: PermissionRule) {
    try {
      if (await decidePending(requestId, optionId, rule)) {
        pushNotice($t("mobile.permissions.decided"), "info");
      }
    } catch (raw) {
      failed(raw);
    }
  }

  function failed(raw: unknown) {
    const e = raw as { message?: string };
    pushNotice(`${$t("common.error")}: ${e?.message ?? String(raw)}`, "danger");
  }

  /** One worktree of the active project, as `worktree/list` reports it. */
  interface Lane {
    change: string;
    task?: string;
    branch?: string;
    path: string;
  }

  let lanes: Lane[] = $state([]);
  let lanesStatus: ReadStatus = $state("loading");
  let laneRevision = 0;
  const projectRoots = $derived([...new Set([$activeProject, ...$allSessions.map((session) => session.projectRoot)]
    .filter((root): root is string => Boolean(root)))]);
  let reviewProject = $state("");
  const reviewRoot = $derived(projectRoots.includes(reviewProject) ? reviewProject : (projectRoots[0] ?? ""));
  let reviewing: { lane: Lane; root: string } | null = $state(null);
  let adopting: { lane: Lane; root: string; file: string } | null = $state(null);
  let adoptingBusy = $state(false);

  async function openLane(lane: Lane) {
    reviewScroll = content?.scrollTop ?? 0;
    reviewing = { lane, root: reviewRoot };
    await tick();
    content?.scrollTo(0, 0);
    document.getElementById("mobile-review-title")?.focus({ preventScroll: true });
  }

  async function closeLane() {
    const path = reviewing?.lane.path;
    reviewing = null;
    await tick();
    content?.scrollTo(0, reviewScroll);
    if (path) document.getElementById("mobile-lane-" + path)?.focus({ preventScroll: true });
  }

  /** Reads the lanes of the active project, on demand and never on a timer. */
  async function readLanes() {
    const revision = ++laneRevision;
    const root = reviewRoot;
    lanesStatus = "loading";
    if (!root) {
      lanes = [];
      return;
    }
    try {
      const answer = await request<{ worktrees?: Lane[] }>("worktree/list", {
        projectRoot: root,
      });
      if (revision !== laneRevision) return;
      lanes = answer.worktrees ?? [];
      lanesStatus = "ready";
    } catch {
      if (revision === laneRevision) lanesStatus = "error";
    }
  }

  $effect(() => {
    const root = reviewRoot;
    if (connected && view === "review" && root) void untrack(readLanes);
    else {
      ++laneRevision;
      lanesStatus = "loading";
    }
  });

  /**
   * Adopting one file from a lane, and only after the user confirms.
   *
   * Two gates, on purpose. This surface asks first — the dialog below — and the
   * daemon asks again: `worktree/merge-file` takes `confirm`, and without it it
   * refuses. Adopting is a governed decision and traced like any merge; what it
   * is NOT is editing, and there is nowhere here to type content.
   */
  async function adopt({ lane, root, file }: NonNullable<typeof adopting>) {
    if (adoptingBusy || !connected) return;
    adoptingBusy = true;
    try {
      await request("worktree/merge-file", {
        projectRoot: root,
        target: root,
        source: lane.path,
        file,
        confirm: true,
      });
      pushNotice($t("mobile.review.adopted"), "info");
    } catch (raw) {
      const e = raw as { message?: string };
      pushNotice(`${$t("common.error")}: ${e?.message ?? String(raw)}`, "danger");
    } finally {
      adopting = null;
      adoptingBusy = false;
    }
  }

  /**
   * Sending an instruction to a session that already exists.
   *
   * Directing, not authoring: this is text for the agent, and no file is
   * written from here. The spec's line is between deciding and redacting, and
   * an instruction is on the deciding side.
   */
  async function direct(sessionId: string, again?: string, handoff?: string) {
    const text = again ?? drafts[sessionId]?.trim();
    if (!text || sending || !connected || $sessionListStatus !== "ready") return;
    sending = true;
    directError = "";
    // A paused conversation is continued by the same verb, detached: the field
    // is free as soon as the stretch exists (conversacion-que-continua D4, P5).
    const paused = openedSession?.pause !== undefined && !isLive(openedSession.state);
    const report = handoff ?? (paused ? pauseReport : undefined);
    try {
      await request("session/direct", {
        sessionId,
        instruction: text,
        ...(paused ? { detach: true } : {}),
        ...(paused && pauseMode !== undefined ? { mode: pauseMode } : {}),
        ...(paused && report !== undefined ? { handoff: report } : {}),
      });
      if (again === undefined) delete drafts[sessionId];
      pauseMode = undefined;
      pauseReport = undefined;
      pushNotice($t("mobile.direct.sent"), "info");
    } catch (raw) {
      const e = raw as { message?: string };
      // The instruction is still written: why it did not go stays beside it.
      directError = `${$t("common.error")}: ${e?.message ?? String(raw)}`;
    } finally {
      sending = false;
    }
  }
</script>

{#snippet dataStatus(status: ReadStatus, retry: () => void)}
  {#if status === "error"}
    <div class="actions sync" role="status">
      <span>{$t("mobile.sync.failed")}</span>
      <button onclick={retry}>{$t("mobile.sync.retry")}</button>
    </div>
  {:else}
    <p class="hint sync" role="status">{$t(status === "ready" ? "mobile.sync.ready" : "mobile.sync.loading")}</p>
  {/if}
{/snippet}

<!-- This app's key, which is the only half that leaves. Rendered once in the
     source and shown wherever it is needed, so the rule "no field pastes a
     private key" stays a rule about one block. -->
{#snippet keyBlock()}
  <div class="field">
    <span class="label">{$t("mobile.pair.key")}</span>
    {#if keyLine}
      <code class="key">{keyLine}</code>
      <div class="actions">
        <button onclick={() => void copyKey()}>
          <Icon name="copy" size={16} />
          {$t("mobile.pair.copy")}
        </button>
      </div>
    {:else if keyError}
      <p class="hint">{$t("mobile.pair.keyMissing", { error: keyError })}</p>
    {/if}
  </div>
{/snippet}

<!-- The destination, which is the companion's second and last text field: a
     place to go, not content for a file. The host parses it; this only keeps
     an empty one from being sent. -->
{#snippet destinationField()}
  <div class="field">
    <label class="label" for="destination">{$t("mobile.pair.destination")}</label>
    <input
      id="destination"
      type="text"
      bind:value={typed}
      placeholder={$t("mobile.pair.placeholder")}
      autocapitalize="off"
      autocorrect="off"
      spellcheck="false"
      enterkeyhint="go"
      onkeydown={(event) => {
        if (event.key === "Enter" && worthSending(typed)) void connect(typed);
      }}
    />
    <div class="actions">
      <button class="primary" disabled={!worthSending(typed)} onclick={() => void connect(typed)}>
        {$t("mobile.pair.connect")}
      </button>
      {#if remembered}
        <button onclick={() => void forgetDestination()}>
          {$t("mobile.pair.forgetDestination")}
        </button>
      {/if}
    </div>
    {#if destinationError}<p class="hint detail" role="alert">{destinationError}</p>{/if}
  </div>
{/snippet}

{#snippet qrLink()}
  <div class="field">
    {#if qrCode}
      <div role="status">
        <p>{$t("mobile.qr.compare", { destination: qrCode.destination })}</p>
        <output class="qr-code">{qrCode.code}</output>
      </div>
      <button onclick={() => void invoke("companion_cancel_pairing").catch(() => {})}>
        {$t("mobile.pair.cancel")}
      </button>
    {:else}
      <button class="primary" disabled={qrBusy} onclick={() => void scanQr()}>{$t("mobile.qr.scan")}</button>
    {/if}
    {#if qrError}<p class="hint" role="alert">{qrError}</p>{/if}
  </div>
{/snippet}

{#snippet manualLink()}
  <details bind:open={qrManual}>
    <summary>{$t("lan.qr.manual")}</summary>
    <p class="hint">{$t("mobile.nochannel.how")}</p>
    {@render keyBlock()}
    {@render destinationField()}
  </details>
{/snippet}

<div class="app" bind:this={shell} style:--touch-min={`${TOUCH_MIN_PX}px`}>
  {#if paired && view !== "settings" && !(view === "sessions" && openedSession &&
    paired.kind === "connecting")}
    <!-- Without a channel there is nothing to show, and that is deliberate.
         This screen says what is missing and how it is fixed — and offers the
         way, right here: the key, the destination, connect. It is not an
         error, and it offers no other way in. -->
    <main class="pairing">
      <h1>{$t("mobile.nochannel.title")}</h1>
      <p>{$t("mobile.nochannel.body")}</p>
      {@render qrLink()}
      {@render manualLink()}
      {#if paired.kind === "unpaired"}
        <p class="hint">{$t("mobile.pair.sameNetwork")}</p>
      {:else if paired.kind === "connecting"}
        <!-- A glyph of connection, not of error: nothing failed. The count
             and the last word are the actor's; no timer is invented here. -->
        <p class="status" role="status">
          <Icon name="refresh" size={16} />
          {$t("mobile.pair.connecting", { destination: paired.destination, attempt: paired.attempt })}
        </p>
        {#if paired.detail}
          <p class="hint detail">{paired.detail}</p>
        {/if}
        <div class="actions">
          <button onclick={() => void cancel()}>{$t("mobile.pair.cancel")}</button>
        </div>
      {:else}
        <!-- Refused for good. The actor has stopped; what happens next is a
             person's choice, and the destructive one is not under the thumb. -->
        <p class="status" role="alert">
          <Icon name="warning" size={16} />
          {paired.cause === "hostKeyChanged"
            ? $t("mobile.refused.hostKeyChanged", { destination: paired.destination })
            : $t("mobile.refused.rejected", { destination: paired.destination })}
        </p>
        <p class="hint detail">{paired.detail}</p>
        {#if actions(paired).includes("copyKey") && !qrManual}
          {@render keyBlock()}
        {/if}
        <div class="actions wrap">
          {#each actions(paired) as action (action)}
            {#if action === "forgetHost"}
              <button id="mobile-forget-host" onclick={() => (confirmHost = { destination: paired.destination, detail: paired.detail })}>
                {$t("mobile.refused.forgetHost")}
              </button>
            {:else if action === "stay"}
              <button class="primary" onclick={() => void cancel()}>
                {$t("mobile.refused.stay")}
              </button>
            {:else if action === "retry"}
              <button class="primary" onclick={() => void connect(paired.destination)}>
                {$t("mobile.refused.retry")}
              </button>
            {/if}
          {/each}
        </div>
      {/if}
    </main>
  {:else}
    <main bind:this={content}>
      {#if view === "sessions"}
        {#if openedSession}
          {#if sheet}
            <!-- One thing of the session, full screen, with its way back. -->
            <div class="actions">
              <button onclick={() => void closeSheet()}>{$t("mobile.back.session")}</button>
            </div>
            <h1 id="mobile-sheet-title" tabindex="-1">{$t(sheetLabel(sheet))}</h1>
            <p class="hint detail">{openedSession.title || openedSession.sessionId}</p>
            {#key openedSession.sessionId + sheet}
              {#if sheet === "changes"}
                <MobileSessionChanges session={openedSession} />
              {:else if sheet === "log"}
                <MobileSessionRecord session={openedSession} />
              {:else}
                <MobileSessionTasks session={openedSession} />
              {/if}
            {/key}
          {/if}
          <!-- The session stays under its sheet, as it was: coming back finds
               what was being read, and what was being written, where it was. -->
          <div hidden={sheet !== null}>
          <div class="actions">
            <button onclick={() => void closeSession()}>{$t("mobile.back.sessions")}</button>
            <button id="mobile-session-more" class="more" aria-haspopup="menu" aria-expanded={sheetMenu}
              aria-label={$t("mobile.session.more")} onclick={toggleSheetMenu}>
              <Icon name="plus" size={18} />
            </button>
          </div>
          {#if sheetMenu}
            <div class="actions wrap" role="menu" tabindex="-1" aria-label={$t("mobile.session.more")}
              onkeydown={(event) => {
                if (event.key !== "Escape") return;
                sheetMenu = false;
                document.getElementById("mobile-session-more")?.focus();
              }}>
              {#each SESSION_SHEETS as entry (entry.id)}
                <button role="menuitem" onclick={() => void openSheet(entry.id)}>{$t(entry.label)}</button>
              {/each}
            </div>
          {/if}
          <h1 id="mobile-session-title" tabindex="-1">{openedSession.title || openedSession.sessionId}</h1>
          <StatusBadge state={shownState(openedSession)} />
          {#if openedSession.mode === "full"}
            <span class="unasked"><FullMark size={16} />{$t("mode.full")}</span>
          {/if}
          <p class="hint detail">
            {agentLabelOf(openedSession)}{openedSession.profile ? ` · ${configurationOf(openedSession)}` : ""} · {openedSession.projectRoot}
          </p>
          {#if sessionPermission}
            {@const requestId = sessionPermission.requestId}
            <div class="actions">
              <button onclick={() => { focusedPermissionId = requestId; view = "permissions"; }}>
                {$t("sessions.reviewPermission")}
              </button>
            </div>
          {/if}
          {#if isLive(openedSession.state)}
            <MobileAutonomy session={openedSession} who={agentNameOf(openedSession)} onError={failed} />
          {/if}
          {#key conversationIdOf(openedSession)}
            <MobileSessionLog session={openedSession} who={agentNameOf(openedSession)} bind:resendable
              onResend={(text) => void direct(openedSession?.sessionId ?? "", text)} />
          {/key}
          {#if openedSession.pause?.continuation === "none" && !isLive(openedSession.state)}
            <!-- One a flow opened is continued from its flow: said, with no field. -->
            <PauseComposer session={openedSession} agent={agentNameOf(openedSession)} phone
              bind:mode={pauseMode} bind:handoff={pauseReport}
              onRetry={() => {}} onContinueWithReport={() => {}} />
          {/if}
          {#if isLive(openedSession.state) || (openedSession.pause && openedSession.pause.continuation !== "none")}
            {@const id = openedSession.sessionId}
            <label class="field">
              {$t("mobile.direct.target", { agent: agentLabelOf(openedSession) })}
              <textarea rows="3" value={drafts[id] ?? ""} disabled={sending}
                placeholder={$t("mobile.direct.placeholder")}
                oninput={(event) => drafts[id] = event.currentTarget.value}></textarea>
            </label>
            {#if openedSession.pause && !isLive(openedSession.state)}
              <!-- Below «Instruction for {agent}»: what sending will do, and the
                   same ways out, read-only for the report (P5). -->
              <PauseComposer session={openedSession} agent={agentNameOf(openedSession)} phone
                bind:mode={pauseMode} bind:handoff={pauseReport}
                canRetry={resendable !== null && !sending}
                onRetry={() => resendable && void direct(openedSession?.sessionId ?? "", resendable)}
                onContinueWithReport={(report) => {
                  const id = openedSession?.sessionId ?? "";
                  const text = drafts[id]?.trim() || resendable;
                  if (text) void direct(id, text, report);
                }}
                onSendWithout={() => {
                  const id = openedSession?.sessionId ?? "";
                  const text = drafts[id]?.trim() || resendable;
                  if (text) void direct(id, text, "");
                }} />
            {/if}
            {#if directError}<p class="hint detail" role="alert">{directError}</p>{/if}
            <div class="actions">
              <button class="primary" disabled={sending || !connected || $sessionListStatus !== "ready" || !drafts[id]?.trim()}
                onclick={() => void direct(id)}>{$t("mobile.direct.send")}</button>
            </div>
          {/if}
          </div>
        {:else}
          <h1>{$t("mobile.nav.sessions")}</h1>
          {@render dataStatus($sessionListStatus, () => void refreshSessions().catch(() => {}))}
          {#if $sessionListStatus === "ready" && orderedSessions.length === 0}
            <p class="hint">{$t("mobile.sessions.none")}</p>
          {:else if $sessionListStatus === "ready"}
          <ul class="rows">
            {#each orderedSessions as session (session.sessionId)}
              <li>
                <span class="name">{session.title ?? session.sessionId}</span>
                <StatusBadge state={shownState(session)} />
                {#if session.mode === "full"}
                  <span class="unasked"><FullMark size={16} />{$t("mode.full")}</span>
                {/if}
                <span class="hint detail">{agentLabelOf(session)} · {session.projectRoot}</span>
                <div class="actions">
                  <button id={"mobile-session-" + session.sessionId} onclick={() => void openSession(session.sessionId)}>
                    {$t("mobile.session.open")}
                  </button>
                </div>
              </li>
            {/each}
          </ul>
          {/if}
        {/if}
      {:else if view === "permissions"}
        <h1>{$t("mobile.nav.permissions")}</h1>
        {@render dataStatus($pendingStatus, () => void refreshPending().catch(() => {}))}
        {#if focusedPermissionId}
          <div class="actions">
            <button onclick={() => (focusedPermissionId = null)}>{$t("permissions.showAll")}</button>
          </div>
        {/if}
        {#if $pendingStatus === "ready" && shownPermissions.length === 0}
          <p class="hint">{$t(focusedPermissionId ? "permissions.selectedUnavailable" : "mobile.permissions.none")}</p>
        {:else if $pendingStatus === "ready"}
          <ul class="rows">
            {#each shownPermissions as waiting (waiting.requestId)}
              {@const session = sessionsById.get(waiting.sessionId)}
              {@const busy = $decidingPermissions.has(waiting.requestId)}
              <li>
                <p class="hint detail">
                  {session?.title || waiting.sessionId} · {session?.projectRoot || $t("mobile.permissions.unknown")} ·
                  {session ? agentLabelOf(session) : $t("mobile.permissions.unknown")}{session?.profile ? ` · ${configurationOf(session)}` : ""}
                </p>
                {#if waiting.expired}
                  <span class="name">{waiting.summary}</span>
                  <span class="hint">{$t("permissions.expired")}</span>
                {:else}
                  <PermissionAsk
                    item={waiting}
                    who={session ? agentNameOf(session) : $t("conv.agent")}
                    {busy}
                    touch
                    onDecide={(optionId, rule) => void decide(waiting.requestId, optionId, rule)}
                    onMode={(mode) => void setAutonomy(waiting.sessionId, mode).catch(failed)}
                  />
                  {#if busy}<span class="hint" role="status">{$t("mobile.permissions.sending")}</span>{/if}
                {/if}
                {#if session}
                  {@const sessionId = session.sessionId}
                  <div class="actions">
                    <button onclick={() => { view = "sessions"; void openSession(sessionId); }}>
                      {$t("mobile.session.open")}
                    </button>
                  </div>
                {/if}
              </li>
            {/each}
          </ul>
        {/if}
      {:else if view === "review"}
        {#if reviewing}
          {@const selection = reviewing}
          <div class="actions">
            <button onclick={() => void closeLane()}>{$t("mobile.back.review")}</button>
          </div>
          <h1 id="mobile-review-title" tabindex="-1">{selection.lane.change} · {selection.lane.task}</h1>
          <p class="hint detail">{selection.root} · {selection.lane.branch ?? selection.lane.path}</p>
          {#if selection.lane.task}
            <MobileReviewDiff projectRoot={selection.root} change={selection.lane.change}
              task={selection.lane.task} path={selection.lane.path}
              onAdopt={(file) => (adopting = { ...selection, file })} />
          {/if}
        {:else}
        <h1>{$t("mobile.nav.review")}</h1>
        <!-- No editor and no free-text field over content: the spec forbids
             authoring here, and adopting is a governed decision that asks for
             confirmation rather than a place to type. -->
        <p class="hint">{$t("mobile.review.decide")}</p>
        {#if projectRoots.length > 0}
          <label class="field">
            {$t("mobile.permissions.project")}
            <select value={reviewRoot} onchange={(event) => (reviewProject = event.currentTarget.value)}>
              {#each projectRoots as root (root)}
                <option value={root}>{root}</option>
              {/each}
            </select>
          </label>
          {@render dataStatus(lanesStatus, () => void readLanes())}
        {:else if $sessionListStatus !== "ready"}
          {@render dataStatus($sessionListStatus, () => void refreshSessions().catch(() => {}))}
        {:else}
          <p class="hint">{$t("mobile.review.noProject")}</p>
        {/if}
        {#if lanesStatus === "ready" && lanes.length === 0}
          <p class="hint">{$t("mobile.review.none")}</p>
        {:else if lanesStatus === "ready"}
          <ul class="rows">
            {#each lanes as lane (lane.path)}
              <li>
                <span class="name">{lane.change}{lane.task ? ` · ${lane.task}` : ""}</span>
                <span class="hint">{lane.branch ?? lane.path}</span>
                {#if lane.task}
                  <div class="actions">
                    <button id={"mobile-lane-" + lane.path} onclick={() => void openLane(lane)}>
                      {$t("mobile.review.openDiff")}
                    </button>
                  </div>
                {/if}
              </li>
            {/each}
          </ul>
          <p class="hint">{$t("mobile.review.soon")}</p>
        {/if}
        {/if}
      {:else}
        <!-- Reachable with or without a channel: the key and the destination
             are what somebody opens Settings for when nothing connects. -->
        <h1>{$t("mobile.nav.settings")}</h1>
        <RemoteAccount surface="mobile" onChange={() => {
          if (remembered) void connect(remembered);
        }} />
        <!-- How long a notice stays. The corner is not chosen here: on a phone
             the notices go at the top, away from the thumb's work. -->
        <div class="field" role="group" aria-labelledby="mobile-notice-life">
          <span class="label" id="mobile-notice-life">{$t("mobile.notices.life")}</span>
          <div class="actions wrap">
            {#each NOTICE_LIVES as seconds (seconds)}
              <button aria-pressed={noticeLife === seconds} class:primary={noticeLife === seconds}
                onclick={() => chooseLife(seconds)}>
                {seconds === 0 ? $t("settings.notify.life.none") : $t("settings.notify.life.seconds", { n: seconds })}
              </button>
            {/each}
          </div>
        </div>
        {@render qrLink()}
        {@render manualLink()}
        <p class="hint">{$t("mobile.pair.sameNetwork")}</p>
      {/if}
    </main>
  {/if}

  {#if confirmHost}
    <ConfirmDialog title={$t("mobile.pair.confirmHost")}
      message={$t("mobile.pair.confirmHostHint", { detail: confirmHost.detail })}
      confirmLabel={$t("mobile.refused.forgetHost")}
      onCancel={() => void dismissHostConfirmation()}
      onConfirm={() => void confirmHostChange()} />
  {/if}

  {#if adopting && connected}
    <ConfirmDialog title={$t("mobile.review.adopt.ask", { file: adopting.file })}
      message={$t("mobile.review.adoptScope", { source: adopting.lane.path, target: adopting.root })}
      confirmLabel={$t("mobile.review.adopt")}
      onCancel={() => { if (!adoptingBusy) adopting = null; }}
      onConfirm={() => { if (adopting) void adopt(adopting); }} />
  {/if}

  <!-- What happened, said at the top and gone by itself: the expiry of a
       permission too, which this surface used not to show at all. A notice
       that names a session opens it; none of them decides anything. -->
  <Notices corner="top" touch hasTray={false} frame={noticeFrame} avoid="textarea, input, .ask"
    onGo={goToNotice} />

  <!-- Four destinations and no fifth: the list comes from the module a test
       holds, not from markup somebody can extend on an afternoon. -->
  <nav aria-label={$t("mobile.nav.label")}>
    {#each DESTINATIONS as destination (destination.id)}
      {@const count = destination.id === "permissions" ? waitingCount : 0}
      <button
        class:current={view === destination.id}
        aria-current={view === destination.id ? "page" : undefined}
        aria-label={count > 0
          ? `${$t(destination.label as never)}, ${$t("permissions.waiting", { n: count })}`
          : undefined}
        onclick={() => { view = destination.id; if (destination.id === "permissions") focusedPermissionId = null; }}
      >
        <Icon name={destination.icon} size={20} />
        <span>{$t(destination.label as never)}</span>
        {#if count > 0}<span class="count">{count}</span>{/if}
      </button>
    {/each}
  </nav>
</div>

<style>
  .qr-code {
    font: 600 1.8rem var(--font-mono, monospace);
    letter-spacing: .15em;
  }

  summary {
    min-height: var(--touch-min);
    align-content: center;
  }
  .app {
    display: grid;
    grid-template-rows: 1fr auto;
    height: 100vh;
    background: var(--bg);
    color: var(--text);
  }
  main {
    overflow: auto;
    padding: var(--sp-4);
    /* The notch at the top is not ours to paint under. */
    padding-top: calc(var(--sp-4) + env(safe-area-inset-top));
  }
  .pairing {
    display: grid;
    align-content: start;
    gap: var(--sp-3);
  }
  .pairing > p {
    margin: 0;
  }
  h1 {
    margin: 0 0 var(--sp-3);
    font-size: var(--fs-section);
    font-weight: 500;
  }
  .rows {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: var(--sp-2);
  }
  .rows li {
    display: grid;
    gap: 2px;
    padding: var(--sp-2);
    background: var(--surface);
    border: 1px solid var(--hair);
    border-radius: var(--radius-control);
    /* Rows are targets too, and a target under the minimum is a target that
       gets missed. */
    min-height: var(--touch-min);
  }
  /* A session that runs with no questions: its symbol and its word. */
  .unasked {
    display: inline-flex;
    align-items: center;
    gap: var(--sp-1);
    color: var(--danger);
    font-weight: 600;
  }
  .name {
    font-weight: 500;
  }
  .hint {
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  .sync {
    margin: 0 0 var(--sp-3);
    align-items: center;
    flex-wrap: wrap;
  }
  .label {
    display: block;
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  .field {
    display: grid;
    gap: var(--sp-2);
    margin-top: var(--sp-2);
  }
  /* The dialer may quote a key in its words, and a key is longer than any
     phone is wide: without this the page grows past the screen and nothing
     on it wraps (found by the emulator smoke, companero-que-conecta 4.3). */
  .detail {
    overflow-wrap: anywhere;
  }
  /* Selectable as a whole, because copying it by hand is a path that must
     work when the clipboard does not. Broken anywhere, because a key line is
     longer than any phone is wide. */
  .key {
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
    word-break: break-all;
    user-select: all;
    padding: var(--sp-2);
    background: var(--surface);
    border: 1px solid var(--hair);
    border-radius: var(--radius-control);
  }
  /* A glyph of connection, not of error: no red, no alarm. */
  .status {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    margin: 0;
  }
  .actions {
    display: flex;
    gap: var(--sp-2);
    margin-top: var(--sp-2);
  }
  .actions.wrap {
    flex-wrap: wrap;
  }
  .actions button {
    /* Every control is a target, and a target under the minimum is one that
       gets missed on a phone. */
    display: inline-flex;
    align-items: center;
    gap: var(--sp-2);
    min-height: var(--touch-min);
    padding: 0 var(--sp-3);
    border-radius: var(--radius-control);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
  }
  .actions button.primary {
    border-color: var(--accent);
    color: var(--accent);
  }
  /* A control of one sign is still a whole target. */
  .actions button.more {
    min-width: var(--touch-min);
    justify-content: center;
    padding: 0;
    margin-left: auto;
  }
  .actions button:disabled {
    opacity: 0.5;
  }
  .app :global([role="alertdialog"]) {
    max-width: min(44ch, calc(100vw - 2 * var(--sp-3)));
    max-height: calc(100dvh - 2 * var(--sp-3));
    overflow: auto;
    overflow-wrap: anywhere;
  }
  .app :global([role="alertdialog"] button) {
    min-height: var(--touch-min);
  }
  textarea,
  input,
  select {
    margin-top: var(--sp-2);
    width: 100%;
    padding: var(--sp-2);
    border-radius: var(--radius-control);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font: inherit;
  }
  textarea {
    resize: vertical;
  }
  input {
    margin-top: 0;
    min-height: var(--touch-min);
    font-family: var(--font-mono);
  }
  select {
    min-height: var(--touch-min);
  }
  nav {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: 1fr;
    border-top: 1px solid var(--hair);
    background: var(--panel);
    /* The home indicator sits below this; a navigation under it cannot be
       pressed. Measured on a device and not assumed: with the inset alone the
       gesture bar crossed the labels, so there is a floor under it. `max()`
       rather than a fixed value, because a device with a real inset needs the
       real one. */
    padding-bottom: max(env(safe-area-inset-bottom), 16px);
  }
  nav button {
    display: grid;
    justify-items: center;
    gap: 2px;
    /* The design system's own token, which exists for exactly this. */
    min-height: var(--touch-min);
    padding: var(--sp-2) 0;
    background: none;
    border: none;
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  nav button.current {
    color: var(--accent);
  }
  nav button {
    position: relative;
  }
  /* Beside the icon, over nothing: the label under it stays whole. */
  .count {
    position: absolute;
    top: var(--sp-1);
    left: calc(50% + 10px);
    min-width: 18px;
    padding: 0 5px;
    border-radius: 9px;
    background: var(--tint-warn);
    color: var(--warn);
    font-weight: 600;
    line-height: 18px;
    text-align: center;
  }
</style>
