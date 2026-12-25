<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import LanSettings from "./LanSettings.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { get } from "svelte/store";
  import { conn, request } from "../daemon";
  import { locale, setLocale, t } from "../i18n";
  import {
    activeProject,
    identity,
    identityGesture,
    machines,
    noticesBlocked,
    notify,
    popupUnplaceable,
    probeMachine,
    pushNotice,
    readNoticesBlocked,
    readPopupPlaceable,
    rehearseOutside,
    refreshIdentity,
    refreshMachines,
    switchMachine,
    type LinkGesture,
  } from "../stores";
  import { orderedMachines, presenceGlyph } from "../identity";
  import { probeLine, withPresence } from "../machines";
  import {
    setNoticeCorner,
    setNoticeLifeChoice,
    setNoticeMedium,
    setNoticeOff,
    setOpenWithTemplate,
    setStoredLocale,
    setTerminalShell,
    setTerminalScreenReader,
    setTheme,
    setReading,
    setUpdatesEnabled,
    setUpdateOnExit,
    uiState,
    type ThemeChoice,
  } from "../ui-state";
  import {
    checkFailed,
    installerChannel,
    checkUpdates,
    checking,
    flow,
    loadUpdates,
    openNotes,
    PIECE_NAME,
    startUpdate,
    updates,
    type UpdateRow,
  } from "../updates";
  import { relativeTime } from "../time";
  import Icon from "../components/Icon.svelte";
  import UpdateResults from "../components/UpdateResults.svelte";
  import Skeleton from "../components/Skeleton.svelte";
  import type { IconName } from "../icons";
  import type { MessageKey } from "../messages";
  import type { NoticeCorner } from "../notice-place";
  import {
    NOTICE_CLASSES,
    NOTICE_CORNERS,
    NOTICE_MEDIA,
    noticeSettings,
    toggledOff,
    type NoticeClass,
    type NoticeMedium,
  } from "../notice-settings";
  import { NOTICE_LIVES } from "../notices";

  const categories = $derived([
    { id: "settings-appearance", label: $t("settings.appearance"), icon: "appearance", group: $t("prefs.general") },
    { id: "settings-account", label: $t("prefs.account"), icon: "account" },
    { id: "settings-notices", label: $t("settings.tabs.notices"), icon: "bell" },
    { id: "settings-tools", label: $t("settings.tabs.tools"), icon: "adjust", group: $t("prefs.workspace") },
    { id: "settings-project", label: $t("settings.tabs.project"), icon: "project" },
    { id: "settings-connections", label: $t("settings.tabs.connections"), icon: "network" },
    { id: "settings-updates", label: $t("settings.updates"), icon: "refresh", group: $t("prefs.system") },
    { id: "settings-about", label: $t("settings.tabs.about"), icon: "info" },
  ] satisfies { id: string; label: string; icon: IconName; group?: string }[]);

  function moveTab(event: KeyboardEvent, index: number) {
    const steps: Record<string, number> = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 };
    const n = categories.length;
    const next = event.key === "Home" ? 0 : event.key === "End" ? n - 1
      : steps[event.key] ? (index + steps[event.key] + n) % n : null;
    if (next === null) return;
    event.preventDefault();
    event.stopPropagation();
    category = categories[next].id;
    document.getElementById("tab-" + category)?.focus();
  }

  async function openAccount(action: "login" | "manage" | "logout") {
    try {
      await invoke("open_meltemi_account", { action, lang: $locale });
    } catch {
      pushNotice($t("prefs.failed"), "danger");
    }
  }

  let {
    category = $bindable("settings-appearance"),
    onFleet,
    onEditFile,
    onGuarded,
  }: {
    category?: string;
    onFleet: () => void;
    onEditFile: (file: string) => void;
    /**
     * Runs `go` once unsaved work has been dealt with. The SAME guard that
     * leaving the editor uses, handed down rather than reimplemented: two
     * guards for one danger is how two behaviours appear for one question
     * (maquinas-remotas design D2).
     */
    onGuarded: (go: () => void) => void;
  } = $props();

  // ---- the notices: where, how long, by which way and which ones ----------
  // (avisos-que-se-van D2, D3, D5, D6). What is chosen rules from the next
  // notice on, and the button below shows one with it.
  const noticeChoice = $derived(noticeSettings($uiState));
  const CORNER_WORD: Record<NoticeCorner, MessageKey> = {
    bottom: "settings.notify.corner.bottom",
    top: "settings.notify.corner.top",
  };
  const MEDIUM_WORD: Record<NoticeMedium, MessageKey> = {
    popup: "settings.notify.medium.popup",
    system: "settings.notify.medium.system",
    none: "settings.notify.medium.none",
  };
  const MEDIUM_HINT: Record<NoticeMedium, MessageKey> = {
    popup: "settings.notify.medium.popup.hint",
    system: "settings.notify.medium.system.hint",
    none: "settings.notify.medium.none.hint",
  };
  const CLASS_WORD: Record<NoticeClass, MessageKey> = {
    waiting: "settings.notify.class.waiting",
    turn: "settings.notify.class.turn",
    failed: "settings.notify.class.failed",
    update: "settings.notify.class.update",
  };
  const BLOCKED_WORD: Record<"denied" | "unavailable", MessageKey> = {
    denied: "settings.notify.blocked.denied",
    unavailable: "settings.notify.blocked.unavailable",
  };

  /**
   * A notice like the one a person waits for the most, with what was just
   * chosen: in the corner, and by the way the app speaks outside its window.
   * A rehearsal is also the moment the system says it will not deliver.
   */
  function tryNotice() {
    const text = $t("settings.notify.sample.text");
    const detail = $t("settings.notify.sample.detail");
    notify({ kind: "waiting", key: "sample", text, detail });
    void rehearseOutside({ title: text, body: detail });
  }

  // Whether the system would deliver, asked when the person comes to look and
  // without asking them for anything.
  $effect(() => {
    if (category === "settings-notices") void readNoticesBlocked();
  });
  // And whether this system lets the app place its own popup at all.
  $effect(() => {
    if (category === "settings-notices") void readPopupPlaceable();
  });

  /**
   * The waiting notice. The command itself is not editable here on purpose: it
   * is user-scope configuration, edited in the user's own file like every other
   * user-scope setting, and a field in this view would suggest the project could
   * carry it (aviso-de-espera-opt-in design D3). What this view does is say
   * whether one is configured and let a person rehearse it, which is the only
   * moment a misconfiguration is visible.
   */
  let noticeConfigured = $state(false);
  let noticeResult: "sent" | "none" | null = $state(null);

  const loadNoticeState = async () => {
    try {
      const state = await invoke<{ configured: boolean }>("notice_state");
      noticeConfigured = state.configured;
    } catch {
      noticeConfigured = false;
    }
  };

  /**
   * The diagnosis (meltemi-doctor): the same report as `meltemi doctor`,
   * composed by the client host and shown here in this surface's language.
   * Copying gives the English text, which is what an issue wants. Nothing is
   * sent anywhere.
   */
  type DoctorStatus = "ok" | "warn" | "fail" | "unchecked";
  type DoctorWords = { title: string; found: string; remedy?: string };
  type DoctorRow = {
    id: string;
    status: DoctorStatus;
    facts: Record<string, string>;
    en: DoctorWords;
    es: DoctorWords;
  };
  type DoctorView = { report: { rows: DoctorRow[] }; text: string; failing: boolean };
  /*
   * Updates (actualizar-desde-el-cliente design D9): the remembered answer on
   * opening, with no request; "Check now" asks, whatever the switch says.
   */
  $effect(() => {
    void loadUpdates();
  });
  const updateRows = $derived($updates?.report.rows ?? []);
  const desktopRow = $derived(updateRows.find(row => row.piece === "desktop"));
  const offered = $derived(updateRows.filter((row) => row.state === "newer" && row.action === "apply"));

  function stateWord(row: UpdateRow): string {
    switch (row.state) {
      case "newer":
        return $t("updates.state.newer", { latest: row.latest ?? "?" });
      case "upToDate":
        return $t("updates.state.upToDate");
      case "unknownVersion":
        return $t("updates.state.unknownVersion");
      default:
        return $t("updates.state.unchecked");
    }
  }

  function actionWord(row: UpdateRow): string | null {
    switch (row.action) {
      case "withBundle":
        return $t("updates.action.withBundle");
      case "fromSource":
        return $t("updates.action.fromSource");
      case "command":
        return row.state === "newer" ? $t("updates.action.command") : null;
      case "releasesPage":
        return row.state === "newer" ? $t("updates.action.releasesPage") : null;
      default:
        return null;
    }
  }

  async function copyCommand(command: string) {
    try {
      await navigator.clipboard.writeText(command);
      pushNotice($t("settings.updates.copied"), "info");
    } catch {
      // The command stays on screen to select by hand.
    }
  }

  let doctor: DoctorView | null = $state(null);
  let doctorRunning = $state(false);
  // A symbol AND a word, never one alone: the word is in the template.
  const doctorGlyph: Record<DoctorStatus, string> = {
    ok: "✓",
    warn: "!",
    fail: "✕",
    unchecked: "○",
  };
  const doctorWord = {
    ok: "settings.doctor.status.ok",
    warn: "settings.doctor.status.warn",
    fail: "settings.doctor.status.fail",
    unchecked: "settings.doctor.status.unchecked",
  } as const;

  const runDoctor = async () => {
    doctorRunning = true;
    try {
      doctor = await invoke<DoctorView>("doctor_report");
    } catch {
      doctor = null;
      pushNotice($t("settings.doctor.failed"), "danger");
    } finally {
      doctorRunning = false;
    }
  };

  const copyDoctor = async () => {
    if (!doctor) return;
    try {
      await navigator.clipboard.writeText(doctor.text);
      pushNotice($t("settings.doctor.copied"), "info");
    } catch {
      pushNotice($t("banner.copyFailed"), "danger");
    }
  };

  const testNotice = async () => {
    noticeResult = null;
    try {
      noticeResult = (await invoke<boolean>("notice_test")) ? "sent" : "none";
    } catch {
      noticeResult = "none";
    }
    await loadNoticeState();
  };

  /**
   * The linking gesture, asked for and never run.
   *
   * This surface has no plugin to launch a process and no reach to any https
   * origin — its CSP is pinned by a test — so "copy it" is not a limitation
   * worked around but the whole design: the user runs it, in their terminal,
   * and signs in with their own provider (identidad-propia design D3).
   */
  let gesture: LinkGesture | null = $state(null);
  let copied = $state(false);

  const loadGesture = async () => {
    try {
      gesture = await identityGesture();
    } catch {
      // No gesture to offer is not an error of this view: the identity block
      // above already says why, with the daemon's own remedy.
      gesture = null;
    }
  };

  $effect(() => {
    // Asked for when the view opens, so the answer is current rather than
    // whatever was true when the window did.
    void refreshIdentity().then(loadGesture);
  });

  async function copyGesture() {
    if (!gesture) return;
    // The platform's own form: the plain reading is the one that breaks when
    // pasted into a shell that quotes differently.
    const text = navigator.userAgent.includes("Windows") ? gesture.powershell : gesture.posix;
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
      pushNotice($t("settings.identity.copied"), "info");
    } catch {
      copied = false;
    }
  }

  /** The result of the last test, per machine. Nothing is remembered longer. */
  let probes: Record<string, string> = $state({});
  let probing: string | null = $state(null);

  $effect(() => {
    void refreshMachines();
  });

  /** The configured machines, with the mesh's presence when it knows them. */
  const shownMachines = $derived(withPresence($machines.machines, $identity));

  async function testMachine(name: string) {
    probing = name;
    try {
      const probe = await probeMachine(name);
      probes = {
        ...probes,
        [name]: probeLine(probe, {
          answered: $t("settings.machines.answered"),
          failed: $t("settings.machines.failed"),
        }),
      };
    } catch (raw) {
      const e = raw as { message?: string };
      probes = {
        ...probes,
        [name]: `${$t("settings.machines.failed")}: ${e?.message ?? String(raw)}`,
      };
    } finally {
      probing = null;
    }
  }

  function useMachine(name: string) {
    // The guard first, always: the tabs of the machine being left point at
    // another daemon's sessions.
    onGuarded(() => {
      void switchMachine(name)
        .then((switched) =>
          pushNotice($t("settings.machines.switched", { name: switched }), "info"),
        )
        .catch((raw) => {
          const e = raw as { message?: string };
          pushNotice(`${$t("common.error")}: ${e?.message ?? String(raw)}`, "danger");
        });
    });
  }

  const THEMES: ThemeChoice[] = ["system", "light", "dark"];

  let template = $state("");
  let config: { file: string; content: string }[] = $state([]);
  let loadingConfig = $state(true);

  // A theme or locale change must not replace an unsaved tool template.
  const savedTemplate = $derived($uiState.openWithTemplate ?? "");
  $effect(() => {
    template = savedTemplate;
  });

  $effect(() => {
    void loadNoticeState();
  });

  // The project's effective configuration, read-only, with a jump to edit it
  // through the traceable editor.
  $effect(() => {
    const root = $activeProject;
    let stale = false;
    config = [];
    loadingConfig = true;
    if (!root) {
      loadingConfig = false;
      return;
    }
    const wanted = [".meltemi/config.toml", ".meltemi/permissions.toml"];
    void Promise.all(
      wanted.map(async (file) => {
        try {
          const read = await import("../editor/files").then((m) => m.readFile(root, file));
          return { file, content: read.content };
        } catch {
          return { file, content: "" };
        }
      }),
    ).then((entries) => {
      if (stale) return;
      config = entries;
      loadingConfig = false;
    });
    return () => { stale = true; };
  });

  // The panel's terminal (terminal-en-el-panel D4): the program it opens, the
  // person's alone. The host says which one the platform would open.
  let terminalShell = $state("");
  let defaultShell = $state("");
  const savedShell = $derived($uiState.terminalShell ?? "");
  $effect(() => {
    terminalShell = savedShell;
  });
  $effect(() => {
    if (category !== "settings-tools" || defaultShell) return;
    void invoke<{ defaultShell: string }>("plugin:terminal|info")
      .then((info) => (defaultShell = info?.defaultShell ?? ""))
      .catch(() => {});
  });

  function saveShell() {
    setTerminalShell(terminalShell);
    pushNotice($t("settings.terminal.saved"), "info");
  }

  function resetShell() {
    terminalShell = "";
    setTerminalShell(null);
    pushNotice($t("settings.terminal.resetDone"), "info");
  }

  function saveTemplate() {
    setOpenWithTemplate(template);
    pushNotice($t("settings.openWith.saved"), "info");
  }

  function pickLocale(next: "es" | "en") {
    setLocale(next);
    setStoredLocale(next);
  }

  async function projectContext() {
    const root = get(activeProject);
    if (!root) return;
    try {
      await request("context/project", { projectRoot: root });
      pushNotice($t("settings.project.projected"), "info");
    } catch (raw) {
      const e = raw as { message?: string };
      pushNotice(`${$t("common.error")}: ${e?.message ?? String(raw)}`, "danger");
    }
  }
