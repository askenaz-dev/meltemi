// SPDX-License-Identifier: Apache-2.0

//! The interactive TUI shell (`tui-shell`).
//!
//! Wave 4: an async event loop drives a persistent chrome over live daemon data.
//! A background [`conn::connection_actor`] keeps a reconnecting connection and
//! pushes [`live::Update`]s; a dedicated blocking thread reads terminal input
//! and forwards it, so the async loop never blocks on either source.

pub mod bell;
pub mod buckets;
pub mod changes;
pub mod conn;
pub mod fleet_tree;
pub mod glyphs;
pub mod keymap;
pub mod live;
pub mod messages;
pub mod onboarding;
pub mod palette;
pub mod present;
pub mod pulse;
pub mod render;
pub mod rules_list;
pub mod state;
pub mod terminal;
pub mod thread;

use std::io;

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use meltemi_proto::PermissionRuleScope;

use conn::{Command, connection_actor};
use keymap::{Action, Direction, Key};
use live::LiveData;
use messages::Lang;
use present::Presentation;
use render::ShellCtx;
use state::{Effect, ShellState, View};
use terminal::TerminalGuard;

/// Runs the interactive shell against the daemon at `endpoint` until the user
/// quits. The [`TerminalGuard`] restores the terminal on every exit path,
/// including panic.
pub async fn run(endpoint: &str) -> io::Result<()> {
    let ctx = ShellCtx {
        present: Presentation::from_env(),
        lang: Lang::from_locale(std::env::var("LANG").ok().as_deref()),
        project: std::path::Path::new(".meltemi").is_dir(),
        // `None` for this machine's own socket: there is no via worth naming
        // when the answer is "here".
        via: meltemi_client::exec::shown(endpoint),
    };
    let mut state = ShellState::new();
    let mut live = LiveData::new();
    // Read once, from the user's own configuration and never from a project:
    // how long the alert line shows a notice (avisos-que-se-van D10).
    live.notice_life = meltemi_client::notices::life_seconds(&meltemi_client::paths::config_dir());

    // First run teaches the navigation model; the marker is written now so it
    // shows once regardless of how it is dismissed.
    if onboarding::is_first_run() {
        onboarding::mark_seen();
        state.show_onboarding();
    }

    // The connection actor keeps a live, reconnecting connection.
    // Read once: the switch is the environment the shell was started in.
    let bell_on = bell::enabled(std::env::var("MELTEMI_BELL").ok().as_deref());
    let (cmd_tx, cmd_rx) = unbounded_channel::<Command>();
    let (upd_tx, mut upd_rx) = unbounded_channel();
    tokio::spawn(connection_actor(
        endpoint.to_string(),
        ctx.lang,
        cmd_rx,
        upd_tx,
    ));

    let mut guard = TerminalGuard::enter()?;

    // Read input on a dedicated blocking thread (raw mode is already on) and
    // forward it to the async loop; it exits when the receiver drops on quit.
    let (key_tx, mut key_rx) = unbounded_channel::<Event>();
    std::thread::spawn(move || {
        while let Ok(ev) = event::read() {
            if key_tx.send(ev).is_err() {
                break;
            }
        }
    });

    // The pulse's tick. It is polled only while a session works (the `if
    // armed` below): a shell at rest adds no redraw of its own, and the
    // connection's own refresh is what still wakes it (senales-de-vida D5).
    let mut tick = tokio::time::interval(pulse::TICK);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        // The instant every clock of this frame counts against, fixed once so
        // the frame is a function of its input.
        live.clock(pulse::now_secs());
        guard
            .terminal()
            .draw(|frame| render::render(frame, &state, &live, &ctx))?;

        let armed = pulse::armed(&live);
        // A notice on the alert line retires when its life ends, and that is
        // the one moment a shell at rest wakes for by itself: one redraw per
        // notice, and none once it has left.
        let notice_left = live.alert_remaining();
        tokio::select! {
            () = tokio::time::sleep(std::time::Duration::from_secs(notice_left.unwrap_or(0))), if notice_left.is_some() => {}
            input = key_rx.recv() => {
                let Some(event) = input else { break };
                if let Event::Key(key) = event
                    && key.kind == KeyEventKind::Press
                    && let Some(mapped) = map_key(key)
                {
                    let action = keymap::resolve(mapped, state.input_mode());
                    if handle_action(&mut state, &mut live, action, ctx.lang, &cmd_tx) {
                        break;
                    }
                }
            }
            update = upd_rx.recv() => {
                if let Some(update) = update {
                    // Ring BEFORE applying: the decision compares against the
                    // gate the shell still holds, so the same gate reported
                    // twice is one moment and not two bells.
                    if bell_on && bell::rings(&update, live.gate.as_ref()) {
                        // The emulator's own attention mechanism; the guide
                        // says which honour it and nothing is promised that an
                        // emulator does not give (design D4).
                        print!("");
                        let _ = std::io::Write::flush(&mut std::io::stdout());
                    }
                    apply_update(&mut state, &mut live, update, &cmd_tx);
                }
            }
            _ = tick.tick(), if armed => {
                live.pulse.frame = live.pulse.frame.wrapping_add(1);
            }
        }
    }
    Ok(())
}

/// Applies what the connection actor pushed, and asks for what it leaves
/// unknown.
///
/// The daemon affirms a session's mode to every connection, so a session
/// another client put in the mode that stops asking is marked at once — but the
/// affirmation says nothing of until when. Whenever the shell learns something
/// of a session that runs with no questions and still holds no reach for it,
/// it asks; until the answer comes, the header says the mode alone
/// (modo-sin-preguntas D7).
pub fn apply_update(
    state: &mut ShellState,
    live: &mut LiveData,
    update: live::Update,
    commands: &UnboundedSender<Command>,
) {
    let named = match &update {
        live::Update::SessionState(affirmation) => Some(affirmation.session_id.clone()),
        live::Update::AutonomyChanged { session_id, .. } => Some(session_id.clone()),
        _ => None,
    };
    live.apply(update);
    if let Some(row) = named.as_deref().and_then(|id| live.unread_reach(id)) {
        let _ = commands.send(Command::Governing {
            session_id: row.id.clone(),
            project_root: row.project_root.clone(),
        });
    }
    // An autonomy list opened before the daemon answered learns here that the
    // session runs with no questions.
    if let Some(back) = live.leaving_full() {
        state.learn_back(back);
    }
}

