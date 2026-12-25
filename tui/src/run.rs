// SPDX-License-Identifier: Apache-2.0

//! Command execution and the command↔RPC mapping (design D5).
//!
//! Every RPC-backed subcommand reuses the daemon's on-demand bootstrap and the
//! JSON-RPC peer, sends `initialize` first, then its method. Connection failure
//! maps to [`ExitCode::Unreachable`]; a contract/RPC error maps to
//! [`ExitCode::Contract`]. The endpoint is injected so the mapping is testable
//! against an ephemeral in-process daemon.

use std::sync::Arc;
use std::time::Duration;

use serde_json::json;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use meltemi_client::bootstrap;
use meltemi_client::rpc::Peer;
use meltemi_proto::{
    AutonomyMode, AutonomyUntil, PermissionForgetParams, PermissionRuleScope,
    PermissionRulesParams, PermissionRulesResult, SessionSetAutonomyParams,
    SessionSetAutonomyResult,
};
use meltemi_proto::{
    ChangeLandParams, ChangeLandResult, ChangeListParams, ChangeListResult, ChangeShowParams,
    ChangeShowResult, ChangeWorkspaceParams, ChangeWorkspaceResult, SddValidateParams,
    SddValidateResult, SpecListParams, SpecListResult, SpecShowParams, SpecShowResult,
};
use meltemi_proto::{
    CheckpointListParams, CheckpointListResult, CheckpointRevertParams, CheckpointRevertResult,
    CommitTaskParams, CommitTaskResult, SddArchiveParams, SddArchiveResult, SddImplementParams,
    SddImplementResult, SddVerifyParams, SddVerifyResult,
};
use meltemi_proto::{
    ContextProjectParams, ContextProjectResult, FleetListParams, FleetListResult, InitializeParams,
    PROTOCOL_VERSION, PeerInfo, ProposeParams, ProposeResult, SessionListParams, SessionListResult,
    StatusResult, WorktreeAssignParams, WorktreeAssignResult, WorktreeDiffParams,
    WorktreeDiffResult, WorktreeListParams, WorktreeListResult, WorktreeTask, methods,
};
use meltemi_proto::{ConversationInfo, ConversationListParams, ConversationListResult};
use meltemi_proto::{
    EditLogDestination, TreeEditState, WorktreeApplyEditParams, WorktreeApplyEditResult,
    WorktreeDispatchParams, WorktreeDispatchResult,
};

use crate::approver::{Approver, Asked, clean};
use crate::cli::{Command, FullAsk};
use crate::decide::{NotWaiting, Verdict};
use crate::format::{Paint, paint};
use crate::full;
use crate::output::{CliError, Outcome};

/// Executes an RPC-backed subcommand against the daemon at `endpoint`.
/// Runs one command. `painting` is whether the human rendering may carry
/// colour — decided once, from the format, the flag, the environment and the
/// terminal (`crate::format::paints`), and passed down because the human text
/// is composed here (salida-que-se-lee D5).
pub async fn execute(
    command: Command,
    endpoint: &str,
    painting: bool,
) -> Result<Outcome, CliError> {
    match command {
        Command::Status => status(endpoint).await,
        Command::Propose {
            idea,
            project_root,
            agent,
        } => propose(idea, project_root, agent, endpoint).await,
        Command::Session {
            forge_profile,
            forge_installation,
            instruction,
            project_root,
            agent,
            mode,
            full,
            model,
            effort,
        } => {
            // The yes `full` takes comes before anything is asked of the
            // daemon: a session nobody confirmed is not started and then
            // taken back, it is never started.
            let nothing = "no session was started";
            let declared = match full {
                None => None,
                Some(ask) => {
                    match declare(ask, &full::Facts::default(), &approver(), nothing).await? {
                        Declared::Yes(until) => Some(until),
                        Declared::No => return Ok(not_confirmed(nothing, None)),
                    }
                }
            };
            session(
                meltemi_proto::SessionStartParams {
                    forge_profile,
                    forge_installation,
                    forge_drawing: None,
                    instruction,
                    project_root: cwd_or(project_root)?,
                    agent,
                    mode,
                    until: declared,
                    acknowledged: declared.is_some(),
                    model,
                    effort,
                    detach: false,
                },
                endpoint,
            )
            .await
        }
        Command::Forge { method, mut params } => {
            if method == methods::FORGE_PROFILES && params.get("projectRoot").is_none() {
                params["projectRoot"] = json!(cwd_or(None)?);
            }
            let (peer, background) = connect_and_init(endpoint).await?;
            let response = peer.request(method, &params).await;
            background.finish(&peer).await;
            let value = response.map_err(CliError::from_rpc)?;
            Ok(Outcome {
                human: serde_json::to_string_pretty(&value).map_err(CliError::internal)?,
                json: value,
            })
        }
        Command::Fleet => fleet(endpoint).await,
        Command::Link {
            agent,
            name,
            id,
            dry_run,
        } => link(agent, name, id, dry_run, endpoint).await,
        Command::Rename { id, name } => rename(id, name, endpoint).await,
        Command::Unlink { name } => unlink(name, endpoint).await,
        Command::Project { project_root } => project(project_root, endpoint).await,
        // `--follow` never reaches here: the dispatcher runs the streams where
        // the process's own writer lives (see `Command::Watch`).
        Command::Sessions {
            project_root,
            follow: _,
        } => sessions(project_root, endpoint).await,
        Command::Explore { topic, agent } => {
            sdd_verb(endpoint, methods::SDD_EXPLORE, topic, None, agent).await
        }
        Command::Plan { change } => {
            sdd_verb(
                endpoint,
                methods::SDD_PLAN,
                String::new(),
                Some(change),
                None,
            )
            .await
        }
        Command::Constitution { topic } => {
            sdd_verb(endpoint, methods::SDD_CONSTITUTION, topic, None, None).await
        }
        Command::Review { change } => review(change, endpoint).await,
        Command::Worktrees { project_root } => worktrees(project_root, endpoint).await,
        Command::Assign {
            change,
            task,
            agents,
            project_root,
        } => assign(change, task, agents, project_root, endpoint).await,
        Command::Race {
            change,
            task,
            project_root,
        } => race(change, task, project_root, endpoint).await,
        Command::Dispatch {
            change,
            task,
            agent,
            project_root,
        } => dispatch(change, task, agent, project_root, endpoint).await,
        Command::ApplyEdit {
            file,
            target,
            confirm,
        } => apply_edit(file, target, confirm, endpoint).await,
        Command::Checkpoints { change } => checkpoints(change, endpoint).await,
        Command::Revert {
            change,
            task,
            agent,
            confirm,
        } => revert(change, task, agent, confirm, endpoint).await,
        Command::Commit {
            change,
            task,
            agent,
            title,
            confirm,
        } => commit(change, task, agent, title, confirm, endpoint).await,
        Command::Verify { change } => verify(change, endpoint).await,
        Command::Archive { change, confirm } => archive(change, confirm, endpoint).await,
        Command::Implement {
            change,
            agent,
            plan_only,
        } => implement(change, agent, plan_only, endpoint).await,
        Command::Projects => projects(endpoint).await,
        Command::ProjectRegister { path } => project_register(path, endpoint).await,
        Command::ProjectForget { path } => project_forget(path, endpoint).await,
        Command::ProjectRules { project_root } => project_rules(project_root, endpoint).await,
        Command::ProjectAccept {
            project_root,
            fingerprint,
            numbers,
        } => project_accept(project_root, fingerprint, numbers, endpoint).await,
        Command::ProjectWithdraw {
            project_root,
            numbers,
        } => project_withdraw(project_root, numbers, endpoint).await,
        Command::Usage {
            project_root,
            granularity,
            since,
            until,
        } => usage(project_root, granularity, since, until, endpoint).await,
        Command::Changes => changes(endpoint, painting).await,
        Command::Show { change } => show(change, endpoint).await,
        Command::Workspace {
            change,
            branch,
            unique,
        } => workspace(change, branch, unique, endpoint).await,
        Command::Land {
            change,
            branch,
            confirm,
        } => land(change, branch, confirm, endpoint).await,
        Command::Specs { capability } => specs(capability, endpoint, painting).await,
        Command::Validate { change } => validate(change, endpoint).await,
        Command::Direct {
            session,
            instruction,
            project_root,
        } => direct(session, instruction, project_root, endpoint).await,
        Command::Conversations { project_root } => conversations(project_root, endpoint).await,
        Command::Continue {
            conversation,
            instruction,
            mode,
            report,
        } => continue_conversation(conversation, instruction, mode, report, endpoint).await,
        Command::Autonomy {
            session,
            mode,
            full,
        } => autonomy(session, mode, full, endpoint).await,
        Command::Rules { session } => rules(session, endpoint).await,
        Command::Forget { session, rule } => forget(session, rule, endpoint).await,
        Command::SetOption {
            session,
            option,
            value,
        } => set_option(session, option, value, endpoint).await,
        Command::Harness { agent } => harness(agent, endpoint).await,
        // `machines` is a local reader: it never touches the daemon.
        Command::Machines => machines(endpoint),
        Command::Identity => identity(endpoint).await,
        Command::IdentityLink { hostname, exec } => identity_link(hostname, exec, endpoint).await,
        // `tunnel` is a local formatter: it never touches the daemon.
        Command::Tunnel { target, exec } => tunnel(target, exec),
        // The bridge writes the daemon's bytes to the process's own locked
        // stdout, so the dispatcher handles it where that writer lives.
        Command::Bridge => Err(CliError::internal(
            "`bridge` is dispatched with the process writer, not through `execute`",
        )),
        Command::Stop => stop(endpoint).await,
        // `doctor` asks the daemon without the start-on-demand every other
        // verb goes through: a diagnosis that starts a daemon changes what it
        // diagnoses (meltemi-doctor design D2).
        Command::Doctor => doctor(endpoint, painting).await,
        // Local: it asks the public releases, never the daemon, except to name
        // the sessions a core replacement would end.
        Command::Update { check, yes } => crate::update::run(check, yes).await,
        // The streams write each record to the process's own stdout as it
        // arrives, so the dispatcher runs them where that writer lives.
        Command::Watch { .. } | Command::Log { .. } => Err(CliError::internal(
            "`watch` and `log` are dispatched with the process writer, not through `execute`",
        )),
        // Its notes go to stderr, which only the dispatcher holds.
        Command::SessionChanges { .. } => Err(CliError::internal(
            "`changes <session>` is dispatched with the process writers, not through `execute`",
        )),
        Command::Permissions => permissions(endpoint).await,
        Command::Approve {
            request,
            option,
            remember,
        } => decide(Verdict::Approve, request, option, remember, endpoint).await,
        Command::Deny { request, option } => {
            decide(Verdict::Deny, request, option, None, endpoint).await
        }
        Command::Cancel { session } => cancel(session, endpoint).await,
        // Reserved subcommands are handled by the dispatcher before reaching
        // here; this arm keeps `execute` total.
        Command::Reserved(name) => Err(CliError::internal(format!(
            "reserved subcommand `{name}` is not executable"
        ))),
    }
}

tokio::task_local! {
    /// The approver of the command running. Set by [`execute_with`]; absent,
    /// requests are refused.
    static APPROVAL: Approver;
}

/// Runs one command, answering the permission requests its sessions raise
/// with `approver`. [`execute`] is this with the approver that refuses
/// everything: nothing in the library waits for a key on its own.
pub async fn execute_with(
    command: Command,
    endpoint: &str,
    painting: bool,
    approver: Approver,
) -> Result<Outcome, CliError> {
    APPROVAL
        .scope(approver, execute(command, endpoint, painting))
        .await
}

/// The handler of what the daemon sends a command unasked — its permission
/// requests above all — and the signal that tells it the command is ending.
struct Background {
    task: JoinHandle<()>,
    closing: Arc<Notify>,
}

/// How long a command waits for its handler to finish what already arrived.
const FINISH_GRACE: Duration = Duration::from_secs(3);

impl Background {
    /// Ends a command's connection without abandoning its approver: the
    /// handler finishes what already arrived — retiring an open question with
    /// its reason, leaving raw mode — and only then does the connection close
    /// (aprobador-en-el-cli design D12). The wait is bounded; past it the
    /// handler is aborted, and the dispatcher's settling restores the terminal.
    async fn finish(self, peer: &Peer) {
        self.closing.notify_one();
        let abort = self.task.abort_handle();
        if tokio::time::timeout(FINISH_GRACE, self.task).await.is_err() {
            abort.abort();
        }
        peer.close();
    }
}

/// The approver of the command running, or the one that refuses everything.
fn approver() -> Approver {
    APPROVAL
        .try_with(Approver::clone)
        .unwrap_or_else(|_| Approver::deny())
}

/// A person's answer to the warning of the mode `full`, or the `--yes` that
/// stands for it where no terminal can ask (modo-sin-preguntas D3).
enum Declared {
    /// Yes: the request may carry the declaration, with this reach.
    Yes(AutonomyUntil),
    /// No, by any key that is not `y`: nothing is asked of the daemon.
    No,
}

/// Gets the yes the mode `full` takes before it is asked of the daemon.
///
/// `--yes` is that yes, written by whoever wrote the command. Without it the
/// warning is printed and a person answers, and only `y` turns the mode on.
/// `kept` says what stays as it was, for the refusal.
///
/// # Errors
///
/// [`CliError::unconfirmed`] when there is no terminal to ask in and nobody
/// wrote `--yes`: the mode never arrives without somebody having said so in
/// this very command.
async fn declare(
    ask: FullAsk,
    facts: &full::Facts,
    approver: &Approver,
    kept: &str,
) -> Result<Declared, CliError> {
    if ask.yes {
        return Ok(Declared::Yes(ask.until));
    }
    let now = Some(crate::shell::pulse::now_secs());
    let question = format!(
        "{}\n  y turns it on   Enter or any other key keeps things as they are",
        full::cli_warning(facts, ask.until, now)
    );
    match approver.ask_yes(&question).await {
        Asked::Yes => Ok(Declared::Yes(ask.until)),
        Asked::No | Asked::Stopped => Ok(Declared::No),
        Asked::NoTerminal => Err(unconfirmed(kept)),
    }
}

/// The refusal of `full` asked for where nobody can answer its warning and
/// nobody wrote the answer: it names the flag, and says nothing changed.
fn unconfirmed(kept: &str) -> CliError {
    CliError::unconfirmed(format!(
        "the mode `full` stops asking, and there is no terminal here to confirm it in: add \
         `--yes` to say it was meant — {kept}"
    ))
}

/// What a command answers when a person said no to the warning: nothing was
/// asked of the daemon. `held` is the field every verb's exit follows (`13`),
/// as when an update is not confirmed.
fn not_confirmed(kept: &str, session: Option<&str>) -> Outcome {
    let mut answer = json!({ "held": true });
    if let Some(session) = session {
        answer["sessionId"] = json!(session);
    }
    Outcome {
        human: format!("not confirmed: {kept}"),
        json: answer,
    }
}

/// Connects (starting the daemon on demand), spawns the handler for
/// daemon-initiated traffic — the command's approver — and performs the
/// mandatory `initialize`.
async fn connect_and_init(endpoint: &str) -> Result<(Peer, Background), CliError> {
    let stream = bootstrap::connect_or_start(endpoint)
        .await
        .map_err(CliError::unreachable)?;
    let (peer, incoming) = Peer::start(stream);
    let approver = approver();
    let closing = Arc::new(Notify::new());
    let task = tokio::spawn({
        let peer = peer.clone();
        let closing = Arc::clone(&closing);
        async move { approver.serve(peer, incoming, closing).await }
    });
    let background = Background { task, closing };
    initialize(&peer).await?;
    Ok((peer, background))
}

/// Connects (starting the daemon on demand) and performs `initialize`, leaving
/// everything the daemon sends unasked to the caller: a stream reads it itself
/// (verbos-del-agent-boss). The receiver must be held while the connection is
/// used — dropping it stops the connection's reader.
pub(crate) async fn connect_reading(
    endpoint: &str,
) -> Result<
    (
        Peer,
        tokio::sync::mpsc::UnboundedReceiver<meltemi_client::rpc::Incoming>,
    ),
    CliError,
> {
    let stream = bootstrap::connect_or_start(endpoint)
        .await
        .map_err(CliError::unreachable)?;
    let (peer, incoming) = Peer::start(stream);
    initialize(&peer).await?;
    Ok((peer, incoming))
}

/// The mandatory first request of every connection.
async fn initialize(peer: &Peer) -> Result<(), CliError> {
    peer.request(
        methods::INITIALIZE,
        &InitializeParams {
            protocol_version: PROTOCOL_VERSION,
            client: PeerInfo {
                name: "meltemi".into(),
                version: env!("CARGO_PKG_VERSION").into(),
            },
        },
    )
    .await
    .map_err(CliError::contract)?;
    Ok(())
}

async fn status(endpoint: &str) -> Result<Outcome, CliError> {
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer.request(methods::STATUS, &json!({})).await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let status: StatusResult = serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_status(&status),
        json: value,
    })
}

async fn propose(
    idea: String,
    project_root: Option<String>,
    agent: Option<String>,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let project_root = match project_root {
        Some(root) => root,
        None => std::env::current_dir()
            .map_err(CliError::internal)?
            .display()
            .to_string(),
    };

    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::PROPOSE,
            &ProposeParams {
                idea,
                project_root,
                agent,
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::from_rpc)?;
    let result: ProposeResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_propose(&result),
        json: value,
    })
}

