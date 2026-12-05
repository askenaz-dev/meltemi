// SPDX-License-Identifier: Apache-2.0

//! The updater: what is installed, whether a newer release exists, and how to
//! apply it — on the client, never in the daemon (actualizacion-de-la-familia
//! design D1; actualizar-desde-el-cliente).
//!
//! Network bytes come from the system's own `curl`, never from a client of
//! ours: `deny.toml` keeps every HTTP client and TLS stack out of the
//! workspace, and this module does not ask it to change (umbrella D2).
//! Nothing is downloaded or installed without the user's gesture.

pub mod installed;
pub mod run;
pub mod version;

pub use installed::{Channel, Installed, Piece, Surface};
pub use version::Version;
