// SPDX-License-Identifier: Apache-2.0

//! Rendering of the shell frame (design D1, D3, D4).
//!
//! The chrome (header + footer) frames the body; the connection status and the
//! permission counter are always drawn. Meaning is carried by glyph + word, and
//! color is applied only when the presentation policy allows it — so the frame
//! is legible under `NO_COLOR` and in ASCII.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Flex, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols::border;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};

use meltemi_proto::{AutonomyMode, AutonomyUntil, SessionState};

use crate::full;
use crate::shell::buckets;
use crate::shell::glyphs::{self, Glyph};
use crate::shell::live::{LiveData, ProjectRow, SessionRow};
use crate::shell::messages::{Lang, Msg, text};
use crate::shell::present::Presentation;
use crate::shell::pulse;
use crate::shell::state::{AutonomyChoice, ConfirmAction, InputPurpose, Overlay, ShellState, View};

mod changes;

/// ASCII twin of the box-drawing border set, used when Unicode is off.
const ASCII_BORDER: border::Set = border::Set {
    top_left: "+",
    top_right: "+",
    bottom_left: "+",
    bottom_right: "+",
    vertical_left: "|",
    vertical_right: "|",
    horizontal_top: "-",
    horizontal_bottom: "-",
};

/// The daemon connection status the chrome reflects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnState {
    Connecting,
    Connected {
        version: String,
        uptime_s: u64,
        sessions: usize,
    },
    Unreachable {
        detail: String,
    },
}

impl ConnState {
    /// Whether a view that needs the daemon can show its own content.
    fn is_up(&self) -> bool {
        !matches!(self, ConnState::Unreachable { .. })
    }
}

/// Static presentation context (the live snapshot is passed separately).
pub struct ShellCtx {
    pub present: Presentation,
    pub lang: Lang,
    pub project: bool,
    /// How this shell reaches the daemon, when it is not this machine's own
    /// socket: the abbreviated command, for example `ssh my-pc`.
    ///
    /// Shown in the header because a surface that stayed quiet about talking to
    /// another machine would make an action on the wrong one look like an action
    /// on your own (via-ssh-del-cliente design D8).
    pub via: Option<String>,
}

impl ShellCtx {
    fn msg(&self, m: Msg) -> &'static str {
        text(m, self.lang)
    }

    /// The brand's Aegean blue (`--mel-aegean`, #2563eb): exact on a terminal
    /// that announced 24-bit colour, the nearest of the 256-colour palette
    /// elsewhere (enfasis-con-color design D2).
    fn accent(&self) -> Color {
        if self.present.truecolor {
            Color::Rgb(37, 99, 235)
        } else {
            Color::Indexed(27)
        }
    }

    /// Emphasis style, for what must stand out as a block: the banner, the
    /// counters, the focused title and the selected row. With color, the
    /// brand's blue behind white bold text; without, reverse video, which
    /// works everywhere and paints no background. Never relies on color
    /// alone: the glyph and the label carry the meaning.
    fn emphasis(&self) -> Style {
        if self.present.color {
            Style::default()
                .bg(self.accent())
                .fg(Color::White)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().add_modifier(Modifier::REVERSED)
        }
    }

    /// Heading style, for the titles of views and the group headers inside
    /// them: with color, bold in the brand's blue on the terminal's own
    /// background; without, the same reverse video as the emphasis.
    fn heading(&self) -> Style {
        if self.present.color {
            Style::default()
                .fg(self.accent())
                .add_modifier(Modifier::BOLD)
        } else {
            self.emphasis()
        }
    }

    fn border_set(&self) -> border::Set {
        if self.present.unicode {
            border::PLAIN
        } else {
            ASCII_BORDER
        }
    }
}

/// Minimum usable terminal size; below it the shell shows a floor state.
const MIN_WIDTH: u16 = 80;
const MIN_HEIGHT: u16 = 24;

/// Draws the whole shell frame.
pub fn render(frame: &mut Frame, state: &ShellState, live: &LiveData, ctx: &ShellCtx) {
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        render_size_floor(frame, area, live, ctx);
        return;
    }

    // An alert banner surfaces the top-priority signal from any view (design D3):
    // daemon-down over pending-permission over a recent notice.
    let banner = alert_banner(live, ctx);
    let areas = if banner.is_some() {
        Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .split(area)
    } else {
        Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .split(area)
    };
    let (header, body, footer) = if banner.is_some() {
        (areas[0], areas[2], areas[3])
    } else {
        (areas[0], areas[1], areas[2])
    };

    render_header(frame, header, live, ctx);
    if let Some(text) = banner {
        frame.render_widget(Paragraph::new(Line::styled(text, ctx.emphasis())), areas[1]);
    }
    render_body(frame, body, state, live, ctx);
    render_footer(frame, footer, state, live, ctx);

    if let Some(overlay) = state.top_overlay() {
        render_overlay(frame, area, overlay, live, ctx);
    }
}

/// The highest-priority signal to show in the alert banner, if any.
fn alert_banner(live: &LiveData, ctx: &ShellCtx) -> Option<String> {
    match &live.conn {
        ConnState::Unreachable { .. } => Some(format!(
            "{} {}",
            glyphs::ERROR.text(&ctx.present),
            ctx.msg(Msg::DisconnectBanner)
        )),
        _ if live.pending_permissions > 0 => Some(format!(
            "{} {} {} - a",
            glyphs::PERMISSION.text(&ctx.present),
            live.pending_permissions,
            if ctx.lang == Lang::Es {
                "permisos esperando"
            } else {
                "permissions waiting"
            }
        )),
        // A notice has a life: the line shows it for that long, and what left
        // is in the list, counted in the footer (avisos-que-se-van D10).
        _ => live.alert_notice().map(str::to_string),
    }
}

/// The floor state when the terminal is below the minimum usable size: the
/// connection status and permission count are the last things sacrificed.
fn render_size_floor(frame: &mut Frame, area: Rect, live: &LiveData, ctx: &ShellCtx) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let conn_glyph = match &live.conn {
        ConnState::Connected { .. } => glyphs::OK,
        ConnState::Connecting => glyphs::PENDING,
        ConnState::Unreachable { .. } => glyphs::ERROR,
    };
    let critical = format!(
        "{} | {} {}",
        conn_glyph.text(&ctx.present),
        glyphs::PERMISSION.text(&ctx.present),
        live.pending_permissions
    );
    let body = if area.height >= 2 {
        format!(
            "{}\n{}x{}\n{critical}",
            ctx.msg(Msg::SizeFloor),
            area.width,
            area.height
        )
    } else {
        critical
    };
    frame.render_widget(Paragraph::new(body).wrap(Wrap { trim: true }), area);
}

fn render_header(frame: &mut Frame, area: Rect, live: &LiveData, ctx: &ShellCtx) {
    let (glyph, word) = match &live.conn {
        ConnState::Connecting => (glyphs::PENDING, ctx.msg(Msg::Connecting).to_string()),
        ConnState::Connected {
            version,
            uptime_s,
            sessions,
        } => (glyphs::OK, {
            let mut said = format!("daemon {version} | {uptime_s}s | {sessions} ses.");
            // Which machine, when the user named one: an action on the wrong
            // computer must not look like an action on your own.
            if let Some(machine) = live.machines.as_ref().and_then(|m| m.active.as_ref()) {
                said.push_str(&format!(" | {machine}"));
            }
            if let Some(via) = &ctx.via {
                said.push_str(&format!(" | vía {via}"));
            }
            said
        }),
        ConnState::Unreachable { .. } => (glyphs::ERROR, ctx.msg(Msg::Unreachable).to_string()),
    };
    // Permission indicator: glyph + count + word, always present (never a bare dot).
    let perms = format!(
        "{} {} {}",
        glyphs::PERMISSION.text(&ctx.present),
        live.pending_permissions,
        if ctx.lang == Lang::Es {
            "esperando"
        } else {
            "waiting"
        }
    );
    let left = format!("{} {}", glyph.text(&ctx.present), word);
    // The gate the method is waiting on. It yields before the connection and
    // before pending decisions, which is the priority the size floor already
    // applies (barra-de-estado-agentica design D6, D7).
    let gate = live.gate.as_ref().map(|gate| {
        let word = if ctx.lang == Lang::Es {
            "compuerta"
        } else {
            "gate"
        };
        format!("{} · {word}: {}", gate.change, gate.artifact)
    });
    // The pulse: a spinner, how many sessions work and a word, only while any
    // does (senales-de-vida D5).
    let busy = pulse::working(live);
    let beat = (busy > 0).then(|| {
        let word = if ctx.lang == Lang::Es {
            "trabajando"
        } else {
            "working"
        };
        format!(
            "{} {busy} {word}",
            pulse::spinner(live.pulse.frame, &ctx.present)
        )
    });
    // Measured, not a magic width: the gate is shown only when it fits beside
    // the two signals that never yield, and the pulse only when it fits beside
    // whatever of those is shown — it yields first. A threshold picked by hand
    // would be wrong for every terminal but one.
    let width = area.width as usize;
    let mut used = left.chars().count() + 3 + perms.chars().count();
    let gate = gate.filter(|gate| {
        let fits = used + 3 + gate.chars().count() <= width;
        if fits {
            used += 3 + gate.chars().count();
        }
        fits
    });
    let beat = beat.filter(|beat| used + 3 + beat.chars().count() <= width);
    let mut spans = vec![Span::raw(left.clone())];
    if let Some(beat) = beat {
        spans.push(Span::raw("   "));
        spans.push(Span::raw(beat));
    }
    if let Some(gate) = gate {
        spans.push(Span::raw("   "));
        spans.push(Span::styled(gate, ctx.emphasis()));
    }
    spans.push(Span::raw("   "));
    spans.push(Span::styled(perms, ctx.emphasis()));
    let line = Line::from(spans);
    frame.render_widget(Paragraph::new(line), area);
}

fn render_footer(
    frame: &mut Frame,
    area: Rect,
    state: &ShellState,
    live: &LiveData,
    ctx: &ShellCtx,
) {
    frame.render_widget(
        Paragraph::new(Line::from(footer_text(
            state,
            live,
            ctx,
            area.width as usize,
        ))),
        area,
    );
}

/// The footer: the keys, how many notices nobody has looked at, and in the
/// Fleet the key of its own. The count is what keeps a notice that left the
/// alert line from leaving in silence.
fn footer_text(state: &ShellState, live: &LiveData, ctx: &ShellCtx, width: usize) -> String {
    if state.input_mode() == crate::shell::keymap::InputMode::TextInput {
        return ctx.msg(Msg::HintExitField).to_string();
    }
    // Over a paused conversation, what Enter will do comes first
    // (conversacion-que-continua D10).
    let mut keys = paused_hint(state, live, ctx).map_or_else(
        || ctx.msg(Msg::HintKeys).to_string(),
        |hint| format!("{hint} | {}", ctx.msg(Msg::HintKeys)),
    );
    if live.notices_unseen > 0 {
        let unseen = ctx
            .msg(Msg::NoticesUnseen)
            .replace("{n}", &live.notices_unseen.to_string());
        // The count goes beside the key that opens the list it counts.
        let key = ctx.msg(Msg::HintNotices);
        keys = keys.replace(key, &format!("{key} ({unseen})"));
    }
    // The Fleet's own key is announced where every key is (flota-en-arbol
    // design D9), before the way out, with the word the line it acts on says.
    // Where the footer has no room for it, that line still names the key: a
    // footer that is cut would lose the way out instead.
    if let Some(own) = fleet_key_hint(state, live, ctx)
        && let Some((before, way_out)) = keys.rsplit_once(" | ")
    {
        let with_own = format!("{before} | {own} | {way_out}");
        if with_own.chars().count() <= width {
            keys = with_own;
        }
    }
    keys
}

/// The key that folds and unfolds what is not installed, with what it would do
/// now. `None` outside the Fleet and where the key has nothing to do: no
/// catalog yet, nothing absent, or nothing installed, which shows it all.
fn fleet_key_hint(state: &ShellState, live: &LiveData, ctx: &ShellCtx) -> Option<String> {
    if state.view() != View::Fleet || state.is_drilled() {
        return None;
    }
    let tree = crate::shell::fleet_tree::build(&live.fleet.as_ref()?.rows);
    if tree.absent.is_empty() || tree.installed() == 0 {
        return None;
    }
    let word = ctx.msg(if state.fleet_absent_open() {
        Msg::FleetFold
    } else {
        Msg::FleetUnfold
    });
    Some(format!("{} {word}", crate::shell::state::FLEET_UNFOLD_KEY))
}

/// What Enter will do to the paused conversation under the cursor, before
/// anything is pressed, with the keys that read its report or its failure and
/// send again what did not go out (conversacion-que-continua D10).
fn paused_hint(state: &ShellState, live: &LiveData, ctx: &ShellCtx) -> Option<String> {
    if state.view() != View::Sessions || state.top_overlay().is_some() {
        return None;
    }
    let row = live.selected_session()?;
    let pause = live.pause_of(row)?;
    let resend = state.is_drilled()
        && live
            .resendable
            .as_ref()
            .is_some_and(|(session, _)| session == &row.id);
    Some(crate::shell::thread::pause_hint(pause, resend, ctx.lang))
}

/// How a row stands: its stretch's state, or the pause of its conversation —
/// `‖` / `=` «en pausa», and a failed one `▲` / `!` «falló» (D3, P6).
fn row_state_label(live: &LiveData, row: &SessionRow, lang: Lang) -> (Glyph, &'static str) {
    match live.pause_of(row) {
        Some(pause) => {
            let (_, word) = crate::shell::thread::pause_mark(pause.failed, true, lang);
            (
                if pause.failed {
                    glyphs::FAILED
                } else {
                    glyphs::PAUSED
                },
                word,
            )
        }
        None => session_state_label(row.state, lang),
    }
}

/// The list of notices, the most recent first.
fn notices_list(live: &LiveData, ctx: &ShellCtx) -> String {
    if live.notices.is_empty() {
        return ctx.msg(Msg::NoticesEmpty).to_string();
    }
    let mut body = String::new();
    for notice in live.notices.iter().rev() {
        body.push_str(&format!("- {notice}\n"));
    }
    body.push_str(&format!("\n{}", ctx.msg(Msg::HintExitField)));
    body
}

fn render_body(frame: &mut Frame, area: Rect, state: &ShellState, live: &LiveData, ctx: &ShellCtx) {
    let title = view_title(state.view(), ctx.lang);
    let crumb = if state.is_drilled() {
        format!(
            "{title} > {}",
            if ctx.lang == Lang::Es {
                "sesión"
            } else {
                "session"
            }
        )
    } else {
        title.to_string()
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_set(ctx.border_set())
        .title(Span::styled(format!(" {crumb} "), ctx.emphasis()));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    // A view that needs the daemon shows the unreachable card when it is down;
    // Project is local and stays usable.
    if !live.conn.is_up() && state.view() != View::Project {
        render_unreachable(frame, inner, live, ctx);
        return;
    }

    // The board is a drill of its own, reachable from any view, so it is
    // matched before the view (tablero-de-carrera design D4).
    if matches!(state.drill(), Some(crate::shell::state::Drill::Race { .. })) {
        render_race_board(frame, inner, live, ctx);
        return;
    }
    // What the open session changed is read the way the board is.
    if matches!(state.drill(), Some(crate::shell::state::Drill::Changes)) {
        changes::render(frame, inner, live, ctx);
        return;
    }
    match state.view() {
        View::Sessions if state.is_drilled() => render_session_detail(frame, inner, live, ctx),
        View::Sessions => render_sessions(frame, inner, state, live, ctx),
        View::Project => render_project(frame, inner, live, ctx),
        View::Permissions => render_permissions(frame, inner, live, ctx),
        View::Fleet => render_fleet(frame, inner, state, live, ctx),
    }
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

/// The verified level in words (design D4): the version it was measured
/// against when the run recorded one (codex-al-dia design D11), and "sin
/// verificar" otherwise, so the distinction is visible, not hidden.
fn verified_label(row: &crate::shell::live::FleetRow, lang: Lang) -> String {
    match (row.verified_level, &row.verified_version) {
        (Some(level), Some(version)) => format!("verif L{level} {version}"),
        (Some(level), None) => format!("verif L{level}"),
        (None, _) if lang == Lang::Es => "sin verificar".to_string(),
        (None, _) => "unverified".to_string(),
    }
}

/// The state of an agent as a glyph and a word, never one without the other.
fn fleet_state(row: &crate::shell::live::FleetRow, lang: Lang) -> (Glyph, &'static str) {
    use meltemi_proto::FleetInstallState as State;
    let state = row.install_state.unwrap_or(if row.detected {
        State::Ready
    } else {
        State::NotDetected
    });
    let (glyph, msg) = match state {
        State::Ready => (glyphs::OK, Msg::FleetStateReady),
        State::AdapterMissing => (glyphs::ATTENTION, Msg::FleetStateAdapterMissing),
        State::NotLaunchable => (glyphs::ATTENTION, Msg::FleetStateNotLaunchable),
        State::CliMissing => (glyphs::ABSENT, Msg::FleetStateCliMissing),
        State::NotDetected => (glyphs::ABSENT, Msg::FleetStateNotInstalled),
    };
    (glyph, text(msg, lang))
}

/// The widths the agent lines share, so their columns stay in line.
struct FleetColumns {
    name: usize,
    id: usize,
    verified: usize,
}

/// One agent: its state as a glyph, its name and identifier, its level as a
/// textual label with what it was verified with, its state as a word and the
/// marker of the project's agent.
fn fleet_agent_line(
    row: &crate::shell::live::FleetRow,
    indent: &str,
    columns: &FleetColumns,
    ctx: &ShellCtx,
) -> Line<'static> {
    let (glyph, word) = fleet_state(row, ctx.lang);
    let mut label = format!(
        "{indent}{} {:<name$}  {:<id$}  L{} {:<10} {:<verified$}  {word}",
        glyph.text(&ctx.present),
        row.name,
        row.id,
        row.level,
        level_label(row.level, ctx.lang),
        verified_label(row, ctx.lang),
        name = columns.name,
        id = columns.id,
        verified = columns.verified,
    );
    if row.custom {
        label.push_str(" [custom]");
    }
    // A pilot binary the user never installed says where it came from: it
    // travelled in Meltemi's own installers (adaptadores-propios-acp D8).
    if pilot_is_bundled(&row.layers) {
        label.push_str(if ctx.lang == Lang::Es {
            " [empaquetado con Meltemi]"
        } else {
            " [bundled with Meltemi]"
        });
    }
    if row.configured {
        label.push_str(&format!(
            " {} {}",
            glyphs::SELECT.text(&ctx.present),
            ctx.msg(Msg::FleetProjectAgent)
        ));
        Line::styled(label, ctx.emphasis())
    } else {
        Line::from(label)
    }
}

/// What an entry that is not ready is missing, layer by layer, and how to get
/// it: glyph and word, never color alone (flota-deteccion-guia D8). A
/// single-layer entry needs it just as much: an evidence-only script shim is
/// `not_launchable`, and its remedy is the whole point.
fn fleet_remedy_lines(
    lines: &mut Vec<Line<'static>>,
    row: &crate::shell::live::FleetRow,
    indent: &str,
    ctx: &ShellCtx,
) {
    if !row
        .install_state
        .is_some_and(|state| state != meltemi_proto::FleetInstallState::Ready)
    {
        return;
    }
    for layer in &row.layers {
        let (layer_glyph, _) = detection_label(layer.detected, ctx.lang);
        let kind = match layer.kind {
            meltemi_proto::FleetLayerKind::Cli => "cli",
            meltemi_proto::FleetLayerKind::Adapter => "adapter",
        };
        let bundled_find = layer.source == Some(meltemi_proto::FleetLayerSource::Bundled);
        let mark = if layer.detected {
            if layer.evidence_only {
                if ctx.lang == Lang::Es {
                    "solo shim"
                } else {
                    "shim only"
                }
            } else if bundled_find {
                if ctx.lang == Lang::Es {
                    "presente (empaquetado)"
                } else {
                    "found (bundled)"
                }
            } else if ctx.lang == Lang::Es {
                "presente"
            } else {
                "found"
            }
        } else if layer.bundled {
            if ctx.lang == Lang::Es {
                "falta (viaja con Meltemi)"
            } else {
                "missing (ships with Meltemi)"
            }
        } else if ctx.lang == Lang::Es {
            "falta"
        } else {
            "missing"
        };
        lines.push(Line::from(format!(
            "{indent}      {} {kind:<8} {:<22} {mark}",
            layer_glyph.text(&ctx.present),
            layer.bin
        )));
    }
    if let Some(remedy) = &row.remedy {
        lines.push(Line::from(format!(
            "{indent}      {} {remedy}",
            glyphs::PENDING.text(&ctx.present)
        )));
    }
    if let Some(note) = &row.legal_note {
        lines.push(Line::from(format!("{indent}      · {note}")));
    }
}

/// One configuration under its agent: a branch, its name, its identifier when
/// it differs from the name, and what it is.
fn fleet_config_line(
    name: &str,
    id: Option<&str>,
    what: &str,
    last: bool,
    width: usize,
    ctx: &ShellCtx,
) -> Line<'static> {
    let branch = if last {
        glyphs::BRANCH_END
    } else {
        glyphs::BRANCH
    };
    let named = match id {
        Some(id) if id != name => format!("{name} ({id})"),
        _ => name.to_string(),
    };
    Line::from(format!(
        "  {} {named:<width$}  {what}",
        branch.text(&ctx.present)
    ))
}

/// The Fleet view: the catalog as a tree in text (flota-en-arbol design D9).
/// Each installed agent with its state (glyph + word), its level as a textual
/// label and the project's marker, and under it its configurations, the
/// default one first, each on a drawn branch. The agents that are not
/// installed are one line with their count and their names until the key the
/// footer announces unfolds them. With no agent installed that group is shown
/// unfolded, together with the BYO-agent hint: content, never a mute screen.
fn render_fleet(
    frame: &mut Frame,
    area: Rect,
    state: &ShellState,
    live: &LiveData,
    ctx: &ShellCtx,
) {
    let Some(fleet) = &live.fleet else {
        let mut lines = vec![Line::from(format!(
            "{} {}",
            glyphs::PENDING.text(&ctx.present),
            ctx.msg(Msg::FleetLoading)
        ))];
        // What needs no daemon still reads without one: the machines are this
        // user's configuration, and the diagnosis is most wanted exactly when
        // the daemon does not answer (meltemi-doctor).
        append_machines(&mut lines, live, ctx);
        append_doctor(&mut lines, live, ctx);
        render_lines(frame, area, lines);
        return;
    };

    let tree = crate::shell::fleet_tree::build(&fleet.rows);
    let installed = tree.installed();
    let header = ctx
        .msg(if installed == 1 {
            Msg::FleetHeaderOne
        } else {
            Msg::FleetHeaderMany
        })
        .replace("{version}", &fleet.registry_version)
        .replace("{installed}", &installed.to_string())
        .replace("{absent}", &tree.absent.len().to_string());
    let mut lines = vec![Line::styled(header, ctx.heading()), Line::from("")];

    // Wide enough for the longest of each column among the agents, so a long
    // name or a version does not push what follows out of line.
    let agents = fleet.rows.iter().filter(|row| !row.profile);
    let columns = FleetColumns {
        name: agents
            .clone()
            .map(|row| row.name.chars().count())
            .max()
            .unwrap_or(0),
        id: agents
            .clone()
            .map(|row| row.id.chars().count())
            .max()
            .unwrap_or(0),
        verified: agents
            .map(|row| verified_label(row, ctx.lang).chars().count())
            .max()
            .unwrap_or(0)
            .max(13),
    };
    // The configurations share one width too, whichever agent they hang from.
    let config_width = fleet
        .rows
        .iter()
        .filter(|row| row.profile)
        .map(|row| {
            if row.id == row.name {
                row.name.chars().count()
            } else {
                row.name.chars().count() + row.id.chars().count() + 3
            }
        })
        .chain([ctx.msg(Msg::FleetDefaultConfig).chars().count()])
        .max()
        .unwrap_or(0);

    for node in &tree.agents {
        lines.push(fleet_agent_line(node.agent, "", &columns, ctx));
        fleet_remedy_lines(&mut lines, node.agent, "", ctx);
        // The default first: the folder the CLI uses when it is told no other.
        // An agent that is not installed has none.
        if node.installed {
            lines.push(fleet_config_line(
                ctx.msg(Msg::FleetDefaultConfig),
                None,
                ctx.msg(Msg::FleetConfigAccount),
                node.configs.is_empty(),
                config_width,
                ctx,
            ));
        }
        for (index, config) in node.configs.iter().enumerate() {
            lines.push(fleet_config_line(
                &config.name,
                Some(&config.id),
                ctx.msg(if crate::shell::fleet_tree::is_hand_written(config) {
                    Msg::FleetConfigHandWritten
                } else {
                    Msg::FleetConfigAccount
                }),
                index + 1 == node.configs.len(),
                config_width,
                ctx,
            ));
        }
    }

    // What is not installed: one line with its count and its names, until the
    // key in the footer unfolds it. With nothing installed it is all there is
    // to show, so it is shown unfolded and the key has nothing to do.
    if !tree.absent.is_empty() {
        let open = installed == 0 || state.fleet_absent_open();
        let head = format!(
            "{} {} ({})",
            glyphs::ABSENT.text(&ctx.present),
            ctx.msg(Msg::FleetStateNotInstalled),
            tree.absent.len()
        );
        let key = crate::shell::state::FLEET_UNFOLD_KEY;
        if open {
            lines.push(Line::from(if installed == 0 {
                head
            } else {
                format!("{head}   [{key}] {}", ctx.msg(Msg::FleetFold))
            }));
            for row in &tree.absent {
                lines.push(fleet_agent_line(row, "  ", &columns, ctx));
                fleet_remedy_lines(&mut lines, row, "  ", ctx);
            }
        } else {
            // As many names as the line holds, and a mark that there are more.
            let hint = format!("   [{key}] {}", ctx.msg(Msg::FleetUnfold));
            let more = glyphs::PENDING.text(&ctx.present);
            let room = (area.width as usize)
                .saturating_sub(head.chars().count() + 2 + hint.chars().count());
            let mut names = String::new();
            for (index, row) in tree.absent.iter().enumerate() {
                let piece = if index == 0 {
                    row.name.clone()
                } else {
                    format!(", {}", row.name)
                };
                let left = tree.absent.len() - index - 1;
                let reserve = if left > 0 { more.chars().count() } else { 0 };
                if names.chars().count() + piece.chars().count() + reserve > room {
                    names.push_str(more);
                    break;
                }
                names.push_str(&piece);
            }
            lines.push(Line::from(format!("{head}: {names}{hint}")));
        }
    }

    // A configuration whose agent the catalog does not know is not dropped: it
    // says what it points to, so the line is a diagnosis and not a mystery.
    if !tree.orphans.is_empty() {
        lines.push(Line::from(format!(
            "{} {} ({})",
            glyphs::ABSENT.text(&ctx.present),
            ctx.msg(Msg::FleetOrphans),
            tree.orphans.len()
        )));
        for (index, config) in tree.orphans.iter().enumerate() {
            let points = ctx
                .msg(Msg::FleetOrphanPoints)
                .replace("{agent}", config.underlying_agent.as_deref().unwrap_or("?"));
            lines.push(fleet_config_line(
                &config.name,
                Some(&config.id),
                &points,
                index + 1 == tree.orphans.len(),
                config_width,
                ctx,
            ));
        }
    }

    if installed == 0 {
        lines.push(Line::from(""));
        lines.push(Line::from(ctx.msg(Msg::NoAgents)));
        lines.push(Line::from(ctx.msg(Msg::FleetByoHint)));
    }
    // The harness reads under the catalog, on demand (`:harness [agente]`),
    // because it is a fact ABOUT these agents and not a fifth place to
    // navigate to (design D8). Absent until asked for: reading four scopes off
    // disk on every refresh would be chrome nobody requested.
    append_harness(&mut lines, live, ctx);
    // And the user's own mesh identity, on the same terms and for the same
    // reason: asked for, not polled.
    append_identity(&mut lines, live, ctx);
    // And the machines of this user, on the same terms: asked for, not polled.
    append_machines(&mut lines, live, ctx);
    // And the diagnosis, on the same terms: asked for, never polled.
    append_doctor(&mut lines, live, ctx);
    render_lines(frame, area, lines);
}

