// SPDX-License-Identifier: Apache-2.0

//! Serde types for the Meltemi daemon<->client protocol.
//!
//! The JSON Schemas under `proto/schemas/` are the language-neutral source
//! of truth for this contract; the types in this crate must serialize in
//! conformance with them (validated by `tests/conformance.rs`). On any
//! discrepancy, the schema wins.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Current daemon<->client contract version (see `proto/README.md`).
pub const PROTOCOL_VERSION: u32 = 1;

/// Current session event envelope version (independent from
/// [`PROTOCOL_VERSION`]; see `session-event.schema.json`).
pub const SESSION_EVENT_VERSION: u32 = 1;

/// JSON-RPC method and notification names of the v1 contract.
pub mod agent_methods {
    /// Entry point for a capability-authenticated MCP helper before client initialization.
    pub const LEAD_TOOL: &str = "lead/tool";
}

pub mod methods {
    /// Request: version negotiation; first message on every connection.
    pub const INITIALIZE: &str = "initialize";
    /// Request: daemon version, uptime and active sessions.
    pub const STATUS: &str = "status";
    /// Request: orderly daemon termination.
    pub const SHUTDOWN: &str = "shutdown";
    /// Request: scaffold a change proposal and delegate it to the agent.
    pub const PROPOSE: &str = "propose";
    /// Request: the fleet catalog (known agents crossed with local detection).
    pub const FLEET_LIST: &str = "fleet/list";
    /// Request: (re)project the compiled context into the declared targets.
    pub const CONTEXT_PROJECT: &str = "context/project";
    /// Request: the harness that effectively applies — optionally narrowed to a
    /// project and to an agent — with the layer each piece came from, and with
    /// what does NOT apply and why (harness-global-y-por-agente design D8).
    pub const HARNESS_EFFECTIVE: &str = "harness/effective";
    /// Request: list sessions (active and historical) for a project.
    pub const SESSION_LIST: &str = "session/list";
    /// Request: read a session's JSONL log, paginated by line range.
    pub const SESSION_LOG: &str = "session/log";
    /// Request: what changed in the folder a session works in since its restore
    /// point. It only reads (paneles-a-un-gesto D3).
    pub const SESSION_CHANGES: &str = "session/changes";
    /// Request: the diff of one of those files from the same point, bounded.
    pub const SESSION_DIFF: &str = "session/diff";
    /// Request: the repository tree honoring gitignore, with sizes.
    pub const REPO_MAP: &str = "repo/map";
    /// Request: create/edit the project constitution with a final gate.
    pub const SDD_CONSTITUTION: &str = "sdd/constitution";
    /// Request: deliberate with the agent, never writing (streaming).
    pub const SDD_EXPLORE: &str = "sdd/explore";
    /// Request: start the SDD authoring cycle for a change.
    pub const SDD_PROPOSE: &str = "sdd/propose";
    /// Request: refine design and sequence tasks by dependencies.
    pub const SDD_PLAN: &str = "sdd/plan";
    /// Request: decide a pending authoring gate (approve/comment/abort).
    pub const SDD_GATE: &str = "sdd/gate";
    /// Request: the review checklist of a change's spec deltas.
    pub const SDD_REVIEW: &str = "sdd/review";
    /// Request: decide one review checklist item (approve/comment/reject).
    pub const SDD_REVIEW_DECIDE: &str = "sdd/review-decide";
    /// Request (client -> daemon): start a governed free session on a project
    /// root with an instruction — no change, no task, no spec gate. The door
    /// the method's verbs never had: `session/direct` steers a session that
    /// already exists, `propose` and `sdd/*` are verbs of the method, and
    /// `worktree/dispatch` demands a change and a task. The government is the
    /// same as any other session's (lanzador-conversacional D1).
    pub const SESSION_START: &str = "session/start";
    pub const LEAD_START: &str = "lead/start";
    pub const LEAD_LIST: &str = "lead/list";
    pub const LEAD_STATUS: &str = "lead/status";
    pub const LEAD_STOP: &str = "lead/stop";
    /// List the Forge profiles installed for a project.
    pub const FORGE_PROFILES: &str = "forge/profiles";
    /// Read the bound profile and drawing references of one IDE session.
    pub const FORGE_SESSION: &str = "forge/session";
    /// Snapshot a drawing from that session's configured private destination.
    pub const FORGE_CAPTURE: &str = "forge/capture";
    /// Read a captured drawing as text, pinned to the session's evidence.
    pub const FORGE_DRAWING: &str = "forge/drawing";
    /// Notification (client -> daemon): cancel an active session.
    pub const SESSION_CANCEL: &str = "session/cancel";
    /// Request (client -> daemon): direct an instruction to an existing session
    /// — queued as the next turn of an active session, or resuming a terminated
    /// but resumable one (control-remoto-asistido). The third remote verb.
    pub const SESSION_DIRECT: &str = "session/direct";
    /// Request (client -> daemon): set one of the session configuration options
    /// the AGENT announced when the session opened — ACP's own
    /// `session/set_config_option`, forwarded over the live connection without
    /// relaunching anything. Refused when the agent announced nothing, or
    /// announced no option with that id: Meltemi never offers a selector in the
    /// agent's name (modelo-y-esfuerzo design D2).
    pub const SESSION_SET_CONFIG_OPTION: &str = "session/set-config-option";
    /// Request (client -> daemon): change how much a LIVE session decides on its
    /// own. Meltemi's own posture, not the agent's: no agent is told
    /// (permisos-sin-ruido D7).
    pub const SESSION_SET_AUTONOMY: &str = "session/set-autonomy";
    /// Notification (daemon -> client): streamed session event.
    pub const SESSION_EVENT: &str = "session/event";
    /// Request (client -> daemon): who the user is on their own mesh, and which
    /// of their machines are present. Meltemi has no accounts: this is read from
    /// the official client of the mesh the user already runs, the way the daemon
    /// reads `git` (identidad-propia design D1, D2).
    pub const IDENTITY_STATUS: &str = "identity/status";
    /// Request (client -> daemon): the gesture that links THIS machine to the
    /// user's mesh. Composed and handed back as text; the daemon never runs it
    /// (design D3).
    pub const IDENTITY_LINK: &str = "identity/link";
    /// Notification (daemon -> client): the lifecycle state of one session, as
    /// it stands. Goes to EVERY initialized connection on every transition,
    /// including sessions the connection did not open — a client that only
    /// learned about its own sessions is a client that reports nobody is
    /// working while an agent works (estado-en-vivo design D2).
    pub const SESSION_STATE: &str = "session/state";
    /// Request (client -> daemon): declare whether this connection watches a
    /// session's event stream. The connection that started a session receives
    /// its stream without asking; any other must declare it
    /// (eventos-para-tardios).
    pub const SESSION_WATCH: &str = "session/watch";
    /// Request (client -> daemon): one entry per conversation, with its state,
    /// why it is paused and what an instruction will do to it
    /// (conversacion-que-continua design D2).
    pub const CONVERSATION_LIST: &str = "conversation/list";
    /// Request (client -> daemon): a page of a conversation's whole thread,
    /// the logs of its stretches as they are and where each starts.
    pub const CONVERSATION_LOG: &str = "conversation/log";
    /// Request (client -> daemon): declare whether this connection receives
    /// the events of a conversation: its live stretch and those opened after.
    pub const CONVERSATION_WATCH: &str = "conversation/watch";
    /// Request (client -> daemon): the report a conversation whose agent
    /// cannot load its session is continued with, composed by the daemon from
    /// its own record. Reading it opens nothing.
    pub const CONVERSATION_HANDOFF_REPORT: &str = "conversation/handoff-report";
    /// Request (daemon -> client): permission passthrough from the agent.
    pub const PERMISSION_REQUEST: &str = "permission/request";
    /// Notification (daemon -> client): a permission request timed out.
    pub const PERMISSION_TIMEOUT: &str = "permission/timeout";
    /// Request (client -> daemon): enumerate the pending permission queue.
    pub const PERMISSION_PENDING: &str = "permission/pending";
    /// Request (client -> daemon): resolve a pending permission by id.
    pub const PERMISSION_DECIDE: &str = "permission/decide";
    /// Notification (daemon -> client): the pending permission queue changed.
    pub const PERMISSION_CHANGED: &str = "permission/changed";
    /// Request (client -> daemon): the rules that reach a live session, with
    /// where each one lives (permisos-sin-ruido D6).
    pub const PERMISSION_RULES: &str = "permission/rules";
    /// Request (client -> daemon): take back a rule of a live session. Rules
    /// written in a file are edited in their file.
    pub const PERMISSION_FORGET: &str = "permission/forget";
    /// Request (client -> daemon): what a project's own rules file brings and
    /// where each rule stands on this machine — waiting, accepted or a
    /// restriction — with the fingerprint of what was shown
    /// (reglas-de-un-repositorio-ajeno D5).
    pub const PERMISSION_PROJECT_RULES: &str = "permission/project-rules";
    /// Request (client -> daemon): accept, leave or withdraw rules of a project
    /// on this machine, with the fingerprint of what was shown. Refused when
    /// the file changed since.
    pub const PERMISSION_ACCEPT_RULES: &str = "permission/accept-rules";
    /// Request: plan and create the N×M worktree assignment for a set of
    /// tasks and agents (parallel batches, serialized overlaps, races).
    pub const WORKTREE_ASSIGN: &str = "worktree/assign";
    /// Request: list the worktrees the daemon manages for a project.
    pub const WORKTREE_LIST: &str = "worktree/list";
    /// Request: remove a managed worktree (safe cleanup, dirty needs confirm).
    pub const WORKTREE_REMOVE: &str = "worktree/remove";
    /// Request: the diff of each competitor of a task against the common base.
    pub const WORKTREE_DIFF: &str = "worktree/diff";
    /// Request: apply one file from a source worktree into a target worktree
    /// (assisted merge; each application is an explicit human decision).
    pub const WORKTREE_MERGE_FILE: &str = "worktree/merge-file";
    /// Request: run one competitor's turn over its assignment worktree with
    /// that competitor's own resolved binary — the composable race primitive
    /// (flota-multiproveedor). Never ticks `tasks.md`.
    pub const WORKTREE_DISPATCH: &str = "worktree/dispatch";
    pub const WORKTREE_SETUP: &str = "worktree/setup";
    /// Request: apply a human edit to a file of the project root or of a
    /// managed worktree, through the daemon — traceable as a `human_edit`
    /// event and governed by the soft-lock concurrency policy (edit-surface,
    /// gui-tauri-paridad design D4/D5).
    pub const WORKTREE_APPLY_EDIT: &str = "worktree/apply-edit";
    /// Request: create the pre-task checkpoint of a worktree (technical ref).
    pub const CHECKPOINT_CREATE: &str = "checkpoint/create";
    /// Request: list checkpoints by change and task (ref, moment, worktree).
    pub const CHECKPOINT_LIST: &str = "checkpoint/list";
    /// Request: revert a task's worktree to its checkpoint (needs confirm).
    pub const CHECKPOINT_REVERT: &str = "checkpoint/revert";
    /// Request: record an approved out-of-tree operation against a task, so
    /// reversion can declare it irreversible (honest scope).
    pub const CHECKPOINT_RECORD_OP: &str = "checkpoint/record-op";
    /// Request: propose or apply the atomic per-task commit with traceability
    /// trailers, in supervised (preview) or autonomous (apply) mode.
    pub const COMMIT_TASK: &str = "commit/task";
    /// Request: the per-requirement verification checklist of a change (each
    /// scenario linked to a test, marked manually, or unverified).
    pub const SDD_VERIFY: &str = "sdd/verify";
    /// Request: record a manual verification of a scenario with a note.
    pub const SDD_VERIFY_MARK: &str = "sdd/verify-mark";
    /// Request: fold a change's deltas into the living truth atomically and
    /// preserve it in the dated history (gated by verification).
    pub const SDD_ARCHIVE: &str = "sdd/archive";
    /// Request: deploy agents over a change's `tasks.md`, task by task, with
    /// the full composed cycle (checkpoint → turn → commit → tick).
    pub const SDD_IMPLEMENT: &str = "sdd/implement";
    /// Request: list the method's changes (active and archived) with aggregated
    /// state (artifacts, tasks, review, verify). Read-only (navegacion-del-metodo).
    pub const CHANGE_LIST: &str = "change/list";
    /// Request: show a change — its artifacts and its deltas per capability.
    pub const CHANGE_SHOW: &str = "change/show";
    /// Request: give me the change's workshop — its branch and managed
    /// worktree — creating both from the default branch tip when absent.
    /// Idempotent by default; `unique` mints a fresh suffixed one
    /// (rama-por-change).
    pub const CHANGE_WORKSPACE: &str = "change/workspace";
    /// Request: land the workshop's branch onto the default branch. Without
    /// `confirm` it previews the commits and files that would land; conflicts
    /// are refused and aborted, never resolved (rama-por-change).
    pub const CHANGE_LAND: &str = "change/land";
    /// Request: list the living-truth capabilities with requirement/scenario counts.
    pub const SPEC_LIST: &str = "spec/list";
    /// Request: show a living-truth capability, its requirements and scenarios.
    pub const SPEC_SHOW: &str = "spec/show";
    /// Request: validate a change (engine + dry-run merge) or the whole living
    /// truth, without archiving; findings are a result, not an error.
    pub const SDD_VALIDATE: &str = "sdd/validate";
    /// Request: the projects this user has pointed Meltemi at, most recently
    /// seen first — the catalog the surfaces build their project tree from
    /// (multiproyecto-suscripciones). Read-only; nothing is discovered by
    /// walking the disk.
    pub const PROJECT_LIST: &str = "project/list";
    /// Request: add a project root to the registry explicitly — the path the
    /// client hands over, validated and canonicalized. An explicit entry, never
    /// a discovery: the daemon opens no window and walks no disk
    /// (lanzador-conversacional D6).
    pub const PROJECT_REGISTER: &str = "project/register";
    /// Request: drop a project from the registry's listing, and from nothing
    /// else. Appends a forget line to the same append-only registry that the
    /// last-wins fold resolves; no file, no session and no log is ever touched
    /// (lanzador-conversacional D6).
    pub const PROJECT_FORGET: &str = "project/forget";

    /// Request: local usage accounting, aggregated by the daemon over the
    /// session records it already keeps (analitica-consumo-local). Reads local
    /// records only; opens no network connection, ever.
    pub const ANALYTICS_USAGE: &str = "analytics/usage";
    /// Request: link a named subscription of a catalog agent — a launch
    /// profile whose env pins the provider's auth-context variable to a fresh
    /// directory — answering with the composed login gesture Meltemi never
    /// runs (vincular-suscripciones).
    pub const SUBSCRIPTION_LINK: &str = "subscription/link";
    /// Request: unlink a linked subscription. Removes the profile from the
    /// daemon-owned store only; the auth-context directory is never deleted.
    pub const SUBSCRIPTION_UNLINK: &str = "subscription/unlink";
    /// Request: change the free name of a linked subscription. The identifier
    /// and the context directory do not change (flota-en-arbol design D4).
    pub const SUBSCRIPTION_RENAME: &str = "subscription/rename";
}

/// Application error codes, outside the JSON-RPC reserved range and grouped
/// by domain: 1xxx daemon, 2xxx ACP session, 3xxx propose. Catalog:
/// `error.schema.json`.
pub mod error_codes {
    /// The client declared an unsupported contract version.
    pub const PROTOCOL_VERSION_UNSUPPORTED: i64 = 1000;
    /// A method was called before a successful `initialize`.
    pub const NOT_INITIALIZED: i64 = 1001;
    /// The daemon is shutting down and no longer accepts work.
    pub const SHUTTING_DOWN: i64 = 1002;
    /// No `agent.command` (nor `agent.id`) is configured.
    pub const AGENT_COMMAND_NOT_CONFIGURED: i64 = 2000;
    /// The selected agent is not present on this system: the configured
    /// catalog id is unknown, or its binary was not detected.
    pub const AGENT_NOT_DETECTED: i64 = 2001;
    /// The agent subprocess could not be started.
    pub const AGENT_SPAWN_FAILED: i64 = 2002;
    /// The ACP initialize negotiation with the agent failed.
    pub const AGENT_HANDSHAKE_FAILED: i64 = 2003;
    /// The given session id does not correspond to an active session.
    pub const SESSION_NOT_FOUND: i64 = 2004;
    /// A subscription link/unlink was refused: the entry declares no
    /// auth-context variable, the name is invalid or already linked, or the
    /// profile lives in hand-written configuration. The detail says which and
    /// the remedy says what to do instead (vincular-suscripciones).
    pub const SUBSCRIPTION_REFUSED: i64 = 2005;
    /// A per-session lever the resolved agent does not accept — a model or an
    /// effort its provider has no documented place for.
    ///
    /// Its own code because silence is the failure mode that matters here: a
    /// quota lever that does nothing and says nothing is worse than no lever,
    /// since the user believes they lowered their spend
    /// (modelo-y-esfuerzo-por-sesion design D3).
    pub const LEVER_NOT_SUPPORTED: i64 = 2006;
    /// A live configuration change was asked for that the agent never
    /// announced: an unknown option id, a value the option does not list, or a
    /// session whose agent announced no options at all.
    ///
    /// Distinct from [`LEVER_NOT_SUPPORTED`], which is refused *before* the
    /// session exists against what the adapter documents. This one is refused
    /// against what THIS agent said about THIS session, and it is the code that
    /// keeps Meltemi from promising a selector on the agent's behalf
    /// (modelo-y-esfuerzo-por-sesion design D2).
    pub const CONFIG_OPTION_NOT_ANNOUNCED: i64 = 2007;
    /// The derived change name already exists under `.meltemi/changes/`.
    pub const CHANGE_ALREADY_EXISTS: i64 = 3000;
    /// No change name can be derived from the given idea.
    pub const INVALID_IDEA: i64 = 3001;
    /// The project root does not exist or is not a directory.
    pub const PROJECT_ROOT_INVALID: i64 = 3002;
    /// Worktree orchestration was requested on a directory that is not a git
    /// repository (honest degradation: refuse with remedy).
    pub const WORKTREE_UNAVAILABLE: i64 = 4000;
    /// A managed-worktree or checkpoint operation was refused: the target is
    /// not one the daemon created, it has uncommitted changes, or the required
    /// confirmation was not given.
    pub const WORKTREE_REFUSED: i64 = 4001;
    /// No checkpoint exists for the requested change/task/agent.
    pub const CHECKPOINT_NOT_FOUND: i64 = 4002;
    /// The per-task commit could not be created — most often a user git hook
    /// rejected it. The hook output is surfaced verbatim; hooks are never
    /// bypassed. The task stays completed-without-commit (a visible state).
    pub const GIT_COMMIT_FAILED: i64 = 4003;
    /// Archiving was blocked: a requirement is neither verified nor excepted.
    /// The detail lists what is missing; nothing is folded.
    pub const VERIFY_INCOMPLETE: i64 = 4004;
    /// Archiving was blocked: applying the change's deltas to the living truth
    /// raised conflict diagnostics. Nothing is folded — the truth is intact.
    pub const SPEC_MERGE_CONFLICT: i64 = 4005;
    /// A `change/show`, `spec/show` or `sdd/validate` named a change or
    /// capability that does not exist under `.meltemi/`. Nothing is read further.
    pub const ARTIFACT_NOT_FOUND: i64 = 4006;
    /// An `analytics/usage` query is unusable as written (inverted range,
    /// unparseable bound, empty limit). It is refused with a remedy rather than
    /// silently replaced by a default period.
    pub const USAGE_QUERY_INVALID: i64 = 5000;
    /// Identity could not be answered: no `[identity]` table, no mesh client
    /// where it was named, or a client that is there and not signed in. A new
    /// domain (6xxx: identity and mesh) rather than a reuse, because none of the
    /// existing families is about a tool the user owns and Meltemi only reads
    /// (identidad-propia design D9).
    pub const IDENTITY_UNAVAILABLE: i64 = 6000;
    /// `permission/accept-rules` came with the fingerprint of a listing that
    /// is not what the project's rules file brings now: it changed after it was
    /// read, and a person accepts what they saw. Nothing changed. A domain of
    /// its own (7xxx: permission rules), because none of the others is about
    /// what a person consents to (reglas-de-un-repositorio-ajeno D5).
    pub const PROJECT_RULES_CHANGED: i64 = 7000;
}

