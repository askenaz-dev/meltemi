// SPDX-License-Identifier: Apache-2.0
// Shared view-model stores fed by the daemon bridge: sessions, permissions,
// fleet, project scope and persistent notices (signal discipline: nothing is
// dismissed silently).

import { get, writable } from "svelte/store";
import { invoke } from "@tauri-apps/api/core";
import { conn, onIncoming, request } from "./daemon";
// Imported, not only re-exported below: `export … from` creates no local
// binding, so the push handlers in this module need the name in scope.
import {
  amendNotice,
  notify,
  outside,
  pushNotice,
  visitSession,
  withdrawNotice,
  type Notice,
  type NoticeKind,
  type NoticeTarget,
} from "./notices";
import { popupSheet } from "./popup-sheet";
import { locale, t } from "./i18n";
import { isLive, keepUnchanged } from "./session-state";
import { setActiveProject, uiState } from "./ui-state";
import { classOn, noticeSettings, type NoticeClass } from "./notice-settings";
import {
  decide,
  sessionMoment,
  waitingBySession,
  waitingTransitions,
  windowTitle,
  type Announced,
  type Moment,
  type Reason,
} from "./attention";
import { agentNameOf, projectName } from "./tree";
import { kindWord, type PermissionWord } from "./permission-words";
import type { AutonomyUntil, Governing } from "./full-mode";
import {
  newlyWaiting,
  type AcceptedRules,
  type ProjectRules,
  type RulesAction,
} from "./project-rules";
import type { IdentityStatus } from "./identity";
import type { MachineList, ProbeResult } from "./machines";
import { conversations, readConversations, stretches } from "./conversation-store";
import { onePerConversation, type ConversationPause } from "./conversations";
export { isLive, LIVE_STATE } from "./session-state";
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";

// ---- contract shapes (camelCase mirror of meltemi-proto) -------------------

export type SessionState =
  | "starting"
  | "active"
  | "waiting_permission"
  | "waiting_instruction"
  | "ended"
  | "interrupted";

/**
 * How much a session decides on its own. No mode skips the permission proxy.
 * `full` grants through it, for a stretch a person declares, and is the one a
 * list never offers beside the others: it has a warning of its own
 * (modo-sin-preguntas D1, D3).
 */
export type AutonomyMode = "manual" | "semi" | "autonomous" | "full";

/** A mode a list offers side by side, and a session can start or go back to. */
export type ListedMode = Exclude<AutonomyMode, "full">;

/** The modes of a list, in the order a person should read them: least to most. */
export const AUTONOMY_MODES: ListedMode[] = ["manual", "semi", "autonomous"];

export interface SessionInfo {
  sessionId: string;
  /** The session's declared autonomy mode, when it declared one. */
  mode?: AutonomyMode;
  /** The model that effectively governed, when one did. */
  model?: string;
  /** The effort that effectively governed, when one did. */
  effort?: string;
  agentCommand: string[];
  projectRoot: string;
  state: SessionState;
  level: number;
  finalStatus?: string;
  startedAt: string;
  endedAt?: string;
  resumable: boolean;
  /** The catalog id the agent resolved to, when the resolution named one. */
  agentId?: string;
  /** The launch profile — the subscription — by NAME only, never its env. */
  profile?: string;
  /**
   * The name that profile goes by today, resolved by the daemon when listing.
   * Absent when the session ran under none, when the profile no longer exists,
   * and from a daemon that predates free names (flota-en-arbol D10).
   */
  profileLabel?: string;
  /**
   * What the session is about, derived by the daemon from the instruction that
   * opened it. Absent when no user sentence started the session — a dispatched
   * lane — and for sessions from before titles existed.
   */
  title?: string;
  /** The conversation this session is a stretch of (conversacion-que-continua D2). */
  conversationId?: string;
  /** How it continues the stretch before it; absent for a first stretch. */
  continuity?: "resumed" | "retried" | "handed_off";
  /** Of a row: how many stretches its conversation has. */
  stretches?: number;
  /** Of a row: the pause of its conversation, when it has no process (D3). */
  pause?: ConversationPause;
}

/** A known project (`project/list`): the registry, fed by real use. */
export interface ProjectInfo {
  projectKey: string;
  root: string;
  /** False when the root no longer exists on disk; the entry stays listed. */
  exists: boolean;
  firstSeenAt: string;
  lastSeenAt: string;
  sessionsTotal: number;
  resumableSessions: number;
  /** How many rules of its file wait for acceptance on this machine. */
  rulesWaiting?: number;
  /** How many of them nobody saw yet. */
  rulesNew?: number;
}

export interface PermissionRule {
  effect: string;
  tool?: string;
  commandPrefix?: string;
  /** The command as it is, and no word after it. */
  exact?: boolean;
  pathPrefix?: string;
  scope: string;
}

export interface PendingPermission {
  coordinatorSessionId?: string;
  requestId: string;
  sessionId: string;
  tool: string;
  summary: string;
  options: { optionId: string; name: string; kind?: string }[];
  waitingSeconds: number;
  /** Absent when the wait policy imposes no deadline (waiting for the human). */
  expiresInSeconds?: number;
  expired: boolean;
  suggestedRule?: PermissionRule;
  /** The command it would run, whole. */
  command?: string;
  /** The path it acts on, from the project's root when inside it. */
  path?: string;
  /** The other paths it acts on: allowing it allows all. */
  morePaths?: string[];
  /** What it would change. */
  preview?: { created: boolean; lines: string[]; omittedLines: number };
  /** Whether the file runs later or changes what an agent may do. */
  governs?: boolean;
  /** The rules that can be made from it, and no others. */
  offers?: PermissionRule[];
  /** Why there is none. */
  noRule?: string;
  /**
   * The mode that would have granted this one and several before it. Never the
   * one that stops asking: a person asks for that, and it is not proposed.
   */
  offeredMode?: ListedMode;
  /**
   * Whether it is a tool of the agent's own, which only organises its work. The
   * daemon says it, on the word of an adapter of Meltemi's that pilots the
   * session: nothing the agent wrote on the request is read for it here.
   */
  internal?: boolean;
  /**
   * The project's rule that would have granted it, had somebody accepted it on
   * this machine (reglas-de-un-repositorio-ajeno D6). The daemon's word.
   */
  waitingRule?: PermissionRule;
}