/// Appends the diagnosis: each row with its symbol AND its word, what it found
/// and, under it, what to do (meltemi-doctor).
fn append_doctor(lines: &mut Vec<Line<'static>>, live: &LiveData, ctx: &ShellCtx) {
    let Some(report) = &live.doctor else {
        return;
    };
    let lang = match ctx.lang {
        Lang::Es => meltemi_client::doctor::Lang::Es,
        Lang::En => meltemi_client::doctor::Lang::En,
    };
    lines.push(Line::from(""));
    lines.push(Line::from(ctx.msg(Msg::DoctorTitle)));
    for line in report.text(lang, ctx.present.unicode).lines() {
        lines.push(Line::from(format!("  {line}")));
    }
}

/// Appends the machines this user configured, marking the one in use.
///
/// Configuration, not an answer from a daemon, which is why it renders the same
/// whether or not there is a connection — and why it is the one block worth
/// reading when there is not.
fn append_machines(lines: &mut Vec<Line<'static>>, live: &LiveData, ctx: &ShellCtx) {
    let Some(snapshot) = &live.machines else {
        return;
    };
    lines.push(Line::from(""));
    lines.push(Line::from(ctx.msg(Msg::MachinesTitle)));
    if snapshot.rows.is_empty() {
        lines.push(Line::from(format!("  {}", ctx.msg(Msg::MachinesNone))));
    }
    let width = snapshot
        .rows
        .iter()
        .map(|row| row.name.chars().count())
        .max()
        .unwrap_or(0);
    for row in &snapshot.rows {
        // The marker is a glyph with its ASCII twin and a word beside it, like
        // every other state in this surface.
        let glyph = if row.active {
            glyphs::OK
        } else {
            glyphs::ABSENT
        };
        let pad = width.saturating_sub(row.name.chars().count());
        let mut text = format!(
            "    {} {}{}",
            glyph.text(&ctx.present),
            row.name,
            " ".repeat(pad)
        );
        if row.active {
            text.push_str(&format!("  ({})", ctx.msg(Msg::MachinesHere)));
        }
        // The way in, not the whole command: it is what a person recognises.
        match &row.via {
            Some(via) => text.push_str(&format!("  · {via}")),
            None => text.push_str(&format!("  · {}", row.configured)),
        }
        lines.push(Line::from(text));
    }
    if !snapshot.rows.is_empty() && snapshot.active.is_none() {
        lines.push(Line::from(format!("  {}", ctx.msg(Msg::MachinesElsewhere))));
    }
    for said in &snapshot.diagnostics {
        lines.push(Line::from(format!("  · {said}")));
    }
}

/// Appends the user's mesh identity: who they are, whose mesh it is, and their
/// machines with presence as a symbol AND a word.
///
/// Never color alone and never a symbol alone: the glyph has an ASCII twin and
/// the word is always beside it, so the meaning survives a terminal without
/// Unicode as well as a reader who cannot tell the two shapes apart.
fn append_identity(lines: &mut Vec<Line<'static>>, live: &LiveData, ctx: &ShellCtx) {
    let Some(answer) = &live.identity else {
        return;
    };
    lines.push(Line::from(""));
    lines.push(Line::from(ctx.msg(Msg::IdentityTitle)));
    if !answer.available {
        // The three refusals ask for three different remedies, so each says its
        // own thing in the surface's language, and the daemon's remedy — which is
        // English, by §11 — follows as the detail it is.
        let said = match answer.reason {
            Some(meltemi_proto::IdentityUnavailable::ClientMissing) => {
                ctx.msg(Msg::IdentityClientMissing)
            }
            Some(meltemi_proto::IdentityUnavailable::NotLinked) => ctx.msg(Msg::IdentityNotLinked),
            _ => ctx.msg(Msg::IdentityNotConfigured),
        };
        lines.push(Line::from(format!("  {said}")));
        if let Some(remedy) = &answer.remedy {
            lines.push(Line::from(format!("  · {remedy}")));
        }
        return;
    }
    // Whose identity this is, said where it is shown: nobody should read this
    // block as a Meltemi account, because there are none (design D7).
    lines.push(Line::from(format!("  {}", ctx.msg(Msg::IdentityWhose))));
    let who = match (&answer.user, &answer.provider) {
        (Some(user), Some(provider)) => format!("  {user} · {provider}"),
        (Some(user), None) => format!("  {user}"),
        (None, Some(provider)) => format!("  {provider}"),
        (None, None) => String::new(),
    };
    if !who.is_empty() {
        lines.push(Line::from(who));
    }
    let width = answer
        .machines
        .iter()
        .map(|machine| machine.name.chars().count())
        .max()
        .unwrap_or(0);
    for machine in &answer.machines {
        let (glyph, word) = match machine.presence {
            meltemi_proto::MeshPresence::Online => (glyphs::ONLINE, ctx.msg(Msg::IdentityOnline)),
            meltemi_proto::MeshPresence::Offline => {
                (glyphs::OFFLINE, ctx.msg(Msg::IdentityOffline))
            }
        };
        let pad = width.saturating_sub(machine.name.chars().count());
        let mut row = format!(
            "    {} {}{}  {word}",
            glyph.text(&ctx.present),
            machine.name,
            " ".repeat(pad)
        );
        if let Some(system) = &machine.system {
            row.push_str(&format!(" · {system}"));
        }
        if let Some(seen) = &machine.last_seen {
            row.push_str(&format!(" · {} {seen}", ctx.msg(Msg::IdentityLastSeen)));
        }
        if machine.this_machine {
            row.push_str(&format!(" ({})", ctx.msg(Msg::IdentityThisMachine)));
        }
        lines.push(Line::from(row));
    }
}

/// The name of a harness layer, in the surface's language.
fn harness_layer_label(layer: meltemi_proto::HarnessLayer, ctx: &ShellCtx) -> &'static str {
    ctx.msg(match layer {
        meltemi_proto::HarnessLayer::User => Msg::HarnessLayerUser,
        meltemi_proto::HarnessLayer::UserAgent => Msg::HarnessLayerUserAgent,
        meltemi_proto::HarnessLayer::Project => Msg::HarnessLayerProject,
        meltemi_proto::HarnessLayer::ProjectAgent => Msg::HarnessLayerProjectAgent,
    })
}

/// One origin rendered as `capa · agente`, the agent only when the layer has
/// one — a per-agent layer without its agent would be the same word twice.
fn harness_origin_label(origin: &meltemi_proto::HarnessOrigin, ctx: &ShellCtx) -> String {
    match &origin.agent {
        Some(agent) => format!("{} · {agent}", harness_layer_label(origin.layer, ctx)),
        None => harness_layer_label(origin.layer, ctx).to_string(),
    }
}

/// Appends the effective harness: every piece with the layer it came from, and
/// —equally— what does NOT govern and why. Covered and unreadable pieces are
/// the answer to "why is mine not the one applying"; a listing of only what
/// governs would leave that unanswered (design D5/D8).
fn append_harness(lines: &mut Vec<Line<'static>>, live: &LiveData, ctx: &ShellCtx) {
    let Some(snapshot) = &live.harness else {
        return;
    };
    lines.push(Line::from(""));
    let title = match &snapshot.agent {
        Some(agent) => format!("{} — {agent}", ctx.msg(Msg::HarnessTitle)),
        None => ctx.msg(Msg::HarnessTitle).to_string(),
    };
    lines.push(Line::styled(title, ctx.heading()));
    if !snapshot.scoped_to_project {
        lines.push(Line::from(format!(
            "  {} {}",
            glyphs::PENDING.text(&ctx.present),
            ctx.msg(Msg::HarnessGlobalOnly)
        )));
    }
    let answer = &snapshot.answer;
    if answer.rules.is_empty() && answer.unknown_agents.is_empty() {
        lines.push(Line::from(format!("  {}", ctx.msg(Msg::HarnessNone))));
        return;
    }
    for rule in &answer.rules {
        // Glyph AND word, never colour alone: a piece that governs and one
        // that cannot must be told apart on a monochrome terminal.
        let governs = rule.problems.is_empty();
        let glyph = if governs { glyphs::OK } else { glyphs::ABSENT };
        let mut label = format!(
            "  {} {:<24} [{}]",
            glyph.text(&ctx.present),
            rule.name,
            harness_origin_label(&rule.origin, ctx)
        );
        if !governs {
            label.push_str(&format!(" — {}", ctx.msg(Msg::HarnessNotApplied)));
        }
        lines.push(Line::from(label));
        lines.push(Line::from(format!("        {}", rule.origin.path)));
        for problem in &rule.problems {
            lines.push(Line::from(format!("        · {problem}")));
        }
        for covered in &rule.shadowed {
            lines.push(Line::from(format!(
                "        {} {} [{}]",
                glyphs::SELECT.text(&ctx.present),
                ctx.msg(Msg::HarnessCovered),
                harness_origin_label(covered, ctx)
            )));
        }
    }
    for unknown in &answer.unknown_agents {
        lines.push(Line::from(format!(
            "  {} {:<24} — {}",
            glyphs::ABSENT.text(&ctx.present),
            unknown.id,
            ctx.msg(Msg::HarnessUnknownAgent)
        )));
        lines.push(Line::from(format!("        {}", unknown.path)));
    }
    lines.push(Line::from(format!("  {}", ctx.msg(Msg::HarnessReadOnly))));
}

/// The race board (tablero-de-carrera design D4): the lanes of one task, each
/// with the provenance of the turn that ran it, its commit state, and its diff
/// against its own base.
///
/// Every state is a glyph AND a word, with an ASCII twin, so nothing here
/// depends on colour or on Unicode. Absence is a word too: a lane the daemon
/// said nothing about reads `sin registro`, never a blank that could pass for
/// a value.
fn render_race_board(frame: &mut Frame, area: Rect, live: &LiveData, ctx: &ShellCtx) {
    let Some(board) = &live.race else {
        let text = format!(
            "{} {}",
            glyphs::PENDING.text(&ctx.present),
            ctx.msg(Msg::RaceLoading)
        );
        frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: true }), area);
        return;
    };

    let header = format!(
        "{}/{} — {} {} — {}",
        board.change,
        board.task,
        board.lanes.len(),
        if ctx.lang == Lang::Es {
            "calle(s)"
        } else {
            "lane(s)"
        },
        short_rev(&board.base_rev)
    );
    let mut lines = vec![Line::styled(header, ctx.heading()), Line::from("")];

    if board.lanes.is_empty() {
        lines.push(Line::from(ctx.msg(Msg::RaceEmpty)));
        render_lines(frame, area, lines);
        return;
    }

    let unknown = ctx.msg(Msg::RaceUnknown);
    for (i, lane) in board.lanes.iter().enumerate() {
        let focused = i == board.selected;
        let marker = if focused {
            glyphs::FOCUS.text(&ctx.present)
        } else {
            " "
        };
        // Who ran it: the resolution source, the subscription, the level. Each
        // one absent says so on its own, because a lane can know one and not
        // the others.
        let source = lane.source.as_deref().unwrap_or(unknown);
        // A lane names its configuration by identifier; the catalog, when it
        // has been read, knows what it is called today.
        let profile = lane
            .profile
            .as_deref()
            .map_or(unknown, |id| config_name(live, id));
        let level = lane
            .level
            .map(|l| format!("L{l}"))
            .unwrap_or_else(|| unknown.to_string());
        // How it ended: glyph plus word, never the glyph alone.
        let (state_glyph, state_word) = match lane.committed {
            Some(true) => (glyphs::OK.text(&ctx.present), ctx.msg(Msg::RaceCommitted)),
            Some(false) => (
                glyphs::ABSENT.text(&ctx.present),
                ctx.msg(Msg::RaceUncommitted),
            ),
            None => (glyphs::ABSENT.text(&ctx.present), unknown),
        };
        let sha = lane
            .sha
            .as_deref()
            .map(short_rev)
            .unwrap_or_else(|| unknown.to_string());
        let head = format!(
            "{marker} {agent}  {state_glyph} {state_word} {sha}  {source} / {profile} / {level}  {files} arch.",
            agent = lane.agent,
            files = lane.changed_files,
        );
        let head = pan(&head, live.h_scroll);
        lines.push(if focused {
            Line::styled(head, ctx.emphasis())
        } else {
            Line::from(head)
        });
        // Its own base, because two lanes of one task need not share one.
        lines.push(Line::from(pan(
            &format!(
                "    base {}",
                lane.base_rev
                    .as_deref()
                    .map(short_rev)
                    .unwrap_or_else(|| unknown.to_string())
            ),
            live.h_scroll,
        )));

        // The focused lane opens its diff, capped so a large race cannot make
        // the frame cost grow without bound (design D4).
        if focused {
            for row in lane.diff.lines().take(RACE_DIFF_CAP) {
                lines.push(Line::from(pan(&format!("    {row}"), live.h_scroll)));
            }
            let withheld = lane.diff.lines().count().saturating_sub(RACE_DIFF_CAP);
            if withheld > 0 {
                lines.push(Line::from(format!("    ... +{withheld} ")));
            }
            if lane.diff.trim().is_empty() {
                lines.push(Line::from("    (sin cambios / no changes)"));
            }
        }
        lines.push(Line::from(""));
    }
    lines.push(Line::from(ctx.msg(Msg::RaceLaneHint)));
    render_lines(frame, area, lines);
}

/// The first twelve characters of a revision, the shell's short form.
fn short_rev(rev: &str) -> String {
    rev.chars().take(12).collect()
}

/// How many diff lines the focused lane shows before it says how many are left.
const RACE_DIFF_CAP: usize = 80;

/// How one scenario differs between the living and the modified requirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffMark {
    /// Present in both (unchanged position by name).
    Kept,
    /// Only in the modified version (added by the delta).
    Added,
    /// Only in the living version (removed by the delta).
    Removed,
}

/// Aligns two scenario-name lists (before/after) by name, classifying each as
/// kept, added, or removed — the core of a MODIFIED delta's semantic diff
/// (revision-specs-ux). Deterministic: befores first (kept/removed in their
/// order), then adds in the after order.
#[must_use]
pub fn align_scenarios(before: &[String], after: &[String]) -> Vec<(DiffMark, String)> {
    let after_set: std::collections::HashSet<&str> = after.iter().map(String::as_str).collect();
    let before_set: std::collections::HashSet<&str> = before.iter().map(String::as_str).collect();
    let mut out = Vec::new();
    for name in before {
        let mark = if after_set.contains(name.as_str()) {
            DiffMark::Kept
        } else {
            DiffMark::Removed
        };
        out.push((mark, name.clone()));
    }
    for name in after {
        if !before_set.contains(name.as_str()) {
            out.push((DiffMark::Added, name.clone()));
        }
    }
    out
}

/// Renders an aligned MODIFIED diff into lines: each scenario carries a glyph
/// and a word (never color alone), legible in ASCII / NO_COLOR. A review view
/// mounts these lines in the Project surface (revision-specs-ux).
pub fn render_diff_lines(diff: &[(DiffMark, String)], ctx: &ShellCtx) -> Vec<Line<'static>> {
    diff.iter()
        .map(|(mark, name)| {
            let (glyph, word) = match mark {
                DiffMark::Kept => (
                    glyphs::OK,
                    if ctx.lang == Lang::Es {
                        "igual"
                    } else {
                        "kept"
                    },
                ),
                DiffMark::Added => (
                    glyphs::SELECT,
                    if ctx.lang == Lang::Es {
                        "añadido"
                    } else {
                        "added"
                    },
                ),
                DiffMark::Removed => (
                    glyphs::ABSENT,
                    if ctx.lang == Lang::Es {
                        "retirado"
                    } else {
                        "removed"
                    },
                ),
            };
            Line::from(format!("{} {word:<9} {name}", glyph.text(&ctx.present)))
        })
        .collect()
}

/// (glyph, word) for a fleet detection state — never color alone.
fn detection_label(detected: bool, lang: Lang) -> (Glyph, &'static str) {
    if detected {
        (
            glyphs::OK,
            if lang == Lang::Es {
                "detectado"
            } else {
                "detected"
            },
        )
    } else {
        (
            glyphs::ABSENT,
            if lang == Lang::Es {
                "no-detectado"
            } else {
                "not-detected"
            },
        )
    }
}

/// The word of a declared integration level: the label is `L<n>` plus this.
fn level_label(level: u8, lang: Lang) -> &'static str {
    match (level, lang) {
        (1, Lang::Es) => "nativo",
        (1, Lang::En) => "native",
        (2, Lang::Es) => "adaptador",
        (2, Lang::En) => "adapter",
        (3, _) => "headless",
        (4, Lang::Es) => "artefactos",
        (4, Lang::En) => "artifacts",
        _ => "?",
    }
}

fn render_unreachable(frame: &mut Frame, area: Rect, live: &LiveData, ctx: &ShellCtx) {
    let detail = match &live.conn {
        ConnState::Unreachable { detail } => detail.as_str(),
        _ => "",
    };
    let body = format!(
        "{}\n\n{detail}\n\n{}",
        ctx.msg(Msg::Unreachable),
        if ctx.lang == Lang::Es {
            "reconectando... (el daemon nunca abre un puerto de red)"
        } else {
            "reconnecting... (the daemon never opens a network port)"
        }
    );
    frame.render_widget(Paragraph::new(body).wrap(Wrap { trim: true }), area);
}

/// The project a session belongs to: the longest known root that contains it,
/// so a session started in a worktree lands under its repository instead of
/// inventing a project. `None` when no known project matches.
fn project_of<'a>(session: &SessionRow, projects: &'a [ProjectRow]) -> Option<&'a str> {
    let own = normalize_root(&session.project_root);
    projects
        .iter()
        .map(|project| (normalize_root(&project.root), project))
        .filter(|(root, _)| own == *root || own.starts_with(&format!("{root}/")))
        .max_by_key(|(root, _)| root.len())
        .map(|(_, project)| project.root.as_str())
}

/// Separator- and case-normalized root, for comparison only.
fn normalize_root(root: &str) -> String {
    root.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// The last path segment of a root (the group name).
fn root_leaf(root: &str) -> &str {
    let trimmed = root.trim_end_matches(['/', '\\']);
    match trimmed.rfind(['/', '\\']) {
        Some(at) => &trimmed[at + 1..],
        None => trimmed,
    }
}

/// The name a configuration is shown by, from its identifier: what the catalog
/// calls it today, and the identifier itself when the catalog has not been
/// read or no longer has it (flota-en-arbol design D2).
fn config_name<'a>(live: &'a LiveData, id: &'a str) -> &'a str {
    live.fleet
        .as_ref()
        .and_then(|fleet| fleet.rows.iter().find(|row| row.profile && row.id == id))
        .map_or(id, |row| row.name.as_str())
}

/// Whether a row matches the typed filter: id, agent, configuration or root.
fn row_matches(session: &SessionRow, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let needle = needle.to_lowercase();
    session.id.to_lowercase().contains(&needle)
        || session.agent_label().to_lowercase().contains(&needle)
        // A configuration is found by its name and by its identifier alike.
        || [&session.profile, &session.profile_label]
            .into_iter()
            .flatten()
            .any(|p| p.to_lowercase().contains(&needle))
        || session.project_root.to_lowercase().contains(&needle)
}

/// Applies the horizontal scroll offset to one row (panning, not truncation).
fn pan(label: &str, h_scroll: usize) -> String {
    label.chars().skip(h_scroll).collect()
}

/// The Sessions view: sessions grouped by project (multiproyecto-suscripciones
/// D7), each row carrying agent identity and the subscription that ran it. The
/// grouping is client-side over one global `session/list` joined with
/// `project/list`; meaning is glyph + word, so it survives ASCII and NO_COLOR.
fn render_sessions(
    frame: &mut Frame,
    area: Rect,
    state: &ShellState,
    live: &LiveData,
    ctx: &ShellCtx,
) {
    if live.sessions.is_empty() {
        // Launchpad, not a mute table.
        let text = format!(
            "{}\n\n{}",
            ctx.msg(Msg::NoSessions),
            if ctx.lang == Lang::Es {
                "4 Flota para elegir agente | : paleta"
            } else {
                "4 Fleet to pick an agent | : palette"
            }
        );
        frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: true }), area);
        return;
    }

    let needle = state.effective_filter();
    let scope = state.project_scope().unwrap_or("").to_lowercase();
    // Group order: the project registry (recency) first, then any root the
    // registry does not know — a session is never hidden because its project
    // is not registered.
    let mut order: Vec<String> = live
        .projects
        .iter()
        .map(|project| project.root.clone())
        .collect();
    let mut grouped: Vec<(String, Vec<&SessionRow>)> = Vec::new();
    for session in &live.sessions {
        let root = project_of(session, &live.projects)
            .map(str::to_string)
            .unwrap_or_else(|| session.project_root.clone());
        if !order.contains(&root) {
            order.push(root.clone());
        }
        match grouped.iter_mut().find(|(existing, _)| *existing == root) {
            Some((_, rows)) => rows.push(session),
            None => grouped.push((root, vec![session])),
        }
    }
    grouped.sort_by_key(|(root, _)| order.iter().position(|r| r == root).unwrap_or(usize::MAX));

    let mut lines: Vec<Line> = Vec::new();
    let mut shown = 0usize;
    for (root, rows) in &grouped {
        if !scope.is_empty() && !normalize_root(root).contains(&scope) {
            continue;
        }
        let visible: Vec<&&SessionRow> = rows
            .iter()
            .filter(|session| row_matches(session, needle))
            .collect();
        if visible.is_empty() {
            continue;
        }
        let absent = live
            .projects
            .iter()
            .find(|project| project.root == *root)
            .is_some_and(|project| !project.exists);
        let mark = match (absent, ctx.lang) {
            (false, _) => "",
            (true, Lang::Es) => " (raiz ausente)",
            (true, Lang::En) => " (root missing)",
        };
        let header = format!(
            "{} {} ({}){}",
            glyphs::GROUP.text(&ctx.present),
            root_leaf(root),
            visible.len(),
            mark
        );
        lines.push(Line::styled(pan(&header, live.h_scroll), ctx.heading()));
        // Inside the project, by what each session asks of you. The cursor is a
        // flat index over `live.sessions` and never learns about this: rows are
        // reordered for reading, not renumbered (design D6).
        for &bucket in buckets::BUCKET_ORDER {
            let held: Vec<&SessionRow> = visible
                .iter()
                .filter(|session| buckets::bucket_of(session.state) == bucket)
                .map(|session| **session)
                .collect();
            if held.is_empty() {
                // A header reading "working (0)" is noise; an empty bucket is
                // not drawn at all.
                continue;
            }
            // Glyph, word and count, like every other header in this terminal,
            // and with the ASCII twin the presentation policy may ask for.
            let bucket_header = format!(
                "  {} {} ({})",
                bucket.glyph().text(&ctx.present),
                bucket.word(ctx.lang),
                held.len()
            );
            lines.push(Line::from(pan(&bucket_header, live.h_scroll)));
            for session in held {
                // The selection index is the flat one, so the cursor keeps
                // working across groups exactly as it did in the flat list.
                let index = live
                    .sessions
                    .iter()
                    .position(|candidate| candidate.id == session.id)
                    .unwrap_or(usize::MAX);
                let (glyph, word) = row_state_label(live, session, ctx.lang);
                let marker = if index == live.selected {
                    glyphs::FOCUS.text(&ctx.present)
                } else {
                    " "
                };
                // The configuration the session runs with, by its name.
                let subscription = match session.configuration() {
                    Some(name) => format!("  [{name}]"),
                    None => String::new(),
                };
                // What the session is about, after the id and the agent it
                // already showed: the row keeps its columns and gains a tail,
                // so nothing moves for a session the daemon could not name
                // (titulo-de-sesion D6). The shell's own panning trims it.
                let named = match &session.title {
                    Some(title) => format!("  {title}"),
                    None => String::new(),
                };
                // A session that runs with no questions says so in its row,
                // with its symbol and its word: it is the one a person looks
                // for in a list (modo-sin-preguntas D7). Before the id, so a
                // narrow terminal clips something else first.
                let unasked = if runs_unasked(session) {
                    let (mark, name) = mode_label(session.mode, ctx.lang);
                    format!("{} {name} ", mark.text(&ctx.present))
                } else {
                    String::new()
                };
                let label = format!(
                    "{marker}  {} {} {unasked}{}  {}{}{}",
                    glyph.text(&ctx.present),
                    word,
                    session.id,
                    session.agent_label(),
                    subscription,
                    named
                );
                let panned = pan(&label, live.h_scroll);
                if index == live.selected {
                    lines.push(Line::styled(panned, ctx.emphasis()));
                } else {
                    lines.push(Line::from(panned));
                }
                shown += 1;
            }
        }
    }

    if shown == 0 {
        lines.push(Line::from(if ctx.lang == Lang::Es {
            "ninguna sesion coincide con el filtro"
        } else {
            "no session matches the filter"
        }));
    }

    // No wrap: long rows clip at the edge and are panned with h_scroll.
    frame.render_widget(Paragraph::new(lines), area);
}