/// Structured `error.data` payload: `{ kind, detail, remedy }` (D11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorData {
    /// Machine-readable error kind, stable across daemon versions.
    pub kind: String,
    /// Human-readable English detail of what went wrong.
    pub detail: String,
    /// Actionable English suggestion for how to fix it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remedy: Option<String>,
    /// The fleet agents detected on this system, when the error is a refusal
    /// to resolve one (2000/2001). A surface can then offer a choice instead of
    /// transcribing a lament (lanzador-conversacional D7). An empty list is
    /// itself an answer — the fleet was consulted and nothing was found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidates: Option<Vec<AgentCandidate>>,
    /// The lever a session refused when it opened, when the error is that
    /// refusal (2007): the same record its log keeps, so a surface can say it
    /// in its own words (modelo-por-opcion-anunciada design D4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lever_refused: Option<LeverRefusal>,
    /// Why linking, renaming or unlinking a subscription was refused (2005),
    /// and which field it is about: a surface says it in its own language,
    /// beside that field, without reading the prose (flota-en-arbol design D5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription_refused: Option<SubscriptionRefusal>,
}

/// Why a subscription was not linked, renamed or unlinked.
///
/// A daemon may learn a reason a client does not know yet: it reads here as
/// [`SubscriptionRefusalReason::Unknown`] rather than failing the whole error,
/// and the surface falls back on the prose, which is always there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionRefusalReason {
    /// No free name, or nothing but blanks, and no identifier either.
    LabelEmpty,
    /// The free name is longer than the limit.
    LabelTooLong,
    /// The free name holds a line break or another control character.
    LabelInvalid,
    /// Another configuration of the same agent reads the same.
    LabelTaken,
    /// The identifier the client fixed is not a safe path component.
    NameInvalid,
    /// The identifier the client fixed names an agent or another profile.
    NameTaken,
    /// The agent declares no context variable and the client gave none.
    ContextVarRequired,
    /// The context variable the client gave is not one a provider documents.
    ContextVarInvalid,
    /// The agent is not in the fleet catalog.
    AgentUnknown,
    /// The profile lives in hand-written configuration, not in the store.
    HandWritten,
    /// No profile by that identifier.
    NotFound,
    /// A reason this build does not know. Never sent by this build.
    #[serde(other, skip_serializing)]
    Unknown,
}

impl SubscriptionRefusalReason {
    /// The field the reason is about, when it is about one.
    #[must_use]
    pub fn field(self) -> Option<SubscriptionRefusalField> {
        match self {
            Self::LabelEmpty | Self::LabelTooLong | Self::LabelInvalid | Self::LabelTaken => {
                Some(SubscriptionRefusalField::Label)
            }
            Self::NameInvalid | Self::NameTaken => Some(SubscriptionRefusalField::Name),
            Self::ContextVarRequired | Self::ContextVarInvalid => {
                Some(SubscriptionRefusalField::ContextVar)
            }
            Self::AgentUnknown | Self::HandWritten | Self::NotFound | Self::Unknown => None,
        }
    }
}

/// The request field a subscription refusal is about, by its contract name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SubscriptionRefusalField {
    /// The free name.
    Label,
    /// The identifier.
    Name,
    /// The provider's context variable.
    ContextVar,
    /// A field this build does not know. Never sent by this build.
    #[serde(other, skip_serializing)]
    Unknown,
}

/// A refused link, rename or unlink, as data (2005).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionRefusal {
    /// The stable, machine-readable reason.
    pub reason: SubscriptionRefusalReason,
    /// The field the reason is about; absent when it is about none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<SubscriptionRefusalField>,
}

impl From<SubscriptionRefusalReason> for SubscriptionRefusal {
    fn from(reason: SubscriptionRefusalReason) -> Self {
        Self {
            reason,
            field: reason.field(),
        }
    }
}

/// One agent offered as a way out of a resolution refusal. It carries the very
/// vocabulary `fleet/list` publishes, computed by the same detection path, so
/// the error and the Fleet view cannot disagree. Ids, detection and remedies
/// only: never an environment value, a credential path or anything shaped like
/// a secret (constitution §2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentCandidate {
    /// Stable catalog identifier, the same one `agent.id` selects.
    pub id: String,
    /// Whether this agent's pilot point was found on this system.
    pub detected: bool,
    /// The composed install state across its layers.
    pub install_state: FleetInstallState,
    /// Which layer is missing and what to do about it, in one sentence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remedy: Option<String>,
    /// The exact command that installs the missing layer. Data, never run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remedy_command: Option<String>,
}

/// Identification of one side of the connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerInfo {
    /// Peer name (e.g. `meltemid`, `meltemi-devclient`).
    pub name: String,
    /// Peer version string.
    pub version: String,
}

/// Params of `initialize`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitializeParams {
    /// The contract version the client speaks.
    pub protocol_version: u32,
    /// Client identification.
    pub client: PeerInfo,
}

/// Result of `initialize`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitializeResult {
    /// The negotiated contract version.
    pub protocol_version: u32,
    /// Daemon identification.
    pub daemon: PeerInfo,
}

/// Lifecycle state of an agent session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    /// The agent subprocess is being launched / handshaked.
    Starting,
    /// The session is running a turn.
    Active,
    /// The session is blocked on a permission decision.
    WaitingPermission,
    /// The session finished its turn and is alive, waiting for the next
    /// instruction: its agent subprocess and ACP connection are intact and a
    /// directed instruction runs as the next turn without resuming anything.
    ///
    /// Distinct from `WaitingPermission`, which is blocked on a decision the
    /// user owes the agent; here the agent owes nothing and the user is simply
    /// thinking (sesion-que-espera).
    WaitingInstruction,
    /// The session has finished.
    Ended,
    /// The session had no recorded end (the daemon stopped mid-session): it is
    /// inspectable, and resumable only if the agent supports session load.
    Interrupted,
}

impl SessionState {
    /// Whether the session is ALIVE — it holds an agent subprocess and takes a
    /// directed instruction without resuming anything.
    ///
    /// An exhaustive `match`, not a list of the live ones, so that adding a
    /// state is a compile error here instead of a silent miscount wherever
    /// someone kept their own positive list (sesion-que-espera design D6).
    #[must_use]
    pub fn is_live(self) -> bool {
        match self {
            Self::Starting | Self::Active | Self::WaitingPermission => true,
            // Between turns, not over.
            Self::WaitingInstruction => true,
            Self::Ended | Self::Interrupted => false,
        }
    }
}

/// One active session, as reported by `status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    /// Meltemi session identifier.
    pub session_id: String,
    /// The official agent binary and arguments (program first).
    pub agent_command: Vec<String>,
    /// Current lifecycle state.
    pub state: SessionState,
}

/// Result of `status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusResult {
    /// Daemon version string.
    pub daemon_version: String,
    /// Seconds since the daemon started.
    pub uptime_seconds: u64,
    /// Active sessions.
    pub sessions: Vec<SessionSummary>,
}

/// Serde default for an integration level field (level 1).
fn one() -> u8 {
    1
}

/// One agent's persisted conformance result: the verified level and per-level
/// criteria outcomes, stamped with the run date and the agent version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConformanceResult {
    /// The catalog id the run verified.
    pub agent_id: String,
    /// The highest level whose criteria all passed.
    pub verified_level: u8,
    /// The agent version reported at handshake, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_version: Option<String>,
    /// When the run concluded (RFC 3339, UTC).
    pub run_at: String,
    /// Per-criterion pass/fail, keyed by a stable criterion name.
    pub criteria: Vec<ConformanceCriterion>,
}

/// One conformance criterion outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConformanceCriterion {
    /// The integration level this criterion belongs to.
    pub level: u8,
    /// A stable criterion name (from the scenario it verifies).
    pub name: String,
    /// Whether it passed.
    pub passed: bool,
}

/// Params of `session/list`: filters over the sessions of a project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionListParams {
    /// Restrict to one project root; when absent, list across projects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_root: Option<String>,
    /// Restrict to one lifecycle state (e.g. only `ended` or `interrupted`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<SessionState>,
    /// Cap the number returned (most recent first).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// One session (active or historical) as reported by `session/list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    /// Meltemi session identifier.
    pub session_id: String,
    /// The agent binary and arguments (program first).
    pub agent_command: Vec<String>,
    /// Absolute repository root the session ran in.
    pub project_root: String,
    /// Current or final lifecycle state.
    pub state: SessionState,
    /// The integration level the session ran at (1-4).
    #[serde(default = "one")]
    pub level: u8,
    /// The final turn status, when the session ended cleanly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_status: Option<TurnStatus>,
    /// Start timestamp (RFC 3339, UTC).
    pub started_at: String,
    /// End timestamp, when the session ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<String>,
    /// Whether the session can be resumed (the agent announced session load
    /// and the agent session id is known).
    pub resumable: bool,
    /// The catalog id the session's agent resolved to, when the resolution
    /// named one (multiproyecto-suscripciones design D4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// The launch profile — the "subscription" — the session ran under. The
    /// NAME only: no field ever carries the profile's env overlay (§2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// The name that profile is shown by TODAY, resolved when listing: its
    /// free name, or its identifier when it has none (flota-en-arbol design
    /// D10). Absent when the session ran under no profile, when the profile no
    /// longer exists — `profile` still says which it was — and from a daemon
    /// that predates free names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_label: Option<String>,
    /// What the session is about, derived by the daemon from the instruction
    /// that opened it. Absent when no user sentence started the session — a
    /// dispatched race lane — and for sessions recorded before titles existed
    /// (titulo-de-sesion design D1, D2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The autonomy mode the session declared, when it declared one. Absent is
    /// not a fourth mode: it means the user's rules decide alone
    /// (modos-de-autonomia design D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<AutonomyMode>,
    /// The model that EFFECTIVELY governed this session, so a surface can show
    /// what ran instead of what was asked for. Absent means none was declared —
    /// shown as absent rather than as a guess (modelo-y-esfuerzo design D5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The effort that effectively governed, on the same terms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// The conversation this session is a stretch of: the id of its first
    /// stretch. A session that continues none names itself, and a chain of
    /// `resumedFrom` written before conversations existed is the conversation
    /// of its root. Absent only from a daemon built before the field
    /// (conversacion-que-continua design D2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    /// How this session continues the stretch before it; absent for a first
    /// stretch. A session resumed before the field existed is `resumed`:
    /// loading the agent's session was the only way to continue there was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continuity: Option<Continuity>,
}

/// A front-matter value of a harness piece, in the two shapes that exist.
///
/// Untagged because the two shapes are already unambiguous on the wire — a
/// string or an array of strings — and a discriminator would be ceremony a
/// reader does not need.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum HarnessValue {
    /// `key: value`
    Scalar(String),
    /// `key: [a, b, c]`
    List(Vec<String>),
}

/// One front-matter entry of a harness piece, in the order it was written.
///
/// Every entry travels, including the ones the core does not use: they were
/// written on purpose, and a view that dropped them would hide what their
/// author put there (harness-global-y-por-agente design D2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessField {
    /// The key, verbatim.
    pub key: String,
    /// The value, verbatim.
    pub value: HarnessValue,
}

/// The scope a harness piece came from.
///
/// A closed set because these four are the product's own layers, not a
/// third party's vocabulary: `user`, `user_agent`, `project`, `project_agent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarnessLayer {
    /// The user's own harness.
    User,
    /// The user's harness for one agent.
    UserAgent,
    /// The project's harness.
    Project,
    /// The project's harness for one agent.
    ProjectAgent,
}

/// Where a piece was found: its layer, the agent that layer is specific to when
/// it is one, and the file itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessOrigin {
    /// The layer it came from.
    pub layer: HarnessLayer,
    /// The agent the layer is specific to, when it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The file, so a reader can open what they are looking at.
    pub path: String,
}

/// One rule of the effective harness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessRule {
    /// The rule's identity: the name of its directory.
    pub name: String,
    /// Where the governing version came from.
    pub origin: HarnessOrigin,
    /// Its front-matter, entries in source order, every key included.
    pub front_matter: Vec<HarnessField>,
    /// Why it cannot be projected, when it cannot. Empty means it governs.
    #[serde(default)]
    pub problems: Vec<String>,
    /// The same rule as found in less specific layers, most general first —
    /// the answer to "why is mine not the one applying".
    #[serde(default)]
    pub shadowed: Vec<HarnessOrigin>,
}

/// A per-agent directory whose identifier the fleet catalog does not know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessUnknownAgent {
    /// The identifier as the directory spells it.
    pub id: String,
    /// The directory, so it can be found and renamed.
    pub path: String,
}

/// Params of `harness/effective`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessEffectiveParams {
    /// The project to include. Absent means only the user's own scopes, which
    /// is what "what do I have globally" means.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_root: Option<String>,
    /// The agent to narrow to. Absent means every agent's pieces are included.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
}

/// Result of `harness/effective`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessEffectiveResult {
    /// The rules, by name. Includes the ones that cannot be projected, with
    /// their diagnostic: a view that only listed what governs would leave "why
    /// is mine missing" unanswered.
    pub rules: Vec<HarnessRule>,
    /// Per-agent directories the catalog does not know. Reported rather than
    /// read: writing for an agent the core cannot name is writing blind.
    #[serde(default)]
    pub unknown_agents: Vec<HarnessUnknownAgent>,
}

/// One selectable value of a `select` session configuration option, as the
/// agent announced it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionConfigValue {
    /// The value's identifier — what is sent back to choose it.
    pub id: String,
    /// Human-readable label the agent gave it.
    pub name: String,
    /// The agent's own description, when it sent one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// The shape of a session configuration option, mirroring ACP's own two kinds.
///
/// Carried as a discriminated union rather than flattened into loose fields
/// because the kind is what decides how a chosen value is read: an option the
/// agent announced as boolean accepts nothing but the two words, and one it
/// announced as a select accepts nothing but a value it listed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SessionConfigKind {
    /// A single-value selector.
    Select {
        /// The value in force right now, by id.
        current_value: String,
        /// Everything the agent said can be chosen.
        values: Vec<SessionConfigValue>,
    },
    /// An on/off toggle.
    Boolean {
        /// The value in force right now.
        current_value: bool,
    },
}

/// One session configuration option the agent announced when the session
/// opened (ACP `session/new` response), relayed verbatim.
///
/// Meltemi adds nothing to this list and invents no entry for it: it has no
/// catalogue of models of its own, and one embedded here would be the core
/// assuming a provider (§5) and rotting silently with every model released
/// (modelo-y-esfuerzo design D1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionConfigOption {
    /// The option's identifier — what is sent back to set it.
    pub id: String,
    /// Human-readable label the agent gave it.
    pub name: String,
    /// The agent's own description, when it sent one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The ACP category verbatim (`model`, `mode`, `model_config`,
    /// `thought_level`, or whatever else the agent sent). A string and not an
    /// enum because ACP leaves the space open and requires clients to handle
    /// categories they do not know — a closed enum here would turn the next
    /// category the spec adds into a parse failure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// The option's shape and current state.
    #[serde(flatten)]
    pub kind: SessionConfigKind,
}

/// Params of `session/set-config-option`: change one announced option on a live
/// session, without relaunching it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSetConfigOptionParams {
    /// The live session whose option to set.
    pub session_id: String,
    /// The option's id, as the agent announced it.
    pub option_id: String,
    /// The chosen value: for a select, the id of one of the announced values;
    /// for a boolean, `true` or `false`.
    ///
    /// One string, and which of the two it means is decided by the kind the
    /// AGENT announced for this option — never by the caller and never by a
    /// guess. The daemon checks the value against that declaration and refuses
    /// what it does not match, so a select that happens to list a value called
    /// `true` is still resolved as a select.
    pub value: String,
}

/// Result of `session/set-config-option`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSetConfigOptionResult {
    /// The options as the AGENT reports them after the change — its answer,
    /// not our projection of what we asked for. An agent that clamps, renames
    /// or reorders is reported as it actually is.
    pub options: Vec<SessionConfigOption>,
}

/// Result of `session/list`, most recent first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionListResult {
    /// The sessions matching the filters.
    pub sessions: Vec<SessionInfo>,
}

/// Params of `session/log`: a paginated slice of a session's JSONL log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionLogParams {
    /// The project the session belongs to (locates the log on disk).
    pub project_root: String,
    /// The session whose log to read.
    pub session_id: String,
    /// First line to return (0-based); defaults to 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u32>,
    /// Maximum lines to return; defaults to a daemon-chosen page size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// Result of `session/log`: raw JSONL lines plus paging metadata, so a client
/// can page backward through a long transcript without reading the daemon's
/// disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionLogResult {
    /// The session id echoed back.
    pub session_id: String,
    /// Total number of lines in the log.
    pub total: u32,
    /// Offset of the first returned line.
    pub offset: u32,
    /// The raw JSONL lines in `[offset, offset + lines.len())`.
    pub lines: Vec<String>,
}

/// Params of `session/changes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionChangesParams {
    /// The project the session belongs to, or its lane. Without it the session
    /// is looked up in every project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_root: Option<String>,
    /// The session whose folder to compare.
    pub session_id: String,
}

/// Why a session's folder cannot be compared against anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoPointReason {
    /// The folder is not a git repository.
    NotAGitRepo,
    /// It is one with nothing committed.
    NoHistory,
    /// The session has no restore point on record.
    NotTaken,
    /// The point was taken and its ref no longer resolves.
    Gone,
    /// The folder the session ran in no longer exists.
    TreeGone,
}

/// What a session's folder is compared against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangesPointKind {
    /// The snapshot the daemon took before the session's first turn.
    Checkpoint,
    /// The revision a lane was cut from: what `worktree/diff` compares against.
    LaneBase,
}

/// The point a session's changes are counted from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangesPoint {
    pub kind: ChangesPointKind,
    /// The commit compared against.
    pub rev: String,
    /// The technical ref of a checkpoint. Absent for a lane's base.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_ref: Option<String>,
    /// When the checkpoint was taken. Absent for a lane's base, which is a
    /// revision and not a snapshot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_at: Option<String>,
    /// The session that took the checkpoint: this one, or the earlier stretch
    /// of the conversation it continues.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}

/// How a file differs from the point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
    /// Moved with its content intact. A file moved and edited is one deleted
    /// and one added.
    Renamed,
    /// The only kind of an answer with no point: the log says the agent wrote
    /// to the file, and nothing says how it differs.
    Touched,
}

/// One file of `session/changes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangedFile {
    /// Relative to the session's folder, with `/`. Only a `touched` file
    /// outside that folder is absolute.
    pub path: String,
    pub kind: ChangeKind,
    /// Where a renamed file was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_path: Option<String>,
    /// Lines added. Absent when they were not counted: a binary file, one past
    /// the counting bound, or a touched one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added: Option<u32>,
    /// Lines removed, on the same terms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed: Option<u32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub binary: bool,
    /// Whether the file's name says it usually holds secrets. `session/diff`
    /// does not send the content of such a file.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
}

