<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import RemoteAccount from "./RemoteAccount.svelte";
  import { onMount } from "svelte";
  import { t } from "../i18n";

  interface Invitation {
    remaining: number;
    size: number;
    pixels: boolean[];
    pending: { id: string; device: string; code: string } | null;
  }

  interface LanStatus {
    address: string | null;
    device: string | null;
    invitation: string | null;
    relay: boolean;
    qr: Invitation | null;
  }

  let status: LanStatus | null = $state(null);
  let address = $state("");
  let device = $state("");
  let publicKey = $state("");
  let busy = $state(false);
  let error = $state("");
  let copied = $state(false);
  let closed = $state(false);
  let signedIn = $state(false);
  let polling = false;
  let revision = 0;

  onMount(() => {
    let alive = true;
    void invoke<LanStatus>("lan_status").then((result) => {
      if (!alive || revision) return;
      status = result;
      if (result.device) device = result.device;
      if (result.address) address = result.address;
    }).catch((cause) => { if (alive) error = String(cause); });
    void invoke<string | null>("lan_address_suggest").then((suggestion) => {
      if (alive && !address && suggestion) address = suggestion;
    }).catch(() => {});
    const timer = window.setInterval(async () => {
      if (!status?.qr || busy || polling) return;
      const current = revision;
      polling = true;
      try {
        const latest = await invoke<LanStatus>("lan_status");
        if (alive && current === revision) {
          closed = !latest.qr;
          status = latest;
        }
      } catch (cause) {
        if (alive && current === revision) error = String(cause);
      } finally {
        polling = false;
      }
    }, 500);
    return () => {
      alive = false;
      ++revision;
      window.clearInterval(timer);
      if (status?.qr || busy) void invoke("lan_qr_cancel").catch(() => {});
    };
  });

  async function change(command: string, args: Record<string, unknown> = {}) {
    const current = ++revision;
    busy = true;
    error = "";
    copied = false;
    closed = false;
    try {
      const latest = await invoke<LanStatus>(command, args);
      if (current !== revision) return;
      status = latest;
      if (latest.device) device = latest.device;
      if (latest.address) address = latest.address;
      if (command === "lan_stop") publicKey = "";
    } catch (cause) {
      if (current === revision) error = String(cause);
    } finally {
      if (current === revision) busy = false;
    }
  }

  function drawQr(canvas: HTMLCanvasElement, qr: Invitation) {
    const draw = ({ size, pixels }: Invitation) => {
      const ctx = canvas.getContext("2d");
      if (!ctx || pixels.length !== size * size) return;
      const scale = 6;
      const quiet = 4;
      canvas.width = canvas.height = (size + 2 * quiet) * scale;
      ctx.fillStyle = "#fff";
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.fillStyle = "#000";
      pixels.forEach((dark, i) => {
        if (dark) ctx.fillRect((i % size + quiet) * scale, (Math.floor(i / size) + quiet) * scale, scale, scale);
      });
    };
    draw(qr);
    return { update: draw };
  }
</script>

<section aria-labelledby="lan-title">
  <h2 id="lan-title">{$t("lan.title")}</h2>
  <p>{$t("lan.help")}</p>
  {#if error}<p role="alert">{error}</p>{/if}
  {#if closed}<p role="status">{$t("lan.qr.closed")}</p>{/if}

  {#if status?.qr}
    {#if status.qr.pending}
      <div class="qr-review" role="status">
        <p>{$t("lan.qr.review", { device: status.qr.pending.device })}</p>
        <output class="qr-code">{status.qr.pending.code}</output>
        <p>{$t("lan.qr.compare")}</p>
        {#if status.device}<p>{$t("lan.qr.replace", { device: status.device })}</p>{/if}
      </div>
      <div class="lan-actions">
        <button disabled={busy} onclick={() => void change("lan_qr_decide", { id: status?.qr?.pending?.id, approved: true })}>
          {$t("lan.qr.approve")}
        </button>
        <button disabled={busy} onclick={() => void change("lan_qr_decide", { id: status?.qr?.pending?.id, approved: false })}>
          {$t("lan.qr.reject")}
        </button>
      </div>
    {:else}
      <p>{$t("lan.qr.instructions")}</p>
      <canvas use:drawQr={status.qr} aria-label={$t("lan.qr.title")}>{$t("lan.qr.title")}</canvas>
      <div class="lan-actions">
        <button disabled={busy} onclick={() => void change("lan_qr_cancel")}>{$t("mobile.pair.cancel")}</button>
      </div>
    {/if}
    <p>{$t("lan.qr.remaining", { seconds: status.qr.remaining })}</p>
  {:else}
    <form onsubmit={(event) => { event.preventDefault(); void change("lan_qr_start", { address }); }}>
      {#if !status?.invitation}
        <label>{$t("lan.address")} <input bind:value={address} placeholder="192.168.1.20:6768" required /></label>
      {/if}
      <div class="lan-actions">
        <button type="submit" disabled={busy}>{$t("lan.qr.start")}</button>
      </div>
    </form>
  {/if}

  {#if status?.invitation}
    <p>{status.device} · {status.address}</p>
    <details>
      <summary>{$t("lan.qr.manual")}</summary>
      <label>
        {$t("lan.invitation")}
        <input readonly value={status.invitation} />
      </label>
      <button onclick={async () => {
        try {
          await navigator.clipboard.writeText(status!.invitation!);
          copied = true;
        } catch {
          error = $t("mobile.pair.copyFailed");
        }
      }} disabled={busy}>{$t("mobile.pair.copy")}</button>
      {#if copied}<p role="status">{$t("mobile.pair.copied")}</p>{/if}
    </details>
    <div class="lan-actions">
      <button onclick={() => void change("lan_stop", { revoke: true })} disabled={busy}>{$t("lan.revoke")}</button>
      {#if signedIn || status.relay}
        <button disabled={busy} onclick={() => void change("lan_relay", { enabled: !status?.relay })}>
          {$t(status.relay ? "remote.host.stop" : "remote.host.start")}
        </button>
      {/if}
    </div>
  {:else if !status?.qr}
    <details>
      <summary>{$t("lan.qr.manual")}</summary>
      <form onsubmit={(event) => { event.preventDefault(); void change("lan_start", { address, device, publicKey }); }}>
        <label>{$t("lan.device")} <input bind:value={device} required /></label>
        <label>{$t("lan.key")} <input bind:value={publicKey} required /></label>
        <div class="lan-actions">
          <button type="submit" disabled={busy || !address.trim()}>{$t("lan.authorize")}</button>
        </div>
      </form>
    </details>
  {/if}
</section>
<RemoteAccount surface="desktop" onChange={(ready) => {
  signedIn = ready;
  if (!ready && status?.relay) void change("lan_relay", { enabled: false });
}} />

<style>
  form, label {
    display: grid;
    gap: var(--sp-2);
  }
  .lan-actions, details {
    margin-block: var(--sp-2);
  }
  .lan-actions {
    display: flex;
    gap: var(--sp-2);
    flex-wrap: wrap;
  }
  input {
    min-width: 0;
    width: 100%;
  }
  canvas {
    display: block;
    width: min(100%, 290px);
    height: auto;
    image-rendering: pixelated;
  }
  .qr-code {
    font: 600 1.8rem var(--font-mono, monospace);
    letter-spacing: .15em;
  }
</style>