/// Applies an action across the navigation state and the live data, issuing
/// commands to the connection actor. Returns `true` if the shell should quit.
/// Accepts, leaves or withdraws the rule under the cursor of the rules list,
/// or every rule that waits, with the fingerprint of the list on screen. A key
/// that does not take the rule under the cursor says so, and sends nothing.
fn change_project_rules(
    live: &mut LiveData,
    commands: &UnboundedSender<Command>,
    action: meltemi_proto::ProjectRulesAction,
    selected: Option<usize>,
) {
    use crate::shell::live::RulesStatus;
    use meltemi_proto::{ProjectRuleState, ProjectRulesAction};
    let Some(listing) = &live.project_rules else {
        return;
    };
    let rules = match selected {
        None if listing.waiting == 0 => {
            live.project_rules_status = Some(RulesStatus::NoneWaiting);
            return;
        }
        None => Vec::new(),
        Some(at) => {
            let Some(row) = listing
                .rules
                .get(at.min(listing.rules.len().saturating_sub(1)))
            else {
                return;
            };
            let wanted = match action {
                ProjectRulesAction::Accept | ProjectRulesAction::Leave => ProjectRuleState::Waiting,
                ProjectRulesAction::Withdraw => ProjectRuleState::Accepted,
            };
            if row.state != wanted {
                live.project_rules_status = Some(if wanted == ProjectRuleState::Waiting {
                    RulesStatus::NotWaiting
                } else {
                    RulesStatus::NotAccepted
                });
                return;
            }
            vec![row.rule.clone()]
        }
    };
    let _ = commands.send(Command::ChangeProjectRules {
        root: listing.project_root.clone(),
        fingerprint: listing.fingerprint.clone(),
        action,
        rules,
    });
}

