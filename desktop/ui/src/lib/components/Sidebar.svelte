<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { dayTime } from "../time";
  import { stretches } from "../conversation-store";
  import { conversationIdOf, rowOf, shownState } from "../conversations";
  import { locale, t } from "../i18n";
  import type { IconName } from "../icons";
  import type { ViewId } from "../registry";
  import {
    activeProject,
    allSessions,
    forgetProject,
    identity,
    isLive,
    pending,
    pickAndRegisterProject,
    projects,
    pushNotice,
    sessions,
    switchProject,
  } from "../stores";
  import { footIdentity } from "../identity";
  import {
    type BucketId,
    agentLabelOf,
    configurationOf,
    bucketSessions,
    groupSessions,
    projectName as leafOf,
  } from "../tree";
  import Avatar from "./Avatar.svelte";
  import FullMark from "./FullMark.svelte";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import Icon from "./Icon.svelte";
  import { setNavCollapsed, setNavOpenExpanded, setNavSplit, setNavWidth, uiState } from "../ui-state";
  import { NEW_SESSION_TAB } from "../session-tabs";
  import { MIN_NAV_PX, MIN_TREE_PX, STEP_PX, clampNavHeight, stepNavHeight } from "../nav-split";
  import { MIN_WIDTH_PX, clampNavWidth, maxNavWidth } from "../nav-width";

  let {
    view,
    onNavigate,
    onPreferences,
    accountSelected,
    onPickProject,
    onOpenSession,
    onNewSessionIn,
    openSessions = [],
    activeSession = null,
    onCloseSession,
  }: {
    view: ViewId;
    accountSelected: boolean;
    onPreferences: (area: "appearance" | "connections" | "account") => void;
    onNavigate: (view: ViewId) => void;
    onPickProject: () => void;
    onOpenSession: (sessionId: string) => void;
    /** Start work in this project: to the composer, with it already chosen. */
    onNewSessionIn: (root: string) => void;
    /**
     * The session ids that currently hold a tab. The bar marks its rows with
     * it; the shell owns the list, so this is the same truth read sideways and
     * never a second one.
     */
    openSessions?: string[];
    /** The tab in front, or `null` when the listing is. */
    activeSession?: string | null;
    /** Close a tab, by the same rule the strip closes one with. */
    onCloseSession?: (sessionId: string) => void;
  } = $props();

  /** Ids with a tab, as a set: the row asks this once per draw, not per tab. */
  const openIds = $derived(new Set(openSessions));

  /**
   * The open tabs, in the strip's own order, each with whatever the daemon
   * knows about its session.
   *
   * Driven by `openSessions`, not by the session list: a tab whose session the
   * listing has not caught up with is still open, and dropping its row would
   * make the bar and the strip disagree about what exists.
   */
  const openRows = $derived(
    openSessions.map((sessionId) => {
      const session = rowOf($allSessions, sessionId, $stretches) ?? null;
      return {
        sessionId,
        session,
        label:
          sessionId === NEW_SESSION_TAB
            ? $t("nav.open.newSession")
            : session
              ? rowLabel(session)
              : $t("conv.agent"),
      };
    }),
  );

  /**
   * `Delete` on a focused row closes it, as in the strip. Declared here rather
   * than inline so the row markup stays a row.
   */
  function onOpenRowKeys(event: KeyboardEvent, sessionId: string) {
    if (event.key !== "Delete") return;
    event.preventDefault();
    onCloseSession?.(sessionId);
  }

  /** Collapsed project nodes, by root. The tree opens expanded. */
  let collapsed = $state(new Set<string>());
  /** Whether the whole bar is folded to its rail, remembered across runs. */
  let folded = $state($uiState.navCollapsed);

  /** Folds or unfolds the bar and remembers the choice beside the theme. */
  function toggleFold() {
    folded = !folded;
    setNavCollapsed(folded);
  }

  /**
   * How the bar's height is split. `null` means "as the browser lays it out",
   * which is what a profile that never touched the divider gets.
   */
  let navSplit: number | null = $state($uiState.navSplit);
  let navEl: HTMLElement | undefined = $state();
  let treeEl: HTMLElement | undefined = $state();
  /** Plain, not reactive: only the pointer handlers read it, mid-drag. */
  let dragFrom: { y: number; nav: number; available: number } | null = null;

  /** The height the two zones have to share right now. */
  function availableHeight(): number {
    return (navEl?.offsetHeight ?? 0) + (treeEl?.offsetHeight ?? 0);
  }

  function startDrag(event: PointerEvent) {
    if (!navEl) return;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    dragFrom = { y: event.clientY, nav: navEl.offsetHeight, available: availableHeight() };
    event.preventDefault();
  }

  function onDragMove(event: PointerEvent) {
    if (!dragFrom) return;
    navSplit = clampNavHeight(dragFrom.nav + (event.clientY - dragFrom.y), dragFrom.available);
  }

  function endDrag() {
    if (!dragFrom) return;
    dragFrom = null;
    setNavSplit(navSplit);
  }

  /**
   * A remembered split that no longer fits falls back to one that does — the
   * same spirit as the window geometry, which is validated against the screens
   * that exist. The inequality is what makes this converge: without it the
   * effect writes the value it just read and loops, because the value it writes
   * is what changes the height it reads.
   */
  function reclamp() {
    if (navSplit === null || folded || !navEl || !treeEl) return;
    const fixed = clampNavHeight(navSplit, availableHeight());
    if (fixed !== navSplit) navSplit = fixed;
  }

  /**
   * The divider is a control, so it answers to the keyboard: a step each way,
   * and the two ends by name. No global key is minted for it.
   */
  function onSplitKeys(event: KeyboardEvent) {
    const available = availableHeight();
    const current = navSplit ?? navEl?.offsetHeight ?? MIN_NAV_PX;
    let next: number | null = null;
    if (event.key === "ArrowUp") next = stepNavHeight(current, -STEP_PX, available);
    else if (event.key === "ArrowDown") next = stepNavHeight(current, STEP_PX, available);
    else if (event.key === "Home") next = clampNavHeight(MIN_NAV_PX, available);
    else if (event.key === "End") next = clampNavHeight(available, available);
    if (next === null) return;
    event.preventDefault();
    event.stopPropagation();
    navSplit = next;
    setNavSplit(next);
  }

  /**
   * The bar's width as its edge left it; `null` is the default, which follows
   * the window. What is drawn is always what the window admits, so a narrow
   * window borrows the room and gives it back instead of rewriting the choice
   * (pulido-de-la-sesion D7).
   */
  let navWidth: number | null = $state($uiState.navWidth);
  let windowWidth = $state(window.innerWidth);
  const shownWidth = $derived(navWidth === null ? null : clampNavWidth(navWidth, windowWidth));
  let barEl: HTMLElement | undefined = $state();
  /** Plain, not reactive: only the pointer handlers read it, mid-drag. */
  let edgeFrom: { x: number; width: number } | null = null;

  function currentWidth(): number {
    return shownWidth ?? barEl?.offsetWidth ?? MIN_WIDTH_PX;
  }

  function startEdge(event: PointerEvent) {
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    edgeFrom = { x: event.clientX, width: currentWidth() };
    event.preventDefault();
  }

  function onEdgeMove(event: PointerEvent) {
    if (!edgeFrom) return;
    navWidth = clampNavWidth(edgeFrom.width + (event.clientX - edgeFrom.x), windowWidth);
  }

  function endEdge() {
    if (!edgeFrom) return;
    edgeFrom = null;
    // A press that moved nothing chose nothing: the default stays the default.
    if (navWidth !== $uiState.navWidth) setNavWidth(navWidth);
  }

  function resetWidth() {
    navWidth = null;
    setNavWidth(null);
  }

  /** The same keys as the divider inside the bar, along the other axis. */
  function onEdgeKeys(event: KeyboardEvent) {
    let next: number | null = null;
    if (event.key === "ArrowLeft") next = currentWidth() - STEP_PX;
    else if (event.key === "ArrowRight") next = currentWidth() + STEP_PX;
    else if (event.key === "Home") next = MIN_WIDTH_PX;
    else if (event.key === "End") next = maxNavWidth(windowWidth);
    else if (event.key !== "Delete") return;
    event.preventDefault();
    event.stopPropagation();
    if (next === null) {
      resetWidth();
      return;
    }
    navWidth = clampNavWidth(next, windowWidth);
    setNavWidth(navWidth);
  }

  /** The node whose forget is awaiting confirmation. */
  let forgetTarget: { root: string; name: string } | null = $state(null);

  // Project -> Sessions, aggregated in the client from the global session list
  // joined with the project registry (design D7).
  const tree = $derived(groupSessions($projects, $allSessions));

  /** What the foot shows about the mesh identity, decided in `identity.ts`. */
  const foot = $derived(footIdentity($identity));

  /** The state glyph of the design system's vocabulary (never colour alone). */
  function stateGlyph(state: string): string {
    switch (state) {
      case "active":
        return "▶";
      case "starting":
        return "◔";
      case "waiting_permission":
        // The design system's status vocabulary spells this one `●` (glyph +
        // count + word). The bar used `‖` and was the odd surface out.
        return "●";
      case "waiting_instruction":
        return "❯";
      case "interrupted":
        return "▲";
      case "ended":
        return "■";
      // A conversation with no process (conversacion-que-continua D3, P6).
      case "paused":
        return "‖";
      case "failed":
        return "▲";
      default:
        // Every state the contract declares is named above, and a test enforces
        // that. This arm exists only for a daemon newer than this build.
        return "■";
    }
  }

  /**
   * The glyph of a bucket header. Taken from the state that defines the bucket
   * so the header and the rows under it cannot disagree (design D1).
   */
  const BUCKET_GLYPH: Record<BucketId, string> = {
    decision: "●",
    instruction: "❯",
    working: "▸",
    stopped: "■",
  };

  function rowLabel(session: import("../stores").SessionInfo): string {
    if (session.title) return session.title;
    return [agentLabelOf(session), dayTime(session.startedAt, $locale)].join(" · ");
  }

  /**
   * "Open folder…": the client's dialog, then the contract's `project/register`
   * BEFORE anything else happens. Opening a folder from the nav also means
   * going there, so the scope follows — unlike the composer's chip, which only
   * aims a launch.
   */
  async function openFolder() {
    try {
      const root = await pickAndRegisterProject();
      if (!root) return; // dismissed: nothing chosen, nothing said
      switchProject(root);
      pushNotice($t("projects.opened", { project: leafOf(root) }), "info");
    } catch (raw) {
      const e = raw as { message?: string; detail?: string | null; remedy?: string | null };
      const detail = e?.detail ?? e?.message ?? String(raw);
      pushNotice(
        e?.remedy ? `${detail} — ${e.remedy}` : `${$t("common.error")}: ${detail}`,
        "danger",
      );
    }
  }

  /**
   * Forgetting is a listing decision, so the confirmation says exactly that and
   * nothing stronger: no file, no session and no log is touched, and the
   * project returns the moment it is used again.
   */
  async function forget(root: string, name: string) {
    forgetTarget = null;
    try {
      await forgetProject(root);
      pushNotice($t("projects.forgotten", { project: name }), "info");
    } catch (raw) {
      const e = raw as { message?: string; detail?: string | null };
      pushNotice(`${$t("common.error")}: ${e?.detail ?? e?.message ?? String(raw)}`, "danger");
    }
  }

  function toggle(root: string) {
    const next = new Set(collapsed);
    if (!next.delete(root)) next.add(root);
    collapsed = next;
  }

  const ITEMS: { id: ViewId; icon: IconName; key?: string }[] = [
    // The composer sits first and unnumbered: it is where work starts, and the
    // numbered keys belong to the five first-level views they always did.
    { id: "home", icon: "plus" },
    { id: "sessions", icon: "sessions", key: "1" },
    { id: "project", icon: "project", key: "2" },
    { id: "permissions", icon: "permissions", key: "3" },
    { id: "fleet", icon: "fleet", key: "4" },
    { id: "analytics", icon: "analytics", key: "5" },
    { id: "editor", icon: "editor" },
  ];

  const liveSessions = $derived(
    $sessions.filter((session) => isLive(session.state)).length,
  );

  const projectName = $derived($activeProject ? leafOf($activeProject) : null);

  function counterFor(id: ViewId): { value: number; warn: boolean } | null {
    if (id === "sessions" && liveSessions > 0) {
      return { value: liveSessions, warn: false };
    }
    if (id === "permissions" && $pending.length > 0) {
      return { value: $pending.length, warn: true };
    }
    return null;
  }