/// `session`: start a free session on a project (`session/start`). No change,
/// no task, no specification and no gate — and nothing of the government
/// relaxed to get there. The call blocks until the turn ends, like every one of
/// its siblings, so what comes back is final: the session's id, how the turn
/// ended, how many permissions were denied, and the restore point or the reason
/// there is none.
async fn session(
    params: meltemi_proto::SessionStartParams,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer.request(methods::SESSION_START, &params).await;
    background.finish(&peer).await;

    let mut value = response.map_err(CliError::from_rpc)?;
    let result: meltemi_proto::SessionStartResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    let mut human = render_session(&result);
    // A session started with no questions says so, and until when: the
    // daemon's answer does not repeat what the request declared.
    if let (Some(mode), Some(until), Some(answer)) =
        (params.mode, params.until, value.as_object_mut())
    {
        human.push_str(&format!(
            "\nautonomy: {} {}",
            mode.as_str(),
            full::cli_reach(until)
        ));
        answer.entry("mode").or_insert_with(|| json!(mode));
        answer.entry("until").or_insert_with(|| json!(until));
    }
    Ok(Outcome { human, json: value })
}

/// Human rendering of a free session: the id first (it is what every other verb
/// takes as an argument), the turn's outcome, and the restore point — or its
/// absence with the remedy that fits the cause, never the other cause's.
fn render_session(result: &meltemi_proto::SessionStartResult) -> String {
    use meltemi_proto::CheckpointUnavailable;
    // A status is printed only when there is one. The CLI never detaches, so in
    // practice this is always the reassuring branch; the other exists so that a
    // result without a status prints "started" rather than a word invented for
    // a turn that has not happened (sesion-que-espera design D3).
    let mut out = format!(
        "session {} [{}]\n{}",
        result.session_id,
        result
            .status
            .map_or_else(|| "started".to_string(), status_word),
        result.agent_command.join(" ")
    );
    // What governed, whichever way it reached the agent — and nothing when
    // nothing was declared (modelo-por-opcion-anunciada D6).
    if let Some(line) = crate::lever::governed_line(
        result.model.as_deref(),
        result.effort.as_deref(),
        crate::shell::messages::Lang::En,
    ) {
        out.push_str(&format!("\n{line}"));
    }
    match (&result.checkpoint_ref, result.checkpoint_unavailable) {
        (Some(git_ref), _) => out.push_str(&format!("\nrestore point: {git_ref}")),
        (None, cause) => {
            let word = match cause {
                Some(CheckpointUnavailable::NotAGitRepo) => "this root is not a git repository",
                Some(CheckpointUnavailable::NoHistory) => "this repository has no history yet",
                None => "the daemon reported none",
            };
            out.push_str(&format!("\nno restore point: {word}"));
            if let Some(remedy) = &result.checkpoint_remedy {
                out.push_str(&format!("\n  remedy: {remedy}"));
            }
        }
    }
    if result.denied_permissions > 0 {
        out.push_str(&format!(
            "\nwarning: {} permission request(s) denied — the work may be incomplete",
            result.denied_permissions
        ));
    }
    out
}

/// `link`: add a configuration to a catalog agent (`subscription/link`) and
/// print how to sign in to it — the one thing the person must run. The name
/// travels as it was written; the daemon derives the identifier, or takes the
/// one `--id` fixes. With `--dry-run` the daemon is asked and nothing exists
/// afterwards.
async fn link(
    agent: String,
    name: String,
    id: Option<String>,
    dry_run: bool,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let mut params = json!({ "agent": agent, "label": name });
    if dry_run {
        params["dryRun"] = json!(true);
    }
    let (peer, background) = connect_and_init(endpoint).await?;
    // A daemon that predates the query ignores `dryRun`, and with an
    // identifier in hand it would take the request for a link and create it.
    // So the identifier is only sent to a daemon that has already answered
    // the query without one — which an older daemon refuses as malformed.
    let mut response = match (&id, dry_run) {
        (Some(_), true) => match peer.request(methods::SUBSCRIPTION_LINK, &params).await {
            Err(error) if error.code == meltemi_client::rpc::codes::INVALID_PARAMS => {
                background.finish(&peer).await;
                return Err(CliError::contract(
                    "this daemon predates `--dry-run` and would have created the configuration, \
                     so the identifier was not sent. Update it, restart it with `meltemi stop`, \
                     and try again",
                ));
            }
            _ => None,
        },
        _ => None,
    };
    if response.is_none() {
        if let Some(id) = &id {
            params["name"] = json!(id);
        }
        response = Some(peer.request(methods::SUBSCRIPTION_LINK, &params).await);
    }
    background.finish(&peer).await;

    let value = response
        .expect("the request was sent")
        .map_err(CliError::contract)?;
    let id = value["profile"].as_str().unwrap_or("?");
    let named = format!(
        "\"{}\" ({id}) for {}",
        value["label"].as_str().unwrap_or(id),
        value["agent"].as_str().unwrap_or("?"),
    );
    let reuses = value["reusesContextDir"].as_bool() == Some(true);
    let human = if dry_run {
        format!(
            "would create {named} — nothing was created{}",
            if reuses {
                "\nit would reuse the folder left by an earlier configuration, with the session it had"
            } else {
                ""
            }
        )
    } else {
        let gesture = &value["gesture"];
        format!(
            "created {named}{}
sign in to it once, then it is ready:
  PowerShell: {}
  POSIX:      {}",
            if reuses {
                "\nit reuses the folder left by an earlier configuration, with the session it had"
            } else {
                ""
            },
            gesture["powershell"].as_str().unwrap_or("?"),
            gesture["posix"].as_str().unwrap_or("?"),
        )
    };
    Ok(Outcome { human, json: value })
}

/// `rename`: give a configuration another name (`subscription/rename`). The
/// identifier, and the folder its CLI signed in to, do not change.
async fn rename(id: String, name: String, endpoint: &str) -> Result<Outcome, CliError> {
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::SUBSCRIPTION_RENAME,
            &json!({ "name": id, "label": name }),
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let human = format!(
        "renamed {} to \"{}\" — its identifier and its folder do not change",
        value["profile"].as_str().unwrap_or("?"),
        value["label"].as_str().unwrap_or("?"),
    );
    Ok(Outcome { human, json: value })
}

/// `unlink`: remove a configuration (`subscription/unlink`). The folder its
/// CLI signed in to is never deleted, and the output says where it stays.
async fn unlink(name: String, endpoint: &str) -> Result<Outcome, CliError> {
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(methods::SUBSCRIPTION_UNLINK, &json!({ "name": name }))
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let human = format!(
        "removed `{}` — the folder its CLI signed in to stays at {} (not deleted; remove it yourself if you mean to)",
        value["profile"].as_str().unwrap_or("?"),
        value["contextDir"].as_str().unwrap_or("?"),
    );
    Ok(Outcome { human, json: value })
}

async fn fleet(endpoint: &str) -> Result<Outcome, CliError> {
    // The current directory names the project whose config marks the
    // configured agent (same default as `propose`).
    let project_root = std::env::current_dir()
        .ok()
        .map(|root| root.display().to_string());

    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(methods::FLEET_LIST, &FleetListParams { project_root })
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: FleetListResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_fleet(&result),
        json: value,
    })
}

async fn project(project_root: Option<String>, endpoint: &str) -> Result<Outcome, CliError> {
    let project_root = match project_root {
        Some(root) => root,
        None => std::env::current_dir()
            .map_err(CliError::internal)?
            .display()
            .to_string(),
    };

    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::CONTEXT_PROJECT,
            &ContextProjectParams {
                project_root,
                // The scriptable surface consents to nothing implicitly: writing
                // into an agent's own configuration is a decision, and a flag
                // nobody typed is not one.
                consent_user_scope: Vec::new(),
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: ContextProjectResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_project(&result),
        json: value,
    })
}

async fn sessions(project_root: Option<String>, endpoint: &str) -> Result<Outcome, CliError> {
    let project_root = match project_root {
        Some(root) => Some(root),
        None => std::env::current_dir()
            .ok()
            .map(|root| root.display().to_string()),
    };

    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::SESSION_LIST,
            &SessionListParams {
                project_root,
                ..SessionListParams::default()
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: SessionListResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_sessions(&result),
        json: value,
    })
}

/// Drives an SDD verb (`explore`/`plan`/`constitution`) using the current
/// directory as the project root. Gates are reported, never awaited.
async fn sdd_verb(
    endpoint: &str,
    method: &str,
    topic: String,
    change: Option<String>,
    agent: Option<String>,
) -> Result<Outcome, CliError> {
    let project_root = std::env::current_dir()
        .map_err(CliError::internal)?
        .display()
        .to_string();
    let mut params = match &change {
        Some(change) => json!({ "projectRoot": project_root, "changeName": change }),
        None => json!({ "projectRoot": project_root, "topic": topic }),
    };
    // Additive: absent behaves exactly as it did before the field existed, so
    // the verbs that take no agent send no key at all.
    if let Some(agent) = agent {
        params["agent"] = serde_json::Value::String(agent);
    }

    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer.request(method, &params).await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::from_rpc)?;
    let phase = value["phase"].as_str().unwrap_or("done");
    let mut human = format!("sdd: {phase}");
    if let Some(artifact) = value["artifact"].as_str() {
        human.push_str(&format!(" — artifact `{artifact}`"));
    }
    if let Some(hint) = value["gateHint"].as_str() {
        human.push_str(&format!("\n{hint}"));
    }
    if let Some(diags) = value["diagnostics"].as_array() {
        for d in diags {
            if let Some(d) = d.as_str() {
                human.push_str(&format!("\n  diagnostic: {d}"));
            }
        }
    }
    Ok(Outcome { human, json: value })
}

/// Reports the review checklist of a change (scriptable; `--json` emits the
/// items and their states, never awaiting interactive input).
async fn review(change: String, endpoint: &str) -> Result<Outcome, CliError> {
    let project_root = std::env::current_dir()
        .map_err(CliError::internal)?
        .display()
        .to_string();
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::SDD_REVIEW,
            &json!({ "projectRoot": project_root, "changeName": change }),
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    use std::fmt::Write;
    let mut human = format!(
        "review `{change}` — {} pending, {}",
        value["pending"].as_u64().unwrap_or(0),
        if value["canClose"].as_bool().unwrap_or(false) {
            "closable"
        } else {
            "not closable (decide all items)"
        }
    );
    if let Some(items) = value["items"].as_array() {
        for item in items {
            let _ = write!(
                human,
                "\n  [{}] {}/{}",
                item["state"].as_str().unwrap_or("?"),
                item["capability"].as_str().unwrap_or(""),
                item["requirement"].as_str().unwrap_or("")
            );
        }
    }
    Ok(Outcome { human, json: value })
}

/// Resolves an optional project root to the current directory.
fn cwd_or(project_root: Option<String>) -> Result<String, CliError> {
    match project_root {
        Some(root) => Ok(root),
        None => Ok(std::env::current_dir()
            .map_err(CliError::internal)?
            .display()
            .to_string()),
    }
}

async fn worktrees(project_root: Option<String>, endpoint: &str) -> Result<Outcome, CliError> {
    let project_root = cwd_or(project_root)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(methods::WORKTREE_LIST, &WorktreeListParams { project_root })
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: WorktreeListResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_worktrees(&result),
        json: value,
    })
}

async fn assign(
    change: String,
    task: String,
    agents: Vec<String>,
    project_root: Option<String>,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let project_root = cwd_or(project_root)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::WORKTREE_ASSIGN,
            &WorktreeAssignParams {
                project_root,
                tasks: vec![WorktreeTask {
                    change,
                    task,
                    agents,
                    files: Vec::new(),
                }],
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: WorktreeAssignResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_assign(&result),
        json: value,
    })
}

async fn race(
    change: String,
    task: String,
    project_root: Option<String>,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let project_root = cwd_or(project_root)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::WORKTREE_DIFF,
            &WorktreeDiffParams {
                project_root,
                change,
                task,
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: WorktreeDiffResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_race(&result),
        json: value,
    })
}

async fn checkpoints(change: Option<String>, endpoint: &str) -> Result<Outcome, CliError> {
    let project_root = cwd_or(None)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::CHECKPOINT_LIST,
            &CheckpointListParams {
                project_root,
                change,
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: CheckpointListResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_checkpoints(&result),
        json: value,
    })
}

async fn revert(
    change: String,
    task: String,
    agent: String,
    confirm: bool,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let project_root = cwd_or(None)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::CHECKPOINT_REVERT,
            &CheckpointRevertParams {
                project_root,
                change,
                task,
                agent,
                confirm,
            },
        )
        .await;
    background.finish(&peer).await;

    match response {
        Ok(value) => {
            let result: CheckpointRevertResult =
                serde_json::from_value(value.clone()).map_err(CliError::internal)?;
            Ok(Outcome {
                human: render_revert(&result),
                json: value,
            })
        }
        // Without `confirm`, the daemon refuses with the honest scope. That is
        // the preview, not a failure: render it and exit successfully.
        Err(err) if !confirm && err.code == meltemi_proto::error_codes::WORKTREE_REFUSED => {
            let detail = err
                .data
                .as_ref()
                .and_then(|d| d["detail"].as_str())
                .unwrap_or(&err.message)
                .to_string();
            Ok(Outcome {
                human: format!(
                    "preview (nothing reverted) — {detail}\nRe-run with a trailing `confirm` to revert."
                ),
                json: json!({ "preview": true, "detail": detail }),
            })
        }
        Err(err) => Err(CliError::contract(err)),
    }
}

async fn commit(
    change: String,
    task: String,
    agent: String,
    title: String,
    confirm: bool,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let project_root = cwd_or(None)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::COMMIT_TASK,
            &CommitTaskParams {
                project_root,
                change,
                task,
                agent,
                title,
                body: None,
                requirements: Vec::new(),
                declared_files: Vec::new(),
                confirm,
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: CommitTaskResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_commit(&result),
        json: value,
    })
}

async fn verify(change: String, endpoint: &str) -> Result<Outcome, CliError> {
    let project_root = cwd_or(None)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::SDD_VERIFY,
            &SddVerifyParams {
                project_root,
                change,
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: SddVerifyResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_verify(&result),
        json: value,
    })
}

async fn archive(change: String, confirm: bool, endpoint: &str) -> Result<Outcome, CliError> {
    let project_root = cwd_or(None)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::SDD_ARCHIVE,
            &SddArchiveParams {
                project_root,
                change,
                confirm,
                exceptions: Vec::new(),
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: SddArchiveResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_archive(&result),
        json: value,
    })
}

async fn implement(
    change: String,
    agent: String,
    plan_only: bool,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let project_root = cwd_or(None)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::SDD_IMPLEMENT,
            &SddImplementParams {
                project_root,
                change,
                agent,
                plan_only,
                autonomous: false,
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::from_rpc)?;
    let result: SddImplementResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_implement(&result),
        json: value,
    })
}

async fn dispatch(
    change: String,
    task: String,
    agent: String,
    project_root: Option<String>,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let project_root = cwd_or(project_root)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::WORKTREE_DISPATCH,
            &WorktreeDispatchParams {
                // The CLI's dispatch verb takes none of the per-session levers
                // yet: each would need its own flag, and these changes wire them
                // onto `session`.
                mode: None,
                model: None,
                effort: None,
                project_root,
                change,
                task,
                agent,
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::from_rpc)?;
    let result: WorktreeDispatchResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_dispatch(&result),
        json: value,
    })
}

/// `apply-edit`: a traceable human edit through the daemon; the new file
/// content is read whole from stdin (scriptable surface of edit-surface).
async fn apply_edit(
    file: String,
    target: Option<(String, String, String)>,
    confirm: bool,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let content = std::io::read_to_string(std::io::stdin()).map_err(CliError::internal)?;
    let project_root = cwd_or(None)?;
    let (change, task, agent) = match target {
        Some((change, task, agent)) => (Some(change), Some(task), Some(agent)),
        None => (None, None, None),
    };
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::WORKTREE_APPLY_EDIT,
            &WorktreeApplyEditParams {
                project_root,
                change,
                task,
                agent,
                file,
                content,
                confirm,
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: WorktreeApplyEditResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_apply_edit(&result),
        json: value,
    })
}

fn render_apply_edit(result: &WorktreeApplyEditResult) -> String {
    let state = match result.tree_state {
        TreeEditState::Free => "free",
        TreeEditState::SessionActive => "session active",
        TreeEditState::TurnInFlight => "turn in flight",
    };
    let destination = match result.logged_to {
        EditLogDestination::Session => "session log",
        EditLogDestination::Project => "project edits log",
    };
    format!(
        "wrote {} ({} bytes) — tree {}; human_edit -> {}",
        result.file, result.bytes_written, state, destination
    )
}

/// `projects`: the repositories this user has pointed Meltemi at, most
/// recently seen first — the catalog the surfaces build their tree from.
async fn projects(endpoint: &str) -> Result<Outcome, CliError> {
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::PROJECT_LIST,
            &meltemi_proto::ProjectListParams::default(),
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: meltemi_proto::ProjectListResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_projects(&result),
        json: value,
    })
}

/// `projects register`: aim Meltemi at a directory explicitly, before anything
/// has ever run in it. The daemon checks the path exists, canonicalizes it and
/// creates nothing inside it — registering is pointing the tool at a folder,
/// not initializing it as a project (design D6).
async fn project_register(path: String, endpoint: &str) -> Result<Outcome, CliError> {
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::PROJECT_REGISTER,
            &meltemi_proto::ProjectRegisterParams { root: path },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: meltemi_proto::ProjectRegisterResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    let project = &result.project;
    Ok(Outcome {
        human: format!(
            "registered {} — {} session(s), {} live",
            project.root, project.sessions_total, project.active_sessions
        ),
        json: value,
    })
}

/// `projects forget`: one line over the listing, and nothing else. The root
/// need not exist — a directory that vanished is precisely the one worth
/// forgetting — and the answer says out loud what was NOT done, because a
/// command that hides a project is one keystroke away from being read as a
/// command that deletes it.
async fn project_forget(path: String, endpoint: &str) -> Result<Outcome, CliError> {
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::PROJECT_FORGET,
            &meltemi_proto::ProjectForgetParams { root: path.clone() },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: meltemi_proto::ProjectForgetResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    let human = if result.forgotten {
        format!(
            "forgot {path} — dropped from the project listing.\n\
             Nothing was deleted: its sessions, their logs and the local accounting are \
             untouched, and it reappears the moment the project is used or registered again."
        )
    } else {
        format!("{path} was not in the project listing — nothing changed")
    };
    Ok(Outcome { human, json: value })
}

