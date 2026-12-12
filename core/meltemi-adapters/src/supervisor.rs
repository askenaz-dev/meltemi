// SPDX-License-Identifier: Apache-2.0

//! Supervision of the provider subprocess (adaptadores-propios-acp task 1.2).
//!
//! The adapter's only way to the provider is this subprocess: the official CLI,
//! launched with the authentication it manages itself (constitution §2). This
//! module owns its life — launching it, talking to it over
//! newline-delimited JSON, and ending it: politely first, and then with
//! certainty, because a provider that hangs must not outlive the session that
//! asked for it.
//!
//! Everything here is generic over the process and over the streams, so the
//! bridge is tested in memory (a fake process, a duplex pipe) and behaves the
//! same on the three platforms. The concrete instantiation over a real child
//! process is [`SpawnedProvider`].

use std::path::PathBuf;
use std::time::Duration;

use meltemi_process::Scope;
use serde_json::Value;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

use crate::diagnostic::Refusal;
use crate::ndjson::{Frame, FrameReader, FrameWriter};

/// How the official CLI is launched: program, arguments and working directory.
///
/// The environment is **inherited, never composed**: the adapter does not read
/// or invent authentication material, and the daemon has already applied the
/// launch profile's overlay to the adapter's own process.
#[derive(Debug, Clone)]
pub struct ProviderCommand {
    /// The official CLI, as it is looked up on the PATH (or an absolute path).
    pub program: String,
    /// The arguments that select the provider's documented programmatic mode.
    pub args: Vec<String>,
    /// The session's working directory: the project root or one of its
    /// worktrees.
    pub cwd: PathBuf,
}

/// How long a clean shutdown waits before the process is killed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShutdownPolicy {
    /// Time the provider gets to exit on its own after its input closes.
    pub grace: Duration,
}

impl Default for ShutdownPolicy {
    fn default() -> Self {
        // Long enough for a CLI to flush a final message and exit, short
        // enough that a hung provider does not hold a session hostage.
        Self {
            grace: Duration::from_secs(5),
        }
    }
}

/// What ending the subprocess actually cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownOutcome {
    /// It exited on its own once its input closed.
    Exited,
    /// It outlived the grace and was killed.
    Killed,
}

/// What the supervisor needs from the process in order to end it — and nothing
/// more, so a test can stand in for one.
pub trait ProcessControl: Send {
    /// Waits up to `grace` for the process to exit on its own. `Ok(true)` when
    /// it exited, `Ok(false)` when the grace ran out with it still alive.
    fn wait_within(
        &mut self,
        grace: Duration,
    ) -> impl Future<Output = std::io::Result<bool>> + Send;

    /// Ends the process without asking.
    fn kill(&mut self) -> impl Future<Output = std::io::Result<()>> + Send;
}

/// A real child process, inside the scope that owns what it launched.
///
/// The two are one thing on purpose: the process this adapter launched is very
/// often not the process doing the work — on Windows the official CLI of more
/// than one provider installs as a `.cmd` shim, and what runs under it is what
/// has to end (apagado-entero-y-modos design D1). Holding the scope beside the
/// child is what makes "end the provider" mean the same thing either way.
pub struct ChildProcess {
    child: Child,
    scope: Scope,
}

impl ProcessControl for ChildProcess {
    async fn wait_within(&mut self, grace: Duration) -> std::io::Result<bool> {
        match tokio::time::timeout(grace, self.child.wait()).await {
            Ok(status) => {
                status?;
                Ok(true)
            }
            Err(_) => Ok(false),
        }
    }

    async fn kill(&mut self) -> std::io::Result<()> {
        // The child first, while it is still there to be killed and reaped —
        // tokio's `kill` does both, so nothing is left as a zombie.
        let killed = self.child.kill().await;
        // Then the scope, which is what reaches whatever the child had launched
        // underneath it. Ending a scope whose processes are already gone is not
        // an error, so this is safe in the ordinary case where the child was the
        // only thing in it.
        self.scope.end()?;
        killed
    }
}