</script>

<svelte:window bind:innerWidth={windowWidth} onresize={reclamp} />

<aside
  class:folded
  bind:this={barEl}
  style:width={folded || shownWidth === null ? null : shownWidth + "px"}
  aria-label={$t("nav.viewLabel")}
>
  {#if !folded}
    <!-- The bar's own edge, which is what moves it: the ARIA window-splitter
         again, along the other axis. Silenced for the same reason as the one
         between the entries and the tree. -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      class="edge"
      role="separator"
      tabindex="0"
      aria-orientation="vertical"
      aria-label={$t("nav.width.label")}
      aria-valuenow={Math.round(shownWidth ?? barEl?.offsetWidth ?? MIN_WIDTH_PX)}
      aria-valuemin={MIN_WIDTH_PX}
      aria-valuemax={maxNavWidth(windowWidth)}
      title={$t("nav.width.hint")}
      onpointerdown={startEdge}
      onpointermove={onEdgeMove}
      onpointerup={endEdge}
      onpointercancel={endEdge}
      ondblclick={resetWidth}
      onkeydown={onEdgeKeys}
    ></div>
  {/if}
  <div class="identity">
    <svg
        class="mark"
        viewBox="0 0 256 256"
        role="img"
        aria-hidden="true"
        focusable="false"
      >
        <!-- The mark of brand/meltemi-mark-gradient.svg, inlined so the chrome
             needs no asset fetch and the gradient can fall back to the system
             text color under forced colors. -->
        <defs>
          <linearGradient
            id="melMark"
            x1="38"
            y1="222"
            x2="219"
            y2="54"
            gradientUnits="userSpaceOnUse"
          >
            <stop offset="0" stop-color="var(--mel-aegean)" />
            <stop offset="1" stop-color="var(--mel-wind)" />
          </linearGradient>
        </defs>
        <path
          class="stroke"
          d="M43 178C43 125 57 100 78 100C99 100 109 127 109 176C109 105 132 67 158 67C185 67 199 97 196 132C194 154 185 169 172 177C189 176 205 166 217 152C224 144 230 133 234 122"
          fill="none"
          stroke="url(#melMark)"
          stroke-width="25"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
        <path
          class="hull"
          d="M45 199C87 211 145 215 202 189C195 204 177 216 151 220C106 226 67 215 45 199Z"
          fill="url(#melMark)"
        />
      </svg>
      <span class="brand-wordmark">{$t("app.title")}</span>
      <!-- Folding is a visible control, never a hover reveal: a control that
           appears under the pointer is one the keyboard cannot reach. -->
      <button
        class="fold ghost"
        onclick={toggleFold}
        aria-expanded={!folded}
        title={$t(folded ? "nav.fold.expand" : "nav.fold.collapse")}
        aria-label={$t(folded ? "nav.fold.expand" : "nav.fold.collapse")}
      >
        <Icon name={folded ? "chevronRight" : "chevronLeft"} size={14} />
      </button>
  </div>

  <!-- Folded, this is a caret alone: it says what it opens, and its title says
       which project it is standing for. -->
  <button
    class="project ghost"
    onclick={onPickProject}
    aria-label={$t("projects.switch")}
    title={projectName ?? $t("nav.noProject")}
  >
    {#if !folded}<Icon name="project" size={16}/>{/if}
    <span class="name">{projectName ?? $t("nav.noProject")}</span>
    <Icon name="chevronDown" size={14} />
  </button>

  <nav
    id="nav-entries"
    bind:this={navEl}
    style:height={folded || navSplit === null ? null : navSplit + "px"}
  >
    {#each ITEMS as item (item.id)}
      {@const counter = counterFor(item.id)}
      <button
        class="item ghost"
        class:current={view === item.id}
        aria-current={view === item.id ? "page" : undefined}
        onclick={() => onNavigate(item.id)}
        aria-label={$t(("nav." + item.id) as never)}
        title={$t(("nav." + item.id) as never)}
      >
        <Icon name={item.icon} size={16} />
        <span class="label">{$t(("nav." + item.id) as never)}</span>
        {#if counter}
          <span class="pill counter" class:warn={counter.warn}>
            {item.id === "sessions" ? $t("sessions.liveCount", { n: counter.value }) : counter.value}
          </span>
        {:else if item.key}
          <kbd>{item.key}</kbd>
        {/if}
      </button>
    {/each}
  </nav>

  <!-- The line that divides the two zones is the control that moves them. It
       carries the hairline the projects header used to draw, because a rule
       that now divides should read as a divider and not as a heading. -->
  <!-- A separator is non-interactive UNTIL it is focusable, and then it is the
       ARIA window-splitter: a widget with a value and two bounds. The compiler
       cannot tell those apart, so both rules are silenced here and only here,
       and the pattern is asserted by test instead. -->
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div
    class="split"
    role="separator"
    tabindex="0"
    aria-orientation="horizontal"
    aria-controls="nav-entries"
    aria-label={$t("nav.split.label")}
    aria-valuenow={Math.round(navSplit ?? navEl?.offsetHeight ?? 0)}
    aria-valuemin={MIN_NAV_PX}
    aria-valuemax={Math.max(MIN_NAV_PX, availableHeight() - MIN_TREE_PX)}
    onpointerdown={startDrag}
    onpointermove={onDragMove}
    onpointerup={endDrag}
    onpointercancel={endDrag}
    onkeydown={onSplitKeys}
  ></div>

  <!-- The open tabs, seen from the side. The same set, the same order, the same
       one in front, closed by the same function — not a second truth about what
       is open (design D3). Folded to the rail it goes with the tree, and the
       strip stays the way to every tab. Its rows repeat that strip and the tree
       below, so it starts as its title and count (abiertas-plegadas). -->
  {#if openRows.length > 0}
    <div class="tabs">
      <button
        class="sectionTitle foldTabs ghost"
        aria-expanded={$uiState.navOpenExpanded}
        onclick={() => setNavOpenExpanded(!$uiState.navOpenExpanded)}
      >
        <Icon name={$uiState.navOpenExpanded ? "chevronDown" : "chevronRight"} size={12} />
        {$t("nav.open.title", { n: String(openRows.length) })}
      </button>
      {#if $uiState.navOpenExpanded}
      <ul>
        {#each openRows as row (row.sessionId)}
          {@const current = row.sessionId === activeSession}
          <li>
            <button
              class="leaf ghost"
              class:current
              aria-current={current ? "true" : undefined}
              onclick={() => onOpenSession(row.sessionId)}
              onkeydown={(event) => onOpenRowKeys(event, row.sessionId)}
            >
              {#if row.session}
                <Avatar id={agentLabelOf(row.session)} size={16} />
              {/if}
              <span class="agent"
                >{row.label}</span
              >
              {#if row.session?.mode === "full"}<FullMark />{/if}
              {#if current}
                <!-- Shape and word, like every other state in this bar. -->
                <span class="openMark">
                  <span aria-hidden="true">▸</span>
                  <span class="sr">{$t("nav.open.current")}</span>
                </span>
              {/if}
            </button>
            <button
              class="quick ghost"
              aria-label={$t("nav.open.close", {
                session: row.label,
              })}
              title={$t("nav.open.close", {
                session: row.label,
              })}
              onclick={() => onCloseSession?.(row.sessionId)}
            >
              <Icon name="close" size={12} />
            </button>
          </li>
        {/each}
      </ul>
      {/if}
    </div>
  {/if}

  <!-- The projects section is permanent chrome, not something a modal reveals:
       it is where the shell says what it knows about, and it stays put. -->
  <div class="section">
    <span class="sectionTitle">{$t("projects.title")}</span>
    <button class="ghost open" onclick={() => void openFolder()}>
      <Icon name="plus" size={12} />
      {$t("projects.open")}
    </button>
  </div>

  <div class="tree" bind:this={treeEl} role="tree" aria-label={$t("nav.tree")}>
    {#if tree.length === 0}
      {#if $activeProject}
        <button class="ghost activeRoot" onclick={() => onNavigate("project")} title={$activeProject}>
          <Icon name="project" size={15}/><span class="name">{projectName}</span>
        </button>
      {:else}
        <p class="hint empty">{$t("projects.empty")}</p>
      {/if}
    {/if}
    {#each tree as group (group.root)}
      {@const open = !collapsed.has(group.root)}
      {@const current = group.root === $activeProject}
      <div class="group" role="treeitem" aria-expanded={open} aria-selected={current}>
        <div class="groupRow" class:current>
          <button
            class="twisty ghost"
            aria-label={$t(open ? "nav.tree.collapse" : "nav.tree.expand", {
              project: group.name,
            })}
            onclick={() => toggle(group.root)}
          >
            <Icon name={open ? "chevronDown" : "chevronRight"} size={12} />
          </button>
          <button
            class="groupName ghost"
            title={group.root}
            onclick={() => switchProject(group.root)}
          >
            <span class="name">{group.name}</span>
            {#if !group.exists}
              <span class="pill danger">{$t("projects.absent")}</span>
            {:else if group.live > 0}
              <span class="pill ok">{group.live}</span>
            {:else}
              <span class="count">{group.sessions.length}</span>
            {/if}
          </button>
          <!-- Always rendered, never revealed on hover: a control that appears
               under the pointer is a control the keyboard cannot reach. -->
          <button
            class="quick ghost"
            aria-label={$t("nav.tree.newSession", { project: group.name })}
            title={$t("nav.tree.newSession", { project: group.name })}
            onclick={() => onNewSessionIn(group.root)}
          >
            <Icon name="plus" size={12} />
          </button>
          <button
            class="quick ghost"
            aria-label={$t("projects.forget.action", { project: group.name })}
            title={$t("projects.forget.action", { project: group.name })}
            onclick={() => (forgetTarget = group)}
          >
            <Icon name="close" size={12} />
          </button>
        </div>

        {#if !group.exists}
          <!-- A root that vanished keeps its node: the registry is the daemon's
               and a surface that hides rows decides what it holds. -->
          <p class="hint remedy">{$t("projects.absent.remedy")}</p>
        {/if}

        {#if open}
          <!-- Inside the project, the sessions are ordered by what they ask of
               you: a decision first, then an instruction, then what is working,
               then what is over. The split is the tested pure function, so the
               terminal can be held to the same table (design D1). -->
          {#each bucketSessions(group.sessions) as bucket (bucket.id)}
            <p class="bucket" title={$t(("nav.bucket." + bucket.id) as never)}>
              <span aria-hidden="true">{BUCKET_GLYPH[bucket.id]}</span>
              <span class="bucketName">{$t(("nav.bucket." + bucket.id) as never)}</span>
              <span class="count">{bucket.total}</span>
            </p>
            <ul role="group" aria-label={$t(("nav.bucket." + bucket.id) as never)}>
              {#each bucket.sessions as session (session.sessionId)}
                <li>
                  <button
                    class="leaf ghost"
                    title={$t(("state." + shownState(session)) as never)}
                    onclick={() => onOpenSession(session.sessionId)}
                  >
                    <Avatar id={agentLabelOf(session)} size={16} />
                    <span class="agent">{rowLabel(session)}</span>
                    {#if session.profile}
                      <span class="pill sub">{configurationOf(session)}</span>
                    {/if}
                    {#if session.mode === "full"}<FullMark />{/if}
                    {#if openIds.has(conversationIdOf(session))}
                      <!-- Shape AND word: a dot alone would be colour by
                           another name. -->
                      <span class="openMark">
                        <span aria-hidden="true">•</span>
                        <span class="sr">{$t("nav.bucket.open")}</span>
                      </span>
                    {/if}
                    <span class="leafState" data-state={shownState(session)}>
                      <span aria-hidden="true">{stateGlyph(shownState(session))}</span>
                      <span class="sr">{$t(("state." + shownState(session)) as never)}</span>
                    </span>
                  </button>
                </li>
              {/each}
              {#if bucket.capped}
                <li class="hint">
                  <button class="ghost more" onclick={() => { switchProject(group.root); onNavigate("sessions"); }}>
                    {$t("nav.bucket.seeAll", { n: String(bucket.total) })}
                  </button>
                </li>
              {/if}
            </ul>
          {/each}
          {#if group.sessions.length === 0}
            <ul role="group">
              <li class="hint">{$t("nav.tree.empty")}</li>
            </ul>
          {/if}
        {/if}
      </div>
    {/each}
  </div>

  <div class="bottom">
    <!-- The mesh identity, above Settings, which stays the last entry. Outside
         the navigation/tree split by construction: this foot is a sibling of
         both and takes no part in their arithmetic (design D6). Absent unless
         identity is configured — a permanent invitation in the chrome of
         somebody who never wanted it would be asking for something, and this
         change asks for nothing (design D7). -->
    {#if foot.kind !== "hidden"}
      <button
        class="item ghost identity"
        onclick={() => onPreferences("connections")}
        aria-label={foot.kind === "who"
          ? $t("settings.identity") + ": " + foot.user
          : foot.kind === "link"
            ? $t("nav.identity.link")
            : $t("nav.identity.attention")}
        title={foot.kind === "who" ? foot.user : undefined}
      >
        <Icon name="identity" size={16} />
        <span class="label">
          {#if foot.kind === "who"}
            <span class="who">{foot.user}</span>
            <span class="count"
              >{foot.machines === 1
                ? $t("nav.identity.oneMachine")
                : $t("nav.identity.machines", { n: String(foot.machines) })}</span
            >
          {:else if foot.kind === "link"}
            {$t("nav.identity.link")}
          {:else}
            {$t("nav.identity.attention")}
          {/if}
        </span>
      </button>
    {/if}
    <button class="item ghost account" class:current={view === "settings" && accountSelected}
      aria-current={view === "settings" && accountSelected ? "page" : undefined}
      onclick={() => onPreferences("account")} aria-label={$t("prefs.account")} title={$t("prefs.account")}>
      <Icon name="account" size={17}/>
      <span class="label">{$t("prefs.account")}</span>
    </button>
    <button
      class="item ghost"
      class:current={view === "settings" && !accountSelected}
      aria-current={view === "settings" && !accountSelected ? "page" : undefined}
      onclick={() => onPreferences("appearance")}
      aria-label={$t("nav.settings")}
      title={$t("nav.settings")}
    >
      <Icon name="settings" size={16} />
      <span class="label">{$t("nav.settings")}</span>
    </button>
  </div>
</aside>

{#if forgetTarget}
  <ConfirmDialog
    title={$t("projects.forget.title", { project: forgetTarget.name })}
    message={$t("projects.forget.warning")}
    confirmLabel={$t("projects.forget")}
    onConfirm={() => forgetTarget && void forget(forgetTarget.root, forgetTarget.name)}
    onCancel={() => (forgetTarget = null)}
  />
{/if}

<style>
  aside.folded {
    width: 52px;
    padding-inline: var(--sp-1);
  }
  /* Folded: the words go, the reach stays — every entry keeps its icon, its
     focus ring and its accessible name, and the permission counter keeps its
     place because it is the one signal the shell must never hide. */
  aside.folded .brand-wordmark,
  aside.folded .label,
  aside.folded kbd,
  aside.folded .project .name,
  aside.folded .section {
    display: none;
  }
  /* The project tree is a panel of content, not a navigation entry: at 52px it
     would be text broken into single-letter columns. It goes as a whole, and
     nothing goes with it — its projects and sessions stay reachable through the
     Sessions entry and the project switcher, both of which remain on the rail. */
  aside.folded .tree,
  aside.folded .tabs,
  aside.folded .split {
    display: none;
  }
  aside.folded .item,
  aside.folded .project {
    justify-content: center;
  }
  aside.folded .identity {
    flex-direction: column;
    gap: var(--sp-1);
    align-items: center;
    padding-inline: 0;
  }
  aside.folded .project {
    padding-inline: 0;
  }
  /* The auto margin that pushes the control to the far end of the header row
     would push it off-centre once the header becomes a column. */
  aside.folded .fold {
    margin-left: 0;
  }
  /* Without the tree there is nothing to take the leftover height, so the
     settings entry is pushed to the foot where it sits when unfolded. */
  aside.folded nav {
    flex: 1;
  }
  /* Two lines inside one row: the login name and the count under it. The row
     keeps the same height discipline as every other entry when folded, where
     only the mark shows. */
  .identity .label {
    display: grid;
    gap: 0;
    min-width: 0;
  }
  .identity .who {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .identity .count {
    font-size: var(--fs-caption);
    color: var(--text-muted);
  }
  .fold {
    margin-left: auto;
    padding: 2px;
    line-height: 0;
  }
  aside {
    width: clamp(216px, max(13.5rem, 17vw), 264px);
    flex: none;
    background: var(--panel);
    border-right: 1px solid var(--hair);
    display: flex;
    flex-direction: column;
    padding: var(--sp-3) var(--sp-2) var(--sp-2);
    gap: var(--sp-3);
    min-height: 0;
    position: relative;
  }
  /* A 9px grab area straddling the bar's border. It sits over the view's first
     pixels, never over a control: every view starts with its own padding. */
  .edge {
    position: absolute;
    z-index: 2;
    inset-block: 0;
    right: -5px;
    width: 9px;
    cursor: col-resize;
    touch-action: none;
  }
  .edge::after {
    content: "";
    position: absolute;
    inset-block: 0;
    left: 3px;
    width: 2px;
  }
  .edge:hover::after,
  .edge:focus-visible::after {
    background: var(--accent);
  }
  .edge:focus-visible {
    outline-offset: -3px;
    border-radius: 2px;
  }
  .project {
    display: flex;
    background: var(--surface);
    border-color: var(--hair);
    border-radius: var(--radius-panel);
    padding: var(--sp-2);
    font-weight: 500;
    text-align: left;
  }
  .identity {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 var(--sp-1);
  }
  .identity .mark {
    width: 24px;
    height: 24px;
    flex: none;
  }
  .brand-wordmark {
    font-size: var(--fs-section);
    font-weight: 600;
    letter-spacing: 0.01em;
    background: linear-gradient(135deg, var(--mel-aegean), var(--mel-wind));
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
  }
  .project .name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--fs-dense);
  }
  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
    /* Both are mandatory once the divider sets an explicit height: a column
       flex item defaults to min-height auto and cannot shrink below its own
       buttons, so without these the entries spill out of the box. */
    min-height: 0;
    overflow-y: auto;
  }
  /* A 12px grab area with its hairline centred in it. The area is the target;
     the line is what the eye follows. */
  .split {
    flex: none;
    height: var(--sp-3);
    margin-bottom: calc(-1 * var(--sp-1));
    position: relative;
    cursor: row-resize;
  }
  .split::after {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    top: 5px;
    height: 1px;
    background: var(--hair);
  }
  .split:hover::after,
  .split:focus-visible::after {
    background: var(--accent);
  }
  /* The focus ring is pulled inside the 12px grab area so it hugs the line.
     Drawn around the whole area it reads as an empty text field — seen on the
     packaged build, which is the only place a focus ring can be judged. */
  .split:focus-visible {
    outline-offset: -5px;
    border-radius: 2px;
  }
  .item {
    display: flex;
    padding: var(--nav-y) var(--sp-2);
    border-radius: var(--radius-control);
    color: var(--text-muted);
    text-align: left;
    font-size: var(--fs-dense);
  }
  .item.current :global(svg) { color: var(--accent); }
  .item.current {
    background: color-mix(in srgb, var(--accent) 12%, transparent);
    color: var(--text);
    font-weight: 500;
  }
  .label {
    flex: 1;
  }
  .item:not(:hover, :focus-visible) kbd { visibility: hidden; }
  .item { gap: 10px; font-size: var(--fs-body); }
  .activeRoot { width: 100%; min-width: 0; color: var(--text-muted); font-size: var(--fs-dense); }
  .activeRoot .name { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  kbd {
    font: inherit;
    font-size: var(--fs-caption);
    color: var(--text-faint);
    border: 1px solid var(--border);
    border-radius: 3px;
    padding: 0 4px;
  }
  .section {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--sp-2);
    /* The hairline moved to `.split`, which is now what divides. */
    padding: 0 var(--sp-1) 0;
    margin-bottom: calc(-1 * var(--sp-2));
  }
  .sectionTitle {
    font-size: var(--fs-caption);
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-faint);
  }
  .open {
    white-space: nowrap;
    /* Deliberately tighter than the skin's --sp-2 (design D1). */
    gap: 4px;
    padding: 0 4px;
    font-size: var(--fs-caption);
    color: var(--accent);
  }
  .tree {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding-top: var(--sp-2);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  /* The hard rule that the tree never animates its layout is enforced by
     absence, not by a suppressing declaration: `scenarios_multiproyecto.rs`
     forbids the animation keywords in this file outright, which is stricter
     than any override could be — there is nothing here to override. */
  .empty {
    margin: 0;
  }
  .remedy {
    color: var(--text-muted);
    white-space: normal;
    padding-left: 22px;
  }
  .groupRow {
    display: flex;
    align-items: center;
    height: var(--row-h);
    border-radius: var(--radius-control);
  }
  .groupRow.current {
    background: var(--surface-2);
  }
  .twisty,
  .quick {
    flex: none;
    padding: 0 2px;
    color: var(--text-faint);
  }
  .quick:hover:not(:disabled) {
    color: var(--accent);
  }
  .groupName {
    display: flex;
    /* Deliberately tighter than the skin's --sp-2 (design D1). */
    gap: 6px;
    flex: 1;
    min-width: 0;
    text-align: left;
    padding: 0 4px;
    font-size: var(--fs-dense);
    font-weight: 500;
    color: var(--text);
  }
  .groupName .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .count {
    font-size: var(--fs-caption);
    color: var(--text-faint);
  }
  ul[role="group"] {
    list-style: none;
    margin: 0;
    padding: 0 0 0 18px;
  }
  /* A bucket header: glyph, word, count. Drawn only when the bucket holds
     something, so the tree never carries a line reading "Working 0". */
  .bucket {
    display: flex;
    /* Deliberately tighter than the skin's --sp-2, like the leaves it heads. */
    gap: 6px;
    align-items: baseline;
    margin: var(--sp-1) 0 0;
    padding: 0 4px 0 18px;
    font-size: var(--fs-caption);
    color: var(--text-faint);
  }
  .bucket .bucketName {
    /* Deliberately NOT the uppercase + letter-spacing of `.sectionTitle`: the
       conducted smoke measured "LISTAS PARA TU INSTRU…" truncated at the bar's
       216 px, and those two properties were most of the reason. A bucket name
       is a phrase about the rows under it, not the title of a region. */
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bucket .count {
    margin-left: auto;
  }
  /* A session that holds a tab. A mark with a word behind it, never a colour
     carrying the meaning on its own. */
  .openMark {
    flex: none;
    color: var(--accent);
  }
  .tabs {
    display: grid;
    /* A long title shortens inside the bar instead of running over the view. */
    grid-template-columns: minmax(0, 1fr);
    gap: 2px;
    padding: 0 var(--sp-2);
  }
  .foldTabs {
    justify-self: start;
    gap: var(--sp-1);
    padding: 0 4px;
  }
  .tabs ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .tabs li {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .tabs .leaf.current {
    color: var(--text);
  }
  .leaf {
    display: flex;
    min-width: 0;
    /* Deliberately tighter than the skin's --sp-2 (design D1). */
    gap: 6px;
    width: 100%;
    height: 28px;
    padding: 0 4px;
    border-radius: var(--radius-control);
    text-align: left;
    font-size: var(--fs-caption);
    color: var(--text-muted);
  }
  .leaf .agent {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .pill.sub {
    flex: none;
    max-width: 74px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* The leaf's state is a glyph with an accessible word — the design system's
     rule is that colour is never the only carrier. */
  .leafState {
    margin-left: auto;
    flex: none;
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
    color: var(--text-faint);
  }
  .leafState[data-state="active"],
  .leafState[data-state="starting"] {
    color: var(--ok);
  }
  .leafState[data-state="waiting_permission"] {
    color: var(--warn);
  }
  .leafState[data-state="waiting_instruction"] {
    color: var(--accent);
  }
  .leafState[data-state="interrupted"] {
    color: var(--danger);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .hint {
    font-size: var(--fs-caption);
    color: var(--text-faint);
    padding: 2px 4px;
  }
  .more {
    font: inherit;
    color: var(--accent);
    padding: 0;
  }
  .bottom {
    margin-top: auto;
    border-top: 1px solid var(--hair);
    padding-top: var(--sp-2);
    display: flex;
    flex-direction: column;
  }
</style>