fn render_projects(result: &meltemi_proto::ProjectListResult) -> String {
    use std::fmt::Write;
    if result.projects.is_empty() {
        return "no projects recorded yet — run a session in a repository".into();
    }
    let mut out = format!("{} project(s), most recent first", result.projects.len());
    for project in &result.projects {
        let mark = if project.exists { "present" } else { "missing" };
        let _ = write!(
            out,
            "
  {mark:<8} {:>3} session(s), {:>2} live, {:>2} resumable  {}",
            project.sessions_total,
            project.active_sessions,
            project.resumable_sessions,
            project.root
        );
        // What its rules file brings that waits on this machine.
        if project.rules_waiting > 0 {
            let _ = write!(
                out,
                "  · {} rule{} waiting ({} new): meltemi projects rules",
                project.rules_waiting,
                if project.rules_waiting == 1 { "" } else { "s" },
                project.rules_new
            );
        }
    }
    out
}

/// A project root as the daemon takes it: absolute, from the current folder
/// when it was written relative (`.`).
fn absolute_root(project_root: Option<String>) -> Result<String, CliError> {
    let written = std::path::PathBuf::from(cwd_or(project_root)?);
    let absolute = if written.is_absolute() {
        written
    } else {
        std::env::current_dir()
            .map_err(CliError::internal)?
            .join(written)
    };
    Ok(absolute.display().to_string())
}

/// Reads what a project's rules file brings (`permission/project-rules`).
async fn read_project_rules(
    peer: &Peer,
    project_root: &str,
) -> Result<
    (
        serde_json::Value,
        meltemi_proto::PermissionProjectRulesResult,
    ),
    CliError,
> {
    let value = peer
        .request(
            methods::PERMISSION_PROJECT_RULES,
            &meltemi_proto::PermissionProjectRulesParams {
                project_root: project_root.to_string(),
            },
        )
        .await
        .map_err(CliError::contract)?;
    let read = serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok((value, read))
}

/// `projects rules`: the rules a project brings, numbered, in words, with
/// where each stands and the fingerprint of what was listed
/// (reglas-de-un-repositorio-ajeno, design "CLI").
async fn project_rules(project_root: Option<String>, endpoint: &str) -> Result<Outcome, CliError> {
    let root = absolute_root(project_root)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let read = read_project_rules(&peer, &root).await;
    background.finish(&peer).await;
    let (value, read) = read?;
    Ok(Outcome {
        human: render_project_rules(&read, &root),
        json: value,
    })
}

/// A listing of a project's rules, as the terminal says it.
fn render_project_rules(read: &meltemi_proto::PermissionProjectRulesResult, root: &str) -> String {
    use meltemi_proto::ProjectRuleState;
    let file = ".meltemi/permissions.toml";
    if read.rules.is_empty() && read.gone.is_empty() {
        let why = if read.exists {
            "it brings no rule"
        } else {
            "there is no such file"
        };
        let mut out = format!("{file} · {why}");
        for diagnostic in &read.diagnostics {
            out.push_str(&format!("\n  unreadable: {}", clean(diagnostic)));
        }
        return out;
    }
    let count =
        |state: ProjectRuleState| read.rules.iter().filter(|row| row.state == state).count();
    let restrictions = count(ProjectRuleState::Restriction);
    let mut lines = vec![format!(
        "{file} · {} waiting · {} accepted · {restrictions} restriction{}",
        read.waiting,
        count(ProjectRuleState::Accepted),
        if restrictions == 1 { "" } else { "s" }
    )];
    for row in &read.rules {
        let state = match row.state {
            ProjectRuleState::Waiting => "waiting",
            ProjectRuleState::Accepted => "accepted",
            ProjectRuleState::Restriction => "always",
        };
        let mark = if row.broad { "!" } else { " " };
        let new = if row.new { " (new)" } else { "" };
        lines.push(format!(
            "  {:>2}  {state:<9}{mark}  {}{new}",
            row.number,
            project_rule_words(&row.rule)
        ));
    }
    for gone in &read.gone {
        lines.push(format!(
            "      gone        {} — accepted, no longer in the file; forgotten at the next accept",
            project_rule_words(&gone.rule)
        ));
    }
    for diagnostic in &read.diagnostics {
        lines.push(format!("  unreadable: {}", clean(diagnostic)));
    }
    if read.waiting > 0 {
        lines.push(format!(
            "accept what you have read: meltemi projects accept {} {} [<n>...]",
            shell_word(root),
            read.fingerprint
        ));
    }
    lines.push(
        "an accepted rule of the project weighs more than your rules for every project; \
         without accepting them you work the same, and are only asked more"
            .into(),
    );
    lines.join("\n")
}

/// A rule of a project's file in words, without its scope: the file is said
/// once, above the list.
fn project_rule_words(rule: &meltemi_proto::PermissionRule) -> String {
    let said = crate::approver::describe_rule(rule);
    let said = said
        .strip_suffix(" in this project (.meltemi/permissions.toml)")
        .unwrap_or(&said)
        .to_string();
    if crate::approver::names_nothing(rule) {
        let every = match rule.tool.as_deref() {
            Some("execute") => "every command",
            Some(_) => "every request of that tool",
            None => "every request",
        };
        format!("{said} — names no command and no path: {every}")
    } else {
        said
    }
}

/// A path as one word of a command line.
fn shell_word(text: &str) -> String {
    if text.contains(char::is_whitespace) {
        format!("\"{}\"", clean(text))
    } else {
        clean(text)
    }
}

/// The rules of a listing the numbers name, each in the state the action
/// takes. A number of another state is refused before anything changes.
fn numbered(
    read: &meltemi_proto::PermissionProjectRulesResult,
    numbers: &[usize],
    wanted: meltemi_proto::ProjectRuleState,
    verb: &str,
) -> Result<Vec<meltemi_proto::PermissionRule>, CliError> {
    numbers
        .iter()
        .map(|number| {
            let row = read
                .rules
                .iter()
                .find(|row| usize::try_from(row.number).ok() == Some(*number))
                .ok_or_else(|| {
                    CliError::usage(format!(
                        "there is no rule {number}; `meltemi projects rules` numbers them — \
                         nothing was {verb}"
                    ))
                })?;
            if row.state == wanted {
                Ok(row.rule.clone())
            } else {
                Err(CliError::usage(format!(
                    "rule {number} is not {}; nothing was {verb}",
                    match wanted {
                        meltemi_proto::ProjectRuleState::Waiting => "waiting",
                        meltemi_proto::ProjectRuleState::Accepted => "accepted",
                        meltemi_proto::ProjectRuleState::Restriction => "a restriction",
                    }
                )))
            }
        })
        .collect()
}

/// The refusal of a fingerprint that no longer says what the file says.
fn rules_changed() -> CliError {
    CliError::denied(
        "project_rules_changed",
        "the project's rules changed since they were listed: nothing was accepted — list them \
         again with `meltemi projects rules` and accept what you read",
    )
}

/// Sends a change of the project's rules; a fingerprint the daemon does not
/// recognize is the policy refusal (exit 12).
async fn change_project_rules(
    peer: &Peer,
    params: &meltemi_proto::PermissionAcceptRulesParams,
) -> Result<
    (
        serde_json::Value,
        meltemi_proto::PermissionAcceptRulesResult,
    ),
    CliError,
> {
    let value = peer
        .request(methods::PERMISSION_ACCEPT_RULES, params)
        .await
        .map_err(|error| {
            if error.code == meltemi_proto::error_codes::PROJECT_RULES_CHANGED {
                rules_changed()
            } else {
                CliError::contract(error)
            }
        })?;
    let done = serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok((value, done))
}

/// What a change reached, in words.
fn reached(done: &meltemi_proto::PermissionAcceptRulesResult) -> String {
    let mut said = format!(
        "{} live session{} of the project",
        done.sessions,
        if done.sessions == 1 { "" } else { "s" }
    );
    if done.resolved > 0 {
        said.push_str(&format!(" · {} waiting resolved by it", done.resolved));
    }
    said
}

/// `projects accept`: accept what was read, with the fingerprint of the listing.
async fn project_accept(
    project_root: String,
    fingerprint: String,
    numbers: Vec<usize>,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let root = absolute_root(Some(project_root))?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let outcome = async {
        let (_, read) = read_project_rules(&peer, &root).await?;
        // The numbers mean what they meant when the person read them only if
        // the listing is the same: otherwise nothing is accepted.
        if read.fingerprint != fingerprint {
            return Err(rules_changed());
        }
        let rules = numbered(
            &read,
            &numbers,
            meltemi_proto::ProjectRuleState::Waiting,
            "accepted",
        )?;
        if read.waiting == 0 {
            return Err(CliError::usage(
                "no rule of the project waits: nothing was accepted",
            ));
        }
        let (value, done) = change_project_rules(
            &peer,
            &meltemi_proto::PermissionAcceptRulesParams {
                project_root: root.clone(),
                fingerprint,
                action: meltemi_proto::ProjectRulesAction::Accept,
                rules,
            },
        )
        .await?;
        let mut human = format!(
            "accepted {} rule{} on this machine — they govern now in {}",
            done.accepted.len(),
            if done.accepted.len() == 1 { "" } else { "s" },
            reached(&done)
        );
        for rule in &done.accepted {
            human.push_str(&format!("\n  {}", project_rule_words(rule)));
        }
        if done.listing.waiting > 0 {
            human.push_str(&format!("\n{} still wait", done.listing.waiting));
        }
        Ok(Outcome { human, json: value })
    }
    .await;
    background.finish(&peer).await;
    outcome
}

/// `projects withdraw`: take back the acceptance of the numbered rules.
async fn project_withdraw(
    project_root: String,
    numbers: Vec<usize>,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let root = absolute_root(Some(project_root))?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let outcome = async {
        let (_, read) = read_project_rules(&peer, &root).await?;
        let rules = numbered(
            &read,
            &numbers,
            meltemi_proto::ProjectRuleState::Accepted,
            "withdrawn",
        )?;
        let (value, done) = change_project_rules(
            &peer,
            &meltemi_proto::PermissionAcceptRulesParams {
                project_root: root.clone(),
                fingerprint: read.fingerprint.clone(),
                action: meltemi_proto::ProjectRulesAction::Withdraw,
                rules,
            },
        )
        .await?;
        let mut human = format!(
            "withdrawn {} rule{} — the next request like {} asks, in {}",
            done.withdrawn.len(),
            if done.withdrawn.len() == 1 { "" } else { "s" },
            if done.withdrawn.len() == 1 {
                "it"
            } else {
                "them"
            },
            reached(&done)
        );
        for rule in &done.withdrawn {
            human.push_str(&format!("\n  {}", project_rule_words(rule)));
        }
        Ok(Outcome { human, json: value })
    }
    .await;
    background.finish(&peer).await;
    outcome
}

/// `usage`: local accounting folded from the session records. Tokens are only
/// what an official agent output reported; the disclosure travels with them.
async fn usage(
    project_root: Option<String>,
    granularity: Option<String>,
    since: Option<String>,
    until: Option<String>,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    use meltemi_proto::UsageGranularity;
    let granularity = match granularity.as_deref() {
        None => None,
        Some("day") => Some(UsageGranularity::Day),
        Some("week") => Some(UsageGranularity::Week),
        Some("month") => Some(UsageGranularity::Month),
        Some("total") => Some(UsageGranularity::Total),
        Some(other) => {
            return Err(CliError::usage(format!(
                "unknown granularity `{other}`: use day, week, month or total"
            )));
        }
    };
    // An empty root means "this project"; `--all` sent None.
    let project_root = match project_root {
        Some(root) if root.is_empty() => Some(cwd_or(None)?),
        other => other,
    };
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::ANALYTICS_USAGE,
            &meltemi_proto::AnalyticsUsageParams {
                project_root,
                since,
                until,
                granularity,
                agent: None,
                profile: None,
                limit: None,
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: meltemi_proto::AnalyticsUsageResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_usage(&result),
        json: value,
    })
}

/// The disclosure line for a stable key (the CLI's own catalog, §11: the
/// daemon returns keys, each surface writes the words).
fn disclosure_line(key: meltemi_proto::UsageDisclosure) -> &'static str {
    use meltemi_proto::UsageDisclosure as D;
    match key {
        D::ActivityFromLocalRecords => "activity is folded from your local session records",
        D::TokensOnlyWhenOfficialOutputReports => {
            "tokens are counted only where the agent's official output reports them"
        }
        D::NoQuotaBalanceOrBilling => {
            "quota, balance and billing of your provider account are not visible here"
        }
        D::NothingIsEstimated => "nothing is estimated: a counter nobody reported stays absent",
        D::NothingLeavesThisMachine => "no data leaves this machine",
        D::AgentReportedContextAndCost => {
            "context and cost are what each agent reported over the protocol: Meltemi only \
             sums the cost per currency — it estimates, converts and prices nothing — and a \
             cumulative cost may include spending from before the range"
        }
    }
}

/// The cost the agents declared, one figure per currency with its sessions —
/// never converted, never summed across currencies — or the absence marker.
fn agent_cost(cost: &[meltemi_proto::AgentReportCost]) -> String {
    if cost.is_empty() {
        return "cost - not reported".to_string();
    }
    let figures: Vec<String> = cost
        .iter()
        .map(|entry| {
            format!(
                "{} {} ({} session(s))",
                amount(entry.amount),
                crate::approver::clean(&entry.currency),
                entry.sessions
            )
        })
        .collect();
    format!("cost {}", figures.join(", "))
}

/// An amount as the agent reported it, to four decimals at most and without
/// trailing zeros: `0.125`, `0.3`, `12`.
fn amount(value: f64) -> String {
    let fixed = format!("{value:.4}");
    let trimmed = fixed.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

/// A measured counter, or the honest absence marker — never a zero standing in
/// for "unknown".
fn measured(value: Option<u64>) -> String {
    match value {
        Some(count) => count.to_string(),
        None => "- not reported".to_string(),
    }
}

fn render_usage(result: &meltemi_proto::AnalyticsUsageResult) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    if result.cells.is_empty() {
        out.push_str("no records for this query — nothing is inferred");
    } else {
        let _ = write!(out, "{} cell(s)", result.cells.len());
        if result.truncated {
            out.push_str(" (truncated by --limit)");
        }
        for cell in &result.cells {
            let profile = cell.profile.as_deref().unwrap_or("-");
            let _ = write!(
                out,
                "
  {:<10} {:<14} {:<12} {:>3} session(s) {:>6}s  in {}  out {}",
                cell.period,
                cell.agent,
                profile,
                cell.activity.sessions,
                cell.activity.active_seconds,
                measured(cell.tokens.as_ref().and_then(|t| t.input)),
                measured(cell.tokens.as_ref().and_then(|t| t.output)),
            );
            // Only when there are any: a zero on every line would be noise
            // (turno-vacio-es-error design D7).
            if cell.activity.empty_turns > 0 {
                let _ = write!(
                    out,
                    "\n             {} empty turn(s): the agent ended without saying or doing anything",
                    cell.activity.empty_turns
                );
            }
            // What the agents reported over the protocol, said as theirs:
            // the fullest context and the cost per currency (usage-desde-acp
            // design D7).
            if let Some(report) = &cell.agent_report {
                let _ = write!(
                    out,
                    "\n             reported by the agent ({} session(s)): {}; {}",
                    report.sessions,
                    match (report.context_used, report.context_size) {
                        (Some(used), Some(size)) => format!("context max {used} of {size}"),
                        _ => "context - not reported".to_string(),
                    },
                    agent_cost(&report.cost)
                );
            }
            if cell.coverage.unreported_sessions > 0 {
                let reasons: Vec<String> = cell
                    .coverage
                    .reasons
                    .iter()
                    .map(|reason| {
                        let kind = serde_json::to_value(reason.kind)
                            .ok()
                            .and_then(|v| v.as_str().map(String::from))
                            .unwrap_or_else(|| "unknown".into());
                        format!("{} x {kind}", reason.sessions)
                    })
                    .collect();
                let _ = write!(
                    out,
                    "
             coverage: {} measured, {} without data ({})",
                    cell.coverage.measured_sessions,
                    cell.coverage.unreported_sessions,
                    reasons.join(", ")
                );
            }
        }
    }
    for unattributed in &result.unattributed {
        let _ = write!(
            out,
            "
  unattributed {}: {} human edit(s) with no session",
            unattributed.period, unattributed.human_edits
        );
    }
    // The totals sum the cells; a maximum context is not a sum, so only the
    // sessions and the cost travel here.
    if let Some(report) = &result.totals.agent_report {
        let _ = write!(
            out,
            "\n  reported by the agents in total ({} session(s)): {}",
            report.sessions,
            agent_cost(&report.cost)
        );
    }
    // The disclosure travels with the numbers, never behind a flag (design D6).
    for key in &result.disclosure {
        let _ = write!(
            out,
            "
  * {}",
            disclosure_line(*key)
        );
    }
    out
}

async fn changes(endpoint: &str, painting: bool) -> Result<Outcome, CliError> {
    let project_root = cwd_or(None)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::CHANGE_LIST,
            &ChangeListParams {
                project_root,
                limit: None,
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: ChangeListResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_changes(&result, painting),
        json: value,
    })
}

async fn show(change: String, endpoint: &str) -> Result<Outcome, CliError> {
    let project_root = cwd_or(None)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::CHANGE_SHOW,
            &ChangeShowParams {
                project_root,
                change,
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: ChangeShowResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_change_show(&result),
        json: value,
    })
}

/// `workspace <change>`: ask the daemon for the change's workshop — the
/// re-encounter is said with words, not left to a boolean the eye skips.
async fn workspace(
    change: String,
    branch: Option<String>,
    unique: bool,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let project_root = cwd_or(None)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::CHANGE_WORKSPACE,
            &ChangeWorkspaceParams {
                project_root,
                change,
                branch,
                unique,
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: ChangeWorkspaceResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_workspace(&result),
        json: value,
    })
}

