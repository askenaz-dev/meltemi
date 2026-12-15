<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { locale, t } from "../i18n";

  let { surface, onChange }: {
    surface: "desktop" | "mobile";
    onChange: (signedIn: boolean) => void;
  } = $props();

  let available = $state(false);
  let signedIn = $state(false);
  let code = $state("");
  let busy = $state(false);
  let notice = $state("");
  let error = $state("");

  onMount(() => {
    void invoke<boolean | null>(surface + "_account_status").then((ready) => {
      if (ready == null) return;
      available = true;
      signedIn = ready;
      if (surface === "desktop") onChange(ready);
    }).catch((cause) => { error = String(cause); });
  });

  async function perform(action: "start" | "finish" | "logout") {
    busy = true;
    error = "";
    notice = "";
    try {
      if (action === "start") {
        code = await invoke<string>(surface + "_account_start", { lang: $locale });
      } else if (action === "finish") {
        signedIn = await invoke<boolean>(surface + "_account_finish");
        if (signedIn) {
          code = "";
          onChange(true);
        } else {
          notice = $t("remote.account.waiting");
        }
      } else {
        await invoke(surface + "_account_logout");
        code = "";
        signedIn = false;
        onChange(false);
      }
    } catch (cause) {
      error = String(cause);
    } finally {
      busy = false;
    }
  }
</script>

{#if available}
<section aria-labelledby="native-account">
  <h2 id="native-account">{$t("remote.account.title")}</h2>
  <p>{$t("remote.account.hint")}</p>
  {#if error}<p role="alert">{error}</p>{/if}
  {#if notice}<p role="status">{notice}</p>{/if}
  {#if signedIn}
    <p>{$t("remote.account.active")}</p>
    <button disabled={busy} onclick={() => void perform("logout")}>{$t("prefs.signOut")}</button>
  {:else if code}
    <p>{$t("remote.account.compare")} <code>{code}</code></p>
    <button disabled={busy} onclick={() => void perform("finish")}>{$t("remote.account.finish")}</button>
    <button disabled={busy} onclick={() => (code = "")}>{$t("common.cancel")}</button>
  {:else}
    <button disabled={busy} onclick={() => void perform("start")}>{$t("prefs.signIn")}</button>
  {/if}
</section>
{:else if error}
  <p role="alert">{error}</p>
{/if}
