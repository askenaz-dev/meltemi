// SPDX-License-Identifier: Apache-2.0

//! The notice popup (avisos-que-se-van design D6): a small window of the app's
//! own, in the chosen corner of the screen, for when the main window is not in
//! front.
//!
//! The host places a window and carries messages; it composes no prose and
//! decides nothing. What the popup shows is a sheet the main webview built from
//! its own catalogue, kept here opaque. What a person does on the popup —rests
//! the pointer, closes a notice, follows one— goes back to the main webview,
//! which owns the notices and their clocks.
//!
//! The window never takes the focus: it is created unfocused and unfocusable,
//! always on top and out of the taskbar. What each platform does with those
//! four words was measured before any of this was written
//! (`docs/research/ventana-emergente-de-avisos.md`).

use std::sync::Mutex;

use serde_json::Value;
use tauri::{Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

/// The popup window's label, which is also what its capability names.
pub const LABEL: &str = "notice";
/// The popup's width, in logical pixels: the width of a notice in the app.
pub const WIDTH: f64 = 360.0;
/// How far from the edges of the work area the popup sits, in logical pixels.
pub const MARGIN: f64 = 12.0;
/// The room of three notices, and of one line of one.
const MAX_HEIGHT: f64 = 420.0;
const MIN_HEIGHT: f64 = 56.0;

/// The corner of the screen the person chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    Bottom,
    Top,
}

impl Corner {
    /// The surface's word for it. Anything else is the default, the bottom.
    #[must_use]
    pub fn parse(word: &str) -> Self {
        if word == "top" {
            Self::Top
        } else {
            Self::Bottom
        }
    }
}

/// A rectangle of the screen, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Where the window's outer corner goes so that what it draws sits [`MARGIN`]
/// from the chosen corner of the monitor's work area, clear of the taskbar and
/// the Dock.
///
/// `inner` is what the window draws and `outer` what the system says it
/// occupies. They differ on Windows, where an undecorated window keeps an
/// invisible frame on its left, right and bottom: placing the outer rectangle
/// at the margin would leave the notice visibly off, and by a different amount
/// at each scale. Where they are equal the frame is zero and nothing changes.
#[must_use]
pub fn origin(
    work: Area,
    scale: f64,
    corner: Corner,
    inner: (u32, u32),
    outer: (u32, u32),
) -> (i32, i32) {
    let px = |value: u32| i32::try_from(value).unwrap_or(i32::MAX);
    #[allow(clippy::cast_possible_truncation)]
    let margin = (MARGIN * scale).round() as i32;
    // The frame around what is drawn: the same on both sides and below, and
    // whatever is left of the difference in height above.
    let side = px(outer.0.saturating_sub(inner.0)) / 2;
    let above = (px(outer.1.saturating_sub(inner.1)) - side).max(0);
    let x = work.x + px(work.width) - margin - px(inner.0) - side;
    let y = match corner {
        Corner::Top => work.y + margin - above,
        Corner::Bottom => work.y + px(work.height) - margin - px(inner.1) - above,
    };
    (x, y)
}

/// Whether a system of this kind lets an application place a window of its own.
///
/// Wayland does not: a client there cannot choose where its window goes nor
/// keep it above the others, so a popup would open wherever the compositor
/// likes. On it the way out is the system's notification (design D6), unless
/// the toolkit was told to run under X11. Pure over its inputs, so a test can
/// hold a rule this machine cannot exercise.
#[must_use]
pub fn can_place(linux: bool, env: &dyn Fn(&str) -> Option<String>) -> bool {
    if !linux {
        return true;
    }
    let set = |name: &str| env(name).filter(|value| !value.is_empty());
    let wayland = set("WAYLAND_DISPLAY").is_some()
        || set("XDG_SESSION_TYPE").is_some_and(|kind| kind.eq_ignore_ascii_case("wayland"));
    let forced_x11 = set("GDK_BACKEND").is_some_and(|backends| {
        backends
            .split(',')
            .next()
            .is_some_and(|first| first == "x11")
    });
    !wayland || forced_x11
}

/// What the popup is showing, as the main webview handed it.
#[derive(Default)]
pub struct Popup(Mutex<Shown>);

#[derive(Default)]
struct Shown {
    /// The notices and their words, opaque to the host. `None` means hidden.
    sheet: Option<Value>,
    corner: Option<Corner>,
}

/// Whether this system lets the app place its popup. Where it does not, the
/// surface says so in Settings and uses the system's notification.
#[tauri::command]
pub fn notice_popup_supported() -> bool {
    can_place(cfg!(target_os = "linux"), &|name| std::env::var(name).ok())
}

fn build(app: &tauri::AppHandle) -> tauri::Result<tauri::WebviewWindow> {
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("popup.html".into()))
        .title("Meltemi")
        .inner_size(WIDTH, MIN_HEIGHT)
        .decorations(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        // Never the focus: whatever the person is typing in another
        // application stays where it was.
        .focused(false)
        .focusable(false)
        // Shown only once its page has measured what it has to show.
        .visible(false)
        .build()
}

