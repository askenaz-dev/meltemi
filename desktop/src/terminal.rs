// SPDX-License-Identifier: Apache-2.0

//! The person's own terminal, in the side panel (terminal-en-el-panel design
//! D1, D2, D4, D5).
//!
//! Three rules hold here, and they are the boundary of the change:
//!
//! 1. **It is the person's, not the agent's.** The shell runs in this process,
//!    the desktop host, as the person, in the session's folder. The daemon does
//!    not know it exists: nothing here talks to the bridge, and no contract
//!    method, tool or event reaches it (design D1, D2).
//! 2. **Nothing it carries is kept.** What is typed and what is printed travels
//!    between the pseudoterminal and the webview that opened it, and nowhere
//!    else. It is not logged, not traced, not written to disk and not sent to
//!    the daemon; an error names what failed, never what was on the screen.
//! 3. **Closing ends the tree.** The shell is adopted into a
//!    [`meltemi_process::Scope`] the moment it exists. Closing ends the scope
//!    first and only then lets go of the pseudoterminal: measured on Windows,
//!    a pseudoconsole that is closed while the shell waits on it does not end
//!    the shell (docs/research/terminal-en-el-panel-medida.md).
//!
//! The webview reaches it through the commands of the `terminal` plugin —
//! `open`, `write`, `resize`, `close` and the rest — which `capabilities/terminal.json`
//! grants to the main window alone, and the output comes back on the
//! [`Channel`] it hands to `open`. A channel answers the webview that created
//! it and no other, which is why the output does not travel as an app event:
//! any window may listen to those.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io::{ErrorKind, Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use serde::Serialize;
use tauri::Manager;
use tauri::ipc::{Channel, InvokeResponseBody};

/// The plugin's name, and so the prefix of its commands (`plugin:terminal|open`)
/// and of its permissions (`terminal:allow-open`).
pub const PLUGIN: &str = "terminal";

/// How many terminals one window holds at once (design D5).
pub const LIMIT_PER_WINDOW: usize = 4;

/// The largest number of columns or rows a terminal is given. The emulator
/// asks for what fits the panel; this only keeps an absurd request from
/// reaching the system, whose console sizes are 16-bit.
const MAX_CELLS: u16 = 1000;

/// The most one `write` carries. A paste larger than this is not typing.
const MAX_WRITE: usize = 1 << 20;

/// How often the exit of the shell is looked for. Polled, not waited on, so
/// that closing can signal the shell while nobody else is able to reap it.
const EXIT_POLL: Duration = Duration::from_millis(100);

/// How long the output pump waits for the exit status once the output ends.
const EXIT_GRACE: Duration = Duration::from_secs(5);

/// Every variable Meltemi uses for itself starts with this, in any case: the
/// daemon reserves the same prefix (`subscriptions::is_context_var`). None of
/// them is the person's, and none reaches their shell (design D4).
const RESERVED_PREFIX: &str = "MELTEMI_";

/// Why a terminal could not do what was asked. Serialized for the surface,
/// which owns the words (constitution §11): `kind` picks the message, `limit`
/// fills it, and `detail` is for a person reading a report, in English.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalError {
    /// `limit`, `folder`, `size`, `spawn`, `unknown`, `ended` or `io`.
    pub kind: &'static str,
    pub detail: String,
    /// The cap, when the refusal is the cap.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
}

impl TerminalError {
    fn new(kind: &'static str, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: detail.into(),
            limit: None,
        }
    }

    fn limit() -> Self {
        Self {
            kind: "limit",
            detail: format!("a window holds at most {LIMIT_PER_WINDOW} terminals"),
            limit: Some(LIMIT_PER_WINDOW),
        }
    }

    fn unknown(id: u32) -> Self {
        Self::new("unknown", format!("no terminal {id} in this window"))
    }

    fn ended() -> Self {
        Self::new("ended", "the shell of this terminal has ended")
    }
}

/// A terminal's size in character cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
}

impl Size {
    /// The size the system is given: never zero, never beyond [`MAX_CELLS`].
    fn to_pty(self) -> Result<PtySize, TerminalError> {
        if self.cols == 0 || self.rows == 0 {
            return Err(TerminalError::new(
                "size",
                format!("a terminal of {}x{} cells", self.cols, self.rows),
            ));
        }
        Ok(PtySize {
            cols: self.cols.min(MAX_CELLS),
            rows: self.rows.min(MAX_CELLS),
            pixel_width: 0,
            pixel_height: 0,
        })
    }
}

/// The program a terminal runs, and its arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shell {
    pub program: PathBuf,
    pub args: Vec<OsString>,
}

/// The shell the person chose in Settings, from the value they saved; `None`
/// when they chose none (design D4).
///
/// The value is a program, named by its full path: it is launched as it is,
/// with no arguments and no lookup, so a name cannot be resolved against a
/// folder a repository controls. A value that names nothing is a refusal the
/// surface says, rather than a quiet fall back to another program.
fn chosen_shell(setting: Option<&str>) -> Result<Option<Shell>, TerminalError> {
    let Some(value) = setting.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let program = PathBuf::from(value);
    if program.is_absolute() && program.is_file() {
        Ok(Some(Shell {
            program,
            args: Vec::new(),
        }))
    } else {
        Err(TerminalError::new(
            "shell",
            "the shell chosen in Settings is not a program named by its full path",
        ))
    }
}

/// The shell a terminal opens with: the person's choice, read from their own
/// state in their data folder, or the platform's default. Never anything a
/// project says (design D4).
fn shell_to_open() -> Result<Shell, TerminalError> {
    let state = crate::uistate::UiState::load();
    Ok(chosen_shell(state.terminal_shell.as_deref())?.unwrap_or_else(default_shell))
}

/// The platforms whose default differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Platform {
    Windows,
    MacOs,
    OtherUnix,
}

impl Platform {
    fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::OtherUnix
        }
    }
}

/// The shell a terminal opens with when the person has chosen none (design
/// D4): `pwsh` if it is installed and otherwise Windows PowerShell; on macOS
/// and Linux, the one `SHELL` names and otherwise `/bin/sh`.
///
/// Read from this process's environment, which is the person's — never from a
/// project. Settings (task 3.2) put the person's own choice before this.
#[must_use]
pub fn default_shell() -> Shell {
    default_for(Platform::current(), &|name| std::env::var_os(name))
}