/** A rule that reaches a live session, and the file it is written in. */
export interface ReachingRule {
  rule: PermissionRule;
  file?: string;
}

export interface FleetLayer {
  kind: "cli" | "adapter";
  bin: string;
  detected: boolean;
  binaryPath?: string;
  evidenceOnly?: boolean;
  install?: string;
  /** The layer travels in Meltemi's own installers; it has no install command. */
  bundled?: boolean;
  /** Where the find came from; absent when the layer was not detected. */
  source?: "path" | "candidate_path" | "bundled";
}

export type FleetInstallState =
  | "ready"
  | "adapter_missing"
  | "cli_missing"
  | "not_detected"
  | "not_launchable";

export interface FleetAgent {
  id: string;
  displayName: string;
  source: "registry" | "custom" | "profile";
  integrationLevel: number;
  verifiedLevel?: number;
  verifiedAt?: string;
  /** The agent version that level was measured against (codex-al-dia D11). */
  verifiedVersion?: string;
  mcpSupport: boolean;
  detected: boolean;
  binaryPath?: string;
  configured: boolean;
  underlyingAgent?: string;
  layers?: FleetLayer[];
  installState?: FleetInstallState;
  remedy?: string;
  remedyCommand?: string;
  /** The model a launch profile declared, when it declared one. */
  model?: string;
  /** The effort a launch profile declared, when it declared one. */
  effort?: string;
  legalStatus?: "sanctioned" | "tolerated" | "grey";
  legalNote?: string;
  /** The auth-context variable the registry declares: its presence makes the
      entry a linkable subscription target (vincular-suscripciones). */
  authContextVar?: string;
  /**
   * For a profile row, which file declares it: the store Meltemi writes, the
   * user's own config.toml or the project's. Only the first is renamed and
   * removed from here: `managed`, `user` or `project`. Absent from a daemon
   * that does not say; a word this build does not know is treated as not its
   * own (flota-en-arbol D8).
   */
  origin?: string;
  /** For a profile row, the names of the variables it sets. Never a value. */
  contextVars?: string[];
}

export interface ChangeInfo {
  name: string;
  archived: boolean;
  archivedAt?: string;
  artifacts: Record<string, boolean>;
  tasksDone: number;
  tasksTotal: number;
  reviewDecided: number;
  reviewTotal: number;
  verified: number;
  verifyTotal: number;
  /** Whether an authoring gate awaits a human decision on this change. */
  gatePending: boolean;
  /** The artifact the pending gate is about; absent when none is pending. */
  gateArtifact?: string;
}

export interface SpecInfo {
  capability: string;
  requirements: number;
  scenarios: number;
}

// ---- stores ----------------------------------------------------------------

/** The project every project-scoped call is made against. */
export const activeProject = writable<string | null>(null);
/** The active project's sessions (what the scoped views render). */
export const sessions = writable<SessionInfo[]>([]);
/** Every session of every project — the spine of the sidebar tree (D7). */
export const allSessions = writable<SessionInfo[]>([]);
/** The known projects, most recently used first. */
export const projects = writable<ProjectInfo[]>([]);
export const pending = writable<PendingPermission[]>([]);
export type ReadStatus = "loading" | "ready" | "error";
export const pendingStatus = writable<ReadStatus>("loading");
export const sessionListStatus = writable<ReadStatus>("loading");
export const decidingPermissions = writable<ReadonlySet<string>>(new Set());
let pendingRevision = 0;
let sessionListRevision = 0;
let changeListRevision = 0;
export const fleet = writable<FleetAgent[]>([]);
/**
 * The active project's changes. Lifted out of the Project view so the status
 * bar can name the gate that is waiting without opening a view to find it
 * (barra-de-estado-agentica design D4). One source, two readers.
 */
export const changes = writable<ChangeInfo[]>([]);
/**
 * What the project has spent today, as far as anything measured it. `null`
 * means there is nothing to say — which is not the same as zero, and the bar
 * treats it that way (barra-de-estado-agentica design D3).
 */
export const usageToday = writable<{ total?: number; unreported: number } | null>(null);
/**
 * Why the OS is not delivering notices, when it is not: `denied` (the user said
 * no) or `unavailable` (nothing to deliver them). `null` means they work. The
 * settings view shows this with its remedy — silence is declared, never faked.
 */
export const noticesBlocked = writable<"denied" | "unavailable" | null>(null);

/**
 * Hands a notice to the system's own notification. Whether the system
 * delivers is asked, never assumed: a denied permission is recorded as what it
 * is, and nothing is counted as said that the system did not take.
 */
async function sayThroughSystem(notice: { title: string; body: string }): Promise<boolean> {
  try {
    let granted = await isPermissionGranted();
    // Asked at the first real moment, never at startup: asking before there
    // is anything to say is the fastest way to be refused.
    if (!granted) granted = (await requestPermission()) === "granted";
    if (!granted) {
      noticesBlocked.set("denied");
      return false;
    }
    noticesBlocked.set(null);
    sendNotification({ title: notice.title, body: notice.body });
    return true;
  } catch {
    // No notification service at all (a Linux box without DBus, say). The
    // attention request still stands; the surface declares the silence.
    noticesBlocked.set("unavailable");
    return false;
  }
}

/**
 * Asks the system whether it would deliver, without asking the person for
 * anything: for the settings, which say the block with its remedy. Not granted
 * and never asked is not a block; that question comes with the first notice.
 */
