// SPDX-License-Identifier: Apache-2.0

//! Shell navigation state and its pure reducer (design D1).
//!
//! [`ShellState::reduce`] maps an [`Action`] to a state transition and an
//! optional [`Effect`] for the event loop to perform. It is pure and fully
//! unit-testable without a terminal or a daemon.

use meltemi_proto::{AutonomyMode, AutonomyUntil, ProjectRulesAction};

use crate::shell::keymap::{Action, Direction, InputMode};

/// A first-level view. The digit order is the navigation contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Sessions,
    Project,
    Permissions,
    Fleet,
}

impl View {
    /// The view a digit 1–4 selects, if any.
    #[must_use]
    pub fn from_digit(d: u8) -> Option<View> {
        match d {
            1 => Some(View::Sessions),
            2 => Some(View::Project),
            3 => Some(View::Permissions),
            4 => Some(View::Fleet),
            _ => None,
        }
    }

    /// The digit that selects this view.
    #[must_use]
    pub fn digit(self) -> u8 {
        match self {
            View::Sessions => 1,
            View::Project => 2,
            View::Permissions => 3,
            View::Fleet => 4,
        }
    }
}

/// What a confirmation dialog will do if confirmed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmAction {
    Quit,
    CancelSession,
    Shutdown,
    /// Approve the selected permission and persist the proposed rule.
    CreateRule,
    /// Accept every rule of the project that waits (reglas-de-un-repositorio-ajeno).
    AcceptProjectRules,
}

/// What a free-text input overlay does with the text on Enter. The palette
/// line cannot carry these values itself: it is lowercased before it is
/// matched, and an instruction without its capitals is a different instruction
/// (design D10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputPurpose {
    /// An instruction aimed at the selected session (`session/direct`).
    ///
    /// `relay` is which of the two sends Enter will perform: queued behind the
    /// turn in flight (the default, unchanged) or relayed by interrupting it.
    /// Tab flips it and the field says which one is armed, so the choice is made
    /// before the send and never guessed after it.
    DirectInstruction { relay: bool },
    /// A project root to add to the registry (`project/register`).
    RegisterProject,
    /// A project root to drop from the listing (`project/forget`).
    ForgetProject,
    /// `<agente> <nombre libre>` of a configuration to add
    /// (`subscription/link`). Captured verbatim: the palette line lowercases,
    /// and the name is the person's — its capitals and its spaces travel to
    /// the daemon as they were typed (flota-en-arbol design D9).
    LinkSubscription,
    /// `<identificador> <nombre nuevo>` of a configuration to rename
    /// (`subscription/rename`). Captured verbatim, for the same reason.
    RenameSubscription,
}

/// An overlay stacked above the views. [`Overlay::Palette`],
/// [`Overlay::Filter`] and [`Overlay::Input`] capture text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Overlay {
    Help,
    Palette {
        input: String,
    },
    /// A free-text field for a verb that takes an argument. Unlike the palette
    /// line, what is typed here reaches the daemon **verbatim**.
    Input {
        purpose: InputPurpose,
        input: String,
    },
    /// The list filter of the focused view (`/`): narrows rows while it is
    /// open, commits on Enter, reverts on Esc.
    Filter {
        input: String,
    },
    Confirm {
        action: ConfirmAction,
    },
    /// How much the open session decides on its own: the choices, with one under
    /// the cursor (permisos-sin-ruido D7).
    ///
    /// `back` is the mode the session goes back to while it runs with no
    /// questions — `Some(None)` is the rules alone — and `None` when it does
    /// not. With it the list opens on the way out, so that leaving the mode is
    /// one gesture (modo-sin-preguntas D7).
    Autonomy {
        selected: usize,
        back: Option<Option<AutonomyMode>>,
    },
    /// The warning of the mode that stops asking: the reach under choice, and
    /// whether the focus is on the option that turns it on. It opens on
    /// Cancel with the turn proposed, Enter only ever closes it, and nothing
    /// changes while it is open (modo-sin-preguntas D3, D4).
    FullWarning {
        until: AutonomyUntil,
        armed: bool,
    },
    /// First-run welcome, teaching the navigation model.
    Onboarding,
    /// The list of notices: what this run said, the most recent first. Opening
    /// it is what makes them seen (avisos-que-se-van D10).
    Notices,
    /// A text to read and nothing else: the hand-off report or what the agent
    /// said of a failure (conversacion-que-continua D7, D9). Back closes it.
    Reading,
    /// The rules a project brings, with one under the cursor
    /// (reglas-de-un-repositorio-ajeno, design "TUI"). The list itself is the
    /// daemon's, in the live data.
    ProjectRules {
        selected: usize,
    },
}

/// One entry of the autonomy list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutonomyChoice {
    /// Leave the mode that stops asking for the one the session had before it
    /// (`None` is the rules alone). Listed only while that mode is in force.
    Back(Option<AutonomyMode>),
    /// One of the modes a list offers side by side, or the rules alone.
    Mode(Option<AutonomyMode>),
    /// The mode that stops asking: apart from the others, behind its warning.
    Full,
}

/// Splits what was typed in a capture field into its first word and the rest,
/// verbatim: `claude-code Cuenta del trabajo` is the agent `claude-code` and the
/// name `Cuenta del trabajo`, with its capitals and the spaces inside it.
/// `None` when either half is missing.
#[must_use]
pub fn first_word_and_rest(raw: &str) -> Option<(&str, &str)> {
    let (first, rest) = raw.trim().split_once(char::is_whitespace)?;
    let rest = rest.trim_start();
    (!rest.is_empty()).then_some((first, rest))
}

/// The letter that unfolds, and folds again, the agents that are not installed
/// in the Fleet view. A view-local letter, free in every view: it is not a
/// global key and no other view claims it.
pub const FLEET_UNFOLD_KEY: char = 'i';

/// A side effect the event loop must perform after a transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Quit,
    /// The list of notices was opened: the loop marks them seen.
    NoticesOpened,
    /// Rehearse the waiting notice (aviso-de-espera-opt-in design D6).
    TestNotice,
    /// Read who the user is on their own mesh, and their machines.
    IdentityStatus,
    /// List the machines this user configured (maquinas-remotas design D6).
    Machines,
    /// Compose the diagnosis (meltemi-doctor).
    Doctor,
    /// Talk to another machine from now on.
    SwitchMachine {
        name: String,
    },
    /// Ask the daemon to compose the gesture that links this machine. Printed as
    /// a notice; the terminal never runs it (identidad-propia design D3).
    IdentityLink {
        hostname: Option<String>,
    },
    CancelActiveSession,
    ShutdownDaemon,
    RefreshStatus,
    RefreshFleet,
    /// Regenerate the projected context (`context/project`).
    ProjectContext,
    /// Approve the selected pending permission (grant option).
    ApprovePermission,
    /// Approve the selected permission and what its session rule covers, until
    /// the session ends.
    AllowInSession,
    /// The autonomy list was opened. What it offers first, and what the
    /// warning of the mode that stops asking will say, are live facts: the
    /// loop tells the list and asks the daemon again.
    AutonomyOpened,
    /// Change how much the open session decides on its own, to a mode a list
    /// offers or to the rules alone. Never asks: going down is immediate.
    SetAutonomy(Option<AutonomyMode>),
    /// Put the mode that stops asking in force for the open session, until
    /// this. Yielded by one gesture only: `y` on the option of its warning
    /// that names the mode (modo-sin-preguntas D3).
    EnterFull(AutonomyUntil),
    /// Deny the selected pending permission (reject option / cancel).
    DenyPermission,
    /// Approve the selected permission and persist the proposed rule.
    CreateRuleForPermission,
    /// Re-query the known-project registry (`project/list`).
    RefreshProjects,
    /// Read the harness that effectively applies (`harness/effective`),
    /// optionally narrowed to one catalog agent.
    RefreshHarness {
        agent: Option<String>,
    },
    /// Steer the selected session with this instruction (`session/direct`),
    /// carried exactly as it was typed.
    DirectSession {
        instruction: String,
        /// Whether the turn in flight is to be interrupted so this instruction
        /// becomes the next one, instead of waiting behind it.
        interrupt: bool,
    },
    /// Add this root to the project registry (`project/register`), as typed.
    WorktreeSetup {
        action: String,
        fingerprint: Option<String>,
    },
    RegisterProject(String),
    /// Drop this root from the registry's listing (`project/forget`), as typed.
    ForgetProject(String),
    /// Link a subscription: the Input overlay's raw `<agente> <nombre>` text,
    /// parsed by the loop so a malformed line becomes a notice, not a guess.
    LinkSubscription(String),
    /// The capture field of a new configuration changed: ask the daemon what
    /// identifier that text would get, creating nothing. Carries the field as
    /// it stands, so a late answer is told apart from the current one.
    PreviewLink(String),
    /// Rename a configuration: the Input overlay's raw `<id> <nombre nuevo>`.
    RenameSubscription(String),
    /// Unlink a subscription by name (`subscription/unlink`).
    UnlinkSubscription(String),
    /// Read the lanes of a task for the race board (`worktree/diff`).
    RaceBoard {
        change: String,
        task: String,
    },
    /// Run a turn on the focused lane of the open board (`worktree/dispatch`).
    /// Which lane that is lives in the live data, not in the reducer.
    DispatchRaceLane,
    /// Read what the open session changed in its folder (`session/changes`),
    /// when the view opens and whenever it is asked to read again.
    SessionChanges,
    /// Read the rules a project brings (`permission/project-rules`): of the
    /// selected request's project when it comes from the tray, else of the
    /// project the shell works in.
    ProjectRules {
        from_tray: bool,
    },
    /// Accept, leave or withdraw the rule under the cursor, or with `None`
    /// every rule that waits, with the fingerprint of the list on screen
    /// (`permission/accept-rules`). Which rule that is lives in the live data.
    ChangeProjectRules {
        action: ProjectRulesAction,
        selected: Option<usize>,
    },
}

/// What the shell is drilled into, one level below a first-level view. The
/// shell had exactly one drill — the session detail — and named it with a
/// boolean; a second one (the race board) would have collided with the
/// transcript's own scroll routing, so the flag became the thing it always
/// meant: which surface is open underneath (tablero-de-carrera design D4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drill {
    /// The Sessions view, drilled into the selected session's detail.
    Session,
    /// The race board of one task: its competitors side by side.
    Race { change: String, task: String },
    /// What the open session changed in its folder: its files, and the diff of
    /// the one in focus. Opened from the session's detail, and Back returns to
    /// it (paneles-a-un-gesto D3).
    Changes,
}