/// `land <change> [confirm]`: preview or perform the landing.
async fn land(
    change: String,
    branch: Option<String>,
    confirm: bool,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let project_root = cwd_or(None)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::CHANGE_LAND,
            &ChangeLandParams {
                project_root,
                change,
                branch,
                confirm,
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: ChangeLandResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_land(&result),
        json: value,
    })
}

async fn specs(
    capability: Option<String>,
    endpoint: &str,
    painting: bool,
) -> Result<Outcome, CliError> {
    let project_root = cwd_or(None)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    // No capability -> list; a capability -> show that one.
    let (value, human) = match capability {
        None => {
            let response = peer
                .request(methods::SPEC_LIST, &SpecListParams { project_root })
                .await;
            background.finish(&peer).await;
            let value = response.map_err(CliError::contract)?;
            let result: SpecListResult =
                serde_json::from_value(value.clone()).map_err(CliError::internal)?;
            (value.clone(), render_spec_list(&result, painting))
        }
        Some(capability) => {
            let response = peer
                .request(
                    methods::SPEC_SHOW,
                    &SpecShowParams {
                        project_root,
                        capability,
                    },
                )
                .await;
            background.finish(&peer).await;
            let value = response.map_err(CliError::contract)?;
            let result: SpecShowResult =
                serde_json::from_value(value.clone()).map_err(CliError::internal)?;
            (value.clone(), render_spec_show(&result))
        }
    };
    Ok(Outcome { human, json: value })
}

async fn validate(change: Option<String>, endpoint: &str) -> Result<Outcome, CliError> {
    let project_root = cwd_or(None)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::SDD_VALIDATE,
            &SddValidateParams {
                project_root,
                change,
            },
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: SddValidateResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_validate(&result),
        json: value,
    })
}

/// `doctor`: the report of `meltemi_client::doctor`, in English. Its JSON
/// carries `clean`, so a failing row exits `14` like a validation with
/// findings (meltemi-doctor design D7).
async fn doctor(endpoint: &str, painting: bool) -> Result<Outcome, CliError> {
    use meltemi_client::doctor;
    let at = endpoint.to_string();
    let local = tokio::task::spawn_blocking(move || doctor::Local::gather_for(&at))
        .await
        .map_err(CliError::internal)?;
    let daemon = doctor::ask_daemon(endpoint).await;
    let report = doctor::compose(&local, &daemon);
    let mut json = report.json();
    json["clean"] = serde_json::Value::Bool(!report.has_failures());
    Ok(Outcome {
        human: report.text(doctor::Lang::En, painting),
        json,
    })
}

async fn stop(endpoint: &str) -> Result<Outcome, CliError> {
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer.request(methods::SHUTDOWN, &json!({})).await;
    background.finish(&peer).await;

    response.map_err(CliError::contract)?;
    Ok(Outcome {
        human: "daemon shutdown requested".into(),
        json: json!({ "shutdown": "requested" }),
    })
}

/// `direct`: steer an existing session (`session/direct`). Queues the
/// instruction as an active session's next turn, or resumes a resumable one.
async fn direct(
    session: String,
    instruction: String,
    project_root: Option<String>,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let project_root = cwd_or(project_root)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::SESSION_DIRECT,
            &json!({
                "sessionId": session,
                "instruction": instruction,
                "projectRoot": project_root,
            }),
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    Ok(Outcome {
        human: render_direct(&value),
        json: value,
    })
}

/// `conversations`: one entry per conversation (conversacion-que-continua D2),
/// across projects or for one.
async fn conversations(project_root: Option<String>, endpoint: &str) -> Result<Outcome, CliError> {
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::CONVERSATION_LIST,
            &ConversationListParams {
                project_root,
                ..ConversationListParams::default()
            },
        )
        .await;
    background.finish(&peer).await;
    let value = response.map_err(CliError::contract)?;
    let listed: ConversationListResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: render_conversations(&listed),
        json: value,
    })
}