export async function readNoticesBlocked(): Promise<void> {
  try {
    if (await isPermissionGranted()) noticesBlocked.set(null);
    else if (typeof Notification !== "undefined" && Notification.permission === "denied") {
      noticesBlocked.set("denied");
    }
  } catch {
    noticesBlocked.set("unavailable");
  }
}

/**
 * Whether the app cannot place a popup of its own on this system —Wayland, for
 * one— and so uses the system's notification instead. Settings says it, with
 * what that changes: there the system decides the corner and the duration.
 */
export const popupUnplaceable = writable(false);
let popupAsked: Promise<boolean> | null = null;

/** Asks the host, once, whether it can place the popup. */
function canPopup(): Promise<boolean> {
  popupAsked ??= invoke<boolean>("notice_popup_supported")
    .catch(() => false)
    .then((can) => {
      popupUnplaceable.set(!can);
      return can;
    });
  return popupAsked;
}

/** Asks whether the popup can be placed, for the settings to say when it cannot. */
export async function readPopupPlaceable(): Promise<void> {
  await canPopup();
}

/** What is said outside the window, as the popup's board keeps it. */
interface Outside {
  kind: NoticeKind;
  key: string;
  title: string;
  body: string;
  count?: number;
  target?: NoticeTarget;
}

/**
 * Says something outside the window by the way the person chose: the app's own
 * popup, the system's notification, or nothing. Where the app cannot place a
 * window of its own, the system's notification is the way out (avisos-que-se-van
 * D6). Answers whether something was handed over, and never pretends it was.
 */
async function sayOutside(said: Outside): Promise<boolean> {
  const { medium } = noticeSettings(get(uiState));
  if (medium === "none") return false;
  if (medium === "popup" && (await canPopup())) {
    outside.notify({
      kind: said.kind,
      key: said.key,
      text: said.title,
      detail: said.body,
      count: said.count,
      target: said.target,
    });
    return true;
  }
  return sayThroughSystem(said);
}

/**
 * Says a notice outside the window by the way the person chose, whether or not
 * the window is in front: the rehearsal of the settings. Answers whether
 * something was handed over.
 */
export async function rehearseOutside(notice: { title: string; body: string }): Promise<boolean> {
  return sayOutside({ kind: "waiting", key: "sample", ...notice });
}

/** The class a moment is said as, outside the window. */
const KIND_OF: Record<Reason, NoticeKind> = {
  permission: "waiting",
  gate: "waiting",
  expired: "expired",
  turn: "turn",
  session: "failed",
};

/**
 * Hands the popup what it has to show, or hides it when nothing is left. The
 * popup is a mirror: the notices and their clocks stay in this webview.
 */
function mirrorOutside(live: readonly Notice[]): void {
  if (live.length === 0) {
    void invoke("notice_popup_hide").catch(() => {});
    return;
  }
  const say = get(t);
  const state = get(uiState);
  const sheet = popupSheet(
    live,
    {
      app: say("window.title"),
      label: say("notices.title"),
      close: say("notices.dismiss"),
      go: (kind) =>
        say(kind === "waiting" ? "notices.go.answer" : kind === "turn" ? "notices.go.open" : "notices.go.see"),
      more: (count) => say("notices.more", { n: count }),
    },
    { lang: get(locale), theme: state.theme ?? "system" },
  );
  void invoke("notice_popup_show", { corner: noticeSettings(state).corner, sheet }).catch(() => {});
}

/**
 * The session the person is looking at, when one is in front. The shell says
 * it; what a session in view asks is already in its composer, so the corner
 * says nothing about it (avisos-que-se-van D5).
 */
export const viewedSession = writable<string | null>(null);

/**
 * The session whose question should take the focus, because a notice led
 * there to answer it. Said once, and taken by that session's view when it has
 * the question on screen (avisos-que-se-van D7).
 */
export const askFocus = writable<string | null>(null);

/** How long a session's view has to show its question before the lead is dropped. */
const ASK_FOCUS_MS = 2000;

/**
 * Leads to a session's question. If the session shows none in a moment —it was
 * answered meanwhile— the lead is dropped, so a later question never takes the
 * focus from whoever is writing.
 */
export function leadToQuestion(sessionId: string): void {
  askFocus.set(sessionId);
  setTimeout(() => askFocus.update((at) => (at === sessionId ? null : at)), ASK_FOCUS_MS);
}

/** What a notice calls a session: its title, or who works in it. */
function sessionName(owner: SessionInfo | undefined, sessionId: string): string {
  return owner?.title || (owner ? agentNameOf(owner) : "") || sessionId || "?";
}

/** Who and where, for a notice's second line: the agent and the project. */
function sessionWhere(owner: SessionInfo | undefined): string[] {
  return owner ? [agentNameOf(owner), projectName(owner.projectRoot)] : [];
}

/**
 * Set by the incoming router once it is running: announcing needs the surface's
 * message catalogue, which only the router is handed. Until then a gate found
 * at startup does not ring — the router seeds within milliseconds, and ringing
 * without words would be worse than ringing late.
 */
let announceGate: (gate: ChangeInfo | undefined) => void = () => {};

/** The switch of Settings each moment answers to (avisos-que-se-van D5). */
const CLASS_OF: Record<Reason, NoticeClass> = {
  permission: "waiting",
  gate: "waiting",
  expired: "waiting",
  turn: "turn",
  session: "failed",
};

// Notices live in their own pure module so their policy is driven by an
// executed test; re-exported here because every view already imports them from
// the stores.
export {
  NOTICE_TTL_MS,
  dismissNotice,
  holdNotices,
  notices,
  notify,
  pushNotice,
  releaseNotices,
  type Notice,
} from "./notices";

// ---- project scope -----------------------------------------------------------

/**
 * Resolves the initial project: the persisted active project when it is still
 * set, otherwise the working directory the app was launched in.
 */
export async function initProjectScope(persisted: string | null): Promise<string | null> {
  const cwd = await invoke<string | null>("project_root");
  const root = persisted ?? cwd;
  activeProject.set(root);
  return root;
}