/// A provider process under supervision: its control handle and the two framed
/// halves of its stdio.
pub struct ProviderProcess<C, W, R> {
    control: C,
    stdin: FrameWriter<W>,
    stdout: FrameReader<R>,
}

/// The supervised provider as it exists at runtime: a real child process.
pub type SpawnedProvider = ProviderProcess<ChildProcess, ChildStdin, ChildStdout>;

impl<C: ProcessControl, W: AsyncWrite + Unpin, R: AsyncRead + Unpin> ProviderProcess<C, W, R> {
    /// Supervises an already-running process over the given framed streams.
    pub fn new(control: C, stdin: W, stdout: R) -> Self {
        Self {
            control,
            stdin: FrameWriter::new(stdin),
            stdout: FrameReader::new(stdout),
        }
    }

    /// Sends one message to the provider.
    ///
    /// # Errors
    ///
    /// Returns the underlying I/O error when the write fails.
    pub async fn send(&mut self, message: &Value) -> std::io::Result<()> {
        self.stdin.write_frame(message).await
    }

    /// Receives the next message from the provider, or `None` when it closed
    /// its output.
    ///
    /// # Errors
    ///
    /// Returns the underlying I/O error when the read fails.
    pub async fn receive(&mut self) -> std::io::Result<Option<Frame>> {
        self.stdout.next_frame().await
    }

    /// Ends the provider: closes its input, waits out the grace, and kills it
    /// if it is still there. A hung provider is a bug in the provider; leaving
    /// it running would make it a bug in Meltemi.
    ///
    /// # Errors
    ///
    /// Returns the underlying I/O error when waiting or killing fails.
    pub async fn shutdown(&mut self, policy: ShutdownPolicy) -> std::io::Result<ShutdownOutcome> {
        // Closing the input is the documented way out for both provider wires,
        // and closing means dropping the stream: see [`FrameWriter::close`] for
        // why the method that looks like it does this does not.
        self.stdin.close();
        end(&mut self.control, policy).await
    }

    /// Hands over the three halves separately.
    ///
    /// A dialect that runs a bidirectional conversation has to read and write
    /// at the same time, which a single owner cannot do; splitting is how the
    /// reader becomes a task of its own while the writer stays where turns are
    /// sent from. The control handle comes along because ending the process is
    /// still the session's job, and nobody else's.
    pub fn into_parts(self) -> (C, FrameWriter<W>, FrameReader<R>) {
        (self.control, self.stdin, self.stdout)
    }
}

/// Waits out the grace and kills what is still there.
///
/// A hung provider is a bug in the provider; leaving it running would make it a
/// bug in Meltemi.
///
/// # Errors
///
/// Returns the underlying I/O error when waiting or killing fails.
pub async fn end(
    control: &mut impl ProcessControl,
    policy: ShutdownPolicy,
) -> std::io::Result<ShutdownOutcome> {
    if control.wait_within(policy.grace).await? {
        return Ok(ShutdownOutcome::Exited);
    }
    control.kill().await?;
    Ok(ShutdownOutcome::Killed)
}

/// Extensions a launch may target on Windows: the bounded PATHEXT the catalog
/// already probes for the same binaries (`meltemid::fleet`, design D2 of
/// `flota-deteccion-guia`) — installers ship `.exe`, npm shims are `.cmd`, some
/// wrappers `.bat`. A `.ps1` is evidence that something is installed and never a
/// launch target, which is why it is not here.
#[cfg(windows)]
const WINDOWS_EXTS: &[&str] = &["exe", "cmd", "bat"];

