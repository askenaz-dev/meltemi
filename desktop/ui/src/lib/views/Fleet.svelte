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
  } from "../stores";
  import { groupFleet, levelState } from "../fleet-groups";
  import Avatar from "../components/Avatar.svelte";
  import Drawer from "../components/Drawer.svelte";
  import EmptyState from "../components/EmptyState.svelte";
  import Skeleton from "../components/Skeleton.svelte";
  import Icon from "../components/Icon.svelte";

  let selectedId: string | null = $state(null);
  let refreshing = $state(false);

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

  const selected = $derived($fleet.find((agent) => agent.id === selectedId) ?? null);
  const detected = $derived($fleet.filter((agent) => agent.detected).length);
  /** Each catalog agent followed by its subscriptions (design D1). */
  const rows = $derived(groupFleet($fleet));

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
    selectedId = agent;
    await tick();
    linkField?.focus();
  }
  let linking = $state(false);
  /** Why the link was refused, said beside the form that asked for it. */
  let linkError = $state("");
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
    linkError = "";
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
      // The form could not be sent: its reason stays beside its fields.
      linkError = `${e?.message ?? String(raw)}${detail}${remedy}`;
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
      selectedId = null;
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
    {#if linkError}<p class="fieldError" role="alert">{linkError}</p>{/if}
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
        <p class="summary">{$t("fleet.summary", { total: $fleet.length, detected })}</p>
        <button class="ghost" disabled={refreshing} onclick={() => void refresh()}>
          <Icon name="refresh" size={15}/>
          <span class="steady">
            <span hidden={refreshing}>{$t("fleet.refresh")}</span>
            <span hidden={!refreshing}>{$t("common.loading")}</span>
          </span>
        </button>
      </div>
      <table class="dense">
        <thead>
          <tr>
            <th scope="col">{$t("fleet.col.agent")}</th>
            <th scope="col">{$t("fleet.status")}</th>
            <th scope="col">{$t("fleet.next")}</th>
          </tr>
        </thead>
        <tbody>
          {#each rows as row (row.agent.id)}
            {@const agent = row.agent}
            {@const ready = !row.orphan && (agent.installState ? agent.installState === "ready" : agent.detected)}
            <tr aria-selected={agent.id === selectedId} class:child={row.child}>
              <td>
                <button
                  class="agent ghost"
                  class:childAgent={row.child}
                  onclick={() => (selectedId = agent.id === selectedId ? null : agent.id)}
                >
                  <Avatar id={agent.id} name={agent.displayName} size={row.child ? 18 : 22} />
                  <span class="names">
                    <span class="name">
                      {agent.displayName}
                      {#if row.subscriptions}
                        <!-- One is not "1 suscripciones": the singular is its
                             own string, in both languages. -->
                        <span class="pill sub">
                          {row.subscriptions === 1
                            ? $t("fleet.subscriptions.one")
                            : $t("fleet.subscriptions", { n: String(row.subscriptions) })}
                        </span>
                      {/if}
                    </span>
                    {#if row.child}
                      <!-- In words, never by indentation: a screen reader and a
                           copied table must carry the same relation. -->
                      <span class="bin">
                        {row.orphan
                          ? $t("fleet.subscription.orphan", { agent: row.belongsTo || "—" })
                          : $t("fleet.subscription.of", { agent: row.belongsTo ?? "" })}
                      </span>
                    {:else if agent.configured}
                      <span class="bin">{$t("fleet.col.configured")}</span>
                    {/if}
                  </span>
                </button>
              </td>
              <td>
                <span class:ok={ready} class:warn={!ready}>
                  {$t(("fleet.state." + (row.orphan ? "not_launchable" : agent.installState ?? (ready ? "ready" : "not_detected"))) as never)}
                </span>
              </td>
              <td>
                {#if !row.child}
                  <button class="ghost" onclick={() => void addAccount(agent.id)}>
                    <Icon name="plus" size={14}/>{$t(agent.authContextVar ? "fleet.addAccount" : "fleet.addProfile")}
                  </button>
                {/if}
                {#if ready}
                  <button class="ghost configure" onclick={() => (selectedId = agent.id)}>
                    <Icon name="adjust" size={14}/>{$t("prefs.agentSettings")}
                  </button>
                  <button onclick={() => onStart(agent.id)}>{$t("fleet.start")}</button>
                {:else}
                  <button onclick={() => (selectedId = agent.id)}>{$t("fleet.setup")}</button>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>

  {#if selected}
    <Drawer label={selected.displayName} onClose={() => (selectedId = null)}>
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
  table.dense :is(th,td):last-child { text-align: right; }
  .configure { color: var(--text-muted); margin-right: 6px; }
  .main .agent .name { font-weight: 600; font-size: var(--fs-body); }
  .pill.sub {
    margin-left: var(--sp-1);
  }
  .agent {
    display: flex;
    gap: 12px;
    padding: var(--nav-y) 0;
    background: transparent;
    border-color: transparent;
    text-align: left;
    width: 100%;
  }
  /* After `.agent`, or its `padding: 0` wins on equal specificity. The indent
     only accompanies — the relation is in the row's own words. */
  .agent.childAgent {
    padding-left: var(--sp-6);
  }
  tr.child .name {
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
  .bin {
    color: var(--text-faint);
    font-size: var(--fs-caption);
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
  .fieldError {
    margin: 0;
    color: var(--danger);
    font-size: var(--fs-caption);
    overflow-wrap: anywhere;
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