/// Result of `session/changes`: every file that changed in the session's
/// folder since its point, whoever changed it — or, with no point, why there
/// is none and the files the log says the agent wrote to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionChangesResult {
    pub session_id: String,
    /// The folder that was compared: the one the session works in.
    pub tree: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<ChangesPoint>,
    /// Present exactly when `point` is absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_point: Option<NoPointReason>,
    /// The files, by path, cut at the daemon's bound.
    pub files: Vec<ChangedFile>,
    /// How many files changed in all: more than `files` holds when it was cut.
    pub total: u32,
    /// Lines added over every file that was counted.
    pub added: u64,
    /// Lines removed, on the same terms.
    pub removed: u64,
    /// Whether `files` was cut.
    pub truncated: bool,
}

/// Params of `session/diff`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDiffParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_root: Option<String>,
    pub session_id: String,
    /// A `path` of `session/changes`: relative to the session's folder.
    pub path: String,
}

/// Result of `session/diff`. Never an error for a file that cannot be shown:
/// the reason is a field, and the diff is empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDiffResult {
    pub session_id: String,
    pub path: String,
    /// The unified diff of the file from the point, without control
    /// characters. Empty when the file did not change, is binary, is withheld,
    /// or there is no point.
    pub diff: String,
    /// Whether the diff was cut, at its end or inside a line.
    pub truncated: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub binary: bool,
    /// Whether the content was withheld because the file's name says it
    /// usually holds secrets.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_point: Option<NoPointReason>,
}

/// Params of `fleet/list`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetListParams {
    /// Absolute path of a project root; when given, the response marks the
    /// agent that project's configuration selects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_root: Option<String>,
}

/// Where a fleet catalog entry comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FleetAgentSource {
    /// The bundled registry snapshot.
    Registry,
    /// A user-declared agent (`[[fleet.custom]]` in config).
    Custom,
    /// A launch profile (`[[fleet.profile]]`): a catalog agent under a selected
    /// auth context (flota-multiproveedor).
    Profile,
}

/// Where a per-session agent resolution came from (flota-multiproveedor).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FleetResolutionSource {
    /// A launch profile matched by name.
    Profile,
    /// A catalog id matched by name.
    Catalog,
    /// The project-configured agent (the free-label fallback).
    Configured,
}

/// The period grain of a usage aggregation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageGranularity {
    Day,
    Week,
    Month,
    /// One cell per dimension combination for the whole range (the default).
    #[default]
    Total,
}

/// Parameters of `analytics/usage` (analitica-consumo-local D5).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsUsageParams {
    /// The project to account for; absent aggregates every project with
    /// records in the user's data directory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_root: Option<String>,
    /// Inclusive lower bound (RFC 3339).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    /// Exclusive upper bound (RFC 3339).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    /// Period grain; absent means `total`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub granularity: Option<UsageGranularity>,
    /// Keep only cells whose effective binary matches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// Keep only cells of this launch profile (subscription).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// Maximum cells to return; the response declares when it truncated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// The closed, declared set of activity metrics of a cell (design D2). Adding
/// a fact here is a future delta, never a silent extension.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageActivity {
    pub sessions: u32,
    /// Sessions with a recorded end.
    pub sessions_closed: u32,
    /// Sessions with no recorded end (interrupted or still running).
    pub sessions_open: u32,
    /// Seconds of closed sessions only: an open session is never extrapolated.
    pub active_seconds: u64,
    pub prompts: u32,
    /// Completed turns by stop reason (the reason is the key).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub turns_by_stop_reason: BTreeMap<String, u32>,
    pub permissions_requested: u32,
    pub permissions_approved: u32,
    pub permissions_denied: u32,
    pub permissions_expired: u32,
    pub human_edits: u32,
    pub commits: u32,
    pub checkpoints: u32,
    pub errors: u32,
    /// Turns declared empty in the folded records (turno-vacio-es-error
    /// design D7). Zero when there were none.
    #[serde(default)]
    pub empty_turns: u32,
}

/// Measured token counters. Every field is optional on purpose: a counter the
/// official output did not declare stays absent and MUST NOT become zero.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageTokens {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_input: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
}

impl UsageTokens {
    /// Whether no counter at all was measured (so the field is reported absent).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.input.is_none()
            && self.output.is_none()
            && self.cached_input.is_none()
            && self.reasoning.is_none()
            && self.total.is_none()
    }
}

/// Why a session contributed no measured tokens. Stable set (design D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageUnreportedKind {
    /// The session ran over ACP and its agent reported no usage over the
    /// protocol.
    ProtocolCarriesNoUsage,
    /// The session ran over ACP and its agent reported what the protocol
    /// carries — the context it holds and the cost it declares — which is not
    /// consumption, so its tokens stay absent (usage-desde-acp design D5).
    ProtocolCarriesContextNotConsumption,
    /// The integration level runs no process (level 4, artifacts only).
    LevelRunsNoProcess,
    /// A level-3 run whose structured output declared no counters.
    StreamDeclaredNoCounters,
}

/// One reason with how many sessions it accounts for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageUnreportedReason {
    pub kind: UsageUnreportedKind,
    pub sessions: u32,
}

/// How much of the activity a token figure was computed over (design D4).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageCoverage {
    /// Sessions that contributed measured counters.
    pub measured_sessions: u32,
    /// Sessions with no usage data at all.
    pub unreported_sessions: u32,
    /// Why each unreported session has no data.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<UsageUnreportedReason>,
}

/// One currency of the cost the agents declared over ACP (usage-desde-acp
/// design D4): each contributing conversation's last cumulative figure,
/// summed. Never converted, and never a price of Meltemi's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentReportCost {
    /// The currency as the agent sent it — ISO 4217 by the protocol, not
    /// validated here.
    pub currency: String,
    /// The sum, in that currency.
    pub amount: f64,
    /// How many sessions contributed to it.
    pub sessions: u32,
}

/// What the agents reported over ACP (`usage_update`) for the sessions of a
/// cell (usage-desde-acp design D1, D2, D4): the fullest context and the cost
/// per currency. The agents' own figures, relayed: never consumption, never
/// converted, never priced by Meltemi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentReport {
    /// Sessions whose agent reported usage over the protocol.
    pub sessions: u32,
    /// Tokens in context in the fullest report — the largest share of its
    /// window. A maximum, not a sum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_used: Option<u64>,
    /// The window of that same report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_size: Option<u64>,
    /// The cost per currency, sorted by currency; absent when no session
    /// declared one (never zero).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cost: Vec<AgentReportCost>,
}

/// The agents' report over the returned cells: sums only, like every other
/// total (usage-desde-acp design D4). The context is a maximum, so it is not
/// here.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentReportTotals {
    /// Sessions whose agent reported usage over the protocol.
    pub sessions: u32,
    /// The cost per currency, sorted by currency.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cost: Vec<AgentReportCost>,
}

/// One aggregation cell: project × agent × profile × period (design D2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageCell {
    pub project_key: String,
    pub project_root: String,
    /// The effective binary that ran — what happened, not what config promised.
    pub agent: String,
    /// The catalog id, when the resolution named one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// The launch profile (subscription) by name, when the resolution used one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// The integration level, an attribute of the cell rather than a dimension.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    /// The period label: `2026-07-24`, `2026-W30`, `2026-07` or `total`.
    pub period: String,
    pub activity: UsageActivity,
    /// Measured counters; absent when nothing was measured (never zeroed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<UsageTokens>,
    pub coverage: UsageCoverage,
    /// What the agents reported over the protocol; absent when no session of
    /// the cell reported (usage-desde-acp).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_report: Option<AgentReport>,
}

/// Facts that could not be attributed to an agent or a profile. They live in
/// their own bucket and are never spread over the attributed cells (design D2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageUnattributed {
    pub project_key: String,
    pub project_root: String,
    pub period: String,
    /// Human edits applied with no session active on the tree.
    pub human_edits: u32,
}

/// A stable disclosure key. The daemon emits keys; each surface renders the
/// text from its own ES/EN catalog (design D6) — the daemon is no translator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UsageDisclosure {
    /// Activity is folded from the local session logs and index.
    ActivityFromLocalRecords,
    /// Tokens come only from counters the official output reported.
    TokensOnlyWhenOfficialOutputReports,
    /// Quota, balance and billing of the provider account are not visible.
    NoQuotaBalanceOrBilling,
    /// Nothing is estimated: an absent counter stays absent.
    NothingIsEstimated,
    /// No data leaves this machine.
    NothingLeavesThisMachine,
    /// Context and cost are what each agent reported over the protocol;
    /// Meltemi only sums the cost per currency — it estimates, converts and
    /// prices nothing — and a cumulative cost may include spending from
    /// before the range (usage-desde-acp design D6).
    AgentReportedContextAndCost,
}

/// Result of `analytics/usage`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsUsageResult {
    pub cells: Vec<UsageCell>,
    /// Unattributed facts, per project and period.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unattributed: Vec<UsageUnattributed>,
    /// Sum of the returned cells, with the coverage of its token figures.
    pub totals: UsageTotals,
    /// True when `limit` cut the cell list — declared, never silent.
    pub truncated: bool,
    /// The honesty disclosure, as stable keys.
    pub disclosure: Vec<UsageDisclosure>,
}

/// Totals over the returned cells.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageTotals {
    pub cells: u32,
    pub activity: UsageActivity,
    /// Measured tokens only; absent when nothing was measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<UsageTokens>,
    pub coverage: UsageCoverage,
    /// The agents' report summed over the returned cells; absent when none
    /// reported (usage-desde-acp).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_report: Option<AgentReportTotals>,
}

/// Parameters of `project/list`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectListParams {
    /// Keep only the projects whose root still exists on disk.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub existing_only: Option<bool>,
}

/// One registered project (multiproyecto-suscripciones design D4).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInfo {
    /// The stable key the daemon derives from the canonical root.
    pub project_key: String,
    /// Absolute repository root, as it was used.
    pub root: String,
    /// Whether that root still exists on this machine.
    pub exists: bool,
    pub first_seen_at: String,
    pub last_seen_at: String,
    /// Sessions recorded for this project (historical included).
    pub sessions_total: u32,
    /// Sessions of the project running right now (starting, active, or waiting
    /// on a permission). Zero is a fact, not an omission: a project with no live
    /// session is still listed (multiproyecto-suscripciones).
    #[serde(default)]
    pub active_sessions: u32,
    /// How many of them can be resumed.
    pub resumable_sessions: u32,
    /// How many rules of the project's file wait for acceptance on this
    /// machine (reglas-de-un-repositorio-ajeno D6). Zero for a project with no
    /// rules file; a daemon before the field does not say it.
    #[serde(default)]
    pub rules_waiting: u32,
    /// How many of those nobody saw yet.
    #[serde(default)]
    pub rules_new: u32,
}

/// Result of `project/list`, most recently seen first.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectListResult {
    pub projects: Vec<ProjectInfo>,
}

/// Params of `project/register`: point Meltemi at a directory explicitly,
/// before anything has ever run in it (lanzador-conversacional D6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRegisterParams {
    /// The directory to register. It must exist and be a directory; the daemon
    /// canonicalizes it before storing, creates nothing inside it, and does not
    /// require it to hold `.meltemi/` — registering is aiming the tool at a
    /// folder, not initializing it as a project.
    pub root: String,
}

/// Result of `project/register`: the registered project in the very shape
/// `project/list` reports, so a surface can show the row without asking again.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRegisterResult {
    /// The project as the registry now holds it, with its canonical root.
    pub project: ProjectInfo,
}

/// Params of `project/forget`: drop a project from the registry's listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectForgetParams {
    /// The project root to forget. It need not exist on disk — a root that
    /// vanished is precisely the one worth forgetting, so a registry that
    /// demanded a canonicalizable path would make it unforgettable.
    pub root: String,
}

/// Result of `project/forget`. Nothing on disk is deleted either way: the
/// project's sessions, its logs and its analytics are all still there, and it
/// reappears in the listing the moment it is used or registered again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectForgetResult {
    /// Whether the registry was listing that root and no longer does. `false`
    /// says it was not listed to begin with.
    pub forgotten: bool,
}

/// Params of `subscription/link`: link a named subscription of a catalog
/// agent with a provider-supported context directory.
///
/// A client names the configuration with `label`, a free name, and the daemon
/// derives the identifier from it; or it fixes the identifier itself in `name`,
/// which is what every client did before `label` existed. One of the two is
/// required (flota-en-arbol design D4).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionLinkParams {
    /// The catalog id of the agent the subscription runs (e.g. a level-2
    /// entry). Free labels and profiles are not linkable targets.
    pub agent: String,
    /// The identifier of the link — it becomes the profile name and the context
    /// directory's name, so it must be a safe path component (kebab-case).
    /// Absent, the daemon derives it from `label`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The free name shown for the configuration: 1 to 60 characters on one
    /// line. Absent, the configuration is called by its identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The provider's directory override for a manual profile. Built-in
    /// isolation metadata takes precedence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_var: Option<String>,
    /// Ask without doing: the answer carries the identifier the link would get
    /// and whether it would reuse a directory, and nothing is created. The same
    /// rules and the same refusals as the real link apply.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dry_run: bool,
}

/// The composed authentication gesture: everything the human needs to log the
/// provider's own binary into the linked context. Meltemi composes it and
/// never runs it — the binary authenticates itself (§2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginGesture {
    /// The environment variable that redirects the provider's auth context.
    pub var: String,
    /// The absolute path of the linked context directory (the value).
    pub value: String,
    /// The provider's documented login gesture, as registry data.
    pub hint: String,
    /// The gesture as one POSIX shell line (`VAR=value <hint>`).
    pub posix: String,
    /// The gesture as PowerShell lines (`$env:VAR = "value"; <hint>`).
    pub powershell: String,
}

/// Result of `subscription/link`: the profile now listed by the catalog plus
/// the login gesture. The context directory was created empty; Meltemi never
/// reads what the provider stores in it afterwards.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionLinkResult {
    /// The profile name the resolver now honors: the identifier, given by the
    /// client or derived from the free name.
    pub profile: String,
    /// The underlying catalog agent the profile launches.
    pub agent: String,
    /// The composed authentication gesture for the human to run.
    pub gesture: LoginGesture,
    /// The name a surface shows for the configuration: the free name, or the
    /// identifier when the client gave none. Absent from a daemon that predates
    /// free names; the identifier stands in for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Whether the context directory was already there, left behind by a link
    /// that was undone: it is reused untouched, with whatever session the
    /// provider's CLI kept in it. The daemon only asks whether it exists.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reuses_context_dir: bool,
    /// Whether this answers a `dryRun`: nothing was created.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dry_run: bool,
}

/// Params of `subscription/unlink`: undo a linked subscription by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionUnlinkParams {
    /// The linked profile name to remove from the daemon-owned store.
    pub name: String,
}

/// Result of `subscription/unlink`. The auth-context directory is NEVER
/// deleted — whatever the provider stored there is not Meltemi's to destroy —
/// and the response names the path left behind so the human can decide.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionUnlinkResult {
    /// The unlinked profile name.
    pub profile: String,
    /// The context directory left behind, untouched.
    pub context_dir: String,
}

/// Params of `subscription/rename`: give a linked subscription another free
/// name. Only a subscription of the daemon-owned store is renamed; one written
/// by hand refuses with the file to change it in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionRenameParams {
    /// The identifier of the subscription: its profile name, which stays.
    pub name: String,
    /// The new free name: 1 to 60 characters on one line.
    pub label: String,
}

/// Result of `subscription/rename`. The identifier is the one that was asked
/// for: renaming never moves a subscription or its context directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionRenameResult {
    /// The identifier, unchanged.
    pub profile: String,
    /// The underlying catalog agent the profile launches.
    pub agent: String,
    /// The name a surface shows from now on.
    pub label: String,
}

/// Which layer of an entry a detection result describes: the provider's own
/// official CLI, or the ACP adapter Meltemi can actually pilot
/// (flota-deteccion-guia design D1/D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FleetLayerKind {
    /// The provider's official CLI, as the user installs it.
    Cli,
    /// The ACP adapter that puts a level-2 agent on the protocol.
    Adapter,
}

/// Where a detected layer's binary came from (adaptadores-propios-acp design
/// D8). Reported beside the absolute path, so a find is never anonymous: the
/// same binary name can exist in several places, and which one won decides what
/// a launch will execute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FleetLayerSource {
    /// Found by name on the user's `PATH`.
    Path,
    /// Found at one of the candidate paths the registry declares.
    CandidatePath,
    /// Found beside the running daemon: the layer travels in Meltemi's own
    /// installers rather than being installed separately.
    Bundled,
}

/// One detected (or missing) layer of a fleet entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetLayer {
    pub kind: FleetLayerKind,
    /// The binary name the registry declares for this layer.
    pub bin: String,
    /// Whether the layer was found on this system.
    pub detected: bool,
    /// Absolute path of the found binary; present only when detected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_path: Option<String>,
    /// The find is evidence of an installation but not a launchable target
    /// (a Windows `.ps1` shim): honest, never handed to a launch.
    #[serde(default)]
    pub evidence_only: bool,
    /// The install command the registry declares for this layer, shown to the
    /// user and never executed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install: Option<String>,
    /// Whether the registry declares this layer as travelling in Meltemi's own
    /// installers. Such a layer has no third-party install command: its remedy
    /// is to reinstall or repair Meltemi.
    #[serde(default)]
    pub bundled: bool,
    /// Where the find came from; present only when the layer was detected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<FleetLayerSource>,
}

/// The composed install state of an entry across its layers (design D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FleetInstallState {
    /// The pilot point is present (and the official CLI too, when declared).
    Ready,
    /// The official CLI is installed; the ACP adapter is missing.
    AdapterMissing,
    /// The adapter is installed; the official CLI is not.
    CliMissing,
    /// Nothing was found for this entry.
    NotDetected,
    /// Something is installed, but no launchable target exists.
    NotLaunchable,
}

/// How sanctioned the declared integration path is (design D6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FleetLegalStatus {
    /// The provider documents and supports this path.
    Sanctioned,
    /// Not documented, not forbidden.
    Tolerated,
    /// Known restrictions apply: the note says which.
    Grey,
}