fn default_for(platform: Platform, var: &dyn Fn(&str) -> Option<OsString>) -> Shell {
    match platform {
        Platform::Windows => {
            let program =
                absolute_on_path(var("PATH").as_deref(), "pwsh.exe").unwrap_or_else(|| {
                    // By its full path, not by name: a name is looked up, and a
                    // lookup can find a `powershell.exe` a cloned repository put
                    // in the way.
                    let root = var("SystemRoot")
                        .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
                    root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
                });
            // What Windows Terminal passes too: the banner is noise in a panel.
            Shell {
                program,
                args: vec!["-NoLogo".into()],
            }
        }
        Platform::MacOs | Platform::OtherUnix => {
            // Only an absolute `SHELL`: a bare name would be looked up on the
            // `PATH` from the session's folder, which a repository controls.
            // Absolute as these platforms mean it, whatever the host compiling.
            let program = var("SHELL")
                .filter(|shell| shell.as_encoded_bytes().first() == Some(&b'/'))
                .map_or_else(|| PathBuf::from("/bin/sh"), PathBuf::from);
            // A login shell on macOS, as Terminal and iTerm open it: that is
            // where the person's PATH is set. Linux terminals do not.
            let args = if platform == Platform::MacOs {
                vec!["-l".into()]
            } else {
                Vec::new()
            };
            Shell { program, args }
        }
    }
}

/// The first `name` in an absolute directory of `path`. Relative entries are
/// skipped: they would resolve against this process's current directory.
fn absolute_on_path(path: Option<&OsStr>, name: &str) -> Option<PathBuf> {
    std::env::split_paths(path?)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// Whether a variable is Meltemi's own.
fn is_reserved(name: &str) -> bool {
    name.get(..RESERVED_PREFIX.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(RESERVED_PREFIX))
}

/// The command that starts `shell` in `folder`: the person's environment
/// without Meltemi's own variables, and with the two that say what is drawing
/// the screen (design D4).
fn command(shell: &Shell, folder: &Path) -> CommandBuilder {
    let mut cmd = CommandBuilder::new(&shell.program);
    cmd.args(&shell.args);
    cmd.cwd(folder);
    without_reserved(&mut cmd);
    cmd.env("TERM", "xterm-256color");
    cmd.env("TERM_PROGRAM", "meltemi");
    cmd
}

/// Removes every reserved variable from a command's environment.
///
/// It walks the command's own environment and not this process's: on Windows
/// `portable-pty` adds the person's variables from the registry, which this
/// process may not have. A name that is not Unicode cannot be read here, and
/// Meltemi never sets one.
fn without_reserved(cmd: &mut CommandBuilder) {
    let reserved: Vec<String> = cmd
        .iter_full_env_as_str()
        .map(|(name, _)| name)
        .filter(|name| is_reserved(name))
        .map(str::to_owned)
        .collect();
    for name in reserved {
        cmd.env_remove(name);
    }
}

/// The folder a terminal opens in: an existing directory, named absolutely.
/// `portable-pty` would quietly fall back to the home folder otherwise, and a
/// terminal that opens somewhere else than the session says it is would lie.
fn folder(cwd: &str) -> Result<PathBuf, TerminalError> {
    let path = PathBuf::from(cwd);
    if path.is_absolute() && path.is_dir() {
        Ok(path)
    } else {
        Err(TerminalError::new(
            "folder",
            "the folder is not an existing absolute directory",
        ))
    }
}

/// Removes the current directory from the order in which Windows looks for a
/// library loaded by name, once, before the first pseudoterminal.
///
/// `portable-pty` loads an optional `conpty.dll` by name (with
/// `LoadLibraryW`), and the default order includes the current directory,
/// which for this process can be a project's. Measured: a `conpty.dll` there
/// is loaded, and after this call it is not
/// (docs/research/terminal-en-el-panel-medida.md). The setting belongs to this
/// process only — measured too, a child does not inherit it — so the person's
/// programs keep the order they expect.
///
/// Answers whether the order is safe; the terminal does not open otherwise.
#[cfg(windows)]
pub fn harden_library_search() -> bool {
    static HARDENED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HARDENED.get_or_init(|| {
        let empty = [0u16];
        // SAFETY: a valid, NUL-terminated wide string that outlives the call;
        // the documented way to remove the current directory from the order.
        unsafe { windows_sys::Win32::System::LibraryLoader::SetDllDirectoryW(empty.as_ptr()) != 0 }
    })
}

/// Nothing to do off Windows: no library is loaded by name to open a
/// pseudoterminal there.
#[cfg(not(windows))]
#[must_use]
pub fn harden_library_search() -> bool {
    true
}

/// What a terminal hands its webview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    /// Bytes as the pseudoterminal produced them; the emulator decodes them.
    Bytes(Vec<u8>),
    /// The shell has ended, with its exit code when the system gave one. Always
    /// the last thing a terminal hands over.
    Exited(Option<u32>),
}

/// Where a terminal's output goes. Called from the terminal's own thread.
pub type Sink = Arc<dyn Fn(Output) + Send + Sync>;

type SharedMaster = Arc<Mutex<Option<Box<dyn MasterPty + Send>>>>;
type SharedWriter = Arc<Mutex<Option<Box<dyn Write + Send>>>>;
type SharedChild = Arc<Mutex<Box<dyn Child + Send + Sync>>>;

/// One running terminal: a shell in a pseudoterminal, inside its scope.
pub struct Terminal {
    pid: u32,
    scope: meltemi_process::Scope,
    master: SharedMaster,
    writer: SharedWriter,
    child: SharedChild,
    ended: Arc<AtomicBool>,
}

impl Terminal {
    /// Starts `shell` in `folder` at `size`, and sends what it prints to
    /// `sink` until it ends.
    ///
    /// # Errors
    ///
    /// The folder is not a directory, the size is empty, or the system could
    /// not open a pseudoterminal, launch the shell or put it in a scope.
    pub fn open(shell: &Shell, cwd: &str, size: Size, sink: Sink) -> Result<Self, TerminalError> {
        let folder = folder(cwd)?;
        Self::spawn(command(shell, &folder), size, sink)
    }