</script>

<div class="settings">
  <select class="categoryPicker" aria-label={$t("settings.tabs.label")} bind:value={category}>
    {#each categories as tab (tab.id)}<option value={tab.id}>{tab.label}</option>{/each}
  </select>
  <div class="settingsNavigation" role="tablist" aria-orientation="vertical" aria-label={$t("settings.tabs.label")}>
    {#each categories as tab, i (tab.id)}
      {#if tab.group}<span class="groupLabel" aria-hidden="true">{tab.group}</span>{/if}
      <button class="ghost category" id={"tab-" + tab.id} role="tab"
        aria-controls={"panel-" + tab.id} aria-selected={category === tab.id}
        tabindex={category === tab.id ? 0 : -1} onclick={() => category = tab.id}
        onkeydown={event => moveTab(event, i)}>
        <Icon name={tab.icon} size={17} />{tab.label}
      </button>
    {/each}
  </div>
  <!-- Keep each panel mounted: changing categories neither saves a draft nor
       clears a diagnosis, a probe or a panel's scroll position. -->
  <div
    class="settingsPanel"
    role="tabpanel"
    id="panel-settings-appearance"
    aria-labelledby="tab-settings-appearance"
    tabindex="0"
    hidden={category !== "settings-appearance"}
  >
    <section aria-labelledby="appearance">
      <h2 id="appearance">{$t("settings.appearance")}</h2>
      <p class="hint">{$t("prefs.appearance")}</p>
      <div class="themeBlock">
        <strong>{$t("settings.theme")}</strong>
        <p class="hint">{$t("prefs.themeHint")}</p>
        <div class="themes" role="group" aria-label={$t("settings.theme")}>
          {#each THEMES as choice (choice)}
            {@const chosen = ($uiState.theme ?? "system") === choice}
            <button class="theme" class:sel={chosen} aria-pressed={chosen} onclick={() => setTheme(choice)}>
              <span class="preview" data-choice={choice} aria-hidden="true">
                {#each choice === "system" ? ["light", "dark"] : [choice] as mode}
                  <span class="window" class:night={mode === "dark"}>
                    <span class="miniRail"><i></i><i></i><i></i><i></i></span>
                    <span class="miniMain"><i></i><i></i><i></i><i></i></span>
                  </span>
                {/each}
              </span>
              <span class="themeName">{$t(("settings.theme." + choice) as never)}
                <span class="radio">{#if chosen}<Icon name="check" size={12}/>{/if}</span>
              </span>
            </button>
          {/each}
        </div>
      </div>
      <div class="preference">
        <div><strong>{$t("common.language")}</strong><p class="hint">{$t("prefs.languageHint")}</p></div>
        <div class="choices" role="group" aria-label={$t("common.language")}>
          {#each ["es", "en"] as lang}
            <button aria-pressed={$locale === lang} class:sel={$locale === lang} onclick={() => pickLocale(lang === "es" ? "es" : "en")}>
              {$t(lang === "es" ? "prefs.es" : "prefs.en")}
            </button>
          {/each}
        </div>
      </div>
      <div class="preference">
        <div><strong>{$t("prefs.scale")}</strong><p class="hint">{$t("prefs.scaleHint")}</p></div>
        <div class="choices" role="group" aria-label={$t("prefs.scale")}>
          {#each [100,110,120] as scale}
            {@const chosen = ($uiState.textScale ?? 100) === scale}
            <button aria-pressed={chosen} class:sel={chosen} onclick={() => setReading(scale, $uiState.compact)}>{scale}%</button>
          {/each}
        </div>
      </div>
      <div class="preference">
        <div><strong>{$t("prefs.density")}</strong><p class="hint">{$t("prefs.densityHint")}</p></div>
        <div class="choices" role="group" aria-label={$t("prefs.density")}>
          {#each [false,true] as compact}
            <button aria-pressed={$uiState.compact === compact} class:sel={$uiState.compact === compact}
              onclick={() => setReading($uiState.textScale ?? 100, compact)}>
              {$t(compact ? "prefs.compact" : "prefs.standard")}
            </button>
          {/each}
        </div>
      </div>
    </section>
  </div>
  <div class="settingsPanel" role="tabpanel" id="panel-settings-account"
    aria-labelledby="tab-settings-account" tabindex="0" hidden={category !== "settings-account"}>
    <section aria-labelledby="account">
      <h2 id="account">{$t("prefs.account")}</h2>
      <p class="hint">{$t("prefs.webHint")}</p>
      <div class="accountEntry">
        <span class="accountIcon"><Icon name="account" size={24}/></span>
        <div><strong>{$t("prefs.access")}</strong><p class="hint">{"id.meltemi.dev"}</p></div>
        <div class="actions accountActions">
        <button class="primary" onclick={() => openAccount("login")}>{$t("prefs.signIn")}<Icon name="external" size={15}/></button>
        </div>
      </div>
      <div class="actions accountActions">
        <button onclick={() => openAccount("manage")}>{$t("prefs.manage")}<Icon name="external" size={15}/></button>
        <button class="ghost" onclick={() => openAccount("logout")}>{$t("prefs.signOut")}<Icon name="external" size={15}/></button>
      </div>
      <p class="hint local"><Icon name="permissions" size={16}/>{$t("prefs.local")}</p>
    </section>
    <section aria-labelledby="agentAccounts">
      <h2 id="agentAccounts">{$t("prefs.agents")}</h2>
      <p class="hint">{$t("prefs.agentsHint")}</p>
      <button onclick={onFleet}><Icon name="fleet"/>{$t("prefs.fleet")}</button>
    </section>
  </div>
  <div class="settingsPanel" role="tabpanel" id="panel-settings-notices"
    aria-labelledby="tab-settings-notices" tabindex="0" hidden={category !== "settings-notices"}>
    <section aria-labelledby="notify">
      <h2 id="notify">{$t("notices.title")}</h2>
      <p class="hint">{$t("settings.notify.hint")}</p>
      <div class="preference">
        <div><strong>{$t("settings.notify.corner")}</strong><p class="hint">{$t("settings.notify.corner.hint")}</p></div>
        <div class="choices" role="group" aria-label={$t("settings.notify.corner")}>
          {#each NOTICE_CORNERS as corner (corner)}
            <button aria-pressed={noticeChoice.corner === corner} class:sel={noticeChoice.corner === corner}
              onclick={() => setNoticeCorner(corner)}>{$t(CORNER_WORD[corner])}</button>
          {/each}
        </div>
      </div>
      <div class="preference">
        <div><strong>{$t("settings.notify.life")}</strong><p class="hint">{$t("settings.notify.life.hint")}</p></div>
        <div class="choices" role="group" aria-label={$t("settings.notify.life")}>
          {#each NOTICE_LIVES as seconds (seconds)}
            <button aria-pressed={noticeChoice.life === seconds} class:sel={noticeChoice.life === seconds}
              onclick={() => setNoticeLifeChoice(seconds)}>
              {seconds === 0 ? $t("settings.notify.life.none") : $t("settings.notify.life.seconds", { n: seconds })}
            </button>
          {/each}
        </div>
      </div>
      <div class="preference">
        <div>
          <strong>{$t("settings.notify.medium")}</strong>
          <p class="hint">{$t(MEDIUM_HINT[noticeChoice.medium])}</p>
        </div>
        <div class="choices" role="group" aria-label={$t("settings.notify.medium")}>
          {#each NOTICE_MEDIA as medium (medium)}
            <button aria-pressed={noticeChoice.medium === medium} class:sel={noticeChoice.medium === medium}
              onclick={() => setNoticeMedium(medium)}>{$t(MEDIUM_WORD[medium])}</button>
          {/each}
        </div>
      </div>
      <!-- Where the system places every window itself, the app has no popup to
           offer: it says so, and that the system's notification stands in. -->
      {#if noticeChoice.medium === "popup" && $popupUnplaceable}
        <p class="hint warn" role="status">{$t("settings.notify.popup.unplaceable")}</p>
      {/if}
      <!-- Silence is declared with its remedy, never faked: the system said it
           will not deliver, and the person reads it where they choose the way. -->
      {#if $noticesBlocked}
        <p class="hint warn" role="status">{$t(BLOCKED_WORD[$noticesBlocked])}</p>
      {/if}
      <div class="noticeClasses" role="group" aria-labelledby="notify-classes">
        <strong id="notify-classes">{$t("settings.notify.classes")}</strong>
        {#each NOTICE_CLASSES as cls (cls)}
          <label class="switch">
            <input
              type="checkbox"
              checked={!noticeChoice.off.has(cls)}
              onchange={(event) => setNoticeOff(toggledOff(noticeChoice.off, cls, event.currentTarget.checked))}
            />
            {$t(CLASS_WORD[cls])}
          </label>
          {#if cls === "waiting"}
            <p class="hint">{$t("settings.notify.class.waiting.hint")}</p>
          {/if}
        {/each}
      </div>
      <div class="actions">
        <button onclick={tryNotice}>{$t("settings.notify.test")}</button>
      </div>
      <p class="hint">{$t("settings.notify.test.hint")}</p>
    </section>
  </div>
  <div
    class="settingsPanel"
    role="tabpanel"
    id="panel-settings-tools"
    aria-labelledby="tab-settings-tools"
    tabindex="0"
    hidden={category !== "settings-tools"}
  >
    <section aria-labelledby="editor">
      <h2 id="editor">{$t("settings.editor")}</h2>
      <div class="row">
        <span class="label">{$t("settings.openWith")}</span>
        <div class="inline">
          <input
            bind:value={template}
            placeholder={$t("settings.openWith.example")}
            aria-label={$t("settings.openWith")}
          />
          <button onclick={saveTemplate}>{$t("common.save")}</button>
        </div>
      </div>
      <p class="hint">{$t("settings.openWith.hint")}</p>
    </section>
    <section aria-labelledby="terminalSettings">
      <h2 id="terminalSettings">{$t("settings.terminal")}</h2>
      <div class="row">
        <span class="label">{$t("settings.terminal.shell")}</span>
        <div class="inline">
          <input
            bind:value={terminalShell}
            placeholder={defaultShell}
            aria-label={$t("settings.terminal.shell")}
            spellcheck="false"
          />
          <button onclick={saveShell}>{$t("common.save")}</button>
          <button onclick={resetShell} disabled={!savedShell}>{$t("settings.terminal.reset")}</button>
        </div>
      </div>
      <p class="hint">
        {savedShell ? $t("settings.terminal.chosen") : $t("settings.terminal.default", { shell: defaultShell })}
      </p>
      <p class="hint">{$t("settings.terminal.hint")}</p>
      <label class="row check">
        <input
          type="checkbox"
          checked={$uiState.terminalScreenReader}
          onchange={(event) => setTerminalScreenReader(event.currentTarget.checked)}
        />
        <span>{$t("settings.terminal.screenReader")}</span>
      </label>
      <p class="hint">{$t("settings.terminal.screenReader.hint")}</p>
    </section>
    <section aria-labelledby="notices">
      <h2 id="notices">{$t("settings.notices")}</h2>
      <div class="row">
        <span class="label">{$t("settings.notices.onWaiting")}</span>
        <div class="inline">
          <span class="mono">
            {noticeConfigured ? $t("settings.notices.on") : $t("settings.notices.off")}
          </span>
          <button onclick={testNotice} disabled={!noticeConfigured}>
            {$t("settings.notices.test")}
          </button>
        </div>
      </div>
      {#if noticeResult === "sent"}
        <p class="hint">{$t("settings.notices.sent")}</p>
      {:else if noticeResult === "none"}
        <p class="hint warn">{$t("settings.notices.failed")}</p>
      {/if}
      <p class="hint">{$t("settings.notices.hint")}</p>
    </section>
  </div>
  <div
    class="settingsPanel"
    role="tabpanel"
    id="panel-settings-project"
    aria-labelledby="tab-settings-project"
    tabindex="0"
    hidden={category !== "settings-project"}
  >
    <section aria-labelledby="project">
      <h2 id="project">{$t("settings.project")}</h2>
      {#if !$activeProject}
        <p class="hint">{$t("settings.project.none")}</p>
      {:else}
        <p class="hint mono break">{$activeProject}</p>
        {#if loadingConfig}
          <Skeleton rows={3} />
        {:else}
          {#each config as entry (entry.file)}
            <div class="configBlock">
              <div class="configHead">
                <code>{entry.file}</code>
                <button class="ghost" onclick={() => onEditFile(entry.file)}>
                  <Icon name="editor" size={14} />
                  {$t("settings.project.edit")}
                </button>
              </div>
              {#if entry.content.trim() === ""}
                <p class="hint">{$t("settings.project.missing")}</p>
              {:else}
                <pre>{entry.content}</pre>
              {/if}
            </div>
          {/each}
        {/if}
        <button onclick={() => void projectContext()}>{$t("settings.project.project")}</button>
      {/if}
    </section>
  </div>
  <div
    class="settingsPanel"
    role="tabpanel"
    id="panel-settings-connections"
    aria-labelledby="tab-settings-connections"
    tabindex="0"
    hidden={category !== "settings-connections"}
  >
    <LanSettings />
    <section aria-labelledby="machines">
      <h2 id="machines">{$t("settings.machines")}</h2>
      <p class="hint">{$t("settings.machines.hint")}</p>
      {#if $machines.machines.length === 0}
        <p class="hint">{$t("settings.machines.none")}</p>
      {:else}
        <ul class="endpoints">
          {#each shownMachines as machine (machine.name)}
            <li>
              <span class="presence" class:on={machine.active} aria-hidden="true"
                >{machine.active ? "●" : "○"}</span
              >
              <span class="name">{machine.name}</span>
              {#if machine.active}
                <span class="word">({$t("settings.machines.here")})</span>
              {/if}
              <span class="hint mono">{machine.via ?? machine.configured}</span>
              {#if machine.presence}
                <!-- The mesh's presence, which is NOT a promise about a daemon:
                     that is learned by testing or by connecting. -->
                <span class="hint"
                  >{machine.presence === "online"
                    ? $t("settings.machines.online")
                    : $t("settings.machines.offline")}</span
                >
              {/if}
              <span class="grow"></span>
              <button onclick={() => void testMachine(machine.name)} disabled={probing !== null}>
                {probing === machine.name
                  ? $t("settings.machines.testing")
                  : $t("settings.machines.test")}
              </button>
              {#if !machine.active}
                <button onclick={() => useMachine(machine.name)}>
                  {$t("settings.machines.use")}
                </button>
              {/if}
            </li>
            {#if probes[machine.name]}
              <li class="hint probe">{probes[machine.name]}</li>
            {/if}
          {/each}
        </ul>
      {/if}
      {#each $machines.diagnostics as said (said)}
        <p class="hint mono">{said}</p>
      {/each}
    </section>
    <section aria-labelledby="identity">
      <h2 id="identity">{$t("settings.identity")}</h2>
      <!-- Whose identity this is, said where it is read: nobody may take this
           section for a Meltemi account, because there are none (design D7). -->
      <p class="hint">{$t("settings.identity.whose")}</p>
      {#if $identity === null}
        <p class="hint">{$t("settings.identity.notConfigured")}</p>
      {:else if !$identity.available}
        <p>
          {$identity.reason === "client_missing"
            ? $t("settings.identity.clientMissing")
            : $identity.reason === "not_linked"
              ? $t("settings.identity.notLinked")
              : $t("settings.identity.notConfigured")}
        </p>
        {#if $identity.remedy}
          <p class="hint mono">{$identity.remedy}</p>
        {/if}
      {:else}
        {#if $identity.user}
          <p class="who">{$identity.user}</p>
        {/if}
        {#if $identity.provider}
          <div class="row">
            <span class="label">{$t("settings.identity.provider")}</span>
            <span class="mono">{$identity.provider}</span>
          </div>
        {/if}
        {#if $identity.this}
          <div class="row">
            <span class="label">{$t("settings.identity.this")}</span>
            <span class="mono">{$identity.this}</span>
          </div>
        {/if}
        {#if $identity.machines.length > 0}
          <h3>{$t("settings.identity.machines")}</h3>
          <ul class="machines">
            {#each orderedMachines($identity.machines) as machine (machine.name)}
              <li>
                <!-- Symbol AND word, never either alone and never colour alone:
                     the same rule the terminal follows with its ASCII twin. -->
                <span
                  class="presence"
                  class:on={machine.presence === "online"}
                  aria-hidden="true">{presenceGlyph(machine.presence)}</span
                >
                <span class="name">{machine.name}</span>
                <span class="word"
                  >{machine.presence === "online"
                    ? $t("settings.identity.online")
                    : $t("settings.identity.offline")}</span
                >
                {#if machine.system}<span class="hint">{machine.system}</span>{/if}
                {#if machine.lastSeen}
                  <span class="hint">{$t("settings.identity.lastSeen", { at: machine.lastSeen })}</span>
                {/if}
                {#if machine.thisMachine}
                  <span class="hint">({$t("settings.identity.thisMachine")})</span>
                {/if}
              </li>
            {/each}
          </ul>
        {/if}
      {/if}
      {#if gesture}
        <h3>{$t("settings.identity.gesture")}</h3>
        <pre class="gesture">{navigator.userAgent.includes("Windows")
            ? gesture.powershell
            : gesture.posix}</pre>
        <p class="hint">{$t("settings.identity.gesture.hint")}</p>
        {#if gesture.loginServer}
          <div class="row">
            <span class="label">{$t("settings.identity.loginServer")}</span>
            <span class="mono">{gesture.loginServer}</span>
          </div>
        {/if}
        <div class="actions">
          <button onclick={() => void copyGesture()}>
            <Icon name={copied ? "check" : "copy"} size={14} />
            {$t("settings.identity.copy")}
          </button>
          <button onclick={() => void refreshIdentity().then(loadGesture)}>
            <Icon name="refresh" size={14} />
            {$t("settings.identity.reread")}
          </button>
        </div>
      {/if}
    </section>
  </div>
  <div class="settingsPanel" role="tabpanel" id="panel-settings-updates" aria-labelledby="tab-settings-updates"
    tabindex="0" hidden={category !== "settings-updates"}>
    <section aria-labelledby="updates-heading">
      <h2 id="updates-heading">{$t("settings.updates")}</h2>
      <p class="hint">{$t("settings.updates.hint")}</p>
      <label class="switch">
        <input
          type="checkbox"
          checked={$uiState.updatesEnabled !== false && !$updates?.configOff}
          disabled={!!$updates?.configOff}
          onchange={(event) => setUpdatesEnabled(event.currentTarget.checked)}
        />
        {$t("desk.auto")}
      </label>
      {#if installerChannel(desktopRow)}
        <label class="switch">
          <input type="checkbox" checked={$uiState.updateOnExit && $uiState.updatesEnabled && !$updates?.configOff}
            disabled={!$uiState.updatesEnabled || !!$updates?.configOff}
            onchange={e => setUpdateOnExit(e.currentTarget.checked)}/>
          {$t("desk.exitUpdate")}
        </label>
        <p class="hint">{$t("desk.exitHint")}</p>
      {:else if desktopRow}
        <p class="hint distribution">{$t(desktopRow.action === "withBundle" || desktopRow.channel === "forgeBundle" ? "desk.bundle" : "desk.manual")}</p>
      {/if}
      {#if $updates?.configOff}
        <p class="hint">{$t("settings.updates.configOff")}</p>
      {/if}
      <div class="row">
        <button onclick={() => void checkUpdates(true)} disabled={$checking}>
          {$checking ? $t("settings.updates.checking") : $t("settings.updates.check")}
        </button>
        {#if offered.length > 0}
          <button onclick={() => startUpdate(offered.map((row) => row.piece))} disabled={$flow.step === "running"}>
            {$t("updates.apply")}
          </button>
        {/if}
      </div>
      <p class="hint">
        {$updates?.report.checkedAt
          ? $t("settings.updates.checkedAt", {
              when: relativeTime(new Date($updates.report.checkedAt * 1000).toISOString(), $locale),
            })
          : $t("settings.updates.never")}
      </p>
      {#if $checkFailed}
        <p class="hint" role="status">{$t("settings.updates.checkFailed")}</p>
      {/if}
      <UpdateResults />
      {#if $updates && updateRows.length === 0}
        <p class="hint">{$t("settings.updates.none")}</p>
      {/if}
      <ul class="updates">
        {#each updateRows as row (row.piece)}
          {@const action = actionWord(row)}
          <!-- A build from source and a piece of a Forge bundle are never
               offered, so they say how they update instead of what is out. -->
          {@const offered = row.action !== "fromSource" && row.action !== "withBundle"}
          <li class:warn={offered && row.state === "newer"}>
            <span class="what">
              {$t(PIECE_NAME[row.piece])}
              <span class="mono">{row.installed ?? "?"}</span>
            </span>
            {#if offered}
              <span class="word">{stateWord(row)}</span>
            {/if}
            {#if offered && row.state === "newer" && row.notes}
              <button class="link" onclick={() => openNotes(row.notes ?? "")}>{$t("updates.notes")}</button>
            {/if}
            {#if action && !(row.piece === "desktop" && row.action === "withBundle")}
              <span class="remedy">{action}</span>
            {/if}
            {#if row.command && row.state === "newer" && (row.action === "command" || row.action === "releasesPage")}
              <code class="remedy mono">{row.command}</code>
              <button class="ghost" aria-label={$t("settings.updates.copy")} onclick={() => void copyCommand(row.command ?? "")}>
                <Icon name="copy" size={14} />
              </button>
            {/if}
          </li>
        {/each}
      </ul>
      <p class="hint">{$t("settings.updates.selfUpdating")}</p>
    </section>
  </div>
  <div
    class="settingsPanel"
    role="tabpanel"
    id="panel-settings-about"
    aria-labelledby="tab-settings-about"
    tabindex="0"
    hidden={category !== "settings-about"}
  >
    <section aria-labelledby="diagnosis">
      <h2 id="diagnosis">{$t("settings.doctor")}</h2>
      <p class="hint">{$t("settings.doctor.hint")}</p>
      <div class="row">
        <button onclick={runDoctor} disabled={doctorRunning}>
          {doctorRunning ? $t("settings.doctor.running") : $t("settings.doctor.run")}
        </button>
        <button class="ghost" onclick={copyDoctor} disabled={!doctor}>
          <Icon name="copy" size={14} />
          {$t("settings.doctor.copy")}
        </button>
      </div>
      {#if doctor}
        <ul class="doctor">
          {#each doctor.report.rows as row (row.id)}
            {@const words = $locale === "es" ? row.es : row.en}
            <li class={row.status}>
              <span class="glyph" aria-hidden="true">{doctorGlyph[row.status]}</span>
              <span class="word">{$t(doctorWord[row.status])}</span>
              <span class="what">{words.title}: {words.found}</span>
              {#if words.remedy}
                <span class="remedy mono">{words.remedy}</span>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    </section>
    <section aria-labelledby="privacy">
      <h2 id="privacy">{$t("settings.privacy")}</h2>
      <ul class="privacy">
        <li>{$t("settings.privacy.noAccounts")}</li>
        <li>{$t("settings.privacy.noNetwork")}</li>
        <li>{$t("settings.privacy.noTelemetry")}</li>
        <li>{$t("settings.privacy.credentials")}</li>
      </ul>
      <p class="hint mono">
        {$conn.state === "connected"
          ? $t("settings.about", { version: $conn.version })
          : $t("settings.about.offline")}
      </p>
    </section>
  </div>
</div>

<style>
  .settings {
    display: grid;
    grid-template-columns: clamp(180px, 18vw, 222px) minmax(0,1fr);
    gap: clamp(24px, 3.4vw, 58px);
    width: min(100%, 1120px);
    margin-inline: auto;
    padding: clamp(22px, 4vh, 52px) clamp(22px, 3vw, 52px) 0;
    height: 100%;
    min-width: 0;
    min-height: 0;
    grid-template-rows: minmax(0,1fr);
  }
  .categoryPicker { display: none; }
  .settingsNavigation {
    display: flex;
    flex-direction: column;
    gap: 3px;
    overflow: auto;
    padding: 4px 14px 24px 4px;
    border-right: 1px solid var(--hair);
  }
  .groupLabel {
    margin: 23px 10px 6px;
    font-size: var(--fs-caption);
    font-weight: 600;
    letter-spacing: .035em;
    color: var(--text-muted);
  }
  .groupLabel:first-child { margin-top: 3px; }
  .category {
    color: var(--text-muted);
    padding: 8px 10px;
    gap: 10px;
    text-align: left;
    line-height: 1.3;
    font-size: var(--fs-body);
    border-radius: 7px;
  }
  .category[aria-selected=true] {
    background: color-mix(in srgb, var(--accent) 13%, transparent);
    color: var(--accent);
    font-weight: 600;
  }
  .settingsPanel {
    display: grid;
    align-content: start;
    grid-template-columns: minmax(0,1fr);
    min-height: 0;
    min-width: 0;
    overflow: auto;
    padding: 4px 10px 36px 4px;
    scrollbar-gutter: stable;
    container-type: inline-size;
  }
  .settingsPanel[hidden] {
    display: none;
  }
  section {
    display: grid;
    grid-template-columns: minmax(0,1fr);
    gap: 12px;
    align-content: start;
    min-width: 0;
  }
  section + section { border-top: 1px solid var(--hair); padding-top: 24px; margin-top: 26px; }
  section > button { justify-self: start; }
  h2 {
    margin: 0;
    letter-spacing: -.023em;
    font-size: 1.47rem;
    line-height: 1.3;
    font-weight: 600;
  }
  section + section h2 { font-size: 1.08rem; }
  h2 + .hint { margin-top: -6px; }
  .settingsPanel strong { font-weight: 600; }
  .settingsPanel strong + .hint { margin-top: 4px; }
  .themeBlock { margin-top: 12px; padding: 20px 0 10px; border-top: 1px solid var(--hair); }
  .themes { display: grid; grid-template-columns: repeat(3, minmax(0,1fr)); gap: clamp(9px, 2.2cqi, 18px); margin-top: 16px; }
  .theme {
    display: grid;
    grid-template-columns: minmax(0,1fr);
    padding: 4px;
    gap: 0;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 11px;
    overflow: hidden;
    font-size: var(--fs-dense);
    font-weight: 500;
  }
  .theme.sel { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  .themeName { display: flex; justify-content: space-between; align-items: center; gap: 4px; padding: 10px 8px 6px; }
  .radio { display: grid; place-items: center; border: 1px solid var(--border); width: 16px; height: 16px; border-radius: 50%; }
  .sel .radio { color: var(--surface); background: var(--accent); border-color: var(--accent); }
  .sel .radio :global(svg) { stroke-width: 3; }
  .preview { display: block; position: relative; height: clamp(74px, 15cqi, 126px); border-radius: 7px; overflow: hidden; }
  .window {
    --mini-bg: #f9fbff; --mini-panel: #e4eaf4; --mini-line: #bdcbe0; --mini-title: #8396af; --mini-accent: #3776e5;
    background: var(--mini-bg); display: grid; grid-template-columns: 29% 1fr;
    position: absolute; inset: 0; border: 1px solid #8297ae35; border-radius: inherit;
  }
  .night { --mini-bg: #141e2f; --mini-panel: #212f46; --mini-line: #394c66; --mini-title: #7187a3; --mini-accent: #66a5ff; }
  .preview[data-choice="system"] .night { clip-path: polygon(60% 0, 100% 0, 100% 100%, 40% 100%); }
  .miniRail { background: var(--mini-panel); }
  .window i { display: block; border-radius: 3px; background: var(--mini-line); width: 66%; height: 5%; margin: 14% auto; }
  .miniRail i:first-child { background: var(--mini-title); width: 37%; margin: 23% 17%; }
  .miniRail i:nth-child(2) { background: var(--mini-accent); height: 8%; }
  .miniMain i { margin: 6% 12%; width: 75%; }
  .miniMain i:first-child { width: 34%; height: 7%; margin-top: 11%; background: var(--mini-title); }
  .miniMain i:nth-child(2) { height: 29%; background: var(--mini-panel); }
  .miniMain i:last-child { width: 46%; }
  .preference { padding: 17px 0; display: flex; align-items: center; justify-content: space-between; gap: 14px; border-top: 1px solid var(--hair); }
  .preference + .preference { margin-top: -12px; }
  .accountEntry { display: flex; flex-wrap: wrap; align-items: center; gap: 14px; margin-top: 10px; padding: 18px; border-radius: 12px; border: 1px solid var(--hair); background: var(--surface); }
  .accountEntry .actions { margin-left: auto; }
  .accountIcon { color: var(--accent); background: color-mix(in srgb, currentColor 12%, transparent); border-radius: 50%; width: 44px; height: 44px; display: grid; place-items: center; }
  .accountActions { margin-block: 4px; }
  .switch input { accent-color: var(--accent); width: 16px; height: 16px; flex-shrink: 0; }
  .noticeClasses { display: grid; gap: var(--sp-2); padding: 17px 0; border-top: 1px solid var(--hair); }
  .updates li + li { padding-top: 10px; border-top: 1px solid var(--hair); }
  .updates .what { margin-right: auto; }
  .updates .what .mono { color: var(--text-muted); margin-left: 6px; font-weight: 400; }
  .local { display: flex; gap: 8px; align-items: start; }
  .local :global(svg) { margin-top: 2px; color: var(--accent); }
  @container (max-width: 540px) {
    .preference { align-items: start; flex-direction: column; gap: 10px; padding: 14px 0; }
    .themeName { padding: 8px 4px 4px; }
  }
  @media (max-width: 1040px) {
    .settings { grid-template-columns: minmax(0,1fr); grid-template-rows: auto minmax(0,1fr); padding: 12px 16px 0; gap: 14px; }
    .settingsNavigation { display: none; }
    .categoryPicker { display: block; width: 100%; min-height: 38px; background: var(--surface); color: var(--text); border: 1px solid var(--border); padding: 6px 12px; }
  }
  @container (max-width: 375px) {
    .themes { grid-template-columns: 1fr; }
    .theme { grid-template-columns: 35% 1fr; }
    .preview { height: 52px; }
  }
  .row {
    display: flex;
    align-items: center;
    gap: var(--sp-3);
    flex-wrap: wrap;
  }
  .doctor {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: var(--sp-1);
    font-size: var(--fs-dense);
  }
  .doctor li {
    display: grid;
    grid-template-columns: 1.2em 7em 1fr;
    gap: var(--sp-2);
    align-items: baseline;
  }
  .doctor .remedy {
    grid-column: 3;
    color: var(--text-muted);
  }
  .doctor .fail .glyph,
  .doctor .fail .word {
    color: var(--danger);
  }
  .doctor .warn .glyph,
  .doctor .warn .word {
    color: var(--warn);
  }
  .switch {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
  }
  .updates {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: var(--sp-2);
  }
  .updates li {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--sp-2);
    min-width: 0;
  }
  .updates .what {
    font-weight: 600;
  }
  .updates .word {
    color: var(--text-muted);
  }
  .updates .warn .word {
    color: var(--warn);
  }
  .updates .remedy {
    overflow-wrap: anywhere;
  }
  .doctor .what {
    overflow-wrap: anywhere;
  }
  .label {
    min-width: 120px;
    color: var(--text-muted);
    font-size: var(--fs-dense);
  }
  .choices {
    display: flex;
    gap: 2px;
    flex: none;
    background: var(--panel);
    border: 1px solid var(--hair);
    border-radius: 8px;
    padding: 3px;
    max-width: 100%;
    flex-wrap: wrap;
  }
  .choices button { border: 1px solid transparent; background: transparent; color: var(--text-muted); font-size: var(--fs-dense); padding: 5px 12px; }
  .choices .sel { border-color: var(--border); color: var(--text); background: var(--surface-2); font-weight: 600; }
  .inline {
    display: flex;
    gap: var(--sp-2);
    flex: 1;
    min-width: min(260px, 100%);
    max-width: 100%;
    flex-wrap: wrap;
  }
  .inline input {
    flex: 1;
    min-width: 0;
    font-family: var(--font-mono);
    font-size: var(--fs-dense);
  }
  .hint {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-dense);
  }
  .break {
    overflow-wrap: anywhere;
  }
  .configBlock {
    border: 1px solid var(--hair);
    border-radius: var(--radius-panel);
    overflow: hidden;
  }
  .configHead {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--sp-2);
    flex-wrap: wrap;
    padding: var(--sp-2) var(--sp-3);
    background: var(--surface-2);
    border-bottom: 1px solid var(--hair);
  }
  code {
    font-family: var(--font-mono);
    font-size: var(--fs-dense);
  }
  pre {
    margin: 0;
    padding: var(--sp-3);
    overflow: auto;
    max-height: 200px;
    font-family: var(--font-mono);
    font-size: var(--fs-dense);
    background: var(--surface);
  }
  .endpoints li {
    display: flex;
    align-items: baseline;
    gap: var(--sp-2);
    flex-wrap: wrap;
    overflow-wrap: anywhere;
  }
  .endpoints .grow {
    flex: 1;
  }
  .endpoints .probe {
    font-family: var(--font-mono);
  }
  .machines,
  .endpoints {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 2px;
  }
  .machines li {
    display: flex;
    align-items: baseline;
    gap: var(--sp-2);
    flex-wrap: wrap;
    overflow-wrap: anywhere;
    font-size: var(--fs-caption);
  }
  .machines .name {
    font-family: var(--font-mono);
  }
  /* Colour is added to the symbol, never the thing that carries the meaning:
     the glyph differs in shape and the word is always beside it. */
  .presence {
    color: var(--text-faint);
  }
  .presence.on {
    color: var(--ok);
  }
  .who {
    margin: 0;
    font-weight: 500;
  }
  .gesture {
    margin: 0;
    padding: var(--sp-2);
    background: var(--surface-2);
    border: 1px solid var(--hair);
    border-radius: var(--radius-control);
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
    white-space: pre-wrap;
    word-break: break-all;
  }
  .actions {
    display: flex;
    gap: var(--sp-2);
    flex-wrap: wrap;
  }
  h3 {
    margin: var(--sp-2) 0 0;
    font-size: var(--fs-caption);
    font-weight: 500;
    color: var(--text-muted);
  }
  .privacy {
    margin: 0;
    padding-left: 1.2em;
    display: grid;
    gap: var(--sp-1);
    color: var(--text-muted);
    font-size: var(--fs-dense);
  }
  @media (max-width: 640px), (pointer: coarse) {
    .settings :global(button),
    .settings input {
      min-height: var(--touch-min);
    }
    .settings :global(button) {
      min-width: var(--touch-min);
    }
    .doctor li {
      grid-template-columns: 1.2em 1fr;
    }
    .doctor .what,
    .doctor .remedy {
      grid-column: 2;
    }
  }
</style>
