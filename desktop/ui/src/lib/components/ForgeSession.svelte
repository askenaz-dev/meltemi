<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { request, type DaemonError } from "../daemon";
  import { t } from "../i18n";
  import { onSessionEvent } from "../stores";

  let { sessionId, projectRoot, latestPreview, installation = $bindable() }: { installation?: string; sessionId: string; projectRoot: string; latestPreview: {path:string; diagram:string; revision:number} | null } = $props();
  type Phase = "input" | "output";
  interface Drawing { path: string; diagram?: string; sha256: string; version?: number; editorUrl?: string }
  interface Binding { installation?: string; profile: string | null; version: string; lock: string; harness: string; drawings: Partial<Record<Phase, Drawing>> }
  let binding = $state<Binding | null>(null);
  let phase = $state<Phase>("output");
  let file = $state("");
  let diagram = $state("");
  let revision = $state("");
  let preview = $state<{ source: string; preview: string } | null>(null);
  let busy = $state(false);
  let error = $state("");
  let scope = 0;
  let operation = 0;
  let refreshSequence = 0;

  async function refresh(id: string, root: string, generation: number) {
    const sequence = ++refreshSequence;
    const result = await request<Binding | null>("forge/session", { sessionId: id, projectRoot: root });
    if (generation === scope && sequence === refreshSequence && id === sessionId && root === projectRoot) { binding = result; installation = result?.installation; }
  }
  function resetAction() {
    operation++;
    busy = false;
    preview = null;
    error = "";
  }
  $effect(() => {
    const id = sessionId;
    const root = projectRoot;
    const generation = ++scope;
    binding = null;
    installation = undefined;
    phase = "output";
    file = "";
    diagram = "";
    revision = "";
    resetAction();
    void refresh(id, root, generation).catch(() => {});
    const off = onSessionEvent((message) => {
      if (message.sessionId !== id) return;
      const event = message.event;
      if (event.type === "turn_completed" || event.type === "session_ended" || (event.type === "agent_update" && JSON.stringify(event.payload)?.includes("dev.meltemi/forge-profile"))) {
        void refresh(id, root, generation).catch(() => {});
      }
    });
    return () => { scope++; off(); };
  });

  async function act(action: "capture" | "open" | "editor") {
    const id = sessionId;
    const root = projectRoot;
    const generation = scope;
    const token = ++operation;
    const current = () => generation === scope && token === operation && id === sessionId && root === projectRoot;
    busy = true;
    error = "";
    try {
      const params = { sessionId: id, projectRoot: root, phase };
      if (action === "capture") {
        await request("forge/capture", { ...params, path: file.trim(), diagram: diagram.trim(), revision: revision.trim() ? Number(revision.trim()) : undefined });
        if (current()) { preview = null; await refresh(id, root, generation); }
      } else if (action === "open") {
        const result = await request<{ source: string; preview: string }>("forge/drawing", params);
        if (current()) preview = result;
      } else {
        await invoke("open_diagrams_project", { url: binding?.drawings[phase]?.editorUrl });
      }
    } catch (e) {
      if (current()) error = (e as Partial<DaemonError>).detail ?? (e as Partial<DaemonError>).message ?? String(e);
    } finally { if (current()) busy = false; }
  }
</script>

{#if binding?.profile}
  <details class="forge">
    <summary title={binding.lock}>{binding.profile} · {binding.version}</summary>
    <div class="panel">
      <strong>{$t("forge.drawings")}</strong>
      <small>{binding.harness} · <code>{binding.lock}</code></small>
      <select aria-label={$t("forge.drawings")} bind:value={phase} onchange={resetAction}>
        <option value="input">{$t("forge.input")}</option><option value="output">{$t("forge.output")}</option>
      </select>
      {#if binding.drawings[phase]}
        {@const ref = binding.drawings[phase]!}
        <span>{ref.path} {ref.diagram ?? ""}</span>
        {#if ref.version != null}<small>{$t("forge.historic")} {ref.version}</small>{/if}
        {#if ref.editorUrl}<button class="currentProject" disabled={busy} onclick={() => void act("editor")}>{$t("forge.current")}</button>{/if}
        <button disabled={busy} onclick={() => preview ? (preview = null) : void act("open")}>{$t(preview ? "forge.close" : "forge.open")}</button>
      {/if}
      {#if preview}
        <img src={"data:image/svg+xml;charset=utf-8," + encodeURIComponent(preview.preview)} alt={$t("forge.drawings")} />
        <details><summary>{$t("forge.source")}</summary><pre>{preview.source}</pre></details>
      {/if}
      {#if latestPreview}
        <button onclick={() => {
          if (latestPreview) { file = latestPreview.path; diagram = latestPreview.diagram; revision = String(latestPreview.revision); }
        }}>{$t("forge.usePreview")}</button>
      {/if}
      <label>{$t("forge.file")} <input bind:value={file} /></label>
      <label>{$t("forge.diagramName")} <input bind:value={diagram} /></label>
      <label>{$t("forge.revision")} <input inputmode="numeric" pattern="[0-9]+" bind:value={revision} /></label>
      <button disabled={busy || !file.trim() || !diagram.trim()} onclick={() => void act("capture")}>{$t("forge.capture")}</button>
      {#if error}<p role="alert">{error}</p>{/if}
    </div>
  </details>
{/if}

<style>
  .forge { min-width: 0; font-size: var(--fs-caption); }
  summary { cursor: pointer; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; color: var(--text-muted); }
  .panel { position: absolute; z-index: 4; top: 100%; right: 0; display: grid; gap: .55rem; width: min(24rem, 75vw); max-height: 65vh; overflow: auto; padding: .8rem; color: var(--text); background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius-panel); }
  .panel small, pre { overflow-wrap: anywhere; white-space: pre-wrap; }
  label { display: grid; gap: .15rem; }
  img { width: 100%; max-height: 20rem; object-fit: contain; }
  .currentProject { justify-self: start; }
</style>