fn handle_action(
    state: &mut ShellState,
    live: &mut LiveData,
    action: Action,
    lang: Lang,
    commands: &UnboundedSender<Command>,
) -> bool {
    // Tray selection is a live concern, handled in the Permissions view with
    // no overlay open (Up/Down or j/k move the highlighted request).
    if state.top_overlay().is_none() && state.view() == View::Permissions {
        match &action {
            Action::Move(Direction::Down) | Action::Local('j') => {
                live.move_permission_selection(true);
                return false;
            }
            Action::Move(Direction::Up) | Action::Local('k') => {
                live.move_permission_selection(false);
                return false;
            }
            _ => {}
        }
    }

    // The race board owns its own selection and panning, whatever view it was
    // opened from: j/k walk the lanes, the arrows pan the widest row
    // (tablero-de-carrera design D4).
    if state.top_overlay().is_none()
        && matches!(state.drill(), Some(crate::shell::state::Drill::Race { .. }))
    {
        match &action {
            Action::Move(Direction::Down) | Action::Local('j') => {
                live.move_race_lane(true);
                return false;
            }
            Action::Move(Direction::Up) | Action::Local('k') => {
                live.move_race_lane(false);
                return false;
            }
            Action::Move(Direction::Right) => {
                live.scroll_horizontal(true);
                return false;
            }
            Action::Move(Direction::Left) => {
                live.scroll_horizontal(false);
                return false;
            }
            _ => {}
        }
    }

    // What a session changed owns its selection and panning the same way.
    if changes::owns(state, live, &action, commands) {
        return false;
    }

    if state.top_overlay().is_none()
        && state.view() == View::Sessions
        && matches!(state.drill(), Some(crate::shell::state::Drill::Session))
    {
        if let Action::Back = action
            && let Some(parent) = live.lead_return.take()
            && let Some(index) = live.sessions.iter().position(|row| row.id == parent)
        {
            live.selected = index;
            inspect_session(live, commands);
            return false;
        }
        if let Some(lead) = live.lead.as_ref() {
            let ordered = lead.ordered_workers();
            match action {
                Action::Move(Direction::Right) if !ordered.is_empty() => {
                    live.lead_selected = (live.lead_selected + 1).min(ordered.len() - 1);
                    return false;
                }
                Action::Move(Direction::Left) if !ordered.is_empty() => {
                    live.lead_selected = live.lead_selected.saturating_sub(1);
                    return false;
                }
                Action::DrillIn => {
                    if let Some(id) = ordered
                        .get(live.lead_selected)
                        .and_then(|worker| worker.session_id.as_ref())
                        && let Some(index) = live.sessions.iter().position(|row| &row.id == id)
                    {
                        live.lead_return = live.selected_session().map(|row| row.id.clone());
                        live.selected = index;
                        inspect_session(live, commands);
                    }
                    return false;
                }
                _ => {}
            }
        }
    }

    // Selection and transcript scroll are live concerns, handled only in the
    // Sessions view with no overlay open.
    if state.top_overlay().is_none() && state.view() == View::Sessions {
        match (&action, state.is_drilled()) {
            (Action::Move(Direction::Down) | Action::Local('j'), false) => {
                live.move_selection(true);
                return false;
            }
            (Action::Move(Direction::Up) | Action::Local('k'), false) => {
                live.move_selection(false);
                return false;
            }
            (Action::Move(Direction::Down) | Action::Local('j'), true) => {
                live.scroll_down();
                return false;
            }
            (Action::Move(Direction::Up) | Action::Local('k'), true) => {
                live.scroll_up();
                return false;
            }
            (Action::Move(Direction::Right), false) => {
                live.scroll_horizontal(true);
                return false;
            }
            (Action::Move(Direction::Left), false) => {
                live.scroll_horizontal(false);
                return false;
            }
            _ => {}
        }
    }

    // A paused conversation (conversacion-que-continua D10): Enter opens the
    // field that continues it, over its thread; `i` reads its report, `d` what
    // its agent said of the failure, and `r` sends again what did not go out.
    if state.top_overlay().is_none() && state.view() == View::Sessions {
        let paused = live.selected_session().and_then(|row| {
            live.pause_of(row)
                .cloned()
                .map(|pause| (row.clone(), pause))
        });
        if let Some((row, pause)) = paused {
            let drilled = matches!(state.drill(), Some(state::Drill::Session));
            match action {
                Action::DrillIn if live.accepts(&row) => {
                    if !state.is_drilled() {
                        let _ = state.reduce(Action::DrillIn);
                        inspect_session(live, commands);
                    }
                    state.open_direct();
                    return false;
                }
                Action::Local('i')
                    if drilled && pause.continuation == meltemi_proto::Continuation::Handoff =>
                {
                    let _ = commands.send(Command::HandoffReport {
                        conversation_id: row.id.clone(),
                    });
                    state.open_reading();
                    return false;
                }
                Action::Local('d') if drilled && pause.cause.is_some() => {
                    if let Some(cause) = &pause.cause {
                        live.reading = Some((
                            thread::failure_title(lang).to_string(),
                            thread::cause_text(cause, lang),
                        ));
                        state.open_reading();
                    }
                    return false;
                }
                Action::Local('r') if drilled => {
                    if let Some((_, instruction)) =
                        live.resendable.clone().filter(|(id, _)| id == &row.id)
                    {
                        let _ = commands.send(Command::Direct {
                            session_id: row.id.clone(),
                            project_root: row.project_root.clone(),
                            instruction,
                            interrupt: false,
                        });
                    }
                    return false;
                }
                _ => {}
            }
        }
    }

    let was_fleet = state.view() == View::Fleet;
    let was_project = state.view() == View::Project;
    let was_drilled = state.is_drilled();
    let mut refresh_fleet = false;
    match state.reduce(action) {
        Some(Effect::Quit) => return true,
        Some(Effect::CancelActiveSession) => {
            if let Some(row) = live.selected_session() {
                let command = if live.lead.as_ref().is_some_and(|lead| lead.running) {
                    Command::StopLead {
                        session_id: row.id.clone(),
                        project_root: row.project_root.clone(),
                    }
                } else {
                    Command::CancelSession(row.id.clone())
                };
                let _ = commands.send(command);
            }
        }
        Some(Effect::ShutdownDaemon) => {
            let _ = commands.send(Command::Shutdown);
        }
        Some(Effect::TestNotice) => {
            let _ = commands.send(Command::TestNotice);
        }
        Some(Effect::RefreshStatus) => {
            let _ = commands.send(Command::Refresh);
        }
        Some(Effect::RefreshFleet) => refresh_fleet = true,
        Some(Effect::RefreshHarness { agent }) => {
            let _ = commands.send(Command::Harness { agent });
        }
        Some(Effect::IdentityStatus) => {
            let _ = commands.send(Command::Identity);
        }
        Some(Effect::Machines) => {
            let _ = commands.send(Command::Machines);
        }
        Some(Effect::Doctor) => {
            let _ = commands.send(Command::Doctor);
        }
        Some(Effect::SwitchMachine { name }) => {
            let _ = commands.send(Command::SwitchMachine { name });
        }
        Some(Effect::IdentityLink { hostname }) => {
            let _ = commands.send(Command::IdentityLink { hostname });
        }
        // The Input overlay's raw `agent name`: parsed HERE so a malformed
        // line becomes a visible notice instead of a guessed request. The
        // first word is the agent and all the rest is the name, verbatim.
        Some(Effect::LinkSubscription(raw)) => {
            live.link_preview = None;
            match state::first_word_and_rest(&raw) {
                Some((agent, label)) => {
                    let _ = commands.send(Command::LinkSubscription {
                        agent: agent.to_string(),
                        label: label.to_string(),
                    });
                }
                None => live
                    .notices
                    .push(messages::text(messages::Msg::LinkBadInput, lang).to_string()),
            }
        }
        // The field changed: ask what identifier its name would get. With no
        // name yet there is nothing to ask, and what was answered is stale.
        Some(Effect::PreviewLink(raw)) => match state::first_word_and_rest(&raw) {
            Some((agent, label)) => {
                let _ = commands.send(Command::PreviewLink {
                    agent: agent.to_string(),
                    label: label.to_string(),
                    input: raw,
                });
            }
            None => live.link_preview = None,
        },
        Some(Effect::RenameSubscription(raw)) => match state::first_word_and_rest(&raw) {
            Some((id, label)) => {
                let _ = commands.send(Command::RenameSubscription {
                    id: id.to_string(),
                    label: label.to_string(),
                });
            }
            None => live
                .notices
                .push(messages::text(messages::Msg::RenameBadInput, lang).to_string()),
        },
        Some(Effect::UnlinkSubscription(name)) => {
            let _ = commands.send(Command::UnlinkSubscription(name));
        }
        Some(Effect::RaceBoard { change, task }) => {
            let _ = commands.send(Command::RaceDiff { change, task });
        }
        Some(Effect::SessionChanges) => changes::open(live, commands),
        // Which lane the turn runs on is a live fact, not a reducer one: the
        // board holds the selection, so the effect names the gesture and the
        // loop resolves the lane. An empty board has nothing to dispatch, and
        // says so rather than sending a request with no agent in it.
        Some(Effect::DispatchRaceLane) => match live.race.as_ref() {
            Some(board) if !board.lanes.is_empty() => {
                let lane = &board.lanes[board.selected.min(board.lanes.len() - 1)];
                let _ = commands.send(Command::RaceDispatch {
                    change: board.change.clone(),
                    task: board.task.clone(),
                    agent: lane.agent.clone(),
                });
            }
            _ => live
                .notices
                .push(messages::text(messages::Msg::RaceEmpty, lang).to_string()),
        },
        Some(Effect::RefreshProjects) => {
            let _ = commands.send(Command::ProjectList);
            // The typed text becomes a REAL scope: resolved against the projects
            // already known, it is the root every scoped call then uses. An
            // unresolvable text scopes nothing rather than scoping to a guess.
            let resolved = state.project_scope().and_then(|typed| {
                let needle = typed.to_lowercase();
                live.projects
                    .iter()
                    .find(|project| project.root.to_lowercase().contains(&needle))
                    .map(|project| project.root.clone())
            });
            let _ = commands.send(Command::SetScope(resolved));
            let _ = commands.send(Command::Refresh);
        }
        Some(Effect::ProjectContext) => {
            let _ = commands.send(Command::ProjectContext);
        }
        Some(Effect::ApprovePermission) => {
            if let Some((request_id, option_id)) = live.selected_allow_option() {
                let _ = commands.send(Command::DecidePermission {
                    request_id,
                    option_id: Some(option_id),
                    persist_rule: None,
                });
            }
        }
        Some(Effect::DenyPermission) => {
            if let Some((request_id, option_id)) = live.selected_deny() {
                let _ = commands.send(Command::DecidePermission {
                    request_id,
                    option_id,
                    persist_rule: None,
                });
            }
        }
        Some(Effect::DirectSession {
            instruction,
            interrupt,
        }) => match live.selected_session() {
            // Nothing to aim at: say so. Dropping the text would be the silent
            // no-op the tui-shell delta forbids.
            None => live
                .notices
                .push(messages::text(messages::Msg::DirectNoSession, lang).to_string()),
            // A session that ended and cannot be resumed has nowhere to put an
            // instruction. The field already said so; sending anyway would only
            // trade a stated fact for a round trip that fails.
            Some(row) if !live.accepts(row) => live
                .notices
                .push(messages::text(messages::Msg::DirectNotResumable, lang).to_string()),
            // The instruction belongs to the session on screen. Whether it
            // queues or resumes is the daemon's call — the shell states the
            // prospect beforehand and reports what actually happened after.
            Some(row) => {
                let _ = commands.send(Command::Direct {
                    session_id: row.id.clone(),
                    project_root: row.project_root.clone(),
                    instruction,
                    interrupt,
                });
            }
        },
        // The registry verbs take a path the user typed, and it goes to the
        // daemon exactly as written: the daemon validates and canonicalizes it,
        // the shell does not second-guess a path it did not author.
        Some(Effect::WorktreeSetup {
            action,
            fingerprint,
        }) => {
            let _ = commands.send(Command::WorktreeSetup {
                action,
                fingerprint,
            });
        }
        Some(Effect::RegisterProject(root)) => {
            let _ = commands.send(Command::RegisterProject(root));
        }
        Some(Effect::ForgetProject(root)) => {
            let _ = commands.send(Command::ForgetProject(root));
        }
        Some(Effect::CreateRuleForPermission) => {
            approve_with_rule(live, commands, PermissionRuleScope::Project, lang);
        }
        Some(Effect::AllowInSession) => {
            approve_with_rule(live, commands, PermissionRuleScope::Session, lang);
        }
        // What the list offers first is a live fact — whether the open
        // session runs with no questions, and what it goes back to — so the
        // loop says it. The daemon is asked again as well: the warning of
        // that mode says what is true now, not what was when the detail
        // opened.
        Some(Effect::NoticesOpened) => live.see_notices(),
        // The rules a project brings: of the selected request's project from
        // the tray, else of the project the shell works in. Read again each
        // time the list opens, so it never shows what the file said before.
        Some(Effect::ProjectRules { from_tray }) => {
            let root = if from_tray {
                live.selected_permission()
                    .and_then(|request| {
                        live.sessions
                            .iter()
                            .find(|session| session.id == request.session_id)
                    })
                    .map(|session| session.project_root.clone())
            } else {
                None
            };
            live.project_rules = None;
            live.project_rules_status = None;
            let _ = commands.send(Command::ProjectRules { root });
        }
        Some(Effect::ChangeProjectRules { action, selected }) => {
            change_project_rules(live, commands, action, selected);
        }
        Some(Effect::AutonomyOpened) => {
            if let Some(back) = live.leaving_full() {
                state.offer_back(back);
            }
            read_governing(live, commands);
        }
        Some(Effect::SetAutonomy(mode)) => {
            if let Some(row) = live.selected_session() {
                let _ = commands.send(Command::SetAutonomy {
                    session_id: row.id.clone(),
                    mode,
                });
            }
        }
        // `y` on the option of the warning that names the mode, and nothing
        // else, arrives here.
        Some(Effect::EnterFull(until)) => {
            if let Some(row) = live.selected_session() {
                let _ = commands.send(Command::EnterFull {
                    session_id: row.id.clone(),
                    project_root: row.project_root.clone(),
                    until,
                });
            }
        }
        None => {}
    }
    // The cursor of the rules list stays inside the list the daemon gave.
    if let Some(listing) = &live.project_rules {
        state.fit_project_rules(listing.rules.len());
    }
    // Entering the Fleet view requests the catalog; the palette's `fleet`
    // additionally re-queries it on demand (design D5).
    if refresh_fleet || (!was_fleet && state.view() == View::Fleet) {
        let _ = commands.send(Command::FleetList);
    }
    // Entering the Project view asks for the registry, for the same reason the
    // Fleet view asks for the catalog: a view that renders a list the daemon
    // owns must not show whatever was last seen and call it the truth.
    if !was_project && state.view() == View::Project {
        let _ = commands.send(Command::ProjectList);
    }

    // Drilling into a session: a historical one shows its transcript read by
    // `session/log`; a live one shows the streamed transcript.
    let drilled_now = !was_drilled && state.is_drilled() && state.view() == View::Sessions;
    if drilled_now {
        inspect_session(live, commands);
    } else if was_drilled && !state.is_drilled() {
        live.observe_session_log(None);
        live.observed_live = None;
        live.lead = None;
        live.lead_scope = None;
        live.lead_return = None;
        let _ = commands.send(Command::WatchLead(None));
    }
    false
}

