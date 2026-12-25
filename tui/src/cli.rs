// SPDX-License-Identifier: Apache-2.0

//! Argument grammar and dispatch planning (design D1, D2).
//!
//! [`plan`] is a pure function of the arguments and whether stdout is a TTY, so
//! the whole grammar and the CLI↔TUI dispatch rule are unit-testable without a
//! terminal or a daemon. It never performs I/O.

/// Subcommands reserved for the SDD authoring cycle. The cycle is now fully
/// operative (comando-implement un-reserved `implement`), so nothing remains
/// reserved; the list is kept for the grammar's forward-compatibility.
use meltemi_proto::{AutonomyMode, AutonomyUntil, PermissionRuleScope};

use crate::format::Format;

pub const RESERVED: &[&str] = &[];

/// Every flag the grammar accepts, and no other: anything else that looks like
/// a flag is refused before it can mean anything. A test pins the exact list,
/// so adding a flag is a change someone reviews — and none of these grants a
/// permission on its own. `--mode` is a posture, not a grant: under it a user's
/// deny prevails (aprobador-en-el-cli design D8). The one mode that stops
/// asking is named in the command, and `--yes` only stands for the answer to
/// its warning where no terminal can ask (modo-sin-preguntas D3).
pub const FLAGS: &[&str] = &[
    "--",
    "--json",
    "--yaml",
    "--no-color",
    "--help",
    "-h",
    "--version",
    "-V",
    "--exec",
    "--all",
    "--project",
    "--since",
    "--until",
    "--agent",
    "--mode",
    "--model",
    "--effort",
    "--forge-profile",
    "--forge-installation",
    "--branch",
    "--unique",
    "--option",
    "--remember",
    "--follow",
    "--hostname",
    "--check",
    "--yes",
    "--id",
    "--dry-run",
    "--diff",
    "--thread",
    "--last",
    "--report",
    "--report-file",
    "--no-report",
];

/// What `approve` and `deny` answer to more than one request id: one decision
/// per request, and the place where granting without being asked is written
/// (verbos-del-agent-boss design D3).
const ONE_AT_A_TIME: &str = "decides one request at a time, never in bulk: name one request id \
     (`meltemi permissions` lists them). To grant without being asked, write a permission rule \
     in the project's .meltemi/permissions.toml or in your global permissions.toml, or start the \
     session with `--mode`";

/// Help text for the scriptable surface.
pub const USAGE: &str = "\
meltemi — spec-driven control plane for coding agents

USAGE:
    meltemi [--json] <subcommand> [args]
    meltemi                       launch the interactive interface

SUBCOMMANDS:
    status              show daemon version, uptime and active sessions
    propose <idea> [project-root] [--agent <id|profile>]
                        scaffold a change proposal and delegate it to an agent
    forge profiles [project-root]
    forge session <id>
    forge drawing <id> <input|output>
    forge capture <id> <input|output> <file> <diagram> [revision]
                        inspect a session or its saved drawing with the IDE daemon
    fleet               list the fleet as a tree: each installed agent with its
                        level, its state and its configurations, then the
                        agents that are not installed, with how to install them
    link <agent> <name…> [--id <identifier>] [--dry-run]
                        add a configuration to a catalog agent. The name is
                        free: capitals and spaces are welcome, in several words
                        or in quotes. Its identifier is derived from it and
                        printed with how to sign in. `--id` fixes the
                        identifier; `--dry-run` prints the one it would get
                        and creates nothing
    rename <identifier> <name…>
                        give a configuration another name; its identifier and
                        the folder its CLI signed in to do not change
    unlink <identifier> remove a configuration; the folder its CLI signed in to
                        is not deleted
    project             regenerate the projected context (AGENTS.md, ...)
    session <instruction> [project-root] [--agent <id|profile>] [--mode <mode>]
            [--model <name>] [--effort <level>] [--forge-profile <id|lock> | --forge-installation <id>]
                        start a free session on that project: no change, no
                        spec and no gate, and nothing of the government
                        relaxed — the fleet resolves the agent, permissions go
                        through the proxy, the log is append-only, and a
                        restore point is taken before the first turn (or its
                        absence is declared with the remedy that fits).
                        It WAITS for the turn and prints its outcome; the
                        session ends with it. Staying between turns is what the
                        desktop surface does, and it needs the event stream this
                        command has no way to read.
                        `--mode manual|semi|autonomous` says how much the
                        session decides on its own; absent, your permission
                        rules decide exactly as they always did. In each of
                        them an explicit deny of yours prevails and anything
                        irreversible escalates.
                        `--mode full [--until turn|session] [--yes]` starts it
                        with no questions, on the terms `autonomy` gives: it
                        asks first, and without a terminal it takes `--yes`.
                        `--model` and `--effort` are the PROVIDER's own words,
                        never checked against a catalog of ours: each travels
                        as the launch flag the agent's entry declares, else by
                        the option the agent announces, set and confirmed
                        before the first prompt. A lever the agent does not
                        take is refused by name, and no prompt is sent; the
                        output says the model and effort that governed
    sessions [root] [--follow]
                        list agent sessions (active and historical); with
                        --follow, write each change of state as it happens,
                        one record per line, until Ctrl+C or the daemon goes
    explore <topic> [--agent <id|profile>]
                        deliberate with the agent without writing
    plan <change>       refine design and sequence a change's tasks
    constitution        create or edit the project constitution
    review <change>     review a change's spec deltas as a checklist
    worktrees           list the worktrees Meltemi manages for a project
    assign <change> <task> <agents>
                        create an isolated worktree per agent from a common
                        base (comma-separate agents to race them on one task)
    race <change> <task>
                        show each competitor's diff against the common base
    dispatch <change> <task> <agent|profile>
                        run one competitor's turn over its worktree with that
                        agent's own binary (checkpoint -> turn -> commit); the
                        task is never ticked
    apply-edit <file> [<change> <task> <agent>] [confirm]
                        apply a human edit read from stdin through the daemon,
                        onto the project tree or a managed worktree; traceable
                        (human_edit). A running session or in-flight turn on
                        the tree demands the trailing `confirm` (soft lock)
    checkpoints [change]
                        list pre-task checkpoints (ref, moment, irreversibles)
    revert <change> <task> <agent> [confirm]
                        revert a task's worktree to its checkpoint; without the
                        trailing `confirm` it previews the scope (what won't undo)
    commit <change> <task> <agent> <title> [confirm]
                        the atomic per-task commit with traceability trailers;
                        without `confirm` it previews the message and diff
    verify <change>     the per-requirement verification checklist of a change
    archive <change> [confirm]
                        fold a verified change's deltas into the living truth
    projects            list the projects Meltemi has been pointed at
    projects register <path>
                        add a directory to that list: the daemon checks it
                        exists, canonicalizes it and creates nothing inside it
    projects forget <path>
                        drop it from the listing and nothing else — no file, no
                        session and no log is touched, and it comes back the
                        moment the project is used or registered again
    projects rules [root]
                        the rules the project's .meltemi/permissions.toml
                        brings, numbered, each in words with where it stands:
                        `waiting` (an allow nobody accepted on this machine:
                        it grants nothing), `accepted` or `always` (a deny,
                        which needs nobody's yes). `!` marks one that names no
                        command and no path. Ends with the fingerprint of what
                        it listed. A repository's allow rules govern only once
                        accepted here
    projects accept <root> <fingerprint> [<n>...]
                        accept the numbered rules that wait, or every one that
                        waits, with the fingerprint `projects rules` printed:
                        they govern at once in the project's live sessions. If
                        the file changed since it was listed nothing is
                        accepted and the command exits 12: list them again
    projects withdraw <root> <n>...
                        take back the acceptance of the numbered rules: they
                        wait again, from the next request on
    usage [day|week|month|total] [--project <root>|--all] [--since <ts>] [--until <ts>]
                        local usage accounting folded from the session records;
                        tokens only where the agent's official output reports
                        them, never estimated; the context and the cost an
                        agent reports over ACP are shown as its own figures,
                        summed per currency and never converted (`--all`
                        spans every project)
    changes             list changes (active and archived) with their state
    changes <session> [--diff [path]]
                        what changed in the folder of that session since its
                        restore point, whoever changed it: one line per file
                        with how it differs (A added, M modified, D deleted, R
                        renamed) and its lines added and removed. `--diff`
                        prints the diff of every file instead, or of the one
                        named. It only reads: nothing in the folder, its index,
                        its branches or its stash changes. What it is compared
                        with goes to stderr, and so does what was not printed:
                        a diff cut at the daemon's bound, a binary file, a file
                        whose name says it holds secrets. A session with no
                        restore point says so on stderr and lists the files its
                        log says the agent touched (`?`), with no diff. Under
                        `--json` the output is the daemon's answer
    show <change>       show a change: its artifacts and per-capability deltas
    workspace <change> [--branch <branch>|--unique]
                        the change's workshop: its own branch (the bare change
                        name) and a managed worktree from the default branch
                        tip; asking again re-encounters, never fails.
                        `--branch` mounts a chosen branch (naming it is
                        consent), `--unique` mints a suffixed workshop that
                        never collides — one or the other, not both
    land <change> [--branch <branch>] [confirm]
                        land the workshop branch on the default branch with a
                        --no-ff merge; without the trailing `confirm` it
                        previews the commits and files that would land. A
                        conflicted merge is aborted — the default branch stays
                        intact and the conflict is yours to resolve in git
    specs [capability]  list living-truth capabilities, or show one
    validate [change]   validate a change or the living truth (exit 14 on findings)
    implement <change> <agent> [plan]
                        deploy the agent over the change's tasks.md task by task
                        (checkpoint → turn → commit → tick); `plan` previews
    direct <session> <instruction>
                        steer an existing session: queue the instruction as an
                        active session's next turn; on a paused conversation it
                        does what `continue` does with an instruction
    conversations [project-root]
                        one entry per conversation, every stretch of it under
                        one id: how it stands, its stretches, and for a paused
                        one why it paused and what an instruction would do
    continue <conversation>|--last [instruction] [--mode <mode>]
             [--report | --report-file <path> | --no-report]
                        any stretch id names its conversation; `--last` is the
                        most recent of the project. Without an instruction it
                        says what one would do (resume, try again, or continue
                        with a report) and why it is paused, and changes
                        nothing. With one it continues the conversation, waits
                        for the turn and says first which of the three
                        happened. `--mode` is the autonomy of the new stretch.
                        `--report` prints the hand-off report and sends
                        nothing; `--report-file` sends that file's text as the
                        report; `--no-report` continues with none
    set-option <session> <option-id> <value>
                        set one of the options the AGENT announced for a live
                        session, without relaunching it; the option ids and
                        their values are the agent's, never a list of ours
    autonomy <session> manual|semi|autonomous|rules
                        change how much a live session decides on its own, from
                        its next request on; what was waiting and the new mode
                        grants goes through. `rules` is your rules alone
    autonomy <session> full [--until turn|session] [--yes]
                        no questions: the session grants everything but what you
                        denied in writing, Meltemi's own rules and configuration
                        files, and what the agent asks you. Every call stays in
                        its log. It lasts until the turn ends (`--until turn`,
                        the default) or for the whole session, and nothing
                        inherits it. With a terminal it prints what it does and
                        asks: only `y` is a yes, and Enter keeps the mode (exit
                        13). Without one it takes `--yes`, and without that it
                        changes nothing and exits 17. Any other mode leaves it
                        at once, with what it granted
    rules <session>     what governs a live session: its autonomy — until when,
                        when it is `full` — every rule that reaches it, with
                        its file, whether the agent's internal tools pass
                        without asking or ask, and why, and how many rules of
                        the project wait for acceptance and govern nothing
    forget <session> <number>
                        take back a rule of the session, by the number `rules`
                        gives it; one written in a file is edited in its file
    watch <session> [--thread]
                        follow a live session: each record of it as it happens,
                        one JSON object per line, until the session ends —
                        records only `log` has if this reader falls behind.
                        `--thread` follows its conversation, and every stretch
                        that opens after, until Ctrl+C. Ctrl+C stops following;
                        the session keeps running
    log <session> [--thread]
                        the session's append-only record as it is: one JSON
                        object per line, from its first record to now;
                        `--thread` prints every stretch of its conversation, in
                        order
    cancel <session>    cancel a live session, as the interactive `x` does: the
                        agent closes its turn and the session ends; says
                        whether it was still running when answered
    permissions         the permission requests waiting for a decision: id,
                        session, tool, title, how long each has waited, when it
                        expires, the options its agent offered, and whether it
                        is an internal tool of the agent
    approve <request> [--option <option-id>] [--remember session|project]
                        decide ONE waiting request with an option its agent
                        offered: its one-time approval when it offered exactly
                        one; `--option` names another of its approvals, and
                        naming it is consent. A request no longer waiting is
                        not decided (exit 12): the first decision wins.
                        `--remember` also makes the rule the daemon offers for
                        it — until the session ends, or written in the project —
                        and decides nothing when there is none
    deny <request> [--option <option-id>]
                        decide ONE waiting request with the agent's rejection,
                        or cancel it when the agent offered none; `--option`
                        names one of its rejections. Nothing decides in bulk
    harness [--agent <id>]
                        the harness that applies: every piece with the layer it
                        comes from, plus what is covered or unreadable and why
    machines            the machines you configured, with the one in use marked.
                        Reading only: each run of this CLI resolves its own
                        endpoint, so there is nobody here to switch
    identity            who you are on your OWN mesh, which machines it knows
                        and whether each is online. Meltemi reads your mesh
                        client; it has no accounts and issues no identity
    identity-link [--hostname <name>] [--exec]
                        print the gesture that links THIS machine to your mesh;
                        `--exec` runs your own client, which opens your browser
                        so you sign in with your own provider
    tunnel [user@host] [--exec]
                        compose the `ssh` command that reverse-forwards this
                        daemon's endpoint to a remote host; `--exec` runs it
    bridge              pump this daemon's local endpoint over stdio: the last
                        metre of remote access (`ssh <pc> meltemi bridge` is a
                        complete channel, named pipes included)
    stop                request an orderly daemon shutdown
    doctor              what is installed, what answers and what is missing,
                        each with what to do; never starts a daemon and never
                        runs an agent. Exits 14 when a row fails. Nothing is
                        sent anywhere: copy what you choose
    update [--check | --yes]
                        what Meltemi installed here, its version and the latest
                        release of each piece; asks only the public releases,
                        through the system's curl, and sends nothing of yours.
                        `--check` only looks and exits 16 when something is
                        newer. Without it, applies what Meltemi can apply after
                        asking (`--yes` skips that question); the core waits for
                        a person before ending live sessions. Exits 13 when
                        nothing was confirmed
    version             print the client version
    lead start <project> <claude-profile> <instruction>
                        start a Lead Agent for a Git project
    lead list           list active coordinators across projects
    lead setup <project> [trust <fingerprint> | revoke]
                        inspect or approve the project's committed worktree setup
    lead status <project> <session-id>
    lead stop <project> <session-id> [coordinator-only]
                        inspect or stop the coordinator and its workers
    help                print this help

PERMISSIONS:
    When stdin and stderr are a terminal, each permission an agent asks for
    is asked on stderr — never on stdout — with what the agent sent (tool,
    title, command, path, content) and the agent's own options by number.
    `d` or Esc denies with the agent's rejection. `s` allows and remembers
    it until the session ends; `r` allows and writes the rule in the project,
    confirmed with `y`. Both are offered only when a rule can be made, and
    govern at once. Ctrl+C cancels the session and the command exits 13. A
    key counts only once the question could be read: keys typed before it,
    and keys arriving together, answer nothing. A question that expires or
    is decided elsewhere is withdrawn with its reason.
    Without a terminal every request is denied with the agent's rejection;
    to grant without a human, write a rule in your global permissions.toml,
    or in .meltemi/permissions.toml and accept it on this machine with
    `meltemi projects accept`: a repository's allow rules grant nothing until
    then. No flag grants a permission on its own. The
    one way to stop being asked is the mode `full`, named in the command;
    where no terminal can ask, `--yes` stands for the answer to its warning.
    A request that waits in the daemon's queue — one opened by the desktop
    surface or the interactive shell — can be decided from any other shell,
    a script or `ssh <pc>` with no terminal: `meltemi permissions` lists
    them and `meltemi approve|deny <request>` decides one of them.

GLOBAL FLAGS:
    --json              emit machine-readable JSON on stdout
    --yaml              emit machine-readable YAML on stdout (one of --json/--yaml)
    --no-color          render without colour (also NO_COLOR, TERM=dumb, or a
                        non-terminal stdout)
    -h, --help          print this help
    -V, --version       print the client version";

/// The numbers of rules as `projects rules` printed them, from 1.
fn rule_numbers(words: &[&str]) -> Result<Vec<usize>, String> {
    words
        .iter()
        .map(|word| {
            word.parse::<usize>().ok().filter(|n| *n > 0).ok_or_else(|| {
                format!("`{word}` is not the number of a rule; `meltemi projects rules` numbers them")
            })
        })
        .collect()
}

/// Renders the CLI reference markdown from the grammar ([`USAGE`]) and the
/// exit-code taxonomy ([`crate::exit::EXIT_CODES`]) — a single source, so the
/// committed reference cannot silently drift from the code (documentacion-
/// inicial). The docs freshness test regenerates this and compares.
#[must_use]
pub fn reference() -> String {
    let mut out = String::new();
    out.push_str("<!-- SPDX-License-Identifier: Apache-2.0 -->\n");
    out.push_str("<!-- GENERATED from the CLI grammar by `meltemi::cli::reference()`. Do not edit by hand; regenerate. -->\n\n");
    out.push_str("# CLI reference\n\n");
    out.push_str("The scriptable surface of `meltemi`. This document is generated from the\n");
    out.push_str("subcommand grammar and the exit-code taxonomy in the source.\n\n");
    out.push_str("## Grammar\n\n```\n");
    out.push_str(USAGE);
    out.push_str("\n```\n\n");
    out.push_str("## Exit codes\n\n");
    for (code, description) in crate::exit::EXIT_CODES {
        out.push_str(&format!("- `{code}` — {description}\n"));
    }
    out
}

/// How the mode that stops asking was written on the command line
/// (modo-sin-preguntas D3, D4). Naming the mode is not yet the yes it takes:
/// that is a person's answer to its warning, or `--yes` where no terminal can
/// ask — and which of the two it will be is decided where the command runs,
/// because this grammar reads no terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FullAsk {
    /// `--until`: the turn, when it was not written.
    pub until: AutonomyUntil,
    /// `--yes`: somebody wrote the answer into the command.
    pub yes: bool,
}