    fn spawn(cmd: CommandBuilder, size: Size, sink: Sink) -> Result<Self, TerminalError> {
        let size = size.to_pty()?;
        if !harden_library_search() {
            return Err(TerminalError::new(
                "spawn",
                "the library search order could not be made safe",
            ));
        }
        let failed = |what: &str, error: &dyn std::fmt::Display| {
            TerminalError::new("spawn", format!("{what}: {error}"))
        };
        // `portable-pty` panics instead of failing when the system has no
        // ConPTY. Meltemi's minimum has it; this keeps a host without it from
        // losing the whole window over a terminal.
        let pair = catch_unwind(AssertUnwindSafe(|| native_pty_system().openpty(size)))
            .map_err(|_| TerminalError::new("spawn", "the system offers no pseudoterminal"))?
            .map_err(|error| failed("opening a pseudoterminal", &error))?;
        // The scope comes before the shell: a scope that cannot be opened is a
        // launch failure, not a shell launched without one (meltemi-process).
        let scope =
            meltemi_process::Scope::new().map_err(|error| failed("opening a scope", &error))?;
        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|error| failed("launching the shell", &error))?;
        // Only the shell keeps the terminal's other end: when it and what it
        // launched are gone, the output reaches its end.
        drop(pair.slave);
        let Some(pid) = child.process_id() else {
            let _ = child.kill();
            return Err(TerminalError::new("spawn", "the shell has no process id"));
        };
        if let Err(error) = scope.adopt_pid(pid) {
            let _ = child.kill();
            return Err(failed("adopting the shell into its scope", &error));
        }
        let reader = pair.master.try_clone_reader();
        let writer = pair.master.take_writer();
        let terminal = Self {
            pid,
            scope,
            master: Arc::new(Mutex::new(Some(pair.master))),
            writer: Arc::new(Mutex::new(None)),
            child: Arc::new(Mutex::new(child)),
            ended: Arc::new(AtomicBool::new(false)),
        };
        // From here on, a failure drops `terminal`, which ends what it started.
        let reader = reader.map_err(|error| failed("reading the terminal", &error))?;
        let writer = writer.map_err(|error| failed("writing to the terminal", &error))?;
        *lock(&terminal.writer) = Some(writer);

        let (exited, exit_code) = mpsc::channel();
        terminal.watch_exit(exited)?;
        pump_output(reader, exit_code, sink)?;
        Ok(terminal)
    }

    /// The thread that notices the shell ending, records how, and then lets go
    /// of the pseudoterminal: on Windows the output only ends when the
    /// pseudoconsole closes, and elsewhere closing it hangs up whatever still
    /// held the terminal.
    fn watch_exit(&self, exited: mpsc::Sender<Option<u32>>) -> Result<(), TerminalError> {
        let child = Arc::clone(&self.child);
        let master = Arc::clone(&self.master);
        let ended = Arc::clone(&self.ended);
        std::thread::Builder::new()
            .name("meltemi-terminal-exit".into())
            .spawn(move || {
                let code = loop {
                    match lock(&child).try_wait() {
                        Ok(Some(status)) => break Some(status.exit_code()),
                        Ok(None) => {}
                        Err(_) => break None,
                    }
                    std::thread::sleep(EXIT_POLL);
                };
                ended.store(true, Ordering::SeqCst);
                let _ = exited.send(code);
                drop(lock(&master).take());
            })
            .map(drop)
            .map_err(|error| {
                TerminalError::new("spawn", format!("starting the exit watch: {error}"))
            })
    }

    /// The shell's process id.
    #[must_use]
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Types `bytes` into the terminal, as if from the keyboard.
    ///
    /// # Errors
    ///
    /// The shell has ended, or the input is larger than one write carries.
    pub fn write(&self, bytes: &[u8]) -> Result<(), TerminalError> {
        if bytes.len() > MAX_WRITE {
            return Err(TerminalError::new(
                "size",
                format!("{} bytes in one write; at most {MAX_WRITE}", bytes.len()),
            ));
        }
        if self.ended.load(Ordering::SeqCst) {
            return Err(TerminalError::ended());
        }
        let mut writer = lock(&self.writer);
        let writer = writer.as_mut().ok_or_else(TerminalError::ended)?;
        writer
            .write_all(bytes)
            .and_then(|()| writer.flush())
            .map_err(|error| match error.kind() {
                ErrorKind::BrokenPipe | ErrorKind::UnexpectedEof => TerminalError::ended(),
                _ => TerminalError::new("io", format!("writing to the terminal: {error}")),
            })
    }

    /// Gives the terminal a new size; the shell and what runs in it are told.
    ///
    /// # Errors
    ///
    /// The size is empty, the shell has ended, or the system refused.
    pub fn resize(&self, size: Size) -> Result<(), TerminalError> {
        let size = size.to_pty()?;
        let master = lock(&self.master);
        let master = master.as_ref().ok_or_else(TerminalError::ended)?;
        master
            .resize(size)
            .map_err(|error| TerminalError::new("io", format!("resizing the terminal: {error}")))
    }

    /// Whether something runs in the terminal besides its shell, which closing
    /// would end (design D5); `None` when it cannot be told, and the surface
    /// then asks every time.
    ///
    /// On Windows the shell's job object counts everything it launched, at
    /// any depth: more than the shell is something running. On macOS and Linux
    /// a program in the foreground takes the terminal's process group from the
    /// shell; one sent to the background does not, and is not seen.
    #[must_use]
    pub fn running(&self) -> Option<bool> {
        if self.ended.load(Ordering::SeqCst) {
            return Some(false);
        }
        if cfg!(windows) {
            return self.scope.processes().ok().flatten().map(|count| count > 1);
        }
        self.foreground_is_not_the_shell()
    }

    #[cfg(unix)]
    fn foreground_is_not_the_shell(&self) -> Option<bool> {
        let master = lock(&self.master);
        let leader = master.as_ref()?.process_group_leader()?;
        Some(u32::try_from(leader).ok()? != self.pid)
    }

    #[cfg(not(unix))]
    #[allow(clippy::unused_self)]
    fn foreground_is_not_the_shell(&self) -> Option<bool> {
        None
    }

    /// Ends the shell and everything it launched. Idempotent, and what
    /// dropping a terminal does.
    pub fn end(&self) {
        // 1. The tree. On Windows this is the job object, and it reaches what
        //    the shell launched at any depth. Elsewhere it is inert, and the
        //    two steps below are what end the tree.
        let _ = self.scope.end();
        // 2. The pseudoterminal. On Windows this closes the pseudoconsole; on
        //    macOS and Linux it is a hangup once every copy of the descriptor
        //    is gone.
        drop(lock(&self.master).take());
        // 3. The shell itself: SIGHUP, then SIGKILL after a grace, off Windows
        //    — and a shell that is the session's leader takes its foreground
        //    job with it. On Windows the job already ended it.
        let _ = lock(&self.child).kill();
        // 4. The input. A write still blocked on it has failed by now, so this
        //    does not wait; if it ever did, the writer goes with its last user.
        if let Ok(mut writer) = self.writer.try_lock() {
            drop(writer.take());
        }
        self.ended.store(true, Ordering::SeqCst);
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.end();
    }
}

/// The thread that moves the output to `sink` until it ends, then says how the
/// shell ended. The bytes are handed over as they come and kept nowhere.
fn pump_output(
    mut reader: Box<dyn Read + Send>,
    exit_code: mpsc::Receiver<Option<u32>>,
    sink: Sink,
) -> Result<(), TerminalError> {
    std::thread::Builder::new()
        .name("meltemi-terminal-output".into())
        .spawn(move || {
            let mut buffer = vec![0u8; 64 * 1024];
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(read) => sink(Output::Bytes(buffer[..read].to_vec())),
                    Err(error) if error.kind() == ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
            // On macOS and Linux the output can end a moment before the exit
            // is noticed; on Windows it ends only after.
            sink(Output::Exited(
                exit_code.recv_timeout(EXIT_GRACE).ok().flatten(),
            ));
        })
        .map(drop)
        .map_err(|error| TerminalError::new("spawn", format!("starting the output pump: {error}")))
}