/// Approves the selected request and makes the rule the daemon offers for it in
/// that scope. With none, it says so and decides nothing: an approval that
/// quietly forgot the rule is not what the key said.
fn approve_with_rule(
    live: &mut LiveData,
    commands: &UnboundedSender<Command>,
    scope: PermissionRuleScope,
    lang: Lang,
) {
    let (Some((request_id, option_id)), Some(rule)) =
        (live.selected_allow_option(), live.selected_rule(scope))
    else {
        live.notices
            .push(messages::text(messages::Msg::NoRuleToMake, lang).to_string());
        return;
    };
    let _ = commands.send(Command::DecidePermission {
        request_id,
        option_id: Some(option_id),
        persist_rule: Some(rule),
    });
}

/// Asks the daemon what governs the selected session, when it is a live one:
/// its mode with its reach, and what the warning of the mode that stops asking
/// would say of it.
fn read_governing(live: &LiveData, commands: &UnboundedSender<Command>) {
    if let Some(row) = live.selected_session().filter(|row| !row.is_historical()) {
        let _ = commands.send(Command::Governing {
            session_id: row.id.clone(),
            project_root: row.project_root.clone(),
        });
    }
}

fn inspect_session(live: &mut LiveData, commands: &tokio::sync::mpsc::UnboundedSender<Command>) {
    let selected = live.selected_session().map(|row| {
        (
            row.id.clone(),
            row.project_root.clone(),
            row.is_historical(),
        )
    });
    live.lead = None;
    live.lead_selected = 0;
    live.lead_scope = selected.as_ref().map(|(id, _, _)| id.clone());
    let _ = commands.send(Command::WatchLead(
        selected
            .as_ref()
            .map(|(id, root, _)| (id.clone(), root.clone())),
    ));
    match selected {
        Some((id, root, true)) => {
            live.observed_live = None;
            live.observe_session_log(Some(id.clone()));
            let _ = commands.send(Command::FetchSessionLog {
                session_id: id,
                project_root: root,
            });
        }
        Some((id, _, false)) => {
            if live.lead_return.is_some() {
                live.transcript.clear();
            }
            live.observed_live = Some(id);
            live.observe_session_log(None);
            // A live session says how much it decides on its own, and until
            // when if it runs with no questions: asked as its detail opens.
            read_governing(live, commands);
        }
        None => live.observe_session_log(None),
    }
}