/// Whether a session runs in the mode that stops asking right now. A session
/// that is over grants nothing, whatever its record says.
fn runs_unasked(session: &SessionRow) -> bool {
    session.mode == Some(AutonomyMode::Full) && !session.is_historical()
}

/// What directing this session would do, in the surface's words — said before
/// the instruction is written rather than after it is sent. A session that
/// ended and cannot be resumed has no send to offer, and says that instead.
pub(crate) fn direction_prospect(row: Option<&SessionRow>, relay: bool) -> Msg {
    match row {
        None => Msg::DirectNoSession,
        // Interrupting is only on offer while a turn is running: an ended
        // session has no turn to relay, and arming it there would promise
        // something the daemon would have to refuse.
        // Interrupting needs a turn to interrupt. A session waiting for its
        // next instruction is alive but idle, and offering to stop it would
        // promise something the daemon truthfully answers `queued` to
        // (sesion-que-espera).
        Some(row) if row.is_working() && relay => Msg::DirectWillRelay,
        Some(row) if !row.is_historical() => Msg::DirectWillQueue,
        Some(row) if row.resumable => Msg::DirectWillResume,
        Some(_) => Msg::DirectNotResumable,
    }
}

fn render_session_detail(frame: &mut Frame, area: Rect, live: &LiveData, ctx: &ShellCtx) {
    let header = match live.selected_session() {
        Some(row) => {
            let (glyph, word) = row_state_label(live, row, ctx.lang);
            // The mode rides with the state, because what a session is allowed
            // to decide is as much its condition as whether it is running.
            let mut line = format!("{} {} {}", glyph.text(&ctx.present), word, row.id);
            // The model that actually governed, when one did. A session that
            // declared none shows none: inventing a name here would be the
            // shell answering a question the daemon did not
            // (modelo-y-esfuerzo-por-sesion).
            if let Some(model) = &row.model {
                line.push_str(&format!(" · {model}"));
            }
            // The session's time: counting while it works, final once it
            // ended, absent while it lives without working — a clock no tick
            // keeps current would lie (senales-de-vida D5).
            if let Some(time) = pulse::session_time(row, live.pulse) {
                line.push_str(&format!(" · {time}"));
            }
            // Said also when no mode was declared, and only where it still
            // governs: a session that is over decides nothing — least of all
            // without questions, a mode that ends with its session whatever
            // its record says.
            let spent = row.is_historical() && row.mode == Some(AutonomyMode::Full);
            if (row.mode.is_some() || !row.is_historical()) && !spent {
                let (mark, name) = mode_label(row.mode, ctx.lang);
                line.push_str(&format!(" · {} {name}", mark.text(&ctx.present)));
                // The mode that stops asking says until when, once the daemon
                // has said it: "this turn" and "the whole session" are not the
                // same thing to have left running (modo-sin-preguntas D7).
                if let Some(until) = live.full_reach(row) {
                    line.push_str(&format!(" · {}", full::reach(until, ctx.lang)));
                }
            }
            line
        }
        None => "-".to_string(),
    };
    let follow = if live.follow_tail {
        if ctx.lang == Lang::Es {
            "siguiendo"
        } else {
            "following"
        }
    } else if ctx.lang == Lang::Es {
        "desplazado"
    } else {
        "scrolled"
    };
    // A historical session shows its transcript read by `session/log`; a live
    // one shows the streamed transcript with its follow indicator.
    let historical = live
        .selected_session()
        .is_some_and(|row| row.is_historical());
    // The key that opens what the session changed in its folder: said in the
    // foot of a live session and of one that ended, because the changes of
    // both can be read (paneles-a-un-gesto D3).
    let changes_key = crate::shell::changes::word(crate::shell::changes::Word::Key, ctx.lang);
    let paused = live
        .selected_session()
        .and_then(|row| live.pause_of(row).map(|pause| (row, pause)));
    let subtitle = if let Some((row, pause)) = paused {
        // A paused conversation, not a finished one: what Enter does, the keys
        // that read and resend, and since when (conversacion-que-continua D10).
        let resend = live
            .resendable
            .as_ref()
            .is_some_and(|(session, _)| session == &row.id);
        let since = crate::shell::thread::day_time(
            &pause.since,
            live.pulse.now.unwrap_or_else(pulse::now_secs),
            ctx.lang,
        )
        .unwrap_or_else(|| pause.since.clone());
        let (_, word) = crate::shell::thread::pause_mark(pause.failed, true, ctx.lang);
        format!(
            "{word} · {since} · {} | {changes_key} | Esc {}",
            crate::shell::thread::pause_hint(pause, resend, ctx.lang),
            if ctx.lang == Lang::Es {
                "atrás"
            } else {
                "back"
            }
        )
    } else if historical {
        let resumable = live.selected_session().is_some_and(|r| r.resumable);
        if ctx.lang == Lang::Es {
            if resumable {
                format!("histórica — reanudable | {changes_key} | Esc atrás")
            } else {
                format!("histórica — inspeccionable, no reanudable | {changes_key} | Esc atrás")
            }
        } else if resumable {
            format!("historical — resumable | {changes_key} | Esc back")
        } else {
            format!("historical — inspectable, not resumable | {changes_key} | Esc back")
        }
    } else {
        if ctx.lang == Lang::Es {
            format!("[{follow}] m autonomía | {changes_key} | x cancela | Esc atrás")
        } else {
            format!("[{follow}] m autonomy | {changes_key} | x cancels | Esc back")
        }
    };

    // What `: direct` would do to THIS session, before anything is typed: queue
    // a turn, resume it, or nothing at all. The drill-in is where the user
    // decides, so it is where the consequence belongs.
    let prospect = match paused {
        Some((_, pause)) => format!(
            ": direct — {}",
            crate::shell::thread::continuation_words(pause.continuation, ctx.lang)
        ),
        None => format!(
            ": direct — {}",
            ctx.msg(direction_prospect(live.selected_session(), false))
        ),
    };

    let mut lines = vec![
        Line::styled(header, ctx.heading()),
        Line::from(subtitle),
        Line::from(prospect),
        Line::from(""),
    ];

    if let Some(lead) = &live.lead {
        let ordered = lead.ordered_workers();
        lines.push(Line::styled(
            format!("Lead Agent · {}", ordered.len()),
            ctx.heading(),
        ));
        let help = if ctx.lang == Lang::Es {
            "← → elige · Enter abre · x detiene equipo"
        } else {
            "← → select · Enter open · x stop team"
        };
        lines.push(Line::from(help));
        let room = (area.height as usize).saturating_sub(10).max(1);
        let offset = live.lead_selected.saturating_sub(room - 1);
        for (index, worker) in ordered.iter().enumerate().skip(offset).take(room) {
            let selected = live.lead_selected == index;
            let indent = "  ".repeat(worker.depth.saturating_sub(1).min(2));
            let pending = worker.session_id.as_ref().is_some_and(|id| {
                live.permission_queue
                    .iter()
                    .any(|item| &item.session_id == id)
            });
            let status = if pending {
                if ctx.lang == Lang::Es {
                    "esperando permiso"
                } else {
                    "awaiting approval"
                }
            } else {
                worker.status.as_str()
            };
            let arrow = if selected { "›" } else { " " };
            lines.push(Line::from(format!(
                "{indent}{arrow} {} · {} · {status}",
                worker.task, worker.agent
            )));
        }
        if let Some(summary) = ordered
            .get(live.lead_selected)
            .and_then(|worker| worker.summary.as_ref())
        {
            lines.push(Line::from(
                summary.lines().next().unwrap_or_default().to_string(),
            ));
        }
        if let Some(question) = lead.questions.last() {
            lines.push(Line::from(format!("? {question}")));
        }
    }

    let source = if historical {
        &live.session_log
    } else {
        &live.transcript
    };
    if historical && source.is_empty() {
        lines.push(Line::from(if ctx.lang == Lang::Es {
            "leyendo el registro..."
        } else {
            "reading the log..."
        }));
    }
    // Show the tail of the transcript that fits.
    let capacity = (area.height as usize).saturating_sub(lines.len());
    let start = source.len().saturating_sub(capacity);
    for line in &source[start..] {
        lines.push(Line::from(line.clone()));
    }
    render_lines(frame, area, lines);
}

fn render_project(frame: &mut Frame, area: Rect, live: &LiveData, ctx: &ShellCtx) {
    let mut lines: Vec<Line> = Vec::new();
    if let Some(setup) = &live.worktree_setup {
        let label = if ctx.lang == Lang::Es {
            "Preparación de worktrees"
        } else {
            "Worktree setup"
        };
        lines.push(Line::styled(label, ctx.heading()));
        if setup["plan"].is_null() {
            lines.push(Line::from(if ctx.lang == Lang::Es {
                "Sin plan en el commit."
            } else {
                "No plan in this commit."
            }));
        } else {
            let trusted = setup["trusted"].as_bool().unwrap_or_default();
            let fingerprint = setup["fingerprint"].as_str().unwrap_or_default();
            lines.push(Line::from(if trusted {
                ": lead setup revoke".to_string()
            } else {
                format!(": lead setup trust {fingerprint}")
            }));
            lines.push(Line::from(format!(
                "command = {}",
                setup["plan"]["command"]
            )));
            if let Some(files) = setup["plan"]["copy"].as_array() {
                for file in files {
                    lines.push(Line::from(format!("copy {}", file)));
                }
            }
        }
        lines.push(Line::from(""));
    }
    if ctx.project {
        lines.extend(read_meltemi_entries().into_iter().map(Line::from));
        lines.push(Line::from(""));
        lines.push(Line::from(if ctx.lang == Lang::Es {
            "Enter regenera la proyección de contexto (AGENTS.md, ...)"
        } else {
            "Enter regenerates the projected context (AGENTS.md, ...)"
        }));
        lines.push(Line::from(if ctx.lang == Lang::Es {
            "verbos SDD reservados: explore review plan implement verify archive (próximamente)"
        } else {
            "reserved SDD verbs: explore review plan implement verify archive (coming soon)"
        }));
    } else {
        // Not a project directory — which says nothing about the registry: the
        // whole point of registering is to aim the tool at a folder before it
        // is one.
        lines.push(Line::from(ctx.msg(Msg::NoProject)));
        lines.push(Line::from(if ctx.lang == Lang::Es {
            "c iniciar constitución (próximamente)"
        } else {
            "c start constitution (coming soon)"
        }));
    }
    lines.push(Line::from(""));
    lines.extend(project_registry_lines(live, ctx));
    render_lines(frame, area, lines);
}

/// The project registry as the daemon reports it: the root, whether it is still
/// on disk, and its counters. Meaning is a word, never a color — a root that
/// vanished stays listed and says so, because hiding it would be the surface
/// deciding what the registry holds.
fn project_registry_lines(live: &LiveData, ctx: &ShellCtx) -> Vec<Line<'static>> {
    let mut lines = vec![Line::styled(
        format!(
            "{} ({})",
            ctx.msg(Msg::ProjectRegistryTitle),
            live.projects.len()
        ),
        ctx.heading(),
    )];
    if live.projects.is_empty() {
        lines.push(Line::from(ctx.msg(Msg::ProjectRegistryEmpty)));
    }
    for project in &live.projects {
        let (glyph, word) = if project.exists {
            (glyphs::OK, ctx.msg(Msg::ProjectPresent))
        } else {
            (glyphs::ERROR, ctx.msg(Msg::ProjectAbsent))
        };
        lines.push(Line::from(format!(
            "  {} {word:<9} {:>3} ses. {:>2} viva(s)  {}",
            glyph.text(&ctx.present),
            project.sessions_total,
            project.active_sessions,
            project.root
        )));
    }
    lines.push(Line::from(ctx.msg(Msg::ProjectRegistryHint)));
    lines
}

fn render_permissions(frame: &mut Frame, area: Rect, live: &LiveData, ctx: &ShellCtx) {
    if live.permission_queue.is_empty() {
        let mut lines = vec![Line::from(ctx.msg(Msg::NoPermissions))];
        for notice in live.notices.iter().rev().take(3) {
            lines.push(Line::from(notice.clone()));
        }
        render_lines(frame, area, lines);
        return;
    }

    let waiting = live.permission_queue.iter().filter(|p| !p.expired).count();
    let header = if ctx.lang == Lang::Es {
        format!("{waiting} esperando decisión")
    } else {
        format!("{waiting} awaiting a decision")
    };
    let mut lines = vec![
        Line::styled(header, ctx.heading()),
        Line::from(ctx.msg(Msg::TrayHint)),
        Line::from(""),
    ];

    for (i, row) in live.permission_queue.iter().enumerate() {
        let (glyph, word) = if row.expired {
            (
                glyphs::ERROR,
                if ctx.lang == Lang::Es {
                    "vencido"
                } else {
                    "expired"
                },
            )
        } else {
            (
                glyphs::WAITING,
                if ctx.lang == Lang::Es {
                    "esperando"
                } else {
                    "waiting"
                },
            )
        };
        let marker = if i == live.permission_selected {
            glyphs::FOCUS.text(&ctx.present)
        } else {
            " "
        };
        let timing = tray_timing(
            row.waiting_seconds,
            row.expires_in_seconds,
            row.expired,
            ctx.lang,
        );
        // Said on the daemon's word and never on the request's own: a tool of
        // the agent's that only organises its work. It goes before the kind
        // and the title, which are the agent's to write, so that neither can
        // put it there; and neither is drawn with the mark's symbol.
        let mark = glyphs::INTERNAL.text(&ctx.present);
        let internal = if row.internal {
            format!(" {mark} {}", glyphs::internal_word(ctx.lang))
        } else {
            String::new()
        };
        let label = format!(
            "{marker} {} {word}{internal}  {}  {}  [{timing}]",
            glyph.text(&ctx.present),
            glyphs::without(&row.tool, mark),
            glyphs::without(&row.summary, mark)
        );
        if i == live.permission_selected {
            lines.push(Line::styled(label, ctx.emphasis()));
        } else {
            lines.push(Line::from(label));
        }
        // On the daemon's word: a rule of the project nobody accepted on this
        // machine would have granted it, and `g` goes to the rules
        // (reglas-de-un-repositorio-ajeno D6).
        if row.waiting_rule.is_some() {
            lines.push(Line::from(format!(
                "    {} {} · {}",
                glyphs::RULE_WAITING.text(&ctx.present),
                ctx.msg(Msg::TrayWaitingRule),
                ctx.msg(Msg::TrayWaitingRuleKey)
            )));
        }
        if let Some(coordinator) = &row.coordinator_session_id {
            let session_label = |id: &str| {
                live.sessions
                    .iter()
                    .find(|session| session.id == id)
                    .and_then(|session| session.title.clone())
                    .unwrap_or_else(|| id.chars().take(8).collect())
            };
            lines.push(Line::from(format!(
                "    {} · Lead Agent {}",
                session_label(&row.session_id),
                session_label(coordinator)
            )));
        }
        // The one under the cursor is the one being decided: what it would do,
        // and what each key would allow.
        if i == live.permission_selected && !row.expired {
            lines.extend(permission_detail(row, ctx));
        }
    }

    for notice in live.notices.iter().rev().take(2) {
        lines.push(Line::from(notice.clone()));
    }
    render_lines(frame, area, lines);
}

/// How many lines of a change the tray shows.
const TRAY_CHANGE: usize = 10;

/// What the selected request would do, and what can be remembered of it: the
/// daemon's offers or the reason there is none (permisos-sin-ruido D5, D8).
fn permission_detail(row: &meltemi_proto::PendingPermission, ctx: &ShellCtx) -> Vec<Line<'static>> {
    use crate::approver::{Remember, clean, offered_by};
    use meltemi_proto::PermissionRuleScope;
    let es = ctx.lang == Lang::Es;
    let mut lines = Vec::new();
    if let Some(what) = row.command.as_ref().or(row.path.as_ref()) {
        lines.push(Line::from(format!("    {}", clean(what))));
    }
    for path in &row.more_paths {
        lines.push(Line::from(format!("    {}", clean(path))));
    }
    if let Some(preview) = &row.preview {
        for line in preview.lines.iter().take(TRAY_CHANGE) {
            lines.push(Line::from(format!("    {}", clean(line))));
        }
        let hidden = preview.lines.len().saturating_sub(TRAY_CHANGE)
            + usize::try_from(preview.omitted_lines).unwrap_or(usize::MAX);
        if hidden > 0 {
            lines.push(Line::from(if es {
                format!("    {hidden} líneas más")
            } else {
                format!("    {hidden} more lines")
            }));
        }
    }
    if row.governs {
        lines.push(Line::from(if es {
            "    ! este archivo cambia lo que el agente puede hacer"
        } else {
            "    ! this file changes what the agent may do"
        }));
    }
    let offered = offered_by(Some(row));
    for (key, scope) in [
        ('s', PermissionRuleScope::Session),
        ('r', PermissionRuleScope::Project),
    ] {
        if let Some(rule) = offered.rule(scope) {
            lines.push(Line::from(format!(
                "    {key}: {}",
                rule_words(rule, ctx.lang)
            )));
        }
    }
    if matches!(offered, Remember::NotOffered(_)) {
        lines.push(Line::from(format!(
            "    {}",
            no_rule_words(row.no_rule, ctx.lang)
        )));
    }
    if let Some(mode) = row.offered_mode {
        let (_, name) = mode_label(Some(mode), ctx.lang);
        lines.push(Line::from(if es {
            format!("    ya permitiste varias como esta: «{name}» las deja pasar (m en la sesión)")
        } else {
            format!(
                "    you already allowed several like this: \"{name}\" lets them through (m in the session)"
            )
        }));
    }
    lines
}

/// A rule in words: what it allows, and until when or where.
fn rule_words(rule: &meltemi_proto::PermissionRule, lang: Lang) -> String {
    use crate::approver::clean;
    use meltemi_proto::{PermissionRuleEffect, PermissionRuleScope};
    let es = lang == Lang::Es;
    let effect = match (rule.effect, es) {
        (PermissionRuleEffect::Allow, true) => "permitir",
        (PermissionRuleEffect::Allow, false) => "allow",
        (PermissionRuleEffect::Deny, true) => "denegar",
        (PermissionRuleEffect::Deny, false) => "deny",
    };
    let reach = match (&rule.command_prefix, &rule.path_prefix) {
        (Some(command), _) if rule.exact && es => format!("solo `{}`", clean(command)),
        (Some(command), _) if rule.exact => format!("only `{}`", clean(command)),
        (Some(command), _) if es => format!("lo que empiece por `{}`", clean(command)),
        (Some(command), _) => format!("what starts with `{}`", clean(command)),
        (None, Some(path)) => clean(path),
        (None, None) if es => "todo".to_string(),
        (None, None) => "everything".to_string(),
    };
    let place = match (rule.scope, es) {
        (PermissionRuleScope::Session, true) => "en esta sesión",
        (PermissionRuleScope::Session, false) => "in this session",
        (PermissionRuleScope::Project, true) => "en este proyecto (.meltemi/permissions.toml)",
        (PermissionRuleScope::Project, false) => "in this project (.meltemi/permissions.toml)",
        (PermissionRuleScope::Global, true) => "en todos tus proyectos",
        (PermissionRuleScope::Global, false) => "in all your projects",
    };
    format!("{effect} {reach} {place}")
}

/// Why there is no rule to make, in the reader's language.
fn no_rule_words(reason: Option<meltemi_proto::NoRuleReason>, lang: Lang) -> &'static str {
    use meltemi_proto::NoRuleReason as Why;
    match (reason, lang) {
        (Some(Why::Question), Lang::Es) => "sin regla: es una pregunta del agente",
        (Some(Why::Question), Lang::En) => "no rule: it is the agent's question",
        (Some(Why::NoTool), Lang::Es) => "sin regla: no se sabe qué clase de herramienta es",
        (Some(Why::NoTool), Lang::En) => "no rule: nobody knows what kind of tool it is",
        (Some(Why::NoTarget), Lang::Es) => "sin regla: no nombra ni comando ni archivo",
        (Some(Why::NoTarget), Lang::En) => "no rule: it names neither a command nor a file",
        (Some(Why::NoSingleApproval), Lang::Es) => "sin regla: no se puede permitir una sola vez",
        (Some(Why::NoSingleApproval), Lang::En) => "no rule: it cannot be allowed just once",
        (Some(Why::Meltemi), Lang::Es) => "sin regla: actúa sobre Meltemi",
        (Some(Why::Meltemi), Lang::En) => "no rule: it acts on Meltemi itself",
        (Some(Why::OneOff), Lang::Es) => "sin regla: un comando tan largo no se repite igual",
        (Some(Why::OneOff), Lang::En) => "no rule: a command this long does not come back the same",
        (Some(Why::FixedPosture), Lang::Es) => "sin regla: este trabajo lleva las suyas",
        (Some(Why::FixedPosture), Lang::En) => "no rule: this work carries its own",
        (Some(Why::Manual), Lang::Es) => "sin regla: la sesión lo pregunta todo",
        (Some(Why::Manual), Lang::En) => "no rule: the session asks about everything",
        (None, _) => text(Msg::NoRuleToMake, lang),
    }
}

/// The age/deadline label of a tray row, with textual escalation as expiry
/// nears — never color alone.
fn tray_timing(waiting: u64, expires_in: Option<i64>, expired: bool, lang: Lang) -> String {
    if expired {
        return if lang == Lang::Es {
            "vencido".into()
        } else {
            "expired".into()
        };
    }
    // No deadline: the policy waits for the human (espera-humana).
    let Some(expires_in) = expires_in else {
        return if lang == Lang::Es {
            format!("{waiting}s — esperando tu decisión")
        } else {
            format!("{waiting}s — waiting for your decision")
        };
    };
    let soon = (0..15).contains(&expires_in);
    match (lang, soon) {
        (Lang::Es, true) => format!("{waiting}s — ¡vence en {expires_in}s!"),
        (Lang::Es, false) => format!("{waiting}s esperando — vence en {expires_in}s"),
        (Lang::En, true) => format!("{waiting}s — expires in {expires_in}s!"),
        (Lang::En, false) => format!("{waiting}s waiting — expires in {expires_in}s"),
    }
}

fn render_lines(frame: &mut Frame, area: Rect, lines: Vec<Line<'static>>) {
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
}

/// Reads the top-level entries of `.meltemi/` for the Project view.
fn read_meltemi_entries() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(".meltemi")
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// (glyph, words) for how much a session decides on its own. Declaring no mode is
/// an answer too — the rules decide — and it is said, because an autonomy shown
/// only when somebody changed it is one nobody finds.
///
/// Symbol and word, like every other state this shell declares: a mode shown
/// by colour alone would be a mode a reader cannot check.
pub(crate) fn mode_label(
    mode: Option<meltemi_proto::AutonomyMode>,
    lang: Lang,
) -> (Glyph, &'static str) {
    use meltemi_proto::AutonomyMode;
    let es = lang == Lang::Es;
    match mode {
        Some(AutonomyMode::Manual) => (
            glyphs::PERMISSION,
            if es {
                "pregunta todo"
            } else {
                "asks everything"
            },
        ),
        None => (
            glyphs::PENDING,
            if es {
                "según tus reglas"
            } else {
                "by your rules"
            },
        ),
        Some(AutonomyMode::Semi) => (
            glyphs::PENDING,
            if es { "edita sola" } else { "edits alone" },
        ),
        Some(AutonomyMode::Autonomous) => {
            (glyphs::ACTIVE, if es { "autónoma" } else { "autonomous" })
        }
        // A symbol of its own: this is the mode a reader must never take for
        // another one.
        Some(AutonomyMode::Full) => (
            glyphs::FULL,
            if es { "sin preguntas" } else { "no questions" },
        ),
    }
}

/// What each choice of autonomy lets through.
fn mode_hint(mode: Option<meltemi_proto::AutonomyMode>, lang: Lang) -> &'static str {
    use meltemi_proto::AutonomyMode;
    match (mode, lang) {
        (Some(AutonomyMode::Manual), Lang::Es) => "también lo que tus reglas permiten",
        (Some(AutonomyMode::Manual), Lang::En) => "also what your rules allow",
        (None, Lang::Es) => "leer el proyecto pasa; lo demás, lo que digan tus reglas",
        (None, Lang::En) => "reading the project passes; the rest, as your rules say",
        (Some(AutonomyMode::Semi), Lang::Es) => "además, editar archivos del proyecto",
        (Some(AutonomyMode::Semi), Lang::En) => "also editing files of the project",
        (Some(AutonomyMode::Autonomous), Lang::Es) => {
            "además, borrar y mover lo que se puede restaurar; un comando sin regla pregunta"
        }
        (Some(AutonomyMode::Autonomous), Lang::En) => {
            "also deleting and moving what can be restored; a command with no rule asks"
        }
        (Some(AutonomyMode::Full), lang) => text(Msg::FullItemHint, lang),
    }
}