/// A lock that a panicked holder does not take down with it: everything under
/// these locks is a handle whose state the system keeps, not ours.
fn lock<T: ?Sized>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// One terminal, and the window it belongs to.
struct Entry {
    window: String,
    terminal: Arc<Terminal>,
}

/// The terminals of this process, by id, each bound to its window.
#[derive(Default)]
pub struct Terminals {
    inner: Mutex<Hub>,
}

#[derive(Default)]
struct Hub {
    next: u32,
    open: HashMap<u32, Entry>,
}

impl Terminals {
    /// Opens a terminal for `window`, within its cap.
    ///
    /// # Errors
    ///
    /// The window is at its cap, or the terminal could not open.
    pub fn open(
        &self,
        window: &str,
        shell: &Shell,
        cwd: &str,
        size: Size,
        sink: Sink,
    ) -> Result<u32, TerminalError> {
        // Held across the launch, which takes a few tens of milliseconds:
        // two windows racing for the last place must not both get it.
        let mut hub = lock(&self.inner);
        if hub
            .open
            .values()
            .filter(|entry| entry.window == window)
            .count()
            >= LIMIT_PER_WINDOW
        {
            return Err(TerminalError::limit());
        }
        let terminal = Terminal::open(shell, cwd, size, sink)?;
        hub.next = hub.next.wrapping_add(1);
        let id = hub.next;
        hub.open.insert(
            id,
            Entry {
                window: window.to_owned(),
                terminal: Arc::new(terminal),
            },
        );
        Ok(id)
    }

    /// The terminal `id`, if it belongs to `window`. A terminal of another
    /// window is answered as unknown: windows do not reach each other's.
    fn get(&self, window: &str, id: u32) -> Result<Arc<Terminal>, TerminalError> {
        lock(&self.inner)
            .open
            .get(&id)
            .filter(|entry| entry.window == window)
            .map(|entry| Arc::clone(&entry.terminal))
            .ok_or_else(|| TerminalError::unknown(id))
    }

    /// Types into terminal `id`.
    ///
    /// # Errors
    ///
    /// See [`Terminal::write`]; or the window has no such terminal.
    pub fn write(&self, window: &str, id: u32, bytes: &[u8]) -> Result<(), TerminalError> {
        // The hub is not held while writing: a write can wait on a shell that
        // is not reading, and the other terminals must not wait with it.
        self.get(window, id)?.write(bytes)
    }

    /// Resizes terminal `id`.
    ///
    /// # Errors
    ///
    /// See [`Terminal::resize`]; or the window has no such terminal.
    pub fn resize(&self, window: &str, id: u32, size: Size) -> Result<(), TerminalError> {
        self.get(window, id)?.resize(size)
    }

    /// Whether something runs in terminal `id`; see [`Terminal::running`].
    ///
    /// # Errors
    ///
    /// The window has no such terminal.
    pub fn running(&self, window: &str, id: u32) -> Result<Option<bool>, TerminalError> {
        Ok(self.get(window, id)?.running())
    }

    /// Closes terminal `id`: its shell and everything it launched end.
    ///
    /// # Errors
    ///
    /// The window has no such terminal.
    pub fn close(&self, window: &str, id: u32) -> Result<(), TerminalError> {
        let entry = {
            let mut hub = lock(&self.inner);
            match hub.open.get(&id) {
                Some(entry) if entry.window == window => hub.open.remove(&id),
                _ => None,
            }
        };
        let entry = entry.ok_or_else(|| TerminalError::unknown(id))?;
        // Ended explicitly, outside the hub, rather than left to the last
        // reference: a write in flight holds one.
        entry.terminal.end();
        Ok(())
    }

    /// Closes every terminal of `window`; it is going away.
    pub fn close_window(&self, window: &str) {
        let closing: Vec<Entry> = {
            let mut hub = lock(&self.inner);
            let ids: Vec<u32> = hub
                .open
                .iter()
                .filter(|(_, entry)| entry.window == window)
                .map(|(id, _)| *id)
                .collect();
            ids.iter().filter_map(|id| hub.open.remove(id)).collect()
        };
        for entry in closing {
            entry.terminal.end();
        }
    }

    /// Closes every terminal; the app is exiting.
    pub fn close_all(&self) {
        let closing: Vec<Entry> = lock(&self.inner)
            .open
            .drain()
            .map(|(_, entry)| entry)
            .collect();
        for entry in closing {
            entry.terminal.end();
        }
    }

    /// How many terminals `window` holds.
    #[must_use]
    pub fn count(&self, window: &str) -> usize {
        lock(&self.inner)
            .open
            .values()
            .filter(|entry| entry.window == window)
            .count()
    }
}

/// What `open` answers.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    /// The terminal, for `write`, `resize` and `close`.
    pub id: u32,
    /// The program that runs in it.
    pub shell: String,
    /// The cap, so the surface can say it before it is reached.
    pub limit: usize,
}

/// Opens a terminal in `cwd` for the calling window. Its output arrives on
/// `events`: an `ArrayBuffer` per chunk of bytes, and last an `{ "exit": code }`
/// object, `code` being `null` when the system gave none.
#[tauri::command]
async fn open(
    app: tauri::AppHandle,
    window: tauri::Window,
    cwd: String,
    cols: u16,
    rows: u16,
    events: Channel<InvokeResponseBody>,
) -> Result<Opened, TerminalError> {
    let label = window.label().to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        let shell = shell_to_open()?;
        let sink: Sink = Arc::new(move |output| {
            // A webview that went away does not take the terminal with it; the
            // window's own closing does that.
            let _ = match output {
                Output::Bytes(bytes) => events.send(InvokeResponseBody::Raw(bytes)),
                Output::Exited(code) => events.send(InvokeResponseBody::Json(
                    serde_json::json!({ "exit": code }).to_string(),
                )),
            };
        });
        let id = app
            .state::<Terminals>()
            .open(&label, &shell, &cwd, Size { cols, rows }, sink)?;
        Ok(Opened {
            id,
            shell: shell.program.display().to_string(),
            limit: LIMIT_PER_WINDOW,
        })
    })
    .await
    .map_err(|error| TerminalError::new("io", format!("opening the terminal: {error}")))?
}