/// Shows the notices of `sheet` in the popup, in `corner`. One popup for all
/// of them: a second call replaces what the first one showed.
///
/// `async` on purpose: on Windows a window created from a synchronous command
/// deadlocks, because that command runs on the very thread that has to create
/// it. An asynchronous one runs beside it and waits.
#[tauri::command]
pub async fn notice_popup_show(
    app: tauri::AppHandle,
    state: tauri::State<'_, Popup>,
    corner: String,
    sheet: Value,
) -> Result<(), String> {
    if let Ok(mut shown) = state.0.lock() {
        shown.sheet = Some(sheet.clone());
        shown.corner = Some(Corner::parse(&corner));
    }
    if app.get_webview_window(LABEL).is_none() {
        // A new popup asks for its sheet when its page has loaded.
        build(&app).map_err(|error| error.to_string())?;
        return Ok(());
    }
    app.emit_to(LABEL, "popup:sheet", &sheet)
        .map_err(|error| error.to_string())
}

/// What the popup has to show, for a page that has just loaded.
#[tauri::command]
pub fn notice_popup_sheet(state: tauri::State<'_, Popup>) -> Option<Value> {
    state.0.lock().ok().and_then(|shown| shown.sheet.clone())
}

/// The work area of the monitor the main window is on, and its scale. With
/// the main window minimized it is on no monitor a person would name, so the
/// primary one answers.
fn work_area(app: &tauri::AppHandle) -> Option<(Area, f64)> {
    let main = app.get_webview_window("main")?;
    let primary = || main.primary_monitor().ok().flatten();
    let monitor = if main.is_minimized().unwrap_or(false) {
        primary()
    } else {
        main.current_monitor().ok().flatten().or_else(primary)
    }?;
    let area = monitor.work_area();
    Some((
        Area {
            x: area.position.x,
            y: area.position.y,
            width: area.size.width,
            height: area.size.height,
        },
        monitor.scale_factor(),
    ))
}

/// The popup's page measured what it shows: the window takes that height, goes
/// to its corner and is shown, without being activated.
#[tauri::command]
pub fn notice_popup_fit(
    app: tauri::AppHandle,
    state: tauri::State<'_, Popup>,
    height: f64,
) -> Result<(), String> {
    let Some(corner) = state
        .0
        .lock()
        .ok()
        .and_then(|shown| shown.sheet.as_ref().and(shown.corner))
    else {
        // Hidden while its page was measuring: there is nothing to show.
        return Ok(());
    };
    let Some(window) = app.get_webview_window(LABEL) else {
        return Ok(());
    };
    let Some((work, scale)) = work_area(&app) else {
        return Ok(());
    };
    let height = height.clamp(MIN_HEIGHT, MAX_HEIGHT);
    // The frame the system keeps around the window, read before resizing: it
    // does not depend on the size.
    let frame = match (window.inner_size(), window.outer_size()) {
        (Ok(inner), Ok(outer)) => (
            outer.width.saturating_sub(inner.width),
            outer.height.saturating_sub(inner.height),
        ),
        _ => (0, 0),
    };
    window
        .set_size(LogicalSize::new(WIDTH, height))
        .map_err(|error| error.to_string())?;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let inner = (
        (WIDTH * scale).round() as u32,
        (height * scale).round() as u32,
    );
    let outer = (inner.0 + frame.0, inner.1 + frame.1);
    let (x, y) = origin(work, scale, corner, inner, outer);
    window
        .set_position(PhysicalPosition::new(x, y))
        .map_err(|error| error.to_string())?;
    window.show().map_err(|error| error.to_string())
}

/// Hides the popup: its notices left, or the main window came back.
pub fn hide(app: &tauri::AppHandle) {
    if let Some(state) = app.try_state::<Popup>()
        && let Ok(mut shown) = state.0.lock()
    {
        shown.sheet = None;
    }
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.hide();
    }
}

#[tauri::command]
pub fn notice_popup_hide(app: tauri::AppHandle) {
    hide(&app);
}

/// The pointer came to rest on the popup, or left it: the main webview stops
/// or restarts the clocks, which are its own.
#[tauri::command]
pub fn notice_popup_hold(app: tauri::AppHandle, held: bool) {
    let _ = app.emit_to("main", "notice:hold", held);
}

/// A notice of the popup was closed without being followed.
#[tauri::command]
pub fn notice_popup_dismiss(app: tauri::AppHandle, id: u64) {
    let _ = app.emit_to("main", "notice:dismiss", id);
}

/// Brings the main window to the front from wherever it was. Minimized first:
/// a minimized window that is only given the focus stays in the taskbar.
pub fn front(app: &tauri::AppHandle) {
    let Some(main) = app.get_webview_window("main") else {
        return;
    };
    if main.is_minimized().unwrap_or(false) {
        let _ = main.unminimize();
    }
    let _ = main.show();
    let _ = main.set_focus();
}