/// The full navigation state of the shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellState {
    view: View,
    /// The surface open one level below the current view, when any.
    drill: Option<Drill>,
    overlays: Vec<Overlay>,
    /// The committed list filter of the Sessions view (`/`).
    session_filter: String,
    /// The project the shell is scoped to, as typed in the palette. `None`
    /// means every known project (multiproyecto-suscripciones D6).
    project_scope: Option<String>,
    /// Whether the Fleet view lists the agents that are not installed one by
    /// one, or gathers them in a line (flota-en-arbol design D9).
    fleet_absent_open: bool,
}

impl Default for ShellState {
    fn default() -> Self {
        Self::new()
    }
}

impl ShellState {
    #[must_use]
    pub fn new() -> Self {
        Self {
            view: View::Sessions,
            drill: None,
            overlays: Vec::new(),
            session_filter: String::new(),
            project_scope: None,
            fleet_absent_open: false,
        }
    }

    /// Whether the person unfolded the agents that are not installed.
    #[must_use]
    pub fn fleet_absent_open(&self) -> bool {
        self.fleet_absent_open
    }

    #[must_use]
    pub fn view(&self) -> View {
        self.view
    }

    #[must_use]
    pub fn is_drilled(&self) -> bool {
        self.drill.is_some()
    }

    /// The surface open below the current view, when any.
    #[must_use]
    pub fn drill(&self) -> Option<&Drill> {
        self.drill.as_ref()
    }

    #[must_use]
    pub fn top_overlay(&self) -> Option<&Overlay> {
        self.overlays.last()
    }

    /// Text is captured while a palette or filter overlay is on top;
    /// confirmations and help navigate modally, not as text.
    #[must_use]
    pub fn input_mode(&self) -> InputMode {
        match self.overlays.last() {
            Some(Overlay::Palette { .. } | Overlay::Filter { .. } | Overlay::Input { .. }) => {
                InputMode::TextInput
            }
            _ => InputMode::Navigation,
        }
    }

    /// The filter the Sessions view must apply right now: the live text while
    /// the filter is being typed, else the committed one.
    #[must_use]
    pub fn effective_filter(&self) -> &str {
        match self.overlays.last() {
            Some(Overlay::Filter { input }) => input,
            _ => &self.session_filter,
        }
    }

    /// The project scope, as typed in the palette (a root substring).
    #[must_use]
    pub fn project_scope(&self) -> Option<&str> {
        self.project_scope.as_deref()
    }

    /// Opens the field that directs the open session: over a paused
    /// conversation, Enter is what continues it (conversacion-que-continua D10).
    pub fn open_direct(&mut self) {
        self.overlays.push(Overlay::Input {
            purpose: InputPurpose::DirectInstruction { relay: false },
            input: String::new(),
        });
    }

    /// Opens the window that reads a text: the report, or a failure's detail.
    pub fn open_reading(&mut self) {
        self.overlays.push(Overlay::Reading);
    }

    /// Pushes the first-run onboarding overlay.
    pub fn show_onboarding(&mut self) {
        self.overlays.push(Overlay::Onboarding);
    }

    /// Applies an action, mutating state and returning an effect to perform.
    pub fn reduce(&mut self, action: Action) -> Option<Effect> {
        match self.overlays.last() {
            Some(Overlay::Confirm { .. }) => self.reduce_confirm(action),
            Some(Overlay::Palette { .. }) => self.reduce_palette(action),
            Some(Overlay::Filter { .. }) => self.reduce_filter(action),
            Some(Overlay::Input { .. }) => self.reduce_input(action),
            // Help and onboarding are passive overlays: Back closes them.
            Some(Overlay::Autonomy { .. }) => self.reduce_autonomy(action),
            Some(Overlay::FullWarning { .. }) => self.reduce_full_warning(action),
            Some(Overlay::Help | Overlay::Onboarding | Overlay::Notices | Overlay::Reading) => {
                self.reduce_passive(action)
            }
            Some(Overlay::ProjectRules { .. }) => self.reduce_project_rules(action),
            None => self.reduce_navigation(action),
        }
    }

    fn reduce_navigation(&mut self, action: Action) -> Option<Effect> {
        match action {
            Action::SwitchView(d) => {
                if let Some(view) = View::from_digit(d) {
                    self.view = view;
                    self.drill = None;
                }
                None
            }
            Action::DrillIn => {
                match self.view {
                    View::Sessions if self.drill.is_none() => self.drill = Some(Drill::Session),
                    // In the tray, Enter approves the selected request.
                    View::Permissions => return Some(Effect::ApprovePermission),
                    // In the Project view, Enter regenerates the projection.
                    View::Project => return Some(Effect::ProjectContext),
                    _ => {}
                }
                None
            }
            Action::Back => {
                if matches!(self.drill, Some(Drill::Changes)) {
                    // The changes were opened from the session: back is there.
                    self.drill = Some(Drill::Session);
                    None
                } else if self.drill.is_some() {
                    self.drill = None;
                    None
                } else {
                    // Top-level Back requests quit, gated by a confirmation.
                    self.overlays.push(Overlay::Confirm {
                        action: ConfirmAction::Quit,
                    });
                    None
                }
            }
            Action::OpenHelp => {
                self.overlays.push(Overlay::Help);
                None
            }
            Action::OpenPalette => {
                self.overlays.push(Overlay::Palette {
                    input: String::new(),
                });
                None
            }
            // `/` opens the filter of the focused list. Only the Sessions view
            // has one today; elsewhere the key stays inert rather than lying.
            Action::Filter if self.view == View::Sessions && self.drill.is_none() => {
                self.overlays.push(Overlay::Filter {
                    input: self.session_filter.clone(),
                });
                None
            }
            // `d` on the board dispatches a turn to the focused lane. It is a
            // view-local letter, claimed only while the board is what is open,
            // so it never shadows the tray's own `d` (design D4).
            Action::Local('d') if matches!(self.drill, Some(Drill::Race { .. })) => {
                Some(Effect::DispatchRaceLane)
            }
            // `c` in a session's detail opens what it changed in its folder,
            // and `r` there reads it again. View-local letters, like the
            // board's `d`.
            Action::Local('c')
                if self.view == View::Sessions && matches!(self.drill, Some(Drill::Session)) =>
            {
                self.drill = Some(Drill::Changes);
                Some(Effect::SessionChanges)
            }
            Action::Local('r') if matches!(self.drill, Some(Drill::Changes)) => {
                Some(Effect::SessionChanges)
            }
            Action::AttendPermissions => {
                self.view = View::Permissions;
                self.drill = None;
                None
            }
            // `b` opens the list of notices from any view: what happened, one
            // key away like what waits. No view claims the letter.
            Action::Local('b') => {
                self.overlays.push(Overlay::Notices);
                Some(Effect::NoticesOpened)
            }
            Action::CancelSession => {
                // Only meaningful inside a live session; gated by confirmation.
                if self.view == View::Sessions && matches!(self.drill, Some(Drill::Session)) {
                    self.overlays.push(Overlay::Confirm {
                        action: ConfirmAction::CancelSession,
                    });
                }
                None
            }
            // Tray-local letters: deny (`d`) and create-rule (`r`), only in the
            // Permissions view. Rule creation is gated by a confirmation that
            // shows the proposed rule (the most specific one).
            Action::Local('d') if self.view == View::Permissions => Some(Effect::DenyPermission),
            // Allowed until the session ends: one key, because the row says what
            // it allows and the session's end takes it back.
            Action::Local('s') if self.view == View::Permissions => Some(Effect::AllowInSession),
            // The open session's autonomy.
            Action::Local('m')
                if self.view == View::Sessions && matches!(self.drill, Some(Drill::Session)) =>
            {
                self.overlays.push(Overlay::Autonomy {
                    selected: 0,
                    back: None,
                });
                Some(Effect::AutonomyOpened)
            }
            // The Fleet's one local letter, announced in its footer: unfold or
            // fold the agents that are not installed.
            Action::Local(c)
                if c == FLEET_UNFOLD_KEY && self.view == View::Fleet && self.drill.is_none() =>
            {
                self.fleet_absent_open = !self.fleet_absent_open;
                None
            }
            Action::Local('r') if self.view == View::Permissions => {
                self.overlays.push(Overlay::Confirm {
                    action: ConfirmAction::CreateRule,
                });
                None
            }
            // `g` in the tray goes to the rules the selected request's project
            // brings: the one the request says would have granted it is there.
            Action::Local('g') if self.view == View::Permissions => {
                self.overlays.push(Overlay::ProjectRules { selected: 0 });
                Some(Effect::ProjectRules { from_tray: true })
            }
            // Filter, focus cycling, movement and other local letters are
            // view-local; the shell skeleton has no effect for them yet.
            _ => None,
        }
    }

    fn reduce_confirm(&mut self, action: Action) -> Option<Effect> {
        let Some(Overlay::Confirm { action: confirm }) = self.overlays.last().cloned() else {
            return None;
        };
        match action {
            // Enter or `y` confirms; the non-destructive default is cancel.
            Action::DrillIn | Action::Local('y') => {
                self.overlays.pop();
                Some(match confirm {
                    ConfirmAction::Quit => Effect::Quit,
                    ConfirmAction::CancelSession => Effect::CancelActiveSession,
                    ConfirmAction::Shutdown => Effect::ShutdownDaemon,
                    ConfirmAction::CreateRule => Effect::CreateRuleForPermission,
                    ConfirmAction::AcceptProjectRules => Effect::ChangeProjectRules {
                        action: ProjectRulesAction::Accept,
                        selected: None,
                    },
                })
            }
            // Esc / q / Backspace / `n` cancel safely without acting.
            Action::Back | Action::Local('n') => {
                self.overlays.pop();
                None
            }
            _ => None,
        }
    }