/// What `continue` does with the hand-off report (conversacion-que-continua D9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportChoice {
    /// The daemon decides: its own report, where it continues with one.
    Daemon,
    /// `--report`: print it and send nothing.
    Print,
    /// `--report-file <path>`: send this file's text as the report.
    File(String),
    /// `--no-report`: continue with no report.
    Without,
}

/// An RPC-backed or local subcommand to run in scriptable mode.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// Query daemon status.
    Status,
    /// Inspect Forge profiles, bound sessions and their archived drawings.
    Forge {
        method: &'static str,
        params: serde_json::Value,
    },
    /// Scaffold a change proposal and delegate it to an agent.
    Propose {
        idea: String,
        project_root: Option<String>,
        /// The fleet agent to draft it (`--agent`); `None` is the project's
        /// configured agent, exactly as before the flag existed.
        agent: Option<String>,
    },
    /// Start a free session on a project (`session/start`): an instruction and
    /// a root, with no change, no spec and no gate.
    Session {
        forge_profile: Option<String>,
        forge_installation: Option<String>,
        instruction: String,
        project_root: Option<String>,
        agent: Option<String>,
        /// How much the session decides on its own (`--mode`); `None` composes
        /// nothing, which is the behaviour that existed before the flag.
        mode: Option<AutonomyMode>,
        /// How `full` was asked for; present exactly when `mode` is `full`.
        full: Option<FullAsk>,
        /// The provider's model name (`--model`), carried and never read.
        model: Option<String>,
        /// The provider's effort level (`--effort`), on the same terms.
        effort: Option<String>,
    },
    /// List the fleet catalog (`fleet/list`).
    Fleet,
    /// Add a configuration to a catalog agent (`subscription/link`).
    Link {
        agent: String,
        /// The free name, as it was written: several words are one name.
        name: String,
        /// `--id`: the identifier to use instead of the one the daemon derives.
        id: Option<String>,
        /// `--dry-run`: say the identifier it would get and create nothing.
        dry_run: bool,
    },
    /// Give a configuration another name (`subscription/rename`).
    Rename { id: String, name: String },
    /// Unlink a subscription (`subscription/unlink`).
    Unlink { name: String },
    /// Regenerate the projected context (`context/project`).
    Project { project_root: Option<String> },
    /// List sessions, active and historical (`session/list`).
    Sessions {
        project_root: Option<String>,
        /// With `--follow`, write each affirmation of state as it arrives
        /// instead of answering the list once (estado-en-vivo design D8).
        follow: bool,
    },
    /// Deliberate with the agent without writing (`sdd/explore`).
    Explore {
        topic: String,
        agent: Option<String>,
    },
    /// Refine design and sequence a change's tasks (`sdd/plan`).
    Plan { change: String },
    /// Create/edit the project constitution (`sdd/constitution`).
    Constitution { topic: String },
    /// Review a change's spec deltas as a checklist (`sdd/review`).
    Review { change: String },
    /// List the worktrees the daemon manages (`worktree/list`).
    Worktrees { project_root: Option<String> },
    /// List the registered projects (`project/list`).
    Projects,
    /// Add a directory to the project registry (`project/register`).
    ProjectRegister { path: String },
    /// Drop a project from the registry's listing (`project/forget`).
    ProjectForget { path: String },
    /// The rules a project's file brings and where each stands on this machine
    /// (`permission/project-rules`).
    ProjectRules { project_root: Option<String> },
    /// Accept the numbered rules that wait, or all of them, with the
    /// fingerprint of the listing (`permission/accept-rules`).
    ProjectAccept {
        project_root: String,
        fingerprint: String,
        numbers: Vec<usize>,
    },
    /// Take back the acceptance of the numbered rules
    /// (`permission/accept-rules`).
    ProjectWithdraw {
        project_root: String,
        numbers: Vec<usize>,
    },
    /// Local usage accounting over the session records (`analytics/usage`).
    /// `scope` is `all` or a project root; `granularity` is day|week|month|total.
    Usage {
        project_root: Option<String>,
        granularity: Option<String>,
        since: Option<String>,
        until: Option<String>,
    },
    /// Assign a task to one or more agents in isolated worktrees from a common
    /// base (`worktree/assign`); more than one agent races them.
    Assign {
        change: String,
        task: String,
        agents: Vec<String>,
        project_root: Option<String>,
    },
    /// Show each competitor's diff against the common base (`worktree/diff`).
    Race {
        change: String,
        task: String,
        project_root: Option<String>,
    },
    /// Run one competitor's turn over its worktree (`worktree/dispatch`).
    Dispatch {
        change: String,
        task: String,
        agent: String,
        project_root: Option<String>,
    },
    ApplyEdit {
        file: String,
        /// Managed-worktree addressing: (change, task, agent).
        target: Option<(String, String, String)>,
        confirm: bool,
    },
    /// List pre-task checkpoints (`checkpoint/list`).
    Checkpoints { change: Option<String> },
    /// Revert a task's worktree to its checkpoint (`checkpoint/revert`);
    /// `confirm` false previews the honest scope without mutating.
    Revert {
        change: String,
        task: String,
        agent: String,
        confirm: bool,
    },
    /// The atomic per-task commit (`commit/task`); `confirm` false previews the
    /// message and diff without committing.
    Commit {
        change: String,
        task: String,
        agent: String,
        title: String,
        confirm: bool,
    },
    /// The per-requirement verification checklist of a change (`sdd/verify`).
    Verify { change: String },
    /// Fold a verified change's deltas into the living truth (`sdd/archive`);
    /// `confirm` allows folding over a dirty specs tree.
    Archive { change: String, confirm: bool },
    /// Deploy an agent over a change's `tasks.md` (`sdd/implement`); `plan_only`
    /// previews the sequence without acting.
    Implement {
        change: String,
        agent: String,
        plan_only: bool,
    },
    /// List changes with aggregated state (`change/list`).
    Changes,
    /// What a session changed in its folder since its restore point
    /// (`session/changes`), or the diff of what it changed (`session/diff`).
    SessionChanges {
        session: String,
        diff: Option<DiffOf>,
    },
    /// Show a change: artifacts and per-capability deltas (`change/show`).
    Show { change: String },
    /// The change's workshop: its own branch and managed worktree
    /// (`change/workspace`); "give me", not "create".
    Workspace {
        change: String,
        branch: Option<String>,
        unique: bool,
    },
    /// Land the workshop branch on the default branch (`change/land`);
    /// `confirm` false previews commits and files without merging.
    Land {
        change: String,
        branch: Option<String>,
        confirm: bool,
    },
    /// List living-truth capabilities (`spec/list`), or show one (`spec/show`).
    Specs { capability: Option<String> },
    /// Validate a change or the living truth without archiving (`sdd/validate`).
    Validate { change: Option<String> },
    /// Steer an existing session (`session/direct`): queue an instruction as an
    /// active session's next turn, or resume a resumable one.
    Direct {
        session: String,
        instruction: String,
        project_root: Option<String>,
    },
    /// Change how much a live session decides on its own
    /// (`session/set-autonomy`).
    Autonomy {
        session: String,
        /// `None` is the user's rules alone.
        mode: Option<AutonomyMode>,
        /// How `full` was asked for; present exactly when `mode` is `full`.
        full: Option<FullAsk>,
    },
    /// The rules that reach a live session (`permission/rules`).
    Rules { session: String },
    /// Take back a rule of a live session, by its number in `rules`
    /// (`permission/forget`).
    Forget { session: String, rule: usize },
    /// Set one of the options the agent announced on a LIVE session
    /// (`session/set-config-option`).
    SetOption {
        session: String,
        option: String,
        value: String,
    },
    /// Follow a live session's records as they happen (`session/watch`),
    /// until it ends; with `--thread`, its conversation's, and of every
    /// stretch that opens after (`conversation/watch`). Writes to the
    /// process's own stdout as it goes.
    Watch { session: String, thread: bool },
    /// A session's append-only record, as it is (`session/log`, paged); with
    /// `--thread`, every stretch of its conversation (`conversation/log`).
    Log { session: String, thread: bool },
    /// One entry per conversation (`conversation/list`), with its pause
    /// (conversacion-que-continua D2).
    Conversations { project_root: Option<String> },
    /// Say what an instruction would do to a paused conversation, or continue
    /// it with one (`conversation/list` and `session/direct`).
    Continue {
        /// The conversation, by its id or any stretch's; `None` with `--last`.
        conversation: Option<String>,
        instruction: Option<String>,
        /// The autonomy of the next stretch (`--mode`); `None` keeps it.
        mode: Option<AutonomyMode>,
        report: ReportChoice,
    },
    /// Cancel a live session (`session/cancel`), as the interactive `x` does.
    Cancel { session: String },
    /// The permission requests waiting for a decision (`permission/pending`).
    Permissions,
    /// Decide one waiting request with an approval its agent offered
    /// (`permission/decide`); `option` names one explicitly.
    Approve {
        request: String,
        option: Option<String>,
        /// The rule to make with it: the one the daemon offers of this scope.
        remember: Option<PermissionRuleScope>,
    },
    /// Decide one waiting request with its agent's rejection, or cancel it when
    /// the agent offered none (`permission/decide`).
    Deny {
        request: String,
        option: Option<String>,
    },
    /// Read the harness that effectively applies (`harness/effective`), with
    /// the layer each piece comes from and what does not apply.
    Harness { agent: Option<String> },
    /// List the machines this user configured (maquinas-remotas design D6).
    ///
    /// Local: touches no daemon. Reading only — a one-shot CLI has nobody to
    /// switch, and the verb says where switching lives.
    Machines,
    /// Read who the user is on their own mesh, and which machines it knows
    /// (identidad-propia design D6).
    Identity,
    /// Print the gesture that links this machine to the user's mesh and, only
    /// with `--exec`, run the user's own client with stdio inherited.
    IdentityLink {
        hostname: Option<String>,
        exec: bool,
    },
    /// Compose (or, with `--exec`, run) the `ssh` reverse-forward that exposes
    /// this daemon's endpoint to a remote host. Local: touches no daemon.
    Tunnel { target: Option<String>, exec: bool },
    /// Pump the local daemon endpoint over stdio (acceso-remoto-en-dos-vias).
    Bridge,
    /// Request an orderly daemon shutdown.
    Stop,
    /// Diagnose this installation (meltemi-doctor). Local first: it asks the
    /// daemon without ever starting one.
    Doctor,
    /// What is installed and whether a newer release exists; with `check`
    /// false, apply it (actualizar-desde-el-cliente design D8). `yes` skips the
    /// question, never the one about ending live sessions.
    Update { check: bool, yes: bool },
    /// A reserved subcommand recognized by the grammar but not yet implemented.
    Reserved(String),
}

/// Which diff `changes <session> --diff` prints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffOf {
    /// Of every file the session changed.
    All,
    /// Of this file, by its path in the session's folder.
    One(String),
}

/// The resolved action for an invocation.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    /// Print help and exit successfully.
    Help,
    /// Print the client version and exit successfully.
    Version,
    /// Enter the interactive interface (deferred in this change).
    Interactive,
    /// Run a scriptable subcommand.
    Run(Command),
    /// A usage error with a human message.
    Usage(String),
}

/// A fully resolved invocation plan.
#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    pub action: Action,
    /// The single output-format choice (salida-que-se-lee D1).
    pub format: Format,
    /// The explicit `--no-color`; the other three signals are read from the
    /// environment where the decision is taken, not here (this stays pure).
    pub no_color: bool,
}

impl Plan {
    /// Whether the caller asked for a machine-readable format.
    #[must_use]
    pub fn is_machine(&self) -> bool {
        self.format.is_machine()
    }
}

/// The single format choice from the two machine flags. `Err` is the
/// contradiction: two machine formats at once mean nothing (design D1).
fn resolve_format(json: bool, yaml: bool) -> Result<Format, &'static str> {
    match (json, yaml) {
        (true, true) => Err("`--json` and `--yaml` ask for two machine formats at once; pick one"),
        (true, false) => Ok(Format::Json),
        (false, true) => Ok(Format::Yaml),
        (false, false) => Ok(Format::Human),
    }
}

/// Resolves an invocation from its arguments (without the program name) and
/// whether stdout is connected to a TTY. Pure: no I/O, no environment reads.
#[must_use]
pub fn plan(args: &[String], stdout_is_tty: bool) -> Plan {
    let mut json = false;
    let mut yaml = false;
    let mut no_color = false;
    let mut want_help = false;
    let mut want_version = false;
    let mut exec = false;
    // `--check` is `update`'s alone; elsewhere it is refused rather than read
    // as a word (a project root, an instruction).
    let mut check = false;
    // `--yes` is the answer to a question written into the command: `update`'s
    // and the one the mode `full` asks. It is never a word of its own.
    let mut yes = false;
    let mut positionals: Vec<&str> = Vec::new();
    let mut end_of_flags = false;

    for arg in args {
        if end_of_flags {
            positionals.push(arg.as_str());
            continue;
        }
        // A flag the grammar does not list is refused here, whatever a match
        // arm below might have made of it.
        if arg.starts_with('-') && arg != "-" && !FLAGS.contains(&arg.as_str()) {
            return Plan {
                action: Action::Usage(format!("unknown flag `{arg}`; run `meltemi help`")),
                format: resolve_format(json, yaml).unwrap_or(Format::Human),
                no_color,
            };
        }
        match arg.as_str() {
            "--" => end_of_flags = true,
            "--json" => json = true,
            "--yaml" => yaml = true,
            "--no-color" => no_color = true,
            "--help" | "-h" => want_help = true,
            "--version" | "-V" => want_version = true,
            // Subcommand-local, but recognized here so the global flag parser
            // does not reject it wherever it appears (only `tunnel` reads it).
            "--exec" => exec = true,
            // Subcommand-local flags that flow through as positionals for their
            // own parser to read. Declared here because the global parser is
            // strict about unknown flags — and a rejected flag would have made
            // the advertised `usage --all` unusable.
            "--all"
            | "--project"
            | "--since"
            | "--until"
            | "--agent"
            | "--mode"
            | "--model"
            | "--effort"
            | "--forge-profile"
            | "--forge-installation"
            | "--branch"
            | "--unique"
            | "--option"
            | "--remember"
            | "--follow"
            | "--hostname"
            | "--id"
            | "--dry-run"
            | "--diff"
            | "--thread"
            | "--last"
            | "--report"
            | "--report-file"
            | "--no-report" => {
                positionals.push(arg.as_str());
            }
            "--check" => {
                check = true;
                positionals.push(arg.as_str());
            }
            "--yes" => yes = true,
            flag if flag.starts_with('-') && flag != "-" => {
                // The format so far still decides how this error is rendered:
                // `--json --bogus` must answer with a JSON error object.
                return Plan {
                    action: Action::Usage(format!("unknown flag `{flag}`; run `meltemi help`")),
                    format: resolve_format(json, yaml).unwrap_or(Format::Human),
                    no_color,
                };
            }
            positional => positionals.push(positional),
        }
    }

    // One format, decided once. `--json --yaml` is a state that means nothing,
    // so it is refused here rather than resolved differently at each call site
    // (design D1).
    let format = match resolve_format(json, yaml) {
        Ok(format) => format,
        Err(message) => {
            return Plan {
                action: Action::Usage(message.into()),
                format: Format::Human,
                no_color,
            };
        }
    };

    // Help and version flags win over any subcommand, as is conventional.
    if want_help {
        return Plan {
            action: Action::Help,
            format,
            no_color,
        };
    }
    if want_version {
        return Plan {
            action: Action::Version,
            format,
            no_color,
        };
    }

    if check && positionals.first() != Some(&"update") {
        return Plan {
            action: Action::Usage(
                "`--check` belongs to `meltemi update` alone, and nothing here grants a \
                 permission; run `meltemi help`"
                    .into(),
            ),
            format,
            no_color,
        };
    }
    // Refused before anything else reads the line: a `--yes` nobody asked a
    // question for must not travel as though it had answered one.
    if yes
        && !matches!(
            positionals.first(),
            Some(&"update" | &"autonomy" | &"session")
        )
    {
        return Plan {
            action: Action::Usage(YES_ANSWERS.into()),
            format,
            no_color,
        };
    }

    // `--agent` is read once, here, wherever it landed on the line.
    let agent = match take_agent(&mut positionals) {
        Ok(agent) => agent,
        Err(message) => {
            return Plan {
                action: Action::Usage(message),
                format,
                no_color,
            };
        }
    };

    // `--mode` is read the same way and in the same place as `--agent`.
    let mode = match take_mode(&mut positionals) {
        Ok(mode) => mode,
        Err(message) => {
            return Plan {
                action: Action::Usage(message),
                format,
                no_color,
            };
        }
    };

    // `--model` and `--effort` are read like the others, and their values are
    // the provider's own words: the core carries them and never reads them.
    let (model, effort) = match (
        take_string_flag(&mut positionals, "--model"),
        take_string_flag(&mut positionals, "--effort"),
    ) {
        (Ok(model), Ok(effort)) => (model, effort),
        (Err(message), _) | (_, Err(message)) => {
            return Plan {
                action: Action::Usage(message),
                format,
                no_color,
            };
        }
    };

    let (forge_profile, forge_installation) = match (
        take_string_flag(&mut positionals, "--forge-profile"),
        take_string_flag(&mut positionals, "--forge-installation"),
    ) {
        (Ok(profile), Ok(installation)) => (profile, installation),
        (Err(message), _) | (_, Err(message)) => {
            return Plan {
                action: Action::Usage(message),
                format,
                no_color,
            };
        }
    };
    // `--option` names one of the options an agent offered for a request; it
    // is read like the others, and only `approve` and `deny` take it.
    let option = match take_option(&mut positionals) {
        Ok(option) => option,
        Err(message) => {
            return Plan {
                action: Action::Usage(message),
                format,
                no_color,
            };
        }
    };

    // `--remember` makes the rule that comes with an approval.
    let remember = match take_remember(&mut positionals) {
        Ok(remember) => remember,
        Err(message) => {
            return Plan {
                action: Action::Usage(message),
                format,
                no_color,
            };
        }
    };

    let action = match positionals.split_first() {
        None => {
            // A bare invocation goes interactive only with a TTY and without
            // `--json` (which signals machine use). Otherwise it is a usage
            // error — never a hang waiting on input.
            if stdout_is_tty && !format.is_machine() {
                Action::Interactive
            } else {
                Action::Usage("no subcommand given; run `meltemi help`".into())
            }
        }
        Some((subcommand, rest)) => plan_subcommand(
            subcommand,
            rest,
            Local {
                forge_profile,
                forge_installation,
                exec,
                agent,
                mode,
                yes,
                model,
                effort,
                option,
                remember,
            },
        ),
    };

    Plan {
        action,
        format,
        no_color,
    }
}

