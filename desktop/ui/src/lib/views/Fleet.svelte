<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { tick } from "svelte";
  import { t } from "../i18n";
  import { request } from "../daemon";
  let { onStart }: { onStart: (id: string) => void } = $props();
  import {
    activeProject,
    fleet,
    pushNotice,
    refreshFleet,
    type FleetAgent,
  } from "../stores";
  import {
    buildFleetTree,
    fleetRows,
    foldKey,
    isReady,
    levelState,
    type ConfigNode,
    type FleetRow,
  } from "../fleet-tree";
  import { focusAfter, moveFor, visibleRows, type GridMove } from "../treegrid";
  import { setFleetFold, uiState } from "../ui-state";
  import Avatar from "../components/Avatar.svelte";
  import Drawer from "../components/Drawer.svelte";
  import EmptyState from "../components/EmptyState.svelte";
  import Skeleton from "../components/Skeleton.svelte";
  import Icon from "../components/Icon.svelte";

  /** The row whose detail is open, by key. */
  let selectedKey: string | null = $state(null);
  let refreshing = $state(false);

  /** The fleet as a tree: agents, and under each its configurations (D1). */
  const tree = $derived(buildFleetTree($fleet));
  /** Every row, each with whether it is open: what the person folded, or how it is born. */
  const rows = $derived(fleetRows(tree, $uiState.fleetFolds));
  /** The rows in sight: those whose every ancestor is open. */
  const shown = $derived(visibleRows(rows));
  /** The row the keyboard is on, as the person left it. */
  let focusKey: string | null = $state(null);
  /**
   * The one row that is a tab stop. It follows the focus, and when that row is
   * folded away or gone it is the nearest one still in sight: a tree with no
   * tab stop cannot be entered.
   */
  const activeKey = $derived(focusAfter(rows, focusKey));
  let grid: HTMLElement | undefined = $state();

  const selectedRow = $derived(rows.find((row) => row.key === selectedKey) ?? null);
  /**
   * The catalog row the detail panel describes: the agent's, a profile's, or —
   * for the default configuration, which is the agent under another light —
   * the agent's again.
   */
  const selected: FleetAgent | null = $derived.by(() => {
    const node = selectedRow?.node;
    if (node?.kind === "agent") return node.agent;
    if (node?.kind === "config") return node.profile ?? node.owner;
    return null;
  });
  const selectedId = $derived(selected?.id ?? null);

  /** Moves the keyboard to a row, which makes it the tree's tab stop. */
  async function focusRow(key: string) {
    focusKey = key;
    await tick();
    grid?.querySelector<HTMLElement>(`[data-key="${CSS.escape(key)}"]`)?.focus();
  }

  /** Folds or unfolds a node, and remembers it as the person's choice. */
  function setExpanded(row: FleetRow, expanded: boolean) {
    const node = row.node;
    if (node.kind !== "agent" && node.kind !== "group") return;
    setFleetFold(foldKey(tree, node), expanded);
  }

  /** Opens the detail of a row; a group has none, so it folds or unfolds. */
  function openRow(row: FleetRow) {
    if (row.node.kind === "group") {
      setExpanded(row, !row.expanded);
      return;
    }
    selectedKey = row.key;
  }

  function apply(move: GridMove) {
    const row = rows.find((candidate) => candidate.key === move.key);
    if (!row) return;
    if (move.type === "focus") void focusRow(row.key);
    else if (move.type === "expand") setExpanded(row, true);
    else if (move.type === "collapse") setExpanded(row, false);
    else openRow(row);
  }

  /**
   * The keys of the tree (D1). Only with the focus on the row itself: on one of
   * its buttons, Enter is that button's and the arrows are nobody's. A key the
   * walk has no answer for is left to the browser, which is how Tab goes through
   * the row's buttons and then out of the tree.
   */
  function onRowKey(event: KeyboardEvent, row: FleetRow) {
    if (event.target !== event.currentTarget) return;
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    const move = moveFor(rows, row.key, event.key);
    if (!move) return;
    event.preventDefault();
    apply(move);
  }

  /**
   * A click opens the row's detail, or closes it when it is the open one. On
   * the mark that says whether the row is open, it folds or unfolds instead.
   */
  function onRowClick(event: MouseEvent, row: FleetRow) {
    focusKey = row.key;
    if (row.expandable && (event.target as Element | null)?.closest(".twisty")) {
      setExpanded(row, !row.expanded);
      return;
    }
    if (row.key === selectedKey) selectedKey = null;
    else openRow(row);
  }

  /** Closing the panel gives the keyboard back to the row it was opened from. */
  function closePanel() {
    const key = selectedKey;
    selectedKey = null;
    if (key) void focusRow(key);
  }

  /** The glyph and the tone of an agent's state: never the colour alone. */
  function stateMark(agent: FleetAgent): { glyph: string; tone: "ok" | "warn" | "faint" } {
    if (isReady(agent)) return { glyph: "●", tone: "ok" };
    const state = agent.installState ?? "not_detected";
    return state === "not_detected" || state === "cli_missing"
      ? { glyph: "○", tone: "faint" }
      : { glyph: "▲", tone: "warn" };
  }

  /** The state of a configuration: its access, or that somebody wrote it by hand. */
  function configState(node: ConfigNode): string {
    return node.isDefault || node.origin === null || node.origin === "managed"
      ? $t("fleet.config.account")
      : $t("fleet.config.handWritten");
  }

  /**
   * What a screen reader is told a configuration is: its name, whose it is, and
   * its state — in words, so the relation never rests on the indent (D1).
   */
  function configLabel(node: ConfigNode): string {
    const name = node.isDefault ? $t("fleet.config.default") : (node.name ?? node.id);
    const state = configState(node);
    return node.owner
      ? $t("fleet.config.a11y", { name, agent: node.ownerName, state })
      : $t("fleet.config.a11y.orphan", { name, state });
  }

  /** One front-matter entry of a harness piece, verbatim. */
  interface HarnessField {
    key: string;
    value: string | string[];
  }
  /** Where a piece came from. */
  interface HarnessOrigin {
    layer: "user" | "user_agent" | "project" | "project_agent";
    agent?: string;
    path: string;
  }
  /** One rule of the effective harness, as the daemon resolved it. */
  interface HarnessRule {
    name: string;
    origin: HarnessOrigin;
    frontMatter: HarnessField[];
    problems?: string[];
    shadowed?: HarnessOrigin[];
  }
  interface HarnessAnswer {
    rules: HarnessRule[];
    unknownAgents?: { id: string; path: string }[];
  }

  /**
   * The harness of the selected agent. Read-only: the pieces live in files and
   * their authoring belongs to whoever writes them, not to this panel.
   */
  let harness: HarnessAnswer | null = $state(null);
  let harnessError: string | null = $state(null);

  $effect(() => {
    const agent = selectedId;
    harness = null;
    harnessError = null;
    if (!agent) return;
    const params: Record<string, unknown> = { agent };
    // Without a project only the user's own scopes are read, which is exactly
    // what this panel should say when no project is open.
    const root = $activeProject;
    if (root) params.projectRoot = root;
    void request<HarnessAnswer>("harness/effective", params)
      .then((answer) => {
        if (selectedId === agent) harness = answer;
      })
      .catch((raw) => {
        const e = raw as { message?: string };
        if (selectedId === agent) harnessError = e?.message ?? String(raw);
      });
  });

  $effect(() => {
    void refreshFleet().catch(() => {});
  });

  async function refresh() {
    refreshing = true;
    try {
      await refreshFleet();
    } catch (raw) {
      const e = raw as { message?: string };
      pushNotice(`${$t("common.error")}: ${e?.message ?? String(raw)}`, "danger");
    } finally {
      refreshing = false;
    }
  }

  async function copyCommand(command: string) {
    try {
      await navigator.clipboard.writeText(command);
      pushNotice($t("fleet.commandCopied"), "info");
    } catch {
      pushNotice($t("banner.copyFailed"), "danger");
    }
  }

  /** The link being composed on the selected entry, and the gesture the last
      link answered with — kept until another entry is selected, because the
      login is the one thing the user still has to run. */
  let linkName = $state("");
  let contextVar = $state("");
  let linkField: HTMLInputElement | undefined = $state();

  async function addAccount(agent: string) {
    selectedKey = `agent:${agent}`;
    await tick();
    linkField?.focus();
  }
  let linking = $state(false);
  let gesture: { profile: string; powershell: string; posix: string } | null = $state(null);

  $effect(() => {
    // Selecting another entry drops the composed state.
    void selectedId;
    linkName = contextVar = "";
    gesture = null;
  });

  /** Links a subscription on the selected entry (vincular-suscripciones D5):
      the daemon writes the profile and answers with the login gesture it
      never runs — shown here, copyable, the user's to execute. */
  async function linkSubscription() {
    if (!selected || !linkName.trim() || (!selected.authContextVar && !contextVar.trim()) || linking) return;
    linking = true;
    try {
      const result = await request<{
        profile: string;
        gesture: { powershell: string; posix: string };
      }>("subscription/link", {
        agent: selected.id, name: linkName.trim(),
        ...(!selected.authContextVar ? { contextVar: contextVar.trim() } : {}),
      });
      gesture = {
        profile: result.profile,
        powershell: result.gesture.powershell,
        posix: result.gesture.posix,
      };
      linkName = "";
      pushNotice($t("fleet.link.done", { profile: result.profile }), "info");
      await refreshFleet();
    } catch (raw) {
      const e = raw as { message?: string; detail?: string | null; remedy?: string | null };
      const detail = e?.detail ? `: ${e.detail}` : "";
      const remedy = e?.remedy ? ` — ${e.remedy}` : "";
      pushNotice(`${e?.message ?? String(raw)}${detail}${remedy}`, "danger");
    } finally {
      linking = false;
    }
  }

  /** Unlinks the selected profile row. The context directory is deliberately
      left behind (credentials are the provider's, not ours to destroy), and
      the notice names it so the human can decide. */
  async function unlinkSubscription() {
    if (!selected) return;
    try {
      const result = await request<{ profile: string; contextDir: string }>(
        "subscription/unlink",
        { name: selected.id },
      );
      pushNotice($t("fleet.unlink.done", { dir: result.contextDir }), "info");
      selectedKey = null;
      await refreshFleet();
    } catch (raw) {
      const e = raw as { message?: string; detail?: string | null; remedy?: string | null };
      const detail = e?.detail ? `: ${e.detail}` : "";
      const remedy = e?.remedy ? ` — ${e.remedy}` : "";
      pushNotice(`${e?.message ?? String(raw)}${detail}${remedy}`, "danger");
    }
  }