/// Types `data` into terminal `id`, as the emulator produced it from the keys.
#[tauri::command]
async fn write(
    app: tauri::AppHandle,
    window: tauri::Window,
    id: u32,
    data: String,
) -> Result<(), TerminalError> {
    let label = window.label().to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Terminals>().write(&label, id, data.as_bytes())
    })
    .await
    .map_err(|error| TerminalError::new("io", format!("writing to the terminal: {error}")))?
}

/// Gives terminal `id` a new size, when the panel changes width.
#[tauri::command]
fn resize(
    app: tauri::AppHandle,
    window: tauri::Window,
    id: u32,
    cols: u16,
    rows: u16,
) -> Result<(), TerminalError> {
    app.state::<Terminals>()
        .resize(window.label(), id, Size { cols, rows })
}

/// Whether something runs in terminal `id` besides its shell: `true`,
/// `false`, or `null` when this platform cannot tell (design D5).
#[tauri::command]
fn running(
    app: tauri::AppHandle,
    window: tauri::Window,
    id: u32,
) -> Result<Option<bool>, TerminalError> {
    app.state::<Terminals>().running(window.label(), id)
}

/// What Settings and the tab need to know of the terminal: the platform's
/// default shell, the one the person chose, and whether the system runs a
/// screen reader (design D4, D6).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalInfo {
    pub default_shell: String,
    pub chosen_shell: Option<String>,
    /// `null` where the system cannot be asked.
    pub screen_reader: Option<bool>,
}

#[tauri::command]
fn info() -> TerminalInfo {
    TerminalInfo {
        default_shell: default_shell().program.display().to_string(),
        chosen_shell: crate::uistate::UiState::load().terminal_shell,
        screen_reader: screen_reader(),
    }
}

/// Whether the system says a screen reader runs (design D6): the flag every
/// Windows screen reader raises. `None` on macOS and Linux, where the
/// desktop has no such question to ask; the person turns the mode on in
/// Settings there.
#[cfg(windows)]
fn screen_reader() -> Option<bool> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETSCREENREADER, SystemParametersInfoW};
    let mut running: windows_sys::core::BOOL = 0;
    // SAFETY: the documented query; `running` is a BOOL that outlives the call,
    // and nothing is written to the system's settings.
    let asked = unsafe {
        SystemParametersInfoW(
            SPI_GETSCREENREADER,
            0,
            std::ptr::from_mut(&mut running).cast(),
            0,
        )
    };
    (asked != 0).then_some(running != 0)
}

#[cfg(not(windows))]
fn screen_reader() -> Option<bool> {
    None
}

/// The longest address a terminal's link may open.
const MAX_LINK: usize = 2048;

/// A link printed in a terminal that may be opened in the person's browser:
/// a web address, whole, with nothing in it that an opener could read as
/// another argument or a command (design D5). Anything else is refused.
fn browser_link(url: &str) -> Option<&str> {
    let web = url.starts_with("https://") || url.starts_with("http://");
    let plain = !url.chars().any(|c| {
        c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '`' | '<' | '>' | '^')
    });
    (web && plain
        && url.len() <= MAX_LINK
        && url
            .split_once("://")
            .is_some_and(|(_, host)| !host.is_empty()))
    .then_some(url)
}

/// Opens a link of a terminal in the person's browser, with the system's
/// opener. The surface asks only on the person's gesture: Ctrl+click, or
/// Cmd+click on macOS (design D5). The daemon is not involved.
#[tauri::command]
fn open_link(url: String) -> Result<(), TerminalError> {
    let url = browser_link(&url).ok_or_else(|| TerminalError::new("link", "not a web address"))?;
    let opener = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener)
        .arg(url)
        .spawn()
        .map(drop)
        .map_err(|error| TerminalError::new("link", format!("opening the browser: {error}")))
}

/// Closes terminal `id`: its shell and what it launched end.
#[tauri::command]
async fn close(app: tauri::AppHandle, window: tauri::Window, id: u32) -> Result<(), TerminalError> {
    let label = window.label().to_owned();
    tauri::async_runtime::spawn_blocking(move || app.state::<Terminals>().close(&label, id))
        .await
        .map_err(|error| TerminalError::new("io", format!("closing the terminal: {error}")))?
}