/// Maps a raw key event to a [`Key`], rejecting keys outside the robust set
/// (Alt/Meta, Ctrl, F1–F12) — design D2.
fn map_key(key: KeyEvent) -> Option<Key> {
    if key
        .modifiers
        .intersects(KeyModifiers::ALT | KeyModifiers::CONTROL | KeyModifiers::SUPER)
    {
        return None;
    }
    match key.code {
        KeyCode::Char(c) => Some(Key::Char(c)),
        KeyCode::Enter => Some(Key::Enter),
        KeyCode::Esc => Some(Key::Esc),
        KeyCode::Tab => Some(Key::Tab),
        KeyCode::BackTab => Some(Key::BackTab),
        KeyCode::Backspace => Some(Key::Backspace),
        KeyCode::Up => Some(Key::Up),
        KeyCode::Down => Some(Key::Down),
        KeyCode::Left => Some(Key::Left),
        KeyCode::Right => Some(Key::Right),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::live::{SessionRow, Update};
    use meltemi_proto::SessionState;

    /// One ended session standing for a conversation paused with `pause`.
    fn paused(continuation: meltemi_proto::Continuation, failed: bool) -> LiveData {
        let mut live = LiveData::new();
        let mut pauses = std::collections::HashMap::new();
        pauses.insert(
            "s-1".to_string(),
            meltemi_proto::ConversationPause {
                reason: meltemi_proto::PauseReason::StartFailed,
                since: "2026-12-24T07:00:05Z".into(),
                failed,
                phase: Some(meltemi_proto::FailurePhase::Handshake),
                cause: failed.then(|| meltemi_proto::FailureCause {
                    kind: Some("provider_handshake_failed".into()),
                    layer: Some("cli".into()),
                    detail: "El CLI no contestó en 60 segundos.".into(),
                    remedy: Some("Comprueba que el CLI arranca a mano.".into()),
                }),
                continuation,
                unsent: 1,
            },
        );
        live.apply(Update::Pauses(pauses));
        live.apply(Update::Sessions(vec![SessionRow {
            started_at: String::new(),
            ended_at: None,
            mode: None,
            model: None,
            id: "s-1".into(),
            agent: "mock".into(),
            state: SessionState::Interrupted,
            project_root: "/repo".into(),
            resumable: false,
            agent_id: None,
            profile: None,
            profile_label: None,
            title: None,
        }]));
        live
    }

    // Scenario: Retomar desde el terminal sigue en la misma fila
    #[test]
    fn enter_on_a_paused_conversation_opens_the_field_that_continues_it_in_the_same_row() {
        let (tx, mut rx) = unbounded_channel::<Command>();
        let mut state = ShellState::new();
        let mut live = paused(meltemi_proto::Continuation::Resume, false);
        handle_action(&mut state, &mut live, Action::DrillIn, Lang::Es, &tx);
        assert!(state.is_drilled(), "the thread is open under the field");
        assert_eq!(
            state.input_mode(),
            keymap::InputMode::TextInput,
            "Enter opened the field"
        );
        while rx.try_recv().is_ok() {}
        for c in "Sigue".chars() {
            handle_action(&mut state, &mut live, Action::InsertChar(c), Lang::Es, &tx);
        }
        handle_action(&mut state, &mut live, Action::Submit, Lang::Es, &tx);
        match rx.try_recv() {
            Ok(Command::Direct {
                session_id,
                instruction,
                ..
            }) => {
                assert_eq!(session_id, "s-1");
                assert_eq!(instruction, "Sigue");
            }
            other => panic!("expected a direct, got {other:?}"),
        }
        // The daemon opens the next stretch: the list still holds one row for
        // the conversation, and it works.
        let (rows, pauses) = thread::one_per_conversation(
            vec![
                meltemi_proto::SessionInfo {
                    conversation_id: Some("s-1".into()),
                    ..serde_json::from_value(serde_json::json!({
                        "sessionId": "s-1", "agentCommand": ["mock"], "projectRoot": "/repo",
                        "state": "interrupted", "level": 1, "startedAt": "2026-12-24T07:00:00Z",
                        "resumable": false
                    }))
                    .unwrap()
                },
                meltemi_proto::SessionInfo {
                    conversation_id: Some("s-1".into()),
                    ..serde_json::from_value(serde_json::json!({
                        "sessionId": "s-2", "agentCommand": ["mock"], "projectRoot": "/repo",
                        "state": "active", "level": 1, "startedAt": "2026-12-24T08:00:00Z",
                        "resumable": false
                    }))
                    .unwrap()
                },
            ],
            &[],
        );
        assert_eq!(rows.len(), 1, "no second row appears");
        assert_eq!(rows[0].session_id, "s-2");
        assert!(pauses.is_empty(), "a working conversation has no pause");
    }

    // Scenario: El fallo se lee con palabras en el terminal
    #[test]
    fn the_detail_key_shows_what_the_agent_said_of_the_failure() {
        let (tx, _rx) = unbounded_channel::<Command>();
        let mut state = ShellState::new();
        let mut live = paused(meltemi_proto::Continuation::Retry, true);
        // Into the thread without the field: Esc leaves the field and the thread.
        handle_action(&mut state, &mut live, Action::DrillIn, Lang::Es, &tx);
        handle_action(&mut state, &mut live, Action::Back, Lang::Es, &tx);
        assert!(state.is_drilled());
        handle_action(&mut state, &mut live, Action::Local('d'), Lang::Es, &tx);
        let (title, body) = live.reading.clone().expect("a window to read");
        assert_eq!(title, "Lo que dijo el agente");
        assert!(
            body.contains("Texto del agente, sin traducir")
                && body.contains("El CLI no contestó en 60 segundos.")
                && body.contains("Comprueba que el CLI arranca a mano."),
            "{body}"
        );
        assert!(matches!(state.top_overlay(), Some(state::Overlay::Reading)));
    }

    #[test]
    fn the_report_key_asks_for_the_report_and_resend_sends_what_did_not_go_out() {
        let (tx, mut rx) = unbounded_channel::<Command>();
        let mut state = ShellState::new();
        let mut live = paused(meltemi_proto::Continuation::Handoff, false);
        handle_action(&mut state, &mut live, Action::DrillIn, Lang::Es, &tx);
        handle_action(&mut state, &mut live, Action::Back, Lang::Es, &tx);
        while rx.try_recv().is_ok() {}
        handle_action(&mut state, &mut live, Action::Local('i'), Lang::Es, &tx);
        assert!(
            matches!(rx.try_recv(), Ok(Command::HandoffReport { conversation_id }) if conversation_id == "s-1"),
            "the report is asked for, and read in its window"
        );
        handle_action(&mut state, &mut live, Action::Back, Lang::Es, &tx);
        live.resendable = Some(("s-1".into(), "Arregla el build".into()));
        handle_action(&mut state, &mut live, Action::Local('r'), Lang::Es, &tx);
        assert!(
            matches!(rx.try_recv(), Ok(Command::Direct { instruction, .. }) if instruction == "Arregla el build"),
            "r sends again what did not go out, as it was written"
        );
    }

    // Scenario: Instrucción dirigida desde el drill-in
    #[test]
    fn a_directed_instruction_reaches_the_session_on_screen() {
        let (tx, mut rx) = unbounded_channel::<Command>();
        let mut state = ShellState::new();
        let mut live = LiveData::new();
        live.apply(Update::Sessions(vec![SessionRow {
            started_at: String::new(),
            ended_at: None,
            mode: None,
            model: None,
            id: "s-1".into(),
            agent: "mock".into(),
            state: SessionState::Active,
            project_root: "/repo".into(),
            resumable: false,
            agent_id: None,
            profile: None,
            profile_label: None,
            title: None,
        }]));

        // Drill into it and direct it from there: the instruction carries the
        // open session's id and its project, not a scope the user last typed.
        handle_action(&mut state, &mut live, Action::DrillIn, Lang::Es, &tx);
        assert!(state.is_drilled());
        while rx.try_recv().is_ok() {}

        direct_from_palette(&mut state, &mut live, &tx, "Arregla el Build");

        match rx.try_recv() {
            Ok(Command::Direct {
                session_id,
                project_root,
                instruction,
                interrupt,
            }) => {
                assert_eq!(session_id, "s-1");
                assert_eq!(project_root, "/repo");
                assert_eq!(instruction, "Arregla el Build");
                assert!(!interrupt, "the plain verb never interrupts a turn");
            }
            other => panic!("the instruction must reach `session/direct`, got {other:?}"),
        }
    }

    #[test]
    fn a_spent_session_is_told_apart_instead_of_being_sent_to() {
        // Scenario: Instrucción dirigida desde el drill-in
        // Ended and not resumable: there is nowhere for the instruction to go,
        // and the shell says that rather than spending a round trip to be told.
        let (tx, mut rx) = unbounded_channel::<Command>();
        let mut state = ShellState::new();
        let mut live = LiveData::new();
        live.apply(Update::Sessions(vec![SessionRow {
            started_at: String::new(),
            ended_at: None,
            mode: None,
            model: None,
            id: "s-old".into(),
            agent: "mock".into(),
            state: SessionState::Ended,
            project_root: "/repo".into(),
            resumable: false,
            agent_id: None,
            profile: None,
            profile_label: None,
            title: None,
        }]));

        direct_from_palette(&mut state, &mut live, &tx, "algo");
        assert!(rx.try_recv().is_err(), "nothing goes out");
        assert!(
            live.notices
                .last()
                .is_some_and(|notice| notice.contains("no admite reanuda")),
            "the shell says why, and what to do instead: {:?}",
            live.notices
        );

        // The same session, resumable, does go out: the distinction is the
        // agent's ability to resume, not the fact that it ended.
        live.apply(Update::Sessions(vec![SessionRow {
            started_at: String::new(),
            ended_at: None,
            mode: None,
            model: None,
            id: "s-old".into(),
            agent: "mock".into(),
            state: SessionState::Ended,
            project_root: "/repo".into(),
            resumable: true,
            agent_id: None,
            profile: None,
            profile_label: None,
            title: None,
        }]));
        direct_from_palette(&mut state, &mut live, &tx, "algo");
        assert!(matches!(rx.try_recv(), Ok(Command::Direct { .. })));
    }

    /// Drives the palette exactly as a user would: open, type the verb, submit,
    /// type the instruction, submit.
    fn direct_from_palette(
        state: &mut ShellState,
        live: &mut LiveData,
        tx: &UnboundedSender<Command>,
        instruction: &str,
    ) {
        handle_action(state, live, Action::OpenPalette, Lang::Es, tx);
        for c in "direct".chars() {
            handle_action(state, live, Action::InsertChar(c), Lang::Es, tx);
        }
        handle_action(state, live, Action::Submit, Lang::Es, tx);
        for c in instruction.chars() {
            handle_action(state, live, Action::InsertChar(c), Lang::Es, tx);
        }
        handle_action(state, live, Action::Submit, Lang::Es, tx);
    }

    #[test]
    fn interrupting_from_the_shell_travels_as_an_interruption_not_a_queue() {
        // Scenario: El shell dice si encoló o relevó
        let (tx, mut rx) = unbounded_channel();
        let mut state = ShellState::new();
        let mut live = LiveData::new();
        live.apply(Update::Sessions(vec![SessionRow {
            started_at: String::new(),
            ended_at: None,
            mode: None,
            model: None,
            id: "s-1".into(),
            agent: "mock".into(),
            state: SessionState::Active,
            project_root: "/repo".into(),
            resumable: false,
            agent_id: None,
            profile: None,
            profile_label: None,
            title: None,
        }]));
        handle_action(&mut state, &mut live, Action::DrillIn, Lang::Es, &tx);
        while rx.try_recv().is_ok() {}

        // The palette verb arrives already armed, and Tab is what would disarm
        // it: the two roads reach the same field and the field says which.
        handle_action(&mut state, &mut live, Action::OpenPalette, Lang::Es, &tx);
        for c in "interrumpir".chars() {
            handle_action(&mut state, &mut live, Action::InsertChar(c), Lang::Es, &tx);
        }
        handle_action(&mut state, &mut live, Action::Submit, Lang::Es, &tx);
        for c in "Para y haz esto".chars() {
            handle_action(&mut state, &mut live, Action::InsertChar(c), Lang::Es, &tx);
        }
        handle_action(&mut state, &mut live, Action::Submit, Lang::Es, &tx);

        match rx.try_recv() {
            Ok(Command::Direct {
                instruction,
                interrupt,
                ..
            }) => {
                assert_eq!(instruction, "Para y haz esto");
                assert!(interrupt, "the verb the user named is the one that travels");
            }
            other => panic!("expected an interrupting Direct, got {other:?}"),
        }
    }

    #[test]
    fn the_shell_tells_the_three_outcomes_apart_rather_than_conflating_two() {
        // Scenario: El shell dice si encoló o relevó
        use meltemi_proto::{DirectDisposition, SessionDirectResult};
        let say = |disposition| {
            conn::direct_notice(
                &serde_json::to_value(SessionDirectResult {
                    disposition,
                    session_id: "s-1".into(),
                    resumed_from: None,
                    queue_position: Some(2),
                    status: None,
                    denied_permissions: 0,
                    empty_turn: false,
                    conversation_id: None,
                })
                .expect("result serializes"),
                Lang::Es,
            )
        };
        let queued = say(DirectDisposition::Queued);
        let relayed = say(DirectDisposition::Relayed);
        assert_ne!(
            queued, relayed,
            "queued and relayed are different facts and must read differently"
        );
        assert!(
            queued.contains("sin interrumpir"),
            "queueing still says the turn was left alone: {queued}"
        );
        assert!(
            relayed.contains("interrumpido"),
            "relaying says a turn was stopped, because the user asked for it: {relayed}"
        );
    }

    #[test]
    fn directing_with_nothing_selected_says_so_instead_of_dropping_the_text() {
        let (tx, mut rx) = unbounded_channel::<Command>();
        let mut state = ShellState::new();
        let mut live = LiveData::new(); // no sessions at all

        direct_from_palette(&mut state, &mut live, &tx, "algo");

        assert!(
            rx.try_recv().is_err(),
            "nothing is sent to a session that is not there"
        );
        assert!(
            live.notices
                .last()
                .is_some_and(|notice| notice.contains("sesión")),
            "the shell says why nothing happened: {:?}",
            live.notices
        );
    }

    /// One live session, `s-1` in `/repo`, in this mode.
    fn one_session(mode: Option<meltemi_proto::AutonomyMode>) -> LiveData {
        let mut live = LiveData::new();
        live.apply(Update::Sessions(vec![SessionRow {
            started_at: String::new(),
            ended_at: None,
            mode,
            model: None,
            id: "s-1".into(),
            agent: "mock".into(),
            state: SessionState::Active,
            project_root: "/repo".into(),
            resumable: false,
            agent_id: None,
            profile: None,
            profile_label: None,
            title: None,
        }]));
        live
    }

    /// Presses a key the way the loop does: resolved in the current input
    /// mode, then handled.
    fn press(state: &mut ShellState, live: &mut LiveData, tx: &UnboundedSender<Command>, key: Key) {
        let action = keymap::resolve(key, state.input_mode());
        handle_action(state, live, action, Lang::Es, tx);
    }

    /// Opens the session's detail and its autonomy list, and puts the cursor
    /// on the last entry: the mode that stops asking.
    fn on_the_full_entry(
        state: &mut ShellState,
        live: &mut LiveData,
        tx: &UnboundedSender<Command>,
    ) {
        press(state, live, tx, Key::Enter);
        press(state, live, tx, Key::Char('m'));
        for _ in 0..8 {
            press(state, live, tx, Key::Down);
        }
    }

    // Scenario: Enter cancela
    #[test]
    fn choosing_no_questions_and_pressing_enter_asks_nothing_of_the_daemon() {
        let (tx, mut rx) = unbounded_channel::<Command>();
        let mut state = ShellState::new();
        let mut live = one_session(None);

        on_the_full_entry(&mut state, &mut live, &tx);
        // Opening the detail and the list only reads: what governs the
        // session, for the header and for the warning.
        let mut read = 0;
        while let Ok(command) = rx.try_recv() {
            match command {
                Command::Governing {
                    session_id,
                    project_root,
                } => {
                    assert_eq!(
                        (session_id.as_str(), project_root.as_str()),
                        ("s-1", "/repo")
                    );
                    read += 1;
                }
                Command::WatchLead(_) => {}
                other => panic!("opening the list must only read, got {other:?}"),
            }
        }
        assert_eq!(read, 2, "once for the detail, once for the list");

        // Choosing the mode opens its warning and sends nothing.
        press(&mut state, &mut live, &tx, Key::Enter);
        assert!(matches!(
            state.top_overlay(),
            Some(state::Overlay::FullWarning { armed: false, .. })
        ));
        assert!(rx.try_recv().is_err(), "choosing it changes nothing yet");

        // Enter on the warning cancels: the session keeps its mode, because
        // nothing was ever asked of the daemon.
        press(&mut state, &mut live, &tx, Key::Enter);
        assert!(state.top_overlay().is_none());
        assert!(rx.try_recv().is_err(), "Enter sent a request");
        assert_eq!(live.sessions[0].mode, None);

        // And it cancels with the focus on the option that names the mode
        // too: Enter never turns it on.
        press(&mut state, &mut live, &tx, Key::Char('m'));
        for _ in 0..8 {
            press(&mut state, &mut live, &tx, Key::Down);
        }
        press(&mut state, &mut live, &tx, Key::Enter);
        press(&mut state, &mut live, &tx, Key::Tab);
        assert!(matches!(
            state.top_overlay(),
            Some(state::Overlay::FullWarning { armed: true, .. })
        ));
        while rx.try_recv().is_ok() {}
        press(&mut state, &mut live, &tx, Key::Enter);
        assert!(state.top_overlay().is_none());
        assert!(rx.try_recv().is_err(), "Enter sent a request");
    }

    // Scenario: Enter cancela
    #[test]
    fn only_y_on_the_named_option_declares_the_mode_and_with_the_reach_chosen() {
        for (reach, until) in [
            (None, meltemi_proto::AutonomyUntil::Turn),
            (Some(Key::Down), meltemi_proto::AutonomyUntil::Session),
        ] {
            let (tx, mut rx) = unbounded_channel::<Command>();
            let mut state = ShellState::new();
            let mut live = one_session(None);
            on_the_full_entry(&mut state, &mut live, &tx);
            press(&mut state, &mut live, &tx, Key::Enter);
            while rx.try_recv().is_ok() {}

            if let Some(key) = reach {
                press(&mut state, &mut live, &tx, key);
            }
            // `y` before the focus is on the option that names the mode is
            // nothing, and so is moving the focus.
            press(&mut state, &mut live, &tx, Key::Char('y'));
            press(&mut state, &mut live, &tx, Key::Tab);
            assert!(rx.try_recv().is_err(), "nothing was said yet");
            press(&mut state, &mut live, &tx, Key::Char('y'));
            match rx.try_recv() {
                Ok(Command::EnterFull {
                    session_id,
                    project_root,
                    until: declared,
                }) => {
                    assert_eq!(session_id, "s-1");
                    assert_eq!(project_root, "/repo");
                    assert_eq!(declared, until);
                }
                other => panic!("the yes declares the mode, got {other:?}"),
            }
            assert!(rx.try_recv().is_err(), "and it is said once");
        }
    }

    // Scenario: La cabecera lo dice sin color
    #[test]
    fn leaving_no_questions_is_the_first_entry_and_goes_out_at_once() {
        use crate::full::Facts;
        use crate::shell::live::Governing;
        use meltemi_proto::{AutonomyMode, AutonomyUntil};

        let (tx, mut rx) = unbounded_channel::<Command>();
        let mut state = ShellState::new();
        let mut live = one_session(Some(AutonomyMode::Full));
        live.apply(Update::Governing(Governing {
            session_id: "s-1".into(),
            until: Some(AutonomyUntil::Session),
            returns_to: Some(AutonomyMode::Semi),
            facts: Facts::default(),
        }));

        press(&mut state, &mut live, &tx, Key::Enter);
        press(&mut state, &mut live, &tx, Key::Char('m'));
        assert_eq!(
            state.top_overlay(),
            Some(&state::Overlay::Autonomy {
                selected: 0,
                back: Some(Some(AutonomyMode::Semi)),
            }),
            "the way back is first, and under the cursor"
        );
        while rx.try_recv().is_ok() {}

        // One gesture: Enter leaves, with no warning in between.
        press(&mut state, &mut live, &tx, Key::Enter);
        assert!(state.top_overlay().is_none());
        match rx.try_recv() {
            Ok(Command::SetAutonomy { session_id, mode }) => {
                assert_eq!(session_id, "s-1");
                assert_eq!(mode, Some(AutonomyMode::Semi));
            }
            other => panic!("leaving sets the mode it had before, got {other:?}"),
        }

        // A session whose reach nobody read is offered no way back to a mode
        // nobody named: the list is the plain one, and any entry still leaves.
        let mut state = ShellState::new();
        let mut live = one_session(Some(AutonomyMode::Full));
        press(&mut state, &mut live, &tx, Key::Enter);
        press(&mut state, &mut live, &tx, Key::Char('m'));
        assert_eq!(
            state.top_overlay(),
            Some(&state::Overlay::Autonomy {
                selected: 0,
                back: None,
            })
        );
    }

    /// What the daemon affirms of `s-1`: that it works, and its mode.
    fn affirmed(mode: Option<meltemi_proto::AutonomyMode>) -> Update {
        Update::SessionState(meltemi_proto::SessionStateParams {
            session_id: "s-1".into(),
            project_root: "/repo".into(),
            state: SessionState::Active,
            since: "2026-12-21T10:42:00Z".into(),
            pending_permissions: 0,
            mode,
        })
    }

    // Scenario: La cabecera lo dice sin color
    #[test]
    fn a_session_affirmed_with_no_questions_is_asked_its_reach_once_and_only_while_unknown() {
        use crate::full::Facts;
        use crate::shell::live::Governing;
        use meltemi_proto::{AutonomyMode, AutonomyUntil};

        // A session this shell did not start, has not opened and does not
        // watch: another client put it in the mode.
        let (tx, mut rx) = unbounded_channel::<Command>();
        let mut state = ShellState::new();
        let mut live = one_session(None);

        // Any other mode says all there is to say: nothing is asked.
        apply_update(
            &mut state,
            &mut live,
            affirmed(Some(AutonomyMode::Semi)),
            &tx,
        );
        assert_eq!(live.sessions[0].mode, Some(AutonomyMode::Semi));
        assert!(rx.try_recv().is_err());

        // The mode that stops asking marks the row at once, and its reach —
        // which the affirmation does not carry — is asked of the daemon, with
        // the session's own project.
        apply_update(
            &mut state,
            &mut live,
            affirmed(Some(AutonomyMode::Full)),
            &tx,
        );
        assert_eq!(live.sessions[0].mode, Some(AutonomyMode::Full));
        assert_eq!(live.full_reach(&live.sessions[0]), None);
        match rx.try_recv() {
            Ok(Command::Governing {
                session_id,
                project_root,
            }) => assert_eq!(
                (session_id.as_str(), project_root.as_str()),
                ("s-1", "/repo")
            ),
            other => panic!("the reach is read, got {other:?}"),
        }
        assert!(rx.try_recv().is_err(), "and nothing else is sent");

        // Once it is known nothing more is asked, however often the session
        // is affirmed while the stretch lasts.
        apply_update(
            &mut state,
            &mut live,
            Update::Governing(Governing {
                session_id: "s-1".into(),
                until: Some(AutonomyUntil::Turn),
                returns_to: Some(AutonomyMode::Semi),
                facts: Facts::default(),
            }),
            &tx,
        );
        assert_eq!(
            live.full_reach(&live.sessions[0]),
            Some(AutonomyUntil::Turn)
        );
        apply_update(
            &mut state,
            &mut live,
            affirmed(Some(AutonomyMode::Full)),
            &tx,
        );
        assert!(rx.try_recv().is_err());

        // Affirmed out of the mode: the mark and the reach go, nothing is
        // asked, and no account is made up for a session nobody watches.
        apply_update(
            &mut state,
            &mut live,
            affirmed(Some(AutonomyMode::Semi)),
            &tx,
        );
        assert_eq!(live.sessions[0].mode, Some(AutonomyMode::Semi));
        assert_eq!(live.full_reach(&live.sessions[0]), None);
        assert!(rx.try_recv().is_err());
        assert!(live.notices.is_empty() && live.transcript.is_empty());

        // A stretch after that one has a reach of its own to read.
        apply_update(
            &mut state,
            &mut live,
            affirmed(Some(AutonomyMode::Full)),
            &tx,
        );
        assert!(matches!(rx.try_recv(), Ok(Command::Governing { .. })));
    }

    // Scenario: La cabecera lo dice sin color
    #[test]
    fn a_list_opened_before_the_reach_was_read_learns_the_way_back_when_it_arrives() {
        use crate::full::Facts;
        use crate::shell::live::Governing;
        use meltemi_proto::{AutonomyMode, AutonomyUntil};

        let (tx, _rx) = unbounded_channel::<Command>();
        let mut state = ShellState::new();
        let mut live = one_session(Some(AutonomyMode::Full));
        press(&mut state, &mut live, &tx, Key::Enter);
        press(&mut state, &mut live, &tx, Key::Char('m'));
        press(&mut state, &mut live, &tx, Key::Down);
        assert_eq!(
            state.top_overlay(),
            Some(&state::Overlay::Autonomy {
                selected: 1,
                back: None,
            }),
            "nobody read what it goes back to yet"
        );

        apply_update(
            &mut state,
            &mut live,
            Update::Governing(Governing {
                session_id: "s-1".into(),
                until: Some(AutonomyUntil::Session),
                returns_to: Some(AutonomyMode::Manual),
                facts: Facts::default(),
            }),
            &tx,
        );
        // The way back is first now, and the cursor is on the entry it was on.
        assert_eq!(
            state.top_overlay(),
            Some(&state::Overlay::Autonomy {
                selected: 2,
                back: Some(Some(AutonomyMode::Manual)),
            })
        );
    }

    #[test]
    fn entering_the_fleet_view_requests_the_catalog_once() {
        // Scenario: solicitud al entrar a la vista 4 (design D5).
        let (tx, mut rx) = unbounded_channel::<Command>();
        let mut state = ShellState::new();
        let mut live = LiveData::new();

        assert!(!handle_action(
            &mut state,
            &mut live,
            Action::SwitchView(4),
            Lang::Es,
            &tx
        ));
        assert!(
            matches!(rx.try_recv(), Ok(Command::FleetList)),
            "entering the Fleet view must query the catalog"
        );
        // Re-selecting the already-open view does not spam the daemon.
        assert!(!handle_action(
            &mut state,
            &mut live,
            Action::SwitchView(4),
            Lang::Es,
            &tx
        ));
        assert!(rx.try_recv().is_err());
        // Leaving and coming back re-queries (fresh detection per entry).
        handle_action(&mut state, &mut live, Action::SwitchView(1), Lang::Es, &tx);
        handle_action(&mut state, &mut live, Action::SwitchView(4), Lang::Es, &tx);
        assert!(matches!(rx.try_recv(), Ok(Command::FleetList)));
    }
}
