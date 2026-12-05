// SPDX-License-Identifier: Apache-2.0

//! Shared client-side stack for the Meltemi daemon.
//!
//! Extracted from `meltemid` (gui-tauri-paridad design D1) so that every
//! surface — the terminal client, the desktop client and the daemon's own
//! server side — speaks the local socket through one implementation:
//!
//! - [`transport`]: the local endpoint (named pipe on Windows, UDS elsewhere),
//!   client [`transport::connect`] and daemon-side [`transport::Listener`]
//!   over the shared [`transport::Stream`] type.
//! - [`rpc`]: the line-delimited JSON-RPC 2.0 [`rpc::Peer`] with typed
//!   [`rpc::RpcError`] carrying the contract's `ErrorData` remedy.
//! - [`bootstrap`]: connect-or-start — fast-path connect with detached
//!   daemon spawn on demand.
//! - [`paths`]: platform path resolution (endpoint, data/config dirs,
//!   project key).
//! - [`machines`]: the machines this user named, read from their own
//!   configuration and from nowhere else (maquinas-remotas).
//! - [`bridge`]: the connection actor every graphical surface runs — one
//!   loop, and a [`bridge::Dialer`] per surface (companero-que-conecta).
//! - [`updates`]: what is installed, whether a newer release exists and how
//!   to apply it, asked through the system's `curl` (actualizar-desde-el-cliente).
//!
//! The daemon never opens a network port; neither does this crate. The one
//! outbound request it can make is the updater's, through the system's own
//! `curl`, and only from a client.

pub mod bootstrap;
pub mod bridge;
pub mod doctor;
pub mod exec;
pub mod machines;
pub mod notices;
pub mod paths;
pub mod rpc;
pub mod transport;
pub mod updates;