/// The autonomy list: the way out of the mode that stops asking first, when
/// the session is in it; the modes a list offers; and that mode last, apart
/// from the others by a line, with the mark that says it opens something.
fn autonomy_list(
    selected: usize,
    back: Option<Option<AutonomyMode>>,
    live: &LiveData,
    ctx: &ShellCtx,
) -> String {
    let current = live.selected_session().and_then(|row| row.mode);
    let now = |mode: Option<AutonomyMode>| match (mode == current, ctx.lang) {
        (false, _) => "",
        (true, Lang::Es) => " (ahora)",
        (true, Lang::En) => " (now)",
    };
    let mut lines: Vec<String> = Vec::new();
    for (at, choice) in ShellState::autonomy_choices(back).into_iter().enumerate() {
        let cursor = if at == selected {
            glyphs::FOCUS.text(&ctx.present)
        } else {
            " "
        };
        // Apart from the others: a line between them and it.
        if choice == AutonomyChoice::Full {
            lines.push("--------".to_string());
        }
        lines.push(match choice {
            AutonomyChoice::Back(mode) => {
                let (_, name) = mode_label(mode, ctx.lang);
                format!(
                    "{cursor} {} - {}",
                    ctx.msg(Msg::FullBack).replace("{mode}", name),
                    ctx.msg(Msg::FullBackHint)
                )
            }
            AutonomyChoice::Mode(mode) => {
                let (mark, name) = mode_label(mode, ctx.lang);
                format!(
                    "{cursor} {} {name}{} - {}",
                    mark.text(&ctx.present),
                    now(mode),
                    mode_hint(mode, ctx.lang)
                )
            }
            AutonomyChoice::Full => format!(
                "{cursor} {} {}{}{} - {}",
                glyphs::FULL.text(&ctx.present),
                ctx.msg(Msg::FullItem),
                glyphs::PENDING.text(&ctx.present),
                now(Some(AutonomyMode::Full)),
                ctx.msg(Msg::FullItemHint)
            ),
        });
    }
    format!("{}\n\n{}", lines.join("\n"), ctx.msg(Msg::AutonomyHint))
}

/// The warning of the mode that stops asking: what the agent will do without
/// asking, what stays the same for this session, the reach under choice and
/// the two options, with the focus said by a mark and never by colour. Its
/// last line says the keys, because here Enter does not do what it does
/// everywhere else.
fn full_warning(until: AutonomyUntil, armed: bool, live: &LiveData, ctx: &ShellCtx) -> String {
    let mut lines = vec![
        ctx.msg(Msg::FullAskBody).to_string(),
        String::new(),
        format!("{}:", ctx.msg(Msg::FullAskSame)),
    ];
    lines.extend(
        full::stays(&live.warning_facts(), live.pulse.now, ctx.lang)
            .into_iter()
            .map(|line| format!("- {line}")),
    );
    lines.push(String::new());
    lines.push(format!("{}:", ctx.msg(Msg::FullAskUntil)));
    for reach in [AutonomyUntil::Turn, AutonomyUntil::Session] {
        let chosen = if reach == until { "(x)" } else { "( )" };
        lines.push(format!("{chosen} {}", full::until_choice(reach, ctx.lang)));
    }
    lines.push(String::new());
    let focus = glyphs::FOCUS.text(&ctx.present);
    let (on_cancel, on_confirm) = if armed { (" ", focus) } else { (focus, " ") };
    lines.push(format!(
        "{on_cancel} [{}]   {on_confirm} [{}]",
        ctx.msg(Msg::FullAskCancel),
        ctx.msg(Msg::FullAskConfirm)
    ));
    lines.push(String::new());
    lines.push(ctx.msg(Msg::FullAskHint).to_string());
    lines.join("\n")
}

/// (glyph, word) for a session state — meaning never depends on color.
fn session_state_label(state: SessionState, lang: Lang) -> (Glyph, &'static str) {
    match state {
        SessionState::Starting => (
            glyphs::STARTING,
            if lang == Lang::Es {
                "iniciando"
            } else {
                "starting"
            },
        ),
        SessionState::Active => (
            glyphs::ACTIVE,
            if lang == Lang::Es { "activa" } else { "active" },
        ),
        SessionState::WaitingInstruction => (
            glyphs::IDLE,
            if lang == Lang::Es {
                "esperando-instruccion"
            } else {
                "waiting-instruction"
            },
        ),
        SessionState::WaitingPermission => (
            glyphs::WAITING,
            if lang == Lang::Es {
                "esperando-permiso"
            } else {
                "waiting-permission"
            },
        ),
        SessionState::Ended => (
            glyphs::ENDED,
            if lang == Lang::Es {
                "finalizada"
            } else {
                "ended"
            },
        ),
        SessionState::Interrupted => (
            glyphs::ERROR,
            if lang == Lang::Es {
                "interrumpida"
            } else {
                "interrupted"
            },
        ),
    }
}

fn view_title(view: View, lang: Lang) -> &'static str {
    match (view, lang) {
        (View::Sessions, Lang::Es) => "1 Sesiones",
        (View::Sessions, Lang::En) => "1 Sessions",
        (View::Project, Lang::Es) => "2 Proyecto",
        (View::Project, Lang::En) => "2 Project",
        (View::Permissions, Lang::Es) => "3 Permisos",
        (View::Permissions, Lang::En) => "3 Permissions",
        (View::Fleet, Lang::Es) => "4 Flota",
        (View::Fleet, Lang::En) => "4 Fleet",
    }
}

fn render_overlay(
    frame: &mut Frame,
    area: Rect,
    overlay: &Overlay,
    live: &LiveData,
    ctx: &ShellCtx,
) {
    let (title, content) = match overlay {
        Overlay::Help => (
            ctx.msg(Msg::HelpTitle).to_string(),
            ctx.msg(Msg::HintKeys).to_string(),
        ),
        Overlay::Palette { input } => {
            // Show the filtered capability registry (core parity, design D7).
            let mut body = format!(":{input}\n\n");
            for entry in crate::shell::palette::matches(input) {
                let mark = if entry.reserved { " (reservado)" } else { "" };
                body.push_str(&format!(
                    "  {}{mark} — {}\n",
                    entry.name,
                    entry.desc(ctx.lang)
                ));
            }
            body.push_str(&format!("\n{}", ctx.msg(Msg::HintExitField)));
            (ctx.msg(Msg::PaletteTitle).to_string(), body)
        }
        // A free-text field, shown with the session it will act on: what is
        // typed here reaches the daemon verbatim, so the field says whose turn
        // it will become rather than making the user remember.
        Overlay::Input { purpose, input } => {
            let (title, hint) = match purpose {
                InputPurpose::DirectInstruction { relay } => (
                    if *relay {
                        Msg::InterruptTitle
                    } else {
                        Msg::DirectTitle
                    },
                    if *relay {
                        Msg::InterruptHint
                    } else {
                        Msg::DirectHint
                    },
                ),
                InputPurpose::RegisterProject => (Msg::RegisterTitle, Msg::ProjectPathHint),
                InputPurpose::ForgetProject => (Msg::ForgetTitle, Msg::ProjectPathHint),
                InputPurpose::LinkSubscription => (Msg::LinkTitle, Msg::LinkHint),
                InputPurpose::RenameSubscription => (Msg::RenameTitle, Msg::RenameHint),
            };
            let context = match purpose {
                InputPurpose::DirectInstruction { relay } => match live.selected_session() {
                    Some(row) => format!(
                        "{} {} — {}",
                        row.id,
                        row.agent_label(),
                        ctx.msg(direction_prospect(Some(row), *relay))
                    ),
                    None => ctx.msg(Msg::DirectNoSession).to_string(),
                },
                InputPurpose::RegisterProject => String::new(),
                // What forgetting does and does not do, before it is done.
                InputPurpose::ForgetProject => ctx.msg(Msg::ProjectForgotten).to_string(),
                // The identifier the daemon would derive from the name, as
                // long as the answer is about what the field says now. Nothing
                // exists until Enter (flota-en-arbol design D9).
                InputPurpose::LinkSubscription => match &live.link_preview {
                    Some(preview) if preview.input == *input => match &preview.id {
                        Some(id) => {
                            let mut said = ctx.msg(Msg::LinkId).replace("{id}", id);
                            if preview.reuses_folder {
                                said.push('\n');
                                said.push_str(ctx.msg(Msg::LinkReuses));
                            }
                            said
                        }
                        None => String::new(),
                    },
                    _ => String::new(),
                },
                // What renaming does not do, before it is done.
                InputPurpose::RenameSubscription => ctx.msg(Msg::RenameKeeps).to_string(),
            };
            (
                ctx.msg(title).to_string(),
                format!("{context}\n\n> {input}\n\n{}", ctx.msg(hint)),
            )
        }
        Overlay::Filter { input } => {
            let title = if ctx.lang == Lang::Es {
                "Filtrar sesiones"
            } else {
                "Filter sessions"
            };
            let hint = if ctx.lang == Lang::Es {
                "por proyecto, agente, configuración o id | Enter aplica - Esc cancela"
            } else {
                "by project, agent, configuration or id | Enter applies - Esc cancels"
            };
            (title.to_string(), format!("/{input}\n\n{hint}"))
        }
        Overlay::Confirm { action } => {
            let what = match action {
                ConfirmAction::Quit => ctx.msg(Msg::QuitConfirm).to_string(),
                ConfirmAction::CancelSession => {
                    if ctx.lang == Lang::Es {
                        "¿Cancelar la sesión? Termina el agente. Enter confirma - Esc cancela"
                            .into()
                    } else {
                        "Cancel the session? It ends the agent. Enter confirms - Esc cancels".into()
                    }
                }
                ConfirmAction::Shutdown => {
                    if ctx.lang == Lang::Es {
                        "¿Apagar el daemon? Afecta a todas las sesiones. Enter confirma - Esc cancela".into()
                    } else {
                        "Shut down the daemon? Affects all sessions. Enter confirms - Esc cancels"
                            .into()
                    }
                }
                ConfirmAction::CreateRule => create_rule_prompt(live, ctx),
                ConfirmAction::AcceptProjectRules => {
                    crate::shell::rules_list::confirm_all(live.project_rules.as_ref(), ctx.lang)
                }
            };
            (
                if ctx.lang == Lang::Es {
                    "Confirmar".to_string()
                } else {
                    "Confirm".to_string()
                },
                what,
            )
        }
        Overlay::Autonomy { selected, back } => (
            ctx.msg(Msg::AutonomyTitle).to_string(),
            autonomy_list(*selected, *back, live, ctx),
        ),
        Overlay::FullWarning { until, armed } => (
            ctx.msg(Msg::FullAskTitle).to_string(),
            full_warning(*until, *armed, live, ctx),
        ),
        Overlay::Onboarding => (
            ctx.msg(Msg::OnboardingTitle).to_string(),
            ctx.msg(Msg::OnboardingBody).to_string(),
        ),
        Overlay::Notices => (
            ctx.msg(Msg::NoticesTitle).to_string(),
            notices_list(live, ctx),
        ),
        Overlay::Reading => match &live.reading {
            Some((title, body)) => (
                title.clone(),
                format!("{body}\n\n{}", ctx.msg(Msg::HintExitField)),
            ),
            None => (String::new(), ctx.msg(Msg::HintExitField).to_string()),
        },
        Overlay::ProjectRules { selected } => (
            ctx.msg(Msg::RulesTitle).to_string(),
            project_rules_overlay(*selected, live, ctx),
        ),
    };

    let (pct_w, pct_h) = match overlay {
        Overlay::Onboarding => (72, 72),
        Overlay::Notices | Overlay::Reading => (84, 80),
        Overlay::Palette { .. } => (72, 90),
        Overlay::Help => (60, 50),
        Overlay::Input { .. } => (72, 40),
        // Room for every entry with its hint, and for the whole warning, on
        // the smallest terminal the shell draws on: neither may lose its last
        // lines, which are the ones that say what Enter does.
        Overlay::Autonomy { .. } => (80, 70),
        Overlay::FullWarning { .. } => (92, 96),
        Overlay::ProjectRules { .. } => (90, 80),
        _ => (60, 30),
    };
    let popup = centered(area, pct_w, pct_h);
    frame.render_widget(Clear, popup);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_set(ctx.border_set())
        .title(Span::styled(format!(" {title} "), ctx.emphasis()));
    frame.render_widget(
        Paragraph::new(content)
            .block(block)
            .alignment(Alignment::Left)
            .wrap(Wrap { trim: true }),
        popup,
    );
}

/// The rules a project brings, with what became of the last thing done with
/// them first: that the file changed, above all, is read before the list.
fn project_rules_overlay(selected: usize, live: &LiveData, ctx: &ShellCtx) -> String {
    use crate::shell::live::RulesStatus;
    use meltemi_proto::ProjectRulesAction;
    let status = live
        .project_rules_status
        .as_ref()
        .map(|status| match status {
            RulesStatus::Done(ProjectRulesAction::Accept) => {
                ctx.msg(Msg::RulesAccepted).to_string()
            }
            RulesStatus::Done(ProjectRulesAction::Leave) => ctx.msg(Msg::RulesLeft).to_string(),
            RulesStatus::Done(ProjectRulesAction::Withdraw) => {
                ctx.msg(Msg::RulesWithdrawn).to_string()
            }
            RulesStatus::Changed => format!(
                "{} {}",
                glyphs::RULE_BROAD.text(&ctx.present),
                ctx.msg(Msg::RulesChanged)
            ),
            RulesStatus::NotWaiting => ctx.msg(Msg::RulesNotWaiting).to_string(),
            RulesStatus::NotAccepted => ctx.msg(Msg::RulesNotAccepted).to_string(),
            RulesStatus::NoneWaiting => ctx.msg(Msg::RulesNoneWaiting).to_string(),
            RulesStatus::Failed(why) => crate::approver::clean(why),
        });
    let list = crate::shell::rules_list::overlay(
        live.project_rules.as_ref(),
        selected,
        &ctx.present,
        ctx.lang,
    );
    match status {
        Some(status) => format!("{status}\n\n{list}"),
        None => list,
    }
}

/// The confirmation text for creating a rule from the selected request: names
/// the proposed (most specific) rule so the human confirms exactly what will
/// persist.
fn create_rule_prompt(live: &LiveData, ctx: &ShellCtx) -> String {
    let es = ctx.lang == Lang::Es;
    let Some(rule) = live.selected_rule(meltemi_proto::PermissionRuleScope::Project) else {
        let why = match live.selected_permission() {
            // There is a rule, for the session alone.
            Some(row) if !row.offers.is_empty() && es => {
                "sin regla de proyecto: esta sesión trabaja en una calle que se retira; s la deja en la sesión"
            }
            Some(row) if !row.offers.is_empty() => {
                "no rule of the project: this session works in a lane that will be removed; s keeps it in the session"
            }
            Some(row) => no_rule_words(row.no_rule, ctx.lang),
            None if es => "No hay petición seleccionada.",
            None => "No request selected.",
        };
        return why.to_string();
    };
    let rule = rule_words(&rule, ctx.lang);
    if es {
        format!("Crear regla: {rule}.\n\nEnter confirma y aprueba - Esc cancela")
    } else {
        format!("Create rule: {rule}.\n\nEnter confirms and approves - Esc cancels")
    }
}