/// The plugin that holds the terminals of this process.
///
/// A plugin and not four more app commands because Tauri checks a plugin's
/// commands against the capabilities: nothing reaches them unless a capability
/// names them, window by window.
#[must_use]
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new(PLUGIN)
        .invoke_handler(tauri::generate_handler![
            open, write, resize, close, open_link, running, info
        ])
        .setup(|app, _api| {
            app.manage(Terminals::default());
            Ok(())
        })
        .on_event(|app, event| match event {
            // A terminal dies with its window (design D2).
            tauri::RunEvent::WindowEvent {
                label,
                event: tauri::WindowEvent::Destroyed,
                ..
            } => app.state::<Terminals>().close_window(label),
            tauri::RunEvent::Exit => app.state::<Terminals>().close_all(),
            _ => {}
        })
        // A page that loads again — a reload — is a new page with no
        // terminals of its own: the ones the last page held have nobody left
        // to show them or to close them, and a shell nobody can see is what
        // this module must never leave behind.
        .on_page_load(|webview, payload| {
            if payload.event() == tauri::webview::PageLoadEvent::Started
                && let Some(terminals) = webview.try_state::<Terminals>()
            {
                terminals.close_window(webview.window().label());
            }
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn vars(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let map: HashMap<String, OsString> = pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), OsString::from(value)))
            .collect();
        move |name| map.get(name).cloned()
    }

    #[test]
    fn on_windows_the_default_is_pwsh_when_installed_and_windows_powershell_otherwise() {
        let installed = tempfile::tempdir().expect("a temp dir");
        std::fs::write(installed.path().join("pwsh.exe"), b"").expect("a stand-in pwsh");
        let path = std::env::join_paths([installed.path()]).expect("a PATH");
        let with = default_for(
            Platform::Windows,
            &vars(&[
                ("PATH", path.to_str().expect("utf-8")),
                ("SystemRoot", r"C:\Win"),
            ]),
        );
        assert_eq!(with.program, installed.path().join("pwsh.exe"));
        assert_eq!(with.args, vec![OsString::from("-NoLogo")]);

        let without = default_for(Platform::Windows, &vars(&[("SystemRoot", r"C:\Win")]));
        assert_eq!(
            without.program,
            PathBuf::from(r"C:\Win").join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
            "by its full path, never looked up by name"
        );
    }

    #[test]
    fn a_relative_path_entry_is_never_where_the_shell_comes_from() {
        // A relative entry resolves against this process's current directory,
        // which can be a cloned repository with a `pwsh.exe` of its own.
        let here = tempfile::tempdir().expect("a temp dir");
        std::fs::create_dir(here.path().join("bin")).expect("a dir");
        std::fs::write(here.path().join("bin").join("pwsh.exe"), b"").expect("a planted pwsh");
        let found = absolute_on_path(Some(OsStr::new("bin")), "pwsh.exe");
        assert_eq!(found, None, "the relative entry was searched");
    }

    #[test]
    fn on_macos_and_linux_the_default_is_the_absolute_shell_or_sh() {
        let zsh = default_for(Platform::MacOs, &vars(&[("SHELL", "/bin/zsh")]));
        assert_eq!(zsh.program, PathBuf::from("/bin/zsh"));
        assert_eq!(
            zsh.args,
            vec![OsString::from("-l")],
            "a login shell on macOS"
        );

        let bash = default_for(Platform::OtherUnix, &vars(&[("SHELL", "/usr/bin/bash")]));
        assert_eq!(bash.program, PathBuf::from("/usr/bin/bash"));
        assert!(bash.args.is_empty(), "not a login shell on Linux");

        for shell in [vars(&[]), vars(&[("SHELL", "zsh")])] {
            let fallback = default_for(Platform::OtherUnix, &shell);
            assert_eq!(
                fallback.program,
                PathBuf::from("/bin/sh"),
                "a missing or bare SHELL falls back to /bin/sh"
            );
        }
    }

    #[test]
    fn the_system_is_asked_whether_a_screen_reader_runs_where_it_can_be() {
        // Its answer depends on the machine; that there is one does not.
        assert_eq!(screen_reader().is_some(), cfg!(windows));
    }

    #[test]
    fn the_shell_chosen_in_settings_is_a_program_by_its_full_path() {
        assert_eq!(chosen_shell(None), Ok(None), "no choice is the default");
        assert_eq!(
            chosen_shell(Some("  ")),
            Ok(None),
            "an emptied field is the default"
        );
        let program = tempfile::NamedTempFile::new().expect("a stand-in program");
        let path = program.path().display().to_string();
        assert_eq!(
            chosen_shell(Some(&path))
                .expect("a program by its full path")
                .map(|shell| shell.program),
            Some(program.path().to_path_buf())
        );
        for bad in ["pwsh", "bin/zsh", "/no/such/program", "C:\\no\\such.exe"] {
            assert_eq!(chosen_shell(Some(bad)).unwrap_err().kind, "shell", "{bad}");
        }
        let folder = tempfile::tempdir().expect("a folder");
        let folder = folder.path().display().to_string();
        assert_eq!(
            chosen_shell(Some(&folder)).unwrap_err().kind,
            "shell",
            "a folder is not a program"
        );
    }

    // Scenario: El shell no se toma del proyecto
    #[test]
    fn the_shell_is_never_read_from_a_project() {
        // The only place the shell comes from is the person's state in their
        // data folder, or the platform. The module reads no project file: not
        // `.meltemi/`, not a configuration, not anything under the folder the
        // terminal opens in.
        let source = include_str!("terminal.rs");
        let body = source
            .split("#[cfg(test)]")
            .next()
            .expect("the module before its tests");
        let code: String = body
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for project in [".meltemi", "config.toml", "Config::load", "read_to_string"] {
            assert!(
                !code.contains(project),
                "the terminal module reads `{project}`"
            );
        }
        assert!(
            code.contains("crate::uistate::UiState::load()"),
            "the chosen shell is read from the person's own state"
        );
    }

    #[test]
    fn meltemis_own_variables_never_reach_the_shell() {
        let mut cmd = CommandBuilder::new("shell");
        cmd.env("MELTEMI_ENDPOINT", "a pipe");
        cmd.env("meltemi_lead_session_token", "a token");
        cmd.env("NOT_MELTEMI_X", "kept");
        cmd.env("MELTEMI", "kept: not the prefix");
        without_reserved(&mut cmd);
        assert_eq!(cmd.get_env("MELTEMI_ENDPOINT"), None);
        assert_eq!(
            cmd.get_env("meltemi_lead_session_token"),
            None,
            "in any case"
        );
        assert_eq!(cmd.get_env("NOT_MELTEMI_X"), Some(OsStr::new("kept")));
        assert_eq!(
            cmd.get_env("MELTEMI"),
            Some(OsStr::new("kept: not the prefix"))
        );
    }

    #[test]
    fn the_shell_is_told_what_draws_its_screen() {
        let shell = Shell {
            program: PathBuf::from("shell"),
            args: Vec::new(),
        };
        let here = std::env::temp_dir();
        let cmd = command(&shell, &here);
        assert_eq!(cmd.get_env("TERM"), Some(OsStr::new("xterm-256color")));
        assert_eq!(cmd.get_env("TERM_PROGRAM"), Some(OsStr::new("meltemi")));
        assert_eq!(cmd.get_cwd(), Some(&here.clone().into_os_string()));
        // The person's environment is the base: PATH is still there.
        assert!(
            cmd.get_env("PATH").is_some(),
            "the environment is the person's"
        );
    }

    #[test]
    fn an_empty_size_is_refused_and_an_absurd_one_is_bounded() {
        assert_eq!(
            Size { cols: 0, rows: 24 }.to_pty().unwrap_err().kind,
            "size"
        );
        assert_eq!(
            Size { cols: 80, rows: 0 }.to_pty().unwrap_err().kind,
            "size"
        );
        let bounded = Size {
            cols: u16::MAX,
            rows: u16::MAX,
        }
        .to_pty()
        .expect("bounded, not refused");
        assert_eq!((bounded.cols, bounded.rows), (MAX_CELLS, MAX_CELLS));
    }

    #[test]
    fn a_folder_must_exist_and_be_named_absolutely() {
        assert_eq!(folder("relative/dir").unwrap_err().kind, "folder");
        let missing = std::env::temp_dir().join("meltemi-terminal-no-such-folder");
        assert_eq!(
            folder(&missing.display().to_string()).unwrap_err().kind,
            "folder"
        );
        let file = tempfile::NamedTempFile::new().expect("a temp file");
        assert_eq!(
            folder(&file.path().display().to_string()).unwrap_err().kind,
            "folder"
        );
        let dir = tempfile::tempdir().expect("a temp dir");
        assert_eq!(
            folder(&dir.path().display().to_string()).unwrap(),
            dir.path()
        );
    }

    #[test]
    fn only_a_whole_web_address_opens_in_the_browser() {
        for good in [
            "https://meltemi.dev/docs",
            "http://localhost:5173/",
            "https://example.com/search?q=a&page=2#top",
        ] {
            assert_eq!(browser_link(good), Some(good), "{good}");
        }
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "ftp://example.com/x",
            "https://example.com/a b",
            "https://example.com/\"--x",
            "https://example.com/`calc`",
            "https://example.com/^x",
            "https://example.com/\u{7}",
            "https://",
            "C:\\Windows\\System32\\calc.exe",
        ] {
            assert_eq!(browser_link(bad), None, "{bad}");
        }
        let long = format!("https://example.com/{}", "a".repeat(MAX_LINK));
        assert_eq!(browser_link(&long), None, "an address too long to be one");
    }

    // Scenario: Nada queda en disco
    #[test]
    fn the_terminal_writes_nothing_down_and_logs_nothing() {
        // The host's half of the scenario: what the terminal carries is handed
        // to the sink and nowhere else. No file is written, nothing is traced
        // or printed in this module, outside its tests.
        let source = include_str!("terminal.rs");
        let body = source
            .split("#[cfg(test)]")
            .next()
            .expect("the module before its tests");
        for forbidden in [
            "tracing::",
            "log::",
            "println!",
            "eprintln!",
            "dbg!",
            "std::fs::",
            "File::create",
            "OpenOptions",
        ] {
            assert!(
                !body.contains(forbidden),
                "the terminal module uses `{forbidden}`: what a terminal carries is not kept"
            );
        }
    }

    /// What a test terminal printed, and how it ended.
    #[derive(Default)]
    struct Seen {
        bytes: Vec<u8>,
        exited: Option<Option<u32>>,
    }

    fn recorder() -> (Arc<Mutex<Seen>>, Sink) {
        let seen = Arc::new(Mutex::new(Seen::default()));
        let into = Arc::clone(&seen);
        let sink: Sink = Arc::new(move |output| {
            let mut seen = lock(&into);
            match output {
                Output::Bytes(bytes) => seen.bytes.extend_from_slice(&bytes),
                Output::Exited(code) => seen.exited = Some(code),
            }
        });
        (seen, sink)
    }

    fn text(seen: &Arc<Mutex<Seen>>) -> String {
        String::from_utf8_lossy(&lock(seen).bytes).into_owned()
    }

    fn within(limit: Duration, mut condition: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + limit;
        while Instant::now() < deadline {
            if condition() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        condition()
    }

    /// Plays the emulator's part where the system asks it something: ConPTY
    /// asks where the cursor is and waits for the answer before the shell's
    /// output flows. xterm.js answers by itself; a test answers here.
    fn answer_the_cursor_question(terminal: &Terminal, seen: &Arc<Mutex<Seen>>) {
        let asked = within(Duration::from_secs(10), || {
            lock(seen).bytes.windows(4).any(|w| w == b"\x1b[6n")
        });
        if asked {
            terminal
                .write(b"\x1b[1;1R")
                .expect("answering the cursor question");
        }
    }

    fn sh_line(line: &str) -> Vec<u8> {
        let mut bytes = line.as_bytes().to_vec();
        bytes.push(if cfg!(windows) { b'\r' } else { b'\n' });
        bytes
    }

    /// A shell that runs no profile and no AutoRun of the person's.
    fn quiet_shell() -> Shell {
        if cfg!(windows) {
            let root = std::env::var_os("SystemRoot")
                .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
            Shell {
                program: root.join(r"System32\cmd.exe"),
                args: vec!["/d".into()],
            }
        } else {
            Shell {
                program: PathBuf::from("/bin/sh"),
                args: Vec::new(),
            }
        }
    }

    fn opened(dir: &Path) -> (Terminal, Arc<Mutex<Seen>>) {
        let (seen, sink) = recorder();
        // Wide, so that no line a test looks for is wrapped by the system.
        let terminal = Terminal::open(
            &quiet_shell(),
            &dir.display().to_string(),
            Size {
                cols: 240,
                rows: 40,
            },
            sink,
        )
        .expect("the terminal opens");
        answer_the_cursor_question(&terminal, &seen);
        (terminal, seen)
    }

    // Scenario: La terminal se abre en la carpeta de la sesión
    #[test]
    fn the_terminal_opens_in_the_sessions_folder_with_its_environment() {
        // Runs on every platform: cmd.exe on Windows, /bin/sh elsewhere (not
        // run on macOS or Linux when this was written; their CI runs it).
        let dir = tempfile::tempdir().expect("a session folder");
        let (terminal, seen) = opened(dir.path());
        // Typed and printed differ: the typed line names the variables, the
        // printed one carries their values between brackets.
        let (folder_line, program_line) = if cfg!(windows) {
            ("echo [%CD%]", "echo [%TERM_PROGRAM%]")
        } else {
            ("echo \"[$(pwd -P)]\"", "echo \"[$TERM_PROGRAM]\"")
        };
        terminal.write(&sh_line(folder_line)).expect("typing");
        terminal.write(&sh_line(program_line)).expect("typing");
        let canonical = dir.path().canonicalize().expect("canonical");
        let expected: Vec<String> = [dir.path(), canonical.as_path()]
            .iter()
            .map(|path| format!("[{}]", path.display()))
            .collect();
        assert!(
            within(Duration::from_secs(10), || {
                let printed = text(&seen);
                expected.iter().any(|line| printed.contains(line)) && printed.contains("[meltemi]")
            }),
            "the shell did not report the session's folder and TERM_PROGRAM; it printed:\n{}",
            text(&seen)
        );
        drop(terminal);
    }

    #[test]
    fn a_shell_that_exits_says_so_last_and_takes_no_more_input() {
        let dir = tempfile::tempdir().expect("a folder");
        let (terminal, seen) = opened(dir.path());
        terminal.write(&sh_line("exit 3")).expect("typing");
        assert!(
            within(Duration::from_secs(10), || lock(&seen).exited.is_some()),
            "the end of the shell was never handed over; it printed:\n{}",
            text(&seen)
        );
        assert_eq!(
            lock(&seen).exited,
            Some(Some(3)),
            "with the shell's own exit code"
        );
        assert_eq!(terminal.write(b"x").unwrap_err().kind, "ended");
        assert_eq!(
            terminal
                .resize(Size { cols: 90, rows: 30 })
                .unwrap_err()
                .kind,
            "ended"
        );
    }

    #[cfg(windows)]
    fn alive(pid: u32) -> bool {
        use windows_sys::Win32::Foundation::{CloseHandle, STATUS_PENDING};
        use windows_sys::Win32::System::Threading::{
            GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        // SAFETY: a plain call with a checked return, closed below.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            return false;
        }
        let mut code = 0u32;
        // SAFETY: the handle is open; `code` outlives the call.
        let read = unsafe { GetExitCodeProcess(handle, &raw mut code) };
        // SAFETY: closing the handle opened above.
        unsafe {
            let _ = CloseHandle(handle);
        }
        #[allow(clippy::cast_sign_loss)]
        let still = STATUS_PENDING as u32;
        read != 0 && code == still
    }

    #[cfg(not(windows))]
    fn alive(pid: u32) -> bool {
        // A process that is gone has no line; one that ended and waits to be
        // reaped is a zombie (`Z`), which is not running either.
        std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .output()
            .is_ok_and(|out| {
                let state = String::from_utf8_lossy(&out.stdout);
                let state = state.trim();
                !state.is_empty() && !state.starts_with('Z')
            })
    }

    /// The processes whose parent is `parent`.
    fn children_of(parent: u32) -> Vec<u32> {
        let output = if cfg!(windows) {
            std::process::Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-Command",
                    &format!(
                        "Get-CimInstance Win32_Process -Filter \"ParentProcessId={parent}\" | \
                         ForEach-Object {{ $_.ProcessId }}"
                    ),
                ])
                .output()
        } else {
            std::process::Command::new("pgrep")
                .args(["-P", &parent.to_string()])
                .output()
        };
        output
            .map(|out| {
                String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .filter_map(|line| line.trim().parse().ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    // Scenario: Cerrar termina lo que corría
    #[test]
    fn closing_ends_the_shell_and_what_it_was_running() {
        // A harmless program that waits: `ping` to the loopback on Windows,
        // the same one the process-scope tests use, and `sleep` elsewhere (not
        // run on macOS or Linux when this was written; their CI runs it).
        let dir = tempfile::tempdir().expect("a folder");
        let (terminal, seen) = opened(dir.path());
        let shell = terminal.pid();
        let running = if cfg!(windows) {
            "ping -n 60 127.0.0.1"
        } else {
            "sleep 60"
        };
        terminal.write(&sh_line(running)).expect("typing");
        let mut grandchildren = Vec::new();
        assert!(
            within(Duration::from_secs(15), || {
                grandchildren = children_of(shell);
                !grandchildren.is_empty()
            }),
            "the shell never launched the program this test is about; it printed:\n{}",
            text(&seen)
        );

        let started = Instant::now();
        terminal.end();
        for pid in grandchildren.iter().chain(std::iter::once(&shell)) {
            assert!(
                within(Duration::from_secs(10), || !alive(*pid)),
                "process {pid} outlived the terminal that was closed"
            );
        }
        assert!(
            within(Duration::from_secs(10), || lock(&seen).exited.is_some()),
            "the output never ended after the terminal closed"
        );
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "closing took {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn a_resize_reaches_what_runs_in_the_terminal() {
        // Windows PowerShell, without a profile, reports the size it sees. On
        // macOS and Linux `stty size` does (not run there when this was
        // written; their CI runs it).
        let dir = tempfile::tempdir().expect("a folder");
        let (seen, sink) = recorder();
        let shell = if cfg!(windows) {
            let root = std::env::var_os("SystemRoot")
                .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
            Shell {
                program: root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
                args: vec!["-NoLogo".into(), "-NoProfile".into()],
            }
        } else {
            quiet_shell()
        };
        let terminal = Terminal::open(
            &shell,
            &dir.path().display().to_string(),
            Size { cols: 80, rows: 24 },
            sink,
        )
        .expect("the terminal opens");
        answer_the_cursor_question(&terminal, &seen);
        terminal
            .resize(Size {
                cols: 117,
                rows: 33,
            })
            .expect("the terminal resizes");
        let ask = if cfg!(windows) {
            "echo \"size=$($Host.UI.RawUI.WindowSize.Width)x$($Host.UI.RawUI.WindowSize.Height)\""
        } else {
            "echo \"size=$(stty size | tr ' ' x)\""
        };
        terminal.write(&sh_line(ask)).expect("typing");
        let expected = if cfg!(windows) {
            "size=117x33"
        } else {
            "size=33x117"
        };
        assert!(
            within(Duration::from_secs(20), || text(&seen).contains(expected)),
            "the new size did not reach the shell; it printed:\n{}",
            text(&seen)
        );
    }

    // Scenario: Cerrar termina lo que corría
    #[test]
    fn the_terminal_says_when_something_runs_besides_its_shell() {
        // Windows counts the shell's job; macOS and Linux read the terminal's
        // foreground (not run there when this was written; their CI runs it).
        let dir = tempfile::tempdir().expect("a folder");
        let (terminal, seen) = opened(dir.path());
        assert!(
            within(Duration::from_secs(10), || terminal.running()
                == Some(false)),
            "an idle shell is said to be running something: {:?}",
            terminal.running()
        );
        let busy = if cfg!(windows) {
            "ping -n 60 127.0.0.1"
        } else {
            "sleep 60"
        };
        terminal.write(&sh_line(busy)).expect("typing");
        assert!(
            within(Duration::from_secs(15), || terminal.running() == Some(true)),
            "a shell running a program is said to be idle; it printed:\n{}",
            text(&seen)
        );
        terminal.end();
        assert_eq!(
            terminal.running(),
            Some(false),
            "an ended terminal runs nothing"
        );
    }

    // Scenario: El tope de terminales se dice
    #[test]
    fn a_window_holds_four_terminals_and_the_refusal_says_so() {
        let dir = tempfile::tempdir().expect("a folder");
        let cwd = dir.path().display().to_string();
        let terminals = Terminals::default();
        let size = Size { cols: 80, rows: 24 };
        let mut ids = Vec::new();
        for _ in 0..LIMIT_PER_WINDOW {
            let (_, sink) = recorder();
            ids.push(
                terminals
                    .open("main", &quiet_shell(), &cwd, size, sink)
                    .expect("within the cap"),
            );
        }
        let (_, sink) = recorder();
        let refused = terminals
            .open("main", &quiet_shell(), &cwd, size, sink)
            .expect_err("one past the cap");
        assert_eq!(refused.kind, "limit");
        assert_eq!(
            refused.limit,
            Some(LIMIT_PER_WINDOW),
            "the refusal carries the cap"
        );
        assert_eq!(terminals.count("main"), LIMIT_PER_WINDOW);

        // The cap is per window, and a window does not reach another's.
        let (_, sink) = recorder();
        let other = terminals
            .open("second", &quiet_shell(), &cwd, size, sink)
            .expect("another window has its own cap");
        assert_eq!(terminals.close("main", other).unwrap_err().kind, "unknown");
        assert_eq!(
            terminals.write("main", other, b"x").unwrap_err().kind,
            "unknown"
        );

        // Closing one frees its place.
        terminals.close("main", ids[0]).expect("closing");
        assert_eq!(terminals.close("main", ids[0]).unwrap_err().kind, "unknown");
        let (_, sink) = recorder();
        terminals
            .open("main", &quiet_shell(), &cwd, size, sink)
            .expect("a freed place can be taken");

        terminals.close_window("main");
        assert_eq!(terminals.count("main"), 0);
        assert_eq!(
            terminals.count("second"),
            1,
            "closing a window leaves the others"
        );
        terminals.close_all();
        assert_eq!(terminals.count("second"), 0);
    }
}
