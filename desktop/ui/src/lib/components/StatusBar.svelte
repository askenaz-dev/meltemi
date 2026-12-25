<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The status bar answers two questions without changing view: what am I working
  on, and what is waiting for me. It says nothing it cannot measure — a zero
  where nothing was reported would be a claim about an agent that does not
  count (barra-de-estado-agentica design D3).
-->
<script lang="ts">
  import { conn } from "../daemon";
  import { via } from "../via";
  import { activeMachine, worthShowing } from "../machines";
  import { machines } from "../stores";
  import { t } from "../i18n";
  import {
    activeProject,
    changes,
    gateWaiting,
    pending,
    sessions,
    usageToday,
  } from "../stores";
  import { projectName } from "../tree";
  import { applicable, oneVersion } from "../update-rows";
  import { noticeOpen, updates } from "../updates";
  import type { ViewId } from "../registry";
  import type { NoticeTarget } from "../notices";
  import Icon from "./Icon.svelte";
  import NoticeTray from "./NoticeTray.svelte";

  let { onNavigate, onGate, onOpenSession, onNotice }: {
    onGate?: (name: string, artifact?: string) => void;
    onNavigate?: (view: ViewId) => void;
    onOpenSession?: (sessionId: string) => void;
    /** Goes to what a notice of the tray names. */
    onNotice?: (target: NoticeTarget) => void;
  } = $props();

  // The sessions that run with no questions, said for as long as there is one.
  // It is the one figure of this bar that is a warning, and it leads to the
  // session it speaks of (modo-sin-preguntas D7).
  const unasked = $derived($sessions.filter((s) => s.mode === "full"));

  // Split in two, because they mean different things to the person reading:
  // one is the agent working, the other is the agent waiting on them. The old
  // single "running" count folded both, which is why a bar full of running
  // sessions could mean nobody was doing anything.
  const working = $derived(
    $sessions.filter((s) => s.state === "active" || s.state === "starting").length,
  );
  const waiting = $derived($pending.length ? 0 : $sessions.filter((s) => s.state === "waiting_permission").length);
  // A third figure rather than a third meaning folded into an existing one.
  // A session between turns is also waiting on you, but it owes you nothing —
  // it is waiting for you to type, not to decide. Folding it into `waiting`
  // would repeat exactly the mistake the split above was made to undo.
  const idle = $derived(
    $sessions.filter((s) => s.state === "waiting_instruction").length,
  );

  // The change the bar names is the one asking for a decision; the criterion
  // lives in the store so both readers share it (design D2).
  const gate = $derived(gateWaiting($changes));
  const activeChanges = $derived($changes.filter((c) => !c.archived).length);

  // A new version that was put off. It exists only while there is one to apply,
  // and not beside the card that already says it (aviso-de-version-en-calma D4).
  const newer = $derived(applicable($updates?.report.rows ?? []));
  const version = $derived(newer.length > 0 ? oneVersion(newer) : null);

  const go = (view: ViewId) => onNavigate?.(view);
</script>