/// A rectangle centered in `area`, sized to the given width/height percentages.
fn centered(area: Rect, pct_w: u16, pct_h: u16) -> Rect {
    let [_, mid_v, _] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Percentage(pct_h),
        Constraint::Fill(1),
    ])
    .flex(Flex::Center)
    .areas(area);
    let [_, mid, _] = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Percentage(pct_w),
        Constraint::Fill(1),
    ])
    .flex(Flex::Center)
    .areas(mid_v);
    mid
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::live::{FleetRow, FleetSnapshot, ProjectRow, SessionRow, Update};
    use crate::shell::present::{Presentation, PresentationEnv};
    use meltemi_proto::{
        PendingPermission, PermissionOption, PermissionOptionKind, PermissionRule,
        PermissionRuleEffect, PermissionRuleScope,
    };
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    // Scenario: El terminal muestra el modelo efectivo
    #[test]
    fn the_terminal_shows_the_model_that_governed_and_nothing_when_none_did() {
        let with_model = SessionRow {
            started_at: String::new(),
            ended_at: None,
            id: "s-1".into(),
            agent: "mock".into(),
            state: SessionState::Active,
            project_root: "/repo".into(),
            resumable: false,
            agent_id: None,
            profile: None,
            profile_label: None,
            title: None,
            mode: None,
            model: Some("some-provider-model".into()),
        };
        let without = SessionRow {
            started_at: String::new(),
            ended_at: None,
            model: None,
            ..with_model.clone()
        };

        let ctx = ctx(default_present());
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::SwitchView(1));
        state.reduce(crate::shell::keymap::Action::DrillIn);

        let mut live = LiveData::new();
        live.apply(Update::Sessions(vec![with_model.clone()]));
        let shown = draw(&state, &live, &ctx, 120, 24);
        assert!(
            shown.contains("some-provider-model"),
            "the model that governed is on screen: {shown}"
        );

        let mut bare = LiveData::new();
        bare.apply(Update::Sessions(vec![without]));
        let plain = draw(&state, &bare, &ctx, 120, 24);
        assert!(
            !plain.contains("some-provider-model"),
            "and a session that declared none shows none: {plain}"
        );
    }

    // Scenario: El terminal declara el modo de la sesión
    // (requirement: El modo se elige y se lee desde el terminal)
    #[test]
    fn the_terminal_declares_the_mode_with_symbol_and_word() {
        // Scenario: Cambiar la autonomía de la sesión abierta
        use meltemi_proto::AutonomyMode;
        // Every choice gets words in both languages and a symbol, colour alone
        // being what the accessibility rule forbids; the rules alone included.
        for mode in ShellState::AUTONOMY {
            for lang in [Lang::Es, Lang::En] {
                let (glyph, word) = mode_label(mode, lang);
                assert!(!word.is_empty(), "{mode:?} has a word in {lang:?}");
                assert!(!glyph.unicode.is_empty() && !glyph.ascii.is_empty());
                assert!(!mode_hint(mode, lang).is_empty());
            }
        }

        // Autonomous and manual do not share a symbol: they are the two a
        // reader most needs to tell apart at a glance.
        let (autonomous, _) = mode_label(Some(AutonomyMode::Autonomous), Lang::Es);
        let (manual, _) = mode_label(Some(AutonomyMode::Manual), Lang::Es);
        assert_ne!(autonomous.unicode, manual.unicode);
    }

    /// One session, `s-1`, in this state and mode.
    fn session(state: SessionState, mode: Option<AutonomyMode>) -> SessionRow {
        SessionRow {
            started_at: String::new(),
            ended_at: None,
            id: "s-1".into(),
            agent: "mock".into(),
            state,
            project_root: "/repo".into(),
            resumable: false,
            agent_id: None,
            profile: None,
            profile_label: None,
            title: None,
            mode,
            model: None,
        }
    }

    /// A shell with the detail of its one session open.
    fn in_the_detail() -> ShellState {
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::DrillIn);
        state
    }

    /// What the daemon said of `s-1` while it runs with no questions: its
    /// reach, and what it goes back to.
    fn unasked(until: AutonomyUntil, facts: full::Facts) -> crate::shell::live::Governing {
        crate::shell::live::Governing {
            session_id: "s-1".into(),
            until: Some(until),
            returns_to: Some(AutonomyMode::Semi),
            facts,
        }
    }

    /// The frame row by row: what wraps is read line by line.
    fn rows(state: &ShellState, live: &LiveData, ctx: &ShellCtx, w: u16, h: u16) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal.draw(|f| render(f, state, live, ctx)).unwrap();
        terminal
            .backend()
            .buffer()
            .content()
            .chunks(usize::from(w))
            .map(|row| row.iter().map(|cell| cell.symbol()).collect())
            .collect()
    }

    fn ascii_no_color() -> Presentation {
        Presentation::resolve(&PresentationEnv {
            ascii_flag: true,
            no_color: Some("1".into()),
            ..Default::default()
        })
    }

    // Scenario: La cabecera lo dice sin color
    #[test]
    fn the_header_says_no_questions_with_symbol_word_and_reach_and_reads_the_same_without_colour() {
        let state = in_the_detail();
        let mut live = LiveData::new();
        live.apply(Update::Sessions(vec![session(
            SessionState::Active,
            Some(AutonomyMode::Full),
        )]));
        live.apply(Update::Governing(unasked(
            AutonomyUntil::Turn,
            full::Facts::default(),
        )));

        // Symbol, word and reach, in the session's own header.
        let coloured = rows(&state, &live, &ctx(default_present()), 120, 24);
        let header = coloured
            .iter()
            .find(|row| row.contains("s-1") && row.contains("activa"))
            .unwrap_or_else(|| panic!("the session's header: {coloured:#?}"));
        assert!(
            header.contains("· △ sin preguntas · este turno"),
            "{header}"
        );

        // With NO_COLOR it reads the same, cell for cell, and paints nothing.
        let mono = Presentation::resolve(&PresentationEnv {
            no_color: Some("1".into()),
            lang: Some("es.UTF-8".into()),
            ..Default::default()
        });
        assert_eq!(rows(&state, &live, &ctx(mono), 120, 24), coloured);
        let mut terminal = Terminal::new(TestBackend::new(120, 24)).unwrap();
        terminal
            .draw(|f| render(f, &state, &live, &ctx(mono)))
            .unwrap();
        for cell in terminal.backend().buffer().content() {
            assert_eq!((cell.fg, cell.bg), (Color::Reset, Color::Reset));
        }

        // Without Unicode the symbol is its twin, and the word is the word.
        let plain = draw(&state, &live, &ctx(ascii_no_color()), 120, 24);
        assert!(plain.contains(r"/!\ sin preguntas"), "{plain}");
        assert!(plain.contains("este turno"), "{plain}");
        assert!(!plain.contains('△'), "ASCII carries no Unicode symbol");

        // The other reach, and the other language.
        live.apply(Update::Governing(unasked(
            AutonomyUntil::Session,
            full::Facts::default(),
        )));
        let english = ShellCtx {
            lang: Lang::En,
            ..ctx(default_present())
        };
        let shown = draw(&state, &live, &english, 120, 24);
        assert!(
            shown.contains("· △ no questions · the whole session"),
            "{shown}"
        );

        // A reach nobody read is not shown; the mode still is.
        live.governing.clear();
        let unread = draw(&state, &live, &ctx(default_present()), 120, 24);
        assert!(unread.contains("· △ sin preguntas"), "{unread}");
        assert!(
            !unread.contains("este turno") && !unread.contains("toda la sesión"),
            "{unread}"
        );

        // A session that is over runs in no mode, whatever a row still says.
        live.apply(Update::Sessions(vec![session(
            SessionState::Ended,
            Some(AutonomyMode::Full),
        )]));
        let over = draw(&state, &live, &ctx(default_present()), 120, 24);
        assert!(!over.contains("sin preguntas"), "{over}");
    }

    // Scenario: La cabecera lo dice sin color
    #[test]
    fn the_list_and_the_header_follow_what_the_daemon_affirms_of_a_session_nobody_watches() {
        // Another client put `s-1` in the mode: this shell neither started the
        // session nor watches it, and all that arrives is what the daemon
        // affirms of its state to every connection.
        let affirmed = |mode| {
            Update::SessionState(meltemi_proto::SessionStateParams {
                session_id: "s-1".into(),
                project_root: "/repo".into(),
                state: SessionState::Active,
                since: "2026-12-21T10:42:00Z".into(),
                pending_permissions: 0,
                mode,
            })
        };
        let mut live = LiveData::new();
        live.apply(Update::Sessions(vec![session(
            SessionState::Active,
            Some(AutonomyMode::Semi),
        )]));
        let listed = |live: &LiveData, present| {
            rows(&ShellState::new(), live, &ctx(present), 100, 24)
                .into_iter()
                .find(|row| row.contains("s-1"))
                .expect("the session's row")
        };
        let header = |live: &LiveData, present| {
            rows(&in_the_detail(), live, &ctx(present), 120, 24)
                .into_iter()
                .find(|row| row.contains("s-1") && row.contains("activa"))
                .expect("the session's header")
        };
        assert!(!listed(&live, default_present()).contains("sin preguntas"));

        // Affirmed in the mode: the row is marked and the header says it at
        // once, with symbol and word — and with no reach, which the
        // affirmation does not say and nobody has read yet.
        live.apply(affirmed(Some(AutonomyMode::Full)));
        assert!(listed(&live, default_present()).contains("△ sin preguntas"));
        assert!(listed(&live, ascii_no_color()).contains(r"/!\ sin preguntas"));
        let unread = header(&live, default_present());
        assert!(unread.contains("· △ sin preguntas"), "{unread}");
        assert!(
            !unread.contains("este turno") && !unread.contains("toda la sesión"),
            "no reach is made up: {unread}"
        );

        // Read, the header says until when.
        live.apply(Update::Governing(unasked(
            AutonomyUntil::Session,
            full::Facts::default(),
        )));
        assert!(
            header(&live, default_present()).contains("· △ sin preguntas · toda la sesión"),
            "{}",
            header(&live, default_present())
        );
        assert!(header(&live, ascii_no_color()).contains(r"· /!\ sin preguntas · toda la sesión"));

        // Affirmed back in the mode it had: the mark and the reach are gone
        // from both, and the header says the mode it is in now.
        live.apply(affirmed(Some(AutonomyMode::Semi)));
        assert!(!listed(&live, default_present()).contains("sin preguntas"));
        let back = header(&live, default_present());
        assert!(
            back.contains("edita sola") && !back.contains("sin preguntas"),
            "{back}"
        );
        assert!(!back.contains("toda la sesión"), "{back}");
    }

    // Scenario: La cabecera lo dice sin color
    #[test]
    fn the_session_list_marks_the_session_that_runs_with_no_questions() {
        let mut live = LiveData::new();
        live.apply(Update::Sessions(vec![
            SessionRow {
                id: "s-quiet".into(),
                ..session(SessionState::Active, Some(AutonomyMode::Semi))
            },
            SessionRow {
                id: "s-loose".into(),
                ..session(SessionState::Active, Some(AutonomyMode::Full))
            },
            SessionRow {
                id: "s-over".into(),
                ..session(SessionState::Ended, Some(AutonomyMode::Full))
            },
        ]));
        let state = ShellState::new();
        for (present, mark) in [
            (default_present(), "△ sin preguntas"),
            (ascii_no_color(), r"/!\ sin preguntas"),
        ] {
            let listed = rows(&state, &live, &ctx(present), 100, 24);
            let row_of = |id: &str| {
                listed
                    .iter()
                    .find(|row| row.contains(id))
                    .unwrap_or_else(|| panic!("a row for {id}: {listed:#?}"))
                    .clone()
            };
            let loose = row_of("s-loose");
            assert!(loose.contains(mark), "symbol and word in its row: {loose}");
            // Before the id, so a narrow terminal clips something else first.
            assert!(
                loose.find(mark) < loose.find("s-loose"),
                "the mark comes before the id: {loose}"
            );
            assert!(!row_of("s-quiet").contains("sin preguntas"));
            assert!(
                !row_of("s-over").contains("sin preguntas"),
                "a session that is over grants nothing"
            );
        }
    }

    // Scenario: Enter cancela
    #[test]
    fn the_autonomy_list_offers_no_questions_apart_and_the_way_out_first() {
        let mut live = LiveData::new();
        live.apply(Update::Sessions(vec![session(SessionState::Active, None)]));
        let spanish = ctx(default_present());

        // Last, after a line that sets it apart, with the mark that says it
        // opens something and what it does in words.
        let list = autonomy_list(4, None, &live, &spanish);
        let lines: Vec<&str> = list.lines().collect();
        assert_eq!(
            lines.len(),
            8,
            "four modes, a line, the mode, a gap, the keys"
        );
        assert!(lines[1].contains("según tus reglas (ahora)"), "{list}");
        assert!(lines[4].chars().all(|c| c == '-'), "a line apart: {list}");
        assert_eq!(
            lines[5],
            "▸ △ Sin preguntas… - Concede todo salvo lo que denegaste por escrito. Pide \
             confirmación"
        );
        let english = ShellCtx {
            lang: Lang::En,
            ..ctx(ascii_no_color())
        };
        assert_eq!(
            autonomy_list(0, None, &live, &english)
                .lines()
                .nth(5)
                .unwrap(),
            r"  /!\ No questions... - Grants everything but what you denied in writing. Asks you to confirm"
        );

        // While the mode is in force, the way out is first and names the mode
        // it goes back to; the mode itself says it is the one in force.
        live.apply(Update::Sessions(vec![session(
            SessionState::Active,
            Some(AutonomyMode::Full),
        )]));
        let leaving = autonomy_list(0, Some(Some(AutonomyMode::Semi)), &live, &spanish);
        let lines: Vec<&str> = leaving.lines().collect();
        assert_eq!(
            lines[0],
            "▸ Volver a «edita sola» - sale de sin preguntas ahora, sin confirmar"
        );
        assert!(lines[6].contains("Sin preguntas… (ahora)"), "{leaving}");
        assert!(
            !lines[1..5].iter().any(|line| line.contains("(ahora)")),
            "no other mode is the one in force: {leaving}"
        );
        assert!(
            autonomy_list(0, Some(None), &live, &english).starts_with(
                "> Back to \"by your rules\" - leaves no questions now, with nothing to confirm"
            ),
            "back to the rules alone has a name too"
        );

        // On the smallest terminal the whole list is on screen, keys included.
        let mut state = in_the_detail();
        state.reduce(crate::shell::keymap::Action::Local('m'));
        state.offer_back(Some(AutonomyMode::Semi));
        let frame = rows(&state, &live, &spanish, 80, 24).join("\n");
        for shown in ["Volver a «edita sola»", "Sin preguntas…", "Enter cambia"] {
            assert!(frame.contains(shown), "`{shown}` on screen:\n{frame}");
        }
    }

    // Scenario: Enter cancela
    #[test]
    fn the_warning_says_what_will_happen_what_stays_and_opens_on_cancel() {
        let mut live = LiveData::new();
        live.apply(Update::Sessions(vec![session(SessionState::Active, None)]));
        live.apply(Update::Governing(crate::shell::live::Governing {
            session_id: "s-1".into(),
            until: None,
            returns_to: None,
            facts: full::Facts {
                denies: Some(2),
                restore: full::RestorePoint::None,
            },
        }));
        let spanish = ctx(default_present());

        let warning = full_warning(AutonomyUntil::Turn, false, &live, &spanish);
        let lines: Vec<&str> = warning.lines().collect();
        assert_eq!(
            lines[0],
            "El agente ejecutará comandos, usará la red y cambiará archivos dentro y fuera de \
             este proyecto sin pedirte permiso."
        );
        assert_eq!(
            &lines[2..9],
            [
                "Lo que sigue igual:",
                "- Lo que denegaste por escrito sigue denegado (2 reglas).",
                "- Las reglas y la configuración de Meltemi siguen pidiéndote permiso.",
                "- Cada llamada queda en el registro de la sesión.",
                "- Esta sesión no tiene punto de restauración. Lo que el agente borre no se podrá \
                 deshacer desde Meltemi.",
                "- Si el agente te pregunta algo, te seguirá esperando.",
                "- Sigue concediendo aunque cierres la ventana.",
            ]
        );
        // The turn is the reach proposed, and the focus is on Cancel.
        assert_eq!(
            &lines[10..13],
            [
                "Hasta cuándo:",
                "(x) Hasta que termine este turno",
                "( ) Toda la sesión"
            ]
        );
        assert_eq!(lines[14], "▸ [Cancelar]     [Activar sin preguntas]");

        // The other reach and the other option, each said by a mark.
        let armed = full_warning(AutonomyUntil::Session, true, &live, &spanish);
        assert!(armed.contains("( ) Hasta que termine este turno\n(x) Toda la sesión"));
        assert!(
            armed.contains("  [Cancelar]   ▸ [Activar sin preguntas]"),
            "{armed}"
        );

        // What nobody read is left unsaid: no count, and no restore point.
        live.governing.clear();
        let unread = full_warning(AutonomyUntil::Turn, false, &live, &spanish);
        assert!(unread.contains("- Lo que denegaste por escrito sigue denegado.\n"));
        assert!(!unread.contains("restauración"), "{unread}");

        // A restore point says when it was taken.
        live.pulse.now = pulse::epoch_secs("2026-12-21T11:00:00Z");
        live.apply(Update::Governing(crate::shell::live::Governing {
            session_id: "s-1".into(),
            until: None,
            returns_to: None,
            facts: full::Facts {
                denies: Some(0),
                restore: full::RestorePoint::At("2026-12-21T10:42:00Z".into()),
            },
        }));
        let english = ShellCtx {
            lang: Lang::En,
            ..ctx(ascii_no_color())
        };
        let restorable = full_warning(AutonomyUntil::Turn, false, &live, &english);
        assert!(restorable.contains("- You have no deny rules."));
        assert!(
            restorable.contains(
                "- Restore point of 10:42 UTC: it undoes what changes inside the project, not \
                 what leaves it."
            ),
            "{restorable}"
        );
        assert!(
            restorable.contains("> [Cancel]     [Turn on no questions]"),
            "{restorable}"
        );
    }

    // Scenario: Enter cancela
    #[test]
    fn the_whole_warning_fits_the_smallest_terminal_with_its_options_on_screen() {
        let mut live = LiveData::new();
        live.apply(Update::Sessions(vec![session(SessionState::Active, None)]));
        live.apply(Update::Governing(crate::shell::live::Governing {
            session_id: "s-1".into(),
            until: None,
            returns_to: None,
            facts: full::Facts {
                denies: Some(12),
                restore: full::RestorePoint::At("2026-12-19T10:42:00Z".into()),
            },
        }));
        let mut state = in_the_detail();
        state.reduce(crate::shell::keymap::Action::Local('m'));
        for _ in 0..8 {
            state.reduce(crate::shell::keymap::Action::Move(
                crate::shell::keymap::Direction::Down,
            ));
        }
        state.reduce(crate::shell::keymap::Action::DrillIn);
        assert!(matches!(
            state.top_overlay(),
            Some(Overlay::FullWarning { armed: false, .. })
        ));

        for lang in [Lang::Es, Lang::En] {
            for present in [default_present(), ascii_no_color()] {
                let ctx = ShellCtx {
                    lang,
                    ..ctx(present)
                };
                let frame = rows(&state, &live, &ctx, 80, 24).join("\n");
                for said in [
                    text(Msg::FullAskTitle, lang),
                    text(Msg::FullAskSame, lang),
                    text(Msg::FullAskQuestions, lang),
                    text(Msg::FullAskWindow, lang),
                    text(Msg::FullUntilTurn, lang),
                    text(Msg::FullUntilSession, lang),
                ] {
                    assert!(frame.contains(said), "`{said}` on screen:\n{frame}");
                }
                // The keys are on screen, however the line wraps: Enter never
                // turns the mode on, and what does is said.
                let keys = text(Msg::FullAskHint, lang);
                for said in keys.split_whitespace() {
                    assert!(frame.contains(said), "`{said}` of the keys:\n{frame}");
                }
                assert!(
                    keys.contains("Enter") && keys.contains("Esc") && keys.contains("| y "),
                    "{keys}"
                );
                // The options are the line that must not be lost: Cancel has
                // the focus, and the other names the mode.
                let options = format!(
                    "{} [{}]     [{}]",
                    glyphs::FOCUS.text(&present),
                    text(Msg::FullAskCancel, lang),
                    text(Msg::FullAskConfirm, lang)
                );
                assert!(frame.contains(&options), "`{options}` on screen:\n{frame}");
            }
        }
    }

    // Scenario: El shell dice que la sesión espera
    #[test]
    fn a_waiting_session_is_declared_with_symbol_and_word_and_stays_directable() {
        // Symbol AND word, never colour alone — and a symbol of its own rather
        // than one borrowed from a state that means something else.
        let (glyph, word) = session_state_label(SessionState::WaitingInstruction, Lang::Es);
        assert_eq!(word, "esperando-instruccion");
        let (working, _) = session_state_label(SessionState::Active, Lang::Es);
        let (permission, _) = session_state_label(SessionState::WaitingPermission, Lang::Es);
        let (ended, _) = session_state_label(SessionState::Ended, Lang::Es);
        for (other, name) in [
            (working, "active"),
            (permission, "waiting-permission"),
            (ended, "ended"),
        ] {
            assert_ne!(
                glyph.unicode, other.unicode,
                "waiting borrows no glyph from `{name}`: a shared symbol is a state the reader cannot tell apart"
            );
        }
        // Both languages, because the word is the accessible half of the pair.
        let (_, en) = session_state_label(SessionState::WaitingInstruction, Lang::En);
        assert_eq!(en, "waiting-instruction");

        // Directable like an active one: an instruction queues as the next turn,
        // and nothing is resumed. What is NOT offered is interrupting — there is
        // no turn to stop.
        let waiting = SessionRow {
            started_at: String::new(),
            ended_at: None,
            mode: None,
            model: None,
            id: "s-1".into(),
            agent: "mock".into(),
            state: SessionState::WaitingInstruction,
            project_root: "/repo".into(),
            resumable: false,
            agent_id: None,
            profile: None,
            profile_label: None,
            title: None,
        };
        assert!(!waiting.is_historical(), "alive, not history");
        assert!(waiting.accepts_instruction(), "and it takes an instruction");
        assert!(!waiting.is_working(), "but nothing is running in it");
        assert_eq!(
            direction_prospect(Some(&waiting), false),
            Msg::DirectWillQueue
        );
        assert_eq!(
            direction_prospect(Some(&waiting), true),
            Msg::DirectWillQueue,
            "asking to interrupt a session with no turn still queues, and says so"
        );
    }

    fn ctx(present: Presentation) -> ShellCtx {
        ShellCtx {
            present,
            lang: Lang::Es,
            project: false,
            via: None,
        }
    }

    // Scenario: El cromo de la TUI nombra la vía
    #[test]
    fn the_header_names_the_via_when_the_daemon_is_on_another_machine() {
        let mut live = LiveData::new();
        live.apply(Update::Conn(ConnState::Connected {
            version: "0.1.1".into(),
            uptime_s: 12,
            sessions: 2,
        }));
        let state = ShellState::new();

        // Talking to this machine: no via, because "here" is not worth a
        // segment.
        let here = draw(
            &state,
            &live,
            &ctx(Presentation::resolve(&PresentationEnv::default())),
            120,
            24,
        );
        assert!(here.contains("daemon 0.1.1"), "{here}");
        assert!(!here.contains("vía"), "nothing invented for a local socket");

        // Talking to another: the via is named.
        let mut elsewhere = ctx(Presentation::resolve(&PresentationEnv::default()));
        elsewhere.via = meltemi_client::exec::shown("exec:ssh my-pc meltemi bridge");
        let shown = draw(&state, &live, &elsewhere, 120, 24);
        assert!(
            shown.contains("vía ssh my-pc"),
            "the header says which machine's fleet this is: {shown}"
        );
        // And the daemon's own facts are still there: the via is added, not
        // substituted.
        assert!(shown.contains("daemon 0.1.1"), "{shown}");
    }

    // Scenario: La paleta muestra el diagnóstico, también sin daemon
    #[test]
    fn the_diagnosis_reads_under_the_catalog_even_with_no_daemon() {
        use meltemi_client::doctor::{self, ConfigState, DirState, Local, ToolState};
        let local = Local {
            client_version: "0.2.0".into(),
            endpoint: "/run/meltemid.sock".into(),
            data_dir: ("/d".into(), DirState::Writable),
            config_dir: ("/c".into(), DirState::Absent),
            config: ConfigState::Absent,
            git: ToolState::Found("git version 2.45.0".into()),
            ssh: ToolState::Missing,
            sshd: None,
            daemon_log: None,
        };
        let unreachable = doctor::Daemon {
            reached: false,
            detail: Some("connection refused".into()),
            ..doctor::Daemon::default()
        };
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::SwitchView(4));
        let mut live = LiveData::new();
        live.apply(Update::Doctor(doctor::compose(&local, &unreachable)));
        for (unicode, failing) in [(true, "✕ falla"), (false, "x falla")] {
            let ctx = ctx(Presentation {
                unicode,
                ..default_present()
            });
            let shown = draw(&state, &live, &ctx, 160, 48);
            assert!(shown.contains("Diagnóstico"), "{shown}");
            assert!(
                shown.contains(failing) && shown.contains("nada responde en"),
                "the daemon row fails with its symbol and its word, in the surface's language: {shown}"
            );
            assert!(
                shown.contains("meltemi status"),
                "and says what to do: {shown}"
            );
        }
    }

    fn draw(state: &ShellState, live: &LiveData, ctx: &ShellCtx, w: u16, h: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal.draw(|f| render(f, state, live, ctx)).unwrap();
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect()
    }

    /// The catalog view, with a linked mesh of three machines read into it.
    fn with_identity(answer: meltemi_proto::IdentityStatusResult) -> (ShellState, LiveData) {
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::SwitchView(4));
        let mut live = LiveData::new();
        live.apply(Update::Fleet(FleetSnapshot {
            registry_version: "1".into(),
            rows: Vec::new(),
        }));
        live.apply(Update::Identity(answer));
        (state, live)
    }

    fn linked_mesh() -> meltemi_proto::IdentityStatusResult {
        use meltemi_proto::{IdentityStatusResult, MeshMachine, MeshPresence};
        IdentityStatusResult {
            available: true,
            reason: None,
            remedy: None,
            user: Some("guillmar@mock.example".into()),
            provider: Some("https://headscale.askenaz.dev".into()),
            this: Some("mi-pc".into()),
            machines: vec![
                MeshMachine {
                    name: "mi-pc".into(),
                    presence: MeshPresence::Online,
                    system: Some("windows".into()),
                    last_seen: None,
                    this_machine: true,
                },
                MeshMachine {
                    name: "la-torre".into(),
                    presence: MeshPresence::Offline,
                    system: Some("linux".into()),
                    last_seen: Some("2026-09-30T18:21:05Z".into()),
                    this_machine: false,
                },
            ],
        }
    }

    fn machines_of(active: Option<&str>) -> crate::shell::live::MachinesSnapshot {
        use crate::shell::live::{MachineRow, MachinesSnapshot};
        MachinesSnapshot {
            rows: vec![
                MachineRow {
                    name: "esta".into(),
                    configured: "local".into(),
                    via: None,
                    active: active == Some("esta"),
                },
                MachineRow {
                    name: "la-torre".into(),
                    configured: "exec:ssh la-torre meltemi bridge".into(),
                    via: Some("ssh la-torre".into()),
                    active: active == Some("la-torre"),
                },
            ],
            active: active.map(str::to_string),
            diagnostics: Vec::new(),
        }
    }

    // Scenario: Máquinas desde la paleta
    #[test]
    fn the_terminal_lists_the_machines_and_marks_the_one_it_is_on() {
        let ctx = ctx(default_present());
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::SwitchView(4));
        let mut live = LiveData::new();
        live.apply(Update::Fleet(FleetSnapshot {
            registry_version: "1".into(),
            rows: Vec::new(),
        }));
        live.apply(Update::Machines(machines_of(Some("esta"))));
        let shown = draw(&state, &live, &ctx, 160, 40);

        assert!(shown.contains("Máquinas"), "{shown}");
        assert!(shown.contains("esta"), "{shown}");
        assert!(shown.contains("la-torre"), "{shown}");
        // Marked with a glyph AND a word, like every other state here.
        assert!(shown.contains("aquí"), "the one in use says so: {shown}");
        assert!(shown.contains(crate::shell::glyphs::OK.unicode), "{shown}");
        assert!(
            shown.contains(crate::shell::glyphs::ABSENT.unicode),
            "and the ones that are not: {shown}"
        );
        // The way in, not the whole command.
        assert!(shown.contains("ssh la-torre"), "{shown}");
        assert!(
            !shown.contains("meltemi bridge"),
            "the command is not what a person reads at a glance: {shown}"
        );
    }

    #[test]
    fn a_connection_that_is_none_of_the_machines_is_said_rather_than_left_blank() {
        let ctx = ctx(default_present());
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::SwitchView(4));
        let mut live = LiveData::new();
        live.apply(Update::Fleet(FleetSnapshot {
            registry_version: "1".into(),
            rows: Vec::new(),
        }));
        live.apply(Update::Machines(machines_of(None)));
        let shown = draw(&state, &live, &ctx, 160, 40);
        assert!(shown.contains("ninguna de ellas"), "{shown}");
    }

    // Scenario: Identidad desde la paleta
    #[test]
    fn the_terminal_shows_who_i_am_and_presence_in_a_symbol_and_a_word() {
        let ctx = ctx(default_present());
        let (state, live) = with_identity(linked_mesh());
        let shown = draw(&state, &live, &ctx, 160, 40);

        assert!(shown.contains("guillmar@mock.example"), "{shown}");
        assert!(
            shown.contains("headscale.askenaz.dev"),
            "whose mesh: {shown}"
        );
        assert!(shown.contains("mi-pc"), "{shown}");
        assert!(shown.contains("la-torre"), "{shown}");
        assert!(
            shown.contains("este equipo"),
            "this machine marked: {shown}"
        );
        // Presence as a SYMBOL and a WORD, never either alone: a terminal with no
        // Unicode still says it, and so does a reader who cannot tell ● from ○.
        assert!(shown.contains("en línea"), "{shown}");
        assert!(shown.contains("fuera de línea"), "{shown}");
        assert!(
            shown.contains(crate::shell::glyphs::ONLINE.unicode),
            "the filled symbol: {shown}"
        );
        assert!(
            shown.contains(crate::shell::glyphs::OFFLINE.unicode),
            "the hollow symbol: {shown}"
        );
        assert!(shown.contains("visto 2026-09-30"), "{shown}");
        // Nobody may read this block as a Meltemi account, so it says whose it is.
        assert!(
            shown.contains("Meltemi la lee, no la guarda"),
            "whose identity this is: {shown}"
        );
    }

    #[test]
    fn without_unicode_presence_is_still_a_symbol_and_a_word() {
        // The ASCII twin carries the same meaning: `*` and `o` beside the words.
        let ctx = ctx(Presentation {
            unicode: false,
            ..default_present()
        });
        let (state, live) = with_identity(linked_mesh());
        let shown = draw(&state, &live, &ctx, 160, 40);
        assert!(
            !shown.contains(crate::shell::glyphs::ONLINE.unicode),
            "no Unicode may leak into an ASCII terminal: {shown}"
        );
        assert!(
            shown.contains("en línea") && shown.contains("fuera de línea"),
            "{shown}"
        );
    }

    // Scenario: Sin cliente de malla, el terminal dice el remedio
    #[test]
    fn without_a_mesh_client_the_terminal_says_the_remedy_and_stays_put() {
        use meltemi_proto::{IdentityStatusResult, IdentityUnavailable};
        let ctx = ctx(default_present());
        let remedy = "install your mesh client or set [identity] command to its path";
        let (state, live) = with_identity(IdentityStatusResult {
            available: false,
            reason: Some(IdentityUnavailable::ClientMissing),
            remedy: Some(remedy.into()),
            user: None,
            provider: None,
            this: None,
            machines: Vec::new(),
        });
        let before = state.view();
        let shown = draw(&state, &live, &ctx, 160, 40);

        // The diagnosis in the surface's language, and the daemon's remedy as it
        // is — English, because the daemon's strings are English by §11.
        assert!(
            shown.contains("no se encontró tu cliente de malla"),
            "{shown}"
        );
        assert!(shown.contains("[identity] command"), "the remedy: {shown}");
        // And the refusal does not move the user anywhere.
        assert_eq!(state.view(), before, "a refusal is not a navigation");
        // Nothing of the available shape is shown for an answer that has none.
        assert!(!shown.contains("este equipo"), "{shown}");
    }

    // Scenario: El terminal muestra el harness con su origen
    #[test]
    fn the_terminal_shows_each_piece_with_the_layer_it_came_from() {
        use meltemi_proto::{
            HarnessEffectiveResult, HarnessLayer, HarnessOrigin, HarnessRule, HarnessUnknownAgent,
        };

        let answer = HarnessEffectiveResult {
            rules: vec![
                // Governs, and it covers the same rule from a broader layer.
                HarnessRule {
                    name: "no-console-log".into(),
                    origin: HarnessOrigin {
                        layer: HarnessLayer::ProjectAgent,
                        agent: Some("claude".into()),
                        path: "/repo/.meltemi/harness/agents/claude/rules/no-console-log/RULE.md"
                            .into(),
                    },
                    front_matter: Vec::new(),
                    problems: Vec::new(),
                    shadowed: vec![HarnessOrigin {
                        layer: HarnessLayer::User,
                        agent: None,
                        path: "/home/u/.config/meltemi/harness/rules/no-console-log/RULE.md".into(),
                    }],
                },
                // Read, but unusable: it says why instead of vanishing.
                HarnessRule {
                    name: "no-any-cast".into(),
                    origin: HarnessOrigin {
                        layer: HarnessLayer::Project,
                        agent: None,
                        path: "/repo/.meltemi/harness/rules/no-any-cast/RULE.md".into(),
                    },
                    front_matter: Vec::new(),
                    problems: vec!["el nombre no coincide con su directorio".into()],
                    shadowed: Vec::new(),
                },
            ],
            unknown_agents: vec![HarnessUnknownAgent {
                id: "claudius".into(),
                path: "/repo/.meltemi/harness/agents/claudius".into(),
            }],
        };

        let ctx = ctx(default_present());
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::SwitchView(4));
        let mut live = LiveData::new();
        live.apply(Update::Fleet(FleetSnapshot {
            registry_version: "1".into(),
            rows: Vec::new(),
        }));
        live.apply(Update::Harness(crate::shell::live::HarnessSnapshot {
            agent: Some("claude".into()),
            scoped_to_project: true,
            answer,
        }));
        let shown = draw(&state, &live, &ctx, 160, 40);

        // Every piece, with the layer it came from.
        assert!(
            shown.contains("no-console-log"),
            "the governing rule: {shown}"
        );
        assert!(
            shown.contains("proyecto por agente"),
            "the layer it came from: {shown}"
        );
        // What does NOT govern, and why — the question people arrive with.
        assert!(
            shown.contains("pisa a la de") && shown.contains("global"),
            "the covered layer: {shown}"
        );
        assert!(
            shown.contains("no aplica") && shown.contains("no coincide"),
            "the unusable rule with its diagnostic: {shown}"
        );
        assert!(
            shown.contains("claudius"),
            "an id the catalog does not know: {shown}"
        );
        // Read only: this surface writes nothing.
        assert!(
            shown.contains("solo lectura"),
            "the read-only note: {shown}"
        );
    }

    // Scenario: El terminal muestra el harness con su origen
    #[test]
    fn the_terminal_says_the_reading_was_global_when_no_project_took_part() {
        let ctx = ctx(default_present());
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::SwitchView(4));
        let mut live = LiveData::new();
        live.apply(Update::Fleet(FleetSnapshot {
            registry_version: "1".into(),
            rows: Vec::new(),
        }));
        live.apply(Update::Harness(crate::shell::live::HarnessSnapshot {
            agent: None,
            scoped_to_project: false,
            answer: meltemi_proto::HarnessEffectiveResult::default(),
        }));
        let shown = draw(&state, &live, &ctx, 160, 24);
        assert!(
            shown.contains("solo tu harness global"),
            "an empty reading without a project is global, not empty: {shown}"
        );
    }

    fn default_present() -> Presentation {
        Presentation::resolve(&PresentationEnv {
            lang: Some("es.UTF-8".into()),
            ..Default::default()
        })
    }

    /// Two projects, three sessions, two subscriptions of the same agent.
    fn two_project_live() -> LiveData {
        let mut live = LiveData::new();
        live.apply(Update::Projects(vec![
            ProjectRow {
                root: "/repos/alpha".into(),
                exists: true,
                sessions_total: 2,
                active_sessions: 1,
            },
            ProjectRow {
                root: "/repos/beta".into(),
                exists: false,
                sessions_total: 1,
                active_sessions: 0,
            },
        ]));
        live.apply(Update::Sessions(vec![
            SessionRow {
                started_at: String::new(),
                ended_at: None,
                mode: None,
                model: None,
                id: "s1".into(),
                agent: "claude".into(),
                state: SessionState::Active,
                project_root: "/repos/alpha".into(),
                resumable: false,
                agent_id: Some("claude-code".into()),
                profile: Some("work".into()),
                profile_label: None,
                title: None,
            },
            SessionRow {
                started_at: String::new(),
                ended_at: None,
                mode: None,
                model: None,
                id: "s2".into(),
                agent: "claude".into(),
                state: SessionState::Ended,
                project_root: "/repos/alpha/.meltemi/worktrees/x-1-1-claude".into(),
                resumable: true,
                agent_id: Some("claude-code".into()),
                profile: Some("personal".into()),
                profile_label: None,
                title: None,
            },
            SessionRow {
                started_at: String::new(),
                ended_at: None,
                mode: None,
                model: None,
                id: "s3".into(),
                agent: "codex".into(),
                state: SessionState::Ended,
                project_root: "/repos/beta".into(),
                resumable: false,
                agent_id: Some("codex-cli".into()),
                profile: None,
                profile_label: None,
                title: None,
            },
        ]));
        live
    }

    // Scenario: La lista de sesiones muestra el título
    #[test]
    fn the_session_list_shows_the_title_and_keeps_its_columns_without_one() {
        let mut live = two_project_live();
        let mut rows = live.sessions.clone();
        rows[0].title = Some("Corregir el login del portal".into());
        let untitled = rows[1].clone();
        assert!(untitled.title.is_none(), "the second row names nothing");
        live.apply(Update::Sessions(rows));

        let out = draw(&ShellState::new(), &live, &ctx(default_present()), 120, 24);
        assert!(
            out.contains("Corregir el login del portal"),
            "a named session says what it is about:\n{out}"
        );
        // The row that has no title keeps everything it showed before, in the
        // same order: the title is a tail, not a column that shifts the rest.
        // Read the row as the span from its id to the next session's.
        let id_at = out.find(&untitled.id).expect("the untitled row is listed");
        let row = out[id_at..].split("s3").next().expect("the row's span");
        assert!(
            row.contains(untitled.agent_label()),
            "the agent still follows the id: {row}"
        );
        assert!(
            !row.contains("Corregir"),
            "and a session with no title gains nothing: {row}"
        );
    }

    #[test]
    fn sessions_group_by_project_with_agent_and_subscription() {
        // Scenario: Sesiones agrupadas por proyecto
        let live = two_project_live();
        let out = draw(&ShellState::new(), &live, &ctx(default_present()), 100, 24);
        assert!(out.contains("alpha"), "the project group header is shown");
        assert!(out.contains("beta"), "every project with sessions is shown");
        assert!(out.contains("claude-code"), "agent identity per row");
        // The two subscriptions of the same agent stay distinguishable.
        assert!(out.contains("work") && out.contains("personal"));
        // The worktree session groups under its repository, not as its own node.
        assert!(!out.contains("worktrees"), "no phantom project node");
        // An absent root is marked, never dropped.
        assert!(out.contains("ausente"));
    }

    // Scenario: Cubetas dentro del proyecto en el terminal
    // Scenario: El cursor no se entera de las cubetas
    #[test]
    fn the_terminal_groups_a_project_by_what_its_sessions_ask_of_you() {
        use crate::shell::buckets::{BUCKET_ORDER, Bucket};

        let mut live = LiveData::new();
        live.apply(Update::Projects(vec![ProjectRow {
            root: "/repos/alpha".into(),
            exists: true,
            sessions_total: 4,
            active_sessions: 3,
        }]));
        let row = |id: &str, state: SessionState| SessionRow {
            started_at: String::new(),
            ended_at: None,
            mode: None,
            model: None,
            id: id.into(),
            agent: "claude".into(),
            state,
            project_root: "/repos/alpha".into(),
            resumable: false,
            agent_id: Some("claude-code".into()),
            profile: None,
            profile_label: None,
            title: None,
        };
        // Deliberately out of signal order in the listing: the view is what
        // orders them, not the order the daemon happened to answer in.
        live.apply(Update::Sessions(vec![
            row("s-ended", SessionState::Ended),
            row("s-active", SessionState::Active),
            row("s-idle", SessionState::WaitingInstruction),
            row("s-perm", SessionState::WaitingPermission),
        ]));

        let out = draw(&ShellState::new(), &live, &ctx(default_present()), 110, 30);
        // Every bucket, with its word and its count.
        for bucket in BUCKET_ORDER {
            let word = bucket.word(Lang::Es);
            assert!(out.contains(word), "the bucket `{word}` is headed: {out}");
        }
        assert!(
            out.contains("(1)"),
            "and each header carries how many it holds: {out}"
        );
        // In signal order: a decision first, what is over last. Read inside the
        // view's frame: the header above it now says how many sessions work,
        // in the working bucket's own word (senales-de-vida D5).
        let view = &out[out.find('┌').expect("the view is framed")..];
        let at = |needle: &str| {
            view.find(needle)
                .unwrap_or_else(|| panic!("{needle}: {out}"))
        };
        assert!(
            at(Bucket::Decision.word(Lang::Es)) < at(Bucket::Instruction.word(Lang::Es))
                && at(Bucket::Instruction.word(Lang::Es)) < at(Bucket::Working.word(Lang::Es))
                && at(Bucket::Working.word(Lang::Es)) < at(Bucket::Stopped.word(Lang::Es)),
            "the four headers stand in signal order: {out}"
        );
        // The row ordering follows its header.
        assert!(at("s-perm") < at("s-idle") && at("s-idle") < at("s-active"));
        assert!(at("s-active") < at("s-ended"));

        // The cursor is a flat index over the listing and did not learn about
        // any of this: it still selects the row the daemon answered first.
        assert_eq!(live.selected, 0, "the selection model is untouched");
        assert!(
            out.contains(&format!(
                "{} ",
                crate::shell::glyphs::FOCUS.text(&default_present())
            )),
            "and the focus marker is still drawn on it: {out}"
        );
    }

    // Scenario: Cubetas dentro del proyecto en el terminal
    #[test]
    fn an_empty_bucket_gets_no_header_in_the_terminal_either() {
        use crate::shell::buckets::Bucket;
        let mut live = LiveData::new();
        live.apply(Update::Projects(vec![ProjectRow {
            root: "/repos/alpha".into(),
            exists: true,
            sessions_total: 1,
            active_sessions: 1,
        }]));
        live.apply(Update::Sessions(vec![SessionRow {
            started_at: String::new(),
            ended_at: None,
            mode: None,
            model: None,
            id: "s1".into(),
            agent: "claude".into(),
            state: SessionState::Active,
            project_root: "/repos/alpha".into(),
            resumable: false,
            agent_id: Some("claude-code".into()),
            profile: None,
            profile_label: None,
            title: None,
        }]));
        let out = draw(&ShellState::new(), &live, &ctx(default_present()), 110, 24);
        assert!(out.contains(Bucket::Working.word(Lang::Es)), "OUT: {out}");
        for empty in [Bucket::Decision, Bucket::Instruction, Bucket::Stopped] {
            assert!(
                !out.contains(empty.word(Lang::Es)),
                "an empty bucket draws no header: {}",
                empty.word(Lang::Es)
            );
        }
    }

    /// A board with three lanes: one committed, one that ran and produced
    /// nothing, and one nobody ever dispatched.
    fn race_live() -> LiveData {
        let mut live = LiveData::new();
        live.apply(Update::Race(crate::shell::live::RaceBoard {
            change: "dark-mode".into(),
            task: "1.1".into(),
            base_rev: "a".repeat(40),
            lanes: vec![
                crate::shell::live::RaceLane {
                    agent: "work".into(),
                    path: "/repo/.meltemi/worktrees/dark-mode/1-1-work".into(),
                    changed_files: 1,
                    diff: "diff --git a/x b/x
+one
"
                    .into(),
                    source: Some("profile".into()),
                    profile: Some("work".into()),
                    level: Some(2),
                    session_id: Some("s-1".into()),
                    committed: Some(true),
                    sha: Some("b".repeat(40)),
                    base_rev: Some("a".repeat(40)),
                },
                // A lane that ran and produced nothing: dispatched, not
                // committed — a different fact from "nobody ran it".
                crate::shell::live::RaceLane {
                    agent: "idle".into(),
                    path: "/repo/.meltemi/worktrees/dark-mode/1-1-idle".into(),
                    changed_files: 0,
                    diff: String::new(),
                    source: Some("catalog".into()),
                    profile: None,
                    level: Some(1),
                    session_id: Some("s-2".into()),
                    committed: Some(false),
                    sha: None,
                    base_rev: Some("a".repeat(40)),
                },
                crate::shell::live::RaceLane {
                    agent: "spare".into(),
                    path: "/repo/.meltemi/worktrees/dark-mode/1-1-spare".into(),
                    changed_files: 0,
                    diff: String::new(),
                    ..Default::default()
                },
            ],
            selected: 0,
        }));
        live
    }

    /// The shell drilled into that board.
    fn race_state() -> ShellState {
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::OpenPalette);
        for c in "race dark-mode 1.1".chars() {
            state.reduce(crate::shell::keymap::Action::InsertChar(c));
        }
        state.reduce(crate::shell::keymap::Action::Submit);
        state
    }

    #[test]
    fn the_race_board_shows_every_lane_with_its_provenance_and_state() {
        // Scenario: El verbo de carrera abre el tablero
        let out = draw(
            &race_state(),
            &race_live(),
            &ctx(default_present()),
            120,
            30,
        );
        assert!(out.contains("dark-mode") && out.contains("1.1"), "{out}");
        assert!(
            out.contains("3 calle(s)"),
            "every lane is on the board: {out}"
        );
        // Both lanes, and the dispatched one's provenance as the daemon gave it.
        assert!(out.contains("work") && out.contains("spare"), "{out}");
        assert!(out.contains("profile") && out.contains("L2"), "{out}");
        // A lane nobody dispatched says so instead of showing a blank that
        // could pass for a value.
        assert!(out.contains("sin registro"), "unrecorded is a word: {out}");
        // Commit state is a word, and the committed lane names its sha.
        assert!(
            out.contains("comiteada") && out.contains("bbbbbbbbbbbb"),
            "{out}"
        );
    }

    #[test]
    fn the_race_board_degrades_to_ascii_without_losing_meaning() {
        // Scenario: El tablero degrada a ASCII sin perder significado
        let ascii = Presentation::resolve(&PresentationEnv {
            ascii_flag: true,
            no_color: Some("1".into()),
            ..Default::default()
        });
        let out = draw(&race_state(), &race_live(), &ctx(ascii), 120, 30);
        // The words survive: every state is readable without a glyph at all.
        assert!(
            out.contains("comiteada") && out.contains("sin commit") && out.contains("sin registro"),
            "each state keeps its word: {out}"
        );
        // And the glyphs are their ASCII twins, never the Unicode ones.
        for unicode in ["▸", "●", "○"] {
            assert!(
                !out.contains(unicode),
                "`{unicode}` must not survive ASCII presentation: {out}"
            );
        }
        assert!(
            out.contains('*') || out.contains('o'),
            "twins are drawn: {out}"
        );
    }

    #[test]
    fn the_race_board_caps_a_long_diff_and_says_how_much_is_left() {
        let mut live = race_live();
        if let Some(board) = live.race.as_mut() {
            board.lanes[0].diff = (0..200)
                .map(|i| format!("+line {i}"))
                .collect::<Vec<_>>()
                .join(
                    "
",
                );
        }
        let out = draw(&race_state(), &live, &ctx(default_present()), 120, 400);
        assert!(
            out.contains("+line 0") && !out.contains("+line 199"),
            "the diff is capped rather than unbounded: {out}"
        );
        assert!(out.contains("..."), "and says there is more: {out}");
    }

    #[test]
    fn the_grouped_sessions_view_survives_ascii_and_no_color() {
        // Scenario: Suscripción legible sin color ni Unicode
        let live = two_project_live();
        let ascii = Presentation::resolve(&PresentationEnv {
            ascii_flag: true,
            no_color: Some("1".into()),
            ..Default::default()
        });
        let out = draw(&ShellState::new(), &live, &ctx(ascii), 100, 24);
        assert!(out.contains("alpha") && out.contains("claude-code"));
        for forbidden in ['▾', '▸', '▶', '●', '│'] {
            assert!(
                !out.contains(forbidden),
                "ASCII must not contain {forbidden:?}"
            );
        }
    }

    #[test]
    fn the_filter_narrows_by_project_and_by_subscription() {
        // Scenario: Filtro por proyecto reduce a un grupo
        let live = two_project_live();
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::Filter);
        for c in "beta".chars() {
            state.reduce(crate::shell::keymap::Action::InsertChar(c));
        }
        let out = draw(&state, &live, &ctx(default_present()), 100, 24);
        assert!(out.contains("beta"), "the matching project stays");
        assert!(
            !out.contains("claude-code"),
            "the other project is filtered out"
        );

        // The same filter reaches a subscription name.
        let mut by_profile = ShellState::new();
        by_profile.reduce(crate::shell::keymap::Action::Filter);
        for c in "personal".chars() {
            by_profile.reduce(crate::shell::keymap::Action::InsertChar(c));
        }
        let out = draw(&by_profile, &live, &ctx(default_present()), 100, 24);
        assert!(out.contains("personal"));
        assert!(!out.contains("codex-cli"), "beta has no such subscription");
    }

    #[test]
    fn a_session_shows_its_configuration_by_its_name() {
        // Scenario: La lista trae el nombre vigente
        // Scenario: Una configuración que ya no existe deja el identificador
        let mut live = two_project_live();
        // `trabajo` is called «Cliente A» today; `personal` no longer exists,
        // so the daemon sent no name for it.
        let mut rows = live.sessions.clone();
        rows[0].profile = Some("trabajo".into());
        rows[0].profile_label = Some("Cliente A".into());
        live.apply(Update::Sessions(rows));
        let out = draw(&ShellState::new(), &live, &ctx(default_present()), 110, 24);
        assert!(
            out.contains("[Cliente A]"),
            "the name of today is shown: {out}"
        );
        assert!(
            !out.contains("[work]"),
            "not the identifier beside it: {out}"
        );
        assert!(
            out.contains("[personal]"),
            "a configuration that is gone leaves its identifier: {out}"
        );
        assert_eq!(live.sessions[0].configuration(), Some("Cliente A"));
        assert_eq!(live.sessions[1].configuration(), Some("personal"));

        // The filter finds it by its name and by its identifier alike.
        for typed in ["cliente", "trabajo"] {
            let mut state = ShellState::new();
            state.reduce(crate::shell::keymap::Action::Filter);
            for c in typed.chars() {
                state.reduce(crate::shell::keymap::Action::InsertChar(c));
            }
            let out = draw(&state, &live, &ctx(default_present()), 110, 24);
            assert!(out.contains("[Cliente A]"), "`{typed}` finds it: {out}");
            assert!(
                !out.contains("[personal]"),
                "`{typed}` finds only it: {out}"
            );
        }

        // A lane of the race names its configuration from the catalog, once it
        // has been read, and by its identifier until then.
        assert_eq!(config_name(&live, "trabajo"), "trabajo");
        live.apply(Update::Fleet(FleetSnapshot {
            registry_version: "v".into(),
            rows: vec![fleet_config(
                "trabajo",
                "Cliente A",
                "claude-code",
                meltemi_proto::FleetProfileOrigin::Managed,
            )],
        }));
        assert_eq!(config_name(&live, "trabajo"), "Cliente A");
        assert_eq!(config_name(&live, "antigua"), "antigua");
    }

    #[test]
    fn the_project_scope_from_the_palette_narrows_the_groups() {
        // Scenario: Ámbito de proyecto conmutado desde la paleta
        let live = two_project_live();
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::OpenPalette);
        for c in "projects beta".chars() {
            state.reduce(crate::shell::keymap::Action::InsertChar(c));
        }
        let effect = state.reduce(crate::shell::keymap::Action::Submit);
        assert_eq!(effect, Some(crate::shell::state::Effect::RefreshProjects));
        let out = draw(&state, &live, &ctx(default_present()), 100, 24);
        assert!(out.contains("beta"));
        assert!(!out.contains("alpha"), "the scope hides the other project");
    }

    #[test]
    fn the_project_view_renders_the_registry_with_presence_and_counters() {
        // Scenario: Alta y baja de proyecto tecleando la ruta
        let live = two_project_live();
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::SwitchView(2));
        let out = draw(&state, &live, &ctx(default_present()), 100, 24);
        assert!(out.contains("Registro de proyectos"), "{out}");
        assert!(out.contains("/repos/alpha") && out.contains("/repos/beta"));
        // A root that vanished stays listed and says so: hiding it would be the
        // surface deciding what the registry holds.
        assert!(out.contains("presente") && out.contains("ausente"), "{out}");
        // And the two verbs that change it are named where the list is.
        assert!(out.contains("register") && out.contains("forget"), "{out}");
    }

    #[test]
    fn the_registry_survives_ascii_and_no_color() {
        // Scenario: Suscripción legible sin color ni Unicode
        let live = two_project_live();
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::SwitchView(2));
        let ascii = Presentation::resolve(&PresentationEnv {
            ascii_flag: true,
            no_color: Some("1".into()),
            ..Default::default()
        });
        let out = draw(&state, &live, &ctx(ascii), 100, 24);
        assert!(
            out.contains("presente") && out.contains("ausente"),
            "presence is a word, not a color: {out}"
        );
        for forbidden in ['●', '○', '│'] {
            assert!(
                !out.contains(forbidden),
                "ASCII must not contain {forbidden:?}"
            );
        }
    }

    #[test]
    fn the_forget_field_says_what_it_will_not_do() {
        // Scenario: Baja desde la TUI no toca el disco
        let live = two_project_live();
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::OpenPalette);
        for c in "projects forget".chars() {
            state.reduce(crate::shell::keymap::Action::InsertChar(c));
        }
        state.reduce(crate::shell::keymap::Action::Submit);
        let out = draw(&state, &live, &ctx(default_present()), 100, 24);
        assert!(
            out.contains("no se borró nada"),
            "the field states the limit of the verb before it runs: {out}"
        );
    }

    #[test]
    fn the_drill_in_says_what_directing_would_do_before_anything_is_typed() {
        // Scenario: Instrucción dirigida desde el drill-in
        // The three states are told apart where the user decides, not after the
        // instruction has already gone out.
        let live = two_project_live();
        let mut drilled = ShellState::new();
        drilled.reduce(crate::shell::keymap::Action::DrillIn);

        // s1 is live: an instruction becomes its next turn.
        let out = draw(&drilled, &live, &ctx(default_present()), 100, 24);
        assert!(out.contains("encolar"), "a live session queues it: {out}");

        // s2 ended and is resumable: directing resumes it.
        let mut resumable = live.clone();
        resumable.selected = 1;
        let out = draw(&drilled, &resumable, &ctx(default_present()), 100, 24);
        assert!(out.contains("reanudar"), "a resumable one resumes: {out}");

        // s3 ended and cannot be resumed: there is no send to offer, and the
        // view says so with what to do instead.
        let mut finished = live.clone();
        finished.selected = 2;
        let out = draw(&drilled, &finished, &ctx(default_present()), 100, 24);
        assert!(
            out.contains("no admite reanuda"),
            "a spent session says so: {out}"
        );
    }

    #[test]
    fn the_instruction_field_names_the_session_and_its_prospect() {
        let live = two_project_live();
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::OpenPalette);
        for c in "direct".chars() {
            state.reduce(crate::shell::keymap::Action::InsertChar(c));
        }
        state.reduce(crate::shell::keymap::Action::Submit);
        let out = draw(&state, &live, &ctx(default_present()), 100, 24);
        assert!(out.contains("s1"), "the field names its target: {out}");
        assert!(out.contains("encolar"), "and what will become of it: {out}");
    }

    #[test]
    fn the_capture_field_shows_the_identifier_before_anything_is_created() {
        // Scenario: El identificador se ve antes de confirmar
        use crate::shell::live::LinkPreview;
        let typed = "claude-code Cuenta del trabajo";
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::OpenPalette);
        for c in "link".chars() {
            state.reduce(crate::shell::keymap::Action::InsertChar(c));
        }
        state.reduce(crate::shell::keymap::Action::Submit);
        for c in typed.chars() {
            state.reduce(crate::shell::keymap::Action::InsertChar(c));
        }
        let mut live = connected();
        // Before the daemon answers the field says nothing about it.
        let out = draw(&state, &live, &ctx(default_present()), 100, 24);
        assert!(
            out.contains("Nueva configuración") && out.contains(typed),
            "{out}"
        );
        assert!(!out.contains("identificador:"), "{out}");

        // The answer about what the field says now is shown in the field.
        live.apply(Update::LinkPreview(LinkPreview {
            input: typed.into(),
            id: Some("cuenta-del-trabajo".into()),
            reuses_folder: false,
        }));
        let out = draw(&state, &live, &ctx(default_present()), 100, 24);
        assert!(out.contains("identificador: cuenta-del-trabajo"), "{out}");
        assert!(!out.contains("se reutiliza"), "{out}");
        let english = ShellCtx {
            lang: Lang::En,
            ..ctx(default_present())
        };
        let out = draw(&state, &live, &english, 100, 24);
        assert!(
            out.contains("New configuration") && out.contains("identifier: cuenta-del-trabajo"),
            "{out}"
        );

        // A folder left by an earlier configuration is said before Enter.
        live.apply(Update::LinkPreview(LinkPreview {
            input: typed.into(),
            id: Some("cuenta-del-trabajo".into()),
            reuses_folder: true,
        }));
        let out = draw(&state, &live, &ctx(default_present()), 100, 24);
        assert!(out.contains("se reutiliza"), "{out}");

        // One more letter: the answer is about another name, and is not shown.
        state.reduce(crate::shell::keymap::Action::InsertChar('s'));
        let out = draw(&state, &live, &ctx(default_present()), 100, 24);
        assert!(
            !out.contains("identificador:"),
            "a stale answer is not shown: {out}"
        );
        // A name the daemon refuses leaves the identifier unsaid, not an error.
        live.apply(Update::LinkPreview(LinkPreview {
            input: format!("{typed}s"),
            id: None,
            reuses_folder: false,
        }));
        let out = draw(&state, &live, &ctx(default_present()), 100, 24);
        assert!(!out.contains("identificador:"), "{out}");

        // Renaming says what it does not change, before it is done.
        let mut renaming = ShellState::new();
        renaming.reduce(crate::shell::keymap::Action::OpenPalette);
        for c in "rename".chars() {
            renaming.reduce(crate::shell::keymap::Action::InsertChar(c));
        }
        renaming.reduce(crate::shell::keymap::Action::Submit);
        let out = draw(&renaming, &live, &ctx(default_present()), 100, 24);
        assert!(
            out.contains("Cambiar el nombre de una configuración")
                && out.contains("el identificador y la carpeta no cambian"),
            "{out}"
        );
    }

    #[test]
    fn permission_indicator_always_shows_count_and_word() {
        let mut live = LiveData::new();
        live.apply(Update::Pending(3));
        let out = draw(&ShellState::new(), &live, &ctx(default_present()), 80, 24);
        assert!(out.contains('3') && out.contains("esperando"));
    }

    #[test]
    fn ascii_render_has_no_unicode_glyphs_or_box_drawing() {
        let ascii = Presentation::resolve(&PresentationEnv {
            ascii_flag: true,
            ..Default::default()
        });
        let mut live = LiveData::new();
        live.apply(Update::Sessions(vec![SessionRow {
            started_at: String::new(),
            ended_at: None,
            mode: None,
            model: None,
            id: "s1".into(),
            agent: "mock".into(),
            state: SessionState::Active,
            project_root: "/repo".into(),
            resumable: false,
            agent_id: None,
            profile: None,
            profile_label: None,
            title: None,
        }]));
        let out = draw(&ShellState::new(), &live, &ctx(ascii), 80, 24);
        for forbidden in ['…', '▸', '·', '›', '┌', '│', '●', '▶'] {
            assert!(
                !out.contains(forbidden),
                "ASCII render must not contain {forbidden:?}"
            );
        }
        assert!(out.contains('+') && out.contains('|'));
    }

    /// The capture's fixture: two projects, a session waiting on a decision,
    /// one working and one ended, and one permission pending.
    fn sessions_with_a_pending_permission() -> LiveData {
        let mut live = LiveData::new();
        live.apply(Update::Conn(ConnState::Connected {
            version: "0.1.0".into(),
            uptime_s: 1_845,
            sessions: 1,
        }));
        live.apply(Update::Pending(1));
        live.apply(Update::Projects(vec![
            ProjectRow {
                root: "/fixtures/harbour".into(),
                exists: true,
                sessions_total: 2,
                active_sessions: 1,
            },
            ProjectRow {
                root: "/fixtures/lighthouse".into(),
                exists: true,
                sessions_total: 1,
                active_sessions: 0,
            },
        ]));
        let row = |id: &str, state: meltemi_proto::SessionState, root: &str| SessionRow {
            started_at: String::new(),
            ended_at: None,
            mode: None,
            model: None,
            id: id.into(),
            agent: "mock-agent".into(),
            state,
            project_root: root.into(),
            resumable: false,
            agent_id: Some("mock-agent".into()),
            profile: Some("work".into()),
            profile_label: None,
            title: None,
        };
        live.apply(Update::Sessions(vec![
            row(
                "3f9c1a20",
                meltemi_proto::SessionState::Active,
                "/fixtures/harbour",
            ),
            row(
                "7b21e4d8",
                meltemi_proto::SessionState::WaitingPermission,
                "/fixtures/harbour",
            ),
            row(
                "c04ab7f1",
                meltemi_proto::SessionState::Ended,
                "/fixtures/lighthouse",
            ),
        ]));
        live
    }

    /// The style of the first cell of `needle` in the drawn buffer.
    fn style_of(buffer: &ratatui::buffer::Buffer, needle: &str) -> (Color, Color, Modifier) {
        let width = buffer.area.width;
        for row in 0..buffer.area.height {
            let text: String = (0..width).map(|col| buffer[(col, row)].symbol()).collect();
            if let Some(at) = text.find(needle) {
                let col = text[..at].chars().count() as u16;
                let cell = &buffer[(col, row)];
                return (cell.fg, cell.bg, cell.modifier);
            }
        }
        panic!("{needle:?} is not drawn");
    }

    #[test]
    fn with_color_the_block_is_the_accent_and_headings_are_accent_text() {
        // Scenario: Énfasis con color.
        let live = sessions_with_a_pending_permission();
        let present = Presentation::resolve(&PresentationEnv {
            lang: Some("en_US.UTF-8".into()),
            colorterm: Some("truecolor".into()),
            ..Default::default()
        });
        let ctx = ShellCtx {
            present,
            lang: Lang::En,
            project: true,
            via: None,
        };
        let mut terminal = Terminal::new(TestBackend::new(96, 24)).unwrap();
        terminal
            .draw(|f| render(f, &ShellState::new(), &live, &ctx))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let accent = Color::Rgb(37, 99, 235);

        let (fg, bg, modifier) = style_of(buffer, "permissions waiting");
        assert_eq!(bg, accent, "the banner is a block in the accent");
        assert_eq!(fg, Color::White);
        assert!(modifier.contains(Modifier::BOLD));
        assert!(!modifier.contains(Modifier::REVERSED));

        let (_, bg, _) = style_of(buffer, "3f9c1a20");
        assert_eq!(bg, accent, "the selected row is a block in the accent");

        let (fg, bg, modifier) = style_of(buffer, "harbour (2)");
        assert_eq!(fg, accent, "a group header is accent text");
        assert_eq!(bg, Color::Reset, "a group header paints no background");
        assert!(modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn without_truecolor_the_accent_is_the_nearest_of_the_palette() {
        // Scenario: El acento según el terminal.
        let live = sessions_with_a_pending_permission();
        let present = Presentation::resolve(&PresentationEnv {
            lang: Some("en_US.UTF-8".into()),
            ..Default::default()
        });
        let ctx = ShellCtx {
            present,
            lang: Lang::En,
            project: true,
            via: None,
        };
        let mut terminal = Terminal::new(TestBackend::new(96, 24)).unwrap();
        terminal
            .draw(|f| render(f, &ShellState::new(), &live, &ctx))
            .unwrap();
        let (_, bg, _) = style_of(terminal.backend().buffer(), "permissions waiting");
        assert_eq!(bg, Color::Indexed(27));
    }

    #[test]
    fn no_color_render_emits_no_colored_cells() {
        let mono = Presentation::resolve(&PresentationEnv {
            no_color: Some("1".into()),
            lang: Some("en_US.UTF-8".into()),
            ..Default::default()
        });
        let mut s = ShellState::new();
        s.reduce(crate::shell::keymap::Action::Back); // quit confirmation
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        let live = LiveData::new();
        terminal.draw(|f| render(f, &s, &live, &ctx(mono))).unwrap();
        for cell in terminal.backend().buffer().content() {
            assert_eq!(cell.fg, Color::Reset);
            assert_eq!(cell.bg, Color::Reset);
        }
    }

    #[test]
    fn empty_sessions_show_a_launchpad_not_a_mute_table() {
        // Scenario: Launchpad en lugar de tabla vacía.
        let live = LiveData::new(); // connected-less but not unreachable
        let mut connected = live;
        connected.apply(Update::Conn(ConnState::Connected {
            version: "0.1.0".into(),
            uptime_s: 1,
            sessions: 0,
        }));
        let out = draw(
            &ShellState::new(),
            &connected,
            &ctx(default_present()),
            80,
            24,
        );
        assert!(
            out.contains("sin sesiones"),
            "empty Sessions must teach the next step"
        );
        assert!(out.contains("Flota"));
    }

    fn fleet_row(id: &str, level: u8, detected: bool, configured: bool) -> FleetRow {
        FleetRow {
            id: id.into(),
            name: format!("Agent {id}"),
            level,
            verified_level: None,
            verified_version: None,
            detected,
            binary_path: detected.then(|| format!("/bin/{id}")),
            configured,
            custom: false,
            profile: false,
            origin: None,
            underlying_agent: None,
            install_state: None,
            layers: Vec::new(),
            remedy: None,
            legal_note: None,
        }
    }

    /// A configuration of `under`, as the catalog lists it.
    fn fleet_config(
        id: &str,
        name: &str,
        under: &str,
        origin: meltemi_proto::FleetProfileOrigin,
    ) -> FleetRow {
        FleetRow {
            name: name.into(),
            profile: true,
            origin: Some(origin),
            underlying_agent: Some(under.into()),
            ..fleet_row(id, 2, true, false)
        }
    }

    /// An agent of the catalog in a given install state, with its remedy.
    fn fleet_agent(id: &str, name: &str, state: meltemi_proto::FleetInstallState) -> FleetRow {
        let ready = state == meltemi_proto::FleetInstallState::Ready;
        FleetRow {
            name: name.into(),
            install_state: Some(state),
            remedy: (!ready).then(|| format!("install {id} and refresh")),
            ..fleet_row(id, 2, ready, false)
        }
    }

    /// Two installed agents with their configurations, eight that are not
    /// installed and one configuration whose agent the catalog does not know:
    /// the fleet of the design's own example (Pantallas 7).
    fn tree_fleet() -> LiveData {
        use meltemi_proto::{FleetInstallState as State, FleetProfileOrigin as Origin};
        let mut claude = fleet_agent("claude-code", "Claude Code", State::Ready);
        claude.configured = true;
        claude.verified_level = Some(2);
        claude.verified_version = Some("2.1.336".into());
        let mut rows = vec![
            claude,
            fleet_agent("codex-cli", "Codex CLI", State::AdapterMissing),
        ];
        for name in [
            "Gemini CLI",
            "GitHub Copilot CLI",
            "Cursor CLI",
            "OpenCode",
            "Aider",
            "Kiro CLI",
            "Goose",
            "Amp",
        ] {
            let id = name.to_lowercase().replace(' ', "-");
            rows.push(fleet_agent(&id, name, State::NotDetected));
        }
        rows.push(fleet_config(
            "trabajo",
            "Trabajo",
            "claude-code",
            Origin::Managed,
        ));
        rows.push(fleet_config(
            "equipo-b",
            "equipo-b",
            "claude-code",
            Origin::User,
        ));
        rows.push(fleet_config(
            "fantasma",
            "fantasma",
            "un-agente",
            Origin::User,
        ));
        let mut live = connected();
        live.apply(Update::Fleet(FleetSnapshot {
            registry_version: "2026-10-28".into(),
            rows,
        }));
        live
    }

    /// The screen as its rows of text, without the frame of the body and
    /// right-trimmed.
    fn screen(state: &ShellState, live: &LiveData, ctx: &ShellCtx, w: u16, h: u16) -> Vec<String> {
        let cells: Vec<char> = draw(state, live, ctx, w, h).chars().collect();
        cells
            .chunks(w as usize)
            .map(|row| {
                let text: String = row.iter().collect();
                let text = text.trim_end();
                let text = text.strip_suffix(['│', '|']).unwrap_or(text);
                let text = text.strip_prefix(['│', '|']).unwrap_or(text);
                text.trim_end().to_string()
            })
            .collect()
    }

    /// The row of the screen that holds `needle`.
    fn row_with<'a>(screen: &'a [String], needle: &str) -> &'a str {
        screen
            .iter()
            .find(|row| row.contains(needle))
            .unwrap_or_else(|| panic!("no row holds `{needle}`:\n{}", screen.join("\n")))
    }

    fn connected() -> LiveData {
        let mut live = LiveData::new();
        live.apply(Update::Conn(ConnState::Connected {
            version: "0.1.0".into(),
            uptime_s: 1,
            sessions: 0,
        }));
        live
    }

    fn fleet_view() -> ShellState {
        let mut s = ShellState::new();
        s.reduce(crate::shell::keymap::Action::SwitchView(4));
        s
    }

    #[test]
    fn fleet_without_data_yet_shows_the_loading_line() {
        let out = draw(&fleet_view(), &connected(), &ctx(default_present()), 80, 24);
        assert!(out.contains("consultando la flota"));
    }

    #[test]
    fn the_fleet_reads_as_a_tree_with_each_configuration_under_its_agent() {
        // Scenario: Las configuraciones se leen bajo su agente
        let live = tree_fleet();
        let out = screen(&fleet_view(), &live, &ctx(default_present()), 110, 30);
        assert!(
            row_with(&out, "registro 2026-10-28").contains("2 agentes instalados, 8 sin instalar"),
            "the header counts what is installed and what is not"
        );
        // The agent: glyph and word, its level as a label with what it was
        // verified with, and the marker of the project's agent.
        let claude = row_with(&out, "Claude Code");
        for said in [
            "●",
            "claude-code",
            "L2 adaptador",
            "verif L2 2.1.336",
            "listo",
            "agente de este proyecto",
        ] {
            assert!(claude.contains(said), "`{said}` is not in: {claude}");
        }
        // Under it, the default first and then its own by name, each on a
        // branch, with the identifier when it differs from the name.
        let at = out
            .iter()
            .position(|row| row.contains("Claude Code"))
            .unwrap();
        let under: Vec<&str> = out[at + 1..at + 4].iter().map(|row| row.trim()).collect();
        assert!(under[0].starts_with("├ Predeterminada") && under[0].ends_with("cuenta"));
        assert!(
            under[1].starts_with("├ equipo-b") && under[1].ends_with("escrita a mano"),
            "{}",
            under[1]
        );
        assert!(
            under[2].starts_with("└ Trabajo (trabajo)") && under[2].ends_with("cuenta"),
            "{}",
            under[2]
        );
        assert!(
            !under[1].contains("(equipo-b)"),
            "an identifier equal to the name is not said twice"
        );
        // The one the person has and has to fix stays in sight, with its
        // remedy, and has its default too.
        let codex = row_with(&out, "Codex CLI");
        assert!(
            codex.contains("▲")
                && codex.contains("falta el adaptador")
                && codex.contains("sin verificar"),
            "{codex}"
        );
        row_with(&out, "install codex-cli and refresh");
        let at = out
            .iter()
            .position(|row| row.contains("install codex-cli"))
            .unwrap();
        assert!(out[at + 1].trim().starts_with("└ Predeterminada"));
        // A configuration without a known agent is not dropped.
        row_with(&out, "sin agente en el catálogo (1)");
        assert!(
            row_with(&out, "fantasma").contains("apunta a un-agente, que no está en el catálogo")
        );

        // And the same tree in English.
        let english = ShellCtx {
            lang: Lang::En,
            ..ctx(default_present())
        };
        let out = screen(&fleet_view(), &live, &english, 110, 30);
        assert!(
            row_with(&out, "registry 2026-10-28").contains("2 agents installed, 8 not installed")
        );
        let claude = row_with(&out, "Claude Code");
        assert!(
            claude.contains("L2 adapter")
                && claude.contains("ready")
                && claude.contains("this project's agent"),
            "{claude}"
        );
        assert!(row_with(&out, "Default").trim().ends_with("account"));
        assert!(
            row_with(&out, "equipo-b")
                .trim()
                .ends_with("written by hand")
        );
        assert!(row_with(&out, "Codex CLI").contains("adapter missing"));
        row_with(&out, "no agent in the catalog (1)");
        assert!(
            row_with(&out, "fantasma").contains("points to un-agente, which is not in the catalog")
        );
    }

    #[test]
    fn what_is_not_installed_is_one_line_until_the_key_in_the_footer_unfolds_it() {
        // Scenario: Lo no instalado ocupa una línea hasta que se despliega
        let live = tree_fleet();
        let mut state = fleet_view();
        let out = screen(&state, &live, &ctx(default_present()), 110, 30);
        // One line: the count, as many names as fit, and the key.
        let line = row_with(&out, "sin instalar (8)");
        assert!(
            line.starts_with("○ sin instalar (8): Gemini CLI, GitHub Copilot CLI, Cursor CLI")
                && line.ends_with("[i] desplegar"),
            "{line}"
        );
        assert_eq!(
            out.iter().filter(|row| row.contains("Gemini CLI")).count(),
            1,
            "an agent that is not installed has no line of its own while folded"
        );
        assert!(
            !out.iter().any(|row| row.contains("install gemini-cli")),
            "nor its remedy"
        );
        // The footer announces the key, in the Fleet and only there, with the
        // word the line says and beside the keys every view has.
        let footer = out.last().unwrap();
        assert!(
            footer.contains("| b avisos | i desplegar | q salir"),
            "{footer}"
        );
        let elsewhere = screen(&ShellState::new(), &live, &ctx(default_present()), 110, 30);
        assert!(!elsewhere.last().unwrap().contains("desplegar"));
        // In eighty columns too, in both languages: nothing is cut.
        for lang in [Lang::Es, Lang::En] {
            let narrow = ShellCtx {
                lang,
                ..ctx(default_present())
            };
            let out = screen(&state, &live, &narrow, 80, 30);
            let footer = out.last().unwrap();
            let (own, way_out) = match lang {
                Lang::Es => ("| i desplegar |", "q salir"),
                Lang::En => ("| i unfold |", "q quit"),
            };
            assert!(
                footer.contains(own) && footer.trim_end().ends_with(way_out),
                "{footer}"
            );
        }
        // A count of notices nobody looked at comes first: where the two do
        // not fit, the footer keeps the count and the way out, whole, and the
        // line of the group still names the key.
        let mut noticed = tree_fleet();
        noticed.apply(Update::Notice("instrucción encolada".into()));
        noticed.clock(1_000);
        noticed.clock(1_011);
        let out = screen(&state, &noticed, &ctx(default_present()), 80, 30);
        let footer = out.last().unwrap();
        assert!(
            footer.contains("b avisos (1 sin ver) | q salir") && !footer.contains("i desplegar"),
            "{footer}"
        );
        assert!(row_with(&out, "sin instalar (8)").ends_with("[i] desplegar"));
        let out = screen(&state, &noticed, &ctx(default_present()), 110, 30);
        assert!(
            out.last()
                .unwrap()
                .contains("b avisos (1 sin ver) | i desplegar | q salir"),
            "{}",
            out.last().unwrap()
        );

        // The key unfolds: each with its state and its remedy.
        state.reduce(crate::shell::keymap::Action::Local('i'));
        assert!(state.fleet_absent_open());
        let out = screen(&state, &live, &ctx(default_present()), 110, 40);
        assert!(row_with(&out, "sin instalar (8)").ends_with("[i] plegar"));
        for name in ["Gemini CLI", "GitHub Copilot CLI", "Amp"] {
            let row = row_with(&out, name);
            assert!(row.contains("○") && row.contains("sin instalar"), "{row}");
        }
        row_with(&out, "install gemini-cli and refresh");
        row_with(&out, "install amp and refresh");
        // And folds again.
        state.reduce(crate::shell::keymap::Action::Local('i'));
        assert!(!state.fleet_absent_open());

        // A narrow terminal cuts the names, never the count or the key.
        let narrow = screen(&fleet_view(), &live, &ctx(default_present()), 80, 30);
        let line = row_with(&narrow, "sin instalar (8)");
        assert!(
            line.contains('…') && line.ends_with("[i] desplegar"),
            "{line}"
        );

        // In English, the same.
        let english = ShellCtx {
            lang: Lang::En,
            ..ctx(default_present())
        };
        let out = screen(&fleet_view(), &live, &english, 110, 30);
        let line = row_with(&out, "not installed (8)");
        assert!(
            line.contains("Gemini CLI") && line.ends_with("[i] unfold"),
            "{line}"
        );
        assert!(
            out.last()
                .unwrap()
                .contains("| b notices | i unfold | q quit"),
            "{}",
            out.last().unwrap()
        );

        // The key is the Fleet's own: in another view it does nothing.
        let mut other = ShellState::new();
        other.reduce(crate::shell::keymap::Action::Local('i'));
        assert!(!other.fleet_absent_open());
    }

    #[test]
    fn fleet_table_names_the_version_a_level_was_verified_against() {
        // Scenario: El catálogo nombra la versión medida
        let mut live = connected();
        let mut measured = fleet_row("uno", 2, true, false);
        measured.verified_level = Some(2);
        measured.verified_version = Some("0.156.1".into());
        live.apply(Update::Fleet(FleetSnapshot {
            registry_version: "2026-09-24".into(),
            rows: vec![measured, fleet_row("dos", 1, true, false)],
        }));
        let out = draw(&fleet_view(), &live, &ctx(default_present()), 100, 24);
        assert!(out.contains("verif L2 0.156.1"), "{out}");
        assert!(out.contains("sin verificar"), "{out}");
    }

    #[test]
    fn fleet_with_zero_detected_keeps_the_catalog_and_the_byo_hint() {
        // Scenario: Cero detectados sigue enseñando el camino
        let mut live = connected();
        live.apply(Update::Fleet(FleetSnapshot {
            registry_version: "2026-07-09".into(),
            rows: vec![
                fleet_agent("uno", "Uno", meltemi_proto::FleetInstallState::NotDetected),
                fleet_agent("dos", "Dos", meltemi_proto::FleetInstallState::CliMissing),
            ],
        }));
        let out = screen(&fleet_view(), &live, &ctx(default_present()), 100, 24);
        // The entries are shown as not installed, UNFOLDED, without the key
        // having been pressed: each with its state and its remedy.
        let head = row_with(&out, "sin instalar (2)");
        assert!(
            !head.contains("desplegar") && !head.contains("plegar"),
            "with nothing installed there is nothing to fold: {head}"
        );
        assert!(row_with(&out, "Uno").contains("sin instalar"));
        assert!(row_with(&out, "Dos").contains("falta el CLI oficial"));
        row_with(&out, "install uno and refresh");
        // Beside the BYO-agent hint: never a mute screen.
        row_with(&out, "ningún agente instalado");
        assert!(
            out.iter().any(|row| row.contains("fleet.custom")),
            "the BYO-agent remediation hint survives"
        );
        assert!(
            row_with(&out, "registro 2026-07-09").contains("0 agentes instalados, 2 sin instalar")
        );
    }

    #[test]
    fn the_fleet_tree_reads_without_unicode() {
        // Scenario: El árbol se lee sin Unicode
        let ascii = Presentation::resolve(&PresentationEnv {
            ascii_flag: true,
            ..Default::default()
        });
        let live = tree_fleet();
        let mut state = fleet_view();
        state.reduce(crate::shell::keymap::Action::Local('i'));
        let out = screen(&state, &live, &ctx(ascii), 110, 40);
        for row in &out {
            for forbidden in ['●', '○', '▲', '›', '…', '├', '└', '┌', '│'] {
                assert!(
                    !row.contains(forbidden),
                    "ASCII fleet render must not contain {forbidden:?}: {row}"
                );
            }
        }
        // The branches are drawn with their ASCII twins, and each
        // configuration is still read under its agent.
        let at = out
            .iter()
            .position(|row| row.contains("Claude Code"))
            .unwrap();
        assert!(out[at].starts_with("* Claude Code"), "{}", out[at]);
        assert!(out[at + 1].trim_start().starts_with("|- Predeterminada"));
        assert!(out[at + 2].trim_start().starts_with("|- equipo-b"));
        assert!(out[at + 3].trim_start().starts_with("`- Trabajo (trabajo)"));
        // The states keep their words, which is where the meaning is.
        assert!(row_with(&out, "Codex CLI").starts_with("! Codex CLI"));
        assert!(row_with(&out, "Codex CLI").contains("falta el adaptador"));
        assert!(
            row_with(&out, "Gemini CLI")
                .trim_start()
                .starts_with("o Gemini CLI")
        );
        assert!(row_with(&out, "agente de este proyecto").contains("> agente de este proyecto"));
    }

    /// The row a frame shows on its alert line: the second one.
    fn alert_line(out: &str, width: usize) -> String {
        out.chars().skip(width).take(width).collect()
    }

    // Scenario: El aviso deja la línea de alerta
    #[test]
    fn a_notice_leaves_the_alert_line_when_its_life_ends() {
        let mut live = connected();
        live.apply(Update::Notice("instrucción encolada — s-1".into()));
        // The loop fixes the instant of each frame; ten seconds is the default.
        live.clock(1_000);
        let shown = draw(&ShellState::new(), &live, &ctx(default_present()), 80, 24);
        assert!(
            alert_line(&shown, 80).contains("instrucción encolada"),
            "the alert line shows the notice while its life lasts"
        );
        assert_eq!(live.alert_remaining(), Some(10));

        live.clock(1_009);
        let still = draw(&ShellState::new(), &live, &ctx(default_present()), 80, 24);
        assert!(alert_line(&still, 80).contains("instrucción encolada"));
        assert_eq!(
            live.alert_remaining(),
            Some(1),
            "one more wake-up, a second away"
        );

        live.clock(1_010);
        let gone = draw(&ShellState::new(), &live, &ctx(default_present()), 80, 24);
        assert!(
            !gone.contains("instrucción encolada"),
            "ten seconds after it arrived the alert line no longer shows it"
        );
        assert_eq!(
            live.alert_remaining(),
            None,
            "and the shell is at rest again"
        );
    }

    // Scenario: La lista conserva lo que se fue
    // Scenario: Vencimiento anunciado
    #[test]
    fn a_notice_that_left_the_alert_line_is_in_the_list_and_counted_in_the_footer() {
        let mut live = connected();
        live.apply(Update::Notice(
            "permiso vencido: denegado por plazo (sesión s-1, operación execute)".into(),
        ));
        live.clock(1_000);
        let labelled = draw(&ShellState::new(), &live, &ctx(default_present()), 80, 24);
        assert!(
            alert_line(&labelled, 80).contains("sesión s-1")
                && alert_line(&labelled, 80).contains("operación execute"),
            "the expiry is announced with its session and its operation"
        );

        live.clock(1_011);
        let state = ShellState::new();
        let after = draw(&state, &live, &ctx(default_present()), 80, 24);
        assert!(!alert_line(&after, 80).contains("permiso vencido"));
        // It was not discarded: the footer counts it as unseen, beside the key
        // that opens the list.
        let footer: String = after.chars().skip(80 * 23).collect();
        assert!(
            footer.contains("b avisos (1 sin ver)"),
            "the footer counts what nobody has looked at: {footer}"
        );

        // Opening the list shows it and makes it seen.
        let mut state = state;
        let effect = state.reduce(crate::shell::keymap::Action::Local('b'));
        assert_eq!(effect, Some(crate::shell::state::Effect::NoticesOpened));
        live.see_notices();
        let listed = draw(&state, &live, &ctx(default_present()), 80, 24);
        assert!(
            listed.contains("Avisos") && listed.contains("permiso vencido: denegado por plazo"),
            "the list keeps what left the alert line"
        );
        let footer: String = listed.chars().skip(80 * 23).collect();
        assert!(
            !footer.contains("sin ver"),
            "opening the list is seeing them: {footer}"
        );
    }

    // Scenario: Bandeja vaciada por vencimientos en ausencia
    #[test]
    fn a_tray_emptied_by_expiries_reads_zero_and_keeps_what_expired() {
        // Two requests wait while the person is in another view, Sessions.
        let mut live = connected();
        live.apply(Update::PermissionQueue(vec![
            pending("r1", "execute", false, false),
            pending("r2", "edit", false, false),
        ]));
        live.clock(1_000);
        let elsewhere = ShellState::new();
        let waiting = draw(&elsewhere, &live, &ctx(default_present()), 80, 24);
        let header: String = waiting.chars().take(80).collect();
        assert!(
            header.contains("2 esperando"),
            "the chrome counts what waits: {header}"
        );

        // Both expire: the daemon denies them, says so, and the queue it
        // reports is empty.
        for _ in 0..2 {
            live.apply(Update::Notice("permiso vencido: denegado por plazo".into()));
        }
        live.apply(Update::PermissionQueue(Vec::new()));
        live.clock(1_001);
        let emptied = draw(&elsewhere, &live, &ctx(default_present()), 80, 24);
        let header: String = emptied.chars().take(80).collect();
        assert!(
            header.contains("0 esperando"),
            "the chrome counter reflects zero pending: {header}"
        );
        assert!(
            alert_line(&emptied, 80).contains("permiso vencido: denegado por plazo"),
            "the expiry is said in the view the person was in"
        );

        // The alert line lets go of it when its life ends. The expiries are
        // kept: both in the list, counted in the footer until somebody looks.
        live.clock(1_020);
        let later = draw(&elsewhere, &live, &ctx(default_present()), 80, 24);
        assert!(!alert_line(&later, 80).contains("permiso vencido"));
        let footer: String = later.chars().skip(80 * 23).collect();
        assert!(
            footer.contains("b avisos (2 sin ver)"),
            "the expiries that happened are kept and counted: {footer}"
        );
        assert_eq!(
            live.notices
                .iter()
                .filter(|notice| notice.contains("permiso vencido"))
                .count(),
            2,
            "neither expiry was discarded"
        );
        // And the tray, when the person comes to it, says them under its
        // empty state.
        let tray = draw(&permissions_view(), &live, &ctx(default_present()), 80, 24);
        assert!(
            tray.contains("sin permisos pendientes")
                && tray.contains("permiso vencido: denegado por plazo"),
            "the emptied tray keeps the notice of what expired"
        );
    }

    #[test]
    fn a_higher_signal_still_shows_before_a_notice() {
        let mut live = connected();
        live.apply(Update::Notice("instrucción encolada".into()));
        live.apply(Update::Pending(2));
        live.clock(1_000);
        let out = draw(&ShellState::new(), &live, &ctx(default_present()), 80, 24);
        let line = alert_line(&out, 80);
        assert!(
            line.contains("permisos esperando") && !line.contains("instrucción encolada"),
            "what waits for a decision outranks a notice: {line}"
        );
    }

    #[test]
    fn the_list_of_notices_says_so_when_it_is_empty_and_speaks_english_too() {
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::Local('b'));
        let english = ShellCtx {
            lang: Lang::En,
            ..ctx(default_present())
        };
        let out = draw(&state, &connected(), &english, 80, 24);
        assert!(out.contains("Notices") && out.contains("No notices."));
    }

    #[test]
    fn unreachable_daemon_shows_the_card_on_sessions() {
        let mut live = LiveData::new();
        live.apply(Update::Conn(ConnState::Unreachable {
            detail: "socket ausente".into(),
        }));
        let out = draw(&ShellState::new(), &live, &ctx(default_present()), 80, 24);
        assert!(out.contains("inalcanzable"));
        assert!(out.contains("reconectando"));
    }

    #[test]
    fn below_minimum_size_shows_the_floor_with_critical_indicators() {
        // Scenario: Aviso de tamaño insuficiente; el contador crítico sobrevive.
        let mut live = LiveData::new();
        live.apply(Update::Pending(2));
        let out = draw(&ShellState::new(), &live, &ctx(default_present()), 40, 10);
        assert!(out.contains("80x24"), "the floor states the required size");
        assert!(out.contains('2'), "the pending count survives at the floor");
    }

    #[test]
    fn disconnect_banner_outranks_pending_in_the_alert() {
        // Scenario: Orden de prioridad
        // daemon caído por encima del permiso.
        let mut live = LiveData::new();
        live.apply(Update::Pending(5));
        live.apply(Update::Conn(ConnState::Unreachable {
            detail: "closed".into(),
        }));
        let out = draw(&ShellState::new(), &live, &ctx(default_present()), 80, 24);
        assert!(
            out.contains("reconectando"),
            "the disconnect banner outranks pending permissions"
        );
    }

    #[test]
    fn permission_banner_surfaces_from_any_view() {
        let mut live = LiveData::new();
        live.apply(Update::Conn(ConnState::Connected {
            version: "0.1.0".into(),
            uptime_s: 1,
            sessions: 0,
        }));
        live.apply(Update::Pending(4));
        let mut s = ShellState::new();
        s.reduce(crate::shell::keymap::Action::SwitchView(2)); // Project view
        let out = draw(&s, &live, &ctx(default_present()), 80, 24);
        assert!(
            out.contains("permisos esperando"),
            "pending permissions surface from any view"
        );
    }

    fn pending(request_id: &str, tool: &str, expired: bool, suggest: bool) -> PendingPermission {
        let rule = |scope, command: &str| PermissionRule {
            effect: PermissionRuleEffect::Allow,
            tool: Some(tool.into()),
            exact: false,
            command_prefix: Some(command.into()),
            path_prefix: None,
            scope,
        };
        PendingPermission {
            offers: if suggest {
                vec![
                    rule(PermissionRuleScope::Session, "cargo test"),
                    rule(PermissionRuleScope::Project, "cargo test"),
                ]
            } else {
                vec![]
            },
            no_rule: (!suggest).then_some(meltemi_proto::NoRuleReason::NoTarget),
            coordinator_session_id: None,
            request_id: request_id.into(),
            session_id: "sess-1".into(),
            tool: tool.into(),
            summary: format!("do {tool}"),
            options: vec![
                PermissionOption {
                    option_id: "allow".into(),
                    name: "Allow".into(),
                    kind: PermissionOptionKind::AllowOnce,
                },
                PermissionOption {
                    option_id: "reject".into(),
                    name: "Reject".into(),
                    kind: PermissionOptionKind::RejectOnce,
                },
            ],
            waiting_seconds: 5,
            expires_in_seconds: Some(if expired { -1 } else { 100 }),
            expired,
            ..PendingPermission::default()
        }
    }

    fn permissions_view() -> ShellState {
        let mut s = ShellState::new();
        s.reduce(crate::shell::keymap::Action::SwitchView(3));
        s
    }

    #[test]
    fn tray_lists_pending_with_state_word_timing_and_decide_hint() {
        // Scenario: Bandeja interactiva
        // lista con edad/plazo y decisión.
        let mut live = connected();
        live.apply(Update::PermissionQueue(vec![
            pending("perm-1", "execute", false, false),
            pending("perm-2", "edit", true, false),
        ]));
        let out = draw(&permissions_view(), &live, &ctx(default_present()), 80, 24);
        assert!(
            out.contains("esperando"),
            "a waiting request carries a word"
        );
        assert!(out.contains("vencido"), "an expired request stays visible");
        assert!(
            out.contains("execute") && out.contains("edit"),
            "tools listed"
        );
        assert!(out.contains("Enter aprueba"), "the decide hint is shown");
    }

    #[test]
    fn the_tray_shows_what_it_decides_and_what_each_key_allows() {
        // Scenario: La bandeja no propone la herramienta sola
        // Scenario: Sin regla posible se dice la razón
        let mut live = connected();
        let mut row = pending("perm-1", "edit", false, true);
        row.path = Some("notes/plan.md".into());
        row.governs = true;
        row.preview = Some(meltemi_proto::PermissionPreview {
            created: true,
            lines: vec!["+one".into()],
            omitted_lines: 4,
        });
        live.apply(Update::PermissionQueue(vec![row]));
        let out = draw(&permissions_view(), &live, &ctx(default_present()), 110, 24);
        for said in [
            "notes/plan.md",
            "+one",
            "4 líneas más",
            "cambia lo que el agente puede hacer",
            "s: permitir lo que empiece por `cargo test` en esta sesión",
            "r: permitir lo que empiece por `cargo test` en este proyecto",
        ] {
            assert!(out.contains(said), "{said} is not in:\n{out}");
        }

        live.apply(Update::PermissionQueue(vec![pending(
            "perm-1", "execute", false, false,
        )]));
        let out = draw(&permissions_view(), &live, &ctx(default_present()), 110, 24);
        assert!(
            out.contains("sin regla: no nombra ni comando ni archivo"),
            "{out}"
        );
        assert!(!out.contains("s: permitir"), "{out}");
    }

    #[test]
    fn tray_create_rule_confirm_names_the_proposed_rule() {
        // Scenario: Aprobar y crear regla
        // confirmar la regla propuesta.
        let mut live = connected();
        live.apply(Update::PermissionQueue(vec![pending(
            "perm-1", "execute", false, true,
        )]));
        let mut s = permissions_view();
        s.reduce(crate::shell::keymap::Action::Local('r')); // open the confirm
        let out = draw(&s, &live, &ctx(default_present()), 110, 24);
        assert!(out.contains("Crear regla"), "the confirm names the action");
        assert!(
            out.contains("cargo test") && out.contains(".meltemi/permissions.toml"),
            "the rule and its file are shown for confirmation:\n{out}"
        );
    }

    #[test]
    fn the_tray_marks_an_internal_tool_beside_its_name() {
        // Scenario: La bandeja marca la herramienta interna que espera
        let waiting = |request_id: &str, summary: &str, internal: bool| {
            let mut row = pending(request_id, "other", false, false);
            row.summary = summary.into();
            row.no_rule = Some(meltemi_proto::NoRuleReason::Manual);
            row.internal = internal;
            row
        };
        let mut live = connected();
        live.apply(Update::PermissionQueue(vec![
            waiting("perm-1", "ToolSearch", true),
            // One the daemon says nothing of, whatever it calls itself.
            waiting("perm-2", "internal", false),
        ]));

        let out = draw(&permissions_view(), &live, &ctx(default_present()), 110, 24);
        assert!(
            out.contains("esperando ◇ herramienta interna  other  ToolSearch  ["),
            "beside its name and before it, with a symbol and a word:\n{out}"
        );
        assert!(
            out.contains("esperando  other  internal  [")
                && out.matches("herramienta interna").count() == 1,
            "and only where the daemon says so:\n{out}"
        );
        assert!(
            out.contains("sin regla: la sesión lo pregunta todo"),
            "the selected one still says why no rule is offered:\n{out}"
        );

        // The ASCII twin, and the word still there.
        let ascii = Presentation::resolve(&PresentationEnv {
            ascii_flag: true,
            ..Default::default()
        });
        let out = draw(&permissions_view(), &live, &ctx(ascii), 110, 24);
        assert!(
            out.contains("esperando <> herramienta interna  other  ToolSearch  ["),
            "{out}"
        );
        assert!(!out.contains('◇'), "{out}");

        // And in English.
        let english = ShellCtx {
            lang: Lang::En,
            ..ctx(default_present())
        };
        let out = draw(&permissions_view(), &live, &english, 110, 24);
        assert!(
            out.contains("waiting ◇ internal tool  other  ToolSearch  ["),
            "{out}"
        );
    }

    #[test]
    fn the_tray_says_a_rule_of_the_project_waits_and_the_key_that_leads_to_it() {
        // Scenario: La bandeja dice que una regla espera
        let mut waits = pending("perm-1", "execute", false, false);
        waits.summary = "npm test".into();
        waits.waiting_rule = Some(meltemi_proto::PermissionRule {
            effect: meltemi_proto::PermissionRuleEffect::Allow,
            tool: Some("execute".into()),
            command_prefix: Some("npm test".into()),
            exact: false,
            path_prefix: None,
            scope: meltemi_proto::PermissionRuleScope::Project,
        });
        let mut other = pending("perm-2", "execute", false, false);
        other.summary = "make".into();
        let mut live = connected();
        live.apply(Update::PermissionQueue(vec![waits, other]));
        let out = draw(&permissions_view(), &live, &ctx(default_present()), 200, 30);
        assert!(
            out.contains("○ Una regla de este proyecto lo permitiría. No rige porque no la has aceptado en este equipo. · g revisa las reglas del proyecto"),
            "{out}"
        );
        assert_eq!(
            out.matches("Una regla de este proyecto").count(),
            1,
            "only where the daemon says so:\n{out}"
        );
        let english = ShellCtx {
            lang: Lang::En,
            ..ctx(default_present())
        };
        let out = draw(&permissions_view(), &live, &english, 200, 30);
        assert!(out.contains("g reviews the project's rules"), "{out}");
        // The ASCII twin.
        let ascii = Presentation::resolve(&PresentationEnv {
            ascii_flag: true,
            ..Default::default()
        });
        let out = draw(&permissions_view(), &live, &ctx(ascii), 200, 30);
        assert!(out.contains("    o Una regla de este proyecto"), "{out}");
    }

    #[test]
    fn a_title_cannot_write_the_trays_mark_for_itself() {
        // Scenario: La bandeja marca la herramienta interna que espera
        // Scenario: Un título no dibuja la marca de la bandeja
        //
        // The kind and the title are the agent's to write. The mark goes
        // before both, where neither reaches, and neither is drawn with the
        // mark's symbol: what a title writes of it is shown escaped.
        let posing = |title: &str, tool: &str| {
            let mut row = pending("perm-9", tool, false, false);
            row.summary = title.into();
            row
        };
        for (present, mark, shown) in [
            (default_present(), "◇", "\\u{25c7}"),
            (
                Presentation::resolve(&PresentationEnv {
                    ascii_flag: true,
                    ..Default::default()
                }),
                "<>",
                "\\u{3c}>",
            ),
        ] {
            let mut genuine = pending("perm-1", "other", false, false);
            genuine.summary = "ToolSearch".into();
            genuine.internal = true;
            let word = "herramienta interna";
            for forged in [
                posing(&format!("ToolSearch  {mark} {word}"), "other"),
                posing("ToolSearch", &format!("{mark} {word}  other")),
                posing(&format!("{mark} {word}  other  ToolSearch"), "x"),
            ] {
                let mut live = connected();
                live.apply(Update::PermissionQueue(vec![forged.clone()]));
                let out = draw(&permissions_view(), &live, &ctx(present), 130, 24);
                assert!(
                    !out.contains(&format!("esperando {mark} {word}")),
                    "{} / {}: the mark was drawn where the daemon puts it:\n{out}",
                    forged.tool,
                    forged.summary
                );
                assert!(
                    !out.contains(mark),
                    "{} / {}: the symbol was drawn from the agent's own words:\n{out}",
                    forged.tool,
                    forged.summary
                );
                assert!(out.contains(shown), "it is shown escaped:\n{out}");
            }
            let mut live = connected();
            live.apply(Update::PermissionQueue(vec![genuine]));
            let out = draw(&permissions_view(), &live, &ctx(present), 130, 24);
            assert!(
                out.contains(&format!("esperando {mark} {word}  other  ToolSearch  [")),
                "{out}"
            );
        }
    }

    #[test]
    fn tray_ascii_render_keeps_meaning_in_words() {
        let ascii = Presentation::resolve(&PresentationEnv {
            ascii_flag: true,
            ..Default::default()
        });
        let mut live = connected();
        live.apply(Update::PermissionQueue(vec![pending(
            "perm-1", "execute", false, false,
        )]));
        let out = draw(&permissions_view(), &live, &ctx(ascii), 80, 24);
        for forbidden in ['‖', '✕', '▸', '…', '│'] {
            assert!(
                !out.contains(forbidden),
                "ASCII tray must not contain {forbidden:?}"
            );
        }
        assert!(out.contains("esperando"), "meaning survives in words");
    }

    #[test]
    fn modified_diff_aligns_scenarios_by_name() {
        // Scenario: MODIFIED alineado por escenario.
        let before = vec!["opens".to_string(), "closes".to_string()];
        let after = vec!["opens".to_string(), "cancels".to_string()];
        let diff = align_scenarios(&before, &after);
        assert!(diff.contains(&(DiffMark::Kept, "opens".into())));
        assert!(diff.contains(&(DiffMark::Removed, "closes".into())));
        assert!(diff.contains(&(DiffMark::Added, "cancels".into())));
    }

    #[test]
    fn diff_render_is_legible_in_ascii_with_words_and_glyph_twins() {
        // Scenario: Legible sin color (ASCII twins + textual labels).
        let ascii = Presentation::resolve(&PresentationEnv {
            ascii_flag: true,
            ..Default::default()
        });
        let diff = align_scenarios(
            &["opens".into(), "closes".into()],
            &["opens".into(), "cancels".into()],
        );
        let lines = render_diff_lines(&diff, &ctx(ascii));
        let mut terminal = Terminal::new(TestBackend::new(60, 6)).unwrap();
        terminal
            .draw(|f| f.render_widget(Paragraph::new(lines), f.area()))
            .unwrap();
        let text: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(text.contains("añadido") && text.contains("retirado") && text.contains("igual"));
        for forbidden in ['›', '○', '●'] {
            assert!(
                !text.contains(forbidden),
                "ASCII diff must avoid {forbidden:?}"
            );
        }
    }

    #[test]
    fn onboarding_overlay_teaches_navigation_and_exit() {
        // Scenario: Primer uso enseña navegación y salida.
        let mut s = ShellState::new();
        s.show_onboarding();
        let out = draw(&s, &LiveData::new(), &ctx(default_present()), 80, 24);
        assert!(out.contains("Bienvenido"));
        assert!(
            out.contains("Esc"),
            "it teaches how to escape a capture context"
        );
        assert!(out.contains('q'), "it teaches how to quit");
    }

    #[test]
    fn palette_lists_the_capability_registry() {
        // Scenario: Capacidad sin vista dedicada alcanzable por la paleta.
        let mut s = ShellState::new();
        s.reduce(crate::shell::keymap::Action::OpenPalette);
        // The registry now spans every contract method (paridad D3): render
        // tall enough that the full list fits.
        let out = draw(&s, &LiveData::new(), &ctx(default_present()), 80, 48);
        assert!(out.contains("status"), "operational commands are listed");
        assert!(out.contains("archive"), "reserved SDD verbs are listed");
        assert!(
            out.contains("reservado"),
            "reserved verbs are announced, not errors"
        );
    }

    #[test]
    fn tray_timing_declares_the_deadline_free_wait() {
        // Scenario: Espera sin plazo declarada sin plazo (permission-rules).
        let es = super::tray_timing(42, None, false, Lang::Es);
        assert!(es.contains("esperando tu decisión"), "{es}");
        assert!(!es.contains("vence"), "no invented countdown: {es}");
        let en = super::tray_timing(42, None, false, Lang::En);
        assert!(en.contains("waiting for your decision"), "{en}");
        // A bounded entry keeps today's countdown.
        let bounded = super::tray_timing(5, Some(100), false, Lang::En);
        assert!(bounded.contains("expires in 100s"), "{bounded}");
    }

    // Scenario: El chrome nombra la compuerta que espera
    // Scenario: La compuerta cede antes que la conexión
    #[test]
    fn the_chrome_names_the_gate_and_gives_it_up_before_the_connection() {
        let mut live = LiveData::new();
        live.conn = ConnState::Connected {
            version: "0.1.1".into(),
            uptime_s: 3,
            sessions: 1,
        };
        live.pending_permissions = 2;
        live.gate = Some(crate::shell::live::GateRow {
            change: "barra-de-estado-agentica".into(),
            artifact: "specs".into(),
        });
        let state = ShellState::new();
        let ctx = ctx(Presentation::resolve(&PresentationEnv::default()));

        // Wide enough: the gate is named with the artifact that awaits.
        let wide = draw(&state, &live, &ctx, 120, 24);
        assert!(
            wide.contains("barra-de-estado-agentica") && wide.contains("specs"),
            "the chrome names the change and its artifact: {wide}"
        );

        // Narrow: the gate yields, and the two signals that never yield stay.
        let narrow = draw(&state, &live, &ctx, 80, 24);
        assert!(
            !narrow.contains("barra-de-estado-agentica"),
            "the gate is the first of the three to go: {narrow}"
        );
        assert!(
            narrow.contains("daemon") && narrow.contains('2'),
            "connection and pending decisions survive the squeeze: {narrow}"
        );
    }

    /// A session row with a known start, for the pulse's tests.
    fn timed(id: &str, state: SessionState) -> SessionRow {
        SessionRow {
            id: id.into(),
            agent: "mock".into(),
            state,
            project_root: "/repo".into(),
            resumable: false,
            agent_id: None,
            profile: None,
            profile_label: None,
            title: None,
            mode: None,
            model: None,
            started_at: "2026-09-26T10:00:00Z".into(),
            ended_at: None,
        }
    }

    /// The first row of a drawn screen: the header.
    fn header_of(out: &str, width: usize) -> String {
        out.chars().take(width).collect()
    }

    // Scenario: La cabecera late mientras una sesión trabaja
    #[test]
    fn the_header_beats_while_a_session_works_and_yields_first() {
        let mut live = LiveData::new();
        live.apply(Update::Sessions(vec![
            timed("a", SessionState::Active),
            timed("b", SessionState::Starting),
            timed("c", SessionState::WaitingInstruction),
        ]));
        live.pulse.frame = 3;
        let state = ShellState::new();

        // The spinner, how many work, and the word — in the braille cycle...
        let unicode = header_of(&draw(&state, &live, &ctx(default_present()), 120, 24), 120);
        assert!(
            unicode.contains("⠸ 2 trabajando"),
            "the header beats with the count and the word: {unicode}"
        );
        // ...and in the ASCII one, frame for frame its own.
        let ascii = ctx(Presentation::resolve(&PresentationEnv {
            ascii_flag: true,
            ..Default::default()
        }));
        let plain = header_of(&draw(&state, &live, &ascii, 120, 24), 120);
        assert!(
            plain.contains("/ 2 trabajando"),
            "the ASCII twin beats too: {plain}"
        );

        // Squeezed, it is the first to go: before the gate, and long before
        // the connection and the pending decisions.
        live.gate = Some(crate::shell::live::GateRow {
            change: "senales-de-vida".into(),
            artifact: "design".into(),
        });
        let narrow = header_of(&draw(&state, &live, &ctx(default_present()), 80, 24), 80);
        assert!(
            !narrow.contains("trabajando") && narrow.contains("senales-de-vida"),
            "the pulse yields before the gate: {narrow}"
        );

        // At rest it is gone: nothing works, nothing beats.
        live.gate = None;
        live.apply(Update::Sessions(vec![timed(
            "c",
            SessionState::WaitingInstruction,
        )]));
        let rest = header_of(&draw(&state, &live, &ctx(default_present()), 120, 24), 120);
        assert!(
            !rest.contains("trabajando"),
            "a shell at rest does not beat: {rest}"
        );
    }

    // Scenario: El detalle cuenta el tiempo de la sesión que trabaja
    #[test]
    fn the_detail_shows_the_time_of_a_working_session() {
        let mut state = ShellState::new();
        state.reduce(crate::shell::keymap::Action::SwitchView(1));
        state.reduce(crate::shell::keymap::Action::DrillIn);
        let ctx = ctx(default_present());

        let mut live = LiveData::new();
        live.apply(Update::Sessions(vec![timed("s-1", SessionState::Active)]));
        live.pulse.now = crate::shell::pulse::epoch_secs("2026-09-26T10:03:07Z");
        let shown = draw(&state, &live, &ctx, 120, 24);
        assert!(
            shown.contains("s-1 · 03:07"),
            "the working session counts: {shown}"
        );

        // A tick later, the same frame counts on.
        live.pulse.now = crate::shell::pulse::epoch_secs("2026-09-26T10:03:08Z");
        let later = draw(&state, &live, &ctx, 120, 24);
        assert!(
            later.contains("s-1 · 03:08"),
            "and runs with the clock: {later}"
        );

        // Alive but not working: no time the shell would not keep current.
        live.apply(Update::Sessions(vec![timed(
            "s-1",
            SessionState::WaitingInstruction,
        )]));
        let idle = draw(&state, &live, &ctx, 120, 24);
        assert!(
            !idle.contains("03:08"),
            "an idle session shows no clock: {idle}"
        );
    }

    /// `s-1` ended, standing for a conversation paused with this pause.
    fn paused_conversation(continuation: meltemi_proto::Continuation, failed: bool) -> LiveData {
        let mut live = connected();
        let mut pauses = std::collections::HashMap::new();
        pauses.insert(
            "s-1".to_string(),
            meltemi_proto::ConversationPause {
                reason: if failed {
                    meltemi_proto::PauseReason::StartFailed
                } else {
                    meltemi_proto::PauseReason::IdleTimeout
                },
                since: "2026-08-16T08:36:00Z".into(),
                failed,
                phase: failed.then_some(meltemi_proto::FailurePhase::Handshake),
                cause: failed.then(|| meltemi_proto::FailureCause {
                    kind: Some("provider_handshake_failed".into()),
                    layer: Some("cli".into()),
                    detail: "no answer in 60 s".into(),
                    remedy: None,
                }),
                continuation,
                unsent: u32::from(failed),
            },
        );
        live.apply(Update::Pauses(pauses));
        live.apply(Update::Sessions(vec![session(SessionState::Ended, None)]));
        live
    }

    // Scenario: Una conversación en pausa se lista con su glifo
    #[test]
    fn a_paused_conversation_is_listed_with_its_glyph_and_its_word() {
        let live = paused_conversation(meltemi_proto::Continuation::Resume, false);
        let unicode = draw(&ShellState::new(), &live, &ctx(default_present()), 100, 24);
        assert!(unicode.contains("‖ en pausa"), "{unicode}");
        assert!(!unicode.contains("finalizada"), "{unicode}");
        let ascii = draw(&ShellState::new(), &live, &ctx(ascii_no_color()), 100, 24);
        assert!(ascii.contains("= en pausa"), "the ASCII twin: {ascii}");
        // A failed pause wears the failure's row.
        let failed = paused_conversation(meltemi_proto::Continuation::Retry, true);
        let out = draw(
            &ShellState::new(),
            &failed,
            &ctx(default_present()),
            100,
            24,
        );
        assert!(out.contains("▲ falló"), "{out}");
    }

    // Scenario: El pie dice qué hará Enter
    #[test]
    fn the_footer_says_what_enter_will_do_over_a_paused_conversation() {
        let live = paused_conversation(meltemi_proto::Continuation::Handoff, false);
        let out = draw(&ShellState::new(), &live, &ctx(default_present()), 120, 24);
        let footer: String = out.chars().skip(120 * 23).collect();
        assert!(
            footer.contains("Enter continúa con un informe") && footer.contains("i informe"),
            "the footer says Enter continues with a report and the key that shows it: {footer}"
        );
        let resumes = paused_conversation(meltemi_proto::Continuation::Resume, false);
        let out = draw(
            &ShellState::new(),
            &resumes,
            &ctx(default_present()),
            120,
            24,
        );
        let footer: String = out.chars().skip(120 * 23).collect();
        assert!(
            footer.contains("Enter retoma") && !footer.contains("i informe"),
            "{footer}"
        );
    }

    // Scenario: Lo que no salió se reenvía con una tecla
    #[test]
    fn the_footer_announces_the_key_that_sends_again_what_did_not_go_out() {
        let mut live = paused_conversation(meltemi_proto::Continuation::Retry, true);
        live.resendable = Some(("s-1".into(), "Arregla el build".into()));
        let out = draw(&in_the_detail(), &live, &ctx(default_present()), 120, 24);
        let footer: String = out.chars().skip(120 * 23).collect();
        assert!(
            footer.contains("r reenvía")
                && footer.contains("d detalle")
                && footer.contains("Enter reintenta"),
            "{footer}"
        );
        // The detail says it is paused, never finished, and what Enter does.
        assert!(
            out.contains("falló") && out.contains("Enter lo intenta de nuevo"),
            "{out}"
        );
        assert!(!out.contains("no reanudable"), "{out}");
    }
}
