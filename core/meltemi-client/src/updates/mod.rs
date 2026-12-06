// SPDX-License-Identifier: Apache-2.0

//! The updater: what is installed, whether a newer release exists, and how to
//! apply it — on the client, never in the daemon (actualizacion-de-la-familia
//! design D1; actualizar-desde-el-cliente).
//!
//! Network bytes come from the system's own `curl`, never from a client of
//! ours: `deny.toml` keeps every HTTP client and TLS stack out of the
//! workspace, and this module does not ask it to change (umbrella D2).
//! Nothing is downloaded or installed without the user's gesture.

pub mod apply;
pub mod check;
pub mod installed;
pub mod prefs;
pub mod run;
pub mod source;
pub mod verify;
pub mod version;

pub use apply::{ApplyError, Outcome, apply_now};
pub use check::{Action, Report, Row, State, check_now, remembered};
pub use installed::{Channel, Installed, Piece, Surface};
pub use prefs::Memory;
pub use version::Version;
