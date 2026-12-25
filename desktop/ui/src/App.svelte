<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { get } from "svelte/store";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { conn, request, startConnListener } from "./lib/daemon";
  import { QUIET_REFRESH_MS } from "./lib/link";
  import { via } from "./lib/via";
  import { setLocale, t } from "./lib/i18n";
  import type { ViewId } from "./lib/registry";
  import {
    activeProject,
    allSessions,
    announceProjectRules,
    initProjectScope,
    leadToQuestion,
    pickAndRegisterProject,
    switchProject,
    pending,
    invalidatePendingSnapshot,
    pushNotice,
    refreshChanges,
    refreshPending,
    refreshIdentity,
    refreshProjects,
    refreshSessions,
    reviewingRules,
    reviewRules,
    startIncomingRouter,
    viewedSession,
  } from "./lib/stores";
  import { loadUiState, setLastView, uiState } from "./lib/ui-state";
  import { stretches } from "./lib/conversation-store";
  import { conversationOf, rowOf } from "./lib/conversations";
  import { closeTray, openTray, outside, trayOpen, type NoticeTarget } from "./lib/notices";
  import { noticeSettings } from "./lib/notice-settings";
  import { chordOf, type PanelTab } from "./lib/side-panel";
  import { inTerminal, terminalKeeps } from "./lib/terminal";
  import { terminalCount } from "./lib/live-terminals";
  import { dirtyFiles, requestSaveAll } from "./lib/editor/dirty";
  import {
    EMPTY_GROUPS,
    createGroup,
    forgetTab,
    joinGroup,
    leaveGroup,
    setCollapsed,
    type GroupState,
  } from "./lib/tab-groups";
  import {
    MAX_SESSION_TABS,
    clearUnread,
    closeTab,
    markUnread,
    openTab,
    type SessionTab,
    NEW_SESSION_TAB,
    adoptTab,
  } from "./lib/session-tabs";
  import Sidebar from "./lib/components/Sidebar.svelte";
  import SessionTabs from "./lib/components/SessionTabs.svelte";
  import DesktopMenu from "./lib/components/DesktopMenu.svelte";
  import TopBar from "./lib/components/TopBar.svelte";
  import StatusBar from "./lib/components/StatusBar.svelte";
  import Notices from "./lib/components/Notices.svelte";
  import UpdateNotice from "./lib/components/UpdateNotice.svelte";
  import UpdateFlow from "./lib/components/UpdateFlow.svelte";
  import { checkUpdates, flow, noticeOpen, updates, checking, updateOnExit } from "./lib/updates";
  import { CHECK_EVERY_MS } from "./lib/update-rows";
  import Palette from "./lib/components/Palette.svelte";
  import ProjectSwitcher from "./lib/components/ProjectSwitcher.svelte";
  import Onboarding from "./lib/components/Onboarding.svelte";
  import ConfirmDialog from "./lib/components/ConfirmDialog.svelte";
  import Icon from "./lib/components/Icon.svelte";
  import Home from "./lib/views/Home.svelte";
  import Sessions from "./lib/views/Sessions.svelte";
  import SessionDetail from "./lib/views/SessionDetail.svelte";
  import Project from "./lib/views/Project.svelte";
  import Permissions from "./lib/views/Permissions.svelte";
  import Fleet from "./lib/views/Fleet.svelte";
  import Usage from "./lib/views/Usage.svelte";
  import Editor from "./lib/views/Editor.svelte";
  import Review from "./lib/views/Review.svelte";
  import Settings from "./lib/views/Settings.svelte";

  const KEYED_VIEWS: ViewId[] = ["sessions", "project", "permissions", "fleet", "analytics"];

  /**
   * The arrival view is the composer (lanzador-conversacional). It is also a
   * remembered view like any other, so the living promise that the last view is
   * restored on open keeps holding: a fresh profile lands on the composer, and
   * anyone who was reading a transcript comes back to where they were.
   */
  let view = $state<ViewId>("home");
  /**
   * The sessions open as tabs, in the order they were opened, and which one is
   * in front. `activeSession === null` means the list is in front — that is
   * what keeps exactly one tab selected, which a tablist requires.
   *
   * Deliberately NOT persisted (design D7): restoring eight tabs at launch
   * would cost eight log reads and eight watches against the startup budget,
   * and stale ids would greet the user with a notice about tabs vanishing.
   */
  let openSessions: SessionTab[] = $state([]);
  let activeSession: string | null = $state(null);
  /**
   * Whether the composer tab is holding an unsent instruction. A long prompt is
   * work, so closing that tab asks before discarding it; closing it empty asks
   * nothing (design D4).
   */
  let composerDirty = $state(false);
  /** The composer tab awaiting a decision about its unsent draft. */
  let discardComposer = $state(false);
  /**
   * Tab groups. Not persisted, for the same reason the tabs are not: a group of
   * tabs that no longer exist has nothing to restore (D7 of the tab change).
   */
  let tabGroups: GroupState = $state(EMPTY_GROUPS);
  /** The shell only speaks of a session while the sessions view is on screen. */
  const inSession = $derived(view === "sessions" && activeSession !== null);

  /** Open a session, or bring it to the front if it is already open. */
  function openSessionTab(named: string) {
    view = "sessions";
    // A tab holds a conversation, whichever stretch named it: continuing one
    // never opens a second tab (conversacion-que-continua D2).
    const sessionId = conversationOf($stretches, named);
    const next = openTab(openSessions, sessionId);
    if ("full" in next && next.full) {
      // Refuses rather than evicting: a background tab can hold an unsent
      // draft. The notice names the remedy, because a limit without one is
      // just a wall.
      pushNotice($t("sessions.tabs.full", { n: String(MAX_SESSION_TABS) }), "warn");
      return;
    }
    openSessions = next.tabs;
    activeSession = next.active;
  }

  function closeSessionTab(sessionId: string) {
    const next = closeTab(openSessions, activeSession, sessionId);
    openSessions = next.tabs;
    activeSession = next.active;
    // A closed tab leaves its group, and a group left empty stops existing.
    tabGroups = forgetTab(tabGroups, sessionId);
  }

  function toggleTabGroup(groupId: string, collapsed: boolean) {
    const out = setCollapsed(
      tabGroups,
      groupId,
      collapsed,
      activeSession,
      openSessions.map((t) => t.sessionId),
    );
    tabGroups = out.state;
    activeSession = out.active;
  }
  let reviewOpen = $state(false);
  let editorContext: {
    root: string;
    target: { change: string; task: string; agent: string } | null;
    initialFile: string | null;
    initialLine: number | null;
  } | null = $state(null);

  let fileSelected = $state(false);
  let editorView = $state<Editor>();
  let composerView = $state<Home>();
  let settingsCategory = $state("settings-appearance");
  const showSessions = $derived(view === "sessions" && !editorContext && !reviewOpen);
  // The session in front, said to the stores: what it asks is already in its
  // composer, so the corner says nothing about it (avisos-que-se-van D5).
  $effect(() => {
    viewedSession.set(
      showSessions && activeSession !== null && activeSession !== NEW_SESSION_TAB
        ? (rowOf($allSessions, activeSession, $stretches)?.sessionId ?? activeSession)
        : null,
    );
  });
  let paletteOpen = $state(false);
  let paletteOrigin: HTMLElement | null = null;

  function openPalette() {
    if (paletteOpen) return;
    paletteOrigin = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    paletteOpen = true;
  }

  async function closePalette(restoreFocus = true) {
    paletteOpen = false;
    const origin = paletteOrigin;
    paletteOrigin = null;
    if (!restoreFocus) return;
    await tick();
    if (origin?.isConnected) origin.focus({ preventScroll: true });
  }
  let switcherOpen = $state(false);
  /** The mode the composer opens on: free unless a caller asked for another. */
  let composerMode: "free" | "propose" | "explore" = $state("free");
  /** The project the composer opens on, when the caller named one. */
  let composerProject: string | null = $state(null);
  let onboardingOpen = $state(false);
  /** Pending navigation held by the unsaved-work guard. */
  let guard: { kind: "close" } | { kind: "leave"; go: () => void } | null = $state(null);

  /**
   * The signal that outranks the others right now (design D4 of the shell): the
   * daemon being unreachable beats a pending permission, which beats everything
   * else. Computed rather than implied, so the order cannot drift with markup.
   */
  const topSignal = $derived.by<"daemon" | "permission" | "none">(() => {
    if ($conn.state === "unreachable") return "daemon";
    if ($pending.length > 0) return "permission";
    return "none";
  });

  const overlayOpen = $derived(
    paletteOpen || onboardingOpen || switcherOpen || guard !== null,
  );

  /**
   * The drill-in trail: the first-level view, then where inside it the user is.
   * A single-entry trail means "not drilled in" and renders as the plain title.
   */
  const breadcrumb = $derived.by<string[]>(() => {
    const root = $t(("nav." + view) as never);
    if (editorContext) return [$t("editor.title")];
    if (reviewOpen) return [root, $t("review.title")];
    // The composer's tab is a composer, not a transcript, and its id is a
    // marker that is never shown (pestana-nueva-con-nombre D1).
    if (inSession && activeSession === NEW_SESSION_TAB) {
      return [root, $t("nav.open.newSession")];
    }
    if (inSession && activeSession) {
      const info = rowOf($allSessions, activeSession, $stretches);
      return [root, info?.title || info?.profileLabel || info?.profile || info?.agentId || $t("sessions.detail.transcript")];
    }
    return [root];
  });

  const viewTitle = $derived.by(() => {
    if (editorContext) return $t("editor.title");
    if (reviewOpen) return $t("review.title");
    if (inSession && activeSession === NEW_SESSION_TAB) return $t("nav.open.newSession");
    if (inSession) return $t("sessions.detail.transcript");
    return $t(("nav." + view) as never);
  });

  // A request, the composer or a notice asked to review a project's rules:
  // they live in the permissions view (reglas-de-un-repositorio-ajeno D7).
  $effect(() => {
    if ($reviewingRules && view !== "permissions") navigate("permissions");
  });

  onMount(() => {
    // The desktop says when a project brings rules nobody saw; the companion
    // never does, because rules are accepted here.
    announceProjectRules(true);
    const cleanups: Promise<() => void>[] = [];
    cleanups.push(startConnListener());
    cleanups.push(
      startIncomingRouter((key, vars) => get(t)(key, vars)),
    );

    void (async () => {
      const state = await loadUiState();
      if (state.locale) setLocale(state.locale);
      await initProjectScope(state.activeProject);
      if (state.lastView && ["home", ...KEYED_VIEWS, "editor", "settings"].includes(state.lastView)) {
        // `home` is still the remembered identity of the door; what it resolves
        // to is the composer tab, in front, with the caret in the field. A
        // profile that never chose anything gets the same thing, because `home`
        // is where `view` starts (design D4).
        if (state.lastView === "home") openComposer();
        else view = state.lastView as ViewId;
      } else {
        openComposer();
      }
      const seen = await invoke<boolean>("onboarding_seen");
      if (!seen) onboardingOpen = true;
    })();

    // Regaining the focus is the answer to the attention request: the signal is
    // cleared and the OS title goes back to the product name (shell design D4).
    const onFocus = () => {
      void invoke("request_attention", {
        pending: 0,
        title: get(t)("window.title", {}),
      }).catch(() => {});
      // The person is back: the popup closes, and what is left to see is in
      // the tray (avisos-que-se-van D6).
      outside.reset();
    };
    window.addEventListener("focus", onFocus);
    cleanups.push(Promise.resolve(() => window.removeEventListener("focus", onFocus)));

    // The notice popup is a mirror of this webview: what a person does on it
    // comes back here, where the notices and their clocks live. Following one
    // leads to what it names, like a notice of the corner does.
    cleanups.push(
      listen<number>("notice:go", (event) => {
        const followed = get(outside.tray).find((notice) => notice.id === event.payload);
        outside.reset();
        if (followed?.target) goToNotice(followed.target);
      }),
      listen<number>("notice:dismiss", (event) => outside.dismissNotice(event.payload)),
      listen<boolean>("notice:hold", (event) => {
        if (event.payload) outside.holdNotices();
        else outside.releaseNotices();
      }),
    );

    // New versions: the host asks only when the automatic check is on and the
    // last answer is more than a day old; otherwise it answers from memory
    // (actualizar-desde-el-cliente design D5). Never blocks anything else.
    void checkUpdates(false);
    // And again while the app stays open: the same question, the same rule.
    const checkAgain = setInterval(() => {
      if (!get(checking) && get(flow).step === "idle") void checkUpdates(false);
    }, CHECK_EVERY_MS);

    // Closing the window asks the surface first when work is unsaved, and
    // when the person's terminals are open: closing ends their shells
    // (terminal-en-el-panel D2, D5).
    cleanups.push(
      listen("app:close-requested", () => {
        if (get(terminalCount) > 0) quittingTerminals = get(terminalCount);
        else closeAfterTerminals();
      }),
    );

    // On connect, seed everything the always-visible chrome renders: the
    // permission tray, the session list and the PROJECT REGISTRY. Without the
    // registry the sidebar tree has no projects to group under, so every
    // session shows up as its own inferred node — a worktree session looked
    // like a separate project until the switcher happened to be opened.
    const seed = conn.subscribe((state) => {
      invalidatePendingSnapshot();
      if (state.state !== "connected") return;
      void refreshPending().catch(() => {});
      void refreshProjects().catch(() => {});
      void refreshSessions().catch(() => {});
      void refreshChanges().catch(() => {});
      // And the mesh identity, because the sidebar's foot renders it. It is the
      // one seed whose answer may legitimately be "nothing to show".
      void refreshIdentity().catch(() => {});
    });

    // The registry and the changes have no push of their own. Asked for again in
    // place, never through an empty state (pulido-de-la-sesion D2).
    const quiet = setInterval(() => {
      if (get(conn).state !== "connected") return;
      void refreshProjects().catch(() => {});
      void refreshChanges().catch(() => {});
    }, QUIET_REFRESH_MS);

    return () => {
      seed();
      clearInterval(quiet);
      clearInterval(checkAgain);
      for (const pendingCleanup of cleanups) {
        void pendingCleanup.then((unlisten) => unlisten());
      }
    };
  });

  /**
   * Flushes every dirty editor buffer through the daemon and then continues.
   * The editor exposes the request through a store so the shell does not need a
   * handle on the component.
   */
  async function saveDirtyThen(go: () => void) {
    try {
      await requestSaveAll();
    } catch {
      // A refused save keeps the work: the guard closed, but nothing was lost,
      // and the editor already reported why.
      return;
    }
    go();
  }

  /** Navigation that respects unsaved editor work. */
  function leaveEditor(go: () => void) {
    if (editorContext && get(dirtyFiles).length > 0) {
      guard = { kind: "leave", go };
      return;
    }
    go();
  }

  let permissionTarget: { sessionId: string; requestId?: string } | undefined = $state();

  let mainColumn: HTMLElement | undefined = $state();

  /**
   * The room between the top bar and the status bar: where the notices may
   * float. Measured when they ask, because the daemon banner comes and goes.
   */
  function noticeFrame() {
    const bar = mainColumn?.querySelector(":scope > header")?.getBoundingClientRect();
    const foot = mainColumn?.querySelector(":scope > footer")?.getBoundingClientRect();
    return { top: bar?.bottom ?? 0, bottom: foot?.top ?? window.innerHeight };
  }

  /** A notice leads to what it names, and decides nothing (avisos-que-se-van D7). */
  function goToNotice(target: NoticeTarget) {
    if (target.type === "session") {
      leaveEditor(() => {
        editorContext = null;
        reviewOpen = false;
        openSessionTab(target.sessionId);
        // A session that waits for a decision is opened on its question.
        if (target.ask) leadToQuestion(target.sessionId);
      });
    } else if (target.type === "gate") {
      void openGate(target.change, target.artifact);
    } else if (target.type === "rules") {
      reviewRules(target.projectRoot);
    } else {
      noticeOpen.set(true);
    }
  }

  function navigate(target: ViewId, permission?: { sessionId: string; requestId?: string }) {
    // `home` is a door, not a view: what it opens is the composer tab.
    if (target === "home") {
      openComposer();
      return;
    }
    leaveEditor(() => {
      view = target;
      permissionTarget = target === "permissions" ? permission : undefined;
      // The tabs — and which one is in front — survive: approving a permission
      // must not cost three transcripts.
      reviewOpen = false;
      editorContext = target === "editor" ? editorContext : null;
      if (target === "editor") openProjectEditor();
      // Landing on the tray puts the focus on a pending request, whichever way
      // the user got there: the indicator, the sidebar, the palette or `a`.
      if (target === "permissions" && !permission) focusPendingRequest();
      setLastView(target);
    });
  }

  /**
   * The one way into the composer. Every entry point — the chrome's primary
   * action, Ctrl+N, an empty state, the Project view's Propose — comes through
   * here, so there is exactly one place that decides what "start work" means.
   */
  function openComposer(
    mode: "free" | "propose" | "explore" = "free",
    project: string | null = null,
  ) {
    leaveEditor(() => {
      // The composer is a TAB now, inside the sessions view, so asking for a
      // new session no longer takes the strip off screen. `home` stays the
      // ViewId of the door — the nav entry, Ctrl+N, the palette and the
      // remembered view all still say it — and it resolves to this tab in
      // front (design D4).
      view = "sessions";
      reviewOpen = false;
      editorContext = null;
      composerMode = mode;
      composerProject = project;
      setLastView("home");
      const next = openTab(openSessions, NEW_SESSION_TAB);
      if ("full" in next && next.full) {
        pushNotice($t("sessions.tabs.full", { n: String(MAX_SESSION_TABS) }), "warn");
        return;
      }
      openSessions = next.tabs;
      activeSession = next.active;
    });
  }

  /**
   * A session just started. If the composer tab is open it BECOMES that
   * session's tab, in place; otherwise the session opens a tab of its own —
   * a session can start from somewhere that never had a composer.
   */
  function adoptComposerTab(sessionId: string) {
    const adopted = adoptTab(openSessions, activeSession, conversationOf($stretches, sessionId));
    if (!adopted) {
      openSessionTab(sessionId);
      return;
    }
    view = "sessions";
    openSessions = adopted.tabs;
    activeSession = adopted.active;
    composerDirty = false;
  }

  /**
   * Closing the composer tab. With an unsent instruction in it the decision is
   * the user's, with the same dialog a dirty editor tab uses; empty, it just
   * closes.
   */
  function closeComposerTab() {
    if (composerDirty) {
      discardComposer = true;
      return;
    }
    closeSessionTab(NEW_SESSION_TAB);
  }

  /** Focuses the first pending request of the tray, once it has rendered. */
  function focusPendingRequest() {
    setTimeout(() => {
      document.querySelector<HTMLElement>("[data-autofocus]")?.focus();
    }, 50);
  }

  function closeEditor() {
    leaveEditor(() => {
      editorContext = null;
      if (reviewOpen) view = "project";
      else if (activeSession) view = "sessions";
      else view = "project";
      setLastView(view);
    });
  }

  async function openGate(name: string, artifact?: string) {
    const root = get(activeProject);
    if (!root || !/^[a-zA-Z0-9_-]+$/.test(name)) return;
    const dir = ".meltemi/changes/" + name + "/";
    let file = artifact === "constitution" ? ".meltemi/constitution.md" :
      ["proposal","design","tasks"].includes(artifact ?? "") ? dir + artifact + ".md" : dir + "proposal.md";
    if (artifact === "specs") {
      try {
        const map = await request<{entries: {path: string}[]}>("repo/map", {projectRoot: root});
        const paths = map.entries.map(entry => entry.path.replaceAll("\\", "/"))
          .filter(path => path.startsWith(dir + "specs/") && path.endsWith("/spec.md"));
        if (!paths.length) { navigate("project"); return; }
        file = paths.sort()[0];
      } catch { navigate("project"); return; }
    }
    if (root === get(activeProject)) leaveEditor(() => openProjectEditor(file));
  }

  function openProjectEditor(file: string | null = null) {
    const root = get(activeProject);
    if (!root) {
      pushNotice($t("editor.noProject"), "warn");
      return;
    }
    view = "editor";
    editorContext = { root, target: null, initialFile: file, initialLine: null };
    setLastView("editor");
  }

  /** How many terminals the window holds while closing it waits to be confirmed. */
  let quittingTerminals = $state(0);

  /** What closing the window does once the terminals are not in the way. */
  function closeAfterTerminals() {
    if (get(dirtyFiles).length > 0) guard = { kind: "close" };
    else void closeDesktop();
  }

  let preparing = $state(false);
  let triedUpdate = false;
  function exitAllowed() {
    return $uiState.updateOnExit && $uiState.updatesEnabled && !$checking &&
      $updates?.configOff === false && $updates.switchOn && updateOnExit($updates.report.rows) &&
      $conn.state === "connected" && !!$conn.endpoint && !via($conn.endpoint) &&
      !composerDirty && !$dirtyFiles.length && !$pending.length && $flow.step === "idle" &&
      !document.querySelector('dialog[open], [aria-modal="true"]') &&
      ![...document.querySelectorAll<HTMLTextAreaElement>(".composer textarea")].some(field => field.value.trim());
  }
  async function confirmedIdle(endpoint: string) {
    try {
      await Promise.all([refreshSessions(), refreshPending()]);
      return exitAllowed() && $conn.state === "connected" && $conn.endpoint === endpoint &&
        $allSessions.every(s => s.state === "ended" || s.state === "interrupted");
    } catch { return false; }
  }
  async function closeDesktop() {
    if (preparing || $flow.step !== "idle") return;
    if (triedUpdate || !exitAllowed() || $conn.state !== "connected") {
      await invoke("close_confirmed");
      return;
    }
    const endpoint = $conn.endpoint;
    preparing = true;
    triedUpdate = true;
    try {
      if (await confirmedIdle(endpoint) && await invoke<boolean>("updates_prepare_exit")) {
        const idle = await confirmedIdle(endpoint);
        await invoke("updates_finish_exit", { idle });
      }
      if ($dirtyFiles.length) guard = { kind: "close" };
      else await invoke("close_confirmed");
    } catch {
      pushNotice($t("desk.updateError"), "danger");
    } finally {
      preparing = false;
    }
  }

  /** Whether a conversation is what is on screen: only then is there a panel. */
  const panelSession = $derived(
    showSessions && activeSession !== null && activeSession !== NEW_SESSION_TAB,
  );

  /**
   * Asks the session in front for its side panel: a tab, or to show or hide
   * it. One way in for the chords, the "View" menu and the palette, so the
   * three cannot come to mean different things (paneles-a-un-gesto D2).
   */
  function askPanel(what: PanelTab | "toggle") {
    if (!panelSession) {
      pushNotice($t("panel.noSession"), "info");
      return;
    }
    window.dispatchEvent(new CustomEvent("meltemi:panel", { detail: what }));
  }

  async function desktopCommand(action: string, origin: HTMLElement | null) {
    if (action.startsWith("panel:")) {
      askPanel(action.slice("panel:".length) as PanelTab | "toggle");
      return;
    }
    switch (action) {
      case "new": case "propose": case "explore": {
        const mode = action === "new" ? "free" : action;
        openComposer(mode);
        await tick();
        if (activeSession === NEW_SESSION_TAB && !guard) composerView?.setLaunchMode(mode);
        return;
      }
      case "folder":
        try {
          const root = await pickAndRegisterProject();
          if (root) leaveEditor(() => {
            switchProject(root);
            editorContext = null;
            openComposer("free", root);
            void tick().then(() => composerView?.useFolder(root));
          });
        } catch (err) {
          pushNotice((err as Error)?.message ?? String(err), "danger");
        }
        return;
      case "open":
        if (!editorContext) { openProjectEditor(); await tick(); }
        editorView?.fileCommand("open");
        return;
      case "save": editorView?.fileCommand(action); return;
      case "saveAll": editorView?.fileCommand(action); return;
      case "settings": case "about": case "updates":
        settingsCategory = action === "settings" ? "settings-appearance" : "settings-" + action;
        navigate("settings");
        return;
      case "guide": onboardingOpen = true; return;
      case "palette": openPalette(); return;
      case "sessions": case "project": case "permissions": case "fleet": case "analytics": case "editor":
        navigate(action);
        if (action === "sessions" && !guard) activeSession = null;
        return;
      case "paste":
        try {
          const text = await navigator.clipboard.readText();
          if (origin && document.activeElement === origin && isTextEntry(origin) && document.execCommand("insertText",false,text)) return;
        } catch { /* A blocked clipboard still admits a keyboard paste. */ }
        pushNotice($t("desk.pasteFailed"), "info");
        return;
      case "copy": case "cut": document.execCommand(action); return;
      case "undo": case "redo": case "selectAll":
        if (editorView && (!origin || origin.closest(".cm-editor") || !isTextEntry(origin))) {
          editorView.fileCommand(action);
        } else if (origin && isTextEntry(origin)) document.execCommand(action);
    }
  }

  function isTextEntry(target: EventTarget | null): boolean {
    if (!(target instanceof HTMLElement)) return false;
    const tag = target.tagName;
    return (
      tag === "INPUT" ||
      tag === "TEXTAREA" ||
      tag === "SELECT" ||
      target.isContentEditable ||
      // CodeMirror's editable surface is a contenteditable div.
      target.closest(".cm-editor") !== null
    );
  }

  function onKeydown(event: KeyboardEvent) {
    if (preparing || event.defaultPrevented || overlayOpen || document.querySelector('dialog[open], [aria-modal="true"]')) return;
    // In the person's terminal every key is the shell's (terminal-en-el-panel D5).
    if (inTerminal(event.target)) return;
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p") {
      event.preventDefault();
      void desktopCommand("open", null);
      return;
    }
    if (isTextEntry(event.target)) return;
    // Inside a session's side panel the keys are the panel's: a digit there
    // does not change the view, as it does not inside a field.
    if (event.target instanceof Element && event.target.closest("[data-side-panel]")) return;

    if (event.key >= "1" && event.key <= "5") {
      navigate(KEYED_VIEWS[Number(event.key) - 1]);
      return;
    }
    if (event.key === ":") {
      event.preventDefault();
      openPalette();
      return;
    }
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "n") {
      event.preventDefault();
      openComposer();
      return;
    }
    if (event.key === "a") {
      navigate("permissions");
      return;
    }
    // The tray of notices: what happened, one key away like what waits.
    if (event.key === "b") {
      if (get(trayOpen)) closeTray();
      else openTray();
      return;
    }
    if (event.key === "?") {
      onboardingOpen = true;
      return;
    }
    // `/` opens the filter of the focused list, the same key the terminal
    // surface uses (core parity of the interaction, not only of the methods).
    if (event.key === "/" && view === "sessions" && !activeSession) {
      event.preventDefault();
      window.dispatchEvent(new CustomEvent("meltemi:filter"));
      return;
    }
    if (event.key === "Escape") {
      if (editorContext) closeEditor();
      else if (reviewOpen) reviewOpen = false;
      else if (inSession) activeSession = null;
    }
  }

  async function copyDiagnostics() {
    const state = $conn;
    const text =
      state.state === "unreachable"
        ? `state=unreachable\nendpoint=${state.endpoint}\ndetail=${state.detail}`
        : `state=${state.state}`;
    try {
      await navigator.clipboard.writeText(text);
      pushNotice($t("banner.copied"), "info");
    } catch {
      pushNotice($t("banner.copyFailed"), "danger");
    }
  }

  async function retryNow() {
    try {
      await invoke("daemon_request", { method: "status", params: {} });
    } catch {
      // The bridge reports the outcome through the connection state.
    }
  }