/// Which binary to launch: the override when it says something, the registry's
/// name otherwise — resolved to the file the platform will actually run.
///
/// Every dialect has the same escape hatch — an environment variable naming a
/// specific binary — because a CLI can live where the PATH does not reach, and
/// because it is how the end-to-end tests put a scripted wire where the
/// provider would be. It changes *which binary* is launched, never *what* is
/// spoken to it. An override set to whitespace is somebody's empty variable,
/// not an instruction.
#[must_use]
pub fn resolve_program(override_value: Option<String>, default_bin: &str) -> String {
    let named = override_value
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| default_bin.to_string());
    located(&named, std::env::var_os("PATH").as_deref()).unwrap_or(named)
}

/// The file a bare name launches on this platform, when the platform has to be
/// told which one it is.
///
/// On Windows it has to be told. `CreateProcess` appends `.exe` to a bare name
/// and nothing else, while the documented install of more than one provider CLI
/// is `npm i -g`, which drops a `.cmd` shim and no `.exe` at all: the catalog
/// then finds the CLI, reports it present, and the launch fails with "program
/// not found" — a contradiction the user cannot act on. Resolving here, at the
/// one point both dialects name their program, also puts the file that was
/// really launched in the session log, since that is where `providerBin` is read
/// from.
///
/// `None` means "nothing to add": the name already says where or what it is, or
/// nothing on the `PATH` answers to it — in which case the bare name is kept, so
/// the refusal still names the CLI the user was told to install rather than a
/// path that does not exist.
#[cfg(windows)]
fn located(named: &str, path_var: Option<&std::ffi::OsStr>) -> Option<String> {
    if named.contains('/')
        || named.contains('\\')
        || std::path::Path::new(named).extension().is_some()
    {
        return None;
    }
    for dir in std::env::split_paths(path_var?) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        for ext in WINDOWS_EXTS {
            let candidate = dir.join(format!("{named}.{ext}"));
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().into_owned());
            }
        }
    }
    None
}

/// Nothing to add elsewhere: `execvp` searches the `PATH` itself, and a file is
/// executable or it is not — there are no extensions to guess.
#[cfg(not(windows))]
fn located(_named: &str, _path_var: Option<&std::ffi::OsStr>) -> Option<String> {
    None
}

/// Launches the official CLI as the session's provider process.
///
/// `layer` names the layer in a refusal, worded as the fleet catalog words it.
///
/// # Errors
///
/// Refuses — never falls back — when the official CLI cannot be launched. A
/// bridge that reached for another way in would be piloting something the user
/// did not authorize, which is the one thing this architecture exists to
/// prevent.
pub fn spawn(command: &ProviderCommand, layer: &str) -> Result<SpawnedProvider, Refusal> {
    spawn_without(command, layer, &[])
}

/// Drop only launcher-specific identity overrides in the child. The launch
/// profile and the parent process environment stay intact.
pub(crate) fn spawn_without(
    command: &ProviderCommand,
    layer: &str,
    unset: &[&str],
) -> Result<SpawnedProvider, Refusal> {
    // The scope comes first, and a scope that cannot be opened is a launch that
    // does not happen: a provider nobody can fully end is the defect this
    // exists to prevent, and starting one anyway would trade a loud failure for
    // a quiet one (apagado-entero-y-modos design D1).
    let scope = Scope::new().map_err(|error| scope_refusal(&command.program, layer, &error))?;

    let mut builder = Command::new(&command.program);
    for key in unset {
        builder.env_remove(key);
    }
    let mut child = builder
        .args(&command.args)
        .current_dir(&command.cwd)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        // The provider's diagnostics travel to the adapter's own stderr, where
        // the daemon already collects them; they are never parsed as protocol.
        .stderr(std::process::Stdio::inherit())
        // Still asked for, and no longer the only thing asked. Where the scope
        // binds lives to this process it is the kernel that keeps this promise,
        // including when this process dies without running a destructor; where
        // the scope is inert this is what keeps it.
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| launch_refusal(&command.program, layer, &error))?;

    // Adopted immediately, and before anything is read or written: see
    // `Scope::adopt_pid` for the window between the launch and this call, why
    // it is accepted, and what watches it. The child is alive and held here, so
    // its identifier cannot have been handed to anything else.
    match child.id() {
        Some(pid) => {
            if let Err(error) = scope.adopt_pid(pid) {
                // Nothing may run outside a scope: kill what was just launched
                // rather than pilot a provider that cannot be fully ended.
                let _ = child.start_kill();
                return Err(scope_refusal(&command.program, layer, &error));
            }
        }
        None => {
            let _ = child.start_kill();
            return Err(scope_refusal(
                &command.program,
                layer,
                &std::io::Error::other("the launched process reported no identifier"),
            ));
        }
    }

    let stdin = child.stdin.take().ok_or_else(|| {
        Refusal::new(
            "provider_cli_not_launchable",
            layer,
            format!(
                "`{}` was launched without a usable input stream",
                command.program
            ),
            "Reinstall or repair the provider CLI.",
        )
    })?;
    let stdout = child.stdout.take().ok_or_else(|| {
        Refusal::new(
            "provider_cli_not_launchable",
            layer,
            format!(
                "`{}` was launched without a usable output stream",
                command.program
            ),
            "Reinstall or repair the provider CLI.",
        )
    })?;

    Ok(ProviderProcess::new(
        ChildProcess { child, scope },
        stdin,
        stdout,
    ))
}