/// One agent of the fleet catalog, as reported by `fleet/list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetAgent {
    /// Stable catalog identifier (selectable via `agent.id` in config).
    pub id: String,
    /// Human-readable agent name.
    pub display_name: String,
    /// Where this entry comes from.
    pub source: FleetAgentSource,
    /// Declared Meltemi integration level (1 native ACP, 2 adapter,
    /// 3 structured headless, 4 artifacts).
    pub integration_level: u8,
    /// The level verified by the last conformance run, when one is recorded.
    /// Absent means declared-but-unverified (shown distinctly in surfaces).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_level: Option<u8>,
    /// The date (RFC 3339) of the conformance run behind `verified_level`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_at: Option<String>,
    /// The agent version the conformance run behind `verified_level`
    /// measured (codex-al-dia design D11): a level is verified against a
    /// version, and a newer one has not been measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_version: Option<String>,
    /// Whether the agent declares MCP passthrough support in the registry.
    #[serde(default)]
    pub mcp_support: bool,
    /// Whether the agent's binary was found on this system.
    pub detected: bool,
    /// Absolute path of the detected binary; present only when detected.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binary_path: Option<String>,
    /// Whether the project at `projectRoot` selects this agent (always
    /// `false` when the request carried no `projectRoot`).
    pub configured: bool,
    /// For a profile row, the catalog id of the underlying agent it launches;
    /// absent on registry/custom rows (flota-multiproveedor).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlying_agent: Option<String>,
    /// The entry's layers with their per-layer detection (design D3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<FleetLayer>,
    /// The composed install state across those layers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_state: Option<FleetInstallState>,
    /// Which layer is missing and what to do about it, in one sentence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remedy: Option<String>,
    /// The exact command that installs the missing layer. Data, never run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remedy_command: Option<String>,
    /// How sanctioned this integration path is, when the registry declares it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_status: Option<FleetLegalStatus>,
    /// The short note behind that status, shown verbatim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_note: Option<String>,
    /// The env variable that redirects this entry's authentication context,
    /// when the registry snapshot declares it. Its presence is what makes the
    /// entry a linkable subscription target (vincular-suscripciones D3); the
    /// variable NAME only — never a value, never a credential.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth_context_var: Option<String>,
    /// The model this entry runs by default, when it is a launch profile that
    /// declared one. Present so a surface can OFFER what the user already
    /// declared instead of asking them to remember it — the string stays the
    /// provider's and is never interpreted (modelo-y-esfuerzo design D6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The effort this entry runs by default, on the same terms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// For a profile row, which file declares it (flota-en-arbol design D8).
    /// Only a profile of the managed store is renamed and unlinked from a
    /// surface. Absent on registry and custom rows, and from a daemon that
    /// predates the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<FleetProfileOrigin>,
    /// For a profile row, the names of the environment variables it sets for
    /// the agent's process — the ones that point the provider's CLI at this
    /// profile's own context. Names only: never a value, never a path.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub context_vars: Vec<String>,
}

/// Which file declares a launch profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FleetProfileOrigin {
    /// The daemon-owned store: created from Meltemi with `subscription/link`.
    Managed,
    /// The user's own `config.toml`, written by hand.
    User,
    /// The project's `.meltemi/config.toml`, which travels with the repository.
    Project,
    /// An origin this build does not know. Never sent by this build; a surface
    /// treats it as not its own to rename or remove.
    #[serde(other, skip_serializing)]
    Unknown,
}

/// A per-session lever an agent can take: which model runs, and how much it
/// reasons (modelo-por-opcion-anunciada).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionLever {
    /// The model the session runs with.
    Model,
    /// How much the agent reasons.
    Effort,
}

/// Why a lever was refused when its session opened
/// (modelo-por-opcion-anunciada design D1, D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeverRefusalReason {
    /// The agent announced no option of the lever's category.
    NotAnnounced,
    /// It announced more than one: picking one would be a guess.
    Ambiguous,
    /// The value is not among the announced ones, or a toggle got neither
    /// `true` nor `false`.
    NotAValue,
    /// The agent's answer left another value than the one asked for, or none.
    NotConfirmed,
    /// Setting the lever changed the agent's mode, which nobody asked for.
    ModeChanged,
    /// The agent did not answer within the wait.
    NoAnswer,
}

/// An option the agent announced, named in a refusal whose lever found no
/// single option of its category.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnouncedOption {
    /// The option's id — what `set-option` takes.
    pub id: String,
    /// The agent's label for it.
    pub name: String,
    /// Its category, when the agent gave one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
}

/// A lever refused when its session opened, before any prompt
/// (modelo-por-opcion-anunciada design D4): what the session log records and
/// what the error that answers the verb carries. Lists are bounded — an agent
/// may announce hundreds of values — and say how many were left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeverRefusal {
    /// The lever refused.
    pub lever: SessionLever,
    /// What was asked for, verbatim.
    pub requested: String,
    /// Why.
    pub reason: LeverRefusalReason,
    /// The values the agent announced for the lever's option, at most 20.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
    /// The options it announced, when none or several carried the lever's
    /// category, at most 20.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<AnnouncedOption>,
    /// How many values or options were left out of those lists.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub more: u32,
    /// What the agent left instead: the value its answer kept, or the mode it
    /// moved to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<String>,
}

fn is_zero(count: &u32) -> bool {
    *count == 0
}

/// Result of `fleet/list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetListResult {
    /// Version of the registry snapshot the catalog was built from.
    pub registry_version: String,
    /// The catalog, in registry order with custom entries appended.
    pub agents: Vec<FleetAgent>,
}

/// Final status of an agent turn, mapped from the ACP stop reason
/// (`end_turn` -> `completed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnStatus {
    /// The turn ended successfully.
    Completed,
    /// The turn was cancelled by the client.
    Cancelled,
    /// The agent refused to continue.
    Refused,
    /// The agent hit its token limit.
    MaxTokens,
    /// The agent hit its per-turn request limit.
    MaxTurnRequests,
}

/// Params of `sdd/propose`: start the authoring cycle for a change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddProposeParams {
    /// Free-form description of the change.
    pub idea: String,
    /// Absolute path to the project root.
    pub project_root: String,
    /// Force a mode against the eligibility criterion (`spec_full` or
    /// `fast_forward`); absent lets the daemon choose by the criterion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub force_mode: Option<String>,
}

/// Params of `sdd/explore` and `sdd/constitution`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddExploreParams {
    /// Absolute path to the project root.
    pub project_root: String,
    /// The topic/question to deliberate (explore) or guidance (constitution).
    #[serde(default)]
    pub topic: String,
    /// The fleet agent to deliberate with: a launch profile name or a catalog
    /// id, resolved in the fleet's existing order. Choosing one relaxes
    /// nothing: `sdd/explore` still writes no artifact and no project file,
    /// whichever agent runs (lanzador-conversacional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
}

/// Params of `sdd/gate`: decide a pending authoring gate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddGateParams {
    /// Absolute path to the project root.
    pub project_root: String,
    /// The change whose gate is being decided.
    pub change_name: String,
    /// `approve` | `comment` | `abort`.
    pub decision: String,
    /// The rework comment, when `decision` is `comment`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}

/// Params of `sdd/review`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddReviewParams {
    pub project_root: String,
    pub change_name: String,
}

/// Params of `sdd/review-decide`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddReviewDecideParams {
    pub project_root: String,
    pub change_name: String,
    /// The capability the requirement belongs to.
    pub capability: String,
    /// The requirement name being decided.
    pub requirement: String,
    /// `approve` | `comment` | `reject`.
    pub decision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}

/// One review checklist item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewItem {
    pub capability: String,
    pub requirement: String,
    /// `pending` | `approved` | `commented` | `rejected`.
    pub state: String,
    /// Diagnostics anchored to this requirement.
    #[serde(default)]
    pub diagnostics: Vec<String>,
}

/// Result of a review step: the checklist and whether it can close.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddReviewResult {
    pub change_name: String,
    pub items: Vec<ReviewItem>,
    /// How many items are still `pending`.
    pub pending: u32,
    /// Whether closing the review is allowed (all items decided).
    pub can_close: bool,
}

/// Params of `sdd/plan`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddPlanParams {
    /// Absolute path to the project root.
    pub project_root: String,
    /// The change to plan.
    pub change_name: String,
}

/// Result of an SDD cycle step: where the cycle now stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddResult {
    /// The change name.
    pub change_name: String,
    /// The cycle phase: `gate_pending` | `completed` | `aborted` | `invalid` |
    /// `explored`.
    pub phase: String,
    /// The artifact awaiting a gate (when `phase` is `gate_pending`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<String>,
    /// The authoring mode in effect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// Validation diagnostics returned to the agent (when `phase` is `invalid`).
    #[serde(default)]
    pub diagnostics: Vec<String>,
    /// How to decide the pending gate (scriptable guidance, never a hang).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate_hint: Option<String>,
    /// Present, and `true`, only when some authoring turn this call ran ended
    /// having said and done nothing (turno-vacio-es-error design D3).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub empty_turn: bool,
}

/// Params of `repo/map`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoMapParams {
    /// Absolute path to the repository root.
    pub project_root: String,
    /// Maximum directory depth to descend (0 = the root's entries only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<u32>,
    /// Maximum entries to return before declaring truncation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// One entry of the repository map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoEntry {
    /// Path relative to the repository root (forward slashes).
    pub path: String,
    /// Whether this entry is a directory.
    pub is_dir: bool,
    /// File size in bytes (0 for directories).
    pub size: u64,
}

/// Result of `repo/map`. `truncated`/`omitted` declare any budget cutoff —
/// never silent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoMapResult {
    /// The entries honoring nested `.gitignore`, sorted by path.
    pub entries: Vec<RepoEntry>,
    /// Whether the limit cut the listing short.
    pub truncated: bool,
    /// How many entries were omitted by the cutoff.
    pub omitted: u32,
}

/// Params of `context/project`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextProjectParams {
    /// Absolute path to the root of the target repository.
    pub project_root: String,
    /// Catalog ids whose USER-scope instruction file Meltemi may write into
    /// from now on. Someone else's configuration is not ours to start editing
    /// because the feature exists (§2), so the first write to each one is
    /// consented to here and the consent is recorded.
    ///
    /// Absent asks for nothing: destinations not yet consented to are reported
    /// as awaiting consent and left untouched
    /// (harness-global-y-por-agente design D7).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consent_user_scope: Vec<String>,
}

/// One target file the projection wrote (or found already current).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextTarget {
    /// Destination path, relative to the project root (`AGENTS.md`, ...).
    pub path: String,
    /// Hex SHA-256 of the compiled content written into the managed block.
    pub fingerprint: String,
    /// Whether the file was actually rewritten (false when already current).
    pub written: bool,
}

/// Result of `context/project`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextProjectResult {
    /// Every declared target with its fingerprint and whether it changed.
    pub targets: Vec<ContextTarget>,
    /// Every user-scope destination the user's own harness reaches, with what
    /// happened at each. Reported whether or not anything was written: a
    /// destination left alone for want of consent, or one the agent itself
    /// ignores, is exactly what a surface has to be able to say.
    #[serde(default)]
    pub user_targets: Vec<UserScopeTarget>,
}

/// What happened at one user-scope destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UserScopeState {
    /// The file was updated.
    Written,
    /// The managed block already carried this content.
    Unchanged,
    /// This agent's file has never been consented to; nothing was written.
    AwaitingConsent,
    /// The agent reads a different file while this one is present, so writing
    /// here would fill a file nobody reads.
    IgnoredByAgent,
}

/// One user-scope destination and its outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserScopeTarget {
    /// The catalog id whose instruction file this is.
    pub agent: String,
    /// The resolved absolute path.
    pub path: String,
    /// What happened at it.
    pub state: UserScopeState,
    /// For `ignored_by_agent`, the file the agent reads instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overridden_by: Option<String>,
}

/// Params of `propose`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposeParams {
    /// Free-form description of the change to propose.
    pub idea: String,
    /// Absolute path to the root of the target repository.
    pub project_root: String,
    /// The fleet agent to draft the proposal: a launch profile name or a
    /// catalog id, resolved in the fleet's existing order. Absent behaves
    /// exactly as before this field existed — the project's configured agent —
    /// so no client that never sends it sees any change
    /// (lanzador-conversacional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
}

/// Result of `propose`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposeResult {
    /// Kebab-case change name derived from the idea.
    pub change_name: String,
    /// Absolute path of the created `proposal.md`.
    pub proposal_path: String,
    /// Final status of the agent turn.
    pub status: TurnStatus,
    /// How many of the agent's permission requests were denied during the
    /// turn (by rule, by the human, or by timeout/default). When greater than
    /// zero the artifact may be incomplete (honesty of result, H1/H4/H5).
    #[serde(default)]
    pub denied_permissions: u32,
    /// Present, and `true`, only when the turn whose status this reports ended
    /// having said and done nothing (turno-vacio-es-error design D3). The
    /// status stays what the agent reported: this is measured beside it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub empty_turn: bool,
}

/// Params of the `session/cancel` notification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionCancelParams {
    /// The session to cancel, or any stretch of its conversation: the
    /// cancellation reaches the stretch that is alive (conversacion-que-continua
    /// design D2).
    pub session_id: String,
}

/// Params of `session/watch`: declare (or drop) interest in a session's live
/// event stream for this connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionWatchParams {
    /// The session whose stream to watch.
    pub session_id: String,
    /// `true` to receive its events on this connection, `false` to stop.
    pub watch: bool,
}

/// Result of `session/watch`: what this connection now does with that session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionWatchResult {
    /// The session echoed back.
    pub session_id: String,
    /// Whether this connection is now watching it.
    pub watching: bool,
}

/// A diagram file and the named drawing inside it in the configured destination.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeDrawing {
    pub path: String,
    pub diagram: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
}

/// Params of `session/start`: an instruction and the project to run it on.
/// No change, no task, no specification — the free session's whole point
/// (lanzador-conversacional D1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionStartParams {
    /// Installed Forge profile for this session. Absent resolves the project default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forge_profile: Option<String>,
    /// Exact installation ID from the Forge profile list, including its Diagrams destination.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forge_installation: Option<String>,
    /// Private input drawing revision to attach when the native harness activates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forge_drawing: Option<ForgeDrawing>,
    /// Absolute path to the root of the repository the session works in. The
    /// free session operates on that root, like every other human-attended
    /// path; it creates no worktree (design D2).
    pub project_root: String,
    /// The first instruction, verbatim: it becomes the session's first prompt.
    pub instruction: String,
    /// The fleet agent to run: a launch profile name or a catalog id, resolved
    /// in the fleet's existing order. Absent uses the project's configured
    /// agent, exactly as before this method existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// Whether the caller is STAYING: answer as soon as the session exists and
    /// keep it alive between turns, with the event stream as the truth of what
    /// happens next.
    ///
    /// One flag rather than two, because "when do you answer me" and "does the
    /// session stay alive" are the same question asked twice — *is anyone still
    /// here to talk to?* A caller that waits for the final result is asking for
    /// one turn and its outcome, and parking a session on their behalf would
    /// hang the very call that wanted the answer.
    ///
    /// Absent means exactly today's behaviour: one turn, answered when it ends
    /// (sesion-que-espera design D2, D3).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub detach: bool,
    /// How much this session decides on its own.
    ///
    /// Absent means no composition at all — the user's rules decide, exactly as
    /// before this field existed. Not a neutral default that resembles today:
    /// `manual` is NOT today's behaviour, because it takes back what a user's
    /// own rules would grant (modos-de-autonomia design D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<AutonomyMode>,
    /// Until when `full` lasts; required with it and refused without it, as in
    /// `session/set-autonomy`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<AutonomyUntil>,
    /// The client's declaration that a person saw what `full` does and asked
    /// for it in this request; required with it (modo-sin-preguntas D3).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub acknowledged: bool,
    /// The provider's model name, VERBATIM and opaque.
    ///
    /// The core transports it and never reads it: a validated model name would
    /// mean a table of providers' models living in this crate, and that table
    /// would rot in silence with every model a provider adds (§5). What accepts
    /// or rejects the string is the agent, and its rejection is shown with its
    /// reason (modelo-y-esfuerzo-por-sesion design D1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// How much reasoning effort the agent should spend, in the provider's own
    /// vocabulary — equally opaque, and equally not the core's business.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
}

/// Why a free session got no restore point. The two causes take different
/// remedies and telling them apart is the whole point: `git init` on a
/// repository that already exists is not advice, it is noise (design D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckpointUnavailable {
    /// The project root is not a git repository at all.
    NotAGitRepo,
    /// It is a git repository with nothing committed yet: no history to
    /// snapshot, so there is nothing to come back to.
    NoHistory,
}

/// Result of `session/start`, final for the scriptable client that listens to
/// no notifications: the session's id, how its turn ended and how many
/// permissions were denied. A client that does listen already has the id long
/// before this — `session_started` reaches the connection that started the
/// session ahead of the agent's first token, which is what lets a surface
/// navigate into the conversation instead of waiting out the turn (design D3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionStartResult {
    /// Meltemi session identifier.
    pub session_id: String,
    /// The official agent binary and arguments (program first).
    pub agent_command: Vec<String>,
    /// Final status of the agent turn. Absent when the caller detached: the
    /// turn has not happened yet, and a status invented before the fact is the
    /// one thing a result must never carry. It arrives on the event stream as
    /// `turn_completed` — the same way `session/direct` has always answered for
    /// a queued instruction (sesion-que-espera design D2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<TurnStatus>,
    /// How many of the agent's permission requests were denied during the turn
    /// (by rule, by the human, or by timeout/default). Greater than zero means
    /// the work may be incomplete (honesty of result).
    #[serde(default)]
    pub denied_permissions: u32,
    /// The restore point taken before the first turn, as a git ref. Absent
    /// means none was taken — and the two fields below say why and what to do,
    /// because promising a restore point and not creating one would be worse
    /// than not promising it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkpoint_ref: Option<String>,
    /// Why there is no restore point; present only when `checkpointRef` is
    /// absent. The session started regardless: this is never a refusal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkpoint_unavailable: Option<CheckpointUnavailable>,
    /// The English remedy matching that cause, for surfaces that show prose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkpoint_remedy: Option<String>,
    /// Present, and `true`, only when the turn whose status this reports ended
    /// having said and done nothing (turno-vacio-es-error design D3). The
    /// status stays what the agent reported: this is measured beside it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub empty_turn: bool,
    /// The model that governed the session: what travelled as a launch flag, or
    /// what the agent confirmed through its announced option — never what was
    /// only asked for (modelo-por-opcion-anunciada design D6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The effort that governed, on the same terms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
}

/// Params of `session/direct`: an instruction aimed at an existing session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDirectParams {
    /// The session to direct (its Meltemi id).
    pub session_id: String,
    /// The instruction to enqueue or resume with, verbatim.
    pub instruction: String,
    /// The project the session belongs to (locates its log and, on resume,
    /// the repository the agent runs in). Absent means the daemon's default
    /// project resolution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_root: Option<String>,
    /// Interrupt the turn in flight and let this instruction relay it, instead
    /// of queueing behind it. Absent means false — the behaviour every caller
    /// had before this existed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub interrupt: bool,
    /// Whether the caller is STAYING, for the branch that resumes an ended
    /// session: keep the resumed session alive between turns rather than
    /// letting it end with the turn it was resumed for.
    ///
    /// The same flag `session/start` carries and for the same reason. It has no
    /// effect on the queueing branch, which answers immediately either way —
    /// there the session's fate was decided when it started
    /// (sesion-que-espera design D2).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub detach: bool,
    /// The autonomy of the stretch a paused conversation is continued in
    /// (conversacion-que-continua design D8). Three things can be said, and
    /// they are three shapes on the wire: absent keeps the autonomy the
    /// conversation had; a mode names that mode; `null` names the absence of
    /// one, and the rules decide alone.
    ///
    /// Never `full`: that mode is declared for a session that runs, with its
    /// reach and a person's acknowledgement, and a conversation is not
    /// continued in it. On a conversation that turns out to be alive, a mode
    /// other than the one in force refuses the instruction and queues
    /// nothing: there the autonomy is changed with `session/set-autonomy`.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "named_or_null"
    )]
    pub mode: Option<Option<AutonomyMode>>,
    /// The report a paused conversation is continued with, as the person left
    /// it (conversacion-que-continua design D9). Present, the conversation
    /// continues with the record — a new session of its agent — and this text
    /// travels at the head of the first prompt; empty, no report travels.
    /// Absent, the daemon does what it declared for the conversation, and
    /// where that is to continue with the record, its own report travels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handoff: Option<String>,
}