    fn reduce_palette(&mut self, action: Action) -> Option<Effect> {
        match action {
            Action::InsertChar(c) => {
                if let Some(Overlay::Palette { input }) = self.overlays.last_mut() {
                    input.push(c);
                }
            }
            Action::DeleteBack => {
                if let Some(Overlay::Palette { input }) = self.overlays.last_mut() {
                    input.pop();
                }
            }
            Action::Back => {
                self.overlays.pop();
            }
            Action::Submit => {
                // Execute a known command; unknown input just closes the palette.
                // The palette is the core-parity catch-all (design D7).
                let raw = match self.overlays.last() {
                    Some(Overlay::Palette { input }) => input.trim().to_string(),
                    _ => String::new(),
                };
                let command = raw.to_ascii_lowercase();
                self.overlays.pop();

                // Verbs that take free text are resolved FIRST, and they open
                // their own field. Two reasons, both of them traps: the line
                // above is lowercased, so an instruction typed here would lose
                // its capitals and a path would name a different file on the two
                // platforms that care; and `projects <text>` already means
                // "narrow the scope to these projects", so a verb sharing that
                // prefix would be read as a filter and the order decides which
                // wins (design D10).
                for (verbs, purpose) in [
                    (
                        &["direct", "dirigir"][..],
                        InputPurpose::DirectInstruction { relay: false },
                    ),
                    // The same field, arriving already armed. Two verbs for one
                    // gesture is not duplication here: the palette is where a
                    // user looks for a verb by name, and "interrupt" is the name
                    // of the thing they want when the turn is going the wrong way.
                    (
                        &["interrupt", "interrumpir"][..],
                        InputPurpose::DirectInstruction { relay: true },
                    ),
                    (&["link", "vincular"][..], InputPurpose::LinkSubscription),
                    (
                        &["projects register", "proyectos alta"][..],
                        InputPurpose::RegisterProject,
                    ),
                    (
                        &["projects forget", "proyectos baja"][..],
                        InputPurpose::ForgetProject,
                    ),
                ] {
                    if let Some(argument) = argument_of(&command, &raw, verbs) {
                        self.overlays.push(Overlay::Input {
                            purpose,
                            input: argument,
                        });
                        return None;
                    }
                }

                return match command.as_str() {
                    "shutdown" | "apagar" => {
                        self.overlays.push(Overlay::Confirm {
                            action: ConfirmAction::Shutdown,
                        });
                        None
                    }
                    "quit" | "salir" => {
                        self.overlays.push(Overlay::Confirm {
                            action: ConfirmAction::Quit,
                        });
                        None
                    }
                    "status" | "refresh" => Some(Effect::RefreshStatus),
                    "notice-test" | "aviso-prueba" => Some(Effect::TestNotice),
                    "notices" | "avisos" => {
                        self.overlays.push(Overlay::Notices);
                        Some(Effect::NoticesOpened)
                    }
                    // Under the catalog too: a fact about this installation.
                    "doctor" | "diagnostico" | "diagnóstico" => {
                        self.view = View::Fleet;
                        self.drill = None;
                        Some(Effect::Doctor)
                    }
                    // Identity reads under the catalog, on demand, for the same
                    // reason the harness does: it is a fact ABOUT this machine
                    // and its peers, not a fifth place to navigate to — and the
                    // four quadrants are a documented promise.
                    "machines" | "maquinas" | "máquinas" => {
                        // Under the catalog, like the harness and the identity:
                        // a fact about this installation, not a fifth quadrant.
                        self.view = View::Fleet;
                        self.drill = None;
                        Some(Effect::Machines)
                    }
                    _ if command.starts_with("machine ")
                        || command.starts_with("maquina ")
                        || command.starts_with("máquina ") =>
                    {
                        let name = command.split_once(' ').map(|(_, r)| r.trim()).unwrap_or("");
                        if name.is_empty() {
                            None
                        } else {
                            self.view = View::Fleet;
                            self.drill = None;
                            Some(Effect::SwitchMachine {
                                name: name.to_string(),
                            })
                        }
                    }
                    "identity" | "identidad" => {
                        self.view = View::Fleet;
                        self.drill = None;
                        Some(Effect::IdentityStatus)
                    }
                    "identity-link" | "identidad-enlazar" => {
                        Some(Effect::IdentityLink { hostname: None })
                    }
                    _ if command.starts_with("identity-link ") => {
                        let hostname = command.split_once(' ').map(|(_, r)| r.trim()).unwrap_or("");
                        if hostname.is_empty() {
                            None
                        } else {
                            Some(Effect::IdentityLink {
                                hostname: Some(hostname.to_string()),
                            })
                        }
                    }
                    // `projects` alone widens to every known project; with an
                    // argument it scopes to the projects matching that text.
                    _ if command == "projects" || command == "proyectos" => {
                        self.project_scope = None;
                        self.view = View::Sessions;
                        self.drill = None;
                        Some(Effect::RefreshProjects)
                    }
                    _ if command.starts_with("projects ") || command.starts_with("proyectos ") => {
                        let arg = command.split_once(' ').map(|(_, rest)| rest).unwrap_or("");
                        self.project_scope = Some(arg.trim().to_string());
                        self.view = View::Sessions;
                        self.drill = None;
                        Some(Effect::RefreshProjects)
                    }
                    "sessions" | "sesiones" => {
                        self.view = View::Sessions;
                        self.drill = None;
                        Some(Effect::RefreshStatus)
                    }
                    "lead setup" | "lead setup revoke" => {
                        self.view = View::Project;
                        self.drill = None;
                        Some(Effect::WorktreeSetup {
                            action: if command.ends_with("revoke") {
                                "revoke"
                            } else {
                                "inspect"
                            }
                            .into(),
                            fingerprint: None,
                        })
                    }
                    _ if command.starts_with("lead setup trust ") => {
                        let fingerprint = command.trim_start_matches("lead setup trust ").trim();
                        self.view = View::Project;
                        self.drill = None;
                        Some(Effect::WorktreeSetup {
                            action: "trust".into(),
                            fingerprint: Some(fingerprint.into()),
                        })
                    }
                    "project" | "proyecto" => {
                        self.view = View::Project;
                        self.drill = None;
                        Some(Effect::ProjectContext)
                    }
                    // The rules the project brings, over the view where they
                    // are asked for (reglas-de-un-repositorio-ajeno).
                    "project rules" | "reglas del proyecto" => {
                        self.overlays.push(Overlay::ProjectRules { selected: 0 });
                        Some(Effect::ProjectRules { from_tray: false })
                    }
                    // A bare `link` opens the capture field empty: the name
                    // is free, and the palette line would lowercase it.
                    "link" | "vincular" => {
                        self.overlays.push(Overlay::Input {
                            purpose: InputPurpose::LinkSubscription,
                            input: String::new(),
                        });
                        None
                    }
                    // So does a bare `rename`; with its arguments it resolves
                    // inline, from what was typed and not from its lowercase.
                    "rename" | "renombrar" => {
                        self.overlays.push(Overlay::Input {
                            purpose: InputPurpose::RenameSubscription,
                            input: String::new(),
                        });
                        None
                    }
                    _ if command.starts_with("rename ") || command.starts_with("renombrar ") => {
                        let rest = raw.split_once(' ').map(|(_, r)| r.trim()).unwrap_or("");
                        Some(Effect::RenameSubscription(rest.to_string()))
                    }
                    // `unlink <identificador>` resolves inline: an identifier
                    // is lowercase by rule, so the lowercasing is harmless.
                    _ if command.starts_with("unlink ")
                        || command.starts_with("desvincular ")
                        || command.starts_with("quitar ") =>
                    {
                        let name = command.split_once(' ').map(|(_, r)| r.trim()).unwrap_or("");
                        if name.is_empty() {
                            None
                        } else {
                            Some(Effect::UnlinkSubscription(name.to_string()))
                        }
                    }
                    "fleet" | "flota" => {
                        // Core parity: the palette reaches the Fleet like the
                        // digit does, and re-queries the catalog on demand.
                        self.view = View::Fleet;
                        self.drill = None;
                        Some(Effect::RefreshFleet)
                    }
                    // The harness reads BELOW the catalog, in the Fleet view,
                    // because "what governs this agent" is a fact about the
                    // fleet and not a fifth place to navigate to (design D8).
                    // A bare verb reads every agent's pieces; `harness <id>`
                    // narrows to one, and catalog ids survive the palette's
                    // lowercasing because they are lowercase by rule.
                    "harness" => {
                        self.view = View::Fleet;
                        self.drill = None;
                        Some(Effect::RefreshHarness { agent: None })
                    }
                    _ if command.starts_with("harness ") => {
                        let agent = command.split_once(' ').map(|(_, r)| r.trim()).unwrap_or("");
                        if agent.is_empty() {
                            None
                        } else {
                            self.view = View::Fleet;
                            self.drill = None;
                            Some(Effect::RefreshHarness {
                                agent: Some(agent.to_string()),
                            })
                        }
                    }
                    // `race <change> <task>` opens the board of that task's
                    // competitors. Both arguments survive the palette's
                    // lowercasing: change names are kebab-case and task labels
                    // are digits and dots (design D4/D10). Named without them,
                    // the verb has no task to open and closes without acting.
                    _ if command.starts_with("race ") || command.starts_with("carrera ") => {
                        let rest = command.split_once(' ').map(|(_, r)| r).unwrap_or("");
                        let mut parts = rest.split_whitespace();
                        match (parts.next(), parts.next()) {
                            (Some(change), Some(task)) => {
                                self.drill = Some(Drill::Race {
                                    change: change.to_string(),
                                    task: task.to_string(),
                                });
                                Some(Effect::RaceBoard {
                                    change: change.to_string(),
                                    task: task.to_string(),
                                })
                            }
                            _ => None,
                        }
                    }
                    _ => None,
                };
            }
            _ => {}
        }
        None
    }