/// Lifts `--agent <value>` out of the collected positionals, wherever on the
/// line it was written.
///
/// The flag is declared in the global loop like `--all` and friends, because a
/// strict parser that rejected it would make the grammar the help advertises
/// unusable. Reading it here rather than inside each subcommand is what makes
/// `--agent` position-independent — a flag that only works to the right of the
/// instruction is a half-promise — and it keeps one parse instead of three
/// copies of the same scan. What the subcommand gets is the value, verbatim:
/// nothing lowercases an agent name on the way to the daemon.
fn take_agent(positionals: &mut Vec<&str>) -> Result<Option<String>, String> {
    let Some(index) = positionals.iter().position(|token| *token == "--agent") else {
        return Ok(None);
    };
    match positionals.get(index + 1) {
        // A flag where the value belongs means the value is missing: refuse,
        // never consume the next flag as if it were an agent name.
        Some(value) if !value.starts_with('-') => {
            let value = (*value).to_string();
            positionals.drain(index..=index + 1);
            Ok(Some(value))
        }
        _ => Err("`--agent` requires an agent id or launch profile name".into()),
    }
}

/// Reads a flag whose value is a string the core does not interpret.
///
/// An EMPTY value is refused rather than carried. A blank string would travel
/// to the agent as though the user had chosen something, and the agent would
/// reject it — reporting a provider error for a mistake made here
/// (modelo-y-esfuerzo-por-sesion design D1).
fn take_string_flag(positionals: &mut Vec<&str>, flag: &str) -> Result<Option<String>, String> {
    let Some(index) = positionals.iter().position(|token| *token == flag) else {
        return Ok(None);
    };
    match positionals.get(index + 1) {
        Some(value) if !value.starts_with('-') && !value.trim().is_empty() => {
            let value = (*value).to_string();
            positionals.drain(index..=index + 1);
            Ok(Some(value))
        }
        Some(value) if !value.starts_with('-') => Err(format!(
            "`{flag}` was given an empty value; name one or omit the flag"
        )),
        _ => Err(format!(
            "`{flag}` requires a value: the provider's own name, which Meltemi carries and does not interpret"
        )),
    }
}

/// Reads `--option`: the id of one of the options an agent offered.
///
/// An empty value is refused like an empty `--model`: a blank id would travel
/// as though someone had chosen it. Whether the id is one the agent offered is
/// checked where the request is read, not here (verbos-del-agent-boss D2).
fn take_option(positionals: &mut Vec<&str>) -> Result<Option<String>, String> {
    let Some(index) = positionals.iter().position(|token| *token == "--option") else {
        return Ok(None);
    };
    match positionals.get(index + 1) {
        Some(value) if !value.starts_with('-') && !value.trim().is_empty() => {
            let value = (*value).to_string();
            positionals.drain(index..=index + 1);
            Ok(Some(value))
        }
        _ => Err(
            "`--option` requires the id of one of the options the agent offered for that \
             request (`meltemi permissions` lists them)"
                .into(),
        ),
    }
}

/// Reads `--remember`, with the two places a rule can be kept in from here. The
/// user's own file is written by hand: a rule for every project is not something
/// one request says.
fn take_remember(positionals: &mut Vec<&str>) -> Result<Option<PermissionRuleScope>, String> {
    let Some(index) = positionals.iter().position(|token| *token == "--remember") else {
        return Ok(None);
    };
    let scope = match positionals.get(index + 1) {
        Some(&"session") => PermissionRuleScope::Session,
        Some(&"project") => PermissionRuleScope::Project,
        _ => return Err("`--remember` requires `session` or `project`".into()),
    };
    positionals.drain(index..=index + 1);
    Ok(Some(scope))
}

/// What a `--yes` that answers nothing is told. It names the two questions the
/// flag answers, so the refusal says where it would have meant something.
const YES_ANSWERS: &str = "`--yes` answers a question written into the command: `meltemi update`'s, \
     or the warning of the mode `full` (`autonomy <session> full`, `session --mode full`). It \
     grants no permission on its own, and nothing here asks; run `meltemi help`";

/// Reads `--until turn|session` out of a verb's words: until when `full`
/// lasts. Only the verbs that can ask for that mode call this, so the
/// `--until <timestamp>` of `usage` is never taken for it.
fn take_reach(words: &mut Vec<&str>) -> Result<Option<AutonomyUntil>, String> {
    let Some(index) = words.iter().position(|word| *word == "--until") else {
        return Ok(None);
    };
    match words
        .get(index + 1)
        .and_then(|value| AutonomyUntil::parse(value))
    {
        Some(until) => {
            words.drain(index..=index + 1);
            Ok(Some(until))
        }
        None => Err("`--until` requires `turn` or `session`: until when `full` lasts".into()),
    }
}

/// How `full` was asked for, from the mode, the reach and the `--yes` of one
/// command line — or the usage error of a reach or a yes written beside a mode
/// that takes neither. No other mode ends on its own, and the daemon would
/// refuse the reach too; a flag that would be ignored is a promise not kept.
fn full_ask(
    mode: Option<AutonomyMode>,
    until: Option<AutonomyUntil>,
    yes: bool,
) -> Result<Option<FullAsk>, String> {
    if mode.is_some_and(AutonomyMode::needs_declaration) {
        return Ok(Some(FullAsk {
            until: until.unwrap_or(AutonomyUntil::Turn),
            yes,
        }));
    }
    if until.is_some() {
        return Err(
            "`--until` goes with the mode `full` alone: no other mode ends on its own".into(),
        );
    }
    if yes {
        return Err(YES_ANSWERS.into());
    }
    Ok(None)
}

/// `continue <conversation> [instruction]`, or `--last` for the most recent
/// conversation of the project, with at most one of `--report`,
/// `--report-file <path>` and `--no-report` (conversacion-que-continua D9).
fn plan_continue(rest: &[&str], mode: Option<AutonomyMode>) -> Action {
    const USAGE_LINE: &str = "`continue` requires: meltemi continue <conversation>|--last \
         [\"<instruction>\"] [--mode <mode>] [--report | --report-file <path> | --no-report]";
    let mut words = rest.to_vec();
    let last = take_switch(&mut words, "--last");
    let print = take_switch(&mut words, "--report");
    let without = take_switch(&mut words, "--no-report");
    let file = match take_string_flag(&mut words, "--report-file") {
        Ok(file) => file,
        Err(message) => return Action::Usage(message),
    };
    let report = match (print, file, without) {
        (false, None, false) => ReportChoice::Daemon,
        (true, None, false) => ReportChoice::Print,
        (false, Some(path), false) => ReportChoice::File(path),
        (false, None, true) => ReportChoice::Without,
        _ => {
            return Action::Usage(
                "`--report`, `--report-file` and `--no-report` are one choice: name one".into(),
            );
        }
    };
    if words.iter().any(|word| word.starts_with("--")) {
        return Action::Usage(USAGE_LINE.into());
    }
    let (conversation, instruction) = match (last, words.as_slice()) {
        (true, []) => (None, None),
        (true, [instruction]) => (None, Some((*instruction).to_string())),
        (false, [conversation]) => (Some((*conversation).to_string()), None),
        (false, [conversation, instruction]) => (
            Some((*conversation).to_string()),
            Some((*instruction).to_string()),
        ),
        _ => return Action::Usage(USAGE_LINE.into()),
    };
    if report == ReportChoice::Print && instruction.is_some() {
        return Action::Usage(
            "`--report` prints the report and sends nothing: leave the instruction out".into(),
        );
    }
    Action::Run(Command::Continue {
        conversation,
        instruction,
        mode,
        report,
    })
}

/// Lifts a flag that takes no value out of the positionals; whether it was there.
fn take_switch(words: &mut Vec<&str>, flag: &str) -> bool {
    let before = words.len();
    words.retain(|word| *word != flag);
    words.len() != before
}

