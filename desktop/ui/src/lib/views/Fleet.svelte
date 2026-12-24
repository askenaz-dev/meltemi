<!-- SPDX-License-Identifier: Apache-2.0 -->
<script module lang="ts">
  import { writable } from "svelte/store";

  /** How to sign in to a configuration: the two lines the daemon composed. */
  interface Login {
    powershell: string;
    posix: string;
    /** The agent declares no variable: the lines only set the folder. */
    manual: boolean;
  }

  /**
   * The sign-in commands of the configurations created in this run of the
   * app, by identifier. Kept beyond the view — the login is the one thing the
   * person still has to do after creating one, and leaving the Fleet must not
   * lose it — and never written anywhere: the daemon composes it when it
   * creates, and the catalog never repeats a path.
   */
  const logins = writable<Record<string, Login>>({});
</script>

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
    type FleetLayer,
  } from "../stores";
  import {
    buildFleetTree,
    fleetRows,
    foldKey,
    isManageable,
    isReady,
    levelState,
    type ConfigNode,
    type FleetRow,
  } from "../fleet-tree";
  import { handlingOf, pathPieces } from "../fleet-detail";
  import { missingField, readRefusal, type FormRefusal } from "../fleet-form";
  import { focusAfter, moveFor, visibleRows, type GridMove } from "../treegrid";
  import { setFleetFold, uiState } from "../ui-state";
  import Avatar from "../components/Avatar.svelte";
  import ConfirmDialog from "../components/ConfirmDialog.svelte";
  import Drawer from "../components/Drawer.svelte";
  import FleetConfigDialog, { type CreatedConfig } from "../components/FleetConfigDialog.svelte";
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
  /** What the detail panel describes: an agent, or one of its configurations. */
  const panelNode = $derived.by(() => {
    const node = selectedRow?.node;
    return node?.kind === "agent" || node?.kind === "config" ? node : null;
  });
  /** The agent whose harness the panel lists; a configuration points at it. */
  const selectedId = $derived(panelNode?.kind === "agent" ? panelNode.agent.id : null);

  /** The name a configuration is shown by. */
  function configName(node: ConfigNode): string {
    return node.isDefault ? $t("fleet.config.default") : (node.name ?? node.id);
  }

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
    // The invitation has no detail: what it opens is what it invites to.
    if (row.node.kind === "invite") {
      startAdding(row.node.owner, row.key);
      return;
    }
    panelTakesFocus = true;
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

  /** A layer's own name: the provider's CLI, or the adapter and whose it is. */
  function layerName(layer: FleetLayer): string {
    if (layer.kind === "cli") return $t("fleet.layer.cli");
    return $t(
      layer.bundled || layer.source === "bundled" ? "fleet.layer.adapter.own" : "fleet.layer.adapter",
    );
  }

  /** A layer's state as a glyph, a tone and a word. */
  function layerMark(layer: FleetLayer): { glyph: string; tone: "ok" | "warn" | "faint"; word: string } {
    if (layer.detected && layer.evidenceOnly) {
      return { glyph: "▲", tone: "warn", word: $t("fleet.layer.shimOnly") };
    }
    if (layer.detected) {
      return {
        glyph: "●",
        tone: "ok",
        // A binary the person never installed says where it came from.
        word: $t(layer.source === "bundled" ? "fleet.layer.included" : "fleet.layer.found"),
      };
    }
    return {
      glyph: "○",
      tone: "faint",
      word: $t(layer.bundled ? "fleet.layer.bundledMissing" : "fleet.layer.missing"),
    };
  }

  async function copyPath(path: string) {
    try {
      await navigator.clipboard.writeText(path);
      pushNotice($t("fleet.pathCopied"), "info");
    } catch {
      pushNotice($t("banner.copyFailed"), "danger");
    }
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
    const name = configName(node);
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

  /**
   * Whether the catalog has answered once. Until it has, an empty list is a
   * wait and not a fact: "the catalog brings no agent" is only said when the
   * daemon said so.
   */
  let answered = $state($fleet.length > 0);

  $effect(() => {
    void refreshFleet()
      .catch(() => {})
      .finally(() => (answered = true));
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

  /** The agent a configuration is being added to, and the row that asked. */
  let adding: { agent: FleetAgent; from: string } | null = $state(null);
  /**
   * Whether the panel takes the keyboard when it opens. It does when the
   * person opens it; it does not when a configuration has just been created,
   * because then the focus belongs on the new row.
   */
  let panelTakesFocus = $state(true);

  function startAdding(agent: FleetAgent, from: string) {
    adding = { agent, from };
  }

  function cancelAdding() {
    const from = adding?.from;
    adding = null;
    if (from) void focusRow(from);
  }

  /**
   * A configuration was created (design D4, Pantallas 2): say so, list it
   * under its agent without reloading anything, put the keyboard on its row
   * and open its panel beside it — where the command to sign in to it is, one
   * gesture away from copied.
   */
  async function created(config: CreatedConfig) {
    const agent = adding?.agent;
    adding = null;
    logins.update((known) => ({
      ...known,
      [config.id]: { powershell: config.powershell, posix: config.posix, manual: config.manual },
    }));
    pushNotice($t("fleet.new.created", { name: config.name }), "info");
    try {
      await refreshFleet();
    } catch (raw) {
      const e = raw as { message?: string };
      pushNotice(`${$t("common.error")}: ${e?.message ?? String(raw)}`, "danger");
    }
    // The new row hangs from its agent: an agent the person folded is opened,
    // or the row that was just made could not be seen.
    if (agent) setFleetFold(`agent:${agent.id}`, true);
    const key = `config:${config.id}`;
    panelTakesFocus = false;
    selectedKey = key;
    await focusRow(key);
  }

  /** The name being written in the panel of a configuration, while it is renamed. */
  let renaming: { id: string; label: string } | null = $state(null);
  let renameRefusal: FormRefusal | null = $state(null);
  let renameField: HTMLInputElement | undefined = $state();
  /** The configuration the person asked to remove, until they confirm or cancel. */
  let removing: ConfigNode | null = $state(null);

  $effect(() => {
    // Another row, another panel: a name half written belongs to the one left.
    void selectedKey;
    renaming = null;
    renameRefusal = null;
  });

  async function startRenaming(node: ConfigNode) {
    renaming = { id: node.id, label: configName(node) };
    renameRefusal = null;
    await tick();
    renameField?.focus();
    renameField?.select();
  }

  /** A refusal of a rename in this interface's words, or the daemon's. */
  function renameWords(told: FormRefusal, node: ConfigNode): string {
    if (told.reason) {
      return $t(("fleet.refused." + told.reason) as never, {
        agent: node.ownerName,
        name: renaming?.label.trim() ?? "",
      });
    }
    return told.field ? told.detail : $t("fleet.rename.failed", { detail: told.detail });
  }

  /**
   * Gives a configuration another name (design D4). The name changes and
   * nothing else: its identifier, and the folder its CLI signed in to, stay.
   */
  async function rename(node: ConfigNode) {
    if (!renaming) return;
    const label = renaming.label;
    const missing = missingField({ label, contextVar: "", needsVar: false });
    if (missing) {
      renameRefusal = missing;
      renameField?.focus();
      return;
    }
    try {
      const result = await request<{ profile: string; label: string }>("subscription/rename", {
        name: node.id,
        label,
      });
      renaming = null;
      renameRefusal = null;
      pushNotice($t("fleet.config.renamed", { name: result.label }), "info");
      await refreshFleet();
      void focusRow(`config:${result.profile}`);
    } catch (raw) {
      renameRefusal = readRefusal(raw);
      renameField?.focus();
    }
  }

  /**
   * Removes a configuration, once confirmed. The folder its CLI signed in to
   * is deliberately left behind — what the provider keeps there is not ours to
   * destroy — and the notice names it so the person can decide.
   */
  async function remove(node: ConfigNode) {
    removing = null;
    try {
      const result = await request<{ profile: string; contextDir: string }>(
        "subscription/unlink",
        { name: node.id },
      );
      logins.update(({ [node.id]: _gone, ...rest }) => rest);
      pushNotice(
        $t("fleet.config.removed", { name: configName(node), dir: result.contextDir }),
        "info",
      );
      selectedKey = null;
      await refreshFleet();
      // Its row is gone: the keyboard goes to the agent it hung from.
      if (node.owner) void focusRow(`agent:${node.owner.id}`);
    } catch (raw) {
      const told = readRefusal(raw);
      pushNotice(
        told.reason
          ? $t(("fleet.refused." + told.reason) as never, { agent: node.ownerName, name: configName(node) })
          : $t("fleet.remove.failed", { detail: told.detail }),
        "danger",
      );
    }
  }

  /** Opens the panel of another row from inside a panel. */
  function goTo(key: string) {
    panelTakesFocus = true;
    selectedKey = key;
    focusKey = key;
  }

  /** Where a configuration was declared, in words. */
  function originWords(node: ConfigNode): string | null {
    if (node.isDefault) return $t("fleet.config.origin.default");
    return node.origin ? $t(("fleet.config.origin." + node.origin) as never) : null;
  }

  /** The variables a configuration sets: its own, or the one its agent declares. */
  function variablesOf(node: ConfigNode): string[] {
    if (node.isDefault) return [];
    if (node.profile?.contextVars?.length) return node.profile.contextVars;
    return node.owner?.authContextVar ? [node.owner.authContextVar] : [];
  }
</script>

<!-- A path that reads whole and breaks only after one of its separators: each
     piece ends with one and is laid out as a unit, so a line never ends inside
     a name. Nothing is inserted into the text, and the button copies the path
     itself (design D7). -->
{#snippet pathLine(name: string, path: string)}
  <div class="pathRow">
    <span class="pathOf">{name}</span>
    <span class="path mono">{#each pathPieces(path) as piece}<span class="piece">{piece}</span><wbr />{/each}</span>
    <button class="ghost" aria-label={$t("fleet.copyPath")} onclick={() => void copyPath(path)}>
      <Icon name="copy" size={13} />
    </button>
  </div>
{/snippet}

<!-- The panel of an agent (design D7): first how Meltemi handles it, in a
     sentence, its layers in a glyph and a word, and its level. What is missing
     and how to fix it, and the legal note, are never folded. The paths, the
     origin, the identifier and MCP are technical detail, folded until asked. -->
{#snippet agentPanel(agent: FleetAgent)}
  {@const mark = stateMark(agent)}
  <div class="head">
    <Avatar id={agent.id} name={agent.displayName} size={32} />
    <div>
      <p class="dname">{agent.displayName}</p>
      <p class="small state {mark.tone}">
        <span aria-hidden="true">{mark.glyph}</span>
        {$t(("fleet.state." + (agent.installState ?? (agent.detected ? "ready" : "not_detected"))) as never)}
      </p>
    </div>
  </div>

  <p class="how">{$t(("fleet.how." + handlingOf(agent)) as never, { agent: agent.displayName })}</p>

  {#if agent.layers && agent.layers.length > 0}
    <ul class="layers">
      {#each agent.layers as layer (layer.kind + layer.bin)}
        {@const told = layerMark(layer)}
        <li>
          <span class={told.tone} aria-hidden="true">{told.glyph}</span>
          {layerName(layer)} · {told.word}
        </li>
      {/each}
    </ul>
  {/if}

  <p class="level">
    {$t("fleet.level", {
      level: agent.verifiedLevel ?? agent.integrationLevel,
      state: levelState(agent, $t),
    })}
  </p>

  <!-- Which layer is missing, and the exact command. The command is data —
       shown, copyable, never executed. -->
  {#if agent.installState && agent.installState !== "ready"}
    <div class="remedy">
      {#if agent.remedy}
        <p class="hint">{agent.remedy}</p>
      {/if}
      {#if agent.remedyCommand}
        <div class="command">
          <code>{agent.remedyCommand}</code>
          <button
            class="ghost"
            aria-label={$t("fleet.copyCommand")}
            onclick={() => void copyCommand(agent.remedyCommand!)}
          >
            <Icon name="copy" size={13} />
          </button>
        </div>
      {/if}
    </div>
  {/if}

  {#if agent.legalNote}
    <p class="legal">
      <span class="pill" class:warn={agent.legalStatus === "grey"}>
        {$t(("fleet.legal." + (agent.legalStatus ?? "tolerated")) as never)}
      </span>
      {agent.legalNote}
    </p>
  {/if}

  <details class="tech">
    <summary>{$t("fleet.tech")}</summary>
    <dl>
      <dt>{$t("fleet.mcp")}</dt>
      <dd>{agent.mcpSupport ? $t("common.yes") : $t("common.no")}</dd>
      <dt>{$t("fleet.col.source")}</dt>
      <dd>{$t(("fleet.source." + agent.source) as never)}</dd>
      <dt>{$t("fleet.id")}</dt>
      <dd class="mono">{agent.id}</dd>
    </dl>
    {#each (agent.layers ?? []).filter((layer) => layer.binaryPath) as layer (layer.kind + layer.bin)}
      {@render pathLine(layerName(layer), layer.binaryPath!)}
    {:else}
      {#if agent.binaryPath}
        {@render pathLine($t("fleet.binary"), agent.binaryPath)}
      {/if}
    {/each}
  </details>
{/snippet}

<!-- The panel of a configuration (design D8): how it signs in, the harness it
     runs under and its defaults, in that order — each saying where it inherits
     from when it has nothing of its own — and its technical detail, folded.
     Only what Meltemi created is renamed and removed here; anything else names
     the file it is changed in. -->
{#snippet configPanel(node: ConfigNode)}
  {@const name = configName(node)}
  {@const login = node.profile ? $logins[node.id] : undefined}
  {@const variables = variablesOf(node)}
  {@const origin = originWords(node)}
  <div class="head">
    <div>
      <p class="dname">{name}</p>
      <p class="small faint">
        {#if node.owner}
          {$t("fleet.config.of", { agent: node.ownerName })}
        {:else if node.ownerName}
          {$t("fleet.config.orphan", { agent: node.ownerName })}
        {:else}
          {$t("fleet.config.orphan.unknown")}
        {/if}
      </p>
    </div>
  </div>

  {#if isManageable(node)}
    {#if renaming?.id === node.id}
      <form
        class="rename"
        novalidate
        onsubmit={(event) => {
          event.preventDefault();
          void rename(node);
        }}
      >
        <label for="fleet-rename-name">{$t("fleet.new.name")}</label>
        <input
          id="fleet-rename-name"
          type="text"
          autocomplete="off"
          spellcheck="false"
          bind:this={renameField}
          bind:value={renaming.label}
          oninput={() => (renameRefusal = null)}
          onkeydown={(event) => {
            // Escape leaves the name as it was, and the panel open.
            if (event.key === "Escape") {
              event.stopPropagation();
              event.preventDefault();
              renaming = null;
            }
          }}
          aria-invalid={renameRefusal?.field === "label" ? "true" : undefined}
          aria-describedby={renameRefusal ? "fleet-rename-error fleet-rename-help" : "fleet-rename-help"}
        />
        {#if renameRefusal}
          <p class="error" id="fleet-rename-error">
            <Icon name="warning" size={13} />
            <span>{renameWords(renameRefusal, node)}</span>
          </p>
        {/if}
        <p class="hint" id="fleet-rename-help">{$t("fleet.config.rename.help")}</p>
        <div class="formActions">
          <button type="button" onclick={() => (renaming = null)}>{$t("common.cancel")}</button>
          <button type="submit">{$t("common.save")}</button>
        </div>
      </form>
    {:else}
      <button onclick={() => void startRenaming(node)}>{$t("fleet.config.rename")}</button>
    {/if}
  {/if}

  <section>
    <h3>{$t("fleet.config.access")}</h3>
    <p class="hint">{$t(node.isDefault ? "fleet.config.access.default" : "fleet.config.access.own")}</p>
    {#if login}
      <!-- The command to sign in, as the daemon composed it when it created
           the configuration: shown, copyable, the person's to run. -->
      <p class="hint">
        {$t(login.manual ? "fleet.link.manualGesture" : "fleet.link.gestureHint", { name })}
      </p>
      <div class="command">
        <code>{login.powershell}</code>
        <button class="ghost" aria-label={$t("fleet.copyCommand")}
          onclick={() => void copyCommand(login.powershell)}>
          <Icon name="copy" size={13} />
        </button>
      </div>
      <div class="command">
        <code>{login.posix}</code>
        <button class="ghost" aria-label={$t("fleet.copyCommand")}
          onclick={() => void copyCommand(login.posix)}>
          <Icon name="copy" size={13} />
        </button>
      </div>
    {/if}
  </section>

  {#if node.owner}
    {@const owner = node.owner}
    <section>
      <h3>{$t("harness.title")}</h3>
      <p class="hint">{$t("fleet.config.harness.inherits", { agent: node.ownerName })}</p>
      <button class="link" onclick={() => goTo(`agent:${owner.id}`)}>
        {$t("fleet.config.harness.see", { agent: node.ownerName })}
      </button>
    </section>
  {/if}

  <section>
    <h3>{$t("fleet.config.defaults")}</h3>
    {#if node.profile?.model || node.profile?.effort}
      <dl>
        {#if node.profile.model}
          <dt>{$t("fleet.config.model")}</dt>
          <dd class="mono">{node.profile.model}</dd>
        {/if}
        {#if node.profile.effort}
          <dt>{$t("fleet.config.effort")}</dt>
          <dd class="mono">{node.profile.effort}</dd>
        {/if}
      </dl>
    {:else}
      <p class="hint">{$t("fleet.config.defaults.none")}</p>
    {/if}
  </section>

  <details class="tech">
    <summary>{$t("fleet.tech")}</summary>
    <dl>
      <dt>{$t("fleet.id")}</dt>
      <dd class="mono">{node.id}</dd>
      {#if variables.length > 0}
        <dt>{$t("fleet.config.variable")}</dt>
        <dd class="mono">{variables.join(", ")}</dd>
      {/if}
      {#if origin}
        <dt>{$t("fleet.col.source")}</dt>
        <dd>{origin}</dd>
      {/if}
    </dl>
  </details>

  {#if isManageable(node)}
    <button class="destructive" onclick={() => (removing = node)}>{$t("fleet.config.remove")}</button>
  {:else if node.profile}
    <!-- Not Meltemi's to rename or remove: the panel names the file instead. -->
    <p class="hint notOurs">
      {$t(
        node.origin === "user"
          ? "fleet.config.notOurs.user"
          : node.origin === "project"
            ? "fleet.config.notOurs.project"
            : "fleet.config.notOurs.other",
      )}
    </p>
  {/if}
{/snippet}

<div class="wrap">
  <div class="main">
    {#if $fleet.length === 0 && !answered}
      <Skeleton rows={4} />
    {:else if $fleet.length === 0}
      <!-- The catalog itself is empty: a registry replaced by one with no
           entries. Said as that, with the way to look again. -->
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
      {#if tree.installed === 0}
        <!-- Nothing is installed: said in words above the catalog, which is
             shown open below so the screen teaches the next step (design D6). -->
        <p class="none" role="status">{$t("fleet.none")}</p>
      {/if}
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
              class:group={node.kind === "group"}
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
                        startAdding(agent, row.key);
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
                        openRow(row);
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
              {:else}
                <!-- An agent with nothing but its default: the row says what
                     another configuration is for, and offers it (Pantallas 6). -->
                <td role="gridcell">
                  <span class="who">
                    <span class="twisty" aria-hidden="true"></span>
                    <span class="invite">{$t("fleet.config.invite")}</span>
                  </span>
                </td>
                <td role="gridcell"></td>
                <td role="gridcell">
                  <button
                    class="ghost"
                    data-row-control
                    tabindex={row.key === activeKey ? 0 : -1}
                    onclick={(event) => {
                      event.stopPropagation();
                      startAdding(node.owner, row.key);
                    }}
                  >
                    <Icon name="plus" size={14}/>{$t("fleet.config.add")}
                  </button>
                </td>
              {/if}
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>

  {#if panelNode}
    <Drawer
      label={panelNode.kind === "agent"
        ? panelNode.agent.displayName
        : panelNode.owner
          ? `${configName(panelNode)} · ${$t("fleet.config.of", { agent: panelNode.ownerName })}`
          : configName(panelNode)}
      takeFocus={panelTakesFocus}
      onClose={closePanel}
    >
      {#if panelNode.kind === "config"}
        {@render configPanel(panelNode)}
      {:else}
      {@render agentPanel(panelNode.agent)}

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
      {/if}
    </Drawer>
  {/if}
</div>

{#if removing}
  {@const node = removing}
  <ConfirmDialog
    title={$t("fleet.config.remove.title", { name: configName(node) })}
    message={$t("fleet.config.remove.message")}
    confirmLabel={$t("fleet.config.remove")}
    onConfirm={() => void remove(node)}
    onCancel={() => (removing = null)}
  />
{/if}

{#if adding}
  <FleetConfigDialog agent={adding.agent} onCreated={created} onCancel={cancelAdding} />
{/if}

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
  /* Fixed columns: the tree keeps its shape when the panel opens beside it in
     a small window. A name is cut with an ellipsis, a state wraps, and the
     actions wrap inside their cell — nothing is pushed out of sight. */
  table.tree { table-layout: fixed; }
  table.tree th:nth-child(1) { width: 44%; }
  table.tree th:nth-child(2) { width: 20%; }
  table.tree :is(th, td):last-child { text-align: right; }
  table.tree td:last-child {
    padding-block: var(--sp-1);
  }
  table.tree td:last-child button {
    margin: 2px 0 2px var(--sp-1);
  }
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
  /* A group is named by a phrase, and a phrase wraps rather than being cut. */
  tr.group .name {
    white-space: normal;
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
  }
  .state.warn {
    color: var(--warn);
  }
  .invite {
    color: var(--text-faint);
    font-size: var(--fs-dense);
  }
  .none {
    margin: 0 0 var(--sp-3);
    color: var(--text-muted);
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
  .hint {
    margin: 0;
    font-size: var(--fs-caption);
    color: var(--text-muted);
  }
  .how {
    margin: 0;
    font-size: var(--fs-dense);
  }
  section {
    display: grid;
    gap: var(--sp-1);
    justify-items: start;
  }
  section h3 {
    margin: 0;
    font-size: var(--fs-dense);
    font-weight: 600;
  }
  section > :not(h3):not(button) {
    justify-self: stretch;
  }
  form.rename {
    display: grid;
    gap: var(--sp-1);
  }
  form.rename label {
    font-size: var(--fs-caption);
    color: var(--text-muted);
  }
  form.rename input[aria-invalid="true"] {
    border-color: var(--danger);
  }
  .formActions {
    display: flex;
    justify-content: flex-end;
    gap: var(--sp-2);
  }
  /* A symbol and a sentence: the colour is never the only carrier. */
  .error {
    margin: 0;
    display: flex;
    gap: var(--sp-1);
    align-items: flex-start;
    font-size: var(--fs-caption);
    color: var(--danger);
  }
  .error :global(svg) {
    flex: none;
    margin-top: 2px;
  }
  ul.layers {
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: var(--fs-dense);
  }
  .level {
    margin: 0;
    font-size: var(--fs-dense);
    color: var(--text-muted);
  }
  .remedy {
    display: grid;
    gap: var(--sp-1);
  }
  /* Left a block: what a folded detail hides is the browser's to hide, and a
     layout of its own on the element is not something every webview honours. */
  details.tech {
    font-size: var(--fs-dense);
  }
  details.tech summary {
    cursor: pointer;
    color: var(--text-muted);
  }
  details.tech > :not(summary) {
    margin-top: var(--sp-2);
  }
  /* A label over its value: an identifier or a variable gets the whole width
     of the panel and is not cut in two. */
  details.tech dl {
    grid-template-columns: 1fr;
    gap: 0;
  }
  details.tech dt {
    font-size: var(--fs-caption);
  }
  details.tech dd + dt {
    margin-top: var(--sp-2);
  }
  .pathRow {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0 var(--sp-1);
    align-items: start;
  }
  .pathOf {
    grid-column: 1 / 3;
    color: var(--text-muted);
    font-size: var(--fs-caption);
  }
  .path {
    font-size: var(--fs-caption);
    min-width: 0;
  }
  /* A piece is a unit: the line breaks before it, never inside it — unless
     the piece alone is wider than the panel, and then it has to. */
  .piece {
    display: inline-block;
    max-width: 100%;
    overflow-wrap: anywhere;
    vertical-align: top;
  }
  .layers {
    display: grid;
    gap: var(--sp-1);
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
</style>