    /// A free-text field: the text is captured as typed, submitted on Enter and
    /// abandoned on Esc. Nothing here normalizes case or separators — that is
    /// the entire reason this overlay exists rather than the palette line.
    fn reduce_input(&mut self, action: Action) -> Option<Effect> {
        match action {
            Action::InsertChar(c) => {
                if let Some(Overlay::Input { input, .. }) = self.overlays.last_mut() {
                    input.push(c);
                }
                self.link_preview()
            }
            Action::DeleteBack => {
                if let Some(Overlay::Input { input, .. }) = self.overlays.last_mut() {
                    input.pop();
                }
                self.link_preview()
            }
            Action::Back => {
                self.overlays.pop();
                None
            }
            // Flipping which send is armed, without touching the text. The field
            // is left open on purpose: the toggle is a statement of intent, and
            // the user still has to press Enter to act on it.
            Action::ToggleRelay => {
                if let Some(Overlay::Input {
                    purpose: InputPurpose::DirectInstruction { relay },
                    ..
                }) = self.overlays.last_mut()
                {
                    *relay = !*relay;
                }
                None
            }
            Action::Submit => {
                let Some(Overlay::Input { purpose, input }) = self.overlays.last().cloned() else {
                    return None;
                };
                // An empty field submits nothing and stays open: there is no
                // instruction to send, and closing on Enter would look exactly
                // like having sent one.
                if input.trim().is_empty() {
                    return None;
                }
                self.overlays.pop();
                let value = input.trim().to_string();
                match purpose {
                    InputPurpose::DirectInstruction { relay } => Some(Effect::DirectSession {
                        instruction: input,
                        interrupt: relay,
                    }),
                    // A path is trimmed of the whitespace around it and of
                    // nothing else: its case and its separators are what the
                    // filesystem was told to look for.
                    InputPurpose::RegisterProject => Some(Effect::RegisterProject(value)),
                    InputPurpose::ForgetProject => Some(Effect::ForgetProject(value)),
                    InputPurpose::LinkSubscription => Some(Effect::LinkSubscription(value)),
                    InputPurpose::RenameSubscription => Some(Effect::RenameSubscription(value)),
                }
            }
            _ => None,
        }
    }

    /// While a new configuration is being typed, every change of the field asks
    /// what identifier it would get: the field shows it before Enter, and
    /// nothing exists until Enter (flota-en-arbol design D9).
    fn link_preview(&self) -> Option<Effect> {
        match self.overlays.last() {
            Some(Overlay::Input {
                purpose: InputPurpose::LinkSubscription,
                input,
            }) => Some(Effect::PreviewLink(input.clone())),
            _ => None,
        }
    }

    /// The list filter: live while open, committed on Enter, reverted on Esc.
    fn reduce_filter(&mut self, action: Action) -> Option<Effect> {
        match action {
            Action::InsertChar(c) => {
                if let Some(Overlay::Filter { input }) = self.overlays.last_mut() {
                    input.push(c);
                }
            }
            Action::DeleteBack => {
                if let Some(Overlay::Filter { input }) = self.overlays.last_mut() {
                    input.pop();
                }
            }
            Action::Submit => {
                if let Some(Overlay::Filter { input }) = self.overlays.last() {
                    self.session_filter = input.trim().to_string();
                }
                self.overlays.pop();
            }
            // Esc abandons the edit: the committed filter is untouched.
            Action::Back => {
                self.overlays.pop();
            }
            _ => {}
        }
        None
    }

    /// Passive overlays (help, onboarding) close on Back and ignore the rest.
    /// The choices of autonomy, from the one that asks most to the one that asks
    /// least. `None` is the rules alone.
    pub const AUTONOMY: [Option<AutonomyMode>; 4] = [
        Some(AutonomyMode::Manual),
        None,
        Some(AutonomyMode::Semi),
        Some(AutonomyMode::Autonomous),
    ];

    /// The entries of the autonomy list, in the order they are drawn: the way
    /// out of the mode that stops asking when the session is in it, the modes
    /// a list offers, and that mode last, apart from the others.
    #[must_use]
    pub fn autonomy_choices(back: Option<Option<AutonomyMode>>) -> Vec<AutonomyChoice> {
        let mut choices: Vec<AutonomyChoice> = back.map(AutonomyChoice::Back).into_iter().collect();
        choices.extend(Self::AUTONOMY.iter().copied().map(AutonomyChoice::Mode));
        choices.push(AutonomyChoice::Full);
        choices
    }

    /// Tells the autonomy list that the open session runs with no questions,
    /// and what it goes back to (`None` is the rules alone): the way out
    /// becomes its first entry, under the cursor. Said by the loop, which is
    /// what knows the session; without it the list offers no way back to a
    /// mode nobody named.
    pub fn offer_back(&mut self, to: Option<AutonomyMode>) {
        if let Some(Overlay::Autonomy { selected, back }) = self.overlays.last_mut() {
            *back = Some(to);
            *selected = 0;
        }
    }

    /// The same, learned after the list opened — the daemon's answer can
    /// arrive a moment later than the key. The way out is added at the top and
    /// the cursor stays on the entry it was on: a list that changed what Enter
    /// does under a hand already moving would be worse than a late entry.
    pub fn learn_back(&mut self, to: Option<AutonomyMode>) {
        if let Some(Overlay::Autonomy {
            selected,
            back: back @ None,
        }) = self.overlays.last_mut()
        {
            *back = Some(to);
            *selected += 1;
        }
    }

    fn reduce_autonomy(&mut self, action: Action) -> Option<Effect> {
        let Some(Overlay::Autonomy { selected, back }) = self.overlays.last_mut() else {
            return None;
        };
        let choices = Self::autonomy_choices(*back);
        let last = choices.len() - 1;
        match action {
            Action::Move(Direction::Down) | Action::Local('j') => {
                *selected = (*selected + 1).min(last);
                None
            }
            Action::Move(Direction::Up) | Action::Local('k') => {
                *selected = selected.saturating_sub(1);
                None
            }
            Action::DrillIn => {
                let chosen = choices[(*selected).min(last)];
                self.overlays.pop();
                match chosen {
                    // Leaving the mode that stops asking, like changing among
                    // the others, never asks: going down is immediate.
                    AutonomyChoice::Back(mode) | AutonomyChoice::Mode(mode) => {
                        Some(Effect::SetAutonomy(mode))
                    }
                    // Choosing it changes nothing yet: it opens its warning,
                    // on Cancel and with the turn proposed.
                    AutonomyChoice::Full => {
                        self.overlays.push(Overlay::FullWarning {
                            until: AutonomyUntil::Turn,
                            armed: false,
                        });
                        None
                    }
                }
            }
            Action::Back => {
                self.overlays.pop();
                None
            }
            _ => None,
        }
    }

    /// The warning of the mode that stops asking. Enter — the key a hand
    /// presses without reading — closes it and changes nothing, wherever the
    /// focus is, as on the desktop. Turning the mode on takes two keys that are
    /// neither: moving the focus to the option that names the mode, and `y`
    /// on it. `y` alone confirms every other question of this shell, so alone
    /// it does nothing here.
    fn reduce_full_warning(&mut self, action: Action) -> Option<Effect> {
        let Some(Overlay::FullWarning { until, armed }) = self.overlays.last_mut() else {
            return None;
        };
        match action {
            Action::Move(Direction::Down) | Action::Local('j') => {
                *until = AutonomyUntil::Session;
                None
            }
            Action::Move(Direction::Up) | Action::Local('k') => {
                *until = AutonomyUntil::Turn;
                None
            }
            Action::CycleFocus { .. } => {
                *armed = !*armed;
                None
            }
            Action::Move(Direction::Right) => {
                *armed = true;
                None
            }
            Action::Move(Direction::Left) => {
                *armed = false;
                None
            }
            Action::Local('y') if *armed => {
                let until = *until;
                self.overlays.pop();
                Some(Effect::EnterFull(until))
            }
            Action::DrillIn | Action::Back | Action::Local('n') => {
                self.overlays.pop();
                None
            }
            _ => None,
        }
    }

    /// The rules a project brings: the arrows walk them, Enter accepts the one
    /// under the cursor, `d` leaves it, `r` withdraws an accepted one, and `a`
    /// asks before accepting every one that waits. Whether the rule under the
    /// cursor is in the state the key takes is checked by the loop, which has
    /// the list; the cursor is kept inside it by [`Self::fit_project_rules`].
    fn reduce_project_rules(&mut self, action: Action) -> Option<Effect> {
        let Some(Overlay::ProjectRules { selected }) = self.overlays.last_mut() else {
            return None;
        };
        let at = *selected;
        let change = |action| {
            Some(Effect::ChangeProjectRules {
                action,
                selected: Some(at),
            })
        };
        match action {
            Action::Move(Direction::Down) | Action::Local('j') => {
                *selected += 1;
                None
            }
            Action::Move(Direction::Up) | Action::Local('k') => {
                *selected = selected.saturating_sub(1);
                None
            }
            Action::DrillIn => change(ProjectRulesAction::Accept),
            Action::Local('d') => change(ProjectRulesAction::Leave),
            Action::Local('r') => change(ProjectRulesAction::Withdraw),
            Action::AttendPermissions | Action::Local('a') => {
                self.overlays.push(Overlay::Confirm {
                    action: ConfirmAction::AcceptProjectRules,
                });
                None
            }
            Action::Back => {
                self.overlays.pop();
                None
            }
            _ => None,
        }
    }

    /// Keeps the cursor of the rules list inside a list of `count` rules.
    pub fn fit_project_rules(&mut self, count: usize) {
        for overlay in &mut self.overlays {
            if let Overlay::ProjectRules { selected } = overlay {
                *selected = (*selected).min(count.saturating_sub(1));
            }
        }
    }

    fn reduce_passive(&mut self, action: Action) -> Option<Effect> {
        if matches!(action, Action::Back) {
            self.overlays.pop();
        }
        None
    }
}

