<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The conversational home (lanzador-conversacional): the arrival view is a
  composer with its context as chips inside it — project, agent or profile, and
  mode — and the free mode is the default. The method is not a toll: proposing
  and exploring are two chips away in the same composer, and the contract method
  each mode dispatches is written next to the send button before anything runs.
-->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { get } from "svelte/store";
  import { dayTime } from "../time";
  import { shownState } from "../conversations";
  import { scopeKey, membersOf } from "../work-groups";
  import { conn, request, type AgentCandidate, type DaemonError } from "../daemon";
  import { locale, t } from "../i18n";
  import type { MessageKey } from "../messages";
  import {
    activeProject,
    allSessions,
    AUTONOMY_MODES,
    type FleetAgent,
    onSessionEvent,
    pickAndRegisterProject,
    projects,
    pushNotice,
    refreshProjects,
    refreshSessions,
    scopedTo,
    type ListedMode,
  } from "../stores";
  import { reachWords, type AutonomyUntil } from "../full-mode";
  import FullModeDialog from "../components/FullModeDialog.svelte";
  import { sendAct } from "../send-key";
  import { agentLabelOf, projectName } from "../tree";
  import { markFleetGreeted, uiState } from "../ui-state";
  import Avatar from "../components/Avatar.svelte";
  import Chip from "../components/Chip.svelte";
  import Icon from "../components/Icon.svelte";
  import StatusBadge from "../components/StatusBadge.svelte";
  import WorktreeSetup from "../components/WorktreeSetup.svelte";

  /** The three modes of the composer. Free is the default; the rest are offers. */
  type Mode = "free" | "propose" | "explore";

  let {
    onOpenSession,
    onOpenFleet,
    participant = null,
    initialMode = "free",
    initialProject = null,
    focused = true,
    onDraftChange,
  }: {
    onOpenSession: (sessionId: string) => void;
    /** Opens the fleet view: the empty menu names it, so it must be able to go
        there (primer-arranque-del-home design D2). */
    onOpenFleet?: () => void;
    /** The mode the caller asked for: Propose routes here with it chosen. */
    participant?: { variant: boolean; agent: string; model?: string; effort?: string; mode?: ListedMode; installation?: string } | null;
    initialMode?: Mode;
    /** The project the caller named, e.g. the quick action of a nav node. */
    initialProject?: string | null;
    /**
     * Whether this composer is the tab in front. It holds the caret only when
     * it is: the panel stays mounted while another tab is read, and a hidden
     * field that grabs the focus would type into something nobody can see.
     */
    focused?: boolean;
    /**
     * Reports whether an unsent instruction is in the field, so the tab that
     * holds this composer can ask before discarding it (design D4).
     */
    onDraftChange?: (dirty: boolean) => void;
  } = $props();

  const METHOD: Record<Mode, string> = {
    free: "session/start",
    propose: "propose",
    explore: "sdd/explore",
  };

  const MODES: Mode[] = ["free", "propose", "explore"];

  // Read once: after arriving, the mode belongs to the user's chip, not to
  // whoever opened the composer.
  let expanded = $state(untrack(() => initialMode !== "free"));
  export function useFolder(next: string) {
    chooseAgent("");
    picked = next;
  }
  /** A new conversation that starts from what another one did (conversacion-que-continua D5). */
  export function useText(next: string) {
    text = next;
    box?.focus();
  }
  export function setLaunchMode(next: Mode) {
    mode = next;
    expanded = next !== "free";
    box?.focus();
  }
  let mode: Mode = $state(untrack(() => initialMode));
  let lead = $state(false);
  const coordinating = $derived(lead && mode === "free" && !participant);
  /** The chosen fleet entry id, or "" for the project's configured agent. */
  let agent = $state(untrack(() => participant?.agent ?? ""));
  let agents = $state<FleetAgent[]>([]);
  let loading = $state(false);
  let effort = $state(untrack(() => participant?.effort ?? ""));
  let customEffort = $state("");
  let launchError = $state("");

  export function chooseAgent(id: string) {
    if (id === agent && id) return;
    agent = id;
    model = null;
    modelQuery = effort = customEffort = selectedInstallation = inputPath = inputDiagram = "";
    launchError = "";
  }
  type ForgeProfile = {
    installation: string; profile: string; version: string; lock: string; harness: string; default: boolean;
    diagrams: { mode: "folder"; root: string } | { mode: "account"; project?: string };
  };
  let profiles = $state<ForgeProfile[]>([]);
  let selectedInstallation = $state("");
  let inputPath = $state("");
  let inputDiagram = $state("");
  let forgeMenu = $state(false);
  let text = $state("");
  let running = $state(false);
  let box: HTMLTextAreaElement | undefined = $state();
  /**
   * A refused agent resolution, with the fleet candidates the daemon attached.
   * It is NOT a banner: the refusal moves into the agent chip, which is the
   * control that fixes it, and the chip opens itself so the remedy is where the
   * user is already looking.
   */
  let refusal: { remedy: string | null; candidates: AgentCandidate[] } | null = $state(null);
  let agentMenuOpen = $state(false);
  /**
   * How much the session may decide on its own. `null` is not a fourth mode —
   * it declares nothing, and the daemon then composes nothing, which is what
   * every session did before modes existed (modos-de-autonomia design D3).
   */
  let autonomy: ListedMode | null = $state(untrack(() => participant?.mode ?? null));
  let autonomyMenuOpen = $state(false);
  /**
   * Until when the session about to start runs with no questions, once the
   * person said yes to its warning; `null` otherwise. It is of this launch and
   * of nothing else: it is never a default, never kept, and it is gone as soon
   * as the session is sent (modo-sin-preguntas D3).
   */
  let fullUntil: AutonomyUntil | null = $state(null);
  let askingFull = $state(false);
  /**
   * The provider's own model name, or `null` for "the agent's own
   * configuration decides" — which is what every session did before this
   * existed. The string is opaque to this surface too: it is searched and
   * offered, never validated (modelo-y-esfuerzo-por-sesion design D1).
   */
  let model: string | null = $state(untrack(() => participant?.model ?? null));
  let modelMenuOpen = $state(false);
  let modelQuery = $state("");

  /**
   * What Meltemi actually KNOWS about models, which is three things and no
   * fourth: what a profile declared, what has been seen running in this
   * project, and nothing else. No prices and no credits — Meltemi has neither
   * (you bring your own subscription), and a price table here would age in
   * silence, which is the worst kind of data: the kind that looks like
   * authority (design D6).
   */
  const knownModels = $derived.by(() => {
    const seen = new Map<string, string>();
    for (const entry of agents) {
      if (entry.id !== effectiveAgent?.id) continue;
      if (entry.model) seen.set(entry.model, "model.declared");
    }
    for (const session of $allSessions) {
      if (session.projectRoot !== root || session.agentId !== harness ||
          (session.profile ?? "") !== (effectiveAgent?.source === "profile" ? effectiveAgent.id : "")) continue;
      if (session.model && !seen.has(session.model)) {
        seen.set(session.model, "model.known");
      }
    }
    return [...seen].map(([name, origin]) => ({ name, origin }));
  });

  const offeredModels = $derived(
    knownModels.filter(({ name }) =>
      name.toLowerCase().includes(modelQuery.trim().toLowerCase()),
    ),
  );

  /**
   * The project this launch targets. It follows the active one until the user
   * names another in the chip, and naming another does NOT move the surface's
   * scope: choosing where to work is not the same as going there.
   */
  let picked: string | null = $state(untrack(() => initialProject));
  const root = $derived(picked ?? $activeProject ?? "");

  /** Agents that can actually be launched: detected, or a declared profile. */
  const launchable = $derived(
    agents.filter((entry) => entry.detected || entry.source === "profile"),
  );

  const chosen = $derived(launchable.find((entry) => entry.id === agent));
  const leadAgents = $derived(launchable.filter((entry) => (entry.underlyingAgent ?? entry.id) === "claude-code"));
  function toggleLead() {
    lead = !lead;
    refusal = null;
    if (lead && !leadAgents.some((entry) => entry.id === agent)) {
      chooseAgent(leadAgents[0]?.id ?? "");
    }
  }
  $effect(() => {
    if (coordinating && !leadAgents.some((entry) => entry.id === agent)) {
      chooseAgent(leadAgents[0]?.id ?? "");
    }
  });
  const effectiveAgent = $derived(chosen ?? agents.find((entry) => entry.configured));
  const harness = $derived(effectiveAgent?.underlyingAgent ?? effectiveAgent?.id);
  const levels = $derived(harness === "codex-cli" ? ["low", "medium", "high", "xhigh"] :
    harness === "claude-code" ? ["low", "medium", "high", "xhigh", "max"] : []);
  const compatible = $derived(profiles.filter((row) => row.harness === harness));
  const selected = $derived(selectedInstallation
    ? compatible.find(row => row.installation === selectedInstallation)
    : compatible.find(row => row.default));
  function destination(profile: ForgeProfile): string {
    return $t(profile.diagrams.mode === "folder" ? "forge.destination.folder" : "forge.destination.account");
  }
  $effect(() => {
    const projectRoot = root;
    let current = true;
    profiles = [];
    selectedInstallation = untrack(() => participant?.installation ?? "");
    inputPath = "";
    inputDiagram = "";
    agents = [];
    loading = !!projectRoot;
    if (projectRoot) {
      const catalog = request<{agents: FleetAgent[]}>("fleet/list", { projectRoot })
        .then(result => { if (current) agents = result.agents; }).catch(() => {});
      const bindings = request<ForgeProfile[]>("forge/profiles", { projectRoot }).then((rows) => {
        if (current) profiles = rows;
      }).catch(() => {});
      void Promise.all([catalog, bindings]).then(() => { if (current) loading = false; });
    }
    return () => { current = false; };
  });

  /**
   * Nothing launchable at all. The face of the chip says so BEFORE the send is
   * refused, the same treatment the project chip already gives to a missing
   * folder — promising a default that cannot resolve is the asymmetry this
   * change removes (design D1).
   */
  const noFleet = $derived(agents.length > 0 && launchable.length === 0);

  /**
   * Said once, on the first arrival that has something to launch, and then
   * never again — a greeting, not a badge. The flag is persisted, so it does
   * not come back with the next window (design D3).
   */
  let greeting = $state(false);
  $effect(() => {
    if (launchable.length === 0) return;
    if (get(uiState).fleetGreeted) return;
    greeting = true;
    markFleetGreeted();
  });

  const agentLabel = $derived(
    refusal
      ? $t("home.agent.unresolved")
      : chosen
        ? (chosen.displayName ?? chosen.id)
        : effectiveAgent ? effectiveAgent.displayName : noFleet
          ? $t("home.agent.none")
          : greeting
            ? $t("home.agent.detected", { n: launchable.length })
            : $t("home.agent.default"),
  );

  /** One row of the agent menu, whichever list it came from. */
  interface AgentOption {
    id: string;
    name: string;
    profile: string | null;
    avatar: string;
    detected: boolean;
    installState: string;
    remedy: string | null;
  }

  /** What the agent menu offers: the refusal's candidates once there is one. */
  const offered = $derived.by<AgentOption[]>(() => {
    const refused = refusal;
    if (refused && !coordinating) {
      return refused.candidates.map((candidate) => ({
        id: candidate.id,
        name: candidate.id,
        profile: null,
        avatar: candidate.id,
        detected: candidate.detected,
        installState: candidate.installState,
        remedy: candidate.remedy ?? null,
      }));
    }
    return (coordinating ? leadAgents : launchable).map((entry) => ({
      id: entry.id,
      name: entry.underlyingAgent ?? entry.displayName,
      profile: entry.source === "profile" ? entry.displayName : null,
      avatar: entry.underlyingAgent ?? entry.id,
      detected: true,
      installState: entry.installState ?? "ready",
      remedy: null,
    }));
  });

  let activeLeadIds = $state<string[]>([]);
  $effect(() => {
    if ($conn.state !== "connected" || participant || !focused) return;
    // Session state affirmations keep the global launcher current even when a
    // coordinator starts or stops from a different client.
    void $allSessions;
    let current = true;
    void request<{ sessions: { sessionId: string }[] }>("lead/list", {})
      .then(({ sessions }) => { if (current) activeLeadIds = sessions.map(({ sessionId }) => sessionId); })
      .catch(() => { if (current) activeLeadIds = []; });
    return () => { current = false; };
  });
  const activeLeads = $derived($allSessions.filter((session) => activeLeadIds.includes(session.sessionId)));

  /** The most recent sessions of this project: a conversation to walk back into. */
  let recentScope = $state("");
  $effect(() => {
    let cancelled = false;
    recentScope = "";
    if ($conn.state !== "connecting" && root) void scopeKey($conn.endpoint, root).then(key => {
      if (!cancelled) recentScope = key;
    });
    return () => { cancelled = true; };
  });
  const recent = $derived.by(() => {
    const seen = new Set<string>();
    return scopedTo(root, $allSessions).filter(s => {
      const key = s.projectRoot === root ? membersOf($uiState.workGroups, recentScope, s.sessionId)[0] : s.sessionId;
      if (seen.has(key)) return false;
      seen.add(key);
      return !!root;
    }).slice(0, 4);
  });

  const ready = $derived(text.trim() !== "" && root !== "" && !running && !loading && (!agent || !!chosen) && (!selectedInstallation || !!selected) && (!coordinating || harness === "claude-code"));

  onMount(() => {
    void refreshProjects().catch(() => {});
    void refreshSessions().catch(() => {});
  });

  // The composer is what the user arrived for: it holds the caret — but only
  // while it is the tab in front. The panel stays mounted behind another tab,
  // and a hidden field taking the focus would type into what nobody can see.
  $effect(() => {
    if (focused) box?.focus();
  });

  // What the tab needs to know to ask before discarding: whether there is an
  // unsent instruction here. Trimmed, because whitespace is not work.
  $effect(() => {
    onDraftChange?.(text.trim() !== "");
  });

  /** Grows with the instruction instead of scrolling a three-line slot. */
  function grow(): void {
    if (!box) return;
    box.style.height = "auto";
    box.style.height = `${Math.min(box.scrollHeight, participant ? 140 : 320)}px`;
  }

  /**
   * "Open folder…" from the chip: the client's dialog, then `project/register`
   * BEFORE anything is launched — a folder becomes a project by the contract's
   * own method, not as a side effect of running something in it. Choosing it
   * here aims the composer without moving the surface's scope.
   */
  async function openFolder() {
    try {
      const root = await pickAndRegisterProject();
      if (!root) return; // dismissed: nothing chosen, nothing said
      chooseAgent("");
      picked = root;
      box?.focus();
    } catch (raw) {
      const e = raw as { message?: string; detail?: string | null; remedy?: string | null };
      const detail = e?.detail ?? e?.message ?? String(raw);
      pushNotice(
        e?.remedy ? `${detail} — ${e.remedy}` : `${$t("common.error")}: ${detail}`,
        "danger",
      );
    }
  }

  function paramsFor(mode: Mode): Record<string, unknown> {
    const instruction = text.trim();
    const params: Record<string, unknown> =
      mode === "free"
        ? // The surface is staying: it declares so, which is what makes the
          // daemon answer as soon as the session exists AND keep the session
          // alive between turns for the next instruction. The two are one
          // question — is anyone still here to talk to — and this is the answer
          // (sesion-que-espera design D2).
          { projectRoot: root, instruction, detach: true }
        : mode === "propose"
          ? { projectRoot: root, idea: instruction }
          : { projectRoot: root, topic: instruction };
    // Absent means "the project's configured agent", which is not the same as
    // an empty name: the contract's optional parameter stays absent.
    if (agent) params.agent = agent;
    // Same discipline: declaring no mode is not declaring a mode. Only the free
    // session takes one — the authoring verbs carry their own rule posture.
    if (autonomy && mode === "free") params.mode = autonomy;
    // The warning was shown and answered in this composer: the declaration
    // travels with the one launch it was made for.
    if (fullUntil && mode === "free") {
      params.mode = "full";
      params.until = fullUntil;
      params.acknowledged = true;
    }
    // Opaque, and only where a session takes one.
    if (model && mode === "free") params.model = model;
    if (effort && mode === "free") params.effort = effort;
    if (selected && mode === "free") {
      params.forgeInstallation = selected.installation;
      if (inputPath.trim() && inputDiagram.trim()) params.forgeDrawing = { path: inputPath.trim(), diagram: inputDiagram.trim() };
    }
    return params;
  }

  async function send(): Promise<void> {
    if (!ready) return;
    if (mode === "free" && selected && !!inputPath.trim() !== !!inputDiagram.trim()) {
      launchError = $t("forge.incomplete"); return;
    }
    if (!root) {
      // What keeps the instruction from being sent is said beside it, not in
      // a corner (avisos-que-se-van D5).
      launchError = $t("session.new.noProject");
      return;
    }
    launchError = "";
    running = true;
    const dispatched = mode;
    // A free session now answers as soon as it exists, because this surface
    // declared it is staying. The other two verbs still block until their turn
    // ends, so waiting for the result to navigate would leave the user staring
    // at the composer for a whole turn. Either way the daemon publishes
    // `session_started` to the connection that launched — no subscription asked
    // for — and it carries the identifier before the agent's first token
    // (lanzador-conversacional design D3). That is what we walk in on.
    let entered = false;
    const stop = onSessionEvent((message) => {
      if (dispatched === "free" || message.event.type !== "session_started") return;
      stop();
      entered = true;
      text = "";
      running = false;
      void refreshSessions().catch(() => {});
      onOpenSession(message.sessionId);
    });
    try {
      const method = coordinating ? "lead/start" : METHOD[dispatched];
      const result = await request<{ sessionId?: string }>(method, paramsFor(dispatched));
      // The declaration was made for that launch, and it is spent with it,
      // however the daemon answered: the next one starts as every session does.
      fullUntil = null;
      if (dispatched === "free" && result.sessionId) {
        text = "";
        void refreshSessions().catch(() => {});
        onOpenSession(result.sessionId);
        return;
      }
      if (!entered) {
        // No arrival event reached us: say what happened rather than pretend a
        // conversation was opened.
        pushNotice($t("session.new.launched"), "info");
        text = "";
      }
    } catch (raw) {
      const e = raw as Partial<DaemonError>;
      if (e?.candidates) {
        // The daemon refused to resolve an agent and said which ones it can
        // see. That is a choice, not a lament: it goes into the chip.
        refusal = { remedy: e.remedy ?? null, candidates: e.candidates };
        agentMenuOpen = true;
      } else {
        launchError = e?.detail ?? e?.message ?? String(raw);
      }
    } finally {
      stop();
      running = false;
      void refreshSessions().catch(() => {});
    }
  }

  /**
   * Every sending key starts the session here (pulido-de-la-sesion D6). There is
   * no turn in flight to queue behind, so the three mean the same act — and a key
   * that did nothing in the one place a new session is written would be the
   * surface teaching it and then ignoring it.
   */
  function onBoxKeydown(event: KeyboardEvent): void {
    event.stopPropagation();
    if (!sendAct(event)) return;
    event.preventDefault();
    void send();
  }