/// Reads a field that tells "absent" from "present and null": absent is
/// `None` (by the field's default), `null` is `Some(None)`, a value is
/// `Some(Some(value))`.
fn named_or_null<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

/// How `session/direct` handled the instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DirectDisposition {
    /// The turn in flight was interrupted and this instruction relays it.
    Relayed,
    /// The session was active: the instruction was queued and will be dispatched
    /// as the next turn of the same agent session when the current turn ends —
    /// unless the session is cancelled first, in which case it is dropped
    /// undispatched (the log shows `instruction_queued` with no `prompt_sent`, so
    /// the loss is auditable, not silent). Observe the outcome via `session/log`.
    Queued,
    /// The session was terminated but resumable: it was resumed with the
    /// instruction as the prompt, as a new session linked to the original.
    Resumed,
    /// The conversation was paused and no stretch of it had opened a session
    /// of the agent: a new stretch started it again, as the first time, with
    /// the instruction as its prompt (conversacion-que-continua design D5).
    Retried,
    /// The conversation was paused and its agent cannot load its session, or
    /// the person asked to continue with the record: a new stretch opened a
    /// new session of the same agent, with a report of the record at the head
    /// of its first prompt. The agent does not remember: this is never said
    /// to be a resumption (conversacion-que-continua design D9).
    HandedOff,
}

/// Result of `session/direct`. A non-existent or non-resumable session is a
/// `SESSION_NOT_FOUND` error, not a result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDirectResult {
    /// How the instruction was handled.
    pub disposition: DirectDisposition,
    /// The session the instruction landed on: the same id when queued, or the
    /// new resumed session's id.
    pub session_id: String,
    /// When resumed, the original session this one continues.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resumed_from: Option<String>,
    /// 1-based position of the instruction in the queue, when queued.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_position: Option<u32>,
    /// The final turn status, when the instruction ran a turn (on resume).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<TurnStatus>,
    /// How many permission requests were denied during the resumed turn (0 when
    /// merely queued). Greater than zero means the result may be incomplete.
    #[serde(default)]
    pub denied_permissions: u32,
    /// Present, and `true`, only when the turn whose status this reports ended
    /// having said and done nothing (turno-vacio-es-error design D3). The
    /// status stays what the agent reported: this is measured beside it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub empty_turn: bool,
    /// The conversation the instruction landed in, whichever of its stretches
    /// named it (conversacion-que-continua design D4). Absent only from a
    /// daemon built before the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
}

/// Hint about the nature of a permission option (mirrors ACP).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionOptionKind {
    /// Allow this operation only this time.
    AllowOnce,
    /// Allow this operation and remember the choice.
    AllowAlways,
    /// Reject this operation only this time.
    RejectOnce,
    /// Reject this operation and remember the choice.
    RejectAlways,
}

/// An option the client presents to the user for a permission request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionOption {
    /// Unique identifier for this option.
    pub option_id: String,
    /// Human-readable label to display to the user.
    pub name: String,
    /// Hint about the nature of this option.
    pub kind: PermissionOptionKind,
}

/// Params of `permission/request` (daemon -> client).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionRequestParams {
    /// The Meltemi session this request belongs to.
    pub session_id: String,
    /// ACP `ToolCallUpdate` forwarded verbatim: the tool or operation, the
    /// affected command or path, and the external-effect classification when
    /// the agent provides it.
    pub tool_call: serde_json::Value,
    /// Options for the user to choose from.
    pub options: Vec<PermissionOption>,
    /// The id this request holds in the pending queue (aprobador-en-el-cli
    /// design D4): what lets the client that answers the push also decide or
    /// remember it by id, and recognise when another path resolved it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
}

/// The decision on a permission request, mirroring ACP
/// `RequestPermissionOutcome`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum PermissionOutcome {
    /// The turn was cancelled before the user responded.
    Cancelled,
    /// The user selected one of the provided options.
    #[serde(rename_all = "camelCase")]
    Selected {
        /// The id of the selected option.
        option_id: String,
    },
}

/// Result of `permission/request`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionRequestResult {
    /// The client's decision.
    pub outcome: PermissionOutcome,
}

/// Params of the `permission/timeout` notification (daemon -> client).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionTimeoutParams {
    /// The session whose permission request expired.
    pub session_id: String,
    /// The tool call the expired request referred to, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

/// Who resolved a permission request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionDecidedBy {
    /// The connected client answered.
    Client,
    /// No client was connected to the session; denied by default.
    DefaultDeny,
    /// The client did not answer within the configured timeout.
    Timeout,
    /// A persistent rule resolved it before escalation.
    Rule,
    /// The turn the request belonged to was interrupted, so there was no longer
    /// a turn for an answer to belong to. Recorded as its own decider because
    /// the alternatives would each be a lie: no client was absent and no clock
    /// ran out — a human redirected the work (redirigir-turno).
    Interrupted,
}

/// The effect of a permission rule: grant or refuse the matched request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionRuleEffect {
    /// Grant the request (select the agent's allow option).
    Allow,
    /// Refuse the request (select a reject option, or cancel).
    Deny,
}

/// Where a permission rule persists and how far it reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionRuleScope {
    /// The user's global rules file.
    Global,
    /// The project's `.meltemi/permissions.toml`.
    Project,
    /// One session, in the daemon's memory: it ends when the session does
    /// (permisos-sin-ruido D5).
    Session,
}

/// How much a session decides on its own, as a posture over what the user's
/// rules decided.
///
/// Deliberately NOT a set of rules. A mode can take back what a rule granted —
/// which is exactly what `manual` is for — and rules can only add
/// (modos-de-autonomia design D1).
///
/// There are four, and the boundary is not their number: NO mode skips the
/// permission proxy. `full` grants *through* it — every call still arrives, is
/// decided and is written down with the mode that granted it — and it never
/// lifts a written deny, opens the files that say what is granted, or answers a
/// question the agent asked a person. Constitution §3 was amended in writing to
/// allow it, which is how a fifth would have to arrive too
/// (modo-sin-preguntas D1, D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutonomyMode {
    /// Ask about everything, INCLUDING what the user's own rules would grant.
    /// It is the only mode that takes something back, and that is its point:
    /// "ask me everything, this time".
    Manual,
    /// Grant edits contained in the session's own tree; ask about the rest.
    Semi,
    /// Grant what survived the user's denies and the irreversible escalation.
    /// Autonomous is not ungoverned: §3 is what makes that a fact rather than a
    /// promise.
    Autonomous,
    /// Grant everything that reaches the mode: commands, the network, what is
    /// outside the tree and what governs the agent. The person gave up being
    /// asked, for one turn or one session, with a declaration that is written
    /// down. Never a default, never read from a file and never inherited
    /// (modo-sin-preguntas D3).
    Full,
}

impl AutonomyMode {
    /// Every mode, for the tests that must walk all of them.
    pub const ALL: [Self; 4] = [Self::Manual, Self::Semi, Self::Autonomous, Self::Full];

    /// The modes a list offers side by side. `full` is not one of them: a
    /// surface offers it apart, behind its warning.
    pub const BY_LIST: [Self; 3] = [Self::Manual, Self::Semi, Self::Autonomous];

    /// The stable wire name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Semi => "semi",
            Self::Autonomous => "autonomous",
            Self::Full => "full",
        }
    }

    /// Whether putting it in force takes a declaration that a person saw what
    /// it does, and until when it lasts.
    #[must_use]
    pub const fn needs_declaration(self) -> bool {
        matches!(self, Self::Full)
    }

    /// The mode a continuation starts under: the one the session had, except
    /// that `full` belongs to the stretch it was declared for and to nothing
    /// that comes after it (modo-sin-preguntas D5).
    #[must_use]
    pub fn kept(mode: Option<Self>) -> Option<Self> {
        mode.filter(|mode| !mode.needs_declaration())
    }

    /// Reads a mode by its wire name. `None` for anything else — a name that is
    /// not a mode is refused with the valid ones, never degraded into one
    /// (design D6).
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.as_str() == name)
    }
}

/// How long `full` lasts (modo-sin-preguntas D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutonomyUntil {
    /// Until the turn in flight ends, however it ends; with none in flight, the
    /// next one. What is queued behind it runs without the mode.
    Turn,
    /// Until a person leaves the mode or the session's process ends.
    Session,
}

impl AutonomyUntil {
    /// The stable wire name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Turn => "turn",
            Self::Session => "session",
        }
    }

    /// Reads a reach by its wire name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Turn, Self::Session]
            .into_iter()
            .find(|until| until.as_str() == name)
    }
}

/// Why a session left `full`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutonomyExit {
    /// A person changed the mode.
    Person,
    /// The turn it was declared for ended: finished, interrupted or failed.
    TurnEnded,
    /// The session's process ended or was paused.
    SessionEnded,
    /// The conversation was continued: the new session does not get it back.
    Resumed,
}

/// What `full` granted in one stretch, by kind. Each request is counted once,
/// under the first kind of this list it fits, so the kinds add up to the total
/// (modo-sin-preguntas D8).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FullTally {
    /// Writes of a file that runs later or changes what an agent may do.
    pub governing: u32,
    /// Commands.
    pub commands: u32,
    /// Calls that go out to the network.
    pub network: u32,
    /// Calls on a path outside the session's tree, or on one nobody located.
    pub outside: u32,
    /// Deletions and moves inside the tree.
    pub removals: u32,
    /// Everything else: reads, edits of the tree, tools nobody classified.
    pub other: u32,
    /// The files that govern, by name, each once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub governing_files: Vec<String>,
}

impl FullTally {
    /// How many requests the mode granted.
    #[must_use]
    pub const fn total(&self) -> u32 {
        self.governing + self.commands + self.network + self.outside + self.removals + self.other
    }
}

/// A persistent permission rule, evaluated in the daemon before a request is
/// escalated to the human. The matchers are ANDed; an omitted matcher matches
/// anything on that dimension. A rule MUST NOT grant an option the agent did
/// not offer — it only decides among the offered options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionRule {
    /// Whether the rule allows or denies.
    pub effect: PermissionRuleEffect,
    /// Match on the tool/operation kind (exact).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// Match when the request's command starts with this prefix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command_prefix: Option<String>,
    /// Whether an `allow` takes the command as it is and no word after it. It
    /// narrows the prefix instead of replacing it, so whoever does not know it
    /// still reads a rule about this command and not one about every command.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub exact: bool,
    /// Match when the affected path is this one or is under it. A relative
    /// prefix is relative to the project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path_prefix: Option<String>,
    /// Where the rule lives.
    pub scope: PermissionRuleScope,
}

/// What a request would change, so that it can be read before it is allowed
/// (permisos-sin-ruido D8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionPreview {
    /// Whether the file does not exist yet.
    pub created: bool,
    /// The change, one line each, starting with `+`, `-` or a space; and with
    /// `@` the name of each file, when there is more than one.
    pub lines: Vec<String>,
    /// How many more lines the change has.
    pub omitted_lines: u32,
}

/// Why no rule can be made from a request. A stable identifier the surfaces put
/// in words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoRuleReason {
    /// The agent is asking a question, not for permission.
    Question,
    /// The request does not name its tool.
    NoTool,
    /// It names neither a command nor a path: a rule on the tool alone would
    /// allow every such request.
    NoTarget,
    /// The agent offers no way to allow it once.
    NoSingleApproval,
    /// It acts on Meltemi itself: its `.meltemi/` or its command.
    Meltemi,
    /// A command too long, or of several lines, to ever come back the same.
    OneOff,
    /// The flow carries rules of its own.
    FixedPosture,
    /// The session asks about everything, so no rule would be read.
    Manual,
}

/// What a session does with a tool its agent's adapter declares internal, and
/// why it asks when it does (herramientas-internas-del-agente D4). A stable
/// identifier the surfaces put in words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InternalTools {
    /// They pass without asking.
    Pass,
    /// They ask: the session asks about everything.
    AskManual,
    /// They ask: the user's configuration or the project's says so
    /// (`[permissions] internal-tools = "ask"`).
    AskConfig,
    /// They ask: no adapter of Meltemi's own pilots the agent, and nobody
    /// else's word about a tool is taken.
    AskAgent,
    /// They are refused: what governs the session refuses every tool nobody
    /// classified — a rule somebody wrote, or a flow that refuses everything.
    Deny,
    /// Something this client does not know yet. A later daemon may give a
    /// reason of its own; it is read as this and shown as nothing, instead of
    /// making the whole answer unreadable. A daemon never writes it.
    #[serde(other)]
    Unknown,
}

impl InternalTools {
    /// The stable wire name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::AskManual => "ask_manual",
            Self::AskConfig => "ask_config",
            Self::AskAgent => "ask_agent",
            Self::Deny => "deny",
            Self::Unknown => "unknown",
        }
    }
}

/// One pending permission request as seen in a queue snapshot.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingPermission {
    /// The Lead Agent whose worker requested this permission, if delegated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinator_session_id: Option<String>,
    /// Stable id of this pending request (used by `permission/decide`).
    pub request_id: String,
    /// The Meltemi session it belongs to.
    pub session_id: String,
    /// Short tool/operation label (from the ACP tool call).
    pub tool: String,
    /// One-line human summary of what is being authorized.
    pub summary: String,
    /// The options the agent offered.
    pub options: Vec<PermissionOption>,
    /// Seconds the request has been waiting (snapshot at query time).
    pub waiting_seconds: u64,
    /// Seconds until it expires; negative once expired (snapshot). Absent
    /// when the wait policy imposes no deadline (waiting for the human).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_in_seconds: Option<i64>,
    /// Whether it has already expired but is still shown (never dropped
    /// silently).
    pub expired: bool,
    /// The first of `offers`, for a client that reads only one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_rule: Option<PermissionRule>,
    /// The command it would run, whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// The path it acts on: relative to the project, with `/`, when inside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The other paths it acts on, in the same form: allowing it allows all.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more_paths: Vec<String>,
    /// What it would change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<PermissionPreview>,
    /// Whether the file runs later or changes what an agent may do.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub governs: bool,
    /// The rules that can be made from this request, and no others: for each
    /// scope the one to propose first, and then the other reach it may have
    /// (permisos-sin-ruido D5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offers: Vec<PermissionRule>,
    /// Why there is no rule to offer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_rule: Option<NoRuleReason>,
    /// The mode that would have granted this one and several the person already
    /// granted in this session, offered and never applied on its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offered_mode: Option<AutonomyMode>,
    /// Whether it is a tool of the agent's own, which only organises its work:
    /// it touches no file of the user's, runs no command and does not go out to
    /// the network (herramientas-internas-del-agente D4). It waits because the
    /// session asks about everything, or because the user or the project wants
    /// to be asked about these.
    ///
    /// The daemon says it only on the word of an adapter of Meltemi's own that
    /// pilots the session, and only of a request that names no command and no
    /// path: never of an agent that says it of itself. A daemon from before
    /// the field does not say it, and that reads as no.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub internal: bool,
    /// The rule of the project's file that would have granted it, had somebody
    /// accepted it on this machine: an `allow` that waits and governs nothing
    /// (reglas-de-un-repositorio-ajeno D6). Absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting_rule: Option<PermissionRule>,
}

/// Result of `permission/pending`: the current queue snapshot.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionPendingResult {
    /// The pending requests, oldest first.
    pub pending: Vec<PendingPermission>,
}

/// Params of the `permission/changed` notification: the full current queue,
/// so every client reconciles to one snapshot without a round-trip.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionChangedParams {
    /// The pending requests after the change, oldest first.
    pub pending: Vec<PendingPermission>,
}

/// Params of `permission/decide`: resolve a pending request by id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionDecideParams {
    /// The pending request to resolve.
    pub request_id: String,
    /// The chosen option id; `None` cancels (denies) the request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option_id: Option<String>,
    /// A rule to make alongside this decision, one of the `offers` of the
    /// request. It reaches live sessions at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persist_rule: Option<PermissionRule>,
}

/// Whether a `permission/decide` call applied or lost the race.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionDecideStatus {
    /// This call resolved the request.
    Applied,
    /// The request was already resolved by another path; nothing changed.
    AlreadyResolved,
}

/// Result of `permission/decide`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionDecideResult {
    /// Whether the decision applied or the request was already resolved.
    pub status: PermissionDecideStatus,
    /// Whether the rule that came with the decision was kept. Absent when none
    /// came, or when the decision did not apply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_saved: Option<bool>,
    /// The file the rule was written to, or could not be written to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_file: Option<String>,
    /// Of a rule of the project that was written: whether it was accepted on
    /// this machine in the same step (reglas-de-un-repositorio-ajeno D4).
    /// `false` says it governs the live sessions and the next session will ask
    /// for it. Absent for any other rule, and from a daemon before the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_accepted: Option<bool>,
}

/// Params of `permission/rules`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionRulesParams {
    /// The live session to read.
    pub session_id: String,
}

/// One rule that reaches a session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReachingRule {
    /// The rule.
    pub rule: PermissionRule,
    /// The file it is written in; absent for a rule of the session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// Result of `permission/rules`: what governs the session now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionRulesResult {
    /// The autonomy mode in force; absent when the rules decide alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<AutonomyMode>,
    /// Until when `full` lasts; present exactly while it is in force.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<AutonomyUntil>,
    /// The mode the session goes back to when `full` ends. Read it only beside
    /// `until`: absent there means the rules alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub returns_to: Option<AutonomyMode>,
    /// The rules: the session's first, then the project's, then the user's.
    pub rules: Vec<ReachingRule>,
    /// What the session does with the agent's internal tools. Absent from a
    /// daemon that does not know of them: there they ask, and absent never
    /// means that they pass.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal_tools: Option<InternalTools>,
    /// The `allow` rules of the project's file that wait for acceptance on
    /// this machine: they govern nothing here, and are never among `rules`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<ReachingRule>,
}

/// Params of `permission/project-rules`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionProjectRulesParams {
    /// The project's root, absolute.
    pub project_root: String,
}

/// Where a rule of a project's file stands on this machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectRuleState {
    /// An `allow` nobody accepted here: it governs nothing.
    Waiting,
    /// An `allow` a person accepted here: it governs.
    Accepted,
    /// A `deny`: it always governs.
    Restriction,
}

/// One rule of a project's file, as it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRule {
    /// Its place in the file, from 1.
    pub number: u32,
    /// The rule, as the file says it.
    pub rule: PermissionRule,
    pub state: ProjectRuleState,
    /// An `allow` that names no command and no path.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub broad: bool,
    /// It waits and nobody saw it yet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub new: bool,
    /// When it was accepted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_at: Option<String>,
}

/// An accepted rule the file no longer has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoneRule {
    pub rule: PermissionRule,
    pub accepted_at: String,
}

/// Result of `permission/project-rules`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionProjectRulesResult {
    /// The root, resolved when it resolves.
    pub project_root: String,
    /// The project's rules file.
    pub file: String,
    /// Whether the file is there.
    pub exists: bool,
    /// Every rule of the file, in its order.
    pub rules: Vec<ProjectRule>,
    /// The accepted rules it no longer has.
    pub gone: Vec<GoneRule>,
    /// What this answer showed, in its order: a change is made with it.
    pub fingerprint: String,
    /// How many rules wait.
    pub waiting: u32,
    /// How many of them nobody saw yet.
    pub new: u32,
    /// What could not be read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<String>,
}