/// The argument written after one of `verbs` on the palette line, **as typed**.
///
/// The line is lowercased to match a verb, which is right for a verb and wrong
/// for everything after it, so the argument is sliced out of the raw line at the
/// same offset — the verbs are ASCII, so the two strings agree byte for byte up
/// to that point. Returns `None` when the line is not one of these verbs, and
/// `Some("")` when the verb was typed with nothing after it.
fn argument_of(command: &str, raw: &str, verbs: &[&str]) -> Option<String> {
    for verb in verbs {
        if command == *verb {
            return Some(String::new());
        }
        if let Some(rest) = command.strip_prefix(verb)
            && rest.starts_with(' ')
        {
            return Some(raw[verb.len()..].trim().to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::keymap::{Key, resolve};

    /// Drives the state the way the event loop does: resolve the key in the
    /// current input mode, then reduce.
    fn press(state: &mut ShellState, key: Key) -> Option<Effect> {
        let action = resolve(key, state.input_mode());
        state.reduce(action)
    }

    /// Types a palette line and submits it.
    fn palette(state: &mut ShellState, line: &str) -> Option<Effect> {
        press(state, Key::Char(':'));
        for c in line.chars() {
            press(state, Key::Char(c));
        }
        press(state, Key::Enter)
    }

    // Scenario: La paleta de la TUI envía un aviso de prueba
    #[test]
    fn the_palette_asks_for_a_test_notice_in_both_languages() {
        // A rehearsal is the only moment a misconfigured notice is visible, so it
        // has to be reachable without leaving a session waiting and walking away.
        for command in ["notice-test", "aviso-prueba"] {
            let mut state = ShellState::new();
            assert_eq!(
                palette(&mut state, command),
                Some(Effect::TestNotice),
                "`{command}` rehearses the notice"
            );
        }
    }

    #[test]
    fn the_link_verb_captures_the_name_exactly_as_typed() {
        // Scenario: El verbo de vínculo captura el nombre tal cual
        // Scenario: El identificador se ve antes de confirmar
        // The palette line lowercases; the Input overlay does not. The first
        // word is the agent and everything after it is the name, with its
        // capitals and its spaces.
        let mut s = ShellState::new();
        palette(&mut s, "link");
        assert!(matches!(
            s.top_overlay(),
            Some(Overlay::Input {
                purpose: InputPurpose::LinkSubscription,
                ..
            })
        ));
        // Every change of the field asks for the identifier it would get, and
        // carries the field as it stands. Nothing is created by asking.
        let mut asked = Vec::new();
        for c in "claude-code Cuenta del  Trabajo".chars() {
            asked.push(press(&mut s, Key::Char(c)));
        }
        assert_eq!(
            asked.last().unwrap(),
            &Some(Effect::PreviewLink(
                "claude-code Cuenta del  Trabajo".into()
            ))
        );
        assert!(
            asked
                .iter()
                .all(|effect| matches!(effect, Some(Effect::PreviewLink(_)))),
            "typing only ever asks: {asked:?}"
        );
        assert_eq!(
            press(&mut s, Key::Backspace),
            Some(Effect::PreviewLink("claude-code Cuenta del  Trabaj".into())),
            "deleting asks again"
        );
        press(&mut s, Key::Char('o'));
        let effect = press(&mut s, Key::Enter);
        assert_eq!(
            effect,
            Some(Effect::LinkSubscription(
                "claude-code Cuenta del  Trabajo".into()
            )),
            "capitals and the spaces inside the name survive the capture"
        );
        assert_eq!(
            first_word_and_rest("claude-code Cuenta del  Trabajo"),
            Some(("claude-code", "Cuenta del  Trabajo")),
            "the agent is the first word and the rest is the name, verbatim"
        );
        assert_eq!(
            first_word_and_rest("  claude-code   Trabajo  "),
            Some(("claude-code", "Trabajo"))
        );
        assert_eq!(first_word_and_rest("claude-code"), None);
        assert_eq!(first_word_and_rest("claude-code   "), None);
        assert_eq!(first_word_and_rest(""), None);

        // No other field asks for an identifier.
        let mut other = ShellState::new();
        palette(&mut other, "projects register");
        assert_eq!(press(&mut other, Key::Char('x')), None);

        // And `unlink <identificador>` resolves inline: an identifier is
        // lowercase by rule, so the palette's lowercasing cannot corrupt one.
        for line in ["unlink personal-2", "quitar personal-2"] {
            let mut s2 = ShellState::new();
            assert_eq!(
                palette(&mut s2, line),
                Some(Effect::UnlinkSubscription("personal-2".into())),
                "{line}"
            );
        }
    }

    #[test]
    fn the_rename_verb_keeps_the_new_name_as_typed() {
        // Scenario: Renombrar desde la paleta conserva el identificador
        // Bare, it opens the capture field…
        let mut s = ShellState::new();
        palette(&mut s, "rename");
        assert!(matches!(
            s.top_overlay(),
            Some(Overlay::Input {
                purpose: InputPurpose::RenameSubscription,
                ..
            })
        ));
        for c in "trabajo Cliente A".chars() {
            assert_eq!(
                press(&mut s, Key::Char(c)),
                None,
                "renaming derives no identifier: there is nothing to ask"
            );
        }
        assert_eq!(
            press(&mut s, Key::Enter),
            Some(Effect::RenameSubscription("trabajo Cliente A".into()))
        );
        // …and with its arguments it resolves inline, from what was typed: the
        // palette's own lowercase copy is only used to recognise the verb.
        for line in ["rename trabajo Cliente A", "renombrar trabajo Cliente A"] {
            let mut inline = ShellState::new();
            assert_eq!(
                palette(&mut inline, line),
                Some(Effect::RenameSubscription("trabajo Cliente A".into())),
                "{line}"
            );
        }
        // The identifier is the first word; the name is everything after it.
        assert_eq!(
            first_word_and_rest("trabajo Cliente A"),
            Some(("trabajo", "Cliente A"))
        );
    }

    #[test]
    fn the_race_verb_opens_the_board_of_a_task() {
        let mut s = ShellState::new();
        let effect = palette(&mut s, "race dark-mode 1.1");
        assert_eq!(
            effect,
            Some(Effect::RaceBoard {
                change: "dark-mode".into(),
                task: "1.1".into()
            }),
            "the verb asks the daemon for that task's lanes"
        );
        assert_eq!(
            s.drill(),
            Some(&Drill::Race {
                change: "dark-mode".into(),
                task: "1.1".into()
            }),
            "and the shell is drilled into the board, not into a session"
        );
        // The Spanish spelling opens the same board.
        let mut es = ShellState::new();
        assert!(palette(&mut es, "carrera dark-mode 1.1").is_some());
    }

    #[test]
    fn the_race_verb_without_a_task_opens_nothing() {
        // Half an invocation has no board to open. Closing the palette without
        // acting is the honest answer; guessing a task would not be.
        let mut s = ShellState::new();
        assert_eq!(palette(&mut s, "race dark-mode"), None);
        assert!(!s.is_drilled());
        assert_eq!(palette(&mut ShellState::new(), "race"), None);
    }

    #[test]
    fn the_board_drill_does_not_disturb_the_session_drill() {
        // The two drills are one field now, so the reducer must still tell them
        // apart: cancelling a session is a session-drill gesture, and it must
        // not fire while the board is what is open.
        let mut s = ShellState::new();
        palette(&mut s, "race dark-mode 1.1");
        press(&mut s, Key::Char('x'));
        assert!(
            s.top_overlay().is_none(),
            "cancel-session does not trigger from the race board"
        );
        // Back leaves the board and returns to the list level, not to a quit.
        press(&mut s, Key::Esc);
        assert!(!s.is_drilled());
        assert!(
            s.top_overlay().is_none(),
            "leaving the board is not quitting"
        );
    }

    #[test]
    fn digit_switches_first_level_view_and_clears_drill() {
        let mut s = ShellState::new();
        press(&mut s, Key::Enter); // drill into Session
        assert!(s.is_drilled());
        press(&mut s, Key::Char('2')); // digit switches view globally
        assert_eq!(s.view(), View::Project);
        assert!(!s.is_drilled());
    }

    #[test]
    fn drill_in_and_back_pop_one_level() {
        let mut s = ShellState::new();
        press(&mut s, Key::Enter);
        assert!(s.is_drilled());
        press(&mut s, Key::Esc); // back closes the drill
        assert!(!s.is_drilled());
    }

    #[test]
    fn top_level_back_asks_to_quit_then_confirm_quits() {
        let mut s = ShellState::new();
        assert!(press(&mut s, Key::Char('q')).is_none());
        assert!(matches!(
            s.top_overlay(),
            Some(Overlay::Confirm {
                action: ConfirmAction::Quit
            })
        ));
        // Esc cancels the confirmation safely (no quit).
        assert!(press(&mut s, Key::Esc).is_none());
        assert!(s.top_overlay().is_none());
        // Ask again and confirm with Enter.
        press(&mut s, Key::Char('q'));
        assert_eq!(press(&mut s, Key::Enter), Some(Effect::Quit));
    }

    #[test]
    fn attend_permissions_jumps_to_tray_from_any_view() {
        let mut s = ShellState::new();
        press(&mut s, Key::Char('2'));
        assert_eq!(s.view(), View::Project);
        press(&mut s, Key::Char('a'));
        assert_eq!(s.view(), View::Permissions);
    }

    #[test]
    fn palette_captures_text_and_digits_do_not_switch_view() {
        let mut s = ShellState::new();
        press(&mut s, Key::Char(':'));
        assert_eq!(s.input_mode(), InputMode::TextInput);
        press(&mut s, Key::Char('3')); // digit is text, not a view switch
        assert_eq!(s.view(), View::Sessions);
        assert!(matches!(s.top_overlay(), Some(Overlay::Palette { input }) if input == "3"));
        press(&mut s, Key::Esc); // Esc leaves the field
        assert!(s.top_overlay().is_none());
    }

    #[test]
    fn cancel_session_requires_confirmation_and_only_in_a_session() {
        let mut s = ShellState::new();
        // Not drilled: no confirmation appears.
        press(&mut s, Key::Char('x'));
        assert!(s.top_overlay().is_none());
        // Drill into a session, then `x` asks to confirm; confirm cancels.
        press(&mut s, Key::Enter);
        press(&mut s, Key::Char('x'));
        assert!(matches!(
            s.top_overlay(),
            Some(Overlay::Confirm {
                action: ConfirmAction::CancelSession
            })
        ));
        assert_eq!(
            press(&mut s, Key::Char('y')),
            Some(Effect::CancelActiveSession)
        );
    }

    #[test]
    fn help_opens_and_closes() {
        let mut s = ShellState::new();
        press(&mut s, Key::Char('?'));
        assert!(matches!(s.top_overlay(), Some(Overlay::Help)));
        press(&mut s, Key::Esc);
        assert!(s.top_overlay().is_none());
    }

    #[test]
    fn palette_shutdown_command_asks_to_confirm_then_effects_shutdown() {
        // Scenario: Apagado del daemon superficiado
        // desde la paleta, con confirmación.
        let mut s = ShellState::new();
        press(&mut s, Key::Char(':'));
        for c in "shutdown".chars() {
            press(&mut s, Key::Char(c));
        }
        press(&mut s, Key::Enter); // submit
        assert!(matches!(
            s.top_overlay(),
            Some(Overlay::Confirm {
                action: ConfirmAction::Shutdown
            })
        ));
        assert_eq!(press(&mut s, Key::Enter), Some(Effect::ShutdownDaemon));
    }

    #[test]
    fn palette_unknown_command_just_closes() {
        let mut s = ShellState::new();
        press(&mut s, Key::Char(':'));
        for c in "frobnicate".chars() {
            press(&mut s, Key::Char(c));
        }
        press(&mut s, Key::Enter);
        assert!(s.top_overlay().is_none());
    }

    #[test]
    fn palette_status_command_refreshes() {
        // Scenario: Capacidad alcanzable por la paleta
        // status refresca.
        let mut s = ShellState::new();
        press(&mut s, Key::Char(':'));
        for c in "status".chars() {
            press(&mut s, Key::Char(c));
        }
        assert_eq!(press(&mut s, Key::Enter), Some(Effect::RefreshStatus));
        assert!(s.top_overlay().is_none());
    }

    #[test]
    fn tray_enter_approves_and_d_denies() {
        let mut s = ShellState::new();
        press(&mut s, Key::Char('3')); // Permissions view
        assert_eq!(s.view(), View::Permissions);
        assert_eq!(press(&mut s, Key::Enter), Some(Effect::ApprovePermission));
        assert_eq!(press(&mut s, Key::Char('d')), Some(Effect::DenyPermission));
    }

    #[test]
    fn the_session_rule_is_one_key_and_the_autonomy_is_a_choice() {
        // Scenario: Permitir en la sesión es un gesto
        // Scenario: Cambiar la autonomía de la sesión abierta
        let mut s = ShellState::new();
        assert_eq!(press(&mut s, Key::Char('s')), None, "only in the tray");
        press(&mut s, Key::Char('3'));
        assert_eq!(press(&mut s, Key::Char('s')), Some(Effect::AllowInSession));
        assert_eq!(press(&mut s, Key::Char('m')), None, "only in a session");

        press(&mut s, Key::Char('1'));
        press(&mut s, Key::Enter);
        // Opening the list asks the loop for what is true of the session now.
        assert_eq!(press(&mut s, Key::Char('m')), Some(Effect::AutonomyOpened));
        assert!(matches!(s.top_overlay(), Some(Overlay::Autonomy { .. })));
        press(&mut s, Key::Down);
        press(&mut s, Key::Down);
        assert_eq!(
            press(&mut s, Key::Enter),
            Some(Effect::SetAutonomy(Some(AutonomyMode::Semi)))
        );
        assert!(s.top_overlay().is_none());
        // The rules alone are a choice like any other, and Esc is none.
        press(&mut s, Key::Char('m'));
        press(&mut s, Key::Char('j'));
        assert_eq!(press(&mut s, Key::Enter), Some(Effect::SetAutonomy(None)));
        press(&mut s, Key::Char('m'));
        assert_eq!(press(&mut s, Key::Esc), None);
        assert!(s.top_overlay().is_none());
    }

    /// A shell drilled into a session, with its autonomy list open.
    fn autonomy_list() -> ShellState {
        let mut s = ShellState::new();
        press(&mut s, Key::Enter);
        assert_eq!(press(&mut s, Key::Char('m')), Some(Effect::AutonomyOpened));
        s
    }

    /// The same, with the cursor on the last entry: the mode that stops asking.
    fn on_the_full_entry() -> ShellState {
        let mut s = autonomy_list();
        for _ in 0..8 {
            press(&mut s, Key::Down);
        }
        s
    }

    #[test]
    fn the_list_offers_no_questions_last_and_choosing_it_changes_nothing_yet() {
        // Scenario: Enter cancela
        //
        // The mode is the last entry, after the ones a list offers side by
        // side, and it is not among them.
        let choices = ShellState::autonomy_choices(None);
        assert_eq!(choices.last(), Some(&AutonomyChoice::Full));
        assert_eq!(choices.len(), ShellState::AUTONOMY.len() + 1);
        assert!(
            !ShellState::AUTONOMY.contains(&Some(AutonomyMode::Full)),
            "it is never one of the modes a list offers side by side"
        );

        // Choosing it sends nothing: it opens the warning, on Cancel and with
        // the turn proposed.
        let mut s = on_the_full_entry();
        assert_eq!(press(&mut s, Key::Enter), None);
        assert_eq!(
            s.top_overlay(),
            Some(&Overlay::FullWarning {
                until: AutonomyUntil::Turn,
                armed: false,
            })
        );
        // Enter there cancels: no effect, and the warning is gone.
        assert_eq!(press(&mut s, Key::Enter), None);
        assert!(s.top_overlay().is_none());
        assert!(s.is_drilled(), "back in the session, as it was");
    }

    #[test]
    fn every_way_out_of_the_warning_but_the_explicit_yes_keeps_the_mode() {
        // Scenario: Enter cancela
        for key in [
            Key::Enter,
            Key::Esc,
            Key::Char('q'),
            Key::Backspace,
            Key::Char('n'),
        ] {
            let mut s = on_the_full_entry();
            press(&mut s, Key::Enter);
            assert_eq!(press(&mut s, key), None, "{key:?}");
            assert!(s.top_overlay().is_none(), "{key:?} closes the warning");
        }
        // Enter closes it wherever the focus is: on the option that names the
        // mode, too.
        for focus in [Key::Tab, Key::BackTab, Key::Right] {
            let mut s = on_the_full_entry();
            press(&mut s, Key::Enter);
            press(&mut s, focus);
            assert!(matches!(
                s.top_overlay(),
                Some(Overlay::FullWarning { armed: true, .. })
            ));
            assert_eq!(press(&mut s, Key::Enter), None, "after {focus:?}");
            assert!(s.top_overlay().is_none(), "Enter after {focus:?} closes it");
        }
        // Keys that mean something elsewhere mean nothing here: `y` confirms
        // every other question of this shell, and alone it does not confirm
        // this one.
        for key in [
            Key::Char('y'),
            Key::Char('a'),
            Key::Char('x'),
            Key::Char('1'),
        ] {
            let mut s = on_the_full_entry();
            press(&mut s, Key::Enter);
            assert_eq!(press(&mut s, key), None, "{key:?}");
            assert!(
                matches!(
                    s.top_overlay(),
                    Some(Overlay::FullWarning { armed: false, .. })
                ),
                "{key:?} leaves the warning as it was"
            );
        }
        // Choosing a reach is not saying yes: `y` still does nothing, and
        // Enter still cancels.
        let mut s = on_the_full_entry();
        press(&mut s, Key::Enter);
        press(&mut s, Key::Down);
        assert_eq!(press(&mut s, Key::Char('y')), None);
        assert_eq!(press(&mut s, Key::Enter), None);
        assert!(s.top_overlay().is_none());
        // And once the focus is back on Cancel, `y` is nothing again.
        for (there, back) in [(Key::Tab, Key::Tab), (Key::Right, Key::Left)] {
            let mut s = on_the_full_entry();
            press(&mut s, Key::Enter);
            press(&mut s, there);
            press(&mut s, back);
            assert_eq!(press(&mut s, Key::Char('y')), None);
            assert!(matches!(
                s.top_overlay(),
                Some(Overlay::FullWarning { armed: false, .. })
            ));
        }
    }

    #[test]
    fn only_y_on_the_option_that_names_the_mode_declares_it_with_the_reach_chosen() {
        // Scenario: Enter cancela
        // (its other half: what does turn the mode on, and with which reach)
        let mut s = on_the_full_entry();
        press(&mut s, Key::Enter);
        press(&mut s, Key::Tab);
        assert_eq!(
            press(&mut s, Key::Char('y')),
            Some(Effect::EnterFull(AutonomyUntil::Turn)),
            "the turn is the reach proposed"
        );
        assert!(s.top_overlay().is_none());

        for (down, up) in [(Key::Down, Key::Up), (Key::Char('j'), Key::Char('k'))] {
            let mut s = on_the_full_entry();
            press(&mut s, Key::Enter);
            press(&mut s, down);
            press(&mut s, down);
            press(&mut s, Key::Right);
            assert_eq!(
                press(&mut s, Key::Char('y')),
                Some(Effect::EnterFull(AutonomyUntil::Session))
            );
            // Back to the turn, with the other key.
            let mut s = on_the_full_entry();
            press(&mut s, Key::Enter);
            press(&mut s, down);
            press(&mut s, up);
            press(&mut s, Key::BackTab);
            assert_eq!(
                press(&mut s, Key::Char('y')),
                Some(Effect::EnterFull(AutonomyUntil::Turn))
            );
        }
    }

    #[test]
    fn leaving_no_questions_is_the_first_entry_and_never_asks() {
        // Scenario: La cabecera lo dice sin color
        // (its way out, design D7: one gesture, with no confirmation)
        let mut s = autonomy_list();
        // The loop says the session runs with no questions and goes back to
        // `semi`: the way out is first, and under the cursor.
        s.offer_back(Some(AutonomyMode::Semi));
        assert_eq!(
            s.top_overlay(),
            Some(&Overlay::Autonomy {
                selected: 0,
                back: Some(Some(AutonomyMode::Semi)),
            })
        );
        assert_eq!(
            ShellState::autonomy_choices(Some(Some(AutonomyMode::Semi)))[0],
            AutonomyChoice::Back(Some(AutonomyMode::Semi))
        );
        assert_eq!(
            press(&mut s, Key::Enter),
            Some(Effect::SetAutonomy(Some(AutonomyMode::Semi))),
            "one gesture, and nothing to confirm"
        );
        assert!(s.top_overlay().is_none());

        // Back to the rules alone is a way out like any other.
        let mut s = autonomy_list();
        s.offer_back(None);
        assert_eq!(press(&mut s, Key::Enter), Some(Effect::SetAutonomy(None)));

        // Any other entry leaves at once too, and the list is one longer.
        let mut s = autonomy_list();
        s.offer_back(Some(AutonomyMode::Semi));
        press(&mut s, Key::Down);
        assert_eq!(
            press(&mut s, Key::Enter),
            Some(Effect::SetAutonomy(Some(AutonomyMode::Manual)))
        );
        // The mode itself is still last: asked for again, it opens its warning
        // again, which is how its reach is changed.
        let mut s = autonomy_list();
        s.offer_back(Some(AutonomyMode::Semi));
        for _ in 0..8 {
            press(&mut s, Key::Down);
        }
        assert_eq!(press(&mut s, Key::Enter), None);
        assert!(matches!(s.top_overlay(), Some(Overlay::FullWarning { .. })));

        // With no list open there is nothing to tell.
        let mut s = ShellState::new();
        s.offer_back(Some(AutonomyMode::Semi));
        s.learn_back(Some(AutonomyMode::Semi));
        assert!(s.top_overlay().is_none());
    }

    #[test]
    fn a_way_out_learned_late_does_not_move_what_enter_does() {
        // Scenario: La cabecera lo dice sin color
        // (its way out, when the daemon answers after the list opened)
        let mut s = autonomy_list();
        press(&mut s, Key::Down);
        press(&mut s, Key::Down);
        // The cursor is on `semi`; the daemon now says the session runs with
        // no questions. The way out appears first, and Enter still means semi.
        s.learn_back(Some(AutonomyMode::Manual));
        assert_eq!(
            s.top_overlay(),
            Some(&Overlay::Autonomy {
                selected: 3,
                back: Some(Some(AutonomyMode::Manual)),
            })
        );
        // Said again, it changes nothing: the list already knows.
        s.learn_back(None);
        assert_eq!(
            press(&mut s, Key::Enter),
            Some(Effect::SetAutonomy(Some(AutonomyMode::Semi)))
        );
    }

    #[test]
    fn tray_create_rule_is_gated_by_confirmation() {
        // Scenario: Aprobar y crear regla
        // confirmar la regla antes de persistir.
        let mut s = ShellState::new();
        press(&mut s, Key::Char('3'));
        assert!(press(&mut s, Key::Char('r')).is_none());
        assert!(matches!(
            s.top_overlay(),
            Some(Overlay::Confirm {
                action: ConfirmAction::CreateRule
            })
        ));
        // Enter confirms → the effect approves and persists the rule.
        assert_eq!(
            press(&mut s, Key::Enter),
            Some(Effect::CreateRuleForPermission)
        );
        // Esc would have cancelled without acting.
        press(&mut s, Key::Char('3'));
        press(&mut s, Key::Char('r'));
        assert!(press(&mut s, Key::Esc).is_none());
        assert!(s.top_overlay().is_none());
    }

    #[test]
    fn tray_decide_keys_do_nothing_outside_the_permissions_view() {
        let mut s = ShellState::new(); // Sessions view
        assert!(press(&mut s, Key::Char('d')).is_none());
        assert!(press(&mut s, Key::Char('r')).is_none());
        assert!(s.top_overlay().is_none());
    }

    #[test]
    fn palette_fleet_command_switches_view_and_refreshes() {
        // Scenario: registro de `fleet` en la paleta (obligación de tui-shell).
        let mut s = ShellState::new();
        press(&mut s, Key::Char(':'));
        for c in "fleet".chars() {
            press(&mut s, Key::Char(c));
        }
        assert_eq!(press(&mut s, Key::Enter), Some(Effect::RefreshFleet));
        assert_eq!(s.view(), View::Fleet);
        assert!(s.top_overlay().is_none());
    }

    // Scenario: Enviar y encolar con las teclas del terminal
    #[test]
    fn the_terminal_queues_with_enter_and_relays_with_tab_then_enter() {
        // The terminal's twin of the desktop's two chords. It is not the same
        // keys and does not try to be: the living spec forbids depending on
        // Ctrl combinations the TTY captures, so the gesture is `Tab` to arm
        // the relay and `Enter` to send (sesiones-en-la-barra design D6).
        let mut s = ShellState::new();
        palette(&mut s, "direct");
        for c in "sigue".chars() {
            press(&mut s, Key::Char(c));
        }
        // Enter alone QUEUES: the turn in flight is left to finish.
        assert_eq!(
            press(&mut s, Key::Enter),
            Some(Effect::DirectSession {
                instruction: "sigue".into(),
                interrupt: false
            }),
            "Enter queues behind the turn in flight"
        );

        // Tab arms the relay; the same Enter then interrupts and sends.
        let mut s = ShellState::new();
        palette(&mut s, "direct");
        for c in "no".chars() {
            press(&mut s, Key::Char(c));
        }
        assert!(
            press(&mut s, Key::Tab).is_none(),
            "arming is a statement of intent, not a send"
        );
        assert_eq!(
            press(&mut s, Key::Enter),
            Some(Effect::DirectSession {
                instruction: "no".into(),
                interrupt: true
            }),
            "Tab then Enter relays"
        );

        // And the field says which key does which BEFORE anything is pressed.
        let hint = crate::shell::messages::text(
            crate::shell::messages::Msg::DirectHint,
            crate::shell::messages::Lang::Es,
        );
        assert!(
            hint.contains("Tab") && hint.contains("Enter"),
            "the footer names both keys: {hint}"
        );
    }

    // Scenario: La paleta muestra el diagnóstico, también sin daemon
    #[test]
    fn palette_doctor_reads_in_the_catalog_view_in_both_languages() {
        for command in ["doctor", "diagnostico", "diagnóstico"] {
            let mut s = ShellState::new();
            press(&mut s, Key::Char(':'));
            for c in command.chars() {
                press(&mut s, Key::Char(c));
            }
            assert_eq!(press(&mut s, Key::Enter), Some(Effect::Doctor), "{command}");
            assert_eq!(s.view(), View::Fleet, "{command}");
        }
    }

    // Scenario: Máquinas desde la paleta
    #[test]
    fn palette_machines_reads_in_the_catalog_view_in_both_languages() {
        for command in ["machines", "maquinas", "máquinas"] {
            let mut s = ShellState::new();
            press(&mut s, Key::Char(':'));
            for c in command.chars() {
                press(&mut s, Key::Char(c));
            }
            assert_eq!(
                press(&mut s, Key::Enter),
                Some(Effect::Machines),
                "{command}"
            );
            assert_eq!(s.view(), View::Fleet, "{command}");
        }
    }

    // Scenario: Cambiar de máquina desde la paleta reconecta
    #[test]
    fn palette_machine_takes_the_name_verbatim_in_both_languages() {
        for command in ["machine la-torre", "maquina la-torre", "máquina la-torre"] {
            let mut s = ShellState::new();
            press(&mut s, Key::Char(':'));
            for c in command.chars() {
                press(&mut s, Key::Char(c));
            }
            assert_eq!(
                press(&mut s, Key::Enter),
                Some(Effect::SwitchMachine {
                    name: "la-torre".into()
                }),
                "{command}"
            );
        }
        // A bare `machine` with no name is not a switch to nowhere.
        let mut s = ShellState::new();
        press(&mut s, Key::Char(':'));
        for c in "machine ".chars() {
            press(&mut s, Key::Char(c));
        }
        assert_eq!(press(&mut s, Key::Enter), None);
    }

    // Scenario: Identidad desde la paleta
    #[test]
    fn palette_identity_reads_in_the_catalog_view_in_both_languages() {
        for command in ["identity", "identidad"] {
            let mut s = ShellState::new();
            press(&mut s, Key::Char(':'));
            for c in command.chars() {
                press(&mut s, Key::Char(c));
            }
            assert_eq!(
                press(&mut s, Key::Enter),
                Some(Effect::IdentityStatus),
                "{command}"
            );
            // Where the answer is going to be drawn, for the same reason the
            // harness does it: a fact about this machine, not a fifth quadrant.
            assert_eq!(s.view(), View::Fleet, "{command}");
            assert!(s.top_overlay().is_none(), "{command}");
        }
    }

    #[test]
    fn palette_identity_link_asks_for_the_gesture_and_never_navigates() {
        for command in ["identity-link", "identidad-enlazar"] {
            let mut s = ShellState::new();
            let before = s.view();
            press(&mut s, Key::Char(':'));
            for c in command.chars() {
                press(&mut s, Key::Char(c));
            }
            assert_eq!(
                press(&mut s, Key::Enter),
                Some(Effect::IdentityLink { hostname: None }),
                "{command}"
            );
            // The gesture arrives as a notice, so there is nowhere to go.
            assert_eq!(s.view(), before, "{command}");
        }
        // And a name after the verb is carried verbatim.
        let mut s = ShellState::new();
        press(&mut s, Key::Char(':'));
        for c in "identity-link el-portatil".chars() {
            press(&mut s, Key::Char(c));
        }
        assert_eq!(
            press(&mut s, Key::Enter),
            Some(Effect::IdentityLink {
                hostname: Some("el-portatil".into())
            })
        );
    }

    #[test]
    fn palette_harness_command_reads_in_the_fleet_view() {
        let mut s = ShellState::new();
        press(&mut s, Key::Char(':'));
        for c in "harness".chars() {
            press(&mut s, Key::Char(c));
        }
        assert_eq!(
            press(&mut s, Key::Enter),
            Some(Effect::RefreshHarness { agent: None })
        );
        assert_eq!(s.view(), View::Fleet);
        assert!(s.top_overlay().is_none());
    }

    #[test]
    fn palette_harness_command_narrows_to_one_agent() {
        let mut s = ShellState::new();
        press(&mut s, Key::Char(':'));
        for c in "harness claude".chars() {
            press(&mut s, Key::Char(c));
        }
        assert_eq!(
            press(&mut s, Key::Enter),
            Some(Effect::RefreshHarness {
                agent: Some("claude".into())
            })
        );
        assert_eq!(s.view(), View::Fleet);
    }

    #[test]
    fn onboarding_shows_and_dismisses() {
        // Scenario: Saltable
        // Esc/`q` descarta el onboarding.
        let mut s = ShellState::new();
        s.show_onboarding();
        assert!(matches!(s.top_overlay(), Some(Overlay::Onboarding)));
        press(&mut s, Key::Char('q'));
        assert!(s.top_overlay().is_none());
    }
    #[test]
    fn the_filter_captures_text_commits_on_enter_and_reverts_on_esc() {
        // Scenario: Filtro por proyecto reduce a un grupo
        let mut s = ShellState::new();
        press(&mut s, Key::Char('/'));
        assert!(matches!(s.top_overlay(), Some(Overlay::Filter { .. })));
        assert_eq!(
            s.input_mode(),
            InputMode::TextInput,
            "the filter takes text"
        );
        // A digit typed into the filter is text, not navigation.
        for c in "beta2".chars() {
            press(&mut s, Key::Char(c));
        }
        assert_eq!(s.view(), View::Sessions, "typing 2 did not switch views");
        assert_eq!(s.effective_filter(), "beta2", "filtering is live");
        press(&mut s, Key::Backspace);
        press(&mut s, Key::Enter);
        assert!(s.top_overlay().is_none());
        assert_eq!(s.effective_filter(), "beta", "Enter commits the filter");

        // Esc abandons the edit and keeps the committed filter.
        press(&mut s, Key::Char('/'));
        press(&mut s, Key::Char('x'));
        press(&mut s, Key::Esc);
        assert_eq!(s.effective_filter(), "beta");
    }

    #[test]
    fn the_filter_is_inert_where_no_list_has_one() {
        let mut s = ShellState::new();
        press(&mut s, Key::Char('2')); // Project view
        press(&mut s, Key::Char('/'));
        assert!(s.top_overlay().is_none(), "no filter is announced falsely");
    }

    #[test]
    fn the_direction_verb_opens_its_field_and_sends_the_text_untouched() {
        // Scenario: El verbo de dirección deja de estar reservado y queda cableado
        // Scenario: El texto libre llega intacto al daemon
        // Scenario: El texto de la instrucción no se altera
        let mut s = ShellState::new();
        press(&mut s, Key::Char(':'));
        for c in "direct".chars() {
            press(&mut s, Key::Char(c));
        }
        // Activating it produces its field. It used to fall through to `_ =>
        // None`, which closed the overlay and did nothing at all.
        assert!(press(&mut s, Key::Enter).is_none());
        assert!(
            matches!(
                s.top_overlay(),
                Some(Overlay::Input {
                    purpose: InputPurpose::DirectInstruction { relay: false },
                    ..
                })
            ),
            "the verb opens its instruction field, never a silent close: {:?}",
            s.top_overlay()
        );
        assert_eq!(s.input_mode(), InputMode::TextInput);

        // Capitals, digits and punctuation are text here — the palette line
        // would have lowercased every one of them.
        for c in "Arregla el Build 2 ahora".chars() {
            press(&mut s, Key::Char(c));
        }
        assert_eq!(
            s.view(),
            View::Sessions,
            "typing 2 did not switch views: this field takes text"
        );
        assert_eq!(
            press(&mut s, Key::Enter),
            Some(Effect::DirectSession {
                instruction: "Arregla el Build 2 ahora".into(),
                interrupt: false,
            }),
            "the instruction leaves exactly as it was typed"
        );
        assert!(s.top_overlay().is_none());
    }

    #[test]
    fn the_instruction_field_holds_on_empty_and_abandons_on_esc() {
        let mut s = ShellState::new();
        press(&mut s, Key::Char(':'));
        for c in "dirigir".chars() {
            press(&mut s, Key::Char(c));
        }
        press(&mut s, Key::Enter);
        // Enter on an empty field sends nothing and keeps the field: closing it
        // would look exactly like having sent something.
        assert!(press(&mut s, Key::Enter).is_none());
        assert!(matches!(s.top_overlay(), Some(Overlay::Input { .. })));
        // Esc abandons it.
        press(&mut s, Key::Esc);
        assert!(s.top_overlay().is_none());
    }

    #[test]
    fn an_instruction_typed_on_the_palette_line_seeds_the_field_with_its_case() {
        // The line is lowercased before it is matched, so anything written
        // after the verb is taken from the raw line instead — otherwise typing
        // the instruction in one go would silently change it.
        let mut s = ShellState::new();
        press(&mut s, Key::Char(':'));
        for c in "direct Arregla el Build".chars() {
            press(&mut s, Key::Char(c));
        }
        press(&mut s, Key::Enter);
        assert!(
            matches!(s.top_overlay(), Some(Overlay::Input { input, .. }) if input == "Arregla el Build"),
            "the argument keeps its capitals: {:?}",
            s.top_overlay()
        );
    }

    #[test]
    fn the_registry_verbs_are_read_before_the_scope_filter_that_shares_their_prefix() {
        // Scenario: El discriminador de un verbo no se confunde con un filtro
        // `projects <text>` already means "narrow the scope to these projects",
        // so `projects register /Repos/Beta` would have been read as a filter
        // called `register /repos/beta` — an order turned into a filter, in
        // silence. The verb is resolved first, and its path keeps its case.
        let mut s = ShellState::new();
        press(&mut s, Key::Char(':'));
        for c in "projects register /Repos/Beta".chars() {
            press(&mut s, Key::Char(c));
        }
        assert!(
            press(&mut s, Key::Enter).is_none(),
            "no effect yet: a field"
        );
        assert!(
            matches!(
                s.top_overlay(),
                Some(Overlay::Input { purpose: InputPurpose::RegisterProject, input }) if input == "/Repos/Beta"
            ),
            "the path reaches the field with its capitals: {:?}",
            s.top_overlay()
        );
        assert_eq!(
            s.project_scope(),
            None,
            "and the scope filter never saw the line"
        );
        assert_eq!(
            press(&mut s, Key::Enter),
            Some(Effect::RegisterProject("/Repos/Beta".into()))
        );

        // The filter arm keeps working for everything that is not a verb.
        let mut filter = ShellState::new();
        press(&mut filter, Key::Char(':'));
        for c in "projects beta".chars() {
            press(&mut filter, Key::Char(c));
        }
        assert_eq!(
            press(&mut filter, Key::Enter),
            Some(Effect::RefreshProjects)
        );
        assert_eq!(filter.project_scope(), Some("beta"));
    }

    #[test]
    fn forgetting_a_project_takes_the_path_as_typed() {
        // Scenario: Alta y baja de proyecto tecleando la ruta
        let mut s = ShellState::new();
        press(&mut s, Key::Char(':'));
        for c in "projects forget".chars() {
            press(&mut s, Key::Char(c));
        }
        press(&mut s, Key::Enter);
        for c in "/Repos/Beta".chars() {
            press(&mut s, Key::Char(c));
        }
        assert_eq!(
            press(&mut s, Key::Enter),
            Some(Effect::ForgetProject("/Repos/Beta".into())),
            "a lowercased path names a different directory where case matters"
        );
    }

    #[test]
    fn the_palette_switches_and_clears_the_project_scope() {
        // Scenario: Ámbito de proyecto conmutado desde la paleta
        let mut s = ShellState::new();
        press(&mut s, Key::Char(':'));
        for c in "projects beta".chars() {
            press(&mut s, Key::Char(c));
        }
        assert_eq!(press(&mut s, Key::Enter), Some(Effect::RefreshProjects));
        assert_eq!(s.project_scope(), Some("beta"));
        assert_eq!(s.view(), View::Sessions);

        // The bare verb widens back to every known project.
        press(&mut s, Key::Char(':'));
        for c in "projects".chars() {
            press(&mut s, Key::Char(c));
        }
        assert_eq!(press(&mut s, Key::Enter), Some(Effect::RefreshProjects));
        assert_eq!(s.project_scope(), None);
    }
}

/// The rules a project brings, in the terminal (reglas-de-un-repositorio-ajeno).
#[cfg(test)]
mod project_rules {
    use super::*;

    fn palette(state: &mut ShellState, line: &str) -> Option<Effect> {
        state.reduce(Action::OpenPalette);
        for c in line.chars() {
            state.reduce(Action::InsertChar(c));
        }
        state.reduce(Action::Submit)
    }

    #[test]
    fn the_palette_opens_the_rules_of_the_project() {
        // Scenario: La paleta lista las reglas con su estado
        for line in ["project rules", "reglas del proyecto"] {
            let mut state = ShellState::new();
            assert_eq!(
                palette(&mut state, line),
                Some(Effect::ProjectRules { from_tray: false })
            );
            assert_eq!(
                state.top_overlay(),
                Some(&Overlay::ProjectRules { selected: 0 })
            );
        }
    }

    #[test]
    fn accepting_from_the_terminal_is_confirmed() {
        // Scenario: Aceptar desde el terminal se confirma
        let mut state = ShellState::new();
        palette(&mut state, "project rules");
        // `a` asks, and nothing is sent until `y`.
        assert_eq!(state.reduce(Action::AttendPermissions), None);
        assert_eq!(
            state.top_overlay(),
            Some(&Overlay::Confirm {
                action: ConfirmAction::AcceptProjectRules
            })
        );
        assert_eq!(state.reduce(Action::Local('n')), None, "no is no");
        assert_eq!(
            state.top_overlay(),
            Some(&Overlay::ProjectRules { selected: 0 })
        );
        state.reduce(Action::Local('a'));
        assert_eq!(
            state.reduce(Action::Local('y')),
            Some(Effect::ChangeProjectRules {
                action: ProjectRulesAction::Accept,
                selected: None
            })
        );
        // One at a time: Enter accepts the one under the cursor, `d` leaves
        // it, `r` withdraws it.
        state.reduce(Action::Move(Direction::Down));
        state.reduce(Action::Move(Direction::Down));
        state.fit_project_rules(2);
        for (key, action) in [
            (Action::DrillIn, ProjectRulesAction::Accept),
            (Action::Local('d'), ProjectRulesAction::Leave),
            (Action::Local('r'), ProjectRulesAction::Withdraw),
        ] {
            assert_eq!(
                state.reduce(key),
                Some(Effect::ChangeProjectRules {
                    action,
                    selected: Some(1)
                })
            );
        }
        assert_eq!(state.reduce(Action::Back), None);
        assert_eq!(state.top_overlay(), None);
    }

    #[test]
    fn the_tray_leads_to_the_rules_of_the_request_s_project() {
        // Scenario: La bandeja dice que una regla espera
        let mut state = ShellState::new();
        state.reduce(Action::SwitchView(3));
        assert_eq!(
            state.reduce(Action::Local('g')),
            Some(Effect::ProjectRules { from_tray: true })
        );
        assert_eq!(
            state.top_overlay(),
            Some(&Overlay::ProjectRules { selected: 0 })
        );
    }
}