</script>

<div class="home" class:embedded={!!participant}>
  <div class="stage">
    <h2>{participant ? $t(participant.variant ? "work.variant" : "work.add") : $t("home.title")}</h2>
    {#if participant}<p class="promise">{$t(participant.variant ? "work.variantHint" : "work.description")}</p>{/if}

    <div class="composer" class:busy={running}>
      <!-- The wind along the edge while the sails work. Decorative to a screen
           reader: the state it signals is already spoken by the send button's
           label and by the row below (compositor-que-trabaja design D1). -->
      {#if running}<span class="wind" aria-hidden="true"></span>{/if}
      <textarea
        bind:this={box}
        bind:value={text}
        oninput={grow}
        onkeydown={onBoxKeydown}
        rows="3"
        spellcheck="false"
        aria-label={$t(("home.placeholder." + mode) as never)}
        placeholder={$t(("home.placeholder." + mode) as never) + "\n" + $t("composer.newline")}
      ></textarea>

      <div class="chips">
        {#if participant}
          <strong class="folder" title={root}>{projectName(root)}</strong>
        {:else}
        <Chip compact label={$t("nav.project")} value={root ? projectName(root) : $t("nav.noProject")} title={root} tone={root ? "plain" : "warn"}>
          {#snippet menu(close)}
            <button
              class="item"
              onclick={() => {
                close();
                void openFolder();
              }}
            >
              <Icon name="plus" size={14} />
              <span class="itemName">{$t("projects.open")}</span>
              <span class="itemMeta">{$t("projects.open.hint")}</span>
            </button>
            {#if $projects.length === 0}
              <p class="none">{$t("projects.empty")}</p>
            {/if}
            {#each $projects as project (project.projectKey)}
              <button
                class="item"
                aria-current={project.root === root ? "true" : undefined}
                onclick={() => {
                  chooseAgent("");
                  picked = project.root;
                  close();
                }}
              >
                <span class="itemName">{projectName(project.root)}</span>
                {#if !project.exists}
                  <span class="pill danger">{$t("projects.absent")}</span>
                {/if}
                <span class="itemMeta mono">{project.root}</span>
              </button>
            {/each}
          {/snippet}
        </Chip>

        {/if}

        <Chip compact
          bind:open={agentMenuOpen}
          label={$t("session.new.agent")}
          value={agentLabel}
          title={chosen?.id ?? ""}
          tone={refusal || noFleet ? "warn" : "plain"}
        >
          {#snippet lead()}
            {#if chosen && !refusal}
              <Avatar
                id={chosen.underlyingAgent ?? chosen.id}
                name={chosen.underlyingAgent ?? chosen.displayName}
                size={16}
              />
            {/if}
          {/snippet}
          {#snippet menu(close)}
            {#if refusal}
              <p class="refused">{$t("home.agent.refused")}</p>
              {#if refusal.remedy}
                <p class="none">{refusal.remedy}</p>
              {/if}
            {:else if !noFleet}
              {#if !coordinating}
              <button
                class="item"
                aria-current={agent === "" ? "true" : undefined}
                onclick={() => {
                  chooseAgent("");
                  close();
                }}
              >
                <span class="itemName">{$t("home.agent.default")}</span>
                <span class="itemMeta">{$t("home.agent.default.hint")}</span>
              </button>
              {/if}
            {/if}
            {#if offered.length === 0}
              <p class="none">{$t("session.new.noAgents")}</p>
              <p class="none">{$t("fleet.remedy.hint")}</p>
              <!-- The hint named the fleet view; now it opens it. A paragraph
                   that names a place without going there leaves the gesture to
                   the reader (design D2). -->
              {#if onOpenFleet}
                <button
                  class="item"
                  onclick={() => {
                    close();
                    onOpenFleet?.();
                  }}
                >
                  <span class="itemName">{$t("home.agent.seeFleet")}</span>
                </button>
              {/if}
            {/if}
            {#each offered as entry (entry.id)}
              <button
                class="item"
                disabled={!entry.detected}
                aria-current={agent === entry.id ? "true" : undefined}
                onclick={() => {
                  chooseAgent(entry.id);
                  refusal = null;
                  close();
                }}
              >
                <Avatar id={entry.avatar} name={entry.name} size={18} />
                <span class="itemName">{entry.name}</span>
                {#if entry.profile}
                  <span class="pill" title={$t("sessions.subscription")}>{entry.profile}</span>
                {/if}
                {#if !entry.detected}
                  <span class="pill warn">
                    {$t(("fleet.state." + entry.installState) as never)}
                  </span>
                {/if}
                {#if entry.remedy && !entry.detected}
                  <span class="itemMeta">{entry.remedy}</span>
                {/if}
              </button>
            {/each}
          {/snippet}
        </Chip>

        {#if !participant && mode === "free"}
          <button class="ghost adjust" aria-pressed={coordinating}
            title={$t(leadAgents.length ? "lead.hint" : "lead.noClaude")}
            disabled={!leadAgents.length && !coordinating} onclick={toggleLead}>
            {#if coordinating}<Icon name="check" size={14}/>{/if}{$t("lead.title")}
          </button>
        {/if}

        {#if coordinating && root}
          {#key root}<WorktreeSetup projectRoot={root} />{/key}
        {/if}

        {#if mode === "free" && compatible.length}
          <Chip compact label={$t("forge.profile")} title={selected ? destination(selected) : undefined} value={selected?.profile ?? $t("forge.choose")} bind:open={forgeMenu}>
            {#snippet menu(close)}
              {#each compatible as row (row.installation)}
                <button class="item" aria-current={selected?.installation === row.installation ? "true" : undefined}
                  onclick={() => {
                    if (selected?.installation !== row.installation) inputPath = inputDiagram = "";
                    selectedInstallation = row.installation;
                    close();
                  }}>
                  <span class="itemName">{row.profile} · {row.version}</span>
                  <span class="itemMeta">{destination(row)}{row.diagrams.mode === "account" && row.diagrams.project ? " · " + row.diagrams.project : ""}</span>
                </button>
              {/each}
              <label class="forgeField">
                {$t("forge.inputPath")}
                <input bind:value={inputPath} />
              </label>
              <label class="forgeField">
                {$t("forge.diagramName")}
                <input bind:value={inputDiagram} />
              </label>
            {/snippet}
          </Chip>
        {/if}
        <button class="ghost adjust" aria-expanded={expanded} onclick={() => expanded = !expanded}>
          <Icon name="adjust" size={16}/>{$t("desk.options")}
          {#if mode !== "free"} · {$t(("session.mode." + mode) as MessageKey)}
          {:else if !expanded && (model || effort)}
            <span class="changed" title={[model,effort].filter(Boolean).join(" · ")}>{[model,effort].filter(Boolean).join(" · ")}</span>
          {/if}
        </button>
        <button class="primary send" disabled={!ready} aria-busy={running} aria-label={$t("home.send")}
          title={$t("home.send") + " · " + $t("home.sendHint")} onclick={() => void send()}>
          <Icon name={running ? "refresh" : "send"} size={19}/>
        </button>
      </div>
      {#if mode === "free" && fullUntil}
        <p class="scopeHint unasked"><Icon name="warning" size={14} />{$t("mode.label")} · {reachWords(fullUntil, $t)}</p>
      {:else if mode === "free" && autonomy}
        <p class="scopeHint">{$t("mode.label")} · {$t(("mode." + autonomy) as MessageKey)} — {$t(("mode." + autonomy + ".hint") as MessageKey)}</p>
      {/if}
      {#if expanded}
      <div class="chips advanced">
        {#if mode === "free"}
        <!-- How much this session decides on its own, chosen before it starts.
             Absent is offered first and by name, because "your rules decide" is
             a real answer and not the lack of one. -->
          <Chip
            bind:open={autonomyMenuOpen}
            label={$t("mode.label")}
            value={fullUntil
              ? reachWords(fullUntil, $t)
              : autonomy ? $t(`mode.${autonomy}` as MessageKey) : $t("mode.none")}
            title={fullUntil
              ? $t("mode.full.hint")
              : autonomy
                ? $t(`mode.${autonomy}.hint` as MessageKey)
                : $t("mode.none.hint")}
            tone={fullUntil ? "danger" : "plain"}
          >
            {#snippet menu(close)}
              {#each [AUTONOMY_MODES[0], null, ...AUTONOMY_MODES.slice(1)] as option (option ?? "none")}
                <button
                  class="item"
                  aria-current={!fullUntil && autonomy === option ? "true" : undefined}
                  onclick={() => {
                    autonomy = option;
                    fullUntil = null;
                    close();
                  }}
                >
                  <span class="itemName">{option ? $t(`mode.${option}` as MessageKey) : $t("mode.none")}</span>
                  <span class="itemMeta">{option ? $t(`mode.${option}.hint` as MessageKey) : $t("mode.none.hint")}</span>
                </button>
              {/each}
              <!-- Apart from the others, and it changes nothing by being
                   chosen: it opens its warning. -->
              <button
                class="item apart"
                aria-current={fullUntil ? "true" : undefined}
                aria-haspopup="dialog"
                onclick={() => {
                  close();
                  askingFull = true;
                }}
              >
                <span class="itemName unasked">{$t("mode.full.item")}</span>
                <span class="itemMeta">{$t("mode.full.hint")}</span>
              </button>
            {/snippet}
          </Chip>
          {#if askingFull}
            <FullModeDialog
              denies={null}
              restoredAt="pending"
              onConfirm={(reach) => {
                fullUntil = reach;
                askingFull = false;
              }}
              onCancel={() => (askingFull = false)}
            />
          {/if}

        <!-- The provider's own model name. Searched and offered, never
             validated: what accepts or rejects it is the agent. Free text is
             admitted for the same reason. -->
        <Chip
          bind:open={modelMenuOpen}
          label={$t("model.label")}
          value={model ?? effectiveAgent?.model ?? $t("model.default")}
          title={model ?? $t("model.default.hint")}
          tone="plain"
        >
          {#snippet menu(close)}
            <input
              class="modelSearch"
              bind:value={modelQuery}
              onkeydown={(e) => {
                if (e.key === "Enter" && modelQuery.trim()) {
                  e.preventDefault(); e.stopPropagation(); model = modelQuery.trim(); close();
                }
              }}
              placeholder={$t("model.search")}
              aria-label={$t("model.search")}
            />
            <button
              class="item"
              aria-current={model === null ? "true" : undefined}
              onclick={() => {
                model = null;
                close();
              }}
            >
              <span class="itemName">{$t("model.default")}</span>
              <span class="itemMeta">{$t("model.default.hint")}</span>
            </button>
            {#each offeredModels as option (option.name)}
              <button
                class="item"
                aria-current={model === option.name ? "true" : undefined}
                onclick={() => {
                  model = option.name;
                  close();
                }}
              >
                <span class="itemName">{option.name}</span>
                <span class="itemMeta">{$t(option.origin as MessageKey)}</span>
              </button>
            {/each}
            {#if modelQuery.trim() && !knownModels.some((m) => m.name === modelQuery.trim())}
              <button
                class="item"
                onclick={() => {
                  model = modelQuery.trim();
                  close();
                }}
              >
                <span class="itemName">{$t("model.free", { name: modelQuery.trim() })}</span>
              </button>
            {/if}
            <p class="none">{$t("model.noPrices")}</p>
          {/snippet}
        </Chip>

        <Chip label={$t("effort.label")} value={effort || effectiveAgent?.effort || $t("model.default")}>
          {#snippet menu(close)}
            <button class="item" aria-current={!effort ? "true" : undefined} onclick={() => { effort = ""; close(); }}>
              <span class="itemName">{$t("model.default")}</span>
            </button>
            {#each levels as level}
              <button class="item" aria-current={effort === level ? "true" : undefined} onclick={() => { effort = level; close(); }}>
                <span class="itemName">{level}</span>
              </button>
            {/each}
            <input class="modelSearch" aria-label={$t("effort.label")} bind:value={customEffort}
              onkeydown={(e) => {
                if (e.key === "Enter" && customEffort.trim()) {
                  e.preventDefault(); e.stopPropagation(); effort = customEffort.trim(); close();
                }
              }} placeholder={$t("effort.label")} />
            {#if customEffort.trim()}
              <button class="item" onclick={() => { effort = customEffort.trim(); close(); }}>
                {$t("model.free", { name: customEffort.trim() })}
              </button>
            {/if}
          {/snippet}
        </Chip>
        {/if}

        {#if !participant}
        <Chip label={$t("session.new.mode")} value={$t(("session.mode." + mode) as never)}>
          {#snippet menu(close)}
            {#each MODES as option (option)}
              <button
                class="item"
                aria-current={mode === option ? "true" : undefined}
                onclick={() => {
                  mode = option;
                  close();
                }}
              >
                <span class="itemName">{$t(("session.mode." + option) as never)}</span>
                <span class="itemMeta">{$t(("home.mode." + option + ".hint") as never)}</span>
                <code class="itemMethod">{METHOD[option]}</code>
              </button>
            {/each}
          {/snippet}
        </Chip>

        {/if}
      </div>
      {/if}
    </div>

    {#if !root}
      {#if launchError}<p class="warnLine" role="alert">{launchError}</p>{/if}
      <button class="primary openFolder" onclick={() => void openFolder()}>{$t("projects.open")}</button>
    {:else if !loading && ((agent && !chosen) || (selectedInstallation && !selected))}
      <p class="warnLine" role="alert">{$t("work.unavailable")}</p>
    {:else if launchError}
      <p class="warnLine" role="alert">{launchError}</p>
    {/if}

    {#if activeLeads.length && !participant}
      <div class="recent" aria-label={$t("lead.active")}>
        <span class="recentLabel">{$t("lead.active")}</span>
        {#each activeLeads as session (session.sessionId)}
          <button class="recentItem ghost" onclick={() => onOpenSession(session.sessionId)}>
            <span class="recentName">{session.title ?? $t("lead.title")}</span>
            <span>{projectName(session.projectRoot)}</span>
          </button>
        {/each}
      </div>
    {/if}

    {#if !participant && recent.length > 0}
      <div class="recent">
        <span class="recentLabel">{$t("prefs.recent")}</span>
        {#each recent as session (session.sessionId)}
          <button
            class="ghost recentItem"
            title={`${agentLabelOf(session)} · ${session.sessionId} · ${session.projectRoot}`}
            onclick={() => onOpenSession(session.sessionId)}
          >
            <Avatar id={agentLabelOf(session)} size={16} />
            <span class="recentName">
              {session.title || [agentLabelOf(session),dayTime(session.startedAt, $locale)].join(" · ")}
            </span>
            <StatusBadge state={shownState(session)} />
          </button>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .home {
    height: 100%;
    overflow-y: auto;
    display: grid;
    justify-items: center;
    align-content: safe center;
    grid-template-columns: minmax(0, 1fr);
    padding: var(--sp-8) var(--sp-4);
  }
  .embedded { height: auto; padding: var(--sp-3); overflow: visible; }
  .folder { max-width: 24ch; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .advanced { border-top: 1px solid var(--hair); padding-top: 8px; }
  .adjust { font-size: var(--fs-dense); color: var(--text-muted); gap: 6px; padding: 3px 8px; }
  .adjust[aria-expanded=true] { color: var(--accent); background: var(--surface-2); }
  .changed { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 13ch; }
  .openFolder { justify-self: start; }
  .stage {
    width: min(760px, 100%);
    min-width: 0;
    display: grid;
    gap: var(--sp-2);
  }
  h2 {
    margin: 0;
    font-size: var(--fs-view);
    font-weight: 600;
    letter-spacing: -.025em;
  }
  .home:not(.embedded) h2 { font-size: clamp(1.45rem, 2vw, 1.85rem); margin-bottom: 12px; }
  .home:not(.embedded) .composer { padding: 14px; border-radius: 16px; }
  .home:not(.embedded) textarea { font-size: 1rem; }
  .promise {
    margin: 0 0 var(--sp-2);
    color: var(--text-muted);
    font-size: var(--fs-dense);
  }
  /* The composer is one surface: the field and its context read as a single
     object, so the chips sit inside the frame rather than beside it. */
  .composer {
    display: grid;
    gap: var(--sp-2);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-panel);
    padding: var(--sp-2);
    box-shadow: var(--shadow-overlay);
    /* So the working light can sit behind the frame. */
    position: relative;
  }
  .composer:focus-within {
    border-color: var(--accent);
  }
  /* The ambient working indicator (design-system.md, "Ambient working
     indicator"). A clipped layer behind the opaque composer: only the couple
     of pixels that overflow its frame are seen, which is the edge light. */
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
    /* Oversized and square so a rotation never uncovers a corner; the sweep
       itself is a conic gradient turned by transform — no @property, no
       mask-composite, no scroll-driven animation. */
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
  /* Removed, not frozen: the global kill-switch shortens durations and does not
     clear a painted background, so leaving it to that would strand a stopped
     glow on the edge. The accent frame carries the state instead (design D3). */
  @media (prefers-reduced-motion: reduce) {
    .wind {
      display: none;
    }
    .composer.busy {
      border-color: var(--accent);
    }
  }
  .composer textarea {
    border: 0;
    background: transparent;
    resize: none;
    padding: var(--sp-2);
    font-family: var(--font-ui);
    font-size: var(--fs-body);
    line-height: 1.5;
    min-height: 72px;
  }
  .composer textarea:focus-visible {
    outline: none;
  }
  .chips {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    flex-wrap: wrap;
  }
  .modelSearch { width: 100%; margin-bottom: var(--sp-1); }
  .scopeHint { margin: var(--sp-1) var(--sp-2); color: var(--warn); font-size: var(--fs-caption); }
  /* About to start with no questions: said in the mode's tone, with its symbol. */
  .scopeHint.unasked { display: flex; align-items: center; gap: var(--sp-1); color: var(--danger); }
  .item.apart { border-top: 1px solid var(--hair); border-radius: 0; margin-top: var(--sp-1); }
  .itemName.unasked { color: var(--danger); }
  .send { margin-left: auto; flex: none; }
  .warnLine {
    margin: 0;
    color: var(--warn);
    font-size: var(--fs-dense);
  }
  /* Menu items (rendered into Chip's popover through its snippet). */
  .item {
    display: flex;
    align-items: center;
    /* Deliberately tighter than the skin's --sp-2 (design D1). */
    gap: 6px;
    width: 100%;
    text-align: left;
    background: transparent;
    border-color: transparent;
    border-radius: var(--radius-control);
    padding: var(--sp-1) var(--sp-2);
    font-size: var(--fs-dense);
  }
  .item:hover {
    background: var(--surface-2);
    border-color: transparent;
  }
  .item[aria-current="true"] {
    background: var(--surface-2);
  }
  .item[aria-current="true"]::before {
    content: "▸";
    color: var(--accent);
  }
  .itemName {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .itemMeta {
    margin-left: auto;
    color: var(--text-faint);
    font-size: var(--fs-caption);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 22ch;
  }
  .itemMethod {
    flex: none;
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
    color: var(--text-faint);
  }
  .none {
    margin: 0;
    padding: var(--sp-2);
    color: var(--text-faint);
    font-size: var(--fs-caption);
  }
  .refused {
    margin: 0;
    padding: var(--sp-2) var(--sp-2) 0;
    color: var(--warn);
    font-size: var(--fs-caption);
  }
  .forgeField {
    display: grid;
    gap: var(--sp-1);
    padding: var(--sp-1);
    font-size: var(--fs-caption);
  }
  .forgeField input {
    min-width: 0;
  }
  .recent {
    display: grid;
    grid-template-columns: minmax(0,1fr);
    margin-top: 18px;
  }
  .recentLabel {
    color: var(--text-muted);
    font-size: var(--fs-dense);
    font-weight: 600;
    margin-bottom: 8px;
  }
  .recentItem {
    gap: 10px;
    text-align: left;
    padding: var(--nav-y) 8px;
    font-size: var(--fs-body);
    border-top-color: var(--hair);
    border-radius: 0;
    min-width: 0;
  }
  .recentName {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