export function switchProject(root: string): void {
  if (root !== get(activeProject)) changes.set([]);
  activeProject.set(root);
  setActiveProject(root);
  // The scope changed: renarrow what the views show from the list we hold, so
  // switching is instant, then refetch for the authoritative answer.
  sessions.set(scopedTo(root, get(allSessions)));
  void refreshSessions().catch(() => {});
  // The bar's context segments belong to the project, so they follow it.
  void refreshChanges().catch(() => {});
  void refreshUsage().catch(() => {});
}

// ---- refreshers --------------------------------------------------------------

/**
 * One unfiltered `session/list` feeds both the tree and the scoped views
 * (design D7): the daemon reports every session with its own root, and the
 * client narrows to the active project — including sessions that ran in a
 * worktree under it.
 */
export async function refreshSessions(): Promise<void> {
  const revision = ++sessionListRevision;
  try {
    // One row per conversation: its current stretch, with its pause
    // (conversacion-que-continua D2, D10).
    const [result, threads] = await Promise.all([
      request<{ sessions: SessionInfo[] }>("session/list", {}),
      readConversations(),
    ]);
    if (revision !== sessionListRevision) return;
    stretches.set(result.sessions);
    conversations.set(threads);
    const listed = keepUnchanged(get(allSessions), onePerConversation(result.sessions, threads));
    sayFailedStarts(get(allSessions), listed);
    allSessions.set(listed);
    const root = get(activeProject);
    sessions.set(root ? scopedTo(root, listed) : listed);
    sessionListStatus.set("ready");
  } catch (error) {
    if (revision === sessionListRevision) sessionListStatus.set("error");
    throw error;
  }
}

/**
 * A conversation whose agent did not start, out of view, is said in the corner
 * with its title and its agent (conversacion-que-continua D10, Pantallas). The
 * first list of a run says nothing, and the same pause is said once; it renews
 * the notice the stretch's own ending left, which has the same key.
 */
function sayFailedStarts(before: SessionInfo[], after: SessionInfo[]): void {
  if (before.length === 0) return;
  const known = new Map(before.map((row) => [row.conversationId ?? row.sessionId, row]));
  for (const row of after) {
    const pause = row.pause;
    if (!pause?.failed || pause.reason !== "start_failed") continue;
    const was = known.get(row.conversationId ?? row.sessionId);
    if (!was || was.pause?.since === pause.since) continue;
    if (row.sessionId === get(viewedSession)) continue;
    if (!classOn(noticeSettings(get(uiState)), "failed", "inside")) continue;
    notify({
      kind: "failed",
      text: get(t)("fail.away", { title: sessionName(row, row.sessionId), agent: agentNameOf(row) }),
      detail: sessionWhere(row).join(" · "),
      target: { type: "session", sessionId: row.sessionId },
    });
  }
}

/** The sessions of one project root, worktree sessions included. */
export function scopedTo(root: string, all: SessionInfo[]): SessionInfo[] {
  const norm = (p: string) => p.replaceAll("\\", "/").replace(/\/+$/, "").toLowerCase();
  const scope = norm(root);
  return all.filter((session) => {
    const own = norm(session.projectRoot);
    return own === scope || own.startsWith(scope + "/");
  });
}

/** Refreshes the known-project registry (the switcher and the tree). */
export async function refreshProjects(): Promise<void> {
  const result = await request<{ projects: ProjectInfo[] }>("project/list", {});
  projects.set(result.projects);
  announceRules(result.projects);
}

/**
 * How many rules of each project nobody had seen when they were last
 * announced: a project is announced when that number grows, so one whose rules
 * were left without accepting is not announced again until a rule is new.
 */
let rulesAnnounced: Map<string, number> = new Map();
/** Whether this surface announces them: the desktop does, the companion does not. */
let announcesRules = false;

/** The desktop shell announces the rules projects bring; the companion never. */
export function announceProjectRules(on: boolean): void {
  announcesRules = on;
}

function announceRules(listed: readonly ProjectInfo[]): void {
  const fresh = announcesRules ? newlyWaiting(rulesAnnounced, listed) : [];
  rulesAnnounced = new Map(listed.map((project) => [project.root, project.rulesNew ?? 0]));
  for (const project of fresh) {
    notify({
      kind: "waiting",
      key: `rules:${project.root}`,
      text: get(t)("rules.notice.title", { project: projectName(project.root), n: project.waiting }),
      detail: get(t)("rules.notice.body"),
      target: { type: "rules", projectRoot: project.root },
    });
  }
}

/**
 * Registers a directory as a project and answers with the root the daemon
 * stored — its CANONICAL form, which is what the registry lists and what a
 * later forget has to match. Returning the typed path instead would show one
 * spelling and hold another.
 */
export async function registerProject(root: string): Promise<string> {
  const result = await request<{ project: ProjectInfo }>("project/register", { root });
  await refreshProjects().catch(() => {});
  return result.project.root;
}

/**
 * Opens the client's own folder picker and registers what was chosen. The
 * dialog is chrome of this client (design D8): the daemon receives the path and
 * validates it, and never participates in showing the window. A dismissed
 * dialog answers null and nothing is sent anywhere.
 */
export async function pickAndRegisterProject(): Promise<string | null> {
  const picked = await invoke<string | null>("pick_project_folder");
  if (!picked) return null;
  return registerProject(picked);
}

/**
 * Drops a project from the REGISTRY LISTING. Nothing on disk is touched, its
 * sessions keep listing and its logs keep reading, and it comes back the moment
 * it is used or registered again.
 */
export async function forgetProject(root: string): Promise<boolean> {
  const result = await request<{ forgotten: boolean }>("project/forget", { root });
  await refreshProjects().catch(() => {});
  return result.forgotten;
}

/**
 * Refreshes the active project's changes. A directory without `.meltemi/`
 * answers with empty lists, so emptiness is not evidence of absence — the same
 * guard the Project view already applied is kept here, at the one place that
 * asks.
 */