/// What a person does with rules of a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectRulesAction {
    /// They govern from now on.
    Accept,
    /// They were seen, keep waiting and are no longer new.
    Leave,
    /// They stop governing and wait again.
    Withdraw,
}

/// Params of `permission/accept-rules`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionAcceptRulesParams {
    pub project_root: String,
    /// The fingerprint of the listing that was shown.
    pub fingerprint: String,
    pub action: ProjectRulesAction,
    /// The rules, as the listing gave them; none to accept or leave every rule
    /// that waits.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<PermissionRule>,
}

/// Result of `permission/accept-rules`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionAcceptRulesResult {
    /// The rules as they stand now.
    pub listing: PermissionProjectRulesResult,
    pub accepted: Vec<PermissionRule>,
    pub left: Vec<PermissionRule>,
    pub withdrawn: Vec<PermissionRule>,
    /// The live sessions of the project it reached.
    pub sessions: u32,
    /// The requests that waited and were resolved by it.
    pub resolved: u32,
}

/// Params of `permission/forget`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionForgetParams {
    /// The live session that has the rule.
    pub session_id: String,
    /// The rule, as `permission/rules` gave it. Its scope is `session`.
    pub rule: PermissionRule,
}

/// Result of `permission/forget`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionForgetResult {
    /// Whether the session had that rule.
    pub forgotten: bool,
}

/// Params of `session/set-autonomy`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSetAutonomyParams {
    /// The live session to change.
    pub session_id: String,
    /// The mode to put in force; absent to let the rules decide alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<AutonomyMode>,
    /// Until when `full` lasts. Required with `full`, and refused with any
    /// other mode: none of them ends on its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<AutonomyUntil>,
    /// The client's declaration that a person saw what `full` does and asked
    /// for it in this request. Required with `full`. The daemon cannot know a
    /// warning was read; the field is there so that no client arrives at the
    /// mode by default, and so that the log names who declared it
    /// (modo-sin-preguntas D3).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub acknowledged: bool,
}

/// Result of `session/set-autonomy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSetAutonomyResult {
    /// The mode now in force; absent when the rules decide alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<AutonomyMode>,
    /// Until when it lasts, when it is `full`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<AutonomyUntil>,
    /// How many requests that were waiting the new mode resolved.
    pub resolved: u32,
}

/// Versioned session event envelope (D12). Appended as one JSON line per
/// event to the session's JSONL log, and streamed to the client via the
/// `session/event` notification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionEvent {
    /// Envelope version ([`SESSION_EVENT_VERSION`]).
    pub v: u32,
    /// Event timestamp, RFC 3339, UTC.
    pub ts: String,
    /// Event type and payload.
    #[serde(flatten)]
    pub kind: SessionEventKind,
}

/// Session event types and their payloads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "payload",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum SessionEventKind {
    /// The agent subprocess was launched and the session created.
    SessionStarted {
        /// The exact parent on resume, so clients can correlate concurrent opens.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resumed_from: Option<String>,
        /// Meltemi session identifier.
        session_id: String,
        /// The agent binary and arguments (program first).
        agent_command: Vec<String>,
        /// The repository root the session works in.
        project_root: String,
        /// What the session is about. Travels in the event, not only in the
        /// index, so a client that opens a tab on this event can name it at
        /// once, and so the index can be rebuilt from the log alone
        /// (titulo-de-sesion design D3).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        /// How much this session was told it may decide on its own. Absent
        /// means no mode was declared, which is not the same as `manual`
        /// (modos-de-autonomia design D3).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<AutonomyMode>,
        /// Where this session stands in its conversation: it is one stretch
        /// of it (conversacion-que-continua design D2). Its fields travel
        /// beside the others, not nested.
        #[serde(flatten)]
        stretch: Stretch,
    },
    /// Explicitly enabled a Lead Agent on this session.
    LeadStarted {},
    /// An audited stage of a locally approved worktree setup.
    WorktreeSetup {
        stage: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
    /// A delegated worker's last known state as persisted in the coordinator's log.
    LeadWorker { worker: serde_json::Value },
    /// The coordinator asked the person to continue or clarify.
    LeadQuestion { question: String },
    /// A prompt was sent to the agent.
    PromptSent {
        /// The prompt text.
        text: String,
        /// The `id` of the `InstructionQueued` this prompt carries. The prompt
        /// is not what the person wrote — references are expanded into it and
        /// notes are added — so the two are paired by this, never by comparing
        /// texts (conversacion-que-continua design D6). Absent when no
        /// instruction of a person is behind the prompt.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        instruction_id: Option<String>,
    },
    /// `@` references in a prompt were expanded; records the paths and injected
    /// byte counts so the delivered context is reconstructable
    /// (gestion-contexto-repo).
    RefsExpanded {
        /// One entry per expanded reference.
        expansions: Vec<RefExpansion>,
    },
    /// The agent emitted a session update (ACP `SessionUpdate`, verbatim).
    AgentUpdate {
        /// The forwarded update.
        update: serde_json::Value,
    },
    /// The agent requested a permission.
    PermissionRequested {
        /// The forwarded request (see `permission.schema.json`).
        request: serde_json::Value,
    },
    /// A permission request was resolved.
    PermissionDecided {
        /// The decision returned to the agent.
        outcome: serde_json::Value,
        /// Who resolved it.
        decided_by: PermissionDecidedBy,
        /// Whether the decision DENIED the request. Recorded explicitly because
        /// the outcome alone cannot say: selecting a reject option and selecting
        /// an allow option have the same shape (analitica-consumo-local D2).
        /// Absent in logs written before this field existed — read as unknown,
        /// never as an approval.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        denied: Option<bool>,
        /// The autonomy mode in force when this was decided. Recorded even when
        /// the mode changed nothing: a history that only names the mode where it
        /// intervened cannot be read backwards to say what the session was
        /// allowed to do (modos-de-autonomia).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<AutonomyMode>,
        /// The rule that resolved it, when `decided_by` is `rule` — its scope
        /// and content, so every grant is traceable to what took it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rule: Option<PermissionRule>,
    },
    /// A person made a rule while deciding a request (permisos-sin-ruido D6).
    PermissionRuleAdded {
        /// The rule, with its scope.
        rule: PermissionRule,
        /// The request it was made from.
        request_id: String,
        /// The file it was written to; absent for a rule of the session.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        file: Option<String>,
        /// Whether it was kept. A file that could not be written leaves the rule
        /// in force for the live sessions and nowhere else.
        saved: bool,
    },
    /// A person took back a rule of this session.
    PermissionRuleRemoved {
        /// The rule.
        rule: PermissionRule,
    },
    /// A person accepted rules of the project on this machine, and they govern
    /// this session from now on (reglas-de-un-repositorio-ajeno D5).
    PermissionRulesAccepted {
        /// The rules, with the project's scope.
        rules: Vec<PermissionRule>,
        /// The project's rules file they are written in.
        file: String,
    },
    /// A person withdrew rules of the project on this machine, and they no
    /// longer govern this session.
    PermissionRulesWithdrawn {
        /// The rules, with the project's scope.
        rules: Vec<PermissionRule>,
        /// The project's rules file they are written in.
        file: String,
    },
    /// How much this session decides on its own changed: a person changed it,
    /// or a stretch of `full` reached its end.
    AutonomyChanged {
        /// The mode that was in force; absent when the rules decided alone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<AutonomyMode>,
        /// The mode now in force; absent when the rules decide alone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<AutonomyMode>,
        /// Until when it lasts; present when `to` is `full`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        until: Option<AutonomyUntil>,
        /// The client that declared a person asked for `full`, by the name it
        /// gave when it connected; present when `to` is `full`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        declared_by: Option<String>,
        /// Why the session left `full`; present when it did, which is when
        /// `from` is `full` and `to` is not. Both `full` is the same stretch
        /// asked for again with another reach.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cause: Option<AutonomyExit>,
        /// What `full` granted while it lasted; present when the session left
        /// it and the stretch was its own.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        granted: Option<FullTally>,
    },
    /// MCP servers were injected into the session at creation. Only the server
    /// names are recorded — never resolved env values or credentialed URLs
    /// (mcp-passthrough D3).
    McpInjected {
        /// The names of the injected servers.
        servers: Vec<String>,
    },
    /// Declared MCP servers were not delivered (the agent announced no MCP
    /// support); recorded so the omission is visible, never silent.
    McpNotDelivered {
        /// Why they were not delivered.
        reason: String,
    },
    /// The agent announced its session configuration options — at the
    /// handshake, and again as the agent reports them after one is set.
    ///
    /// The live-change control exists only where this event does. An agent that
    /// announced nothing leaves no event, and absence is the whole answer: no
    /// selector gets invented in its name (modelo-y-esfuerzo design D2). The
    /// handshake's other facts already land here the same way
    /// (`McpInjected` / `McpNotDelivered`) — the log is where a surface learns
    /// what the agent said it could do.
    ConfigOptionsAnnounced {
        /// The options, verbatim as the agent sent them.
        options: Vec<SessionConfigOption>,
    },
    /// The levers a session asked for were set through the options the agent
    /// announced and confirmed by its answer, before the first prompt
    /// (modelo-por-opcion-anunciada design D3). A value the agent did not
    /// confirm is refused, so what this carries is what governed.
    LeversApplied {
        /// The model that governed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        /// The effort that governed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        effort: Option<String>,
    },
    /// A lever was refused when the session opened, and no prompt was sent
    /// (modelo-por-opcion-anunciada design D4).
    LeverRefused(LeverRefusal),
    /// The agent turn finished.
    TurnCompleted {
        /// Mapped ACP stop reason.
        stop_reason: TurnStatus,
    },
    /// The turn in flight was interrupted by the user and relayed by an
    /// instruction. Its own event, because `TurnCompleted { cancelled }` reads
    /// identically whether the agent stopped itself or a human stopped it, and
    /// a history that cannot tell those apart is a history that misreports who
    /// decided (redirigir-turno).
    TurnInterrupted {
        /// The instruction that relayed the interrupted turn.
        instruction: String,
    },
    /// The agent closed a turn as finished having said and done nothing: no
    /// message or thought with content, no tool call, no plan, no permission
    /// request — and nobody asked it to stop (turno-vacio-es-error design D2).
    /// Written per turn, beside the stop reason, which it never changes.
    TurnEmpty {
        /// The stop reason the agent reported for the empty turn.
        stop_reason: TurnStatus,
    },
    /// A pre-task checkpoint of the worktree was created (checkpoints-rollback).
    CheckpointCreated {
        /// The technical ref under `refs/meltemi/checkpoints/`.
        git_ref: String,
        /// The change the task belongs to.
        change: String,
        /// The task label the checkpoint precedes.
        task: String,
        /// The agent whose worktree was snapshotted.
        agent: String,
    },
    /// A task's worktree was restored to its checkpoint. `irreversible` lists
    /// the approved out-of-tree operations the restore could not undo — the
    /// reversion is never presented as total when it is non-empty.
    CheckpointRestored {
        /// The technical ref restored from.
        git_ref: String,
        /// The change the task belongs to.
        change: String,
        /// The task label restored.
        task: String,
        /// The agent whose worktree was restored.
        agent: String,
        /// Approved out-of-tree operations that remain in effect.
        irreversible: Vec<String>,
    },
    /// The agent's process, once it is running: which process this session's
    /// agent actually is (apagado-entero-y-modos design D3).
    ///
    /// Separate from `AgentResolved`, which answers "which binary will run" and
    /// is written when the fleet resolves the name — before anything is
    /// launched, so it cannot carry an identifier that does not exist yet. This
    /// one is written after the launch, and it is what lets a session log
    /// answer "which process was this?" when somebody is looking at a process
    /// that outlived something it should not have.
    AgentProcess {
        /// The operating system's identifier for the launched process.
        pid: u32,
        /// The program that was launched, as the platform resolved it. On
        /// Windows this is frequently a script shim rather than the CLI
        /// itself, which is exactly why the identifier beside it matters.
        binary: String,
    },
    /// The agent opened or loaded its own session (conversacion-que-continua
    /// design D1). Written as soon as the agent answers, not when the session
    /// ends: a session that fails, crashes or outlives the daemon keeps what a
    /// later load needs. The id names a conversation the agent's CLI keeps; it
    /// is not a credential.
    AgentSessionOpened {
        /// The session id the agent answers to.
        agent_session_id: String,
        /// Whether the agent announced session load in its handshake.
        supports_load: bool,
    },
    /// A session's agent was resolved from the fleet (flota-multiproveedor):
    /// the effective binary and how the name resolved. Carries the binary and
    /// source ONLY — never the profile's env values (fair play §2).
    AgentResolved {
        /// The effective binary (program) that will run.
        binary: String,
        /// How the name resolved.
        source: FleetResolutionSource,
        /// The profile name, when resolved via a launch profile.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        profile: Option<String>,
        /// The catalog id the name resolved to, when it named one — so a
        /// rebuild from the log recovers which agent ran
        /// (multiproyecto-suscripciones D5).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agent_id: Option<String>,
        /// The integration level of the resolved agent.
        level: u8,
        /// The model that EFFECTIVELY governed — after the profile's default
        /// and the session's own declaration were resolved against each other,
        /// not what was asked for.
        ///
        /// Without it the local analytics can say how many tokens a session
        /// spent but not with WHICH model, which is the question a quota lever
        /// exists to answer (modelo-y-esfuerzo-por-sesion design D5).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        /// The effort that effectively governed, on the same terms.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        effort: Option<String>,
    },
    /// A task's deployment turn began (comando-implement progress). Emitted
    /// before the agent runs in the task's worktree.
    TaskStarted {
        /// The change the task belongs to.
        change: String,
        /// The task label starting.
        task: String,
        /// The agent deployed on the task.
        agent: String,
    },
    /// An atomic per-task commit was applied with traceability trailers
    /// (git-commit-por-tarea). Never carries co-authorship — the author is the
    /// user's own git identity.
    TaskCommitted {
        /// The change the task belongs to.
        change: String,
        /// The task label committed.
        task: String,
        /// The agent whose worktree was committed.
        agent: String,
        /// The commit SHA.
        sha: String,
        /// The `<capability>/<requirement>` pairs recorded in `Meltemi-Req`.
        requirements: Vec<String>,
    },
    /// A directed instruction was accepted into a session's queue
    /// (session/direct). It is dispatched as a later `PromptSent` when the turn
    /// in progress concludes; recording it before dispatch makes remote steering
    /// auditable even if the daemon dies before the queue drains.
    ///
    /// The instruction that OPENS a session is recorded the same way, before
    /// its agent is launched: accepted is accepted, whatever happens to the
    /// launch (conversacion-que-continua design D6).
    InstructionQueued {
        /// The instruction text that will become the session's next prompt.
        instruction: String,
        /// What the `PromptSent` or the `InstructionUnsent` of this
        /// instruction names it by.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// The handoff report that travels with it, at the head of the prompt
        /// that carries it: present on the instruction that opens a stretch
        /// continued with the record (conversacion-que-continua design D9).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        handoff: Option<String>,
    },
    /// The session ended with an accepted instruction that never went to the
    /// agent (conversacion-que-continua design D6). One per instruction, in
    /// the order they were accepted. Nothing sends it later on its own.
    InstructionUnsent {
        /// The instruction as the person wrote it, whole.
        instruction: String,
        /// The `id` of its `InstructionQueued`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// Why the session ended without sending it: the reason of the
        /// `SessionEnded` that follows.
        reason: String,
    },
    /// A human edit applied through the daemon (edit-surface traceability):
    /// the file relative to its tree, and the session active on the tree at
    /// apply time, when any.
    HumanEdit {
        /// The edited file, relative to its tree.
        file: String,
        /// The session active on the tree, when any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session_id: Option<String>,
    },
    /// Usage counters an official level-3 structured output reported
    /// (analitica-consumo-local D3). Carries counters, their source and the
    /// model when the output names it — never credentials, headers, cookies or
    /// any account identifier (fair play §2). A counter the output does not
    /// declare stays ABSENT; it is never recorded as zero.
    UsageReported {
        /// Which official structured output the counters were read from.
        source: String,
        /// The model the output named, when it named one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        /// Tokens the output declared as input/prompt.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        input_tokens: Option<u64>,
        /// Tokens the output declared as output/completion.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        output_tokens: Option<u64>,
        /// Input tokens the output declared as served from cache.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cached_input_tokens: Option<u64>,
        /// Reasoning tokens, when the output breaks them out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reasoning_tokens: Option<u64>,
        /// The total the output declared. Never computed here: a sum of
        /// heterogeneous partial counters would be an invented number.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        total_tokens: Option<u64>,
    },
    /// The client cancelled the session.
    SessionCancelled {},
    /// The session ended and its log is complete.
    SessionEnded {
        /// Why the session ended.
        reason: String,
    },
    /// An error occurred within the session.
    Error {
        /// Machine-readable error kind.
        kind: String,
        /// Human-readable English detail.
        detail: String,
        /// Where in the session's life the failure happened, when it is a
        /// failure of the agent's session (conversacion-que-continua D7).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        phase: Option<FailurePhase>,
        /// The cause as the agent gave it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cause: Option<FailureCause>,
    },
}

/// How a stretch continues its conversation (conversacion-que-continua design
/// D2, D5). A surface draws the separator between two stretches with it, and
/// must not call the second or the third a resumption: only `resumed` means
/// the agent remembers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Continuity {
    /// The agent's own session was loaded: the agent remembers.
    Resumed,
    /// No stretch had opened a session of the agent: it was started again, as
    /// the first time.
    Retried,
    /// A new session of the same agent, opened with a report of the record.
    HandedOff,
}

impl Continuity {
    /// Every way of continuing, for the tests that must walk all of them.
    pub const ALL: [Self; 3] = [Self::Resumed, Self::Retried, Self::HandedOff];

    /// The stable wire name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Resumed => "resumed",
            Self::Retried => "retried",
            Self::HandedOff => "handed_off",
        }
    }
}

/// Where a session stands in its conversation (conversacion-que-continua
/// design D2). A session is one stretch of a conversation: a process, an agent
/// session and a log that only grows. What lasts is the conversation.
///
/// Every field is absent in a log written before conversations existed. Such
/// a session belongs to the conversation of the root of its `resumedFrom`
/// chain, without any migration.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stretch {
    /// The conversation this session is a stretch of: the id of its first
    /// stretch. A session that continues none names itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    /// How it continues the stretch before it. Absent for a first stretch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continuity: Option<Continuity>,
    /// Who opened the conversation: a person's instruction, or a flow that
    /// composed its first prompt. Absent in a log written before the field,
    /// which is read as a flow's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened_by: Option<OpenedBy>,
    /// The model the session starts with, when one was chosen: what was asked
    /// for when the conversation was opened, or the last the agent confirmed
    /// in it. A stretch that continues a conversation asks for it again,
    /// explicitly: an agent that loads its session is not relied on to
    /// remember it (conversacion-que-continua design D8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The effort the session starts with, on the same terms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
}

impl Stretch {
    /// The first stretch of a conversation a flow of the method opened: its
    /// first prompt is the flow's.
    #[must_use]
    pub fn first(session_id: &str) -> Self {
        Self {
            conversation_id: Some(session_id.to_string()),
            opened_by: Some(OpenedBy::Flow),
            ..Self::default()
        }
    }

    /// The first stretch of a conversation a person opened with an
    /// instruction.
    #[must_use]
    pub fn by_person(session_id: &str) -> Self {
        Self {
            opened_by: Some(OpenedBy::Person),
            ..Self::first(session_id)
        }
    }

