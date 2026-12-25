<!-- SPDX-License-Identifier: Apache-2.0 -->
<!--
  The session vocabulary, kept out of both `TabStrip` and the shell: this is the
  only place that knows a tab stands for a session.

  Every tab here stands for a session. The listing is NOT one of them: it is the
  view the strip sits in, and a tab that only took you to the page you were
  already on was a control with nothing to do (sesiones-en-la-barra design D2).
  With no tab in front the strip selects nothing and the listing is on screen.
-->
<script lang="ts">
  import { locale, t } from "../i18n";
  import type { MessageKey } from "../messages";
  import { allSessions } from "../stores";
  import { dayTime } from "../time";
  import { stretches } from "../conversation-store";
  import { rowOf, shownState } from "../conversations";
  import { agentLabelOf, projectName } from "../tree";
  import { NEW_SESSION_TAB, type SessionTab } from "../session-tabs";
  import { groupOf, type GroupState } from "../tab-groups";
  import FullMark from "./FullMark.svelte";
  import StatusBadge from "./StatusBadge.svelte";
  import TabStrip, { type TabItem } from "./TabStrip.svelte";

  let {
    tabs,
    active,
    groups,
    onSelect,
    onClose,
    onToggleGroup,
    onCreateGroup,
    onJoinGroup,
    onLeaveGroup,
  }: {
    tabs: SessionTab[];
    /** `null` means the list is in front. */
    active: string | null;
    groups: GroupState;
    onSelect: (sessionId: string | null) => void;
    onClose: (sessionId: string) => void;
    onToggleGroup: (groupId: string, collapsed: boolean) => void;
    onCreateGroup: (sessionId: string, name: string) => void;
    onJoinGroup: (sessionId: string, groupId: string) => void;
    onLeaveGroup: (sessionId: string) => void;
  } = $props();

  /** The per-tab actions menu, open for one tab at a time. */
  let menuFor: string | null = $state(null);
  let newName = $state("");

  // Resolved against the FULL listing, not the project-scoped one: a tab holding
  // a session from another project must still render its agent and its state
  // rather than going blank after a project switch.
  // A tab holds a conversation, named by any of its stretches
  // (conversacion-que-continua D2).
  const infoOf = $derived((sessionId: string) => rowOf($allSessions, sessionId, $stretches));

  /**
   * Whether the open tabs cross more than one project. Only then does a label
   * spend width saying which project it belongs to: with a single project the
   * navigation already says it (titulo-de-sesion design D6).
   */
  const crossesProjects = $derived(
    new Set(
      tabs
        .map((tab) => infoOf(tab.sessionId)?.projectRoot)
        .filter((root): root is string => Boolean(root)),
    ).size > 1,
  );

  const items: TabItem[] = $derived(
    tabs.map((tab) => {
      // The composer tab: a session that does not exist yet, so it has no
      // agent, no state and no title to derive. It is closable like any other —
      // and closing it with an unsent instruction is what the shell asks about.
      if (tab.sessionId === NEW_SESSION_TAB) {
        return {
          id: tab.sessionId,
          label: $t("nav.open.newSession"),
          closable: true,
        };
      }
      const info = infoOf(tab.sessionId);
      const agent = info ? agentLabelOf(info) : $t("sessions.tabs.gone");
      const group = groupOf(groups, tab.sessionId);
      // The state shows as a glyph inside the tab; its word travels here, so
      // compressing the mark costs the label nothing and the tab still says
      // what it means (design D6).
      const state = info ? $t(("state." + shownState(info)) as MessageKey) : undefined;
      const named = info?.title || (info ? [agent, dayTime(info.startedAt, $locale)].join(" · ") : agent);
      const scope =
        crossesProjects && info?.projectRoot ? projectName(info.projectRoot) : undefined;
      return {
        id: tab.sessionId,
        label: scope ? `${scope} · ${named}` : named,
        state,
        // The full story the label had to shorten, project scope included, so
        // the strip never lies about where a session lives.
        title: info?.projectRoot
          ? `${agent} · ${state} · ${tab.sessionId} · ${info.projectRoot}`
          : `${agent} · ${state ?? ""} · ${tab.sessionId}`,
        closable: true,
        group: group
          ? {
              id: group.id,
              name: group.name,
              color: group.color,
              collapsed: group.collapsed,
              size: group.members.length,
            }
          : undefined,
      };
    }),
  );

  function unreadOf(id: string): number {
    return tabs.find((tab) => tab.sessionId === id)?.unread ?? 0;
  }
