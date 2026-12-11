<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import RemoteAccount from "./RemoteAccount.svelte";
  import { onMount } from "svelte";
  import { t } from "../i18n";

  interface LanStatus {
    address: string | null;
    device: string | null;
    invitation: string | null;
    relay: boolean;
  }

  let status: LanStatus | null = $state(null);
  let address = $state("");
  let device = $state("");
  let publicKey = $state("");
  let busy = $state(false);
  let error = $state("");
  let copied = $state(false);
  let signedIn = $state(false);

  onMount(() => {
    void invoke<LanStatus>("lan_status").then((result) => {
      status = result;
      if (result?.device) device = result.device;
    }).catch((cause) => { error = String(cause); });
  });

  async function start() {
    busy = true;
    error = "";
    copied = false;
    try {
      status = await invoke<LanStatus>("lan_start", { address, device, publicKey });
    } catch (cause) {
      error = String(cause);
    } finally {
      busy = false;
    }
  }

  async function remote(enabled: boolean) {
    busy = true;
    error = "";
    try {
      status = await invoke<LanStatus>("lan_relay", { enabled });
    } catch (cause) {
      error = String(cause);
    } finally {
      busy = false;
    }
  }

  async function stop() {
    busy = true;
    error = "";
    copied = false;
    try {
      status = await invoke<LanStatus>("lan_stop", { revoke: true });
      publicKey = "";
    } catch (cause) {
      error = String(cause);
    } finally {
      busy = false;
    }
  }
</script>

<section aria-labelledby="lan-title">
  <h2 id="lan-title">{$t("lan.title")}</h2>
  <p>{$t("lan.help")}</p>
  {#if error}<p role="alert">{error}</p>{/if}
  {#if status?.invitation}
    <p>{status.device} · {status.address}</p>
    <label>
      {$t("lan.invitation")}
      <input readonly value={status.invitation} />
    </label>
    <div class="lan-actions">
      <button onclick={async () => {
        try {
          await navigator.clipboard.writeText(status!.invitation!);
          copied = true;
        } catch {
          error = $t("mobile.pair.copyFailed");
        }
      }} disabled={busy}>{$t("mobile.pair.copy")}</button>
      <button onclick={() => void stop()} disabled={busy}>{$t("lan.revoke")}</button>
    </div>
    {#if copied}<p role="status">{$t("mobile.pair.copied")}</p>{/if}
    {#if signedIn || status.relay}
      <button disabled={busy} onclick={() => void remote(!status!.relay)}>
        {$t(status.relay ? "remote.host.stop" : "remote.host.start")}
      </button>
    {/if}
  {:else}
    <form onsubmit={(event) => { event.preventDefault(); void start(); }}>
      <label>{$t("lan.address")} <input bind:value={address} placeholder="192.168.1.20:6768" required /></label>
      <label>{$t("lan.device")} <input bind:value={device} required /></label>
      <label>{$t("lan.key")} <input bind:value={publicKey} required /></label>
      <button type="submit" disabled={busy}>{$t("lan.authorize")}</button>
    </form>
  {/if}
</section>
<RemoteAccount surface="desktop" onChange={(ready) => {
  signedIn = ready;
  if (!ready && status?.relay) void remote(false);
}} />

<style>
  form, label {
    display: grid;
    gap: var(--sp-2);
    margin-bottom: var(--sp-2);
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
</style>