    /// A stretch that continues `conversation_id`, opened by whoever opened
    /// the conversation.
    #[must_use]
    pub fn continuing(
        conversation_id: &str,
        continuity: Continuity,
        opened_by: Option<OpenedBy>,
    ) -> Self {
        Self {
            conversation_id: Some(conversation_id.to_string()),
            continuity: Some(continuity),
            opened_by,
            ..Self::default()
        }
    }

    /// With the model and the effort the session starts with.
    #[must_use]
    pub fn starting_with(mut self, model: Option<String>, effort: Option<String>) -> Self {
        self.model = model;
        self.effort = effort;
        self
    }
}

/// Who opened a conversation (conversacion-que-continua design D5). It decides
/// what an instruction does once the conversation is paused: one a person
/// opened is resumed, retried or handed off; one a flow opened is continued
/// from its flow, which is what composed its first prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenedBy {
    /// Somebody wrote an instruction.
    Person,
    /// A flow of the method, or a race lane, composed its first prompt.
    Flow,
}

/// Where a conversation stands (conversacion-que-continua design D3): the
/// state of its live stretch, or paused. There is no `ended`: a stretch ends,
/// a conversation pauses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationState {
    /// Its stretch is being launched.
    Starting,
    /// Its stretch is running a turn.
    Active,
    /// Its stretch is blocked on a decision a person owes.
    WaitingPermission,
    /// Its stretch finished a turn and waits, alive, for the next instruction.
    WaitingInstruction,
    /// No stretch of it is alive. Nothing is launched until an instruction
    /// arrives.
    Paused,
}

impl ConversationState {
    /// Every state, for the tests that must walk all of them.
    pub const ALL: [Self; 5] = [
        Self::Starting,
        Self::Active,
        Self::WaitingPermission,
        Self::WaitingInstruction,
        Self::Paused,
    ];

    /// The state of a conversation whose current stretch is in `state`. An
    /// exhaustive `match`, so that a new state of a session is a compile error
    /// here rather than a conversation in no state.
    #[must_use]
    pub fn of(state: SessionState) -> Self {
        match state {
            SessionState::Starting => Self::Starting,
            SessionState::Active => Self::Active,
            SessionState::WaitingPermission => Self::WaitingPermission,
            SessionState::WaitingInstruction => Self::WaitingInstruction,
            SessionState::Ended | SessionState::Interrupted => Self::Paused,
        }
    }

    /// The stable wire name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Active => "active",
            Self::WaitingPermission => "waiting_permission",
            Self::WaitingInstruction => "waiting_instruction",
            Self::Paused => "paused",
        }
    }
}

/// Why a conversation has no process (conversacion-que-continua design D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PauseReason {
    /// It waited for an instruction longer than configured.
    IdleTimeout,
    /// It was waiting and no client had been connected for the grace.
    NoClient,
    /// It was the oldest conversation waiting when the cap was reached.
    IdleCap,
    /// A person paused it.
    User,
    /// The daemon was shut down.
    DaemonStopped,
    /// The daemon ended without closing it.
    DaemonCrashed,
    /// The one turn that was asked for ended.
    TurnDone,
    /// Its agent did not get to take a prompt.
    StartFailed,
    /// A turn ended in an error.
    TurnFailed,
    /// Its agent's process ended before the stretch did.
    ProcessExited,
}

impl PauseReason {
    /// Every reason, for the tests that must walk all of them.
    pub const ALL: [Self; 10] = [
        Self::IdleTimeout,
        Self::NoClient,
        Self::IdleCap,
        Self::User,
        Self::DaemonStopped,
        Self::DaemonCrashed,
        Self::TurnDone,
        Self::StartFailed,
        Self::TurnFailed,
        Self::ProcessExited,
    ];

    /// The stable wire name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::IdleTimeout => "idle_timeout",
            Self::NoClient => "no_client",
            Self::IdleCap => "idle_cap",
            Self::User => "user",
            Self::DaemonStopped => "daemon_stopped",
            Self::DaemonCrashed => "daemon_crashed",
            Self::TurnDone => "turn_done",
            Self::StartFailed => "start_failed",
            Self::TurnFailed => "turn_failed",
            Self::ProcessExited => "process_exited",
        }
    }

    /// Whether the reason is, by itself, a failure. A daemon that crashed is
    /// one only when a turn was in flight, which the reason does not say.
    #[must_use]
    pub const fn is_failure(self) -> bool {
        matches!(
            self,
            Self::StartFailed | Self::TurnFailed | Self::ProcessExited
        )
    }
}

/// What an instruction will do to a paused conversation
/// (conversacion-que-continua design D5). The daemon decides it and says it
/// before anything is sent; the client does not choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Continuation {
    /// Load the agent's own session: the agent remembers.
    Resume,
    /// No stretch opened a session of the agent: start again, as the first
    /// time.
    Retry,
    /// The agent cannot load its session: open a new one of the same agent
    /// with a report of the record. The agent does not remember.
    Handoff,
    /// Nothing: the conversation is continued from the flow that opened it.
    None,
}

impl Continuation {
    /// Every answer, for the tests that must walk all of them.
    pub const ALL: [Self; 4] = [Self::Resume, Self::Retry, Self::Handoff, Self::None];

    /// The stable wire name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Resume => "resume",
            Self::Retry => "retry",
            Self::Handoff => "handoff",
            Self::None => "none",
        }
    }
}

/// Params of `conversation/list`: the filters of `session/list`, over
/// conversations.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationListParams {
    /// Restrict to one project root; when absent, list across projects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_root: Option<String>,
    /// Restrict to one state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ConversationState>,
    /// Cap the number returned (the latest activity first).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// Why a conversation is paused, and what an instruction will do to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationPause {
    /// Why it has no process.
    pub reason: PauseReason,
    /// When it paused (RFC 3339, UTC).
    pub since: String,
    /// Whether the pause is a failure.
    pub failed: bool,
    /// Where the agent failed, when it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<FailurePhase>,
    /// The cause of the failure, as the agent gave it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<FailureCause>,
    /// What an instruction will do.
    pub continuation: Continuation,
    /// How many instructions its last stretch accepted and never sent.
    pub unsent: u32,
}

/// One conversation, as `conversation/list` reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationInfo {
    /// The id of its first stretch.
    pub conversation_id: String,
    /// Absolute repository root it runs in.
    pub project_root: String,
    /// What it is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The agent binary and arguments (program first).
    pub agent_command: Vec<String>,
    /// The catalog id of its agent, when the resolution named one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// The configuration it runs under: the NAME of the launch profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// Where it stands.
    pub state: ConversationState,
    /// Its current stretch: the live one, or the last.
    pub session_id: String,
    /// How many stretches it has.
    pub stretches: u32,
    /// When its first stretch started (RFC 3339, UTC).
    pub started_at: String,
    /// When it was last heard of.
    pub last_activity_at: String,
    /// The autonomy in force in its live stretch, or the one its next stretch
    /// starts under, which is never `full`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<AutonomyMode>,
    /// The model that governed last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The effort that governed last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// How many permission requests of its live stretch wait for a person.
    #[serde(default)]
    pub pending_permissions: u32,
    /// Why it is paused; present exactly when it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pause: Option<ConversationPause>,
}

/// Result of `conversation/list`, the latest activity first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationListResult {
    /// One entry per conversation.
    pub conversations: Vec<ConversationInfo>,
}

/// Params of `conversation/log`: a page of the whole thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationLogParams {
    /// The conversation, by its id or by the id of any of its stretches.
    pub conversation_id: String,
    /// The project it belongs to; absent looks for it across projects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_root: Option<String>,
    /// First line of the thread to return (0-based); defaults to 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u32>,
    /// Maximum lines to return; defaults to the page size of `session/log`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// Where one stretch sits in its conversation's thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StretchStart {
    /// The stretch.
    pub session_id: String,
    /// The line of the thread its log starts at.
    pub offset: u32,
    /// How many lines its log has.
    pub lines: u32,
}

/// Result of `conversation/log`: raw lines of the logs of the conversation's
/// stretches, as they are and in order, with the map of where each stretch
/// starts. No line is added: the separator between two stretches is the
/// surface's, drawn from the end of one and the start of the next.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationLogResult {
    /// The id of the conversation, whichever stretch named it.
    pub conversation_id: String,
    /// Total lines in the thread.
    pub total: u32,
    /// Offset of the first returned line.
    pub offset: u32,
    /// The raw JSONL lines in `[offset, offset + lines.len())`.
    pub lines: Vec<String>,
    /// Every stretch, in order, with where it starts.
    pub stretches: Vec<StretchStart>,
}

/// Params of `conversation/watch`: declare (or drop) this connection's
/// interest in the events of a conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationWatchParams {
    /// The conversation, by its id or by the id of any of its stretches.
    pub conversation_id: String,
    /// The project it belongs to; absent looks for it across projects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_root: Option<String>,
    /// `true` to receive its events on this connection, `false` to stop.
    pub watch: bool,
}

/// Params of `conversation/handoff-report`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationHandoffReportParams {
    /// The conversation, by its id or by the id of any of its stretches.
    pub conversation_id: String,
    /// The project it belongs to; absent looks for it across projects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_root: Option<String>,
}

/// Result of `conversation/handoff-report`: the report the daemon composes
/// from its own record of the conversation, bounded, with how much it left
/// out. No model writes it and no file of the agent is read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationHandoffReportResult {
    /// The id of the conversation, whichever stretch named it.
    pub conversation_id: String,
    /// The report, as it would travel at the head of the first prompt.
    pub report: String,
    /// How many lines it has.
    pub lines: u32,
    /// How many lines of the record's account it left out to stay bounded.
    pub omitted: u32,
}

/// Result of `conversation/watch`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationWatchResult {
    /// The id of the conversation, whichever stretch named it.
    pub conversation_id: String,
    /// Whether this connection is now watching it.
    pub watching: bool,
    /// Its live stretch, when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}

/// Where in a session's life its agent failed (conversacion-que-continua
/// design D7). A surface words the failure by this and by the cause's kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailurePhase {
    /// The agent's process could not be started.
    Launch,
    /// The agent did not complete `initialize`.
    Handshake,
    /// The agent did not open or load its session, or refused what was asked
    /// of it before the first prompt.
    Open,
    /// A prompt the agent had taken ended in an error.
    Turn,
    /// The agent's process ended before the session did.
    Exit,
}

impl FailurePhase {
    /// Every phase, for the tests that must walk all of them.
    pub const ALL: [Self; 5] = [
        Self::Launch,
        Self::Handshake,
        Self::Open,
        Self::Turn,
        Self::Exit,
    ];

    /// The stable wire name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Launch => "launch",
            Self::Handshake => "handshake",
            Self::Open => "open",
            Self::Turn => "turn",
            Self::Exit => "exit",
        }
    }
}

/// The cause of a failure as the agent gave it, not reworded: what one of
/// Meltemi's adapters puts in the data of its refusal. An agent that gives a
/// message and nothing else leaves that message as the detail. It never
/// carries the agent process's error output or a value of its environment.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FailureCause {
    /// The agent's own class of the failure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// The piece the failure is about, as the agent names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    /// What happened, in the agent's words.
    pub detail: String,
    /// What the agent says a person can do about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remedy: Option<String>,
}

/// One expanded `@` reference: the path and how many bytes it injected (0 when
/// not found or truncated to nothing).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefExpansion {
    /// The referenced path.
    pub path: String,
    /// Bytes injected into the prompt for this reference.
    pub bytes: u64,
    /// Whether the reference could not be found.
    pub not_found: bool,
    /// Whether the injected content was truncated by a limit.
    pub truncated: bool,
}

/// Params of the `session/event` notification (daemon -> client).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionEventParams {
    /// The session the event belongs to.
    pub session_id: String,
    /// The event.
    pub event: SessionEvent,
}

/// Why identity could not be answered.
///
/// Three separate reasons, because "there is no table", "I cannot find the
/// binary" and "this machine has not signed in" ask for three different remedies
/// (identidad-propia design D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityUnavailable {
    /// No `[identity]` table in the user's configuration. Identity is opt-in.
    NotConfigured,
    /// The mesh client was not found where the configuration named it.
    ClientMissing,
    /// The client is there and this machine is not signed in to the mesh.
    NotLinked,
}

/// Whether one of the user's machines is reachable on the mesh right now.
///
/// Presence, not control: knowing a machine is online says nothing about being
/// able to do anything to it, and Meltemi offers nothing that would
/// (identidad-propia design D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeshPresence {
    Online,
    Offline,
}

/// One machine of the user's mesh, as its own client reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeshMachine {
    /// The name the mesh knows it by.
    pub name: String,
    pub presence: MeshPresence,
    /// The operating system the mesh reports for it, when it reports one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// When it was last seen (RFC 3339, UTC), when the mesh says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen: Option<String>,
    /// Whether this is the machine the daemon runs on.
    pub this_machine: bool,
}

/// Params of `identity/status`: none. Identity is of the person and the machine,
/// not of a project, so this does not take a project root.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityStatusParams {}

/// Result of `identity/status`.
///
/// `available: false` with a reason is an **answer**, not an error of the daemon:
/// a user who never wanted identity is not in a broken state (design D5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityStatusResult {
    /// Whether identity could be read at all.
    pub available: bool,
    /// Why not, when it could not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<IdentityUnavailable>,
    /// The remedy for that reason, in English like every remedy of the daemon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remedy: Option<String>,
    /// Who the user is on their mesh, as the mesh names them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// Whose mesh this is: the configured `login-server`, else the name the mesh
    /// gives itself, else the value of `[identity] mesh` (design D2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// This machine's name on the mesh.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub this: Option<String>,
    /// The user's machines. Empty when identity is unavailable, and empty is not
    /// an error: a mesh of one machine is a mesh.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub machines: Vec<MeshMachine>,
}

/// Params of `identity/link`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityLinkParams {
    /// The name to ask the mesh for, when the user wants one of their choosing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hostname: Option<String>,
}

/// Result of `identity/link`: the gesture, as text, in both shells.
///
/// Handed back and never run. A daemon that executed a login would be a daemon
/// that holds someone's session, and §2 does not allow that even for the user's
/// own mesh (design D3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityLinkResult {
    /// The gesture as one line, for reading and copying.
    pub command: String,
    /// The same gesture as the argument vector, for a surface that RUNS it.
    ///
    /// Not a convenience: a client that re-split `command` on spaces would break
    /// a client path that has one, which is the very bug the two quoted forms
    /// exist to prevent. The first element is the program; the rest are its
    /// arguments, and no shell is involved anywhere (identidad-propia 3.1).
    pub args: Vec<String>,
    /// The same, written for a POSIX shell.
    pub posix: String,
    /// The same, written for PowerShell.
    pub powershell: String,
    /// Whether running it is expected to open a browser, so a surface can say so
    /// before the user is surprised by one.
    pub opens_browser: bool,
    /// The login server the gesture names, when the configuration set one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login_server: Option<String>,
}

/// Params of the `session/state` notification (daemon -> client).
///
/// An **affirmation**, not a difference: it states where the session stands, so
/// applying it twice, or applying two of them out of order, converges on the
/// last one that arrived. That is what removes the need for a sequence number
/// and what makes the opening snapshot safe to race against the first
/// transition (estado-en-vivo design D1).
///
/// Nothing of the project travels here. No instruction, no title, no turn text:
/// what a client could not read before, it still cannot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionStateParams {
    /// How much the session decides on its own right now: its autonomy mode,
    /// or `null` while its rules decide alone.
    ///
    /// It is part of where a session stands, and it travels here so that every
    /// client sees at once a session that another client put in the mode that
    /// stops asking: the list is read now and then, and that mode has to be in
    /// sight for as long as it lasts (modo-sin-preguntas D7). Always written,
    /// `null` included, so that a client can tell "no mode" from a daemon that
    /// does not say; one that finds no such field keeps what the list said.
    #[serde(default)]
    pub mode: Option<AutonomyMode>,
    /// The session this affirmation is about.
    pub session_id: String,
    /// The repository root the session runs in — the same spelling
    /// `session/list` reports, so a client can narrow by project without
    /// asking again.
    pub project_root: String,
    /// Where the session stands.
    pub state: SessionState,
    /// When it entered that state (RFC 3339, UTC).
    ///
    /// A wall clock rather than a monotonic instant, because it crosses the
    /// wire and a surface subtracts it to show "working for 40 s". Without it a
    /// clock can only stay blank or lie (design D6).
    pub since: String,
    /// How many of this session's permission requests are waiting on a human.
    pub pending_permissions: u32,
}

/// One task to assign, with the agents that will work it and the files it
/// declares it touches. More than one agent on the same task is a race.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeTask {
    /// The change the task belongs to.
    pub change: String,
    /// The task label (e.g. `1.2`).
    pub task: String,
    /// The agents assigned to this task (>1 = a race).
    pub agents: Vec<String>,
    /// The files the task declares it touches (for overlap serialization).
    #[serde(default)]
    pub files: Vec<String>,
}

/// Params of `worktree/assign`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeAssignParams {
    /// Absolute path to the repository root.
    pub project_root: String,
    /// The tasks to assign.
    pub tasks: Vec<WorktreeTask>,
}

/// One worktree the daemon manages, as reported over the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Worktree {
    /// The change the worktree serves.
    pub change: String,
    /// The task label.
    pub task: String,
    /// The agent that owns this worktree.
    pub agent: String,
    /// Absolute path of the worktree on disk.
    pub path: String,
    /// The managed branch checked out in the worktree.
    pub branch: String,
    /// The base revision the worktree was created from.
    pub base_rev: String,
    /// Whether this worktree competes with others on the same task (a race).
    pub competitor: bool,
}

/// One batch of the assignment plan: its tasks run in parallel; batches run in
/// sequence. `serializedReason` explains why a batch was split off (overlap).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeBatch {
    /// The task labels running in parallel in this batch.
    pub tasks: Vec<String>,
    /// Why this batch was serialized after the previous one, if it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serialized_reason: Option<String>,
}

/// Result of `worktree/assign`: the parallel/serial plan plus every worktree
/// created (one per agent per task, all from the same fixed base).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeAssignResult {
    /// The common base revision fixed for the whole assignment.
    pub base_rev: String,
    /// The parallel/serial batching of tasks.
    pub batches: Vec<WorktreeBatch>,
    /// Every worktree created for the assignment.
    pub worktrees: Vec<Worktree>,
}

/// Params of `worktree/list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeListParams {
    /// Absolute path to the repository root.
    pub project_root: String,
}

/// Result of `worktree/list`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeListResult {
    /// The worktrees the daemon manages for this project (its own only).
    pub worktrees: Vec<Worktree>,
}

/// Params of `worktree/remove`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeRemoveParams {
    /// Absolute path to the repository root.
    pub project_root: String,
    /// Absolute path of the managed worktree to remove.
    pub path: String,
    /// Confirmation to remove a worktree with uncommitted changes.
    #[serde(default)]
    pub force: bool,
}

/// Result of `worktree/remove`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeRemoveResult {
    /// Whether the worktree was removed.
    pub removed: bool,
}

/// Params of `worktree/diff`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeDiffParams {
    /// Absolute path to the repository root.
    pub project_root: String,
    /// The change whose task competitors to compare.
    pub change: String,
    /// The task label whose competitors to compare.
    pub task: String,
}