</script>

<TabStrip
  {items}
  activeId={active}
  label={$t("sessions.tabs")}
  closeLabel={$t("sessions.tabs.close")}
  scrollLeftLabel={$t("tabs.scrollLeft")}
  scrollRightLabel={$t("tabs.scrollRight")}
  onToggleGroup={(id, collapsed) => onToggleGroup(id, collapsed)}
  collapsedLabel={(g) => $t("tabs.group.collapsed", { name: g.name, n: String(g.size) })}
  onSelect={(id) => onSelect(id)}
  onClose={(id) => onClose(id)}
>
  {#snippet menu(item)}
    {#if item.id !== NEW_SESSION_TAB}
      <button
        class="dots ghost"
        aria-haspopup="menu"
        aria-expanded={menuFor === item.id}
        aria-label={$t("tabs.group.menu")}
        title={$t("tabs.group.menu")}
        onclick={() => ((menuFor = menuFor === item.id ? null : item.id), (newName = ""))}
      >
        ⋯
      </button>
    {/if}
  {/snippet}
  {#snippet mark(item)}
    {@const info = item.id === NEW_SESSION_TAB ? undefined : infoOf(item.id)}
    {#if info}
      <StatusBadge state={shownState(info)} compact />
    {/if}
    {#if info?.mode === "full"}<FullMark size={12} />{/if}
    {#if unreadOf(item.id) > 0}
      <span
        class="pill unread"
        aria-label={$t("sessions.tabs.unread", { n: String(unreadOf(item.id)) })}
      >
        {unreadOf(item.id)}
      </span>
    {/if}
  {/snippet}
</TabStrip>

{#if menuFor}
  {@const target = menuFor}
  <div
    class="scrim"
    role="presentation"
    onclick={() => (menuFor = null)}
    onkeydown={(event) => {
      if (event.key === "Escape") menuFor = null;
    }}
  ></div>
  <div class="menu" role="menu" aria-label={$t("tabs.group.menu")}>
    <form
      class="newGroup"
      onsubmit={(event) => {
        event.preventDefault();
        if (!newName.trim()) return;
        onCreateGroup(target, newName.trim());
        menuFor = null;
      }}
    >
      <input
        bind:value={newName}
        placeholder={$t("tabs.group.newPlaceholder")}
        aria-label={$t("tabs.group.new")}
      />
      <button type="submit" disabled={!newName.trim()}>{$t("tabs.group.new")}</button>
    </form>
    {#each groups.groups as group (group.id)}
      <button
        role="menuitem"
        class="ghost"
        onclick={() => {
          onJoinGroup(target, group.id);
          menuFor = null;
        }}
      >
        {$t("tabs.group.join", { name: group.name })}
      </button>
    {/each}
    {#if groupOf(groups, target)}
      <button
        role="menuitem"
        class="ghost"
        onclick={() => {
          onLeaveGroup(target);
          menuFor = null;
        }}
      >
        {$t("tabs.group.leave")}
      </button>
    {/if}
  </div>
{/if}

<style>
  .dots {
    padding: 0 4px;
    line-height: 1;
    color: var(--text-faint);
  }
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 40;
  }
  .menu {
    position: fixed;
    top: 96px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 41;
    display: grid;
    gap: var(--sp-1);
    min-width: 240px;
    padding: var(--sp-2);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-panel);
    box-shadow: var(--shadow-overlay);
  }
  .menu button {
    justify-content: flex-start;
    font-size: var(--fs-dense);
  }
  .newGroup {
    display: flex;
    gap: var(--sp-1);
  }
  .newGroup input {
    flex: 1;
    min-width: 0;
  }
  .unread {
    /* The count is a number with a name, never a coloured dot alone. */
    background: var(--tint-warn);
    color: var(--surface);
  }
</style>