</script>

{#snippet linkForm(manual: boolean)}
  <div class="linkBox">
    <span class="layersTitle">{$t(manual ? "fleet.addProfile" : "fleet.link.title")}</span>
    <form class="linkForm" onsubmit={(event) => {
      event.preventDefault();
      void linkSubscription();
    }}>
      <input
        type="text"
        bind:this={linkField}
        bind:value={linkName}
        placeholder={$t("fleet.link.placeholder")}
        aria-label={$t("fleet.link.placeholder")}
      />
      {#if manual}
        <input bind:value={contextVar} placeholder={$t("fleet.link.contextVar")}
          aria-label={$t("fleet.link.contextVar")} spellcheck="false" />
      {/if}
      <button disabled={linking || !linkName.trim() || (manual && !contextVar.trim())}>
        {$t("fleet.link.action")}
      </button>
    </form>
    {#if gesture}
      <p class="hint">{$t(manual ? "fleet.link.manualGesture" : "fleet.link.gestureHint", { profile: gesture.profile })}</p>
      <div class="command">
        <code>{gesture.powershell}</code>
        <button class="ghost" aria-label={$t("fleet.copyCommand")}
          onclick={() => void copyCommand(gesture!.powershell)}>
          <Icon name="copy" size={13} />
        </button>
      </div>
      <div class="command">
        <code>{gesture.posix}</code>
        <button class="ghost" aria-label={$t("fleet.copyCommand")}
          onclick={() => void copyCommand(gesture!.posix)}>
          <Icon name="copy" size={13} />
        </button>
      </div>
    {/if}
  </div>
{/snippet}


<div class="wrap">
  <div class="main">
    {#if $fleet.length === 0}
      <EmptyState glyph="fleet" title={$t("fleet.empty.title")} hint={$t("fleet.empty.hint")}>
        <button disabled={refreshing} onclick={() => void refresh()}>
          <Icon name="refresh" size={14} />
          <span class="steady">
            <span hidden={refreshing}>{$t("fleet.refresh")}</span>
            <span hidden={!refreshing}>{$t("common.loading")}</span>
          </span>
        </button>
      </EmptyState>
    {:else}
      <div class="fleetTools">
        <p class="summary">
          {tree.installed === 1
            ? $t("fleet.summary.agents.one")
            : $t("fleet.summary.agents", { n: tree.installed })}
          ·
          {tree.configurations === 1
            ? $t("fleet.configs.one")
            : $t("fleet.configs", { n: tree.configurations })}
        </p>
        <button class="ghost" disabled={refreshing} onclick={() => void refresh()}>
          <Icon name="refresh" size={15}/>
          <span class="steady">
            <span hidden={refreshing}>{$t("fleet.refresh")}</span>
            <span hidden={!refreshing}>{$t("common.loading")}</span>
          </span>
        </button>
      </div>
      <!-- A tree of rows with cells: `treegrid`, as the WAI-ARIA pattern itself
           builds it, on a table. One tab stop — the row the keyboard is on —
           and the arrows walk the rows in sight (design D1). -->
      <!-- svelte-ignore a11y_no_noninteractive_element_to_interactive_role -->
      <table class="dense tree" role="treegrid" aria-label={$t("fleet.title")} bind:this={grid}>
        <thead>
          <tr>
            <th scope="col">{$t("fleet.col.name")}</th>
            <th scope="col">{$t("fleet.col.state")}</th>
            <th scope="col">{$t("fleet.col.actions")}</th>
          </tr>
        </thead>
        <tbody>
          {#each shown as row (row.key)}
            {@const node = row.node}
            <tr
              data-key={row.key}
              class:under={row.level === 2}
              aria-level={row.level}
              aria-posinset={row.position}
              aria-setsize={row.setSize}
              aria-expanded={row.expandable ? row.expanded : undefined}
              aria-selected={row.key === selectedKey}
              aria-label={node.kind === "config" ? configLabel(node) : undefined}
              tabindex={row.key === activeKey ? 0 : -1}
              onfocusin={() => (focusKey = row.key)}
              onkeydown={(event) => onRowKey(event, row)}
              onclick={(event) => onRowClick(event, row)}
            >
              {#if node.kind === "agent"}
                {@const agent = node.agent}
                {@const mark = stateMark(agent)}
                <td role="gridcell">
                  <span class="who">
                    <!-- For the pointer only, and not a control: the keyboard
                         folds with the arrows, and the row itself says whether
                         it is open. The row's own click reads it. -->
                    <span class="twisty" class:fold={row.expandable} aria-hidden="true">
                      {#if row.expandable}
                        <Icon name={row.expanded ? "chevronDown" : "chevronRight"} size={14} />
                      {/if}
                    </span>
                    <Avatar id={agent.id} name={agent.displayName} size={row.level === 1 ? 22 : 18} />
                    <span class="names">
                      <span class="name">{agent.displayName}</span>
                      {#if node.configurations > 0 || agent.configured}
                        <span class="sub">
                          {#if node.configurations > 0}
                            <!-- One is not "1 configuraciones": the singular is
                                 its own string, in both languages. -->
                            {node.configurations === 1
                              ? $t("fleet.configs.one")
                              : $t("fleet.configs", { n: node.configurations })}
                          {/if}
                          {#if node.configurations > 0 && agent.configured}·{/if}
                          {#if agent.configured}{$t("fleet.projectAgent")}{/if}
                        </span>
                      {/if}
                    </span>
                  </span>
                </td>
                <td role="gridcell">
                  <span class="state {mark.tone}">
                    <span aria-hidden="true">{mark.glyph}</span>
                    {$t(("fleet.state." + (agent.installState ?? (agent.detected ? "ready" : "not_detected"))) as never)}
                  </span>
                </td>
                <td role="gridcell">
                  {#if node.installed}
                    <button
                      class="ghost"
                      data-row-control
                      tabindex={row.key === activeKey ? 0 : -1}
                      onclick={(event) => {
                        event.stopPropagation();
                        void addAccount(agent.id);
                      }}
                    >
                      <Icon name="plus" size={14}/>{$t("fleet.config.add")}
                    </button>
                  {/if}
                  {#if !isReady(agent)}
                    <button
                      data-row-control
                      tabindex={row.key === activeKey ? 0 : -1}
                      onclick={(event) => {
                        event.stopPropagation();
                        selectedKey = row.key;
                      }}
                    >
                      {$t(node.installed ? "fleet.howToFix" : "fleet.howToInstall")}
                    </button>
                  {/if}
                </td>
              {:else if node.kind === "group"}
                <td role="gridcell">
                  <span class="who">
                    <span class="twisty fold" aria-hidden="true">
                      <Icon name={row.expanded ? "chevronDown" : "chevronRight"} size={14} />
                    </span>
                    <span class="name">
                      {$t(node.group === "notInstalled" ? "fleet.group.notInstalled" : "fleet.group.orphans")}
                    </span>
                  </span>
                </td>
                <td role="gridcell"><span class="count">{node.count}</span></td>
                <td role="gridcell"></td>
              {:else if node.kind === "config"}
                <td role="gridcell">
                  <span class="who">
                    <span class="twisty" aria-hidden="true"></span>
                    <span class="names">
                      <span class="name">
                        {node.isDefault ? $t("fleet.config.default") : (node.name ?? node.id)}
                      </span>
                      {#if node.isDefault}
                        <span class="sub">{$t("fleet.config.default.hint")}</span>
                      {:else if !node.owner}
                        <span class="sub">
                          {node.ownerName
                            ? $t("fleet.config.orphan", { agent: node.ownerName })
                            : $t("fleet.config.orphan.unknown")}
                        </span>
                      {/if}
                    </span>
                  </span>
                </td>
                <td role="gridcell"><span class="state">{configState(node)}</span></td>
                <td role="gridcell">
                  {#if node.owner && isReady(node.owner)}
                    <button
                      data-row-control
                      tabindex={row.key === activeKey ? 0 : -1}
                      onclick={(event) => {
                        event.stopPropagation();
                        onStart(node.id);
                      }}
                    >
                      {$t("fleet.config.use")}
                    </button>
                  {/if}
                </td>
              {/if}
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>

  {#if selected}
    <Drawer label={selected.displayName} onClose={closePanel}>
      <div class="head">
        <Avatar id={selected.id} name={selected.displayName} size={32} />
        <div>
          <p class="dname">{selected.displayName}</p>
          {#if selected.detected}
            <p class="ok small">● {$t("fleet.detected")}</p>
          {:else}
            <p class="faint small">■ {$t("fleet.notDetected")}</p>
          {/if}
        </div>
      </div>

      {#if selected.installState && selected.installState !== "ready"}
        <p class="state">
          <span class="pill warn">{$t(("fleet.state." + selected.installState) as never)}</span>
        </p>
        {#if selected.remedy}
          <p class="hint">{selected.remedy}</p>
        {/if}
        {#if selected.remedyCommand}
          <div class="command">
            <code>{selected.remedyCommand}</code>
            <button
              class="ghost"
              aria-label={$t("fleet.copyCommand")}
              onclick={() => void copyCommand(selected.remedyCommand!)}
            >
              <Icon name="copy" size={13} />
            </button>
          </div>
        {/if}
      {/if}
      <dl>
        <dt>{$t("fleet.col.level")}</dt>
        <dd>
          {selected.verifiedLevel ?? selected.integrationLevel}
          <span class="faint">({levelState(selected, $t)})</span>
        </dd>
        <dt>{$t("fleet.mcp")}</dt>
        <dd>{selected.mcpSupport ? $t("common.yes") : $t("common.no")}</dd>
        <dt>{$t("fleet.col.source")}</dt>
        <dd>{$t(("fleet.source." + selected.source) as never)}</dd>
        {#if selected.underlyingAgent}
          <dt>{$t("fleet.underlyingLabel")}</dt>
          <dd class="mono">{selected.underlyingAgent}</dd>
        {/if}
        <dt>{$t("fleet.binary")}</dt>
        <dd class="mono break">{selected.binaryPath ?? "—"}</dd>
        <dt>{$t("fleet.id")}</dt>
        <dd class="mono">{selected.id}</dd>
      </dl>

      <!-- Two-layer entries: which layer is missing, and the exact command.
           The command is data — shown, copyable, never executed. -->
      {#if selected.layers && selected.layers.length > 1}
        <div class="layers">
          <span class="layersTitle">{$t("fleet.layers")}</span>
          {#each selected.layers as layer (layer.kind + layer.bin)}
            <div class="layer">
              <span class="pill" class:ok={layer.detected && !layer.evidenceOnly}>
                {$t(("fleet.layer." + layer.kind) as never)}
              </span>
              <code class="lbin">{layer.bin}</code>
              {#if layer.detected && layer.evidenceOnly}
                <span class="warnText">! {$t("fleet.layer.shimOnly")}</span>
              {:else if layer.detected}
                <span class="ok">▸ {$t("fleet.layer.found")}</span>
              {:else}
                <span class="faint">■ {$t("fleet.layer.missing")}</span>
              {/if}
              <!-- Where the find came from, when it came with Meltemi: a binary
                   the user never installed should say so, and a missing one
                   should say it is ours to ship (adaptadores-propios-acp D8). -->
              {#if layer.source === "bundled"}
                <span class="faint">· {$t("fleet.layer.bundled")}</span>
              {:else if layer.bundled && !layer.detected}
                <span class="faint">· {$t("fleet.layer.bundledMissing")}</span>
              {/if}
            </div>
          {/each}
        </div>
      {/if}



      {#if selected.legalNote}
        <p class="legal">
          <span class="pill" class:warn={selected.legalStatus === "grey"}>
            {$t(("fleet.legal." + (selected.legalStatus ?? "tolerated")) as never)}
          </span>
          {selected.legalNote}
        </p>
      {/if}

      {#if selected.authContextVar}
        {@render linkForm(false)}
      {:else if selected.source === "profile"}
        <div class="linkBox">
          <button onclick={() => void unlinkSubscription()}>
            {$t("fleet.unlink.action")}
          </button>
          <p class="hint">{$t("fleet.unlink.keeps")}</p>
        </div>
      {:else}
        <p class="hint">{$t("fleet.link.contextHint")}</p>
        {@render linkForm(true)}
        <p class="hint">{$t("fleet.link.manualHint")}</p>
      {/if}

      <!-- The harness this agent runs under, read only, with the layer each
           piece comes from and what does NOT apply and why. A panel that only
           listed what governs would leave "why is mine not applying"
           unanswered (harness-global-y-por-agente design D5/D8). -->
      <h3 class="harnessTitle">{$t("harness.title")}</h3>
      {#if harnessError}
        <p class="hint">{$t("common.error")}: {harnessError}</p>
      {:else if !harness}
        <Skeleton rows={3} />
      {:else if harness.rules.length === 0 && (harness.unknownAgents?.length ?? 0) === 0}
        <p class="hint">{$t("harness.none")}</p>
      {:else}
        {#if !$activeProject}
          <p class="hint">{$t("harness.globalOnly")}</p>
        {/if}
        <ul class="harness">
          {#each harness.rules as rule (rule.name)}
            <li class:unusable={(rule.problems?.length ?? 0) > 0}>
              <span class="rname mono">{rule.name}</span>
              <span class="layer">
                {$t(("harness.layer." + rule.origin.layer) as never)}{rule.origin
                  .agent
                  ? ` · ${rule.origin.agent}`
                  : ""}
              </span>
              {#each rule.problems ?? [] as problem}
                <span class="problem">{problem}</span>
              {/each}
              {#each rule.shadowed ?? [] as covered}
                <span class="covered">
                  {$t("harness.covered", {
                    layer: $t(("harness.layer." + covered.layer) as never),
                  })}
                </span>
              {/each}
            </li>
          {/each}
          {#each harness.unknownAgents ?? [] as unknown (unknown.id)}
            <li class="unusable">
              <span class="rname mono">{unknown.id}</span>
              <span class="problem">{$t("harness.unknownAgent")}</span>
            </li>
          {/each}
        </ul>
        <p class="hint">{$t("harness.readOnly")}</p>
      {/if}

      <button disabled={refreshing} onclick={() => void refresh()}>
        <Icon name="refresh" size={14} />
        {$t("fleet.refresh")}
      </button>
    </Drawer>
  {/if}
</div>

<style>
  .harnessTitle {
    margin: var(--sp-4) 0 var(--sp-2);
    font-size: var(--fs-body);
  }
  .harness {
    display: grid;
    gap: var(--sp-2);
    margin: 0 0 var(--sp-2);
    padding: 0;
    list-style: none;
  }
  .harness li {
    display: grid;
    gap: 2px;
  }
  .harness .rname {
    font-size: var(--fs-body);
  }
  .harness .layer,
  .harness .covered,
  .harness .problem {
    font-size: var(--fs-caption);
    color: var(--text-faint);
  }
  .harness .problem {
    color: var(--warn);
  }
  .harness li.unusable .rname {
    text-decoration: line-through;
  }
  .wrap {
    display: flex;
    height: 100%;
    min-height: 0;
  }
  .main {
    flex: 1;
    min-width: 0;
    overflow: auto;
    padding: var(--panel-pad);
  }
  .fleetTools { display: flex; align-items: center; justify-content: space-between; margin-bottom: 12px; font-size: var(--fs-dense); }
  .fleetTools .summary { margin: 0; font-size: var(--fs-body); color: var(--text-muted); }
  .fleetTools button { color: var(--text-muted); }
  table.tree :is(th, td):last-child { text-align: right; white-space: nowrap; }
  table.tree td:last-child button + button { margin-left: var(--sp-1); }
  table.tree tbody tr { cursor: pointer; }
  /* The focus is drawn on the cells: an outline on a table row is not painted
     by every webview this surface runs in, and a row that has the keyboard and
     does not show it is a row nobody can find. */
  table.tree tbody tr:focus-visible { outline: none; }
  table.tree tbody tr:focus-visible > td {
    box-shadow: inset 0 2px 0 var(--focus), inset 0 -2px 0 var(--focus);
  }
  table.tree tbody tr:focus-visible > td:first-child {
    box-shadow: inset 2px 0 0 var(--focus), inset 0 2px 0 var(--focus), inset 0 -2px 0 var(--focus);
  }
  table.tree tbody tr:focus-visible > td:last-child {
    box-shadow: inset -2px 0 0 var(--focus), inset 0 2px 0 var(--focus), inset 0 -2px 0 var(--focus);
  }
  .who {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    padding: var(--nav-y) 0;
    min-width: 0;
  }
  /* The indent only accompanies: a row says whose it is in its own words. */
  tr.under .who {
    padding-left: var(--sp-6);
  }
  .twisty {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    border-radius: var(--radius-control);
    color: var(--text-muted);
  }
  .twisty.fold:hover {
    background: var(--surface-2);
  }
  .who .name { font-weight: 600; font-size: var(--fs-body); }
  tr.under .name {
    font-weight: 400;
  }
  .names {
    display: grid;
    min-width: 0;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sub {
    color: var(--text-faint);
    font-size: var(--fs-caption);
  }
  .state {
    display: inline-flex;
    gap: var(--sp-1);
    align-items: baseline;
    white-space: nowrap;
  }
  .state.warn {
    color: var(--warn);
  }
  .count {
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
  .ok {
    color: var(--ok);
  }
  .faint {
    color: var(--text-faint);
  }
  .summary {
    margin: var(--sp-2) var(--cell-pad);
    font-size: var(--fs-caption);
    color: var(--text-faint);
  }
  .head {
    display: flex;
    gap: var(--sp-2);
    align-items: center;
  }
  .dname {
    margin: 0;
    font-weight: 500;
  }
  .small {
    margin: 0;
    font-size: var(--fs-caption);
  }
  dl {
    margin: 0;
    display: grid;
    grid-template-columns: 90px 1fr;
    gap: var(--sp-1) var(--sp-2);
    font-size: var(--fs-dense);
  }
  dt {
    color: var(--text-muted);
  }
  dd {
    margin: 0;
  }
  .break {
    overflow-wrap: anywhere;
  }
  .hint {
    margin: 0;
    font-size: var(--fs-caption);
    color: var(--text-muted);
  }
  .layers {
    display: grid;
    gap: var(--sp-1);
  }
  .layersTitle {
    font-size: var(--fs-caption);
    text-transform: uppercase;
    letter-spacing: 0.5px;
    color: var(--text-faint);
  }
  .layer {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    font-size: var(--fs-caption);
  }
  .lbin {
    font-family: var(--font-mono);
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .warnText {
    color: var(--warn);
  }
  .state,
  .legal {
    margin: 0;
    font-size: var(--fs-caption);
    color: var(--text-muted);
    display: flex;
    flex-wrap: wrap;
    gap: var(--sp-2);
    align-items: baseline;
  }
  .command {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    background: var(--surface-2);
    border-radius: var(--radius-control);
    padding: var(--sp-1) var(--sp-2);
  }
  .command code {
    flex: 1;
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
    overflow-wrap: anywhere;
  }
  .linkBox {
    display: grid;
    gap: var(--sp-1);
    margin-block: var(--sp-2);
  }
  .linkForm {
    display: flex;
    gap: var(--sp-1);
  }
  .linkForm input {
    flex: 1;
    min-width: 0;
  }
</style>