/// One competitor's result in a race: its diff against the common base, plus
/// the provenance of the last turn dispatched over that lane
/// (tablero-de-carrera design D1). Every provenance field is additive and
/// omissible: a lane with no dispatch on record states nothing rather than
/// guessing, and omitting them all serializes exactly as before they existed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeCompetitorDiff {
    /// The agent that produced this result.
    pub agent: String,
    /// The worktree path.
    pub path: String,
    /// The files changed against the common base.
    pub changed_files: Vec<String>,
    /// The unified diff against the common base.
    pub diff: String,
    /// How the last dispatch over this lane resolved its binary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<FleetResolutionSource>,
    /// The launch profile — the subscription — that ran the lane: the NAME
    /// only, never its env overlay (§2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// The integration level the lane's dispatch ran at (1-4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    /// The session that ran the lane's last dispatch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// Whether the lane's branch carries a commit over its own base.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub committed: Option<bool>,
    /// The lane's head commit SHA, when it committed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha: Option<String>,
    /// The base revision THIS lane was created from. Lanes of one task
    /// normally share it; when they do not, each keeps its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_rev: Option<String>,
}

/// Result of `worktree/diff`: every competitor of the task, side by side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeDiffResult {
    /// The common base revision the diffs are taken against.
    pub base_rev: String,
    /// One entry per competing agent.
    pub competitors: Vec<WorktreeCompetitorDiff>,
}

/// Params of `worktree/merge-file`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeMergeFileParams {
    /// Absolute path to the repository root.
    pub project_root: String,
    /// Absolute path of the worktree chosen as the integration base.
    pub target: String,
    /// Absolute path of the worktree to take the file from.
    pub source: String,
    /// The file (relative to the worktree root) to apply.
    pub file: String,
    /// Explicit human confirmation: nothing is applied without it.
    #[serde(default)]
    pub confirm: bool,
}

/// Result of `worktree/merge-file`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeMergeFileResult {
    /// Whether the file was applied into the target worktree.
    pub applied: bool,
}

/// Params of `worktree/dispatch`. `agent` is a profile, catalog id, or free
/// label (resolved in that order).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeDispatchParams {
    pub project_root: String,
    pub change: String,
    pub task: String,
    pub agent: String,
    /// How much this dispatch decides on its own. This is where `semi` means
    /// the most, because a dispatched competitor really does have a worktree of
    /// its own to be contained in. Absent composes nothing, as everywhere else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<AutonomyMode>,
    /// The provider's model name, verbatim and opaque (design D1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The provider's effort level, verbatim and opaque.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
}

/// How a dispatch resolved its competitor's binary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchResolution {
    /// The effective binary (program).
    pub binary: String,
    /// How the name resolved.
    pub source: FleetResolutionSource,
    /// The integration level of the resolved agent.
    pub level: u8,
    /// The profile name, when resolved via a launch profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
}

/// Result of `worktree/dispatch`: one competitor's turn + traceability commit.
/// `task_ticked` is always `false` — a competitor does not own the task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeDispatchResult {
    pub change: String,
    pub task: String,
    pub agent: String,
    /// How the competitor's binary was resolved.
    pub resolution: DispatchResolution,
    /// The worktree the turn ran in.
    pub worktree: String,
    /// Whether the turn produced a commit.
    pub committed: bool,
    /// The commit SHA, when committed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha: Option<String>,
    /// The files changed against the common base.
    pub changed_files: Vec<String>,
    /// The mapped ACP turn status.
    pub status: TurnStatus,
    /// Always `false`: a dispatch never marks the task.
    pub task_ticked: bool,
    /// The session the dispatch opened, so whoever dispatched can correlate the
    /// lane with the session that ran it (tablero-de-carrera design D2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// Present, and `true`, only when the turn whose status this reports ended
    /// having said and done nothing (turno-vacio-es-error design D3). The
    /// status stays what the agent reported: this is measured beside it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub empty_turn: bool,
}

/// Parameters of `worktree/apply-edit` (gui-tauri-paridad design D5): the
/// target tree is the project root, or a managed worktree when the
/// change/task/agent triple is given. `content` replaces the file whole; the
/// write is refused unless `confirm` acknowledges an active session or an
/// in-flight turn on the tree (soft lock, never a hard lock).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeApplyEditParams {
    /// Absolute path of the repository root.
    pub project_root: String,
    /// With `task` and `agent`, addresses a managed worktree.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The file to write, relative to the target tree.
    pub file: String,
    /// The full new content of the file (UTF-8).
    pub content: String,
    /// Acknowledges the tree's activity when it is not free.
    #[serde(default)]
    pub confirm: bool,
}

/// The tree activity observed by `worktree/apply-edit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreeEditState {
    /// No session runs on the tree: the edit applies without friction.
    Free,
    /// A session is registered on the tree but no turn is in flight:
    /// simple confirmation required.
    SessionActive,
    /// The agent is inside a turn on the tree: reinforced confirmation
    /// required.
    TurnInFlight,
}

/// Where the `human_edit` event was appended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditLogDestination {
    /// The active session's JSONL log.
    Session,
    /// The project-scoped edits log (no session was active on the tree).
    Project,
}

/// Result of `worktree/apply-edit`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeApplyEditResult {
    /// The file written, relative to its tree.
    pub file: String,
    /// Bytes written.
    pub bytes_written: u64,
    /// The activity observed at apply time.
    pub tree_state: TreeEditState,
    /// Where the `human_edit` event landed.
    pub logged_to: EditLogDestination,
}

/// Identifies one task's worktree checkpoint by change, task and agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointCreateParams {
    /// Absolute path to the repository root.
    pub project_root: String,
    /// The change the task belongs to.
    pub change: String,
    /// The task label the checkpoint precedes.
    pub task: String,
    /// The agent whose worktree is snapshotted.
    pub agent: String,
}

/// One pre-task checkpoint of a worktree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Checkpoint {
    /// The change the task belongs to.
    pub change: String,
    /// The task label the checkpoint precedes.
    pub task: String,
    /// The agent whose worktree was snapshotted.
    pub agent: String,
    /// The technical ref under `refs/meltemi/checkpoints/`.
    pub git_ref: String,
    /// Absolute path of the worktree the checkpoint restores.
    pub worktree: String,
    /// RFC 3339 UTC moment the checkpoint was created.
    pub created_at: String,
    /// Approved out-of-tree operations accumulated for this task (irreversible).
    #[serde(default)]
    pub irreversible: Vec<String>,
}

/// Result of `checkpoint/create`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointCreateResult {
    /// The checkpoint that was created.
    pub checkpoint: Checkpoint,
}

/// Params of `checkpoint/list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointListParams {
    /// Absolute path to the repository root.
    pub project_root: String,
    /// Optional change filter; omitted lists every checkpoint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
}

/// Result of `checkpoint/list`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointListResult {
    /// The checkpoints, most recent first.
    pub checkpoints: Vec<Checkpoint>,
}

/// Params of `checkpoint/revert`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointRevertParams {
    /// Absolute path to the repository root.
    pub project_root: String,
    /// The change the task belongs to.
    pub change: String,
    /// The task label to revert.
    pub task: String,
    /// The agent whose worktree to restore.
    pub agent: String,
    /// Explicit human confirmation: nothing is reverted without it.
    #[serde(default)]
    pub confirm: bool,
}

/// The honest scope of a reversion: what the restore covered and what it could
/// not undo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevertScope {
    /// Whether the worktree was restored to the checkpoint (tracked state and
    /// removal of later untracked files).
    pub worktree_restored: bool,
    /// Whether the reversion is complete: the worktree was restored and no
    /// out-of-tree operation remains in effect.
    pub complete: bool,
    /// Approved out-of-tree operations that remain in effect (irreversible).
    #[serde(default)]
    pub irreversible: Vec<String>,
}

/// Result of `checkpoint/revert`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointRevertResult {
    /// Whether the worktree was reverted.
    pub reverted: bool,
    /// The honest scope of what the reversion covered.
    pub scope: RevertScope,
}

/// Params of `checkpoint/record-op`: record one approved out-of-tree operation
/// against a task, so its reversion declares the operation irreversible.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointRecordOpParams {
    /// Absolute path to the repository root.
    pub project_root: String,
    /// The change the task belongs to.
    pub change: String,
    /// The task label the operation ran under.
    pub task: String,
    /// The agent that ran the operation.
    pub agent: String,
    /// A human-readable description of the out-of-tree operation.
    pub operation: String,
}

/// Result of `checkpoint/record-op`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointRecordOpResult {
    /// Whether the operation was recorded.
    pub recorded: bool,
}

/// One requirement a task implements, for the `Meltemi-Req` trailer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskRequirement {
    /// The capability (spec) the requirement lives in.
    pub capability: String,
    /// The requirement name (free text; slugged into the trailer).
    pub requirement: String,
}

/// Params of `commit/task`. With `confirm` false the daemon returns the
/// proposed message and the diff summary without committing (supervised
/// preview); with `confirm` true it applies the commit (autonomous, or the
/// human's approval). The title/body are the editable inputs — the daemon
/// guarantees the message form and trailers either way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitTaskParams {
    /// Absolute path to the repository root.
    pub project_root: String,
    /// The change the task belongs to.
    pub change: String,
    /// The task label being committed.
    pub task: String,
    /// The agent whose worktree is committed.
    pub agent: String,
    /// The imperative English title (the daemon enforces the convention).
    pub title: String,
    /// The optional body (what/why); the agent may propose it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// The requirements this task implements (one `Meltemi-Req` each).
    #[serde(default)]
    pub requirements: Vec<TaskRequirement>,
    /// The files the task declared it touches, to verify the commit's scope.
    #[serde(default)]
    pub declared_files: Vec<String>,
    /// Whether to apply the commit (true) or only preview it (false).
    #[serde(default)]
    pub confirm: bool,
}

/// Result of `commit/task`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitTaskResult {
    /// Whether a commit was applied (false for a preview).
    pub committed: bool,
    /// The final, convention-guaranteed commit message (with trailers).
    pub message: String,
    /// The commit SHA, when applied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha: Option<String>,
    /// The files the commit changed against the checkpoint base.
    pub changed_files: Vec<String>,
    /// Committed paths outside the task's declared scope — reported, never
    /// hidden (empty when the scope matches or nothing was declared).
    pub deviations: Vec<String>,
    /// Whether the worktree is clean after the commit (atomicity).
    pub tree_clean: bool,
}

/// Params of `sdd/verify`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddVerifyParams {
    /// Absolute path to the repository root.
    pub project_root: String,
    /// The change whose requirements to verify.
    pub change: String,
}

/// One scenario's verification status in the checklist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyScenario {
    /// The capability (spec) the scenario belongs to.
    pub capability: String,
    /// The requirement the scenario belongs to.
    pub requirement: String,
    /// The scenario name.
    pub scenario: String,
    /// `linked` (a test names it), `manual` (marked with a note), or
    /// `unverified`.
    pub status: String,
    /// The note recorded with a manual verification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Result of `sdd/verify`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddVerifyResult {
    /// One entry per scenario of the change's deltas.
    pub scenarios: Vec<VerifyScenario>,
    /// How many scenarios are verified (linked or manual).
    pub verified: u32,
    /// The total number of scenarios.
    pub total: u32,
    /// Whether every scenario is verified.
    pub complete: bool,
}

/// Params of `sdd/verify-mark`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddVerifyMarkParams {
    /// Absolute path to the repository root.
    pub project_root: String,
    /// The change the scenario belongs to.
    pub change: String,
    /// The scenario name to mark verified.
    pub scenario: String,
    /// The note justifying the manual verification.
    pub note: String,
}

/// Result of `sdd/verify-mark`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddVerifyMarkResult {
    /// Whether the manual mark was recorded.
    pub marked: bool,
}

/// One requirement exception for archiving: a scenario allowed through the gate
/// without verification, with a justification recorded in the history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveException {
    /// The scenario being excepted.
    pub scenario: String,
    /// Why it is allowed through unverified.
    pub justification: String,
}

/// Params of `sdd/archive`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddArchiveParams {
    /// Absolute path to the repository root.
    pub project_root: String,
    /// The change to archive.
    pub change: String,
    /// Confirmation to proceed when the living specs tree is dirty.
    #[serde(default)]
    pub confirm: bool,
    /// Explicit exceptions for unverified requirements (recorded).
    #[serde(default)]
    pub exceptions: Vec<ArchiveException>,
}

/// Result of `sdd/archive`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddArchiveResult {
    /// The capabilities whose living specs were folded.
    pub capabilities: Vec<String>,
    /// Where the change was preserved in the dated history.
    pub archived_to: String,
    /// Whether the projected context was regenerated after the fold.
    pub projection_regenerated: bool,
    /// The scenarios that passed the gate as recorded exceptions.
    #[serde(default)]
    pub excepted: Vec<String>,
}

/// Params of `sdd/implement`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddImplementParams {
    /// Absolute path to the repository root.
    pub project_root: String,
    /// The change whose `tasks.md` to deploy.
    pub change: String,
    /// The agent to deploy on each task.
    pub agent: String,
    /// Plan only: return the eligible sequence without touching anything.
    #[serde(default)]
    pub plan_only: bool,
    /// Request autonomous mode (direct commits within permission rules). Without
    /// applicable rules the deployment degrades to supervised, with a notice.
    #[serde(default)]
    pub autonomous: bool,
}

/// One task's outcome in a deployment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImplementTask {
    /// The task id.
    pub id: String,
    /// The task description.
    pub description: String,
    /// `planned` (plan mode), `committed` (done this run), `already-done`
    /// (ticked before), or `pending` (not reached — e.g. after interruption).
    pub status: String,
    /// The commit SHA, when the task was committed this run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha: Option<String>,
}

/// Result of `sdd/implement`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddImplementResult {
    /// The deployment mode actually run: `plan` or `act`.
    pub mode: String,
    /// Whether the run was autonomous (false when supervised or degraded).
    pub autonomous: bool,
    /// Why autonomy was degraded to supervised, when it was (e.g. no rules).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub degraded: Option<String>,
    /// The tasks and their outcomes, in order.
    pub tasks: Vec<ImplementTask>,
    /// The ids committed this run.
    pub committed: Vec<String>,
}

/// Params of `change/list`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeListParams {
    /// Absolute path to the repository root.
    pub project_root: String,
    /// Maximum entries to return (active first, then archived).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// Which of a change's artifacts are present on disk.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeArtifacts {
    pub proposal: bool,
    pub design: bool,
    pub tasks: bool,
    pub specs: bool,
}

/// One change in the listing, with its aggregated state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeInfo {
    /// The change name (kebab-case).
    pub name: String,
    /// Whether it is archived history.
    pub archived: bool,
    /// The archive date, when archived.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived_at: Option<String>,
    /// Which artifacts are present.
    pub artifacts: ChangeArtifacts,
    /// Tasks ticked / total.
    pub tasks_done: u32,
    pub tasks_total: u32,
    /// Review items decided / total.
    pub review_decided: u32,
    pub review_total: u32,
    /// Verify scenarios verified / total.
    pub verified: u32,
    pub verify_total: u32,
    /// Whether an authoring gate awaits a human decision on this change.
    pub gate_pending: bool,
    /// The artifact the pending gate is about (`proposal`, `specs`, `design`,
    /// `tasks`, `constitution`); absent when no gate is pending.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate_artifact: Option<String>,
}

/// Result of `change/list`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeListResult {
    /// Active changes first (name asc), then archived (most recent first).
    pub changes: Vec<ChangeInfo>,
}

/// Params of `change/show`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeShowParams {
    pub project_root: String,
    pub change: String,
}

/// One artifact of a change, verbatim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeArtifact {
    /// `proposal` | `design` | `tasks`.
    pub name: String,
    pub content: String,
}

/// One capability delta of a change, verbatim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeDelta {
    pub capability: String,
    pub content: String,
}

/// Result of `change/show`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeShowResult {
    pub name: String,
    pub artifacts: Vec<ChangeArtifact>,
    pub deltas: Vec<ChangeDelta>,
}

/// Params of `change/workspace`: give me the change's workshop
/// (rama-por-change D4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeWorkspaceParams {
    /// Absolute path to the repository root.
    pub project_root: String,
    /// The change whose workshop is asked for.
    pub change: String,
    /// Mount the workshop on this branch instead of the change's name.
    /// Naming it IS the consent: an existing branch the daemon did not create
    /// is taken as chosen, not refused. Mutually exclusive with `unique`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Mint a fresh workshop with a unique suffix on branch and worktree, so
    /// several workshops of one change coexist. Never a re-encounter.
    /// Mutually exclusive with `branch`. Absent means false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unique: bool,
}

/// Result of `change/workspace`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeWorkspaceResult {
    /// The change the workshop belongs to.
    pub change: String,
    /// The workshop's branch.
    pub branch: String,
    /// Absolute path of the workshop's worktree.
    pub path: String,
    /// Whether an existing managed workshop was returned rather than created.
    pub reencountered: bool,
    /// The default branch new workshops are created from.
    pub base_branch: String,
}

/// Params of `change/land`: land the workshop's branch onto the default
/// branch (rama-por-change D5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeLandParams {
    /// Absolute path to the repository root.
    pub project_root: String,
    /// The change whose workshop lands.
    pub change: String,
    /// The workshop branch to land; absent means the change's own name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Perform the merge. Absent means false: preview only, nothing merges.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub confirm: bool,
}

/// One commit that would land (or landed): its short sha and title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LandCommit {
    /// Abbreviated commit sha.
    pub sha: String,
    /// The commit's title line.
    pub title: String,
}

/// Result of `change/land`: the preview, and — only with `confirm` — the
/// merge that was performed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeLandResult {
    /// The change whose workshop this is.
    pub change: String,
    /// The workshop branch.
    pub branch: String,
    /// The default branch it lands onto.
    pub base_branch: String,
    /// The commits that would land (preview) or landed, newest first.
    pub commits: Vec<LandCommit>,
    /// The files those commits touch, deduplicated.
    pub files: Vec<String>,
    /// Whether the merge was performed; false is the preview.
    pub landed: bool,
    /// The merge commit, present only when landed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merge_sha: Option<String>,
}

/// Params of `spec/list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecListParams {
    pub project_root: String,
}

/// One living-truth capability with its counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecInfo {
    pub capability: String,
    pub requirements: u32,
    pub scenarios: u32,
}

/// Result of `spec/list`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecListResult {
    pub specs: Vec<SpecInfo>,
}

/// Params of `spec/show`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecShowParams {
    pub project_root: String,
    pub capability: String,
}

/// One EARS step of a scenario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecStep {
    /// The classified marker word (`when`, `then`, …).
    pub marker: String,
    pub text: String,
}

/// One scenario of a requirement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecScenario {
    pub name: String,
    pub steps: Vec<SpecStep>,
}

/// One requirement of a living-truth capability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecRequirement {
    pub name: String,
    pub description: String,
    pub scenarios: Vec<SpecScenario>,
}

/// Result of `spec/show`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecShowResult {
    pub capability: String,
    pub requirements: Vec<SpecRequirement>,
}

/// Params of `sdd/validate`. With no `change`, the whole living truth is
/// validated structurally.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddValidateParams {
    pub project_root: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
}

/// One validation finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidateDiagnostic {
    pub capability: String,
    /// `file:line` anchor of the finding.
    pub location: String,
    pub message: String,
}

/// Result of `sdd/validate`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SddValidateResult {
    /// `change` or `living-truth`.
    pub scope: String,
    /// The change validated, when scope is `change`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// Whether the validation is clean (no diagnostics).
    pub clean: bool,
    pub diagnostics: Vec<ValidateDiagnostic>,
}