/// A notice of the popup was followed: the app comes to the front and the main
/// webview opens what the notice names. The popup decides nothing else.
#[tauri::command]
pub fn notice_popup_activate(app: tauri::AppHandle, id: u64) {
    front(&app);
    let _ = app.emit_to("main", "notice:go", id);
    hide(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 1920×1080 monitor at 100 % whose taskbar takes 48 px at the bottom.
    fn work(scale: f64) -> Area {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let px = |logical: f64| (logical * scale).round() as u32;
        Area {
            x: 0,
            y: 0,
            width: px(1920.0),
            height: px(1080.0 - 48.0),
        }
    }

    // Scenario: Aparece en la esquina elegida
    #[test]
    fn the_popup_sits_in_the_chosen_corner_of_the_work_area_at_every_scale() {
        for scale in [1.0, 1.5, 2.0] {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let px = |logical: f64| (logical * scale).round() as i32;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let size = (
                (360.0 * scale).round() as u32,
                (132.0 * scale).round() as u32,
            );
            let area = work(scale);
            let right = px(1920.0);
            let floor = px(1080.0 - 48.0);

            let (x, y) = origin(area, scale, Corner::Top, size, size);
            assert_eq!(
                x + px(360.0),
                right - px(MARGIN),
                "{scale}: a margin from the right"
            );
            assert_eq!(
                y,
                px(MARGIN),
                "{scale}: a margin from the top of the work area"
            );

            let (x, y) = origin(area, scale, Corner::Bottom, size, size);
            assert_eq!(
                x + px(360.0),
                right - px(MARGIN),
                "{scale}: a margin from the right"
            );
            assert_eq!(
                y + px(132.0),
                floor - px(MARGIN),
                "{scale}: a margin above the taskbar, never over it"
            );
        }
    }

    #[test]
    fn the_invisible_frame_of_windows_is_taken_off_as_this_machine_measured_it() {
        // Measured on Windows 11 at 250 %: a 900×330 window reports 932×349,
        // its frame being 16 px on each side and below and 3 px above.
        let work = Area {
            x: 0,
            y: 0,
            width: 3840,
            height: 2040,
        };
        let (x, y) = origin(work, 2.5, Corner::Bottom, (900, 330), (932, 349));
        // What is drawn starts 16 px inside the outer rectangle, 3 px below its top.
        assert_eq!(
            x + 16 + 900,
            3840 - 30,
            "30 px, which is 12 at 250 %, from the right"
        );
        assert_eq!(y + 3 + 330, 2040 - 30, "and 30 px above the taskbar");
        let (_, y) = origin(work, 2.5, Corner::Top, (900, 330), (932, 349));
        assert_eq!(y + 3, 30);
    }

    #[test]
    fn a_monitor_that_is_not_the_first_keeps_its_own_origin() {
        // A second monitor to the left of the primary, at 150 %.
        let work = Area {
            x: -2880,
            y: 120,
            width: 2880,
            height: 1548,
        };
        let (x, y) = origin(work, 1.5, Corner::Bottom, (540, 198), (540, 198));
        assert_eq!(x, -2880 + 2880 - 18 - 540);
        assert_eq!(y, 120 + 1548 - 18 - 198);
        let (_, y) = origin(work, 1.5, Corner::Top, (540, 198), (540, 198));
        assert_eq!(y, 120 + 18);
    }

    // Scenario: Donde no se puede colocar, se usa la del sistema
    #[test]
    fn a_system_that_places_the_windows_itself_gets_no_popup() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| (*value).to_string())
            }
        };
        // Windows and macOS place their windows where they are told.
        assert!(can_place(false, &env(&[("WAYLAND_DISPLAY", "wayland-0")])));
        // X11 does too.
        assert!(can_place(true, &env(&[("XDG_SESSION_TYPE", "x11")])));
        assert!(can_place(true, &env(&[])));
        // Wayland does not, by either of the ways it says what it is.
        assert!(!can_place(true, &env(&[("WAYLAND_DISPLAY", "wayland-0")])));
        assert!(!can_place(true, &env(&[("XDG_SESSION_TYPE", "Wayland")])));
        // Unless the toolkit was told to run under X11, where it can.
        assert!(can_place(
            true,
            &env(&[("WAYLAND_DISPLAY", "wayland-0"), ("GDK_BACKEND", "x11")])
        ));
        // An empty variable says nothing.
        assert!(can_place(true, &env(&[("WAYLAND_DISPLAY", "")])));
    }

    #[test]
    fn an_unknown_corner_is_the_bottom_one() {
        assert_eq!(Corner::parse("top"), Corner::Top);
        assert_eq!(Corner::parse("bottom"), Corner::Bottom);
        assert_eq!(Corner::parse(""), Corner::Bottom);
    }
}