export async function refreshChanges(): Promise<void> {
  const revision = ++changeListRevision;
  const root = get(activeProject);
  if (!root) {
    changes.set([]);
    return;
  }
  try {
    const result = await request<{ changes: ChangeInfo[] }>("change/list", {
      projectRoot: root,
    });
    if (revision !== changeListRevision || root !== get(activeProject)) return;
    changes.set(result.changes);
    // A gate waiting is one of the moments a person is needed, and one that
    // stopped waiting takes its notice back.
    announceGate(gateWaiting(result.changes));
  } catch {
    // A project that cannot answer leaves the bar without a change segment,
    // never with a wrong one.
    if (revision === changeListRevision && root === get(activeProject)) changes.set([]);
  }
}

/**
 * The change the bar names: the one asking for a decision, because that is the
 * one a person can act on. `change/list` does not declare an "active" change,
 * so the criterion lives here and is written down rather than guessed at each
 * call site (design D2).
 */
export function gateWaiting(all: ChangeInfo[]): ChangeInfo | undefined {
  return all.find((change) => change.gatePending);
}

/**
 * Today's measured consumption for the active project. Refreshed when the
 * project changes and when a session ends — never on a timer, because a
 * counter that refreshes itself is a counter that spends battery to tell you
 * nothing new.
 */
export async function refreshUsage(): Promise<void> {
  const root = get(activeProject);
  if (!root) {
    usageToday.set(null);
    return;
  }
  try {
    const result = await request<{
      totals: { tokens?: { total?: number }; coverage: { unreportedSessions: number } };
    }>("analytics/usage", { projectRoot: root, granularity: "day" });
    usageToday.set({
      total: result.totals.tokens?.total,
      unreported: result.totals.coverage.unreportedSessions,
    });
  } catch {
    // Nothing to say beats saying something wrong.
    usageToday.set(null);
  }
}

export async function refreshPending(): Promise<void> {
  const revision = ++pendingRevision;
  try {
    const result = await request<{ pending: PendingPermission[] }>("permission/pending");
    if (revision !== pendingRevision) return;
    pending.set(result.pending);
    pendingStatus.set("ready");
  } catch (error) {
    if (revision === pendingRevision) pendingStatus.set("error");
    throw error;
  }
}

/** Retire permission responses requested through the previous connection. */
export function invalidatePendingSnapshot(): void {
  ++pendingRevision;
  pendingStatus.set("loading");
  pending.set([]);
}

export function resetCompanionSnapshots(): void {
  invalidatePendingSnapshot();
  ++sessionListRevision;
  sessionListStatus.set("loading");
  allSessions.set([]);
  sessions.set([]);
}

export async function decidePending(
  requestId: string,
  optionId: string,
  persistRule?: PermissionRule,
): Promise<boolean> {
  if (get(conn).state !== "connected" || get(pendingStatus) !== "ready" ||
      get(decidingPermissions).has(requestId)) return false;
  const item = get(pending).find((candidate) => candidate.requestId === requestId);
  if (!item || item.expired || !item.options.some((option) => option.optionId === optionId)) {
    return false;
  }
  decidingPermissions.update((ids) => new Set([...ids, requestId]));
  try {
    type Said = { ruleSaved?: boolean; ruleFile?: string; ruleAccepted?: boolean };
    const said = await request<Said>("permission/decide", {
      requestId, optionId, persistRule,
    });
    // The decision stands and the rule did not: said where it was made, because
    // nobody looks for a rule they were told was kept.
    if (said?.ruleSaved === false) {
      pushNotice(get(t)("ask.notSaved", { file: said.ruleFile ?? "" }), "warn");
    } else if (said?.ruleAccepted === false) {
      // Written and not accepted here: it governs now, and the next session
      // asks for it (reglas-de-un-repositorio-ajeno D4).
      pushNotice(get(t)("ask.notAccepted", { file: said.ruleFile ?? "" }), "warn");
    }
    pending.update((items) => items.filter((candidate) => candidate.requestId !== requestId));
    return true;
  } finally {
    // A lost reply is ambiguous. Read the current queue before unlocking the action.
    if (get(conn).state === "connected") await refreshPending().catch(() => {});
    decidingPermissions.update((ids) => new Set([...ids].filter((id) => id !== requestId)));
  }
}

/** Changes how much a live session decides on its own; `null` is its rules alone. */
export async function setAutonomy(sessionId: string, mode: ListedMode | null): Promise<void> {
  await request("session/set-autonomy", mode ? { sessionId, mode } : { sessionId });
  await refreshSessions().catch(() => {});
}

/**
 * Puts a live session in the mode that stops asking, until the turn or the
 * session ends.
 *
 * The declaration travels with the request because whoever calls this has just
 * shown the warning and been told yes: it is the one place that sends it, and a
 * surface that has not asked must not call it (modo-sin-preguntas D3).
 */
export async function enterFull(sessionId: string, until: AutonomyUntil): Promise<void> {
  await request("session/set-autonomy", { sessionId, mode: "full", until, acknowledged: true });
  await refreshSessions().catch(() => {});
}

/** What governs a live session: its mode, its reach and the rules that reach it. */
export interface SessionGoverning extends Governing {
  rules: ReachingRule[];
  /** The project's rules that wait for acceptance and govern nothing here. */
  waiting?: ReachingRule[];
}

/** What governs a live session now. */
export async function sessionGoverning(sessionId: string): Promise<SessionGoverning> {
  return await request<SessionGoverning>("permission/rules", { sessionId });
}

/** The rules that reach a live session. */
export async function sessionRules(sessionId: string): Promise<ReachingRule[]> {
  return (await sessionGoverning(sessionId)).rules;
}

/**
 * When the restore point of a free session was taken, or `null` when it has
 * none: what the warning of the mode that stops asking has to say.
 */