<footer>
  {#if $conn.state === "connected"}
    <span class="ok" title={$t("conn.connected") + " · v" + $conn.version}><span aria-hidden="true">●</span> {$t("desk.local")}</span>
    <!-- Which machine, when there is more than one to be on. One machine is
         not a fleet, and naming the only computer somebody has is noise. -->
    {#if worthShowing($machines.machines) && activeMachine($machines.machines)}
      <span class="sep" aria-hidden="true">·</span>
      <span class="seg machine"
        >{$t("conn.machine")} {activeMachine($machines.machines)}</span
      >
    {/if}
    {#if via($conn.endpoint)}
      <!-- Another machine's fleet is on screen, and the chrome says so: an
           action on the wrong machine must not look like one on your own. -->
      <span class="seg via" title={$conn.endpoint ?? ""}
        >{$t("conn.via")} {via($conn.endpoint)}</span
      >

    {/if}
  {:else if $conn.state === "connecting"}
    <span class="info"><span aria-hidden="true">◌</span> {$t("conn.connecting")}</span>
  {:else}
    <span class="danger"><span aria-hidden="true">▲</span> {$t("conn.unreachable")}</span>

  {/if}

  <!-- Context: where the work is happening. -->
  {#if $activeProject}
    <button class="seg project" title={$activeProject} onclick={() => go("project")}>
      {projectName($activeProject)}
    </button>
  {/if}

  <!-- The gate belongs to a change, never to a session: it is what a person
       can act on right now, so it earns a segment of its own. -->
  {#if gate}
    <button class="seg gate warn" title={[gate.name,gate.gateArtifact].filter(Boolean).join(" · ")} onclick={() => gate && onGate?.(gate.name, gate.gateArtifact)}>
      {$t("status.gate")}
    </button>
  {:else if activeChanges > 0}
    <button class="seg" onclick={() => go("project")}>
      {$t("status.changes", { n: activeChanges })}
    </button>
  {/if}

  <span class="right muted">
    {#if newer.length > 0 && !$noticeOpen}
      <button class="seg newer" onclick={() => noticeOpen.set(true)}>
        {version ? $t("status.newVersion", { version }) : $t("status.newVersions")}
      </button>
    {/if}
    <!-- Measured or silent. A zero here would be a claim about an agent that
         does not count its tokens, and ACP carries no usage for levels 1 and 2
         — which is most of the fleet (design D3). -->
    {#if $usageToday?.total}
      <button class="seg usage" onclick={() => go("analytics")}>
        {$t("status.usage", { tokens: String($usageToday.total) })}
      </button>
    {/if}
    {#if unasked.length > 0}
      <button
        class="seg full"
        onclick={() => (unasked.length === 1 ? onOpenSession?.(unasked[0].sessionId) : go("sessions"))}
      >
        <Icon name="warning" size={12} />
        {$t(unasked.length === 1 ? "status.full.one" : "status.full.many", { n: unasked.length })}
      </button>
    {/if}
    {#if working || waiting || idle}
      <button class="seg activity" onclick={() => go("sessions")}>
        {[working && $t("status.working", { n: working }), waiting && $t("status.waiting", { n: waiting }), idle && $t("status.idle", { n: idle })].filter(Boolean).join(" · ")}
      </button>
    {/if}
    {#if $pending.length > 0}
      <button class="seg warn" onclick={() => go("permissions")}>
        {$t("status.permissions", { n: $pending.length })}
      </button>
    {/if}
    <!-- What happened, as the permission segment says what waits: the notices
         that left the corner stay here, counted while nobody has looked. -->
    <NoticeTray onGo={(target) => onNotice?.(target)} />
  </span>
</footer>

<style>
  footer {
    display: flex;
    align-items: center;
    gap: var(--sp-3);
    padding: var(--sp-1) var(--sp-4);
    border-top: 1px solid var(--hair);
    background: var(--panel);
    font-size: var(--fs-caption);
    color: var(--text-muted);
    white-space: nowrap;
    container-type: inline-size;
    /* The tray of notices opens over this bar's own corner. */
    position: relative;
  }
  /* Connection and pending decisions keep their width; the rest shortens
     before anything can push the bar past its own edge. */
  footer > .ok,
  footer > .info,
  footer > .danger,
  .right > .newer,
  .right > .warn {
    flex: none;
  }
  .right {
    margin-left: auto;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: var(--sp-1);
  }
  /* A segment reads as text and behaves as a control: it names something with
     a view of its own, so activating it goes there (design D5). */
  .seg {
    border: 0;
    background: transparent;
    padding: 0;
    font: inherit;
    color: inherit;
    cursor: pointer;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .seg:hover {
    color: var(--text);
  }
  /* Never dropped when the bar narrows: it is the one thing here that warns. */
  .seg.full,
  .seg.full:hover {
    display: inline-flex;
    align-items: center;
    gap: var(--sp-1);
    flex: none;
    color: var(--danger);
  }
  .right { gap: var(--sp-3); }
  @container (max-width: 720px) {
    .usage {
      display: none;
    }
  }
  @container (max-width: 700px) {
    .activity { display: none; }
  }
  @container (max-width: 684px) {
    .project {
      display: none;
    }
  }
  .ok {
    color: var(--ok);
  }
  .info {
    color: var(--info);
  }
  .danger {
    color: var(--danger);
  }
  .newer {
    color: var(--accent);
  }
  .warn {
    color: var(--warn);
  }
  .muted {
    color: var(--text-muted);
  }
  .ok span { font-size: 9px; vertical-align: 1px; }
</style>