</script>

<svelte:window onkeydown={onKeydown} onkeydowncapture={(event) => {
  if (event.defaultPrevented || preparing || overlayOpen ||
      document.querySelector('dialog[open], [aria-modal="true"]')) return;
  // The chords of the side panel, wherever the focus is: in the composer too,
  // which is where one usually is when one wants to look at something else.
  const panel = panelSession ? chordOf(event) : null;
  // In the person's terminal every key is the shell's but its own chord,
  // which goes back to the composer, and the one that hides the panel
  // (terminal-en-el-panel D5): Ctrl+Shift+F or Ctrl+K mean something there.
  const terminal = inTerminal(event.target);
  if (panel && (!terminal || !terminalKeeps(panel))) {
    event.preventDefault();
    event.stopPropagation();
    askPanel(panel);
    return;
  }
  if (terminal) return;
  if (!(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== "k" ||
      event.shiftKey || event.altKey || event.isComposing) return;
  event.preventDefault();
  event.stopPropagation();
  openPalette();
}} />

{#if preparing}
  <div class="preparing" role="status">{$t("updates.applying")}</div>
{/if}
<div inert={preparing}>
<DesktopMenu command={desktopCommand} editor={!!editorContext && fileSelected} dirty={$dirtyFiles.length > 0} blocked={overlayOpen || preparing} panel={panelSession}/>
<div class="shell">
  <Sidebar
    {view}
    accountSelected={settingsCategory === "settings-account"}
    onPreferences={(area) => {
      settingsCategory = "settings-" + area;
      navigate("settings");
    }}
    openSessions={openSessions.map((t) => t.sessionId)}
    {activeSession}
    onCloseSession={closeSessionTab}
    onNavigate={navigate}
    onPickProject={() => (switcherOpen = true)}
    onNewSessionIn={(root) => openComposer("free", root)}
    onOpenSession={(sessionId) =>
      leaveEditor(() => {
        editorContext = null;
        reviewOpen = false;
        openSessionTab(sessionId);
      })}
  />

  {#if switcherOpen}
    <ProjectSwitcher onClose={() => (switcherOpen = false)} />
  {/if}

  <div class="main" bind:this={mainColumn}>
    <!-- Signal 1: the daemon being unreachable outranks everything. -->
    {#if $conn.state === "unreachable"}
      <div class="banner" role="alert">
        <strong><span aria-hidden="true">▲</span> {$t("banner.daemonDown")}</strong>
        <span>{$conn.detail}</span>
        <span class="mono">{$t("conn.endpoint")}: {$conn.endpoint}</span>
        <span>{$t("conn.willDeny")}</span>
        <span>{$t("conn.sshHint")}</span>
        <span class="bannerActions">
          <button class="ghost" onclick={() => void retryNow()}>
            <Icon name="refresh" size={12} />
            {$t("banner.retryNow")}
          </button>
          <button class="ghost" onclick={() => void copyDiagnostics()}>
            <Icon name="copy" size={12} />
            {$t("banner.copyDiagnostics")}
          </button>
        </span>
      </div>
    {/if}

    <TopBar
      title={viewTitle}
      trail={breadcrumb}
      composing={inSession && activeSession === NEW_SESSION_TAB}
      onOpenPalette={openPalette}
      onNewSession={() => openComposer()}
      onOpenPermissions={() => navigate("permissions")}
      urgent={topSignal === "permission"}
    >
      {#if inSession || (reviewOpen && !editorContext)}
        <button class="ghost" onclick={() => onKeydown(new KeyboardEvent("keydown", { key: "Escape" }))}>
          {$t("common.back")}
        </button>
      {/if}
    </TopBar>

    <main>
      {#if showSessions || openSessions.length > 0}
        <!-- The listing is the VIEW; the tabs are the sessions open inside it.
             Each session is a mounted panel, and the ones not in front are
             hidden rather than unmounted — which is what keeps a transcript, a
             search and an unsent draft alive (design D6). With no tab in front
             the listing is what is on screen, which is also where the last
             close and Escape land (sesiones-en-la-barra design D2). -->
        <div class="sessionSurface" hidden={!showSessions}>
          {#if openSessions.length > 0}
            <SessionTabs
              tabs={openSessions}
              active={activeSession}
              groups={tabGroups}
              onToggleGroup={toggleTabGroup}
              onCreateGroup={(id, name) => (tabGroups = createGroup(tabGroups, id, name))}
              onJoinGroup={(id, groupId) => (tabGroups = joinGroup(tabGroups, id, groupId))}
              onLeaveGroup={(id) => (tabGroups = leaveGroup(tabGroups, id))}
              onSelect={(id) => {
                activeSession = id;
                if (id !== null) openSessions = clearUnread(openSessions, id);
              }}
              onClose={(id) => (id === NEW_SESSION_TAB ? closeComposerTab() : closeSessionTab(id))}
            />
          {/if}
          <!-- Not a tabpanel: no tab controls it any more, and claiming the
               role without a tab to be labelled by would be a promise to a
               screen reader that nothing keeps. -->
          <div class="panel" hidden={activeSession !== null}>
            <Sessions
              onOpen={(sessionId) => openSessionTab(sessionId)}
              onNavigate={navigate}
              onNewSession={() => openComposer()}
              onReviewPermission={(sessionId, requestId) => navigate("permissions", { sessionId, requestId })}
            />
          </div>
          {#each openSessions as tab (tab.sessionId)}
            {#if tab.sessionId === NEW_SESSION_TAB}
              <!-- The composer, as a panel of its own tab. Hidden rather than
                   unmounted like every other tab, which is what keeps an unsent
                   instruction alive while you look at something else. -->
              <div
                class="panel"
                role="tabpanel"
                id="panel-{tab.sessionId}"
                aria-labelledby="tab-{tab.sessionId}"
                hidden={tab.sessionId !== activeSession}
              >
                <Home bind:this={composerView}
                  initialMode={composerMode}
                  initialProject={composerProject}
                  focused={showSessions && tab.sessionId === activeSession}
                  onDraftChange={(dirty) => (composerDirty = dirty)}
                  onOpenSession={(sessionId) => adoptComposerTab(sessionId)}
                  onOpenFleet={() => navigate("fleet")}
                />
              </div>
            {:else}
              <div
                class="panel"
                role="tabpanel"
                id="panel-{tab.sessionId}"
                aria-labelledby="tab-{tab.sessionId}"
                hidden={tab.sessionId !== activeSession}
              >
                <SessionDetail
                  sessionId={tab.sessionId}
                  active={showSessions && tab.sessionId === activeSession}
                  onOpenSession={(id) => openSessionTab(id)}
                  onActivity={() => (openSessions = markUnread(openSessions, tab.sessionId))}
                  onNewConversation={(root, text) => {
                    openComposer("free", root);
                    void tick().then(() => composerView?.useText(text));
                  }}
                  onOpenFile={(root, file, line) => {
                    view = "editor";
                    editorContext = { root, target: null, initialFile: file, initialLine: line ?? null };
                  }}
                />
              </div>
            {/if}
          {/each}
        </div>
      {/if}
      {#if editorContext}
        {#key editorContext.root + (editorContext.initialFile ?? "") + (editorContext.initialLine ?? "")}
          <Editor bind:this={editorView} bind:fileSelected
            root={editorContext.root}
            target={editorContext.target}
            initialFile={editorContext.initialFile}
            initialLine={editorContext.initialLine}
            onBack={closeEditor}
          />
        {/key}
      {:else if reviewOpen && $activeProject}
        <Review
          root={$activeProject}
          onEditWorktree={(worktreePath, target, file, line) => {
            view = "editor";
            editorContext = {
              root: worktreePath,
              target,
              initialFile: file ?? null,
              initialLine: line ?? null,
            };
          }}
          onBack={() => (reviewOpen = false)}
        />
      {:else if view === "project"}
        <Project onGate={openGate}
          onOpenEditor={() => openProjectEditor()}
          onOpenReview={() => (reviewOpen = true)}
          onPropose={() => openComposer("propose")}
        />
      {:else if view === "permissions"}
        <Permissions target={permissionTarget} onShowAll={() => navigate("permissions")} />
      {:else if view === "fleet"}
        <Fleet onStart={async id => {
          openComposer("free", $activeProject);
          await tick();
          if (activeSession !== NEW_SESSION_TAB || guard) return;
          if ($activeProject) composerView?.useFolder($activeProject);
          composerView?.chooseAgent(id);
          composerView?.setLaunchMode("free");
        }} />
      {:else if view === "analytics"}
        <Usage />
      {:else if view === "settings"}
        <!-- `home` is where `view` waits until the remembered one is known:
             an empty region for a moment, never another view's. -->
        <Settings bind:category={settingsCategory} onFleet={() => navigate("fleet")}
          onEditFile={(file) => openProjectEditor(file)}
          onGuarded={(go) => leaveEditor(go)}
        />
      {/if}
    </main>

    <StatusBar
      onGate={openGate}
      onNavigate={navigate}
      onOpenSession={(sessionId) =>
        leaveEditor(() => {
          editorContext = null;
          reviewOpen = false;
          openSessionTab(sessionId);
        })}
      onNotice={goToNotice}
    />
  </div>
</div>
</div>

{#if paletteOpen}
  <Palette onClose={(restoreFocus) => void closePalette(restoreFocus)} onNavigate={navigate}
    onOpenSession={(id) => leaveEditor(() => openSessionTab(id))} onOpenChange={openGate}
    onPanel={panelSession ? askPanel : undefined} />
{/if}

{#if discardComposer}
  <ConfirmDialog
    title={$t("confirm.title")}
    message={$t("sessions.composer.discard.message")}
    confirmLabel={$t("sessions.composer.discard.confirm")}
    onConfirm={() => {
      discardComposer = false;
      composerDirty = false;
      closeSessionTab(NEW_SESSION_TAB);
    }}
    onCancel={() => (discardComposer = false)}
  />
{/if}

<!-- Outside the shell, like every floating surface: a notice that arrives or
     leaves takes no height from the column and moves nothing in it. -->
{#snippet updateCard()}<UpdateNotice />{/snippet}
<Notices frame={noticeFrame} onGo={goToNotice} corner={noticeSettings($uiState).corner} update={updateCard} />

<UpdateFlow />

{#if onboardingOpen}
  <Onboarding onClose={() => (onboardingOpen = false)} />
{/if}

{#if quittingTerminals > 0}
  <ConfirmDialog
    title={$t("terminal.quit.title")}
    message={quittingTerminals === 1 ? $t("terminal.quit.one") : $t("terminal.quit.many", { n: quittingTerminals })}
    confirmLabel={$t("terminal.quit.confirm")}
    onConfirm={() => {
      quittingTerminals = 0;
      closeAfterTerminals();
    }}
    onCancel={() => (quittingTerminals = 0)}
  />
{/if}

{#if guard}
  <ConfirmDialog
    title={$t("confirm.title")}
    message={$t("editor.guard.message", { files: $dirtyFiles.join(", ") })}
    confirmLabel={$t("editor.guard.discard")}
    extraLabel={$t("editor.guard.save")}
    onExtra={() => {
      // The third path the requirement names: save, then continue. The editor
      // owns the save, so it is asked to flush before the guard releases.
      const pendingGuard = guard;
      guard = null;
      void saveDirtyThen(() => {
        if (pendingGuard?.kind === "close") void invoke("close_confirmed");
        else pendingGuard?.go();
      });
    }}
    onConfirm={() => {
      const pendingGuard = guard;
      guard = null;
      if (pendingGuard?.kind === "close") void invoke("close_confirmed");
      else pendingGuard?.go();
    }}
    onCancel={() => (guard = null)}
  />
{/if}

<style>
  .preparing {position:fixed;inset:0;z-index:200;background:var(--bg);display:grid;place-items:center;}
  .shell {
    display: flex;
    height: calc(100vh - 34px);
    /* `clip`, not `hidden`: focusing or revealing a control can scroll a hidden
       box, and then the whole shell sits sideways with no way back. */
    overflow: clip;
    background: var(--bg);
  }
  .main {
    flex: 1;
    min-width: 0;
    /* A column of bars whose count varies (the daemon banner is conditional;
       the notices float and are not in it): every bar keeps its natural
       height and the routed view takes the remainder. A fixed grid row template cannot express
       that — when a conditional bar is absent, auto-placement shifts the
       view out of its 1fr track and the shell stops filling the window. */
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .main > :global(:not(main)) {
    flex: 0 0 auto;
  }
  main {
    flex: 1 1 0;
    overflow: clip;
    min-height: 0;
  }
  /* The strip sits above the panels and every panel takes the rest. `hidden`
     needs the explicit `display: none` because a flex child's display would
     otherwise win over the attribute's UA default. */
  .sessionSurface {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
    gap: var(--sp-2);
  }
  .sessionSurface .panel {
    flex: 1 1 0;
    min-height: 0;
  }
  .sessionSurface[hidden], .sessionSurface .panel[hidden] {
    display: none;
  }
  .banner {
    display: flex;
    flex-wrap: wrap;
    gap: var(--sp-3);
    align-items: baseline;
    padding: var(--sp-2) var(--sp-4);
    background: var(--danger);
    color: #fff;
    font-size: var(--fs-dense);
  }
  .banner .mono {
    font-family: var(--font-mono);
  }
  .bannerActions {
    margin-left: auto;
    display: flex;
    gap: var(--sp-2);
  }
  .bannerActions button {
    color: #fff;
    border-color: rgb(255 255 255 / 0.5);
    /* Deliberately tighter than the skin's --sp-2 (design D1). */
    gap: var(--sp-1);
    font-size: var(--fs-caption);
  }
</style>