export async function restorePointOf(session: SessionInfo): Promise<string | null> {
  const listed = await request<{ checkpoints?: { task: string; createdAt: string }[] }>(
    "checkpoint/list",
    { projectRoot: session.projectRoot, change: "free" },
  );
  return listed.checkpoints?.find((one) => one.task === session.sessionId)?.createdAt ?? null;
}

/** What a project's rules file brings, and where each rule stands. */
export async function projectRules(projectRoot: string): Promise<ProjectRules> {
  return await request<ProjectRules>("permission/project-rules", { projectRoot });
}

/**
 * Accepts, leaves or withdraws rules of a project, with the fingerprint of what
 * the person was shown. The daemon refuses it when the file changed since.
 */
export async function acceptRules(
  projectRoot: string,
  fingerprint: string,
  action: RulesAction,
  rules?: PermissionRule[],
): Promise<AcceptedRules> {
  const said = await request<AcceptedRules>("permission/accept-rules", {
    projectRoot,
    fingerprint,
    action,
    ...(rules && rules.length > 0 ? { rules } : {}),
  });
  await refreshProjects().catch(() => {});
  return said;
}

/**
 * The project whose rules a person asked to review, from a request, the
 * composer or a notice: the permissions view opens on it.
 */
export const reviewingRules = writable<string | null>(null);

/** Asks the shell to open the rules of a project. */
export function reviewRules(projectRoot: string): void {
  reviewingRules.set(projectRoot);
}

/** Takes back a rule made in a session. */
export async function forgetRule(sessionId: string, rule: PermissionRule): Promise<void> {
  await request("permission/forget", { sessionId, rule });
}

/** The sessions whose person does not want to be offered a mode again. */
export const dismissedModes = writable<ReadonlySet<string>>(new Set());

export function dismissMode(sessionId: string): void {
  dismissedModes.update((all) => new Set([...all, sessionId]));
}

/**
 * The machines this user configured, with whatever could not be read.
 *
 * Read on demand and never polled: a background sweep towards remote machines
 * would raise ssh connections nobody asked for (maquinas-remotas design D4).
 */
export const machines = writable<MachineList>({ machines: [], diagnostics: [] });

/** Reads the machine list from the native side. */
export async function refreshMachines(): Promise<void> {
  try {
    machines.set(await invoke<MachineList>("machines_list"));
  } catch {
    // No list is the ordinary state of most installs, not a failure to report.
    machines.set({ machines: [], diagnostics: [] });
  }
}

/** Opens a machine, says hello and closes. Changes nothing. */
export async function probeMachine(name: string): Promise<ProbeResult> {
  return invoke<ProbeResult>("machine_probe", { name });
}

/**
 * Talks to another machine from now on.
 *
 * The caller runs the unsaved-work guard FIRST — the same guard as leaving the
 * editor, not a second one — because the tabs of the machine being left point at
 * sessions of another daemon and stop meaning anything.
 */
export async function switchMachine(name: string): Promise<string> {
  const switched = await invoke<string>("machine_switch", { name });
  // The tabs of the machine being left are about another daemon's sessions.
  sessions.set([]);
  allSessions.set([]);
  await refreshMachines();
  return switched;
}

/**
 * The user's mesh identity, or nothing.
 *
 * `null` means "the chrome shows nothing", and it covers both "not configured"
 * and "not asked yet" on purpose: identity is never a requirement, so a daemon
 * that cannot answer leaves the surface exactly as it was.
 */
export const identity = writable<IdentityStatus | null>(null);

/** The gesture that links this machine, as the daemon composed it. */
export interface LinkGesture {
  command: string;
  args: string[];
  posix: string;
  powershell: string;
  opensBrowser: boolean;
  loginServer?: string;
}

/** Reads `identity/status`. A refusal is an answer and is stored as one. */
export async function refreshIdentity(): Promise<void> {
  try {
    const result = await request<IdentityStatus>("identity/status", {});
    // `machines` is omitted when empty by the contract, and a surface that
    // iterated `undefined` would be a blank panel instead of a mesh of one.
    identity.set({ ...result, machines: result.machines ?? [] });
  } catch {
    identity.set(null);
  }
}

/**
 * Asks the daemon to compose the linking gesture.
 *
 * Composed, never run: this surface has no plugin to launch a process or open a
 * URL and does not gain one here (identidad-propia design D3).
 */
export async function identityGesture(hostname?: string): Promise<LinkGesture> {
  return request<LinkGesture>("identity/link", hostname ? { hostname } : {});
}

export async function refreshFleet(): Promise<void> {
  const result = await request<{ agents: FleetAgent[] }>("fleet/list", {
    projectRoot: get(activeProject) ?? undefined,
  });
  fleet.set(result.agents);
}

// ---- daemon-initiated traffic ------------------------------------------------

export interface SessionEventMessage {
  sessionId: string;
  event: { type: string; payload?: unknown };
}

type SessionEventHandler = (message: SessionEventMessage) => void;
const sessionEventHandlers = new Set<SessionEventHandler>();

/** Views (e.g. the session drill-in transcript) subscribe to live events. */
export function onSessionEvent(handler: SessionEventHandler): () => void {
  sessionEventHandlers.add(handler);
  return () => sessionEventHandlers.delete(handler);
}

/**
 * Routes `daemon:incoming` into the stores and asks the OS for attention when
 * a permission lands with the window unfocused (design D4). Call once at app
 * start; the translator is passed in so notices honor the catalog.
 */