/// One line per conversation: how it stands, in a glyph and a word, what it is
/// about, its agent, its stretches and its id; a paused one says why and what
/// an instruction would do.
fn render_conversations(listed: &ConversationListResult) -> String {
    use crate::shell::messages::Lang;
    use crate::shell::thread::{continuation_words, pause_mark, reason_words};
    if listed.conversations.is_empty() {
        return "no conversations".to_string();
    }
    listed
        .conversations
        .iter()
        .map(|info| {
            let (glyph, word) = match &info.pause {
                Some(pause) => pause_mark(pause.failed, false, Lang::En),
                None => (">", info.state.as_str()),
            };
            let about = info
                .title
                .as_deref()
                .map(clean)
                .unwrap_or_else(|| "(untitled)".to_string());
            let agent = info.agent_id.as_deref().unwrap_or("agent");
            let mut line = format!(
                "{glyph} {word:<9} {about} · {agent} · {} stretch{} · {}",
                info.stretches,
                if info.stretches == 1 { "" } else { "es" },
                info.conversation_id
            );
            if let Some(pause) = &info.pause {
                line.push_str(&format!(
                    "\n    {} — {}",
                    reason_words(pause.reason, false, None, Lang::En),
                    continuation_words(pause.continuation, Lang::En)
                        .replace("Enter ", "an instruction "),
                ));
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The conversation an id names, as `conversation/list` reports it: any
/// stretch's id leads to it through the session listing, which spans every
/// project.
async fn conversation_named(peer: &Peer, id: &str) -> Result<ConversationInfo, CliError> {
    let Some(stretch) = crate::follow::find(peer, id).await? else {
        return Err(crate::follow::unknown_session(id));
    };
    let conversation = stretch
        .conversation_id
        .clone()
        .unwrap_or(stretch.session_id.clone());
    let listed = peer
        .request(
            methods::CONVERSATION_LIST,
            &ConversationListParams {
                project_root: Some(stretch.project_root.clone()),
                ..ConversationListParams::default()
            },
        )
        .await
        .map_err(CliError::contract)?;
    let listed: ConversationListResult =
        serde_json::from_value(listed).map_err(CliError::internal)?;
    listed
        .conversations
        .into_iter()
        .find(|info| info.conversation_id == conversation)
        .ok_or_else(|| crate::follow::unknown_session(id))
}

/// `continue`: what an instruction would do to a paused conversation, or the
/// conversation continued with one (conversacion-que-continua D4, D5, D9).
async fn continue_conversation(
    conversation: Option<String>,
    instruction: Option<String>,
    mode: Option<AutonomyMode>,
    report: crate::cli::ReportChoice,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    use crate::cli::ReportChoice;
    // What travels as the report is read before anything is asked: a file that
    // cannot be read changes nothing.
    let handoff = match &report {
        ReportChoice::File(path) => Some(std::fs::read_to_string(path).map_err(|error| {
            CliError::usage(format!(
                "the report file `{}` cannot be read: {error}",
                clean(path)
            ))
        })?),
        ReportChoice::Without => Some(String::new()),
        ReportChoice::Daemon | ReportChoice::Print => None,
    };
    let (peer, background) = connect_and_init(endpoint).await?;
    let outcome = continue_on(&peer, conversation, instruction, mode, &report, handoff).await;
    background.finish(&peer).await;
    outcome
}

async fn continue_on(
    peer: &Peer,
    conversation: Option<String>,
    instruction: Option<String>,
    mode: Option<AutonomyMode>,
    report: &crate::cli::ReportChoice,
    handoff: Option<String>,
) -> Result<Outcome, CliError> {
    use crate::shell::messages::Lang;
    use crate::shell::thread::{continuation_words, reason_words};
    let info = match conversation {
        Some(id) => conversation_named(peer, &id).await?,
        None => {
            // `--last`: the most recent conversation of the project here.
            let root = cwd_or(None)?;
            let listed = peer
                .request(
                    methods::CONVERSATION_LIST,
                    &ConversationListParams {
                        project_root: Some(root.clone()),
                        limit: Some(1),
                        ..ConversationListParams::default()
                    },
                )
                .await
                .map_err(CliError::contract)?;
            let listed: ConversationListResult =
                serde_json::from_value(listed).map_err(CliError::internal)?;
            listed.conversations.into_iter().next().ok_or_else(|| {
                CliError::not_found(
                    "session_not_found",
                    format!("no conversation is known in {}", clean(&root)),
                )
            })?
        }
    };
    if *report == crate::cli::ReportChoice::Print {
        let answer = peer
            .request(
                methods::CONVERSATION_HANDOFF_REPORT,
                &meltemi_proto::ConversationHandoffReportParams {
                    conversation_id: info.conversation_id.clone(),
                    project_root: Some(info.project_root.clone()),
                },
            )
            .await
            .map_err(CliError::contract)?;
        let human = answer["report"].as_str().unwrap_or("").to_string();
        return Ok(Outcome {
            human,
            json: answer,
        });
    }
    let Some(instruction) = instruction else {
        // Nothing is sent: what an instruction would do, and why it is paused.
        let human = match &info.pause {
            Some(pause) => format!(
                "paused: {}\n{}",
                reason_words(pause.reason, false, None, Lang::En),
                continuation_words(pause.continuation, Lang::En)
                    .replace("Enter ", "an instruction "),
            ),
            None => format!("{} — an instruction is its next turn", info.state.as_str()),
        };
        let json = json!({
            "conversationId": info.conversation_id,
            "state": info.state,
            "continuation": info.pause.as_ref().map(|pause| pause.continuation),
            "pause": info.pause,
        });
        return Ok(Outcome { human, json });
    };
    let mut params = json!({
        "sessionId": info.conversation_id,
        "instruction": instruction,
        "projectRoot": info.project_root,
    });
    if let Some(mode) = mode {
        params["mode"] = json!(mode);
    }
    if let Some(handoff) = handoff {
        params["handoff"] = json!(handoff);
    }
    let value = peer
        .request(methods::SESSION_DIRECT, &params)
        .await
        .map_err(CliError::contract)?;
    Ok(Outcome {
        human: render_direct(&value),
        json: value,
    })
}

/// `cancel`: the interactive `x`, from any shell (verbos-del-agent-boss D9).
async fn cancel(session: String, endpoint: &str) -> Result<Outcome, CliError> {
    let (peer, background) = connect_and_init(endpoint).await?;
    let outcome = cancel_on(&peer, &session).await;
    background.finish(&peer).await;
    outcome
}

/// A session that is not running is not cancelled — and that is no error: what
/// was wanted, that it not go on, already holds. A running one gets the
/// notification, and then `status` on the same connection: the daemon's
/// connection loop dispatches a notification before it reads the next request,
/// so the answer sees the cancellation applied and says whether the session
/// was still closing its turn.
async fn cancel_on(peer: &Peer, session: &str) -> Result<Outcome, CliError> {
    use crate::approver::clean;
    use crate::follow::{find, running, state_word, unknown_session};

    let shown = clean(session);
    if !running(peer, session).await? {
        let Some(info) = find(peer, session).await? else {
            return Err(unknown_session(session));
        };
        let state = state_word(&info);
        return Ok(Outcome {
            human: format!("session {shown} is not running ({state}) — nothing to cancel"),
            json: json!({ "sessionId": session, "cancel": "not_running", "state": state }),
        });
    }
    peer.notify(
        methods::SESSION_CANCEL,
        &meltemi_proto::SessionCancelParams {
            session_id: session.to_string(),
        },
    );
    let still = running(peer, session).await?;
    Ok(Outcome {
        human: if still {
            format!(
                "cancel requested for session {shown} — the agent closes its turn and the \
                 session ends; follow it with `meltemi watch {shown}`"
            )
        } else {
            format!("cancelled: session {shown} has ended")
        },
        json: json!({ "sessionId": session, "cancel": "requested", "running": still }),
    })
}

/// `permissions`: what waits for a decision (`permission/pending`), listed with
/// the options each agent offered — what `approve` and `deny` choose from.
async fn permissions(endpoint: &str) -> Result<Outcome, CliError> {
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer.request(methods::PERMISSION_PENDING, &json!({})).await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    let result: meltemi_proto::PermissionPendingResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok(Outcome {
        human: crate::decide::render_pending(&result.pending),
        json: value,
    })
}

/// `approve` and `deny`: ONE waiting request, decided with one of the options
/// its agent offered for it (verbos-del-agent-boss design D2).
async fn decide(
    verdict: Verdict,
    request: String,
    option: Option<String>,
    remember: Option<PermissionRuleScope>,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let (peer, background) = connect_and_init(endpoint).await?;
    let outcome = decide_on(&peer, verdict, &request, option.as_deref(), remember).await;
    background.finish(&peer).await;
    outcome
}

/// Reads the request in the queue, chooses among its agent's options, and
/// decides. The queue is read first because the options are the request's, and
/// because the daemon takes any id it is sent: holding a typed id to the
/// agent's list is this verb's job, never the daemon's (design D2).
async fn decide_on(
    peer: &Peer,
    verdict: Verdict,
    request: &str,
    option: Option<&str>,
    remember: Option<PermissionRuleScope>,
) -> Result<Outcome, CliError> {
    use crate::decide::{choose, decided_line, decided_value, not_waiting_message};
    use meltemi_proto::{
        PermissionDecideParams, PermissionDecideResult, PermissionDecideStatus,
        PermissionPendingResult,
    };

    let queue = peer
        .request(methods::PERMISSION_PENDING, &json!({}))
        .await
        .map_err(CliError::contract)?;
    let queue: PermissionPendingResult =
        serde_json::from_value(queue).map_err(CliError::internal)?;
    let Some(entry) = queue
        .pending
        .into_iter()
        .find(|entry| entry.request_id == request)
    else {
        return Err(CliError::denied(
            "not_waiting",
            not_waiting_message(request, NotWaiting::Absent),
        ));
    };
    if entry.expired {
        return Err(CliError::denied(
            "not_waiting",
            not_waiting_message(request, NotWaiting::Expired),
        ));
    }
    let choice = choose(verdict, &entry.options, option).map_err(|refusal| {
        CliError::usage(crate::decide::refusal_message(
            verdict,
            request,
            &entry.options,
            &refusal,
        ))
    })?;
    // Only a rule the daemon offers, and the first of its scope: the one every
    // surface proposes first. With none, nothing is decided.
    let rule = remember
        .map(|scope| crate::decide::rule_to_make(&entry, scope))
        .transpose()
        .map_err(|why| CliError::denied("no_rule", why))?;

    let answer = peer
        .request(
            methods::PERMISSION_DECIDE,
            &PermissionDecideParams {
                request_id: entry.request_id.clone(),
                option_id: choice.option_id().map(str::to_string),
                persist_rule: rule.clone(),
            },
        )
        .await
        .map_err(CliError::contract)?;
    let answer: PermissionDecideResult =
        serde_json::from_value(answer).map_err(CliError::internal)?;
    match answer.status {
        PermissionDecideStatus::Applied => {
            let mut human = decided_line(verdict, &entry, &choice);
            let mut json = decided_value(verdict, &entry, &choice);
            if let Some(rule) = &rule {
                human.push('\n');
                human.push_str(&crate::decide::made_line(rule, &answer));
                json["rule"] = json!(rule);
                json["ruleSaved"] = json!(answer.rule_saved);
                json["ruleFile"] = json!(answer.rule_file);
                json["ruleAccepted"] = json!(answer.rule_accepted);
            }
            Ok(Outcome { human, json })
        }
        // Waiting when read, resolved by another decision before this one
        // arrived: the first decision wins, and this one says it lost.
        PermissionDecideStatus::AlreadyResolved => Err(CliError::denied(
            "not_waiting",
            not_waiting_message(request, NotWaiting::LostRace),
        )),
    }
}

/// `harness`: what applies, and where each piece comes from.
///
/// Prints the covered and the unreadable too, because "why is mine not the one
/// applying" is the question people arrive with, and a listing of only what
/// governs leaves it unanswered.
async fn harness(agent: Option<String>, endpoint: &str) -> Result<Outcome, CliError> {
    let project_root = cwd_or(None)?;
    let (peer, background) = connect_and_init(endpoint).await?;
    let mut params = json!({ "projectRoot": project_root });
    if let Some(agent) = &agent {
        params["agent"] = json!(agent);
    }
    let response = peer.request(methods::HARNESS_EFFECTIVE, &params).await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    Ok(Outcome {
        human: render_harness(&value),
        json: value,
    })
}

/// `machines`: the machines this user configured, and which one this run uses.
///
/// Local, like `tunnel`: it reads the user's configuration and never dials
/// anything. Listing only — a one-shot CLI resolves its endpoint and exits, so
/// there is nobody here whose machine could be switched, and the render says
/// where switching does live.
fn machines(endpoint: &str) -> Result<Outcome, CliError> {
    let read = meltemi_client::machines::read(&meltemi_client::paths::config_dir());
    let rows: Vec<serde_json::Value> = read
        .machines
        .iter()
        .map(|machine| {
            json!({
                "name": machine.name,
                "configured": machine.configured,
                "endpoint": machine.endpoint,
                "via": machine.via(),
                "active": machine.endpoint == endpoint,
            })
        })
        .collect();
    Ok(Outcome {
        human: render_machines(&rows, &read.diagnostics, endpoint),
        json: json!({ "machines": rows, "diagnostics": read.diagnostics }),
    })
}

fn render_machines(rows: &[serde_json::Value], diagnostics: &[String], endpoint: &str) -> String {
    let mut out = String::new();
    if rows.is_empty() {
        // Not an error: most people have one machine, and that is the ordinary
        // case rather than a broken one. So it says how to have more.
        out.push_str(
            "no machines configured
Add them to your user config.toml:

               [[client.machines]]
  name = \"this one\"
  endpoint = \"local\"

               [[client.machines]]
  name = \"the tower\"
  endpoint = \"exec:ssh tower meltemi              bridge\"
",
        );
    } else {
        let width = rows
            .iter()
            .filter_map(|row| row["name"].as_str())
            .map(str::len)
            .max()
            .unwrap_or(0);
        for row in rows {
            let name = row["name"].as_str().unwrap_or("?");
            let mark = if row["active"].as_bool().unwrap_or(false) {
                "*"
            } else {
                " "
            };
            let shown = row["via"].as_str().map_or_else(
                || row["configured"].as_str().unwrap_or("").to_string(),
                |via| format!("{via}  ({})", row["configured"].as_str().unwrap_or("")),
            );
            out.push_str(&format!(
                "{mark} {name:<width$}  {shown}
"
            ));
        }
        if !rows
            .iter()
            .any(|row| row["active"].as_bool().unwrap_or(false))
        {
            // The endpoint in use is not one of the named machines, which is
            // ordinary with MELTEMI_ENDPOINT set — and confusing if unsaid.
            out.push_str(&format!(
                "
this run is on {endpoint}, which is not one of them
"
            ));
        }
        out.push_str(
            "
`machines` lists. To switch, use `:machine <name>` in the terminal shell or the Machines section of the desktop's Settings.
",
        );
    }
    for said in diagnostics {
        out.push_str(&format!(
            "
{said}
"
        ));
    }
    out
}

/// `identity`: who the user is on their own mesh, and which machines it knows.
///
/// No project root: identity is of the person and the machine, not of a project
/// (identidad-propia design D5).
async fn identity(endpoint: &str) -> Result<Outcome, CliError> {
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer.request(methods::IDENTITY_STATUS, &json!({})).await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    Ok(Outcome {
        human: render_identity(&value),
        json: value,
    })
}

/// `identity-link`: print the gesture; with `--exec`, run the user's own client.
async fn identity_link(
    hostname: Option<String>,
    exec: bool,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let (peer, background) = connect_and_init(endpoint).await?;
    let mut params = json!({});
    if let Some(hostname) = &hostname {
        params["hostname"] = json!(hostname);
    }
    let response = peer.request(methods::IDENTITY_LINK, &params).await;
    background.finish(&peer).await;
    let value = response.map_err(CliError::from_rpc)?;

    if exec {
        // The argument vector the daemon composed, never a re-split of the
        // printed line: a client path with a space is exactly what would break.
        let args: Vec<String> = value["args"]
            .as_array()
            .map(|args| {
                args.iter()
                    .filter_map(|arg| arg.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let Some((program, rest)) = args.split_first() else {
            return Err(CliError::contract(
                "identity/link answered without an argument vector, so there is nothing to run",
            ));
        };
        // Inherited stdio, which is the whole point: the client prints a URL and
        // the user answers it in their own browser. Meltemi reads none of it.
        let status = std::process::Command::new(program)
            .args(rest)
            .status()
            .map_err(|e| CliError::link_failed(format!("could not launch `{program}`: {e}")))?;
        let ran = format!("ran `{}`", value["command"].as_str().unwrap_or(""));
        if !status.success() {
            return Err(CliError::link_failed(format!(
                "{ran}\nyour mesh client ended with {} — this machine is not linked",
                status
                    .code()
                    .map_or_else(|| "a signal".to_string(), |code| format!("exit {code}"))
            )));
        }
        return Ok(Outcome {
            human: format!("{ran}\nyour mesh client reported success"),
            json: json!({
                "command": value["command"],
                "executed": true,
                "exitCode": status.code(),
            }),
        });
    }

    Ok(Outcome {
        human: render_identity_link(&value),
        json: value,
    })
}

/// The gesture in the form of the platform the user is on, with the hint.
fn render_identity_link(value: &serde_json::Value) -> String {
    // The platform's own form, because the point of composing two is that the
    // wrong one is subtly wrong rather than loudly broken.
    let shell = if cfg!(windows) { "powershell" } else { "posix" };
    let gesture = value[shell]
        .as_str()
        .or_else(|| value["command"].as_str())
        .unwrap_or("");
    let mut out = format!("Link this machine to your mesh by running:\n\n  {gesture}\n");
    if value["opensBrowser"].as_bool().unwrap_or(false) {
        out.push_str(
            "\nIt opens your browser so you sign in with your own provider. Meltemi never runs \
             this for you and never sees the session.\n",
        );
    }
    if let Some(server) = value["loginServer"].as_str() {
        out.push_str(&format!("\nLogin server: {server}\n"));
    }
    out
}

/// Who the user is on their mesh, and their machines with presence in a word.
fn render_identity(value: &serde_json::Value) -> String {
    if !value["available"].as_bool().unwrap_or(false) {
        // A refusal is an answer here, so it reads like one: what is missing and
        // what to do, never a stack of fields that are all empty.
        let reason = value["reason"].as_str().unwrap_or("unavailable");
        let remedy = value["remedy"].as_str().unwrap_or("");
        return format!("no identity ({reason})\n{remedy}");
    }
    let mut out = String::new();
    let user = value["user"].as_str().unwrap_or("(the mesh did not say)");
    match value["provider"].as_str() {
        Some(provider) => out.push_str(&format!("{user} on {provider}\n")),
        None => out.push_str(&format!("{user}\n")),
    }
    if let Some(this) = value["this"].as_str() {
        out.push_str(&format!("this machine: {this}\n"));
    }
    let machines = value["machines"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    if machines.is_empty() {
        return out;
    }
    let width = machines
        .iter()
        .filter_map(|machine| machine["name"].as_str())
        .map(str::len)
        .max()
        .unwrap_or(0);
    out.push('\n');
    for machine in machines {
        let name = machine["name"].as_str().unwrap_or("?");
        // Presence in a word, not a glyph: this surface is piped into other
        // programs, and `online` survives that where a symbol does not.
        let presence = machine["presence"].as_str().unwrap_or("?");
        out.push_str(&format!("  {name:<width$}  {presence:<7}"));
        if let Some(system) = machine["system"].as_str() {
            out.push_str(&format!("  {system}"));
        }
        if let Some(seen) = machine["lastSeen"].as_str() {
            out.push_str(&format!("  last seen {seen}"));
        }
        if machine["thisMachine"].as_bool().unwrap_or(false) {
            out.push_str("  (this machine)");
        }
        out.push('\n');
    }
    out
}

fn render_harness(value: &serde_json::Value) -> String {
    let rules = value["rules"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let unknown = value["unknownAgents"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    if rules.is_empty() && unknown.is_empty() {
        return "no harness is configured for this project or user".into();
    }
    let mut out: Vec<String> = Vec::new();
    for rule in rules {
        let name = rule["name"].as_str().unwrap_or("?");
        let origin = &rule["origin"];
        let layer = origin["layer"].as_str().unwrap_or("?");
        let agent = origin["agent"]
            .as_str()
            .map(|a| format!(" · {a}"))
            .unwrap_or_default();
        let problems = rule["problems"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        if problems.is_empty() {
            out.push(format!("{name} [{layer}{agent}]"));
        } else {
            out.push(format!("{name} [{layer}{agent}] — not applied"));
            for problem in problems {
                out.push(format!("    {}", problem.as_str().unwrap_or("?")));
            }
        }
        for covered in rule["shadowed"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[])
        {
            let layer = covered["layer"].as_str().unwrap_or("?");
            let agent = covered["agent"]
                .as_str()
                .map(|a| format!(" · {a}"))
                .unwrap_or_default();
            out.push(format!("    covered: [{layer}{agent}]"));
        }
    }
    for entry in unknown {
        out.push(format!(
            "unknown agent `{}` — nothing was read from {}",
            entry["id"].as_str().unwrap_or("?"),
            entry["path"].as_str().unwrap_or("?")
        ));
    }
    out.join(
        "
",
    )
}

/// `autonomy`: change how much a live session decides on its own.
///
/// `full` is the one mode that takes a yes first. Where there is neither a
/// terminal to ask in nor a `--yes`, it is refused here, before a connection
/// exists: nothing is asked of the daemon for a mode nobody confirmed
/// (modo-sin-preguntas D3).
async fn autonomy(
    session: String,
    mode: Option<AutonomyMode>,
    full: Option<FullAsk>,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let approver = approver();
    if full.is_some_and(|ask| !ask.yes) && !approver.can_ask() {
        return Err(unconfirmed(&keeps_its_mode(&session)));
    }
    let (peer, background) = connect_and_init(endpoint).await?;
    let outcome = autonomy_on(&peer, &approver, &session, mode, full).await;
    background.finish(&peer).await;
    outcome
}

/// What stays as it was when `full` is not confirmed for a live session.
fn keeps_its_mode(session: &str) -> String {
    format!("session {} keeps its mode", clean(session))
}

async fn autonomy_on(
    peer: &Peer,
    approver: &Approver,
    session: &str,
    mode: Option<AutonomyMode>,
    full: Option<FullAsk>,
) -> Result<Outcome, CliError> {
    let kept = keeps_its_mode(session);
    let declared = match full {
        None => None,
        Some(ask) => {
            // The warning is for a person: with `--yes` nothing is read for
            // it. Without, what it says of this session is read first, which
            // also refuses a session that is not there before anybody is
            // asked about it.
            let facts = if ask.yes {
                full::Facts::default()
            } else {
                warning_facts(peer, session).await?
            };
            match declare(ask, &facts, approver, &kept).await? {
                Declared::Yes(until) => Some(until),
                Declared::No => return Ok(not_confirmed(&kept, Some(session))),
            }
        }
    };
    let value = peer
        .request(
            methods::SESSION_SET_AUTONOMY,
            &SessionSetAutonomyParams {
                session_id: session.to_string(),
                mode,
                until: declared,
                acknowledged: declared.is_some(),
            },
        )
        .await
        .map_err(CliError::contract)?;
    let done: SessionSetAutonomyResult =
        serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    let now = match (done.mode, done.until) {
        (None, _) => "rules (your rules decide; reading the project passes)".to_string(),
        (Some(AutonomyMode::Manual), _) => "manual (it asks about everything)".to_string(),
        (Some(AutonomyMode::Semi), _) => {
            "semi (it edits files of the project; a command with no rule asks)".to_string()
        }
        (Some(AutonomyMode::Autonomous), _) => {
            "autonomous (it edits, deletes and moves what can be restored; a command with no \
             rule asks)"
                .to_string()
        }
        // The reach comes from the daemon's answer, not from what was asked.
        (Some(AutonomyMode::Full), until) => format!(
            "full{} (it grants everything but what you denied in writing, Meltemi's own rules \
             files and what the agent asks you)",
            until.map_or_else(String::new, |until| format!(" {}", full::cli_reach(until)))
        ),
    };
    let mut human = format!("session {} is now {now}", clean(session));
    if done.resolved > 0 {
        human.push_str(&format!(" · {} waiting resolved by it", done.resolved));
    }
    Ok(Outcome { human, json: value })
}

/// What the warning of `full` says of one live session: how many written
/// denies reach it, and whether it has a restore point.
///
/// # Errors
///
/// The daemon's refusal when the session is not a live one.
async fn warning_facts(peer: &Peer, session: &str) -> Result<full::Facts, CliError> {
    let (_, read) = reaching(peer, session).await?;
    // The restore point is filed under the session's project, which the list
    // of sessions names. What cannot be found is left unsaid, never guessed.
    let root = peer
        .request(methods::SESSION_LIST, &SessionListParams::default())
        .await
        .ok()
        .and_then(|value| serde_json::from_value::<SessionListResult>(value).ok())
        .and_then(|listed| {
            listed
                .sessions
                .into_iter()
                .find(|one| one.session_id == session)
        })
        .map(|one| one.project_root);
    let restore = match root {
        Some(root) => full::restore_point(peer, &root, session).await,
        None => full::RestorePoint::Unknown,
    };
    Ok(full::Facts {
        denies: Some(full::denies_in(&read.rules)),
        restore,
    })
}

/// Reads the rules that reach a live session, numbered from one the way they
/// are listed and forgotten.
async fn reaching(
    peer: &Peer,
    session: &str,
) -> Result<(serde_json::Value, PermissionRulesResult), CliError> {
    let value = peer
        .request(
            methods::PERMISSION_RULES,
            &PermissionRulesParams {
                session_id: session.to_string(),
            },
        )
        .await
        .map_err(CliError::contract)?;
    let read = serde_json::from_value(value.clone()).map_err(CliError::internal)?;
    Ok((value, read))
}

/// `rules`: what governs a live session, with the file each rule is written in.
async fn rules(session: String, endpoint: &str) -> Result<Outcome, CliError> {
    let (peer, background) = connect_and_init(endpoint).await?;
    let read = reaching(&peer, &session).await;
    background.finish(&peer).await;
    let (value, read) = read?;
    Ok(Outcome {
        human: crate::decide::render_rules(&read),
        json: value,
    })
}

/// `forget`: take back a rule of a live session, by the number `rules` gave it.
async fn forget(session: String, rule: usize, endpoint: &str) -> Result<Outcome, CliError> {
    let (peer, background) = connect_and_init(endpoint).await?;
    let outcome = forget_on(&peer, &session, rule).await;
    background.finish(&peer).await;
    outcome
}

async fn forget_on(peer: &Peer, session: &str, number: usize) -> Result<Outcome, CliError> {
    let (_, read) = reaching(peer, session).await?;
    let Some(one) = number.checked_sub(1).and_then(|at| read.rules.get(at)) else {
        return Err(CliError::usage(format!(
            "there is no rule {number}; `meltemi rules {}` numbers them",
            clean(session)
        )));
    };
    if let Some(file) = &one.file {
        return Err(CliError::denied(
            "written_rule",
            format!(
                "rule {number} is written in {}: edit it there — nothing was taken back",
                clean(file)
            ),
        ));
    }
    let value = peer
        .request(
            methods::PERMISSION_FORGET,
            &PermissionForgetParams {
                session_id: session.to_string(),
                rule: one.rule.clone(),
            },
        )
        .await
        .map_err(CliError::contract)?;
    Ok(Outcome {
        human: format!(
            "taken back: {} — the next request like it asks",
            crate::approver::describe_rule(&one.rule)
        ),
        json: value,
    })
}

/// `set-option`: change an announced option on a live session.
///
/// No project root and no lookup of what is on offer: the options belong to the
/// agent, and the daemon refuses anything it did not announce — so a wrong id
/// or a wrong value comes back naming what the agent actually said, which is
/// more use than a list this side could have printed.
async fn set_option(
    session: String,
    option: String,
    value: String,
    endpoint: &str,
) -> Result<Outcome, CliError> {
    let (peer, background) = connect_and_init(endpoint).await?;
    let response = peer
        .request(
            methods::SESSION_SET_CONFIG_OPTION,
            &json!({
                "sessionId": session,
                "optionId": option,
                "value": value,
            }),
        )
        .await;
    background.finish(&peer).await;

    let value = response.map_err(CliError::contract)?;
    Ok(Outcome {
        human: render_options(&value),
        json: value,
    })
}

/// What the agent reports after the change — its answer, not the request.
fn render_options(value: &serde_json::Value) -> String {
    let options = value["options"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    if options.is_empty() {
        return "the agent reports no configuration options".into();
    }
    options
        .iter()
        .map(|option| {
            let current = match &option["currentValue"] {
                serde_json::Value::String(text) => text.clone(),
                serde_json::Value::Bool(flag) => flag.to_string(),
                _ => "?".to_string(),
            };
            format!("{} = {current}", option["id"].as_str().unwrap_or("?"),)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn render_direct(value: &serde_json::Value) -> String {
    match value["disposition"].as_str().unwrap_or("") {
        "queued" => format!(
            "queued — the instruction is turn #{} of session {}",
            value["queuePosition"].as_u64().unwrap_or(0),
            value["sessionId"].as_str().unwrap_or("?"),
        ),
        // The first line says which of the three happened: the agent
        // remembers only when it resumed (conversacion-que-continua D5).
        disposition @ ("resumed" | "retried" | "handed_off") => {
            let denied = value["deniedPermissions"].as_u64().unwrap_or(0);
            let said = match disposition {
                "resumed" => "resumed — the agent picked the conversation up where it was left",
                "retried" => "started again — no stretch had opened a session of the agent",
                _ => "continued with a report — the agent started anew, it does not remember",
            };
            let mut out = format!(
                "{said}\nsession {} continues {} [{}]",
                value["sessionId"].as_str().unwrap_or("?"),
                value["resumedFrom"].as_str().unwrap_or("?"),
                value["status"].as_str().unwrap_or("?"),
            );
            if denied > 0 {
                out.push_str(&format!(
                    "\nwarning: {denied} permission request(s) denied — the turn may be incomplete"
                ));
            }
            out
        }
        _ => "directed".to_string(),
    }
}

/// `tunnel`: compose (or, with `--exec`, run) the `ssh` reverse-forward that
/// exposes this daemon's endpoint to a remote host. Entirely local — it uses the
/// user's own `ssh` and never touches the daemon (control-remoto-asistido D3).
/// The last metre of remote access: connects THIS machine's daemon endpoint
/// and pumps it against stdio until either side closes, so
/// `ssh <pc> meltemi bridge` is a complete JSON-RPC channel — including on
/// Windows, whose named pipe no form of SSH forwarding can reach
/// (acceso-remoto-en-dos-vias D1). No TTY, no prompts: it is built to run
/// under a non-interactive `ssh` exec.
///
/// `out` is the writer the process already locked, and taking it is not a
/// stylistic choice. Rust's stdout lock is a per-process reentrant mutex:
/// `main` holds its guard for the whole dispatch, and an async write through
/// `tokio::io::stdout()` lands on a blocking-pool thread, where the lock is no
/// longer reentrant. Measured against a real daemon: the request crossed, the
/// response was read back from the endpoint, and the write to stdout never
/// returned. Writing through the guard we were given cannot deadlock.
pub async fn bridge(endpoint: &str, out: &mut impl std::io::Write) -> Result<(), CliError> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    // Deliberately NOT `connect_or_start`: a remote connection must not boot
    // daemons implicitly, and the far side of an ssh exec has nobody watching
    // a spinner — refuse immediately with the remedy instead of waiting.
    let stream = meltemi_client::transport::connect(endpoint)
        .await
        .map_err(|e| {
            CliError::unreachable(format!(
                "the local endpoint `{endpoint}` is not accepting connections ({e});                  start the daemon on this machine first (any `meltemi` command boots                  it, e.g. `meltemi status`) and run the bridge again"
            ))
        })?;

    let (mut from_daemon, mut to_daemon) = tokio::io::split(stream);
    let mut stdin = tokio::io::stdin();
    let mut inbound = vec![0u8; 16 * 1024];
    let mut outbound = vec![0u8; 16 * 1024];

    // Every chunk is flushed as it arrives. `tokio::io::copy` would be shorter
    // and wrong: it flushes only at EOF, so a request/response protocol stalls
    // waiting for a buffer that fills only when the conversation continues —
    // which it cannot, because the answer is what is being withheld.
    loop {
        tokio::select! {
            read = stdin.read(&mut inbound) => {
                let read = read.map_err(CliError::internal)?;
                if read == 0 {
                    break;
                }
                to_daemon
                    .write_all(&inbound[..read])
                    .await
                    .map_err(CliError::internal)?;
                to_daemon.flush().await.map_err(CliError::internal)?;
            }
            read = from_daemon.read(&mut outbound) => {
                let read = read.map_err(CliError::internal)?;
                if read == 0 {
                    break;
                }
                out.write_all(&outbound[..read]).map_err(CliError::internal)?;
                out.flush().map_err(CliError::internal)?;
            }
        }
    }
    Ok(())
}

fn tunnel(target: Option<String>, exec: bool) -> Result<Outcome, CliError> {
    let local_endpoint = meltemi_client::paths::endpoint();
    let plan = crate::tunnel::compose(cfg!(windows), &local_endpoint, target.as_deref())
        .map_err(|refusal| CliError::usage(format!("{} — {}", refusal.reason, refusal.remedy)))?;

    if exec {
        // `--exec` runs the user's OWN ssh, visible (inherited stdio), never a
        // silent background tunnel. A placeholder target cannot be dialed.
        if target.is_none() {
            return Err(CliError::usage(
                "`tunnel --exec` needs a target: meltemi tunnel <user@host> --exec",
            ));
        }
        // Exactly the arguments that were printed: one source for both.
        let status = std::process::Command::new("ssh")
            .args(&plan.ssh_args)
            .status()
            .map_err(|e| CliError::internal(format!("could not launch ssh: {e}")))?;
        // How it ended is said either way, and a tunnel that died is never
        // reported as a success (acceso-remoto-afinado D6).
        return match crate::tunnel::ending(status.code()) {
            Ok(ended) => Ok(Outcome {
                human: format!("ran `{}`\n{ended}", plan.ssh_command),
                json: json!({
                    "sshCommand": plan.ssh_command,
                    "executed": true,
                    "exitCode": status.code(),
                }),
            }),
            Err(down) => Err(CliError::tunnel_down(format!(
                "ran `{}`\n{down}",
                plan.ssh_command
            ))),
        };
    }

    let human = format!(
        "Reverse-forward this daemon ({}) to a remote host with your own ssh:\n\n  {}\n\n\
         …or add this to ~/.ssh/config and run `ssh -N meltemi-tunnel`:\n\n{}\n{}",
        plan.local_endpoint, plan.ssh_command, plan.config_snippet, plan.note,
    );
    Ok(Outcome {
        human,
        json: json!({
            "sshCommand": plan.ssh_command,
            "configSnippet": plan.config_snippet,
            "localEndpoint": plan.local_endpoint,
            "remoteEndpoint": plan.remote_endpoint,
            "note": plan.note,
            "executed": false,
        }),
    })
}

/// Human rendering of a propose result: a stable lowercase status word, the
/// normalized artifact path, and — when the turn denied any permission — a
/// visible warning that the proposal may be incomplete (honesty H1/H4/H5).
fn render_propose(result: &ProposeResult) -> String {
    let mut out = format!(
        "proposed `{}` [{}]\n{}",
        result.change_name,
        status_word(result.status),
        result.proposal_path
    );
    if result.denied_permissions > 0 {
        out.push_str(&format!(
            "\nwarning: {} permission request(s) denied — the proposal may be incomplete",
            result.denied_permissions
        ));
    }
    out
}

/// The stable, lowercase word for a turn status (never the capitalized Debug
/// form). Mirrors the contract's snake_case serialization.
fn status_word(status: meltemi_proto::TurnStatus) -> String {
    serde_json::to_value(status)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| "unknown".to_string())
}

/// Human rendering of the session list: state word, id, agent, and a
/// `resumable` marker, most recent first.
fn render_sessions(result: &SessionListResult) -> String {
    use std::fmt::Write;
    let mut out = format!("{} session(s)", result.sessions.len());
    for session in &result.sessions {
        let state = session_state_word(session.state);
        let _ = write!(
            out,
            "\n  {state:<12}  {}  {}",
            session.session_id,
            session.agent_command.join(" ")
        );
        if session.resumable {
            let _ = write!(out, "  (resumable)");
        }
    }
    out
}

/// The stable lowercase word for a session state.
fn session_state_word(state: meltemi_proto::SessionState) -> String {
    serde_json::to_value(state)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| "unknown".to_string())
}

/// Human rendering of a context-projection report: which targets were written
/// vs already current, with a short fingerprint.
fn render_project(result: &ContextProjectResult) -> String {
    use std::fmt::Write;
    let written = result.targets.iter().filter(|t| t.written).count();
    let mut out = format!(
        "projected context — {} target(s), {} written",
        result.targets.len(),
        written
    );
    for target in &result.targets {
        let word = if target.written {
            "written    "
        } else {
            "up-to-date "
        };
        let short: String = target.fingerprint.chars().take(12).collect();
        let _ = write!(out, "\n  {word}  {}  {short}", target.path);
    }
    out
}

/// Whether the entry's PILOT layer — the one a launch runs — was found beside
/// the daemon rather than on the user's machine (adaptadores-propios-acp D8).
/// The pilot is the adapter when the entry has one, its single layer otherwise.
fn pilot_is_bundled(layers: &[meltemi_proto::FleetLayer]) -> bool {
    layers
        .iter()
        .find(|layer| layer.kind == meltemi_proto::FleetLayerKind::Adapter)
        .or_else(|| layers.first())
        .is_some_and(|layer| layer.source == Some(meltemi_proto::FleetLayerSource::Bundled))
}

/// The verified level in words, with the version it was measured against when
/// the run recorded one (codex-al-dia design D11).
fn verified_words(agent: &crate::shell::live::FleetRow) -> String {
    match (agent.verified_level, &agent.verified_version) {
        (Some(level), Some(version)) => format!("verified L{level} with {version}"),
        (Some(level), None) => format!("verified L{level}"),
        (None, _) => "unverified".to_string(),
    }
}

/// The state of an agent in one word or two, the same vocabulary `fleet/list`
/// publishes.
fn fleet_state_word(agent: &crate::shell::live::FleetRow) -> &'static str {
    use meltemi_proto::FleetInstallState as State;
    match agent.install_state {
        Some(State::Ready) => "ready",
        Some(State::AdapterMissing) => "adapter missing",
        Some(State::CliMissing) => "provider CLI missing",
        Some(State::NotLaunchable) => "installed, not launchable",
        Some(State::NotDetected) => "not installed",
        None if agent.detected => "ready",
        None => "not installed",
    }
}

/// One agent of the fleet: its state, its declared level and what it was
/// verified with, its identifier and its name, then the detected path and the
/// marker of the project's agent. Under it, when it is not ready, which layer
/// is missing and how to fix it (flota-deteccion-guia D8): a bare "not
/// installed" is not a diagnosis.
fn render_fleet_agent(
    out: &mut String,
    agent: &crate::shell::live::FleetRow,
    indent: &str,
    id_width: usize,
) {
    use std::fmt::Write;
    let _ = write!(
        out,
        "\n{indent}{:<25}  L{} ({})  {:<id_width$}  {}",
        fleet_state_word(agent),
        agent.level,
        verified_words(agent),
        agent.id,
        agent.name
    );
    if let Some(path) = &agent.binary_path {
        let _ = write!(out, " — {path}");
        // Where the pilot binary came from, when it came with Meltemi: a
        // path the user never installed deserves to say so
        // (adaptadores-propios-acp D8).
        if pilot_is_bundled(&agent.layers) {
            let _ = write!(out, " (bundled with Meltemi)");
        }
    }
    if agent.configured {
        let _ = write!(out, " (configured)");
    }
    if agent
        .install_state
        .is_some_and(|state| state != meltemi_proto::FleetInstallState::Ready)
    {
        for layer in &agent.layers {
            let kind = match layer.kind {
                meltemi_proto::FleetLayerKind::Cli => "cli",
                meltemi_proto::FleetLayerKind::Adapter => "adapter",
            };
            let found = if layer.detected {
                if layer.evidence_only {
                    "shim only"
                } else if layer.source == Some(meltemi_proto::FleetLayerSource::Bundled) {
                    "found (bundled)"
                } else {
                    "found"
                }
            } else if layer.bundled {
                "missing (bundled with Meltemi)"
            } else {
                "missing"
            };
            let _ = write!(out, "\n{indent}    {kind:<8} {:<22} {found}", layer.bin);
            if let Some(path) = &layer.binary_path {
                let _ = write!(out, " — {path}");
            }
        }
        if let Some(remedy) = &agent.remedy {
            let _ = write!(out, "\n{indent}    remedy: {remedy}");
        }
        if let Some(note) = &agent.legal_note {
            let _ = write!(out, "\n{indent}    note: {note}");
        }
    }
}

/// A configuration by its name and, when it differs, its identifier.
fn config_named(config: &crate::shell::live::FleetRow) -> String {
    if config.name == config.id {
        config.name.clone()
    } else {
        format!("{} ({})", config.name, config.id)
    }
}

/// Human rendering of the fleet catalog, grouped (flota-en-arbol design D9):
/// each agent in sight followed by its configurations, with name and
/// identifier, then the agents that are not installed, each with its remedy,
/// and the configurations whose agent the catalog does not know. The same tree
/// the Fleet view of the shell draws, built by the same module.
fn render_fleet(fleet: &FleetListResult) -> String {
    use std::fmt::Write;
    let rows: Vec<crate::shell::live::FleetRow> =
        fleet.agents.iter().cloned().map(Into::into).collect();
    let tree = crate::shell::fleet_tree::build(&rows);
    let mut out = String::new();
    let _ = write!(
        out,
        "registry {} — {} agent(s) installed, {} not installed",
        fleet.registry_version,
        tree.installed(),
        tree.absent.len()
    );
    let id_width = rows
        .iter()
        .filter(|row| !row.profile)
        .map(|row| row.id.len())
        .max()
        .unwrap_or(0);
    let config_width = rows
        .iter()
        .filter(|row| row.profile)
        .map(|row| config_named(row).chars().count())
        .chain(["default".len()])
        .max()
        .unwrap_or(0);
    for node in &tree.agents {
        render_fleet_agent(&mut out, node.agent, "  ", id_width);
        // The default first: the folder the CLI uses when it is told no other.
        if node.installed {
            let _ = write!(out, "\n      {:<config_width$}  account", "default");
        }
        for config in &node.configs {
            let _ = write!(
                out,
                "\n      {:<config_width$}  {}",
                config_named(config),
                if crate::shell::fleet_tree::is_hand_written(config) {
                    "written by hand"
                } else {
                    "account"
                }
            );
        }
    }
    if !tree.absent.is_empty() {
        let _ = write!(out, "\nnot installed ({})", tree.absent.len());
        for agent in &tree.absent {
            render_fleet_agent(&mut out, agent, "  ", id_width);
        }
    }
    if !tree.orphans.is_empty() {
        let _ = write!(out, "\nno agent in the catalog ({})", tree.orphans.len());
        for config in &tree.orphans {
            let _ = write!(
                out,
                "\n      {:<config_width$}  points to {}, which is not in the catalog",
                config_named(config),
                config.underlying_agent.as_deref().unwrap_or("?")
            );
        }
    }
    out
}

/// Human rendering of the daemon status.
fn render_status(status: &StatusResult) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let _ = write!(
        out,
        "daemon {} — uptime {}s — {} session(s)",
        status.daemon_version,
        status.uptime_seconds,
        status.sessions.len()
    );
    for session in &status.sessions {
        let _ = write!(
            out,
            "\n  {} [{:?}] {}",
            session.session_id,
            session.state,
            session.agent_command.join(" ")
        );
    }
    out
}

/// Human rendering of the managed worktree list: branch, agent and path, with a
/// `race` marker when more than one competes on the same task.
fn render_worktrees(result: &WorktreeListResult) -> String {
    use std::fmt::Write;
    let mut out = format!("{} managed worktree(s)", result.worktrees.len());
    for w in &result.worktrees {
        let _ = write!(
            out,
            "\n  {}  {}/{}  {}  {}",
            if w.competitor { "race " } else { "solo " },
            w.change,
            w.task,
            w.agent,
            w.path
        );
    }
    out
}

/// Human rendering of an assignment: the fixed base, then each parallel batch
/// (serialized batches show why), and every worktree created.
fn render_assign(result: &WorktreeAssignResult) -> String {
    use std::fmt::Write;
    let short: String = result.base_rev.chars().take(12).collect();
    let mut out = format!(
        "assigned {} worktree(s) from base {short} — {} batch(es)",
        result.worktrees.len(),
        result.batches.len()
    );
    for (i, batch) in result.batches.iter().enumerate() {
        let _ = write!(out, "\n  batch {}: {}", i + 1, batch.tasks.join(", "));
        if let Some(reason) = &batch.serialized_reason {
            let _ = write!(out, "  [{reason}]");
        }
    }
    for w in &result.worktrees {
        let marker = if w.competitor { "race " } else { "solo " };
        let _ = write!(out, "\n  {marker} {}  {}  {}", w.agent, w.branch, w.path);
    }
    out
}

/// Human rendering of a deployment: the mode, an autonomy/degradation notice,
/// and each task's outcome.
fn render_implement(result: &SddImplementResult) -> String {
    use std::fmt::Write;
    let mut out = format!(
        "implement ({} mode) — {} task(s) committed this run",
        result.mode,
        result.committed.len()
    );
    if let Some(reason) = &result.degraded {
        let _ = write!(out, "\n  ! autonomy degraded to supervised: {reason}");
    } else if result.autonomous {
        let _ = write!(out, "\n  autonomous");
    }
    for t in &result.tasks {
        let sha = t
            .sha
            .as_deref()
            .map(|s| format!(" ({})", &s[..s.len().min(12)]))
            .unwrap_or_default();
        let _ = write!(out, "\n  [{}] {} {}{sha}", t.status, t.id, t.description);
    }
    out
}

/// Human rendering of a dispatch: the resolved binary + source, the worktree,
/// the commit outcome, and the explicit "tasks.md untouched" line.
fn render_dispatch(result: &WorktreeDispatchResult) -> String {
    use std::fmt::Write;
    let r = &result.resolution;
    let source = serde_json::to_value(r.source)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    let profile = r
        .profile
        .as_deref()
        .map(|p| format!(" profile={p}"))
        .unwrap_or_default();
    let mut out = format!(
        "dispatch {}/{} [{}] -> {} (source={source}{profile}, L{})",
        result.change, result.task, result.agent, r.binary, r.level
    );
    let _ = write!(out, "\n  worktree: {}", result.worktree);
    if result.committed {
        let sha = result.sha.as_deref().unwrap_or("");
        let _ = write!(
            out,
            "\n  committed {} ({} file(s))",
            &sha[..sha.len().min(12)],
            result.changed_files.len()
        );
    } else {
        let _ = write!(out, "\n  nothing committed ({:?})", result.status);
    }
    let _ = write!(
        out,
        "\n  tasks.md untouched (a competitor does not own the task)"
    );
    out
}

/// Human rendering of the change listing: state columns per change.
///
/// The summary carries the one figure nobody could get from the old listing
/// without reading every row: how many changes are waiting on a human. Colour
/// is decoration over words and figures that already say the same thing
/// (salida-que-se-lee D3, D5).
fn render_changes(result: &ChangeListResult, painting: bool) -> String {
    use std::fmt::Write;
    let active = result.changes.iter().filter(|c| !c.archived).count();
    let waiting = result
        .changes
        .iter()
        .filter(|c| !c.archived && c.gate_pending)
        .count();

    let mut out = paint(painting, Paint::Bold, "Changes");
    let _ = write!(
        out,
        "\n  {} total · {} active · {} archived · {}\n",
        result.changes.len(),
        paint(painting, Paint::Green, &active.to_string()),
        result.changes.len() - active,
        if waiting == 0 {
            "none awaiting you".to_string()
        } else {
            paint(
                painting,
                Paint::Yellow,
                &format!("{waiting} awaiting your decision"),
            )
        }
    );

    // Each counter column is as wide as its widest ratio, so the names below
    // start on one line rather than stepping to the right (design D5).
    let widths = result.changes.iter().filter(|c| !c.archived).fold(
        (1usize, 1usize, 1usize),
        |(t, r, v), c| {
            (
                t.max(format!("{}/{}", c.tasks_done, c.tasks_total).len()),
                r.max(format!("{}/{}", c.review_decided, c.review_total).len()),
                v.max(format!("{}/{}", c.verified, c.verify_total).len()),
            )
        },
    );
    let (tasks_w, review_w, verify_w) = widths;

    for c in &result.changes {
        if c.archived {
            let _ = write!(
                out,
                "\n  {}  {}  {}",
                paint(painting, Paint::Dim, "archived"),
                c.archived_at.as_deref().unwrap_or("—"),
                paint(painting, Paint::Dim, &c.name)
            );
        } else {
            let a = &c.artifacts;
            let art: String = [
                (a.proposal, 'P'),
                (a.design, 'D'),
                (a.specs, 'S'),
                (a.tasks, 'T'),
            ]
            .iter()
            .map(|(present, ch)| if *present { *ch } else { '·' })
            .collect();
            // A pending authoring gate is what awaits a human right now, so it
            // rides with the name instead of hiding in a column (sesion-esperando).
            let gate = match (c.gate_pending, c.gate_artifact.as_deref()) {
                (true, Some(artifact)) => format!("  <- gate: {artifact} awaits you"),
                (true, None) => "  <- gate awaits you".to_string(),
                (false, _) => String::new(),
            };
            // A counter is painted by what its own figures already say: green
            // when it is done, dim when there is nothing to do, plain while it
            // is in progress. Remove the colour and the ratio still says it.
            // Padded BEFORE painting: escapes have no width, so padding a
            // painted string aligns the escapes instead of the digits.
            let counter = |done: u32, total: u32, width: usize| {
                let text = format!("{:width$}", format!("{done}/{total}"));
                if total == 0 {
                    paint(painting, Paint::Dim, &text)
                } else if done >= total {
                    paint(painting, Paint::Green, &text)
                } else {
                    text
                }
            };
            let _ = write!(
                out,
                "\n  {}  {}  tasks {}  review {}  verify {}  {}{}",
                paint(painting, Paint::Green, "active  "),
                paint(painting, Paint::Blue, &art),
                counter(c.tasks_done, c.tasks_total, tasks_w),
                counter(c.review_decided, c.review_total, review_w),
                counter(c.verified, c.verify_total, verify_w),
                // The name is the last column, so it is never padded: trailing
                // spaces are invisible noise a terminal cannot use.
                paint(painting, Paint::Bold, &c.name),
                paint(painting, Paint::Yellow, &gate)
            );
        }
    }
    out
}

/// Human rendering of a change: which artifacts are present and its deltas.
fn render_change_show(result: &ChangeShowResult) -> String {
    use std::fmt::Write;
    let mut out = format!("change `{}`", result.name);
    let _ = write!(
        out,
        "\n  artifacts: {}",
        result
            .artifacts
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    for d in &result.deltas {
        let reqs = d.content.matches("### Requirement:").count();
        let _ = write!(out, "\n  delta: {} ({reqs} requirement(s))", d.capability);
    }
    out
}

/// The workshop, said with words: created or re-encountered, and from where.
fn render_workspace(result: &ChangeWorkspaceResult) -> String {
    let verdict = if result.reencountered {
        format!("re-encountered the workshop of `{}`", result.change)
    } else {
        format!(
            "created the workshop of `{}` from the tip of `{}`",
            result.change, result.base_branch
        )
    };
    format!(
        "{verdict}
  branch  {}
  path    {}",
        result.branch, result.path
    )
}

/// The landing: the preview reads as a promise, the merge as a fact.
fn render_land(result: &ChangeLandResult) -> String {
    use std::fmt::Write;
    let mut out = if result.landed {
        let sha = result.merge_sha.as_deref().unwrap_or("?");
        format!(
            "landed `{}` on `{}` (merge {sha})",
            result.branch, result.base_branch
        )
    } else {
        format!(
            "would land `{}` on `{}` — add `confirm` to merge",
            result.branch, result.base_branch
        )
    };
    let _ = write!(
        out,
        "
  {} commit(s), {} file(s)",
        result.commits.len(),
        result.files.len()
    );
    for c in &result.commits {
        let _ = write!(
            out,
            "
  {}  {}",
            c.sha, c.title
        );
    }
    if !result.files.is_empty() {
        let _ = write!(
            out,
            "
  files:"
        );
        for f in &result.files {
            let _ = write!(
                out,
                "
    {f}"
            );
        }
    }
    out
}

/// Human rendering of the living-truth capability list.
///
/// Opens with the totals that would otherwise be added by eye, and takes its
/// column widths from the content so thirty-six rows read vertically. Colour
/// marks nothing the figures do not already say (salida-que-se-lee D5).
fn render_spec_list(result: &SpecListResult, painting: bool) -> String {
    use std::fmt::Write;
    let requirements: u32 = result.specs.iter().map(|s| s.requirements).sum();
    let scenarios: u32 = result.specs.iter().map(|s| s.scenarios).sum();

    let mut out = paint(painting, Paint::Bold, "Living truth");
    let _ = write!(
        out,
        "\n  {} capabilities · {requirements} requirements · {scenarios} scenarios\n",
        result.specs.len()
    );

    // Widths from the content, never a fixed number the first long name breaks.
    let name_w = result
        .specs
        .iter()
        .map(|s| s.capability.chars().count())
        .max()
        .unwrap_or(0);
    let req_w = result
        .specs
        .iter()
        .map(|s| s.requirements.to_string().len())
        .max()
        .unwrap_or(1);
    for s in &result.specs {
        // Padded before painting: escapes have no width, and padding a painted
        // string would align the escapes instead of the letters.
        let name = format!("{:name_w$}", s.capability);
        let _ = write!(
            out,
            "\n  {}  {:>req_w$} req  {} scenarios",
            paint(painting, Paint::Cyan, &name),
            s.requirements,
            s.scenarios
        );
    }
    out
}

/// Human rendering of one living capability: its requirements and scenarios.
fn render_spec_show(result: &SpecShowResult) -> String {
    use std::fmt::Write;
    let scenarios: usize = result.requirements.iter().map(|r| r.scenarios.len()).sum();
    let mut out = format!(
        "capability `{}` — {} requirement(s), {scenarios} scenario(s)",
        result.capability,
        result.requirements.len()
    );
    for r in &result.requirements {
        let _ = write!(out, "\n  # {}", r.name);
        for s in &r.scenarios {
            let _ = write!(out, "\n    - {}", s.name);
        }
    }
    out
}

/// Human rendering of a validation: clean, or the findings by capability.
fn render_validate(result: &SddValidateResult) -> String {
    use std::fmt::Write;
    let head = match (&result.scope[..], &result.target) {
        ("change", Some(t)) => format!("validate change `{t}`"),
        _ => "validate living truth".to_string(),
    };
    if result.clean {
        return format!("{head} — clean");
    }
    let mut out = format!("{head} — {} finding(s)", result.diagnostics.len());
    for d in &result.diagnostics {
        let _ = write!(
            out,
            "\n  ! [{}] {} ({})",
            d.capability, d.message, d.location
        );
    }
    out
}

/// Human rendering of a verification checklist: a per-scenario status word and
/// a coverage summary.
fn render_verify(result: &SddVerifyResult) -> String {
    use std::fmt::Write;
    let mut out = format!(
        "verify — {}/{} scenario(s) verified{}",
        result.verified,
        result.total,
        if result.complete { " (complete)" } else { "" }
    );
    for s in &result.scenarios {
        let _ = write!(out, "\n  [{}] {}/{}", s.status, s.requirement, s.scenario);
        if let Some(note) = &s.note {
            let _ = write!(out, " — {note}");
        }
    }
    out
}

/// Human rendering of an archive report: the folded capabilities, where the
/// change was preserved, any exceptions, and whether the projection refreshed.
fn render_archive(result: &SddArchiveResult) -> String {
    use std::fmt::Write;
    let mut out = format!(
        "archived — folded {} capabilit(y/ies) into the living truth",
        result.capabilities.len()
    );
    for c in &result.capabilities {
        let _ = write!(out, "\n  + {c}");
    }
    let _ = write!(out, "\n  preserved at {}", result.archived_to);
    if result.projection_regenerated {
        let _ = write!(out, "\n  projection regenerated");
    }
    for e in &result.excepted {
        let _ = write!(out, "\n  excepted: {e}");
    }
    out
}

/// Human rendering of a per-task commit: preview vs applied, the guaranteed
/// message, changed files, and any scope deviations (never hidden).
fn render_commit(result: &CommitTaskResult) -> String {
    use std::fmt::Write;
    let mut out = if result.committed {
        match &result.sha {
            Some(sha) => format!("committed {}", &sha[..sha.len().min(12)]),
            None => "committed".to_string(),
        }
    } else {
        "preview (nothing committed) — re-run with a trailing `confirm` to apply".to_string()
    };
    let _ = write!(out, "\n--- message ---\n{}", result.message.trim_end());
    let _ = write!(
        out,
        "\n--- {} file(s) changed ---",
        result.changed_files.len()
    );
    for f in &result.changed_files {
        let _ = write!(out, "\n  {f}");
    }
    if !result.deviations.is_empty() {
        let _ = write!(
            out,
            "\n! {} path(s) outside the declared scope (corrective step available):",
            result.deviations.len()
        );
        for d in &result.deviations {
            let _ = write!(out, "\n  ! {d}");
        }
    }
    out
}

/// Human rendering of the checkpoint list: change/task/agent, short ref, moment,
/// and a count of irreversible out-of-tree operations when present.
fn render_checkpoints(result: &CheckpointListResult) -> String {
    use std::fmt::Write;
    let mut out = format!("{} checkpoint(s)", result.checkpoints.len());
    for c in &result.checkpoints {
        let short = c.git_ref.rsplit('/').next().unwrap_or(&c.git_ref);
        let _ = write!(
            out,
            "\n  {}/{}-{}  {short}  {}",
            c.change, c.task, c.agent, c.created_at
        );
        if !c.irreversible.is_empty() {
            let _ = write!(out, "  ({} irreversible)", c.irreversible.len());
        }
    }
    out
}

/// Human rendering of a reversion result with its honest scope: complete vs
/// partial, and the out-of-tree operations that remain in effect.
fn render_revert(result: &CheckpointRevertResult) -> String {
    use std::fmt::Write;
    let mut out = if result.scope.complete {
        "reverted — worktree restored completely".to_string()
    } else {
        "reverted — worktree restored, but NOT a total reversion".to_string()
    };
    for op in &result.scope.irreversible {
        let _ = write!(out, "\n  irreversible: {op}");
    }
    out
}

/// Human rendering of a race: per lane, who ran it and how it ended, then the
/// full diff against that lane's base, ready for an assisted merge decision.
/// Anything the daemon did not report is a dash — the scriptable surface shows
/// the same truth the boards do, and invents no more of it than they do
/// (tablero-de-carrera design D1).
fn render_race(result: &WorktreeDiffResult) -> String {
    use std::fmt::Write;
    let short = |rev: &str| rev.chars().take(12).collect::<String>();
    let mut out = format!(
        "{} competitor(s) against base {}",
        result.competitors.len(),
        short(&result.base_rev)
    );
    for c in &result.competitors {
        let _ = write!(
            out,
            "\n\n=== {} ({} file(s) changed) — {}",
            c.agent,
            c.changed_files.len(),
            c.path
        );

        // Who ran the lane. A lane nobody dispatched says so once, rather than
        // printing four dashes that read like a broken record.
        match c.session_id.as_deref() {
            None => {
                let _ = write!(out, "\n  ran by: — (no dispatch on record)");
            }
            Some(session) => {
                let source = c
                    .source
                    .and_then(|s| serde_json::to_value(s).ok())
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_else(|| "—".to_string());
                let level = c
                    .level
                    .map(|l| format!("L{l}"))
                    .unwrap_or_else(|| "—".to_string());
                let _ = write!(
                    out,
                    "\n  ran by: source={source} profile={} {level}  session {session}",
                    c.profile.as_deref().unwrap_or("—")
                );
            }
        }

        // What the lane holds now. `committed` unknown is a dash too: the
        // daemon states it, so a missing one is a fact about the answer.
        let state = match (c.committed, c.sha.as_deref()) {
            (Some(true), Some(sha)) => format!("committed {}", short(sha)),
            (Some(true), None) => "committed".to_string(),
            (Some(false), _) => "not committed".to_string(),
            (None, _) => "—".to_string(),
        };
        let _ = write!(
            out,
            "\n  state: {state}  base {}",
            c.base_rev.as_deref().map(short).unwrap_or("—".to_string())
        );

        let _ = write!(
            out,
            "\n{}",
            if c.diff.is_empty() {
                "(no changes)"
            } else {
                c.diff.trim_end()
            }
        );
    }
    out
}

#[cfg(test)]
mod tests {
    // Scenario: Las superficies muestran lo reportado como cifra del agente
    #[test]
    fn the_agents_report_reads_as_the_agents_figures() {
        let activity = serde_json::json!({
            "sessions": 2, "sessionsClosed": 2, "sessionsOpen": 0,
            "activeSeconds": 10, "prompts": 2, "permissionsRequested": 0,
            "permissionsApproved": 0, "permissionsDenied": 0,
            "permissionsExpired": 0, "humanEdits": 0, "commits": 0,
            "checkpoints": 0, "errors": 0
        });
        let result: meltemi_proto::AnalyticsUsageResult =
            serde_json::from_value(serde_json::json!({
                "cells": [
                    {
                        "projectKey": "k", "projectRoot": "/repo", "agent": "opencode",
                        "period": "total", "activity": activity,
                        "coverage": {
                            "measuredSessions": 0, "unreportedSessions": 2,
                            "reasons": [{
                                "kind": "protocol_carries_context_not_consumption",
                                "sessions": 2
                            }]
                        },
                        "agentReport": {
                            "sessions": 2, "contextUsed": 3000, "contextSize": 200000,
                            "cost": [
                                { "currency": "EUR", "amount": 0.5, "sessions": 1 },
                                { "currency": "USD", "amount": 0.30000000000000004, "sessions": 1 }
                            ]
                        }
                    },
                    {
                        "projectKey": "k", "projectRoot": "/repo", "agent": "gemini",
                        "period": "total", "activity": activity,
                        "coverage": { "measuredSessions": 0, "unreportedSessions": 2 },
                        "agentReport": { "sessions": 1, "contextUsed": 10, "contextSize": 100 }
                    }
                ],
                "totals": {
                    "cells": 2, "activity": activity,
                    "coverage": { "measuredSessions": 0, "unreportedSessions": 4 },
                    "agentReport": {
                        "sessions": 3,
                        "cost": [
                            { "currency": "EUR", "amount": 0.5, "sessions": 1 },
                            { "currency": "USD", "amount": 0.3, "sessions": 1 }
                        ]
                    }
                },
                "truncated": false,
                "disclosure": ["agent-reported-context-and-cost"]
            }))
            .expect("a usage answer");
        let out = super::render_usage(&result);
        assert!(
            out.contains(
                "reported by the agent (2 session(s)): context max 3000 of 200000; \
                 cost 0.5 EUR (1 session(s)), 0.3 USD (1 session(s))"
            ),
            "the figures are the agent's, one per currency, rounded: {out}"
        );
        assert!(
            out.contains("context max 10 of 100; cost - not reported"),
            "a cost nobody reported is absent, not zero: {out}"
        );
        assert!(
            out.contains("reported by the agents in total (3 session(s)): cost 0.5 EUR"),
            "{out}"
        );
        assert!(
            out.contains("Meltemi only sums the cost per currency"),
            "and the disclosure says so with the numbers: {out}"
        );
    }

    // Scenario: El CLI dice el modelo que rigió
    #[test]
    fn the_free_session_says_the_model_and_effort_that_governed() {
        let result = |model: Option<&str>, effort: Option<&str>| {
            let mut value = serde_json::json!({
                "sessionId": "s-1",
                "agentCommand": ["mock-agent"],
                "status": "completed",
                "deniedPermissions": 0,
                "checkpointRef": "refs/meltemi/checkpoints/x",
            });
            if let Some(model) = model {
                value["model"] = model.into();
            }
            if let Some(effort) = effort {
                value["effort"] = effort.into();
            }
            serde_json::from_value::<meltemi_proto::SessionStartResult>(value)
                .expect("a start result")
        };
        let out = super::render_session(&result(Some("slow"), Some("high")));
        assert!(out.contains("model: slow · effort: high"), "{out}");
        let out = super::render_session(&result(Some("slow"), None));
        assert!(
            out.contains("model: slow") && !out.contains("effort"),
            "{out}"
        );
        // Nothing declared, nothing said — never an invented default.
        let out = super::render_session(&result(None, None));
        assert!(!out.contains("model") && !out.contains("effort"), "{out}");
    }

    #[test]
    fn usage_names_the_empty_turns_only_where_there_are_some() {
        // Scenario: Las superficies muestran los turnos vacíos
        let activity = |empty: u32| {
            serde_json::json!({
                "sessions": 1, "sessionsClosed": 1, "sessionsOpen": 0,
                "activeSeconds": 10, "prompts": 1, "permissionsRequested": 0,
                "permissionsApproved": 0, "permissionsDenied": 0,
                "permissionsExpired": 0, "humanEdits": 0, "commits": 0,
                "checkpoints": 0, "errors": 0, "emptyTurns": empty
            })
        };
        let cell = |profile: &str, empty: u32| {
            serde_json::json!({
                "projectKey": "k", "projectRoot": "/repo", "agent": "opencode",
                "profile": profile, "period": "2026-09", "activity": activity(empty),
                "coverage": { "measuredSessions": 0, "unreportedSessions": 0, "reasons": [] }
            })
        };
        let result: meltemi_proto::AnalyticsUsageResult =
            serde_json::from_value(serde_json::json!({
                "cells": [cell("free", 2), cell("paid", 0)],
                "unattributed": [],
                "totals": {
                    "cells": 2,
                    "activity": activity(2),
                    "coverage": { "measuredSessions": 0, "unreportedSessions": 0 }
                },
                "truncated": false,
                "disclosure": []
            }))
            .expect("a usage answer");
        let out = super::render_usage(&result);
        assert_eq!(
            out.matches("empty turn(s)").count(),
            1,
            "named once, for the cell that has them: {out}"
        );
        assert!(out.contains("2 empty turn(s)"), "{out}");
    }

    #[test]
    fn the_fleet_says_which_version_a_level_was_verified_against() {
        // Scenario: El catálogo nombra la versión medida
        let fleet: super::FleetListResult = serde_json::from_value(serde_json::json!({
            "registryVersion": "2026-09-24",
            "agents": [
                {"id": "codex-cli", "displayName": "Codex CLI", "source": "registry",
                 "integrationLevel": 2, "verifiedLevel": 2, "verifiedAt": "2026-09-24T12:00:00Z",
                 "verifiedVersion": "0.156.1", "detected": true, "configured": false},
                {"id": "other", "displayName": "Other", "source": "registry",
                 "integrationLevel": 1, "detected": false, "configured": false}
            ]
        }))
        .expect("a fleet listing");
        let out = super::render_fleet(&fleet);
        assert!(out.contains("verified L2 with 0.156.1"), "{out}");
        assert!(out.contains("unverified"), "{out}");
    }

    #[test]
    fn the_fleet_lists_each_configuration_under_its_agent() {
        // Scenario: Las configuraciones se listan bajo su agente
        let agent = |id: &str, name: &str, state: &str| {
            serde_json::json!({
                "id": id, "displayName": name, "source": "registry", "integrationLevel": 2,
                "detected": state == "ready", "configured": id == "claude-code",
                "installState": state,
                "remedy": if state == "ready" { serde_json::Value::Null } else {
                    serde_json::json!(format!("install {id} and refresh")) },
            })
        };
        let config = |id: &str, name: &str, under: &str, origin: &str| {
            serde_json::json!({
                "id": id, "displayName": name, "source": "profile", "integrationLevel": 2,
                "detected": true, "configured": false, "underlyingAgent": under,
                "origin": origin, "installState": "ready",
            })
        };
        let mut agents = vec![
            agent("gemini-cli", "Gemini CLI", "not_detected"),
            agent("claude-code", "Claude Code", "ready"),
            agent("codex-cli", "Codex CLI", "adapter_missing"),
            agent("aider", "Aider", "cli_missing"),
            config("trabajo", "Cuenta del trabajo", "claude-code", "managed"),
            config("equipo-b", "equipo-b", "claude-code", "user"),
            config("fantasma", "fantasma", "un-agente", "user"),
        ];
        // `remedy: null` is not a remedy the contract sends: leave it out.
        for row in &mut agents {
            if row["remedy"].is_null() {
                row.as_object_mut().unwrap().remove("remedy");
            }
        }
        let fleet: super::FleetListResult = serde_json::from_value(serde_json::json!({
            "registryVersion": "2026-10-28", "agents": agents,
        }))
        .expect("a fleet listing");
        let out = super::render_fleet(&fleet);
        let lines: Vec<&str> = out.lines().collect();
        let at = |needle: &str| {
            lines
                .iter()
                .position(|line| line.contains(needle))
                .unwrap_or_else(|| panic!("no line holds `{needle}`:\n{out}"))
        };
        assert_eq!(
            lines[0],
            "registry 2026-10-28 — 2 agent(s) installed, 2 not installed"
        );
        // The installed agent, then its configurations: the default first and
        // its own by name, each with its name and, when it differs, its
        // identifier.
        let claude = at("Claude Code");
        assert!(
            lines[claude].trim_start().starts_with("ready")
                && lines[claude].contains("claude-code")
                && lines[claude].ends_with("(configured)"),
            "{}",
            lines[claude]
        );
        assert_eq!(
            [
                lines[claude + 1].trim(),
                lines[claude + 2].trim(),
                lines[claude + 3].trim()
            ]
            .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" ")),
            [
                "default account",
                "Cuenta del trabajo (trabajo) account",
                "equipo-b written by hand",
            ]
        );
        // The one the person has and has to fix stays in sight, with how.
        let codex = at("Codex CLI");
        assert!(lines[codex].trim_start().starts_with("adapter missing"));
        assert!(codex > claude && at("remedy: install codex-cli and refresh") == codex + 1);
        assert_eq!(
            lines[codex + 2].split_whitespace().collect::<Vec<_>>(),
            ["default", "account"]
        );
        // The agents that are not installed come after, gathered, each with
        // its remedy: in the order of the catalog.
        let group = at("not installed (2)");
        assert!(group > codex);
        assert!(
            at("Gemini CLI") == group + 1
                && at("remedy: install gemini-cli and refresh") == group + 2
        );
        assert!(
            lines[at("Aider")]
                .trim_start()
                .starts_with("provider CLI missing")
        );
        assert!(at("Aider") > at("Gemini CLI"));
        // And a configuration whose agent is unknown is not dropped.
        let orphans = at("no agent in the catalog (1)");
        assert!(
            lines[orphans + 1].contains("fantasma")
                && lines[orphans + 1].contains("points to un-agente")
        );
    }

    use super::*;
    use meltemi_proto::{FleetResolutionSource, WorktreeCompetitorDiff};

    /// Strips every ANSI escape, so a painted rendering can be compared with
    /// the plain one letter for letter.
    fn undress(text: &str) -> String {
        let mut out = String::new();
        let mut chars = text.chars();
        while let Some(ch) = chars.next() {
            if ch == '\u{1b}' {
                // Every sequence this surface emits is a CSI ending in a
                // letter; skip to it.
                for inner in chars.by_ref() {
                    if inner.is_ascii_alphabetic() {
                        break;
                    }
                }
            } else {
                out.push(ch);
            }
        }
        out
    }

    fn change(name: &str, done: u32, total: u32, gate: bool) -> meltemi_proto::ChangeInfo {
        meltemi_proto::ChangeInfo {
            name: name.into(),
            archived: false,
            archived_at: None,
            artifacts: meltemi_proto::ChangeArtifacts {
                proposal: true,
                design: true,
                specs: true,
                tasks: true,
            },
            tasks_done: done,
            tasks_total: total,
            review_decided: 0,
            review_total: 2,
            verified: done,
            verify_total: total,
            gate_pending: gate,
            gate_artifact: gate.then(|| "tasks".to_string()),
        }
    }

    // Scenario: Sin color no se pierde información
    #[test]
    fn stripping_the_colour_removes_no_information() {
        let result = ChangeListResult {
            changes: vec![
                change("uno", 4, 4, false),
                change("dos-con-nombre-largo", 1, 9, true),
            ],
        };
        let painted = render_changes(&result, true);
        let plain = render_changes(&result, false);

        assert_ne!(painted, plain, "the painted rendering does carry escapes");
        assert_eq!(
            undress(&painted),
            plain,
            "colour is decoration: removing it leaves the same text"
        );

        // And each distinction the colour marks is marked by something else.
        assert!(plain.contains("active"), "state is a word");
        assert!(
            plain.contains("4/4") && plain.contains("1/9"),
            "progress is figures"
        );
        assert!(
            plain.contains("awaits you"),
            "a waiting gate says so in words"
        );
        assert!(
            plain.contains("PDST"),
            "artifacts are letters, absence a dot"
        );
    }

    // Scenario: El listado abre con su resumen
    #[test]
    fn the_change_listing_opens_with_totals_including_who_waits() {
        let result = ChangeListResult {
            changes: vec![change("uno", 4, 4, false), change("dos", 1, 9, true)],
        };
        let head = render_changes(&result, false);
        let summary = head.lines().nth(1).expect("a summary line");
        assert!(summary.contains("2 total"), "totals: {summary}");
        assert!(summary.contains("2 active"), "actives: {summary}");
        // The figure the old listing never gave without reading every row.
        assert!(
            summary.contains("1 awaiting your decision"),
            "how many wait on a human: {summary}"
        );

        // With nothing pending it says so rather than printing a zero.
        let calm = ChangeListResult {
            changes: vec![change("uno", 4, 4, false)],
        };
        assert!(render_changes(&calm, false).contains("none awaiting you"));
    }

    // Scenario: Las columnas se alinean con el contenido
    #[test]
    fn the_columns_align_to_the_widest_value_not_to_a_fixed_number() {
        let result = ChangeListResult {
            changes: vec![
                change("corto", 4, 4, false),
                change("otro", 111, 111, false),
            ],
        };
        let plain = render_changes(&result, false);
        let rows: Vec<&str> = plain
            .lines()
            .filter(|l| l.starts_with("  active"))
            .collect();
        assert_eq!(rows.len(), 2);
        // The name is the last column and starts at the same offset in both,
        // which is what makes the list readable vertically.
        let at = |row: &str, name: &str| row.find(name).expect("the name is on its row");
        assert_eq!(at(rows[0], "corto"), at(rows[1], "otro"));
        // And no row is padded past its last column.
        for row in rows {
            assert_eq!(row, row.trim_end(), "no trailing padding: {row:?}");
        }
    }

    fn lane(agent: &str) -> WorktreeCompetitorDiff {
        WorktreeCompetitorDiff {
            agent: agent.into(),
            path: format!("/repo/.meltemi/worktrees/dark-mode/1-1-{agent}"),
            changed_files: vec!["src/a.rs".into()],
            diff: "diff --git a/src/a.rs b/src/a.rs\n".into(),
            source: None,
            profile: None,
            level: None,
            session_id: None,
            committed: None,
            sha: None,
            base_rev: None,
        }
    }

    // Scenario: La calle declara procedencia, sesión y estado
    #[test]
    fn the_scriptable_race_shows_the_provenance_and_marks_what_it_lacks() {
        let dispatched = WorktreeCompetitorDiff {
            source: Some(FleetResolutionSource::Profile),
            profile: Some("work".into()),
            level: Some(2),
            session_id: Some("sess-1".into()),
            committed: Some(true),
            sha: Some("b".repeat(40)),
            base_rev: Some("a".repeat(40)),
            ..lane("claude")
        };
        let untouched = WorktreeCompetitorDiff {
            committed: Some(false),
            base_rev: Some("a".repeat(40)),
            diff: String::new(),
            changed_files: Vec::new(),
            ..lane("ghost")
        };
        let rendered = render_race(&WorktreeDiffResult {
            base_rev: "a".repeat(40),
            competitors: vec![dispatched, untouched],
        });

        assert!(
            rendered.contains("source=profile profile=work L2  session sess-1"),
            "the dispatched lane names who ran it and where: {rendered}"
        );
        assert!(
            rendered.contains("state: committed bbbbbbbbbbbb  base aaaaaaaaaaaa"),
            "and how it ended, shortened like every other rev: {rendered}"
        );
        // The lane nobody dispatched says that once, in words — not as four
        // dashes that read like a truncated record.
        assert!(
            rendered.contains("ran by: — (no dispatch on record)"),
            "absence is stated, never invented: {rendered}"
        );
        assert!(
            rendered.contains("state: not committed"),
            "what IS known about it still shows: {rendered}"
        );
        assert!(
            !rendered.contains("profile=ghost"),
            "no lane borrows a provenance it does not have: {rendered}"
        );
        // The diff itself is still the payload of the verb.
        assert!(rendered.contains("diff --git a/src/a.rs"));
        assert!(rendered.contains("(no changes)"));
    }

    #[test]
    fn a_lane_the_daemon_said_nothing_about_shows_dashes_rather_than_zeroes() {
        // A pre-change daemon (or any client of the previous shape) sends no
        // additive field at all. The renderer must not turn that into "not
        // committed at base 000000" — silence is silence.
        let rendered = render_race(&WorktreeDiffResult {
            base_rev: "a".repeat(40),
            competitors: vec![lane("claude")],
        });
        assert!(rendered.contains("state: —  base —"), "{rendered}");
    }

    /// What the daemon answers for a linked mesh of three machines.
    fn linked_identity() -> serde_json::Value {
        json!({
            "available": true,
            "user": "guillmar@mock.example",
            "provider": "https://headscale.askenaz.dev",
            "this": "mi-pc",
            "machines": [
                { "name": "mi-pc", "presence": "online", "system": "windows",
                  "thisMachine": true },
                { "name": "el-portatil", "presence": "online", "system": "macOS",
                  "thisMachine": false },
                { "name": "la-torre", "presence": "offline", "system": "linux",
                  "lastSeen": "2026-09-30T18:21:05Z", "thisMachine": false }
            ]
        })
    }

    // Scenario: Sin máquinas configuradas, dice cómo se configuran
    #[test]
    fn with_no_machines_it_says_how_to_have_some_and_is_not_an_error() {
        // Most people have one machine. That is the ordinary case, not a broken
        // one, so it answers with the shape of the configuration rather than a
        // complaint.
        let rendered = render_machines(&[], &[], "local");
        assert!(rendered.starts_with("no machines configured"), "{rendered}");
        assert!(rendered.contains("[[client.machines]]"), "{rendered}");
        assert!(rendered.contains("endpoint = \"local\""), "{rendered}");
        assert!(
            rendered.contains("exec:ssh"),
            "the remote shape too: {rendered}"
        );
    }

    // Scenario: machines imprime la lista y cuál está activa
    #[test]
    fn machines_marks_the_one_in_use_and_names_the_way_in() {
        let rows = vec![
            json!({
                "name": "esta", "configured": "local", "endpoint": "local",
                "via": null, "active": true
            }),
            json!({
                "name": "la-torre", "configured": "exec:ssh la-torre meltemi bridge",
                "endpoint": "exec:ssh la-torre meltemi bridge",
                "via": "ssh la-torre", "active": false
            }),
        ];
        let rendered = render_machines(&rows, &[], "local");
        assert!(
            rendered.contains("* esta"),
            "the active one is marked: {rendered}"
        );
        assert!(rendered.contains("  la-torre"), "{rendered}");
        assert!(
            rendered.contains("ssh la-torre"),
            "the way in is named, not the whole command: {rendered}"
        );
        // Listing only, and it says where switching is rather than leaving the
        // reader to guess that this verb cannot.
        assert!(rendered.contains(":machine <name>"), "{rendered}");
        assert!(rendered.contains("Settings"), "{rendered}");
    }

    #[test]
    fn an_endpoint_that_is_not_one_of_the_machines_is_said_rather_than_hidden() {
        // Ordinary with MELTEMI_ENDPOINT set, and confusing if left unsaid: no
        // row is marked and nothing explains why.
        let rows = vec![json!({
            "name": "esta", "configured": "local", "endpoint": "local",
            "via": null, "active": false
        })];
        let rendered = render_machines(&rows, &[], "/tmp/somewhere-else.sock");
        assert!(rendered.contains("not one of them"), "{rendered}");
        assert!(rendered.contains("somewhere-else"), "{rendered}");
    }

    #[test]
    fn a_refused_machine_is_reported_under_the_list() {
        let rendered = render_machines(&[], &["machine `x` was skipped: ...".to_string()], "local");
        assert!(rendered.contains("was skipped"), "{rendered}");
    }

    // Scenario: identity imprime quién y qué equipos
    #[test]
    fn identity_prints_who_the_provider_this_machine_and_presence_in_a_word() {
        let rendered = render_identity(&linked_identity());

        assert!(
            rendered.contains("guillmar@mock.example on https://headscale.askenaz.dev"),
            "{rendered}"
        );
        assert!(rendered.contains("this machine: mi-pc"), "{rendered}");
        // Presence in a word, not a glyph: this surface gets piped into other
        // programs, where `online` survives and a symbol does not.
        assert!(rendered.contains("online"), "{rendered}");
        assert!(rendered.contains("offline"), "{rendered}");
        assert!(
            rendered.contains("last seen 2026-09-30T18:21:05Z"),
            "only the one that is away carries a last-seen: {rendered}"
        );
        assert!(rendered.contains("(this machine)"), "{rendered}");
        // All three, and the names aligned so the column reads as a column.
        for name in ["mi-pc", "el-portatil", "la-torre"] {
            assert!(rendered.contains(name), "{name} missing from {rendered}");
        }
    }

    #[test]
    fn without_identity_the_render_reads_like_an_answer_and_not_an_empty_form() {
        // The refusal is an answer, so it says what is missing and what to do
        // instead of printing a stack of blank fields.
        let rendered = render_identity(&json!({
            "available": false,
            "reason": "not_configured",
            "remedy": "identity is off: add an [identity] table with `mesh` to your user config.toml"
        }));
        assert!(
            rendered.starts_with("no identity (not_configured)"),
            "{rendered}"
        );
        assert!(rendered.contains("[identity]"), "{rendered}");
        assert!(!rendered.contains("this machine:"), "{rendered}");
    }

    // Scenario: identity-link imprime el gesto y solo ejecuta a pedido
    #[test]
    fn the_gesture_prints_in_this_platforms_form_with_the_browser_hint() {
        let answered = json!({
            "command": "tailscale up --login-server https://headscale.askenaz.dev --hostname mi pc",
            "args": ["tailscale", "up", "--login-server",
                     "https://headscale.askenaz.dev", "--hostname", "mi pc"],
            "posix": "tailscale up --login-server https://headscale.askenaz.dev --hostname 'mi pc'",
            "powershell":
                "tailscale up --login-server https://headscale.askenaz.dev --hostname 'mi pc'",
            "opensBrowser": true,
            "loginServer": "https://headscale.askenaz.dev"
        });
        let rendered = render_identity_link(&answered);

        // The platform's own form, quoted — never the plain reading, which is the
        // one that breaks when pasted.
        let expected = if cfg!(windows) { "powershell" } else { "posix" };
        assert!(
            rendered.contains(answered[expected].as_str().expect("a form")),
            "{rendered}"
        );
        assert!(
            rendered.contains("'mi pc'"),
            "the quoted name is what gets printed: {rendered}"
        );
        // The browser is announced before it appears, and who holds the session
        // is said in the same breath.
        assert!(rendered.contains("opens your browser"), "{rendered}");
        assert!(rendered.contains("never runs this for you"), "{rendered}");
        assert!(
            rendered.contains("Login server: https://headscale.askenaz.dev"),
            "{rendered}"
        );
    }

    #[test]
    fn a_gesture_with_no_login_server_says_nothing_about_one() {
        let rendered = render_identity_link(&json!({
            "command": "tailscale up --hostname mi-pc",
            "args": ["tailscale", "up", "--hostname", "mi-pc"],
            "posix": "tailscale up --hostname mi-pc",
            "powershell": "tailscale up --hostname mi-pc",
            "opensBrowser": true
        }));
        assert!(!rendered.contains("Login server"), "{rendered}");
        assert!(
            rendered.contains("tailscale up --hostname mi-pc"),
            "{rendered}"
        );
    }
}