/// The refusal for a provider that could be launched but not scoped.
///
/// Worded apart from [`launch_refusal`] because the remedy is different: the
/// CLI is there and the platform would not let this process take
/// responsibility for what it launches, which is not something reinstalling the
/// CLI would change.
fn scope_refusal(program: &str, layer: &str, error: &std::io::Error) -> Refusal {
    Refusal::new(
        "provider_cli_not_launchable",
        layer,
        format!("`{program}` could not be launched inside a process scope ({error})"),
        "Meltemi will not pilot a provider it could not fully end. Report this with the          error above: it means the platform refused to let this process own what it          launches.",
    )
}

/// The refusal for a provider CLI that cannot be launched.
///
/// Public because launching the CLI is not always the session's own spawn: a
/// dialect may have to ask the binary something before it pilots it, and a
/// binary that is not there must refuse with the same words either way.
#[must_use]
pub fn launch_refusal(program: &str, layer: &str, error: &std::io::Error) -> Refusal {
    Refusal::new(
        "provider_cli_not_launchable",
        layer,
        format!("`{program}` could not be launched ({error})"),
        format!(
            "Install the provider CLI and sign in, then check that `{program}` is on your PATH \
             (`meltemi fleet` shows the exact command for this entry)."
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A process that behaves as the test says, and remembers what was done to
    /// it.
    struct FakeProcess {
        /// Whether it exits on its own once its input closes.
        exits_on_its_own: bool,
        killed: bool,
    }

    impl ProcessControl for FakeProcess {
        async fn wait_within(&mut self, _grace: Duration) -> std::io::Result<bool> {
            Ok(self.exits_on_its_own)
        }

        async fn kill(&mut self) -> std::io::Result<()> {
            self.killed = true;
            Ok(())
        }
    }

    #[tokio::test]
    async fn a_well_behaved_provider_is_ended_by_closing_its_input() {
        // Clean shutdown: the provider sees end of input, exits, and nothing is
        // killed. The bytes the adapter wrote must have reached it first.
        let (provider_stdin, mut provider_view) = tokio::io::duplex(1024);
        let (_unused, provider_stdout) = tokio::io::duplex(1024);
        let mut provider = ProviderProcess::new(
            FakeProcess {
                exits_on_its_own: true,
                killed: false,
            },
            provider_stdin,
            provider_stdout,
        );

        provider.send(&json!({"type": "user"})).await.unwrap();
        let outcome = provider.shutdown(ShutdownPolicy::default()).await.unwrap();
        assert_eq!(outcome, ShutdownOutcome::Exited);
        assert!(!provider.control.killed, "a polite exit is never killed");

        let mut seen = String::new();
        tokio::io::AsyncReadExt::read_to_string(&mut provider_view, &mut seen)
            .await
            .unwrap();
        assert_eq!(
            seen, "{\"type\":\"user\"}\n",
            "the message was flushed as one line, and the input then closed"
        );
    }

    #[tokio::test]
    async fn a_hung_provider_is_killed_when_the_grace_runs_out() {
        // The provider ignores the end of its input. It does not get to hold
        // the session — or the worktree — hostage.
        let (provider_stdin, _view) = tokio::io::duplex(64);
        let (_unused, provider_stdout) = tokio::io::duplex(64);
        let mut provider = ProviderProcess::new(
            FakeProcess {
                exits_on_its_own: false,
                killed: false,
            },
            provider_stdin,
            provider_stdout,
        );

        let outcome = provider
            .shutdown(ShutdownPolicy {
                grace: Duration::from_millis(10),
            })
            .await
            .unwrap();
        assert_eq!(outcome, ShutdownOutcome::Killed);
        assert!(provider.control.killed, "the hung provider was killed");
    }

    #[tokio::test]
    async fn the_official_cli_missing_refuses_with_its_layer_and_remedy() {
        // Scenario: CLI oficial ausente al lanzar
        let launched = spawn(
            &ProviderCommand {
                program: "meltemi-no-such-provider-cli".into(),
                args: vec!["app-server".into()],
                cwd: std::env::temp_dir(),
            },
            "the official test CLI",
        );
        let Err(refusal) = launched else {
            panic!("a CLI that does not exist cannot be launched");
        };

        assert_eq!(refusal.kind, "provider_cli_not_launchable");
        assert_eq!(refusal.layer, "the official test CLI");
        assert!(
            refusal.detail.contains("meltemi-no-such-provider-cli"),
            "the refusal names the binary it tried: {}",
            refusal.detail
        );
        assert!(
            refusal.remedy.contains("PATH"),
            "the refusal carries a remedy the human can act on: {}",
            refusal.remedy
        );
    }

    #[test]
    fn a_name_the_registry_declares_resolves_to_the_file_that_is_really_launched() {
        // Scenario: CLI que el catálogo encuentra, lanzable por el adaptador
        //
        // The defect a real run found, and the only kind of defect a real run
        // can find: `npm i -g` — the documented install of one of the piloted
        // CLIs — drops `codex.cmd` and no `codex.exe`, `CreateProcess` appends
        // only `.exe`, and so the catalog reported the CLI present while every
        // launch answered "program not found". Two truthful subsystems, one
        // contradiction, and nothing the user could do about it.
        let dir = std::env::temp_dir().join(format!("meltemi-resolve-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let shim = dir.join(if cfg!(windows) {
            "provider-cli.cmd"
        } else {
            "provider-cli"
        });
        std::fs::write(&shim, "#!/bin/sh\n").unwrap();
        let path_var = std::env::join_paths([&dir]).unwrap();
        let on_path = |named: &str| located(named, Some(path_var.as_os_str()));

        if cfg!(windows) {
            let hit = on_path("provider-cli").expect("the shim on the PATH answers to the name");
            assert!(
                hit.to_lowercase().ends_with("provider-cli.cmd"),
                "and the launch targets the file, not the name: {hit}"
            );
        } else {
            assert_eq!(
                on_path("provider-cli"),
                None,
                "elsewhere `execvp` searches the PATH itself; there is nothing to add"
            );
        }

        // Three names that are left exactly as written: one that already says
        // where it is, one that already says what it is, and one nothing on the
        // PATH answers to — that last so the refusal keeps naming the CLI the
        // user was told to install, not a path that never existed.
        assert_eq!(on_path(&shim.display().to_string()), None);
        assert_eq!(on_path("provider-cli.exe"), None);
        assert_eq!(on_path("meltemi-nothing-answers-to-this"), None);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