/// Reads `--mode`, refusing an unknown name **with the valid ones**.
///
/// A mode that does not exist is never degraded into one that does: the whole
/// point of the flag is to say how much the session decides on its own, and
/// guessing that would be the worst possible guess (modos-de-autonomia design
/// D6).
fn take_mode(positionals: &mut Vec<&str>) -> Result<Option<AutonomyMode>, String> {
    let Some(index) = positionals.iter().position(|token| *token == "--mode") else {
        return Ok(None);
    };
    let valid = AutonomyMode::ALL
        .iter()
        .map(|mode| mode.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    match positionals.get(index + 1) {
        Some(value) if !value.starts_with('-') => match AutonomyMode::parse(value) {
            Some(mode) => {
                positionals.drain(index..=index + 1);
                Ok(Some(mode))
            }
            None => Err(format!("`{value}` is not a mode; the modes are: {valid}")),
        },
        _ => Err(format!("`--mode` requires one of: {valid}")),
    }
}

/// The subcommand-local flags, read once wherever they were written.
struct Local {
    forge_profile: Option<String>,
    forge_installation: Option<String>,
    /// `--exec`: only `tunnel` consumes it.
    exec: bool,
    /// `--agent`: only the session-starting verbs consume it.
    agent: Option<String>,
    /// `--mode`: only `session`.
    mode: Option<AutonomyMode>,
    /// `--yes`: `update`, and the verbs that can ask for the mode `full`.
    yes: bool,
    /// `--model`: only `session`.
    model: Option<String>,
    /// `--effort`: only `session`.
    effort: Option<String>,
    /// `--option`: only `approve` and `deny`.
    option: Option<String>,
    /// `--remember`: only `approve`.
    remember: Option<PermissionRuleScope>,
}

/// Maps a subcommand and its remaining positionals to an action, refusing each
/// subcommand-local flag where it means nothing.
fn plan_subcommand(subcommand: &str, rest: &[&str], local: Local) -> Action {
    let Local {
        forge_profile,
        forge_installation,
        exec,
        agent,
        mode,
        yes,
        model,
        effort,
        option,
        remember,
    } = local;
    if remember.is_some() && subcommand != "approve" {
        return Action::Usage(format!(
            "`--remember` applies to `approve`, not `{subcommand}`"
        ));
    }
    // A verb that decides no request has nothing to do with an option of one,
    // and swallowing the flag would be a lie about what was decided.
    if option.is_some() && !matches!(subcommand, "approve" | "deny") {
        return Action::Usage(format!(
            "`--option` applies to `approve` and `deny`, not `{subcommand}`"
        ));
    }
    // Same reasoning as the flags above: a verb that starts no session has
    // nothing to do with a model, and swallowing it would be a lie about what
    // ran.
    for (value, flag) in [
        (&model, "--model"),
        (&effort, "--effort"),
        (&forge_profile, "--forge-profile"),
        (&forge_installation, "--forge-installation"),
    ] {
        if value.is_some() && !matches!(subcommand, "session") {
            return Action::Usage(format!("`{flag}` applies to `session`, not `{subcommand}`"));
        }
    }
    if forge_profile.is_some() && forge_installation.is_some() {
        return Action::Usage("Choose `--forge-profile` or `--forge-installation`.".into());
    }
    // Same reasoning as `--agent`: a subcommand that starts no session has
    // nothing to do with a mode, and swallowing it would be a lie about how the
    // work ran.
    if mode.is_some() && !matches!(subcommand, "session" | "continue") {
        return Action::Usage(format!(
            "`--mode` applies to `session` and `continue`, not `{subcommand}`"
        ));
    }
    // `--agent` names who runs a session. A subcommand that starts none has
    // nothing to do with it, and quietly swallowing the flag would be a lie
    // about which agent ran — so it is refused where it means nothing.
    if agent.is_some() && !matches!(subcommand, "session" | "propose" | "explore") {
        return Action::Usage(format!(
            "`--agent` applies to `session`, `propose` and `explore`, not `{subcommand}`"
        ));
    }
    // `--id` and `--dry-run` belong to `link` alone: anywhere else they would
    // be swallowed as words of a name, a path or an instruction.
    for flag in ["--id", "--dry-run"] {
        if subcommand != "link" && rest.contains(&flag) {
            return Action::Usage(format!("`{flag}` applies to `link`, not `{subcommand}`"));
        }
    }
    match subcommand {
        "help" => Action::Help,
        "version" => Action::Version,
        "status" if rest.is_empty() => Action::Run(Command::Status),
        "status" => Action::Usage("`status` takes no arguments".into()),
        "forge" => {
            use meltemi_proto::methods;
            use serde_json::json;
            let (method, params) = match rest {
                ["profiles"] => (methods::FORGE_PROFILES,json!({})),
                ["profiles", root] => (methods::FORGE_PROFILES,json!({"projectRoot":root})),
                ["session", id] => (methods::FORGE_SESSION,json!({"sessionId":id})),
                ["drawing", id, phase @ ("input" | "output")] => (methods::FORGE_DRAWING,json!({"sessionId":id,"phase":phase})),
                ["capture",id,phase @ ("input" | "output"),path,diagram,tail @ ..] if tail.len() <= 1 => {
                    let mut p = json!({"sessionId":id,"phase":phase,"path":path,"diagram":diagram});
                    if let Some(rev) = tail.first() {
                        let Ok(revision) = rev.parse::<u64>() else { return Action::Usage("expected an integer preview revision".into()); };
                        p["revision"] = json!(revision);
                    }
                    (methods::FORGE_CAPTURE,p)
                }
                _ => return Action::Usage("use meltemi forge profiles, session, capture or drawing".into())
            };
            Action::Run(Command::Forge { method, params })
        }
        "fleet" if rest.is_empty() => Action::Run(Command::Fleet),
        "fleet" => Action::Usage("`fleet` takes no arguments".into()),
        // The name travels verbatim: positionals are never case-folded, and
        // the words after the agent are one name, a space between each.
        "link" => {
            let usage = "`link` requires: meltemi link <agent> <name…> [--id <identifier>] \
                         [--dry-run]";
            let mut words: Vec<&str> = Vec::new();
            let mut id = None;
            let mut dry_run = false;
            let mut rest = rest.iter();
            while let Some(word) = rest.next() {
                match *word {
                    "--dry-run" => dry_run = true,
                    "--id" => match rest.next() {
                        Some(value) if !value.starts_with("--") => id = Some((*value).to_string()),
                        _ => {
                            return Action::Usage(
                                "`--id` needs an identifier: meltemi link <agent> <name…> --id \
                                 <identifier>"
                                    .into(),
                            );
                        }
                    },
                    word => words.push(word),
                }
            }
            match words.split_first() {
                Some((agent, name)) if !name.is_empty() => Action::Run(Command::Link {
                    agent: (*agent).to_string(),
                    name: name.join(" "),
                    id,
                    dry_run,
                }),
                _ => Action::Usage(usage.into()),
            }
        }
        "rename" => match rest {
            [id, name @ ..] if !name.is_empty() => Action::Run(Command::Rename {
                id: (*id).to_string(),
                name: name.join(" "),
            }),
            _ => Action::Usage("`rename` requires: meltemi rename <identifier> <name…>".into()),
        },
        "unlink" => match rest {
            [name] => Action::Run(Command::Unlink {
                name: (*name).to_string(),
            }),
            _ => Action::Usage("`unlink` requires: meltemi unlink <identifier>".into()),
        },
        "project" => match rest {
            [] => Action::Run(Command::Project { project_root: None }),
            [root] => Action::Run(Command::Project {
                project_root: Some((*root).to_string()),
            }),
            _ => Action::Usage("`project` takes at most a project root".into()),
        },
        "sessions" => match rest {
            [] => Action::Run(Command::Sessions {
                project_root: None,
                follow: false,
            }),
            ["--follow"] => Action::Run(Command::Sessions {
                project_root: None,
                follow: true,
            }),
            // The flag on either side of the root, because both readings are
            // natural and refusing one would be a rule nobody could guess.
            [root, "--follow"] | ["--follow", root] => Action::Run(Command::Sessions {
                project_root: Some((*root).to_string()),
                follow: true,
            }),
            [root] => Action::Run(Command::Sessions {
                project_root: Some((*root).to_string()),
                follow: false,
            }),
            _ => Action::Usage(
                "`sessions` takes at most a project root, and `--follow`".into(),
            ),
        },
        "explore" => match rest {
            [] => Action::Usage("`explore` requires a topic: meltemi explore \"<topic>\"".into()),
            [topic] => Action::Run(Command::Explore {
                topic: (*topic).to_string(),
                agent,
            }),
            _ => Action::Usage("`explore` takes a single quoted topic".into()),
        },
        // `session`, not `start`: `stop` already means the daemon in this
        // grammar, and a `start` beside it would read as "start the daemon",
        // which is the opposite of what this does (design D9).
        "session" => {
            // The reach and the yes belong to `--mode full`, and are read
            // before the words that are left are taken for a root.
            let mut words = rest.to_vec();
            let full = match take_reach(&mut words).and_then(|until| full_ask(mode, until, yes)) {
                Ok(full) => full,
                Err(message) => return Action::Usage(message),
            };
            let (instruction, project_root) = match words[..] {
                [] => {
                    return Action::Usage(
                        "`session` requires an instruction: meltemi session \"<instruction>\" \
                         [project-root] [--agent <id|profile>]"
                            .into(),
                    );
                }
                [instruction] => (instruction, None),
                [instruction, root] => (instruction, Some(root.to_string())),
                _ => {
                    return Action::Usage(
                        "`session` takes a quoted instruction and at most a project root".into(),
                    );
                }
            };
            Action::Run(Command::Session {
                forge_profile,
                forge_installation,
                instruction: instruction.to_string(),
                project_root,
                agent,
                mode,
                full,
                model,
                effort,
            })
        }
        "plan" => match rest {
            [change] => Action::Run(Command::Plan {
                change: (*change).to_string(),
            }),
            _ => Action::Usage("`plan` requires a change name: meltemi plan <change>".into()),
        },
        "constitution" => Action::Run(Command::Constitution {
            topic: rest.first().map(|s| (*s).to_string()).unwrap_or_default(),
        }),
        "review" => match rest {
            [change] => Action::Run(Command::Review {
                change: (*change).to_string(),
            }),
            _ => Action::Usage("`review` requires a change name: meltemi review <change>".into()),
        },
        "worktrees" => match rest {
            [] => Action::Run(Command::Worktrees { project_root: None }),
            [root] => Action::Run(Command::Worktrees {
                project_root: Some((*root).to_string()),
            }),
            _ => Action::Usage("`worktrees` takes at most a project root".into()),
        },
        "assign" => match rest {
            [change, task, agents] | [change, task, agents, _] => {
                let list: Vec<String> = agents
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                if list.is_empty() {
                    Action::Usage("`assign` needs at least one agent".into())
                } else {
                    Action::Run(Command::Assign {
                        change: (*change).to_string(),
                        task: (*task).to_string(),
                        agents: list,
                        project_root: rest.get(3).map(|s| (*s).to_string()),
                    })
                }
            }
            _ => Action::Usage(
                "`assign` requires: meltemi assign <change> <task> <agent[,agent...]> [project-root]"
                    .into(),
            ),
        },
        "race" => match rest {
            [change, task] | [change, task, _] => Action::Run(Command::Race {
                change: (*change).to_string(),
                task: (*task).to_string(),
                project_root: rest.get(2).map(|s| (*s).to_string()),
            }),
            _ => Action::Usage(
                "`race` requires: meltemi race <change> <task> [project-root]".into(),
            ),
        },
        "dispatch" => match rest {
            [change, task, agent] | [change, task, agent, _] => Action::Run(Command::Dispatch {
                change: (*change).to_string(),
                task: (*task).to_string(),
                agent: (*agent).to_string(),
                project_root: rest.get(3).map(|s| (*s).to_string()),
            }),
            _ => Action::Usage(
                "`dispatch` requires: meltemi dispatch <change> <task> <agent> [project-root]"
                    .into(),
            ),
        },
        "apply-edit" => match rest {
            [file] => Action::Run(Command::ApplyEdit {
                file: (*file).to_string(),
                target: None,
                confirm: false,
            }),
            [file, kw] if *kw == "confirm" => Action::Run(Command::ApplyEdit {
                file: (*file).to_string(),
                target: None,
                confirm: true,
            }),
            [file, change, task, agent] => Action::Run(Command::ApplyEdit {
                file: (*file).to_string(),
                target: Some((
                    (*change).to_string(),
                    (*task).to_string(),
                    (*agent).to_string(),
                )),
                confirm: false,
            }),
            [file, change, task, agent, kw] if *kw == "confirm" => {
                Action::Run(Command::ApplyEdit {
                    file: (*file).to_string(),
                    target: Some((
                        (*change).to_string(),
                        (*task).to_string(),
                        (*agent).to_string(),
                    )),
                    confirm: true,
                })
            }
            _ => Action::Usage(
                "`apply-edit` requires: meltemi apply-edit <file> [<change> <task> <agent>]                  [confirm] (content is read from stdin)"
                    .into(),
            ),
        },
        "checkpoints" => match rest {
            [] => Action::Run(Command::Checkpoints { change: None }),
            [change] => Action::Run(Command::Checkpoints {
                change: Some((*change).to_string()),
            }),
            _ => Action::Usage("`checkpoints` takes at most a change name".into()),
        },
        "revert" => match rest {
            [change, task, agent] | [change, task, agent, _] => {
                let confirm = rest.get(3).is_some_and(|w| *w == "confirm");
                if rest.len() == 4 && !confirm {
                    Action::Usage(
                        "`revert` accepts only `confirm` as its 4th argument".into(),
                    )
                } else {
                    Action::Run(Command::Revert {
                        change: (*change).to_string(),
                        task: (*task).to_string(),
                        agent: (*agent).to_string(),
                        confirm,
                    })
                }
            }
            _ => Action::Usage(
                "`revert` requires: meltemi revert <change> <task> <agent> [confirm]".into(),
            ),
        },
        "commit" => match rest {
            [change, task, agent, title] | [change, task, agent, title, _] => {
                let confirm = rest.get(4).is_some_and(|w| *w == "confirm");
                if rest.len() == 5 && !confirm {
                    Action::Usage("`commit` accepts only `confirm` as its 5th argument".into())
                } else {
                    Action::Run(Command::Commit {
                        change: (*change).to_string(),
                        task: (*task).to_string(),
                        agent: (*agent).to_string(),
                        title: (*title).to_string(),
                        confirm,
                    })
                }
            }
            _ => Action::Usage(
                "`commit` requires: meltemi commit <change> <task> <agent> \"<title>\" [confirm]"
                    .into(),
            ),
        },
        "verify" => match rest {
            [change] => Action::Run(Command::Verify {
                change: (*change).to_string(),
            }),
            _ => Action::Usage("`verify` requires a change name: meltemi verify <change>".into()),
        },
        "archive" => match rest {
            [change] | [change, _] => {
                let confirm = rest.get(1).is_some_and(|w| *w == "confirm");
                if rest.len() == 2 && !confirm {
                    Action::Usage("`archive` accepts only `confirm` as its 2nd argument".into())
                } else {
                    Action::Run(Command::Archive {
                        change: (*change).to_string(),
                        confirm,
                    })
                }
            }
            _ => Action::Usage(
                "`archive` requires: meltemi archive <change> [confirm]".into(),
            ),
        },
        "implement" => match rest {
            [change, agent] | [change, agent, _] => {
                let plan_only = rest.get(2).is_some_and(|w| *w == "plan");
                if rest.len() == 3 && !plan_only {
                    Action::Usage("`implement` accepts only `plan` as its 3rd argument".into())
                } else {
                    Action::Run(Command::Implement {
                        change: (*change).to_string(),
                        agent: (*agent).to_string(),
                        plan_only,
                    })
                }
            }
            _ => Action::Usage(
                "`implement` requires: meltemi implement <change> <agent> [plan]".into(),
            ),
        },
        // The registry verbs hang off the plural listing verb, which took no
        // positionals: `meltemi project register <path>` would have parsed
        // `register` AS the project root, because `project` already takes one
        // (design D9). The discriminator comes first, like `usage <granularity>`.
        "projects" => match rest {
            [] => Action::Run(Command::Projects),
            ["register", path] => Action::Run(Command::ProjectRegister {
                path: (*path).to_string(),
            }),
            ["forget", path] => Action::Run(Command::ProjectForget {
                path: (*path).to_string(),
            }),
            // The rules a repository brings (reglas-de-un-repositorio-ajeno).
            ["rules"] => Action::Run(Command::ProjectRules { project_root: None }),
            ["rules", root] => Action::Run(Command::ProjectRules {
                project_root: Some((*root).to_string()),
            }),
            ["accept", root, fingerprint, numbers @ ..] => match rule_numbers(numbers) {
                Ok(numbers) => Action::Run(Command::ProjectAccept {
                    project_root: (*root).to_string(),
                    fingerprint: (*fingerprint).to_string(),
                    numbers,
                }),
                Err(message) => Action::Usage(message),
            },
            ["accept", ..] => Action::Usage(
                "`projects accept` requires the fingerprint `projects rules` printed: \
                 meltemi projects accept <root> <fingerprint> [<n>...]"
                    .into(),
            ),
            ["withdraw", root, numbers @ ..] if !numbers.is_empty() => {
                match rule_numbers(numbers) {
                    Ok(numbers) => Action::Run(Command::ProjectWithdraw {
                        project_root: (*root).to_string(),
                        numbers,
                    }),
                    Err(message) => Action::Usage(message),
                }
            }
            ["withdraw", ..] => Action::Usage(
                "`projects withdraw` requires the numbers of the rules: \
                 meltemi projects withdraw <root> <n>..."
                    .into(),
            ),
            ["register"] => Action::Usage(
                "`projects register` requires a path: meltemi projects register <path>".into(),
            ),
            ["forget"] => Action::Usage(
                "`projects forget` requires a path: meltemi projects forget <path>".into(),
            ),
            _ => Action::Usage(
                "`projects` lists the registry; `projects register <path>` and \
                 `projects forget <path>` change it; `projects rules`, `accept` and \
                 `withdraw` are about the rules a project brings"
                    .into(),
            ),
        },
        "usage" => parse_usage(rest),
        // Without a session it lists the method's changes, as it always did;
        // with one, what that session changed in its folder
        // (paneles-a-un-gesto D3). The session comes first, so that what
        // follows `--diff` can only be a path.
        "changes" => match rest {
            [] => Action::Run(Command::Changes),
            [session] if !session.starts_with('-') => Action::Run(Command::SessionChanges {
                session: (*session).to_string(),
                diff: None,
            }),
            [session, "--diff"] if !session.starts_with('-') => {
                Action::Run(Command::SessionChanges {
                    session: (*session).to_string(),
                    diff: Some(DiffOf::All),
                })
            }
            // A flag of the grammar where the path belongs is a flag written
            // twice or out of place, not a file.
            [session, "--diff", path] if !session.starts_with('-') && !FLAGS.contains(path) => {
                Action::Run(Command::SessionChanges {
                    session: (*session).to_string(),
                    diff: Some(DiffOf::One((*path).to_string())),
                })
            }
            _ => Action::Usage(
                "`changes` lists the method's changes, or with a session what it changed in \
                 its folder: meltemi changes [<session> [--diff [path]]]"
                    .into(),
            ),
        },
        "show" => match rest {
            [change] => Action::Run(Command::Show {
                change: (*change).to_string(),
            }),
            _ => Action::Usage("`show` requires a change name: meltemi show <change>".into()),
        },
        "workspace" => parse_workspace(rest),
        "land" => parse_land(rest),
        "specs" => match rest {
            [] => Action::Run(Command::Specs { capability: None }),
            [capability] => Action::Run(Command::Specs {
                capability: Some((*capability).to_string()),
            }),
            _ => Action::Usage("`specs` takes at most a capability name".into()),
        },
        "validate" => match rest {
            [] => Action::Run(Command::Validate { change: None }),
            [change] => Action::Run(Command::Validate {
                change: Some((*change).to_string()),
            }),
            _ => Action::Usage("`validate` takes at most a change name".into()),
        },
        "direct" => match rest {
            [session, instruction] | [session, instruction, _] => Action::Run(Command::Direct {
                session: (*session).to_string(),
                instruction: (*instruction).to_string(),
                project_root: rest.get(2).map(|s| (*s).to_string()),
            }),
            _ => Action::Usage(
                "`direct` requires: meltemi direct <session> \"<instruction>\" [project-root]"
                    .into(),
            ),
        },
        "autonomy" => {
            let mut words = rest.to_vec();
            let until = match take_reach(&mut words) {
                Ok(until) => until,
                Err(message) => return Action::Usage(message),
            };
            let [session, name] = words[..] else {
                return Action::Usage(
                    "`autonomy` requires: meltemi autonomy <session> \
                     manual|semi|autonomous|rules, or full [--until turn|session] [--yes]"
                        .into(),
                );
            };
            let mode = match name {
                "rules" => None,
                name => match AutonomyMode::parse(name) {
                    Some(mode) => Some(mode),
                    None => {
                        return Action::Usage(format!(
                            "`{name}` is not an autonomy; it is one of: manual, semi, \
                             autonomous, full, rules"
                        ));
                    }
                },
            };
            match full_ask(mode, until, yes) {
                Ok(full) => Action::Run(Command::Autonomy {
                    session: session.to_string(),
                    mode,
                    full,
                }),
                Err(message) => Action::Usage(message),
            }
        }
        "rules" => match rest {
            [session] => Action::Run(Command::Rules {
                session: (*session).to_string(),
            }),
            _ => Action::Usage("`rules` requires: meltemi rules <session>".into()),
        },
        "forget" => match rest {
            [session, number] => match number.parse() {
                Ok(rule) => Action::Run(Command::Forget {
                    session: (*session).to_string(),
                    rule,
                }),
                Err(_) => Action::Usage(format!(
                    "`{number}` is not the number of a rule; `meltemi rules {session}` numbers them"
                )),
            },
            _ => Action::Usage(
                "`forget` requires: meltemi forget <session> <number>  (`meltemi rules <session>` \
                 numbers them)"
                    .into(),
            ),
        },
        "set-option" => match rest {
            [session, option, value] => Action::Run(Command::SetOption {
                session: (*session).to_string(),
                option: (*option).to_string(),
                value: (*value).to_string(),
            }),
            _ => Action::Usage(
                "`set-option` requires: meltemi set-option <session> <option-id> <value>  \
                 (the option and its values are the AGENT's, announced when the session opened)"
                    .into(),
            ),
        },
        "watch" => match rest {
            [session] => Action::Run(Command::Watch {
                session: (*session).to_string(),
                thread: false,
            }),
            [session, "--thread"] | ["--thread", session] => Action::Run(Command::Watch {
                session: (*session).to_string(),
                thread: true,
            }),
            _ => Action::Usage(
                "`watch` requires one session id: meltemi watch <session> [--thread]".into(),
            ),
        },
        "log" => match rest {
            [session] => Action::Run(Command::Log {
                session: (*session).to_string(),
                thread: false,
            }),
            [session, "--thread"] | ["--thread", session] => Action::Run(Command::Log {
                session: (*session).to_string(),
                thread: true,
            }),
            _ => Action::Usage(
                "`log` requires one session id: meltemi log <session> [--thread]".into(),
            ),
        },
        "conversations" => match rest {
            [] => Action::Run(Command::Conversations { project_root: None }),
            [root] => Action::Run(Command::Conversations {
                project_root: Some((*root).to_string()),
            }),
            _ => Action::Usage("`conversations` takes at most a project root".into()),
        },
        "continue" => plan_continue(rest, mode),
        "cancel" => match rest {
            [session] => Action::Run(Command::Cancel {
                session: (*session).to_string(),
            }),
            _ => {
                Action::Usage("`cancel` requires one session id: meltemi cancel <session>".into())
            }
        },
        "permissions" if rest.is_empty() => Action::Run(Command::Permissions),
        "permissions" => Action::Usage("`permissions` takes no arguments".into()),
        // One request per decision, never in bulk (design D3): the arity IS
        // the rule, so it is refused here, before anything is read or decided.
        "approve" | "deny" => match rest {
            // `--all` and friends are the bulk intent in flag form: refused
            // with the same words, never taken for an id.
            [request] if request.starts_with('-') => {
                Action::Usage(format!("`{subcommand}` {ONE_AT_A_TIME}"))
            }
            [request] => {
                let request = (*request).to_string();
                if subcommand == "approve" {
                    Action::Run(Command::Approve {
                        request,
                        option,
                        remember,
                    })
                } else {
                    Action::Run(Command::Deny { request, option })
                }
            }
            [] => Action::Usage(format!(
                "`{subcommand}` requires a request id: meltemi {subcommand} <request> \
                 [--option <option-id>] (`meltemi permissions` lists them)"
            )),
            _ => Action::Usage(format!("`{subcommand}` {ONE_AT_A_TIME}")),
        },
        "harness" => match rest {
            [] => Action::Run(Command::Harness { agent: None }),
            ["--agent", agent] => Action::Run(Command::Harness {
                agent: Some((*agent).to_string()),
            }),
            _ => Action::Usage(
                "`harness` takes at most `--agent <id>` (an id of the fleet catalog)".into(),
            ),
        },
        "machines" if rest.is_empty() => Action::Run(Command::Machines),
        "machines" => Action::Usage(
            "`machines` takes no arguments: it lists, and switching lives in the terminal shell \
             (`:machine <name>`) or in the desktop's Settings"
                .into(),
        ),
        "identity" if rest.is_empty() => Action::Run(Command::Identity),
        "identity" => Action::Usage(
            "`identity` takes no arguments; to link this machine use `meltemi identity-link`"
                .into(),
        ),
        "identity-link" => match rest {
            [] => Action::Run(Command::IdentityLink {
                hostname: None,
                exec,
            }),
            ["--hostname", hostname] => Action::Run(Command::IdentityLink {
                hostname: Some((*hostname).to_string()),
                exec,
            }),
            ["--hostname"] => Action::Usage(
                "`--hostname` needs a name: meltemi identity-link --hostname <name>".into(),
            ),
            _ => Action::Usage(
                "`identity-link` takes at most `--hostname <name>`: meltemi identity-link \
                 [--hostname <name>] [--exec]"
                    .into(),
            ),
        },
        "tunnel" => match rest {
            [] => Action::Run(Command::Tunnel {
                target: None,
                exec,
            }),
            [target] => Action::Run(Command::Tunnel {
                target: Some((*target).to_string()),
                exec,
            }),
            _ => Action::Usage("`tunnel` takes at most a `user@host` target".into()),
        },
        "update" => match rest {
            [] => Action::Run(Command::Update { check: false, yes }),
            ["--check"] if !yes => Action::Run(Command::Update {
                check: true,
                yes: false,
            }),
            _ => Action::Usage(
                "`update` takes `--check` (only look) or `--yes` (apply without asking), not both"
                    .into(),
            ),
        },
        "doctor" if rest.is_empty() => Action::Run(Command::Doctor),
        "doctor" => Action::Usage("`doctor` takes no arguments".into()),
        "bridge" if rest.is_empty() => Action::Run(Command::Bridge),
        "bridge" => Action::Usage("`bridge` takes no arguments".into()),
        "stop" if rest.is_empty() => Action::Run(Command::Stop),
        "stop" => Action::Usage("`stop` takes no arguments".into()),
        "propose" => match rest {
            [] => Action::Usage(
                "`propose` requires an idea: meltemi propose \"<idea>\" [project-root]".into(),
            ),
            [idea] => Action::Run(Command::Propose {
                idea: (*idea).to_string(),
                project_root: None,
                agent,
            }),
            [idea, root] => Action::Run(Command::Propose {
                idea: (*idea).to_string(),
                project_root: Some((*root).to_string()),
                agent,
            }),
            _ => Action::Usage("`propose` takes at most an idea and a project root".into()),
        },
        other if RESERVED.contains(&other) => Action::Run(Command::Reserved(other.to_string())),
        other => Action::Usage(format!("unknown subcommand `{other}`; run `meltemi help`")),
    }
}

/// `usage [<granularity>] [--project <root>|--all] [--since <ts>] [--until <ts>]`.
/// Unknown flags are refused rather than ignored: a mistyped filter that
/// silently widened the query would misreport consumption.
/// `workspace <change> [--branch <branch>|--unique]` — the options are
/// mutually exclusive, refused here with words like `--json --yaml` is.
fn parse_workspace(rest: &[&str]) -> Action {
    const GRAMMAR: &str = "meltemi workspace <change> [--branch <branch>|--unique]";
    let mut change: Option<String> = None;
    let mut branch: Option<String> = None;
    let mut unique = false;
    let mut args = rest.iter();
    while let Some(arg) = args.next() {
        match *arg {
            "--branch" => match args.next() {
                Some(name) => branch = Some((*name).to_string()),
                None => return Action::Usage(format!("`--branch` needs a branch name: {GRAMMAR}")),
            },
            "--unique" => unique = true,
            other if change.is_none() && !other.starts_with('-') => {
                change = Some(other.to_string());
            }
            other => {
                return Action::Usage(format!("`workspace` does not take `{other}`: {GRAMMAR}"));
            }
        }
    }
    let Some(change) = change else {
        return Action::Usage(format!("`workspace` requires a change name: {GRAMMAR}"));
    };
    if branch.is_some() && unique {
        return Action::Usage(
            "`--branch` and `--unique` are mutually exclusive: naming an exact branch and              asking for a suffix that alters it means nothing"
                .into(),
        );
    }
    Action::Run(Command::Workspace {
        change,
        branch,
        unique,
    })
}

/// `land <change> [--branch <branch>] [confirm]` — the trailing literal
/// `confirm` follows the house pattern of `commit` and `revert`.
fn parse_land(rest: &[&str]) -> Action {
    const GRAMMAR: &str = "meltemi land <change> [--branch <branch>] [confirm]";
    let mut change: Option<String> = None;
    let mut branch: Option<String> = None;
    let mut confirm = false;
    let mut args = rest.iter();
    while let Some(arg) = args.next() {
        match *arg {
            "--branch" => match args.next() {
                Some(name) => branch = Some((*name).to_string()),
                None => return Action::Usage(format!("`--branch` needs a branch name: {GRAMMAR}")),
            },
            "confirm" => confirm = true,
            other if change.is_none() && !other.starts_with('-') => {
                change = Some(other.to_string());
            }
            other => return Action::Usage(format!("`land` does not take `{other}`: {GRAMMAR}")),
        }
    }
    match change {
        Some(change) => Action::Run(Command::Land {
            change,
            branch,
            confirm,
        }),
        None => Action::Usage(format!("`land` requires a change name: {GRAMMAR}")),
    }
}

fn parse_usage(rest: &[&str]) -> Action {
    const GRAINS: [&str; 4] = ["day", "week", "month", "total"];
    let mut granularity = None;
    let mut project_root = None;
    let mut all = false;
    let mut since = None;
    let mut until = None;
    let mut index = 0;
    while index < rest.len() {
        let token = rest[index];
        let value_of = || rest.get(index + 1).map(|value| (*value).to_string());
        match token {
            "--all" => all = true,
            "--project" => match value_of() {
                Some(value) => {
                    project_root = Some(value);
                    index += 1;
                }
                None => return Action::Usage("`--project` requires a path".into()),
            },
            "--since" => match value_of() {
                Some(value) => {
                    since = Some(value);
                    index += 1;
                }
                None => return Action::Usage("`--since` requires a timestamp".into()),
            },
            "--until" => match value_of() {
                Some(value) => {
                    until = Some(value);
                    index += 1;
                }
                None => return Action::Usage("`--until` requires a timestamp".into()),
            },
            grain if GRAINS.contains(&grain) => granularity = Some(grain.to_string()),
            other => {
                return Action::Usage(format!(
                    "`usage` does not take `{other}`: meltemi usage [day|week|month|total] \
                     [--project <root>|--all] [--since <ts>] [--until <ts>]"
                ));
            }
        }
        index += 1;
    }
    if all && project_root.is_some() {
        return Action::Usage("`--all` and `--project` are mutually exclusive".into());
    }
    Action::Run(Command::Usage {
        // Default scope is the current project; `--all` widens to every project.
        project_root: if all {
            None
        } else {
            Some(project_root.unwrap_or_default())
        },
        granularity,
        since,
        until,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    fn plan_of(items: &[&str], tty: bool) -> Plan {
        plan(&args(items), tty)
    }

    #[test]
    fn the_rules_and_the_autonomy_of_a_session_are_named_from_the_shell() {
        // Scenario: autonomy cambia una sesión viva
        // Scenario: approve recuerda durante la sesión
        let run = |line: &[&str]| plan_of(line, false).action;
        assert_eq!(
            run(&["autonomy", "s-1", "semi"]),
            Action::Run(Command::Autonomy {
                session: "s-1".into(),
                mode: Some(AutonomyMode::Semi),
                full: None,
            })
        );
        assert_eq!(
            run(&["autonomy", "s-1", "rules"]),
            Action::Run(Command::Autonomy {
                session: "s-1".into(),
                mode: None,
                full: None,
            })
        );
        assert_eq!(
            run(&["rules", "s-1"]),
            Action::Run(Command::Rules {
                session: "s-1".into()
            })
        );
        assert_eq!(
            run(&["forget", "s-1", "2"]),
            Action::Run(Command::Forget {
                session: "s-1".into(),
                rule: 2,
            })
        );
        for (line, scope) in [
            (
                &["approve", "perm-1", "--remember", "session"][..],
                PermissionRuleScope::Session,
            ),
            (
                &["approve", "--remember", "project", "perm-1"][..],
                PermissionRuleScope::Project,
            ),
        ] {
            assert_eq!(
                run(line),
                Action::Run(Command::Approve {
                    request: "perm-1".into(),
                    option: None,
                    remember: Some(scope),
                }),
                "{line:?}"
            );
        }
        for (line, says) in [
            (&["autonomy", "s-1", "yolo"][..], "manual, semi"),
            (&["autonomy", "s-1"][..], "requires"),
            (&["forget", "s-1", "all"][..], "not the number"),
            (
                &["approve", "perm-1", "--remember"][..],
                "requires `session`",
            ),
            (
                &["approve", "perm-1", "--remember", "global"][..],
                "requires `session`",
            ),
            (
                &["deny", "perm-1", "--remember", "session"][..],
                "applies to `approve`",
            ),
        ] {
            match run(line) {
                Action::Usage(said) => assert!(said.contains(says), "{line:?}: {said}"),
                other => panic!("{line:?} was taken as {other:?}"),
            }
        }
    }

    fn full(until: AutonomyUntil, yes: bool) -> Option<FullAsk> {
        Some(FullAsk { until, yes })
    }

    #[test]
    fn full_is_asked_for_by_its_name_with_its_reach_and_its_yes() {
        // Scenario: full dice su alcance
        // Scenario: full sin terminal exige --yes
        // Scenario: full con terminal pregunta y no es el valor por defecto
        //
        // The grammar reads no terminal: it says how the mode was written, and
        // where the command runs decides between asking and refusing. Written
        // bare, it carries the turn and no yes.
        let run = |line: &[&str]| plan_of(line, false).action;
        assert_eq!(
            run(&["autonomy", "s-1", "full"]),
            Action::Run(Command::Autonomy {
                session: "s-1".into(),
                mode: Some(AutonomyMode::Full),
                full: full(AutonomyUntil::Turn, false),
            })
        );
        assert_eq!(
            run(&["autonomy", "s-1", "full", "--until", "turn"]),
            run(&["autonomy", "s-1", "full"]),
            "the turn is the reach nobody has to write"
        );
        // The reach and the yes are read wherever they were written.
        for line in [
            &["autonomy", "s-1", "full", "--until", "session", "--yes"][..],
            &["autonomy", "--yes", "s-1", "--until", "session", "full"][..],
            &["--yes", "autonomy", "--until", "session", "s-1", "full"][..],
        ] {
            assert_eq!(
                run(line),
                Action::Run(Command::Autonomy {
                    session: "s-1".into(),
                    mode: Some(AutonomyMode::Full),
                    full: full(AutonomyUntil::Session, true),
                }),
                "{line:?}"
            );
        }
        // A reach or a yes beside a mode that takes neither is refused, never
        // dropped: the daemon would refuse the reach too.
        for (line, says) in [
            (
                &["autonomy", "s-1", "semi", "--until", "turn"][..],
                "`full` alone",
            ),
            (
                &["autonomy", "s-1", "rules", "--until", "session"][..],
                "`full` alone",
            ),
            (
                &["autonomy", "s-1", "full", "--until", "forever"][..],
                "`turn` or `session`",
            ),
            (
                &["autonomy", "s-1", "full", "--until"][..],
                "`turn` or `session`",
            ),
            (&["autonomy", "s-1", "semi", "--yes"][..], "`--yes`"),
            (&["autonomy", "s-1", "rules", "--yes"][..], "`--yes`"),
            (&["autonomy", "s-1", "yolo", "--yes"][..], "full, rules"),
        ] {
            match run(line) {
                Action::Usage(said) => assert!(said.contains(says), "{line:?}: {said}"),
                other => panic!("{line:?} was taken as {other:?}"),
            }
        }
    }

    #[test]
    fn a_session_is_started_with_no_questions_on_the_same_terms() {
        // Scenario: full sin terminal exige --yes
        // (the verb that starts a session applies the same rule to that mode)
        let started = |line: &[&str]| match plan_of(line, false).action {
            Action::Run(Command::Session {
                mode,
                full,
                project_root,
                instruction,
                ..
            }) => (mode, full, project_root, instruction),
            other => panic!("{line:?} starts a session, got {other:?}"),
        };
        assert_eq!(
            started(&["session", "do it", "--mode", "full"]),
            (
                Some(AutonomyMode::Full),
                full(AutonomyUntil::Turn, false),
                None,
                "do it".to_string()
            )
        );
        // The reach is not taken for a project root, wherever it is written.
        for line in [
            &[
                "session", "do it", "/repo", "--mode", "full", "--until", "session", "--yes",
            ][..],
            &[
                "session", "--until", "session", "do it", "--yes", "--mode", "full", "/repo",
            ][..],
        ] {
            assert_eq!(
                started(line),
                (
                    Some(AutonomyMode::Full),
                    full(AutonomyUntil::Session, true),
                    Some("/repo".to_string()),
                    "do it".to_string()
                ),
                "{line:?}"
            );
        }
        // A mode a list offers carries no declaration at all.
        assert_eq!(
            started(&["session", "do it", "--mode", "semi"]).1,
            None,
            "only `full` is declared"
        );
        for (line, says) in [
            (&["session", "do it", "--until", "turn"][..], "`full` alone"),
            (
                &["session", "do it", "--mode", "semi", "--until", "turn"][..],
                "`full` alone",
            ),
            (
                &["session", "do it", "--mode", "semi", "--yes"][..],
                "`--yes`",
            ),
            (
                &["session", "do it", "--mode", "full", "--until", "always"][..],
                "`turn` or `session`",
            ),
        ] {
            match plan_of(line, false).action {
                Action::Usage(said) => assert!(said.contains(says), "{line:?}: {said}"),
                other => panic!("{line:?} was taken as {other:?}"),
            }
        }
        // And the `--until` that `usage` has always taken is still its own.
        assert_eq!(
            plan_of(&["usage", "--until", "2026-07-01T00:00:00Z"], false).action,
            Action::Run(Command::Usage {
                project_root: Some(String::new()),
                granularity: None,
                since: None,
                until: Some("2026-07-01T00:00:00Z".into()),
            })
        );
    }

    #[test]
    fn the_help_says_how_full_is_asked_for_and_what_refusing_it_exits_with() {
        // Scenario: full sin terminal exige --yes
        for said in [
            "autonomy <session> full [--until turn|session] [--yes]",
            "`--mode full [--until turn|session] [--yes]`",
            "exits 17",
            "No flag grants a permission on its own",
        ] {
            assert!(USAGE.contains(said), "the help says `{said}`");
        }
        // The code is in the taxonomy the reference is generated from, with
        // the flag that would have answered.
        let (_, unconfirmed) = crate::exit::EXIT_CODES
            .iter()
            .find(|(code, _)| *code == 17)
            .expect("17 is in the taxonomy");
        assert!(
            unconfirmed.contains("`--yes`") && unconfirmed.contains("nothing was changed"),
            "{unconfirmed}"
        );
        assert_eq!(crate::exit::ExitCode::Unconfirmed.code(), 17);
        assert!(reference().contains("- `17` — unconfirmed"));
    }

    #[test]
    fn the_usage_verb_accepts_its_own_flags_through_the_global_parser() {
        // The global parser is strict about unknown flags, so a subcommand-local
        // flag must be declared there or the advertised command is unusable.
        let plan = plan_of(&["usage", "month", "--all"], false);
        assert_eq!(
            plan.action,
            Action::Run(Command::Usage {
                project_root: None,
                granularity: Some("month".into()),
                since: None,
                until: None,
            }),
            "`usage month --all` must reach the usage parser"
        );

        let scoped = plan_of(
            &[
                "usage",
                "--project",
                "/repo",
                "--since",
                "2026-07-01T00:00:00Z",
            ],
            false,
        );
        assert_eq!(
            scoped.action,
            Action::Run(Command::Usage {
                project_root: Some("/repo".into()),
                granularity: None,
                since: Some("2026-07-01T00:00:00Z".into()),
                until: None,
            })
        );

        // `--json` still works alongside them, and an unknown flag still fails.
        let machine = plan_of(&["--json", "usage", "total", "--all"], false);
        assert_eq!(machine.format, Format::Json);
        assert!(matches!(
            plan_of(&["usage", "--nope"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn known_subcommand_is_scriptable_even_without_tty() {
        // Scenario: Con subcomando siempre scriptable.
        let p = plan_of(&["status"], false);
        assert_eq!(p.action, Action::Run(Command::Status));
        assert_eq!(p.format, Format::Human);
    }

    #[test]
    fn bare_invocation_with_tty_is_interactive() {
        // Scenario: Invocación desnuda con TTY entra al modo interactivo.
        assert_eq!(plan_of(&[], true).action, Action::Interactive);
    }

    #[test]
    fn bare_invocation_without_tty_is_usage_error() {
        // Scenario: Invocación desnuda sin TTY es error de uso.
        assert!(matches!(plan_of(&[], false).action, Action::Usage(_)));
    }

    #[test]
    fn bare_invocation_with_json_is_never_interactive() {
        // `--json` signals machine use: no interactive fallback.
        assert!(matches!(
            plan_of(&["--json"], true).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn unknown_subcommand_is_usage_error() {
        // Scenario: Subcomando desconocido.
        assert!(matches!(
            plan_of(&["frobnicate"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn the_sdd_cycle_grammar_has_no_reserved_subcommands() {
        // Scenario: El ciclo completo es operativo
        assert!(RESERVED.is_empty(), "the whole SDD cycle is operative");
    }

    #[test]
    fn implement_is_operative_with_an_optional_plan_preview() {
        // Scenario: implement despliega el plan.
        assert_eq!(
            plan_of(&["implement", "add-thing", "claude"], false).action,
            Action::Run(Command::Implement {
                change: "add-thing".into(),
                agent: "claude".into(),
                plan_only: false,
            })
        );
        assert_eq!(
            plan_of(&["implement", "add-thing", "claude", "plan"], false).action,
            Action::Run(Command::Implement {
                change: "add-thing".into(),
                agent: "claude".into(),
                plan_only: true,
            })
        );
        assert!(matches!(
            plan_of(&["implement", "add-thing"], false).action,
            Action::Usage(_)
        ));
    }

    // Scenario: changes lista los archivos
    // Scenario: changes --diff con ruta
    #[test]
    fn changes_with_a_session_reads_what_it_changed() {
        let session = |diff| {
            Action::Run(Command::SessionChanges {
                session: "sess-1".into(),
                diff,
            })
        };
        assert_eq!(plan_of(&["changes", "sess-1"], false).action, session(None));
        assert_eq!(
            plan_of(&["changes", "sess-1", "--diff"], false).action,
            session(Some(DiffOf::All))
        );
        assert_eq!(
            plan_of(&["changes", "sess-1", "--diff", "src/a.rs"], false).action,
            session(Some(DiffOf::One("src/a.rs".into())))
        );
        // A path that starts with a dash is written after `--`.
        assert_eq!(
            plan_of(&["changes", "sess-1", "--diff", "--", "-odd.txt"], false).action,
            session(Some(DiffOf::One("-odd.txt".into())))
        );
        // The format is the global flag's, wherever it is written.
        let json = plan_of(&["changes", "sess-1", "--json"], false);
        assert_eq!(json.action, session(None));
        assert_eq!(json.format, Format::Json);

        // The session comes first; a path alone, a second path and a diff of
        // nobody are not guessed at.
        for refused in [
            vec!["changes", "--diff"],
            vec!["changes", "--diff", "sess-1"],
            vec!["changes", "sess-1", "src/a.rs"],
            vec!["changes", "sess-1", "--diff", "a.rs", "b.rs"],
            vec!["changes", "sess-1", "--diff", "--diff"],
        ] {
            match plan_of(&refused, false).action {
                Action::Usage(message) => {
                    assert!(message.contains("meltemi changes"), "{message}");
                }
                other => panic!("`{refused:?}` must be a usage error, got {other:?}"),
            }
        }
        // And the flag belongs to this verb: elsewhere it is a stray word.
        assert!(matches!(
            plan_of(&["log", "sess-1", "--diff"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn navigation_verbs_parse() {
        // Scenario: Subcomando operativo reconocido
        assert_eq!(
            plan_of(&["changes"], false).action,
            Action::Run(Command::Changes)
        );
        // With a word after it, that word is a session (paneles-a-un-gesto).
        assert_eq!(
            plan_of(&["changes", "x"], false).action,
            Action::Run(Command::SessionChanges {
                session: "x".into(),
                diff: None,
            })
        );
        assert_eq!(
            plan_of(&["show", "flota-multiproveedor"], false).action,
            Action::Run(Command::Show {
                change: "flota-multiproveedor".into()
            })
        );
        assert!(matches!(plan_of(&["show"], false).action, Action::Usage(_)));
        assert_eq!(
            plan_of(&["specs"], false).action,
            Action::Run(Command::Specs { capability: None })
        );
        assert_eq!(
            plan_of(&["specs", "fleet-catalog"], false).action,
            Action::Run(Command::Specs {
                capability: Some("fleet-catalog".into())
            })
        );
        assert_eq!(
            plan_of(&["validate"], false).action,
            Action::Run(Command::Validate { change: None })
        );
        assert_eq!(
            plan_of(&["validate", "flota-multiproveedor"], false).action,
            Action::Run(Command::Validate {
                change: Some("flota-multiproveedor".into())
            })
        );
    }

    #[test]
    fn workspace_parses_its_two_exclusive_options() {
        assert_eq!(
            plan_of(&["workspace", "rama-por-change"], false).action,
            Action::Run(Command::Workspace {
                change: "rama-por-change".into(),
                branch: None,
                unique: false,
            })
        );
        assert_eq!(
            plan_of(
                &["workspace", "rama-por-change", "--branch", "hotfix-x"],
                false
            )
            .action,
            Action::Run(Command::Workspace {
                change: "rama-por-change".into(),
                branch: Some("hotfix-x".into()),
                unique: false,
            })
        );
        assert_eq!(
            plan_of(&["workspace", "rama-por-change", "--unique"], false).action,
            Action::Run(Command::Workspace {
                change: "rama-por-change".into(),
                branch: None,
                unique: true,
            })
        );
        // The contradiction is refused with words, like `--json --yaml`.
        assert!(matches!(
            plan_of(
                &["workspace", "rama-por-change", "--branch", "x", "--unique"],
                false
            )
            .action,
            Action::Usage(_)
        ));
        assert!(matches!(
            plan_of(&["workspace"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn land_previews_without_the_trailing_confirm() {
        assert_eq!(
            plan_of(&["land", "rama-por-change"], false).action,
            Action::Run(Command::Land {
                change: "rama-por-change".into(),
                branch: None,
                confirm: false,
            })
        );
        assert_eq!(
            plan_of(&["land", "rama-por-change", "confirm"], false).action,
            Action::Run(Command::Land {
                change: "rama-por-change".into(),
                branch: None,
                confirm: true,
            })
        );
        assert_eq!(
            plan_of(
                &[
                    "land",
                    "rama-por-change",
                    "--branch",
                    "rama-por-change-3f2a",
                    "confirm"
                ],
                false
            )
            .action,
            Action::Run(Command::Land {
                change: "rama-por-change".into(),
                branch: Some("rama-por-change-3f2a".into()),
                confirm: true,
            })
        );
        assert!(matches!(plan_of(&["land"], false).action, Action::Usage(_)));
    }

    #[test]
    fn direct_parses_session_and_instruction() {
        // Scenario: Instrucción a una sesión activa se despacha como siguiente turno
        assert_eq!(
            plan_of(&["direct", "sess-1", "add a dark theme"], false).action,
            Action::Run(Command::Direct {
                session: "sess-1".into(),
                instruction: "add a dark theme".into(),
                project_root: None,
            })
        );
        assert_eq!(
            plan_of(&["direct", "sess-1", "add a dark theme", "/repo"], false).action,
            Action::Run(Command::Direct {
                session: "sess-1".into(),
                instruction: "add a dark theme".into(),
                project_root: Some("/repo".into()),
            })
        );
        assert!(matches!(
            plan_of(&["direct", "sess-1"], false).action,
            Action::Usage(_)
        ));
    }

    // Scenario: Arrancar desde la CLI sigue mostrando el desenlace
    #[test]
    fn the_scriptable_start_waits_for_the_outcome_and_says_so() {
        // The CLI does not detach, and the reason is measured rather than
        // cautious: `session/watch` and `session/log` are declared gaps in this
        // surface (docs/paridad-nucleo.md), so a detached start here would print
        // an id and exit, having shown the user nothing of the turn. The help
        // says that out loud instead of leaving it to be discovered.
        let plan = plan_of(&["session", "fix the build"], false);
        assert!(
            matches!(plan.action, Action::Run(Command::Session { .. })),
            "the verb still starts a session"
        );
        let session_help = USAGE
            .split("session <instruction>")
            .nth(1)
            .expect("the help documents the verb")
            .split(
                "
    sessions",
            )
            .next()
            .expect("its entry ends where the next verb begins");
        assert!(
            session_help.contains("WAITS for the turn"),
            "the help says the command waits: {session_help}"
        );
        assert!(
            session_help.contains("event stream"),
            "and names what this surface cannot read, which is why it waits: {session_help}"
        );
    }

    // Scenario: Dos formatos de máquina a la vez se rehúsan
    #[test]
    fn the_format_is_one_choice_and_two_machine_flags_are_refused() {
        assert_eq!(plan_of(&["status"], false).format, Format::Human);
        assert_eq!(plan_of(&["--json", "status"], false).format, Format::Json);
        assert_eq!(plan_of(&["--yaml", "status"], false).format, Format::Yaml);

        // Asking for both means nothing, so it is refused rather than resolved
        // by whichever flag came last.
        let both = plan_of(&["--json", "--yaml", "status"], false);
        assert!(matches!(both.action, Action::Usage(_)));
        let Action::Usage(message) = both.action else {
            unreachable!("checked above")
        };
        assert!(
            message.contains("pick one"),
            "the refusal says what to do: {message}"
        );

        // An unknown flag under `--json` still answers as JSON: an error is
        // output too, and a script asked for one shape.
        let bad = plan_of(&["--json", "--bogus", "status"], false);
        assert!(matches!(bad.action, Action::Usage(_)));
        assert_eq!(bad.format, Format::Json);
    }

    #[test]
    fn no_color_is_a_global_flag_anywhere_on_the_line() {
        assert!(plan_of(&["--no-color", "status"], true).no_color);
        assert!(plan_of(&["status", "--no-color"], true).no_color);
        assert!(!plan_of(&["status"], true).no_color);
        // It is not a machine format, so it never changes the choice.
        assert_eq!(
            plan_of(&["--no-color", "status"], true).format,
            Format::Human
        );
    }

    #[test]
    fn a_bare_invocation_with_yaml_is_scriptable_not_interactive() {
        // `--yaml` signals machine use exactly as `--json` does, so a bare
        // invocation with it must not open the interactive shell.
        assert!(matches!(
            plan_of(&["--yaml"], true).action,
            Action::Usage(_)
        ));
    }

    // Scenario: Un modo desconocido se rehúsa con los válidos
    #[test]
    fn an_unknown_mode_is_refused_with_the_valid_ones_and_never_degraded() {
        // Guessing how much a session may decide on its own would be the worst
        // possible guess, so a name that is not a mode refuses — and the
        // refusal carries the names that would have worked.
        let plan = plan_of(&["session", "do it", "--mode", "bypass"], false);
        let Action::Usage(message) = plan.action else {
            panic!("`bypass` is not a mode and must not start a session");
        };
        for valid in ["manual", "semi", "autonomous"] {
            assert!(
                message.contains(valid),
                "the refusal names `{valid}`: {message}"
            );
        }

        // A missing value refuses too, rather than swallowing the next flag.
        assert!(matches!(
            plan_of(&["session", "do it", "--mode"], false).action,
            Action::Usage(_)
        ));
        assert!(matches!(
            plan_of(&["session", "do it", "--mode", "--json"], false).action,
            Action::Usage(_)
        ));

        // The three that exist do start a session, carrying what was asked.
        for (name, expected) in [
            ("manual", AutonomyMode::Manual),
            ("semi", AutonomyMode::Semi),
            ("autonomous", AutonomyMode::Autonomous),
        ] {
            let plan = plan_of(&["session", "do it", "--mode", name], false);
            let Action::Run(Command::Session { mode, .. }) = plan.action else {
                panic!("`{name}` is a mode and starts a session")
            };
            assert_eq!(mode, Some(expected));
        }

        // And a verb that starts no session refuses the flag rather than
        // swallowing it, which would be a lie about how the work ran.
        assert!(matches!(
            plan_of(&["status", "--mode", "manual"], false).action,
            Action::Usage(_)
        ));

        // Absent is absent: no mode, no composition, the behaviour that existed.
        let Action::Run(Command::Session { mode, .. }) =
            plan_of(&["session", "do it"], false).action
        else {
            panic!("a session without a mode still starts")
        };
        assert_eq!(mode, None);
    }

    // Scenario: Un valor vacío se rehúsa en vez de viajar
    #[test]
    fn an_empty_lever_is_refused_rather_than_carried_as_a_choice() {
        // A blank string would reach the agent as though the user had picked
        // something, and the agent's rejection would report a provider error
        // for a mistake made here.
        for flag in ["--model", "--effort"] {
            let plan = plan_of(&["session", "do it", flag, ""], false);
            assert!(
                matches!(plan.action, Action::Usage(_)),
                "`{flag} \"\"` is refused, not carried"
            );
            // A missing value refuses too, rather than swallowing the next flag.
            assert!(matches!(
                plan_of(&["session", "do it", flag], false).action,
                Action::Usage(_)
            ));
            assert!(matches!(
                plan_of(&["session", "do it", flag, "--json"], false).action,
                Action::Usage(_)
            ));
            // And a verb that starts no session refuses the flag by name.
            assert!(matches!(
                plan_of(&["status", flag, "x"], false).action,
                Action::Usage(_)
            ));
        }

        // A real value travels verbatim — the core carries it and never reads
        // it, so nothing here inspects its shape.
        let Action::Run(Command::Session { model, effort, .. }) = plan_of(
            &[
                "session",
                "do it",
                "--model",
                "some-provider-model-9000",
                "--effort",
                "high",
            ],
            false,
        )
        .action
        else {
            panic!("a session with levers still starts")
        };
        assert_eq!(model.as_deref(), Some("some-provider-model-9000"));
        assert_eq!(effort.as_deref(), Some("high"));

        // And the help says whose words these are.
        let session_help = USAGE
            .split("session <instruction>")
            .nth(1)
            .expect("the help documents the verb")
            .split("\n    sessions")
            .next()
            .expect("its entry");
        assert!(
            session_help.contains("PROVIDER's own words"),
            "the help says the core does not interpret them: {session_help}"
        );
    }

    #[test]
    fn bridge_takes_no_arguments() {
        assert_eq!(
            plan_of(&["bridge"], false).action,
            Action::Run(Command::Bridge)
        );
        // Anything after the verb is a usage error, not a silent ignore: the
        // far side of an ssh exec has nobody to notice a typo.
        assert!(matches!(
            plan_of(&["bridge", "extra"], false).action,
            Action::Usage(_)
        ));
    }

    // Scenario: machines imprime la lista y cuál está activa
    #[test]
    fn machines_lists_and_says_where_switching_lives() {
        assert_eq!(
            plan_of(&["machines"], false).action,
            Action::Run(Command::Machines)
        );
        // Asking this verb to switch is the mistake worth answering well: a
        // one-shot run has nobody to switch, so it says where switching is.
        match plan_of(&["machines", "la-torre"], false).action {
            Action::Usage(message) => {
                assert!(message.contains(":machine"), "{message}");
                assert!(message.contains("Settings"), "{message}");
            }
            other => panic!("expected a usage error, got {other:?}"),
        }
    }

    // Scenario: identity imprime quién y qué equipos
    #[test]
    fn identity_takes_nothing_and_says_where_linking_lives() {
        assert_eq!(
            plan_of(&["identity"], false).action,
            Action::Run(Command::Identity)
        );
        // A user who typed the wrong verb is pointed at the right one rather
        // than told "too many arguments".
        match plan_of(&["identity", "mi-pc"], false).action {
            Action::Usage(message) => assert!(message.contains("identity-link"), "{message}"),
            other => panic!("expected a usage error, got {other:?}"),
        }
    }

    // Scenario: identity-link imprime el gesto y solo ejecuta a pedido
    #[test]
    fn identity_link_parses_the_hostname_and_the_exec_flag() {
        assert_eq!(
            plan_of(&["identity-link"], false).action,
            Action::Run(Command::IdentityLink {
                hostname: None,
                exec: false,
            })
        );
        assert_eq!(
            plan_of(&["identity-link", "--hostname", "el-portatil"], false).action,
            Action::Run(Command::IdentityLink {
                hostname: Some("el-portatil".into()),
                exec: false,
            })
        );
        // `--exec` is opt-in and position-independent, like every global flag.
        for line in [
            &["identity-link", "--exec"][..],
            &["--exec", "identity-link"][..],
        ] {
            assert_eq!(
                plan_of(line, false).action,
                Action::Run(Command::IdentityLink {
                    hostname: None,
                    exec: true,
                }),
                "{line:?}"
            );
        }
        // And running is never the default: the gesture prints unless asked.
        assert_eq!(
            plan_of(&["identity-link", "--hostname", "mi-pc"], false).action,
            Action::Run(Command::IdentityLink {
                hostname: Some("mi-pc".into()),
                exec: false,
            })
        );
        // A `--hostname` with nothing after it is a typo, and a typo must not
        // become "ask the mesh for whatever name it likes".
        match plan_of(&["identity-link", "--hostname"], false).action {
            Action::Usage(message) => assert!(message.contains("needs a name"), "{message}"),
            other => panic!("expected a usage error, got {other:?}"),
        }
    }

    #[test]
    fn tunnel_parses_optional_target_and_exec_flag() {
        // Scenario: Composición del túnel por plataforma
        assert_eq!(
            plan_of(&["tunnel"], false).action,
            Action::Run(Command::Tunnel {
                target: None,
                exec: false,
            })
        );
        assert_eq!(
            plan_of(&["tunnel", "me@server"], false).action,
            Action::Run(Command::Tunnel {
                target: Some("me@server".into()),
                exec: false,
            })
        );
        // Scenario: Ejecución visible solo a pedido
        // `--exec` is opt-in and position-independent (a global flag).
        assert_eq!(
            plan_of(&["tunnel", "me@server", "--exec"], false).action,
            Action::Run(Command::Tunnel {
                target: Some("me@server".into()),
                exec: true,
            })
        );
        assert_eq!(
            plan_of(&["tunnel", "--exec", "me@server"], false).action,
            Action::Run(Command::Tunnel {
                target: Some("me@server".into()),
                exec: true,
            })
        );
    }

    #[test]
    fn verify_and_archive_are_operative() {
        // Scenario: Subcomando operativo reconocido (verify/archive).
        assert_eq!(
            plan_of(&["verify", "add-thing"], false).action,
            Action::Run(Command::Verify {
                change: "add-thing".into()
            })
        );
        assert_eq!(
            plan_of(&["archive", "add-thing"], false).action,
            Action::Run(Command::Archive {
                change: "add-thing".into(),
                confirm: false,
            })
        );
        assert_eq!(
            plan_of(&["archive", "add-thing", "confirm"], false).action,
            Action::Run(Command::Archive {
                change: "add-thing".into(),
                confirm: true,
            })
        );
        assert!(matches!(
            plan_of(&["verify"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn status_rejects_extra_arguments() {
        assert!(matches!(
            plan_of(&["status", "x"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn project_is_operational_with_an_optional_root() {
        // Scenario: project regenera la proyección.
        assert_eq!(
            plan_of(&["project"], false).action,
            Action::Run(Command::Project { project_root: None })
        );
        assert_eq!(
            plan_of(&["project", "/repo"], false).action,
            Action::Run(Command::Project {
                project_root: Some("/repo".into())
            })
        );
        let p = plan_of(&["--json", "project"], false);
        assert_eq!(p.format, Format::Json);
        assert!(matches!(
            plan_of(&["project", "a", "b"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn sessions_is_operational_with_an_optional_root() {
        // Scenario: sessions consulta el histórico.
        assert_eq!(
            plan_of(&["sessions"], false).action,
            Action::Run(Command::Sessions {
                project_root: None,
                follow: false,
            })
        );
        assert_eq!(
            plan_of(&["sessions", "/repo"], false).action,
            Action::Run(Command::Sessions {
                project_root: Some("/repo".into()),
                follow: false,
            })
        );
        assert_eq!(plan_of(&["--json", "sessions"], false).format, Format::Json);
    }

    // Scenario: Sin la bandera nada cambia
    #[test]
    fn following_is_a_flag_on_sessions_and_reads_either_way_round() {
        assert_eq!(
            plan_of(&["sessions", "--follow"], false).action,
            Action::Run(Command::Sessions {
                project_root: None,
                follow: true,
            })
        );
        // Both orders, because both are natural and a rule that accepted one
        // would be a rule nobody could guess.
        for argv in [
            &["sessions", "/repo", "--follow"][..],
            &["sessions", "--follow", "/repo"][..],
        ] {
            assert_eq!(
                plan_of(argv, false).action,
                Action::Run(Command::Sessions {
                    project_root: Some("/repo".into()),
                    follow: true,
                }),
                "{argv:?}"
            );
        }
        // And without it, exactly what it answered before this change.
        assert_eq!(
            plan_of(&["sessions"], false).action,
            Action::Run(Command::Sessions {
                project_root: None,
                follow: false,
            })
        );
        assert!(matches!(
            plan_of(&["sessions", "/repo", "--follow", "extra"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn link_takes_a_free_name_in_several_words_or_in_quotes() {
        // Scenario: link crea con un nombre libre y dice cómo iniciar sesión
        // Scenario: Varias palabras forman un solo nombre
        let link = |agent: &str, name: &str, id: Option<&str>, dry_run: bool| {
            Action::Run(Command::Link {
                agent: agent.into(),
                name: name.into(),
                id: id.map(str::to_string),
                dry_run,
            })
        };
        // One word, as it always was; capitals are the person's.
        assert_eq!(
            plan_of(&["link", "claude-code", "Trabajo"], false).action,
            link("claude-code", "Trabajo", None, false)
        );
        // Several words are one name, exactly as written…
        assert_eq!(
            plan_of(&["link", "claude-code", "Cuenta", "del", "trabajo"], false).action,
            link("claude-code", "Cuenta del trabajo", None, false)
        );
        // …and so is one argument the shell kept whole, spaces inside included.
        assert_eq!(
            plan_of(&["link", "claude-code", "Cuenta  del trabajo"], false).action,
            link("claude-code", "Cuenta  del trabajo", None, false)
        );
        // `--id` fixes the identifier and `--dry-run` asks without doing,
        // wherever they are written.
        assert_eq!(
            plan_of(
                &["link", "claude-code", "Cliente", "A", "--id", "cliente-a"],
                false
            )
            .action,
            link("claude-code", "Cliente A", Some("cliente-a"), false)
        );
        assert_eq!(
            plan_of(
                &[
                    "link",
                    "--dry-run",
                    "claude-code",
                    "--id",
                    "x",
                    "Cliente",
                    "A"
                ],
                false
            )
            .action,
            link("claude-code", "Cliente A", Some("x"), true)
        );
        assert_eq!(
            plan_of(&["link", "claude-code", "Trabajo", "--dry-run"], false).action,
            link("claude-code", "Trabajo", None, true)
        );
        // Without a name there is nothing to add, and `--id` needs its value.
        for incomplete in [
            &["link"][..],
            &["link", "claude-code"][..],
            &["link", "claude-code", "--dry-run"][..],
            &["link", "claude-code", "Trabajo", "--id"][..],
            &["link", "claude-code", "Trabajo", "--id", "--dry-run"][..],
        ] {
            assert!(
                matches!(plan_of(incomplete, false).action, Action::Usage(_)),
                "{incomplete:?} is not a link"
            );
        }
    }

    #[test]
    fn rename_and_unlink_name_a_configuration_by_its_identifier() {
        // Scenario: rename cambia el nombre y conserva el identificador
        assert_eq!(
            plan_of(&["rename", "trabajo", "Cliente", "A"], false).action,
            Action::Run(Command::Rename {
                id: "trabajo".into(),
                name: "Cliente A".into(),
            })
        );
        assert_eq!(
            plan_of(&["rename", "trabajo", "Cliente A"], false).action,
            Action::Run(Command::Rename {
                id: "trabajo".into(),
                name: "Cliente A".into(),
            })
        );
        assert_eq!(
            plan_of(&["unlink", "personal-2"], false).action,
            Action::Run(Command::Unlink {
                name: "personal-2".into()
            })
        );
        for incomplete in [&["rename"][..], &["rename", "trabajo"][..], &["unlink"][..]] {
            assert!(
                matches!(plan_of(incomplete, false).action, Action::Usage(_)),
                "{incomplete:?} names nothing to do"
            );
        }
        // The two flags are `link`'s: anywhere else they are refused, not read
        // as a word of a name.
        for stray in [
            &["rename", "trabajo", "Cliente", "--dry-run"][..],
            &["unlink", "trabajo", "--id", "x"][..],
            &["fleet", "--dry-run"][..],
        ] {
            match plan_of(stray, false).action {
                Action::Usage(message) => {
                    assert!(message.contains("applies to `link`"), "{message}")
                }
                other => panic!("{stray:?} was read as {other:?}"),
            }
        }
        // The three verbs are in the grammar the reference is generated from.
        for verb in [
            "link <agent> <name…> [--id <identifier>] [--dry-run]",
            "rename <identifier> <name…>",
            "unlink <identifier>",
        ] {
            assert!(USAGE.contains(verb), "the help no longer lists `{verb}`");
        }
    }

    #[test]
    fn fleet_is_an_operational_subcommand_without_arguments() {
        // Scenario: Subcomando operativo reconocido (fleet).
        let p = plan_of(&["fleet"], false);
        assert_eq!(p.action, Action::Run(Command::Fleet));
        assert_eq!(p.format, Format::Human);
        // The --json variant is captured like any global flag.
        let p = plan_of(&["--json", "fleet"], false);
        assert_eq!(p.action, Action::Run(Command::Fleet));
        assert_eq!(p.format, Format::Json);
        assert!(matches!(
            plan_of(&["fleet", "x"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn worktrees_lists_with_an_optional_root() {
        // Scenario: worktrees lista los gestionados.
        assert_eq!(
            plan_of(&["worktrees"], false).action,
            Action::Run(Command::Worktrees { project_root: None })
        );
        assert_eq!(
            plan_of(&["worktrees", "/repo"], false).action,
            Action::Run(Command::Worktrees {
                project_root: Some("/repo".into())
            })
        );
    }

    #[test]
    fn assign_parses_a_race_from_comma_separated_agents() {
        // Scenario: Carrera etiquetada
        // dos agentes en una tarea.
        assert_eq!(
            plan_of(&["assign", "add-thing", "1.2", "claude,gemini"], false).action,
            Action::Run(Command::Assign {
                change: "add-thing".into(),
                task: "1.2".into(),
                agents: vec!["claude".into(), "gemini".into()],
                project_root: None,
            })
        );
        // A single agent is a plain (non-race) assignment, with a root.
        assert_eq!(
            plan_of(&["assign", "add-thing", "1.2", "claude", "/repo"], false).action,
            Action::Run(Command::Assign {
                change: "add-thing".into(),
                task: "1.2".into(),
                agents: vec!["claude".into()],
                project_root: Some("/repo".into()),
            })
        );
    }

    #[test]
    fn assign_needs_change_task_and_agents() {
        assert!(matches!(
            plan_of(&["assign", "add-thing"], false).action,
            Action::Usage(_)
        ));
        // Empty agent list (bare commas) is a usage error.
        assert!(matches!(
            plan_of(&["assign", "c", "1.2", ","], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn race_shows_competitor_diffs() {
        assert_eq!(
            plan_of(&["race", "add-thing", "1.2"], false).action,
            Action::Run(Command::Race {
                change: "add-thing".into(),
                task: "1.2".into(),
                project_root: None,
            })
        );
        assert!(matches!(
            plan_of(&["race", "add-thing"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn apply_edit_parses_file_target_and_confirm() {
        // Scenario: Guardado de una edición in situ
        assert_eq!(
            plan_of(&["apply-edit", "src/lib.rs"], false).action,
            Action::Run(Command::ApplyEdit {
                file: "src/lib.rs".into(),
                target: None,
                confirm: false,
            })
        );
        assert_eq!(
            plan_of(
                &[
                    "apply-edit",
                    "src/lib.rs",
                    "add-thing",
                    "1.1",
                    "fast",
                    "confirm"
                ],
                false
            )
            .action,
            Action::Run(Command::ApplyEdit {
                file: "src/lib.rs".into(),
                target: Some(("add-thing".into(), "1.1".into(), "fast".into())),
                confirm: true,
            })
        );
    }

    #[test]
    fn dispatch_parses_change_task_agent() {
        // Scenario: Carrera de dos proveedores distintos (per-competitor dispatch).
        assert_eq!(
            plan_of(&["dispatch", "add-thing", "1.1", "work"], false).action,
            Action::Run(Command::Dispatch {
                change: "add-thing".into(),
                task: "1.1".into(),
                agent: "work".into(),
                project_root: None,
            })
        );
        assert!(matches!(
            plan_of(&["dispatch", "add-thing", "1.1"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn checkpoints_lists_with_an_optional_change() {
        // Scenario: Checkpoints consultables.
        assert_eq!(
            plan_of(&["checkpoints"], false).action,
            Action::Run(Command::Checkpoints { change: None })
        );
        assert_eq!(
            plan_of(&["checkpoints", "add-thing"], false).action,
            Action::Run(Command::Checkpoints {
                change: Some("add-thing".into())
            })
        );
    }

    #[test]
    fn revert_requires_confirmation_word_to_execute() {
        // Scenario: Confirmación obligatoria
        // sin `confirm` es una vista previa.
        assert_eq!(
            plan_of(&["revert", "add-thing", "1.1", "claude"], false).action,
            Action::Run(Command::Revert {
                change: "add-thing".into(),
                task: "1.1".into(),
                agent: "claude".into(),
                confirm: false,
            })
        );
        assert_eq!(
            plan_of(&["revert", "add-thing", "1.1", "claude", "confirm"], false).action,
            Action::Run(Command::Revert {
                change: "add-thing".into(),
                task: "1.1".into(),
                agent: "claude".into(),
                confirm: true,
            })
        );
        // A non-`confirm` 4th argument is a usage error, never a silent revert.
        assert!(matches!(
            plan_of(&["revert", "add-thing", "1.1", "claude", "now"], false).action,
            Action::Usage(_)
        ));
        assert!(matches!(
            plan_of(&["revert", "add-thing"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn commit_previews_without_confirm_and_applies_with_it() {
        // Scenario: Supervisado propone antes de cometer; Autónomo comete.
        assert_eq!(
            plan_of(
                &["commit", "add-thing", "2.1", "claude", "Add the thing"],
                false
            )
            .action,
            Action::Run(Command::Commit {
                change: "add-thing".into(),
                task: "2.1".into(),
                agent: "claude".into(),
                title: "Add the thing".into(),
                confirm: false,
            })
        );
        assert_eq!(
            plan_of(
                &[
                    "commit",
                    "add-thing",
                    "2.1",
                    "claude",
                    "Add the thing",
                    "confirm"
                ],
                false
            )
            .action,
            Action::Run(Command::Commit {
                change: "add-thing".into(),
                task: "2.1".into(),
                agent: "claude".into(),
                title: "Add the thing".into(),
                confirm: true,
            })
        );
        assert!(matches!(
            plan_of(&["commit", "add-thing", "2.1"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn propose_requires_an_idea() {
        assert!(matches!(
            plan_of(&["propose"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn propose_takes_idea_and_optional_root() {
        // Scenario: Sin la flag el comportamiento no cambia
        assert_eq!(
            plan_of(&["propose", "add auth"], false).action,
            Action::Run(Command::Propose {
                idea: "add auth".into(),
                project_root: None,
                agent: None,
            })
        );
        assert_eq!(
            plan_of(&["propose", "add auth", "/repo"], false).action,
            Action::Run(Command::Propose {
                idea: "add auth".into(),
                project_root: Some("/repo".into()),
                agent: None,
            })
        );
        assert_eq!(
            plan_of(&["explore", "how do we cache"], false).action,
            Action::Run(Command::Explore {
                topic: "how do we cache".into(),
                agent: None,
            })
        );
    }

    #[test]
    fn json_flag_is_captured_with_a_subcommand() {
        // Scenario: éxito en JSON (grammar half): the flag reaches the plan.
        let p = plan_of(&["--json", "status"], false);
        assert_eq!(p.action, Action::Run(Command::Status));
        assert_eq!(p.format, Format::Json);
    }

    // Scenario: Los subcomandos locales no tocan el daemon
    #[test]
    fn help_and_version_flags_and_subcommands() {
        // They resolve to actions that are answered in `dispatch` itself:
        // `Action::Help` and `Action::Version` never reach `run::execute`, which
        // is the only thing in this binary that opens a connection. The
        // guarantee is structural, which is why it is asserted here rather than
        // by watching a socket that was never dialed.
        for h in [&["help"][..], &["--help"][..], &["-h"][..]] {
            assert_eq!(plan(&args(h), false).action, Action::Help);
        }
        for v in [&["version"][..], &["--version"][..], &["-V"][..]] {
            assert_eq!(plan(&args(v), false).action, Action::Version);
        }
    }

    #[test]
    fn help_flag_wins_over_a_subcommand() {
        assert_eq!(plan_of(&["status", "--help"], false).action, Action::Help);
    }

    #[test]
    fn unknown_flag_is_usage_error() {
        assert!(matches!(
            plan_of(&["--nope"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn no_flag_grants_permissions() {
        // Scenario: Ninguna bandera nueva concede permisos
        //
        // The shortcuts other tools offer are usage errors here, wherever
        // they are written…
        for flag in [
            "--yes",
            "-y",
            "--allow",
            "--allow-all",
            "--approve",
            "--auto-approve",
            "--trust",
            "--no-confirm",
            "--unattended",
            "--skip-permissions",
            "--dangerously-skip-permissions",
        ] {
            for line in [
                vec!["session", "do it", flag],
                vec![flag, "session", "do it"],
                vec!["propose", "an idea", flag],
                vec!["implement", "a-change", "an-agent", flag],
            ] {
                match plan_of(&line, false).action {
                    Action::Usage(message) => assert!(message.contains(flag), "{message}"),
                    other => panic!("`{line:?}` must be a usage error, got {other:?}"),
                }
            }
        }
        // …and the grammar's flags are exactly these: adding one changes this
        // test, in front of whoever reviews it.
        assert_eq!(
            FLAGS,
            &[
                "--",
                "--json",
                "--yaml",
                "--no-color",
                "--help",
                "-h",
                "--version",
                "-V",
                "--exec",
                "--all",
                "--project",
                "--since",
                "--until",
                "--agent",
                "--mode",
                "--model",
                "--effort",
                "--forge-profile",
                "--forge-installation",
                "--branch",
                "--unique",
                "--option",
                "--remember",
                // Reading, never granting: it asks the daemon to keep telling
                // this terminal where sessions stand (estado-en-vivo design D8).
                "--follow",
                // Naming the machine to ask the mesh for. It names, it does not
                // grant: the gesture it goes into is printed, and only `--exec`
                // runs it (identidad-propia design D3).
                "--hostname",
                // `update` only: look without applying. It grants nothing and
                // ends no session (actualizar-desde-el-cliente design D8).
                "--check",
                // The answer to a question written into the command: `update`'s
                // (apply without asking), and the warning of the mode `full`
                // where no terminal can ask. Alone it grants nothing, and it is
                // refused wherever nothing asks (modo-sin-preguntas D3).
                "--yes",
                // `link`'s two (flota-en-arbol): the identifier to use, and
                // the query that creates nothing. Neither grants anything.
                "--id",
                "--dry-run",
                // `changes <session>` only: print the diff instead of the list.
                // It reads, and grants nothing (paneles-a-un-gesto D3).
                "--diff",
                // `log` and `watch`: the whole conversation, every stretch.
                // Reading only (conversacion-que-continua D2).
                "--thread",
                // `continue`: the most recent conversation, and what is done
                // with the hand-off report. They name and they send text;
                // none grants a permission (conversacion-que-continua D9).
                "--last",
                "--report",
                "--report-file",
                "--no-report",
            ]
        );
        // Every listed flag is one the grammar knows: none is refused.
        for flag in FLAGS {
            if let Action::Usage(message) = plan_of(&["status", flag], false).action {
                assert!(
                    !message.starts_with("unknown flag"),
                    "`{flag}` is listed yet refused: {message}"
                );
            }
        }
    }

    #[test]
    fn update_reads_check_or_yes_and_never_both() {
        assert_eq!(
            plan_of(&["update"], false).action,
            Action::Run(Command::Update {
                check: false,
                yes: false
            })
        );
        assert_eq!(
            plan_of(&["update", "--check"], false).action,
            Action::Run(Command::Update {
                check: true,
                yes: false
            })
        );
        assert_eq!(
            plan_of(&["--json", "update", "--yes"], false).action,
            Action::Run(Command::Update {
                check: false,
                yes: true
            })
        );
        for line in [
            &["update", "--check", "--yes"][..],
            &["update", "core"][..],
            &["update", "--all"][..],
        ] {
            assert!(
                matches!(plan_of(line, false).action, Action::Usage(_)),
                "`{line:?}` must be a usage error"
            );
        }
        // Elsewhere the two flags mean nothing and are refused.
        assert!(matches!(
            plan_of(&["status", "--yes"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn double_dash_ends_flag_parsing() {
        // After `--`, flag-looking tokens become positionals.
        assert_eq!(
            plan_of(&["propose", "--", "--weird-idea"], false).action,
            Action::Run(Command::Propose {
                idea: "--weird-idea".into(),
                project_root: None,
                agent: None,
            })
        );
    }

    #[test]
    fn a_session_selects_one_exact_forge_installation() {
        assert!(matches!(
            plan_of(&["session", "review", "--forge-installation", "abc"], false).action,
            Action::Run(Command::Session { forge_installation: Some(id), forge_profile: None, .. }) if id == "abc"
        ));
        assert!(matches!(
            plan_of(
                &[
                    "session",
                    "review",
                    "--forge-profile",
                    "standard",
                    "--forge-installation",
                    "abc"
                ],
                false
            )
            .action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn the_free_session_verb_takes_an_instruction_and_an_optional_root() {
        // Scenario: El arranque de sesión libre tiene su subcomando
        assert_eq!(
            plan_of(&["session", "look at the failing build"], false).action,
            Action::Run(Command::Session {
                forge_profile: None,
                forge_installation: None,
                instruction: "look at the failing build".into(),
                project_root: None,
                agent: None,
                mode: None,
                full: None,
                model: None,
                effort: None,
            })
        );
        assert_eq!(
            plan_of(&["session", "look at the failing build", "/repo"], false).action,
            Action::Run(Command::Session {
                forge_profile: None,
                forge_installation: None,
                instruction: "look at the failing build".into(),
                project_root: Some("/repo".into()),
                agent: None,
                mode: None,
                full: None,
                model: None,
                effort: None,
            })
        );
        // Without an instruction there is nothing to run: a usage error, never
        // a session started on a default prompt nobody wrote.
        assert!(matches!(
            plan_of(&["session"], false).action,
            Action::Usage(_)
        ));
        // And it does not collide with the daemon verb it sits next to, nor
        // with the listing verb one letter away.
        assert_eq!(plan_of(&["stop"], false).action, Action::Run(Command::Stop));
        assert_eq!(
            plan_of(&["sessions"], false).action,
            Action::Run(Command::Sessions {
                project_root: None,
                follow: false,
            })
        );
    }

    #[test]
    fn the_registry_verbs_read_their_discriminator_and_not_a_path() {
        // Scenario: Alta y baja de proyecto desde la CLI
        assert_eq!(
            plan_of(&["projects", "register", "/repo/Beta"], false).action,
            Action::Run(Command::ProjectRegister {
                path: "/repo/Beta".into()
            })
        );
        assert_eq!(
            plan_of(&["projects", "forget", "/repo/Beta"], false).action,
            Action::Run(Command::ProjectForget {
                path: "/repo/Beta".into()
            })
        );
        // The bare verb still lists, and a discriminator with no path is a
        // usage error rather than a path called `register`.
        assert_eq!(
            plan_of(&["projects"], false).action,
            Action::Run(Command::Projects)
        );
        assert!(matches!(
            plan_of(&["projects", "register"], false).action,
            Action::Usage(_)
        ));
        // The rules a repository brings (reglas-de-un-repositorio-ajeno).
        assert_eq!(
            plan_of(&["projects", "rules"], false).action,
            Action::Run(Command::ProjectRules { project_root: None })
        );
        assert_eq!(
            plan_of(&["projects", "rules", "/repo"], false).action,
            Action::Run(Command::ProjectRules {
                project_root: Some("/repo".into())
            })
        );
        assert_eq!(
            plan_of(&["projects", "accept", ".", "4f1c9a2e00c0ffee"], false).action,
            Action::Run(Command::ProjectAccept {
                project_root: ".".into(),
                fingerprint: "4f1c9a2e00c0ffee".into(),
                numbers: vec![],
            })
        );
        assert_eq!(
            plan_of(&["projects", "accept", ".", "4f1c", "1", "3"], false).action,
            Action::Run(Command::ProjectAccept {
                project_root: ".".into(),
                fingerprint: "4f1c".into(),
                numbers: vec![1, 3],
            })
        );
        assert_eq!(
            plan_of(&["projects", "withdraw", ".", "2"], false).action,
            Action::Run(Command::ProjectWithdraw {
                project_root: ".".into(),
                numbers: vec![2],
            })
        );
        for line in [
            &["projects", "accept", "."][..],
            &["projects", "accept", ".", "4f1c", "0"],
            &["projects", "accept", ".", "4f1c", "one"],
            &["projects", "withdraw", "."],
        ] {
            assert!(
                matches!(plan_of(line, false).action, Action::Usage(_)),
                "{line:?}"
            );
        }
        // The reason these hang off `projects` and not `project`: that verb
        // already takes a root, so `project register` would name a directory.
        assert_eq!(
            plan_of(&["project", "register"], false).action,
            Action::Run(Command::Project {
                project_root: Some("register".into())
            })
        );
    }

    #[test]
    fn the_agent_flag_reaches_the_session_verbs_verbatim() {
        // Scenario: Arranque con agente nombrado desde la CLI
        let expected = |agent: &str| {
            Action::Run(Command::Session {
                forge_profile: None,
                forge_installation: None,
                instruction: "ship it".into(),
                project_root: None,
                agent: Some(agent.to_string()),
                mode: None,
                full: None,
                model: None,
                effort: None,
            })
        };
        assert_eq!(
            plan_of(&["session", "ship it", "--agent", "Work-Sub"], false).action,
            expected("Work-Sub"),
            "the agent name travels with its capitals: a lowercased profile \
             name is a different profile, and on Linux a different binary"
        );
        assert_eq!(
            plan_of(&["propose", "add auth", "--agent", "Work-Sub"], false).action,
            Action::Run(Command::Propose {
                idea: "add auth".into(),
                project_root: None,
                agent: Some("Work-Sub".into()),
            })
        );
        assert_eq!(
            plan_of(&["explore", "caching", "--agent", "Work-Sub"], false).action,
            Action::Run(Command::Explore {
                topic: "caching".into(),
                agent: Some("Work-Sub".into()),
            })
        );
    }

    #[test]
    fn the_agent_flag_is_never_rejected_as_an_unknown_flag() {
        // Scenario: La flag no es rechazada por el parser global
        // The global parser is strict about flags it does not know, so an
        // advertised flag it rejected would be a promise the grammar breaks.
        // It is read wherever it is written — including ahead of the verb.
        for line in [
            &["session", "ship it", "--agent", "work"][..],
            &["session", "--agent", "work", "ship it"][..],
            &["--agent", "work", "session", "ship it"][..],
            &["session", "ship it", "/repo", "--agent", "work"][..],
        ] {
            let action = plan_of(line, false).action;
            assert!(
                matches!(action, Action::Run(Command::Session { .. })),
                "`--agent` must reach its subcommand from {line:?}, got {action:?}"
            );
        }
        // A missing value is refused rather than swallowing the next token.
        assert!(matches!(
            plan_of(&["session", "ship it", "--agent"], false).action,
            Action::Usage(_)
        ));
        // And where it means nothing it is refused, not ignored: a swallowed
        // flag would be a lie about which agent ran.
        assert!(matches!(
            plan_of(&["sessions", "--agent", "work"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn the_session_verbs_take_exactly_one_session_id() {
        for (verb, expected) in [
            (
                "watch",
                Command::Watch {
                    session: "s-1".into(),
                    thread: false,
                },
            ),
            (
                "log",
                Command::Log {
                    session: "s-1".into(),
                    thread: false,
                },
            ),
            (
                "cancel",
                Command::Cancel {
                    session: "s-1".into(),
                },
            ),
        ] {
            assert_eq!(
                plan_of(&[verb, "s-1"], false).action,
                Action::Run(expected),
                "`{verb} s-1`"
            );
            // No id, or two, is a usage error that names the grammar.
            for line in [vec![verb], vec![verb, "s-1", "s-2"]] {
                match plan_of(&line, false).action {
                    Action::Usage(message) => assert!(
                        message.contains(&format!("meltemi {verb} <session>")),
                        "{message}"
                    ),
                    other => panic!("`{line:?}` must be a usage error, got {other:?}"),
                }
            }
        }
        assert_eq!(
            plan_of(&["permissions"], false).action,
            Action::Run(Command::Permissions)
        );
        assert!(matches!(
            plan_of(&["permissions", "perm-1"], false).action,
            Action::Usage(_)
        ));
    }

    #[test]
    fn approve_and_deny_take_one_request_and_an_optional_option_anywhere() {
        assert_eq!(
            plan_of(&["approve", "perm-3"], false).action,
            Action::Run(Command::Approve {
                request: "perm-3".into(),
                option: None,
                remember: None,
            })
        );
        // `--option` is read wherever it is written, and its value verbatim.
        for line in [
            &["approve", "perm-3", "--option", "Allow-Always"][..],
            &["approve", "--option", "Allow-Always", "perm-3"][..],
            &["--option", "Allow-Always", "approve", "perm-3"][..],
        ] {
            assert_eq!(
                plan_of(line, false).action,
                Action::Run(Command::Approve {
                    request: "perm-3".into(),
                    option: Some("Allow-Always".into()),
                    remember: None,
                }),
                "{line:?}"
            );
        }
        assert_eq!(
            plan_of(&["--json", "deny", "perm-4", "--option", "reject"], false).action,
            Action::Run(Command::Deny {
                request: "perm-4".into(),
                option: Some("reject".into()),
            })
        );
        // No request id is a usage error that says where the ids are.
        match plan_of(&["deny"], false).action {
            Action::Usage(message) => assert!(message.contains("meltemi permissions"), "{message}"),
            other => panic!("a missing id must be a usage error, got {other:?}"),
        }
        // A missing or empty option value is refused rather than carried.
        for line in [
            &["approve", "perm-3", "--option"][..],
            &["approve", "perm-3", "--option", " "][..],
            &["approve", "perm-3", "--option", "--json"][..],
        ] {
            match plan_of(line, false).action {
                Action::Usage(message) => assert!(message.contains("`--option`"), "{message}"),
                other => panic!("`{line:?}` must be a usage error, got {other:?}"),
            }
        }
        // Where it decides nothing, the flag is refused, never swallowed.
        for line in [
            &["status", "--option", "allow"][..],
            &["watch", "s-1", "--option", "allow"][..],
            &["session", "go", "--option", "allow"][..],
        ] {
            match plan_of(line, false).action {
                Action::Usage(message) => assert!(
                    message.contains("`--option` applies to `approve` and `deny`"),
                    "{message}"
                ),
                other => panic!("`{line:?}` must be a usage error, got {other:?}"),
            }
        }
    }

    #[test]
    fn two_request_ids_are_refused_before_anything_is_decided() {
        // Scenario: Dos ids se rehúsan sin decidir ninguno
        // The grammar refuses the line before a connection exists, so nothing
        // can have been decided; and the refusal says where granting without
        // being asked is written.
        for verb in ["approve", "deny"] {
            for line in [
                vec![verb, "perm-1", "perm-2"],
                vec![verb, "perm-1", "perm-2", "perm-3", "--option", "allow"],
            ] {
                match plan_of(&line, false).action {
                    Action::Usage(message) => {
                        assert!(message.contains("one request at a time"), "{message}");
                        assert!(message.contains("never in bulk"), "{message}");
                        assert!(message.contains("permissions.toml"), "{message}");
                    }
                    other => panic!("`{line:?}` must be a usage error, got {other:?}"),
                }
            }
        }
        // And no flag decides in bulk: the grammar has none to offer. `--yes`
        // exists for `update` alone, and a decision refuses it like any other
        // extra word.
        assert!(!FLAGS.contains(&"--all-requests"));
        for line in [&["approve", "--yes"][..], &["deny", "perm-1", "--yes"][..]] {
            assert!(
                matches!(plan_of(line, false).action, Action::Usage(_)),
                "`{line:?}` must not plan a decision"
            );
        }
        match plan_of(&["approve", "--all"], false).action {
            Action::Usage(message) => assert!(message.contains("never in bulk"), "{message}"),
            other => panic!("`approve --all` must not plan a decision, got {other:?}"),
        }
    }
}