export function startIncomingRouter(
  translate: (
    key:
      | "permissions.timeout.notice"
      | "permissions.timeout.detail"
      | "permissions.timeout.unknownTool"
      | PermissionWord
      | "window.title"
      | "window.title.pending",
    vars: Record<string, string>,
  ) => string,
): Promise<() => void> {
  // The last moment announced, so a repaint cannot ring twice.
  let announced: Announced | null = null;
  // The announcer composes its key from the reason; the router's signature is
  // narrowed to the keys IT uses, so widen here and nowhere else.
  const words = (key: string, vars?: Record<string, string>) =>
    (translate as (k: string, v: Record<string, string>) => string)(key, vars ?? {});
  /** Everything that waits for a decision, in every session. */
  const waitingTotal = () => get(pending).filter((item) => !item.expired).length;

  /**
   * Claims the taskbar and says in the window title how much waits. The flash
   * is seen if you come back; it follows its own rule, whatever the notices do.
   */
  const attention = () => {
    const total = waitingTotal();
    void invoke("request_attention", {
      pending: total,
      title: windowTitle(total, words),
    }).catch(() => {});
  };

  /**
   * Says what happened outside the window, by the way the person chose and
   * only if they chose to hear that class (avisos-de-escritorio D1,
   * avisos-que-se-van D5, D6). Whether the OS actually delivers is asked,
   * never assumed — a denied permission leaves the flash doing its job and
   * says so rather than pretending it notified ("nunca finge que avisó").
   */
  const announce = async (moment: Moment) => {
    const focused = document.hasFocus();
    const plan = decide(moment, {
      focused,
      last: announced,
      enabled: classOn(noticeSettings(get(uiState)), CLASS_OF[moment.reason], "outside"),
      pending: waitingTotal(),
      translate: words,
    });
    attention();
    if (!plan.notice) return;
    announced = {
      reason: moment.reason,
      count: moment.count,
      subject: moment.subject,
      sessionId: moment.sessionId,
    };
    // One notice per session and class outside too, renewed with its count.
    await sayOutside({
      kind: KIND_OF[moment.reason],
      key: `${moment.reason}:${moment.sessionId ?? moment.subject ?? ""}`,
      title: plan.notice.title,
      body: plan.notice.body,
      count: moment.count,
      target: moment.sessionId
        ? { type: "session", sessionId: moment.sessionId, ask: moment.reason === "permission" }
        : moment.reason === "gate" && moment.subject
          ? { type: "gate", change: moment.subject }
          : undefined,
    });
  };

  // A gate that starts waiting is said once, inside and outside; one that
  // stopped waiting takes its notice back.
  let gateBefore: string | null = null;
  announceGate = (gate) => {
    const name = gate?.name ?? null;
    if (name === gateBefore) return;
    if (gateBefore) withdrawNotice(`gate:${gateBefore}`);
    gateBefore = name;
    if (!gate) return;
    const root = get(activeProject);
    notify({
      kind: "waiting",
      key: `gate:${gate.name}`,
      text: get(t)("notices.gate.text", { change: gate.name }),
      detail: root ? projectName(root) : undefined,
      target: { type: "gate", change: gate.name, artifact: gate.gateArtifact },
    });
    void announce({ reason: "gate", count: 1, subject: gate.name });
  };

  /** How many wait, in words. */
  const countWord = (count: number) =>
    get(t)(count === 1 ? "notices.waiting.one" : "notices.waiting.many", { n: count });
  const ownerOf = (sessionId: string) => get(allSessions).find((s) => s.sessionId === sessionId);

  // Inside the window: one notice for each session that asks and is not in
  // view, renewed with its count, and none for the one in front. Decided from
  // the transition of the queue, so reading the same queue again says nothing.
  let waitingBefore: ReadonlyMap<string, number> = new Map();
  const raiseWaiting = (sessionId: string, count: number, owner?: SessionInfo) => {
    notify({
      kind: "waiting",
      text: get(t)("notices.waiting.text", { session: sessionName(owner, sessionId) }),
      detail: [...sessionWhere(owner), countWord(count)].join(" · "),
      count,
      target: { type: "session", sessionId, ask: true },
    });
  };
  const syncWaiting = () => {
    // A queue that is being read again is not a queue that emptied.
    if (get(pendingStatus) !== "ready") return;
    const now = waitingBySession(get(pending));
    const change = waitingTransitions(waitingBefore, now, get(viewedSession));
    // Outside the window every session counts, the one in front too: whoever
    // is away is not looking at any of them. What travels is who waits, where
    // and how many — never the session's title, which is made of the
    // instruction (design D6).
    const outside = waitingTransitions(waitingBefore, now, null).raise;
    waitingBefore = now;
    for (const { sessionId, count } of outside) {
      const owner = ownerOf(sessionId);
      void announce({
        reason: "permission",
        count,
        sessionId,
        who: owner && agentNameOf(owner),
        subject: [...(owner ? [projectName(owner.projectRoot)] : []), countWord(count)].join(" · "),
      });
    }
    for (const { sessionId, count } of change.raise) {
      const owner = ownerOf(sessionId);
      if (owner) {
        raiseWaiting(sessionId, count, owner);
        continue;
      }
      // A session the list has not named yet: the notice waits for its title
      // rather than showing an identifier nobody recognises.
      void refreshSessions()
        .catch(() => {})
        .then(() => {
          const still = waitingBefore.get(sessionId);
          if (!still || sessionId === get(viewedSession)) return;
          raiseWaiting(sessionId, still, ownerOf(sessionId));
        });
    }
    for (const { sessionId, count } of change.amend) {
      amendNotice(`waiting:${sessionId}`, {
        count,
        detail: [...sessionWhere(ownerOf(sessionId)), countWord(count)].join(" · "),
      });
    }
    for (const sessionId of change.withdraw) withdrawNotice(`waiting:${sessionId}`);
    attention();
  };

  /**
   * A session's state changed: what that means for a person, said once. A turn
   * that finished is "I am done, your move"; a session that left life did it
   * by itself. Neither is said in the corner for the session in front, where
   * the conversation already shows it (design D5).
   */
  const sayWhatHappened = (session: SessionInfo, what: ReturnType<typeof sessionMoment>) => {
    const sessionId = session.sessionId;
    // A turn that starts again takes back the notice that it had finished.
    if (session.state === "active") withdrawNotice(`turn:${sessionId}`);
    if (!what) return;
    const say = get(t);
    const cls = what === "turn" ? "turn" : "failed";
    const named = { session: sessionName(session, sessionId) };
    if (sessionId !== get(viewedSession) && classOn(noticeSettings(get(uiState)), cls, "inside")) {
      notify({
        kind: cls,
        text:
          what === "turn"
            ? say("notices.turn.text", named)
            : what === "ended"
              ? say("notices.ended.text", named)
              : say("notices.interrupted.text", named),
        // An end by the session's own door is news; one nobody closed is a failure.
        tone: what === "ended" ? "info" : undefined,
        detail: sessionWhere(session).join(" · "),
        target: { type: "session", sessionId },
      });
    }
    void announce({
      reason: what === "turn" ? "turn" : "session",
      count: 1,
      sessionId,
      who: agentNameOf(session),
      subject: projectName(session.projectRoot),
    });
  };

  const watching = [
    pending.subscribe(syncWaiting),
    pendingStatus.subscribe(syncWaiting),
    // Looking at a session is seeing what the corner and the tray say of it.
    viewedSession.subscribe((sessionId) => {
      if (sessionId) visitSession(sessionId);
    }),
    // What is live outside the window is what the popup shows.
    outside.notices.subscribe(mirrorOutside),
  ];

  const unlisten = onIncoming((message) => {
    const params = (message.params ?? {}) as Record<string, unknown>;
    switch (message.method) {
      case "session/state": {
        // Where one session stands, affirmed whole. Patching the store is the
        // entire fix: the bar's counter, the sidebar bucket, the tree buckets,
        // the tab glyph and the detail ring all derive from this array, so all
        // of them become true without one component being touched
        // (estado-en-vivo design D7).
        const sessionId = String(params.sessionId ?? "");
        if (!sessionId) return;
        const state = params.state as SessionState | undefined;
        if (!state) return;
        const known = get(allSessions);
        const at = known.findIndex((s) => s.sessionId === sessionId);
        if (at === -1) {
          // A session another client just opened: we hold no row for it yet, and
          // the affirmation is deliberately thin — it carries where the session
          // stands, not everything a row shows. One fetch fills it in, and from
          // then on the affirmations keep it current.
          void refreshSessions().catch(() => {});
          return;
        }
        // The mode is part of where a session stands: another client may have
        // put it in the one that stops asking, and this is what makes every
        // surface say so at once. A daemon that does not send the field says
        // nothing about it, and the row keeps what the list said.
        const mode = "mode" in params ? ((params.mode as AutonomyMode | null) ?? undefined) : known[at].mode;
        // The affirmation says where the session stands and not whether it can be
        // resumed, which is only known once it ends: one fetch, at that moment.
        if (isLive(known[at].state) && !isLive(state)) void refreshSessions().catch(() => {});
        const patched = known.slice();
        patched[at] = { ...patched[at], state, mode };
        allSessions.set(patched);
        const root = get(activeProject);
        sessions.set(root ? scopedTo(root, patched) : patched);
        sayWhatHappened(patched[at], sessionMoment(known[at].state, state));
        return;
      }
      case "permission/changed": {
        if (!Array.isArray(params.pending)) return;
        const queue = params.pending as PendingPermission[];
        if (get(conn).state === "connected") {
          ++pendingRevision;
          pending.set(queue);
          pendingStatus.set("ready");
        }
        attention();
        return;
      }
      case "permission/request": {
        // The push is held unanswered on purpose (the tray decides); it is the
        // earliest moment we can reclaim the user's attention. No notice inside
        // the surface: a request is something waiting, and it waits in the
        // conversation, the tray and the counter (pulido-de-la-sesion D3).
        void refreshPending()
          .then(() => attention())
          .catch(() => {});
        return;
      }
      case "permission/timeout": {
        // The contract's timeout carries the session and, when known, the tool
        // call id — never a tool name. The operation is what the client already
        // holds in its queue; look it up BEFORE refreshing drops the entry, and
        // fall back to the id rather than to a question mark.
        const sessionId = String(params.sessionId ?? "");
        const expired = get(pending).find(
          (candidate) => candidate.sessionId === sessionId,
        );
        const kind = expired && kindWord(expired.tool);
        const tool =
          (kind ? translate(kind, {}) : expired?.tool) ??
          (typeof params.toolCallId === "string" && params.toolCallId.length > 0
            ? params.toolCallId
            : translate("permissions.timeout.unknownTool", {}));
        const owner = get(allSessions).find((s) => s.sessionId === sessionId);
        // What was lost is said in every case, the session in view or not, and
        // it stays unseen in the tray until somebody looks (design D4, D5).
        notify({
          kind: "expired",
          text: translate("permissions.timeout.notice", {
            session: owner?.title || sessionId || "?",
          }),
          detail: translate("permissions.timeout.detail", { tool }),
          target: sessionId ? { type: "session", sessionId } : undefined,
        });
        void announce({
          reason: "expired",
          count: 1,
          sessionId: sessionId || undefined,
          who: owner && agentNameOf(owner),
          subject: owner ? projectName(owner.projectRoot) : undefined,
        });
        void refreshPending()
          .then(() => attention())
          .catch(() => {});
        return;
      }
      case "session/event": {
        const event = message.params as SessionEventMessage;
        for (const handler of sessionEventHandlers) handler(event);
        // A session ending is the moment the day's total can have moved; it is
        // also the only moment worth asking, which is why there is no timer.
        // The list is what says how autonomous a session is, and another client
        // may have changed it.
        if (event.event?.type === "autonomy_changed") void refreshSessions().catch(() => {});
        // That it ended is said from its state, which every session affirms;
        // this event only reaches the sessions this connection watches.
        if (event.event?.type === "session_ended") void refreshUsage().catch(() => {});
        return;
      }
      default:
        return;
    }
  });
  return unlisten.then((stop) => () => {
    stop();
    for (const unsubscribe of watching) unsubscribe();
  });
}
