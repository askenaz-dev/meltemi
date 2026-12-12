// SPDX-License-Identifier: Apache-2.0

//! Applying an update the way its piece was installed (actualizar-desde-el-
//! cliente design D7).
//!
//! Only what Meltemi installed in a way it can redo is touched: the core in its
//! own folder, the desktop through its own installer, the Diagrams CLI through
//! npm. A package manager's files are its own — the command is shown, never
//! run. Replacing the core ends the sessions the daemon holds, so they are
//! named and a person confirms before the daemon is stopped.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Serialize;

use super::check::{Action, Row};
use super::installed::{Channel, Piece, find_on_path};
use super::run::bounded;
use super::source::{Curl, Fetch, Sources};
use super::verify::{Attestation, Refused, download_verified, gh};

/// How long `npm install --global` may take.
pub const NPM_BUDGET: Duration = Duration::from_secs(600);
/// How long unpacking the core may take.
pub const UNPACK_BUDGET: Duration = Duration::from_secs(120);
/// How long the daemon gets to stop answering after it is asked to shut down.
pub const STOP_BUDGET: Duration = Duration::from_secs(15);

/// The four binaries of the core archive, without the platform's suffix.
pub const CORE_BINARIES: [&str; 4] = [
    "meltemi",
    "meltemid",
    "meltemi-claude-acp",
    "meltemi-codex-acp",
];

/// What applying did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Outcome {
    /// Applied here.
    Done { message: String },
    /// The installer was opened: the surface should close, so the installer
    /// can replace its files.
    InstallerOpened { message: String },
    /// Downloaded and verified; the user runs this (the deb needs sudo).
    RunThis { message: String, command: String },
    /// Not applied from Meltemi: a manager's command, a bundle, a build tree or
    /// the releases page.
    NotHere {
        message: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        command: Option<String>,
    },
}

/// Why it was not applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyError {
    /// The download did not match its release.
    Refused(Refused),
    /// Sessions are alive and replacing the core would end them: a person must
    /// confirm (update-channel, "Nada se instala sin que el usuario lo pida").
    SessionsAlive(Vec<String>),
    /// It failed; nothing was left half-replaced.
    Failed(String),
}

impl std::fmt::Display for ApplyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(why) => write!(f, "{why}"),
            Self::SessionsAlive(sessions) => write!(
                f,
                "replacing the core stops the daemon, which ends {} live session(s): {}",
                sessions.len(),
                sessions.join(", ")
            ),
            Self::Failed(why) => write!(f, "{why}"),
        }
    }
}

/// The local daemon, as far as a core replacement needs it.
pub trait Daemon {
    /// The live sessions, named for a person; empty when no daemon answers.
    ///
    /// # Errors
    ///
    /// When a daemon answers but its sessions cannot be read: the caller must
    /// then not stop it, since it cannot say what would end.
    fn live_sessions(&mut self) -> Result<Vec<String>, String>;
    /// Asks it to shut down and waits until it no longer answers.
    ///
    /// # Errors
    ///
    /// When it keeps answering.
    fn stop(&mut self) -> Result<(), String>;
}

/// What applying needs from its surroundings.
pub struct Context<'a> {
    pub fetch: &'a dyn Fetch,
    pub sources: &'a Sources,
    pub data_dir: &'a Path,
    /// `gh`, to verify the attestation.
    pub gh: Option<&'a Path>,
    pub daemon: &'a mut dyn Daemon,
    /// A person already confirmed that live sessions may end.
    pub sessions_confirmed: bool,
}

/// Applies `row` (design D7).
///
/// # Errors
///
/// [`ApplyError`]; a core replacement that fails part-way restores what it had
/// replaced before returning.
pub fn apply(row: &Row, ctx: &mut Context<'_>) -> Result<Outcome, ApplyError> {
    let not_here = |message: &str| {
        Ok(Outcome::NotHere {
            message: message.to_string(),
            command: row.command.clone(),
        })
    };
    match row.action {
        Action::Command => return not_here("updated by its package manager"),
        Action::WithBundle => return not_here("updated with its Forge bundle"),
        Action::FromSource => return not_here("built from source: pull and build"),
        Action::ReleasesPage => return not_here("install it again from the releases page"),
        Action::Apply => {}
    }
    let latest = row
        .latest
        .as_ref()
        .ok_or_else(|| ApplyError::Failed("its latest version is not known yet".into()))?;
    match (row.piece, row.channel) {
        (Piece::DiagramsCli, Channel::Npm) => npm_install(&latest.to_string()),
        (Piece::Core, Channel::Archive) => {
            let tag = tag_of(row)?;
            replace_core(row, tag, ctx)
        }
        (Piece::Desktop, Channel::Msi | Channel::MacApp) => {
            stage(row, ctx.fetch, ctx.sources, ctx.data_dir, ctx.gh)?.open(row)
        }
        (Piece::Desktop, Channel::Deb) => {
            let file = fetch_verified(ctx, tag_of(row)?, "meltemi-desktop-Linux.deb")?;
            Ok(Outcome::RunThis {
                message: format!(
                    "the package of {latest} is downloaded and verified{}; installing it needs your password",
                    attested(&file.attestation)
                ),
                command: format!("sudo apt install {}", file.path.display()),
            })
        }
        _ => not_here("Meltemi cannot apply this one"),
    }
}

/// A verified installer held by the native host until the surface confirms
/// that the same local workspace is still idle. Never accepts paths from IPC.
pub struct PreparedInstaller {
    row: Row,
    file: super::verify::Downloaded,
}

fn stage(
    row: &Row,
    fetch: &dyn Fetch,
    sources: &Sources,
    data: &Path,
    gh: Option<&Path>,
) -> Result<PreparedInstaller, ApplyError> {
    let asset = match (row.piece, row.channel) {
        (Piece::Desktop, Channel::Msi) => "meltemi-desktop-Windows.msi",
        (Piece::Desktop, Channel::MacApp) => "meltemi-desktop-macOS.dmg",
        _ => return Err(ApplyError::Failed("unsupported desktop channel".into())),
    };
    if !row.is_offered()
        || !matches!((&row.installed, &row.latest), (Some(old), Some(new)) if new > old)
    {
        return Err(ApplyError::Failed("no newer desktop version".into()));
    }
    let file = download_verified(fetch, sources, tag_of(row)?, asset, data, gh)
        .map_err(ApplyError::Refused)?;
    Ok(PreparedInstaller {
        row: row.clone(),
        file,
    })
}

/// Download using the same sources and attestation policy as manual updates.
///
/// # Errors
/// Rejects unavailable releases, unsupported channels and failed verification.
pub fn prepare_installer(row: &Row, data: &Path) -> Result<PreparedInstaller, ApplyError> {
    let sources = Sources::from_env();
    stage(
        row,
        &Curl::system(&sources),
        &sources,
        data,
        gh().as_deref(),
    )
}

impl PreparedInstaller {
    fn verify(&self, current: &Row) -> Result<(), ApplyError> {
        if current != &self.row {
            return Err(ApplyError::Failed(
                "the desktop release or installation changed".into(),
            ));
        }
        let actual = super::verify::sha256_file(&self.file.path)
            .map_err(|e| ApplyError::Failed(e.to_string()))?;
        if actual != self.file.checksum {
            return Err(ApplyError::Refused(Refused::Mismatch {
                expected: self.file.checksum.clone(),
                actual,
            }));
        }
        Ok(())
    }

    /// Consume the staged file exactly once and ask the OS for confirmation.
    ///
    /// # Errors
    /// Fails if the row or file changed or the system cannot open the installer.
    pub fn open(self, current: &Row) -> Result<Outcome, ApplyError> {
        self.verify(current)?;
        let path = self.file.path.to_string_lossy();
        let message = if current.channel == Channel::Msi {
            open_detached(&msiexec(), &["/i", &path])?;
            "the installer is open"
        } else {
            open_detached(Path::new("/usr/bin/open"), &[&path])?;
            "the disk image is open. Drag Meltemi to Applications"
        };
        Ok(Outcome::InstallerOpened {
            message: format!("{message}{}", attested(&self.file.attestation)),
        })
    }
}

fn tag_of(row: &Row) -> Result<&str, ApplyError> {
    row.tag
        .as_deref()
        .ok_or_else(|| ApplyError::Failed("the release to download from is not known".into()))
}

fn attested(attestation: &Attestation) -> &'static str {
    match attestation {
        Attestation::Verified => ", checksum and attestation verified",
        Attestation::NotChecked => {
            ", checksum verified (attestation not checked: gh is not installed)"
        }
    }
}

fn fetch_verified(
    ctx: &Context<'_>,
    tag: &str,
    asset: &str,
) -> Result<super::verify::Downloaded, ApplyError> {
    download_verified(ctx.fetch, ctx.sources, tag, asset, ctx.data_dir, ctx.gh)
        .map_err(ApplyError::Refused)
}

/// The core archive of this platform.
#[must_use]
pub fn core_archive() -> &'static str {
    if cfg!(windows) {
        "meltemi-Windows.zip"
    } else if cfg!(target_os = "macos") {
        "meltemi-macOS.tar.gz"
    } else {
        "meltemi-Linux.tar.gz"
    }
}

fn exe_name(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_string()
    }
}

/// The core in its own folder (design D7, "El núcleo en su carpeta").
fn replace_core(row: &Row, tag: &str, ctx: &mut Context<'_>) -> Result<Outcome, ApplyError> {
    let dir = row
        .path
        .parent()
        .ok_or_else(|| ApplyError::Failed("the core's folder is not known".into()))?
        .to_path_buf();
    // Ask before downloading anything: a person who says no should not wait
    // for a download first.
    if !ctx.sessions_confirmed {
        let live = ctx.daemon.live_sessions().map_err(|why| {
            ApplyError::Failed(format!(
                "the daemon's live sessions could not be read ({why}); nothing was stopped"
            ))
        })?;
        if !live.is_empty() {
            return Err(ApplyError::SessionsAlive(live));
        }
    }
    let archive = fetch_verified(ctx, tag, core_archive())?;
    let staging = dir.join(format!(".meltemi-update-{tag}"));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)
        .map_err(|e| ApplyError::Failed(format!("{}: {e}", staging.display())))?;
    let result = unpack(&archive.path, &staging).and_then(|()| {
        for stem in CORE_BINARIES {
            if !staging.join(exe_name(stem)).is_file() {
                return Err(ApplyError::Failed(format!(
                    "the archive has no {}: refusing a partial update",
                    exe_name(stem)
                )));
            }
        }
        ctx.daemon.stop().map_err(ApplyError::Failed)?;
        swap(&dir, &staging, &CORE_BINARIES.map(exe_name))
    });
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_file(&archive.path);
    result?;
    Ok(Outcome::Done {
        message: format!(
            "the core in {} is now {}{}; the daemon starts again on its next use",
            dir.display(),
            row.latest
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            attested(&archive.attestation)
        ),
    })
}

/// Unpacks with the system's `tar` (Windows' own reads zip).
fn unpack(archive: &Path, into: &Path) -> Result<(), ApplyError> {
    let tar = system_tar()
        .ok_or_else(|| ApplyError::Failed("this system has no tar to unpack with".into()))?;
    let archive = archive.to_string_lossy().into_owned();
    let into_text = into.to_string_lossy().into_owned();
    let said = bounded(&tar, &["-xf", &archive, "-C", &into_text], UNPACK_BUDGET)
        .map_err(|e| ApplyError::Failed(format!("tar: {e}")))?;
    if !said.status.success() {
        return Err(ApplyError::Failed(format!(
            "tar could not unpack: {}",
            said.last_line()
        )));
    }
    #[cfg(unix)]
    for stem in CORE_BINARIES {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(into.join(stem), std::fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

fn system_tar() -> Option<PathBuf> {
    if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let shipped = PathBuf::from(root).join("System32").join("tar.exe");
        return shipped.is_file().then_some(shipped);
    }
    find_on_path(&["tar"])
}

/// Moves each staged binary over its installed one. The installed one is first
/// renamed aside to `<name>.old` — Windows lets a running executable be
/// renamed, never overwritten — and a failure part-way puts every renamed one
/// back (update-channel, "Un reemplazo que falla a medias vuelve atrás").
pub fn swap(dir: &Path, staging: &Path, names: &[String]) -> Result<(), ApplyError> {
    let mut done: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    for name in names {
        let target = dir.join(name);
        let staged = staging.join(name);
        let aside = if target.exists() {
            let aside = free_aside(&target);
            if let Err(error) = std::fs::rename(&target, &aside) {
                restore(&done);
                return Err(ApplyError::Failed(format!(
                    "{name} could not be moved aside ({error}); nothing was changed"
                )));
            }
            Some(aside)
        } else {
            None
        };
        if let Err(error) = std::fs::rename(&staged, &target) {
            if let Some(aside) = &aside {
                let _ = std::fs::rename(aside, &target);
            }
            restore(&done);
            return Err(ApplyError::Failed(format!(
                "{name} could not be replaced ({error}); every binary was put back"
            )));
        }
        done.push((target, aside));
    }
    Ok(())
}

fn free_aside(target: &Path) -> PathBuf {
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let first = target.with_file_name(format!("{name}.old"));
    if !first.exists() || std::fs::remove_file(&first).is_ok() {
        return first;
    }
    // An earlier `.old` still running (its process has not exited yet).
    (2..)
        .map(|n| target.with_file_name(format!("{name}.{n}.old")))
        .find(|candidate| !candidate.exists())
        .unwrap_or(first)
}

fn restore(done: &[(PathBuf, Option<PathBuf>)]) {
    for (target, aside) in done.iter().rev() {
        let _ = std::fs::remove_file(target);
        if let Some(aside) = aside {
            let _ = std::fs::rename(aside, target);
        }
    }
}

fn msiexec() -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    PathBuf::from(root).join("System32").join("msiexec.exe")
}

/// Starts an installer and lets it outlive this process.
fn open_detached(program: &Path, args: &[&str]) -> Result<(), ApplyError> {
    let mut command = std::process::Command::new(program);
    command
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    command
        .spawn()
        .map(drop)
        .map_err(|e| ApplyError::Failed(format!("{} could not be opened: {e}", program.display())))
}

/// `npm install --global @meltemi/diagrams-cli@<version>`, and what npm said.
fn npm_install(version: &str) -> Result<Outcome, ApplyError> {
    let npm = find_on_path(if cfg!(windows) {
        &["npm.cmd", "npm.exe"]
    } else {
        &["npm"]
    })
    .ok_or_else(|| ApplyError::Failed("npm is not on the PATH".into()))?;
    let package = format!("@meltemi/diagrams-cli@{version}");
    let said = bounded(&npm, &["install", "--global", &package], NPM_BUDGET)
        .map_err(|e| ApplyError::Failed(format!("npm: {e}")))?;
    if said.status.success() {
        Ok(Outcome::Done {
            message: format!("npm installed {package}"),
        })
    } else {
        Err(ApplyError::Failed(format!(
            "npm could not install {package}: {}",
            said.last_line()
        )))
    }
}

/// The daemon of this user on this machine, over its local endpoint.
///
/// Never a remote one: a command endpoint (`ssh my-pc meltemi bridge`) reaches
/// another machine, whose core this replacement does not touch, so the local
/// default endpoint is used instead.
pub struct LocalDaemon {
    endpoint: String,
}

impl LocalDaemon {
    /// The daemon at `endpoint`, as given.
    #[must_use]
    pub fn at(endpoint: &str) -> Self {
        Self {
            endpoint: endpoint.to_string(),
        }
    }

    #[must_use]
    pub fn new() -> Self {
        let endpoint = crate::paths::endpoint();
        let endpoint = if crate::exec::is_exec(&endpoint) {
            crate::paths::default_endpoint()
        } else {
            endpoint
        };
        Self { endpoint }
    }
}

impl Default for LocalDaemon {
    fn default() -> Self {
        Self::new()
    }
}

/// Runs a future on a runtime of its own, on a thread of its own: whatever
/// thread calls the updater — a CLI worker, the desktop's blocking pool — is
/// never asked to host a second runtime.
fn block<T: Send>(future: impl std::future::Future<Output = T> + Send) -> Option<T> {
    std::thread::scope(|scope| {
        scope
            .spawn(move || {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .ok()
                    .map(|runtime| runtime.block_on(future))
            })
            .join()
            .ok()
            .flatten()
    })
}

/// A connection that finished its handshake. The receiver of what the daemon
/// pushes is returned with the peer and must live as long as it: the peer stops
/// reading the moment a push finds nobody to take it — and the daemon pushes
/// the state of every session as soon as a client initializes.
type Connected = (
    crate::rpc::Peer,
    tokio::sync::mpsc::UnboundedReceiver<crate::rpc::Incoming>,
);

async fn initialized(endpoint: &str) -> Option<Connected> {
    use meltemi_proto::{InitializeParams, PROTOCOL_VERSION, PeerInfo, methods};
    let stream = tokio::time::timeout(Duration::from_secs(3), crate::transport::connect(endpoint))
        .await
        .ok()?
        .ok()?;
    let (peer, incoming) = crate::rpc::Peer::start(stream);
    peer.request(
        methods::INITIALIZE,
        &InitializeParams {
            protocol_version: PROTOCOL_VERSION,
            client: PeerInfo {
                name: "meltemi-updater".into(),
                version: env!("CARGO_PKG_VERSION").into(),
            },
        },
    )
    .await
    .ok()?;
    Some((peer, incoming))
}

impl Daemon for LocalDaemon {
    fn live_sessions(&mut self) -> Result<Vec<String>, String> {
        let endpoint = self.endpoint.clone();
        block(async move {
            use meltemi_proto::{SessionListResult, StatusResult, methods};
            let Some((peer, _pushed)) = initialized(&endpoint).await else {
                // Nobody answers: no session is alive here.
                return Ok(Vec::new());
            };
            // `status` holds the sessions alive in this daemon right now.
            let status = peer
                .request(methods::STATUS, &serde_json::json!({}))
                .await
                .map_err(|e| e.to_string())
                .and_then(|v| serde_json::from_value::<StatusResult>(v).map_err(|e| e.to_string()));
            let status = match status {
                Ok(status) => status,
                Err(why) => {
                    peer.close();
                    return Err(why);
                }
            };
            let live: Vec<_> = status
                .sessions
                .into_iter()
                .filter(|session| session.state.is_live())
                .collect();
            // Their titles, when the index has them: a person recognises a
            // sentence, not an id.
            let titles: std::collections::HashMap<String, String> = if live.is_empty() {
                std::collections::HashMap::new()
            } else {
                peer.request(methods::SESSION_LIST, &serde_json::json!({}))
                    .await
                    .ok()
                    .and_then(|v| serde_json::from_value::<SessionListResult>(v).ok())
                    .map(|list| {
                        list.sessions
                            .into_iter()
                            .filter_map(|s| s.title.map(|title| (s.session_id, title)))
                            .collect()
                    })
                    .unwrap_or_default()
            };
            peer.close();
            Ok(live
                .into_iter()
                .map(|session| {
                    let short: String = session.session_id.chars().take(8).collect();
                    match titles.get(&session.session_id) {
                        Some(title) => format!("{title} ({short})"),
                        None => short,
                    }
                })
                .collect())
        })
        .unwrap_or_else(|| Err("the daemon could not be asked".into()))
    }

    fn stop(&mut self) -> Result<(), String> {
        let endpoint = self.endpoint.clone();
        block(async move {
            use meltemi_proto::methods;
            let Some((peer, _pushed)) = initialized(&endpoint).await else {
                // Nobody answers: nothing to stop.
                return Ok(());
            };
            let _ = peer
                .request(methods::SHUTDOWN, &serde_json::json!({}))
                .await;
            peer.close();
            let deadline = Instant::now() + STOP_BUDGET;
            while Instant::now() < deadline {
                if crate::transport::connect(&endpoint).await.is_err() {
                    return Ok(());
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            Err(format!(
                "the daemon at {endpoint} still answers after {}s; nothing was replaced",
                STOP_BUDGET.as_secs()
            ))
        })
        .unwrap_or_else(|| Err("the daemon could not be asked to stop".into()))
    }
}

/// Applies `row` with the system's `curl` and `gh`, against this user's local
/// daemon: what the CLI and the desktop call.
///
/// # Errors
///
/// [`ApplyError`].
pub fn apply_now(
    row: &Row,
    data_dir: &Path,
    sessions_confirmed: bool,
) -> Result<Outcome, ApplyError> {
    let sources = Sources::from_env();
    let curl = Curl::system(&sources);
    let gh = gh();
    let mut daemon = LocalDaemon::new();
    apply(
        row,
        &mut Context {
            fetch: &curl,
            sources: &sources,
            data_dir,
            gh: gh.as_deref(),
            daemon: &mut daemon,
            sessions_confirmed,
        },
    )
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use sha2::{Digest, Sha256};

    use super::*;
    use crate::updates::check::State;
    use crate::updates::source::FetchError;
    use crate::updates::version::Version;

    struct Release(HashMap<String, Vec<u8>>);

    impl Fetch for Release {
        fn text(&self, url: &str) -> Result<String, FetchError> {
            self.0
                .get(url)
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .ok_or_else(|| FetchError::Failed(format!("404 {url}")))
        }
        fn file(&self, url: &str, dest: &Path) -> Result<(), FetchError> {
            let body = self
                .0
                .get(url)
                .ok_or_else(|| FetchError::Failed(format!("404 {url}")))?;
            std::fs::write(dest, body).map_err(|e| FetchError::Failed(e.to_string()))
        }
    }

    #[derive(Default)]
    struct FakeDaemon {
        live: Vec<String>,
        stopped: bool,
        refuse_stop: bool,
    }

    impl Daemon for FakeDaemon {
        fn live_sessions(&mut self) -> Result<Vec<String>, String> {
            Ok(self.live.clone())
        }
        fn stop(&mut self) -> Result<(), String> {
            if self.refuse_stop {
                return Err("still answers".into());
            }
            self.stopped = true;
            Ok(())
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("meltemi-apply-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn row(piece: Piece, channel: Channel, action: Action, path: PathBuf) -> Row {
        Row {
            piece,
            path,
            channel,
            installed: Version::parse("0.2.30"),
            latest: Version::parse("0.2.38"),
            tag: Some("v0.2.38".into()),
            state: State::Newer,
            reason: None,
            action,
            command: Some("brew upgrade meltemi".into()),
            notes: None,
        }
    }

    /// A core archive made with the system's own tar, so the test unpacks
    /// exactly what the product unpacks.
    fn core_archive_with(dir: &Path, version: &str) -> Vec<u8> {
        let src = dir.join("archive-src");
        std::fs::create_dir_all(&src).unwrap();
        for stem in CORE_BINARIES {
            std::fs::write(src.join(exe_name(stem)), format!("{stem} {version}")).unwrap();
        }
        let out = dir.join(core_archive());
        let names: Vec<String> = CORE_BINARIES.iter().map(|s| exe_name(s)).collect();
        let mut args: Vec<String> = if cfg!(windows) {
            vec!["-a".into(), "-cf".into()]
        } else {
            vec!["-czf".into()]
        };
        args.push(out.to_string_lossy().into_owned());
        args.push("-C".into());
        args.push(src.to_string_lossy().into_owned());
        args.extend(names);
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let said = bounded(&system_tar().unwrap(), &refs, UNPACK_BUDGET).unwrap();
        assert!(said.status.success(), "tar: {}", said.last_line());
        std::fs::read(out).unwrap()
    }

    fn release_with(asset: &str, body: Vec<u8>) -> Release {
        let sources = Sources::default();
        let hash: String = Sha256::digest(&body)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let mut map = HashMap::new();
        map.insert(
            sources.ide_asset("v0.2.38", "SHA256SUMS"),
            format!("{hash}  {asset}\n").into_bytes(),
        );
        map.insert(sources.ide_asset("v0.2.38", asset), body);
        Release(map)
    }

    fn installed_core(dir: &Path) {
        for stem in CORE_BINARIES {
            std::fs::write(dir.join(exe_name(stem)), format!("{stem} 0.2.30")).unwrap();
        }
    }

    #[test]
    fn the_core_is_replaced_in_its_folder() {
        if system_tar().is_none() {
            return;
        }
        let work = scratch("core-ok");
        let install = work.join("bin");
        let data = work.join("data");
        std::fs::create_dir_all(&install).unwrap();
        installed_core(&install);
        let fetch = release_with(core_archive(), core_archive_with(&work, "0.2.38"));
        let mut daemon = FakeDaemon::default();
        let row = row(
            Piece::Core,
            Channel::Archive,
            Action::Apply,
            install.join(exe_name("meltemi")),
        );
        let outcome = apply(
            &row,
            &mut Context {
                fetch: &fetch,
                sources: &Sources::default(),
                data_dir: &data,
                gh: None,
                daemon: &mut daemon,
                sessions_confirmed: false,
            },
        )
        .unwrap();
        assert!(matches!(outcome, Outcome::Done { .. }), "{outcome:?}");
        assert!(daemon.stopped);
        for stem in CORE_BINARIES {
            assert_eq!(
                std::fs::read_to_string(install.join(exe_name(stem))).unwrap(),
                format!("{stem} 0.2.38")
            );
        }
        assert!(
            !install.join(".meltemi-update-v0.2.38").exists(),
            "staging is cleared"
        );
        let _ = std::fs::remove_dir_all(&work);
    }

    // Scenario: `--yes` no termina sesiones
    #[test]
    fn live_sessions_stop_the_core_update_until_a_person_confirms() {
        let work = scratch("core-sessions");
        let install = work.join("bin");
        std::fs::create_dir_all(&install).unwrap();
        installed_core(&install);
        let fetch = Release(HashMap::new());
        let mut daemon = FakeDaemon {
            live: vec!["Fix the parser (a1b2c3d4)".into()],
            ..FakeDaemon::default()
        };
        let row = row(
            Piece::Core,
            Channel::Archive,
            Action::Apply,
            install.join(exe_name("meltemi")),
        );
        let error = apply(
            &row,
            &mut Context {
                fetch: &fetch,
                sources: &Sources::default(),
                data_dir: &work.join("data"),
                gh: None,
                daemon: &mut daemon,
                sessions_confirmed: false,
            },
        )
        .unwrap_err();
        assert_eq!(
            error,
            ApplyError::SessionsAlive(vec!["Fix the parser (a1b2c3d4)".into()])
        );
        assert!(
            !daemon.stopped,
            "the daemon is not stopped without confirmation"
        );
        assert_eq!(
            std::fs::read_to_string(install.join(exe_name("meltemid"))).unwrap(),
            "meltemid 0.2.30"
        );
        let _ = std::fs::remove_dir_all(&work);
    }

    #[test]
    fn a_daemon_that_will_not_stop_leaves_every_binary_as_it_was() {
        if system_tar().is_none() {
            return;
        }
        let work = scratch("core-refuse");
        let install = work.join("bin");
        std::fs::create_dir_all(&install).unwrap();
        installed_core(&install);
        let fetch = release_with(core_archive(), core_archive_with(&work, "0.2.38"));
        let mut daemon = FakeDaemon {
            refuse_stop: true,
            ..FakeDaemon::default()
        };
        let row = row(
            Piece::Core,
            Channel::Archive,
            Action::Apply,
            install.join(exe_name("meltemi")),
        );
        let error = apply(
            &row,
            &mut Context {
                fetch: &fetch,
                sources: &Sources::default(),
                data_dir: &work.join("data"),
                gh: None,
                daemon: &mut daemon,
                sessions_confirmed: true,
            },
        )
        .unwrap_err();
        assert_eq!(error, ApplyError::Failed("still answers".into()));
        for stem in CORE_BINARIES {
            assert_eq!(
                std::fs::read_to_string(install.join(exe_name(stem))).unwrap(),
                format!("{stem} 0.2.30")
            );
        }
        let _ = std::fs::remove_dir_all(&work);
    }

    // Scenario: Un reemplazo que falla a medias vuelve atrás
    #[test]
    fn a_replacement_that_fails_part_way_puts_everything_back() {
        let work = scratch("swap");
        let dir = work.join("bin");
        let staging = work.join("staging");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&staging).unwrap();
        for name in ["a", "b"] {
            std::fs::write(dir.join(name), format!("{name} old")).unwrap();
        }
        // `a` is staged, `b` is not: the second rename fails.
        std::fs::write(staging.join("a"), "a new").unwrap();
        let error = swap(&dir, &staging, &["a".into(), "b".into()]).unwrap_err();
        assert!(error.to_string().contains("put back"), "{error}");
        assert_eq!(std::fs::read_to_string(dir.join("a")).unwrap(), "a old");
        assert_eq!(std::fs::read_to_string(dir.join("b")).unwrap(), "b old");
        assert!(!dir.join("a.old").exists() && !dir.join("b.old").exists());
        let _ = std::fs::remove_dir_all(&work);
    }

    #[test]
    fn a_tampered_core_archive_is_refused_before_anything_stops() {
        let work = scratch("core-tampered");
        let install = work.join("bin");
        std::fs::create_dir_all(&install).unwrap();
        installed_core(&install);
        let sources = Sources::default();
        let mut map = HashMap::new();
        map.insert(
            sources.ide_asset("v0.2.38", "SHA256SUMS"),
            format!("{}  {}\n", "0".repeat(64), core_archive()).into_bytes(),
        );
        map.insert(
            sources.ide_asset("v0.2.38", core_archive()),
            b"tampered".to_vec(),
        );
        let fetch = Release(map);
        let mut daemon = FakeDaemon::default();
        let row = row(
            Piece::Core,
            Channel::Archive,
            Action::Apply,
            install.join(exe_name("meltemi")),
        );
        let error = apply(
            &row,
            &mut Context {
                fetch: &fetch,
                sources: &sources,
                data_dir: &work.join("data"),
                gh: None,
                daemon: &mut daemon,
                sessions_confirmed: false,
            },
        )
        .unwrap_err();
        assert!(
            matches!(error, ApplyError::Refused(Refused::Mismatch { .. })),
            "{error:?}"
        );
        assert!(!daemon.stopped);
        let _ = std::fs::remove_dir_all(&work);
    }

    // Scenario: Lo del gestor lo actualiza el gestor
    #[test]
    fn what_a_manager_installed_is_never_touched() {
        let mut daemon = FakeDaemon::default();
        let fetch = Release(HashMap::new());
        let row = row(
            Piece::Core,
            Channel::Homebrew,
            Action::Command,
            PathBuf::from("/opt/homebrew/Cellar/meltemi/0.2.30/bin/meltemi"),
        );
        let outcome = apply(
            &row,
            &mut Context {
                fetch: &fetch,
                sources: &Sources::default(),
                data_dir: Path::new("/nowhere"),
                gh: None,
                daemon: &mut daemon,
                sessions_confirmed: true,
            },
        )
        .unwrap();
        assert_eq!(
            outcome,
            Outcome::NotHere {
                message: "updated by its package manager".into(),
                command: Some("brew upgrade meltemi".into()),
            }
        );
        assert!(!daemon.stopped);
    }

    #[test]
    fn an_installer_requires_the_same_release_and_intact_bytes_at_handoff() {
        let work = scratch("desktop-stage");
        for (channel, asset) in [
            (Channel::Msi, "meltemi-desktop-Windows.msi"),
            (Channel::MacApp, "meltemi-desktop-macOS.dmg"),
        ] {
            let fetch = release_with(asset, b"installer".to_vec());
            let mut candidate = row(Piece::Desktop, channel, Action::Apply, work.clone());
            let stage_here = |r: &Row| stage(r, &fetch, &Sources::default(), &work, None);
            let file = stage_here(&candidate).unwrap();
            file.verify(&candidate).unwrap();
            std::fs::write(&file.file.path, b"tampered").unwrap();
            assert!(matches!(
                file.verify(&candidate),
                Err(ApplyError::Refused(_))
            ));
            let fresh = stage_here(&candidate).unwrap();
            candidate.installed.clone_from(&candidate.latest);
            assert!(fresh.verify(&candidate).is_err());
            assert!(stage_here(&candidate).is_err());
        }
        let _ = std::fs::remove_dir_all(&work);
    }

    #[test]
    fn the_deb_is_verified_and_its_command_shown() {
        let work = scratch("deb");
        let fetch = release_with("meltemi-desktop-Linux.deb", b"deb".to_vec());
        let mut daemon = FakeDaemon::default();
        let row = row(
            Piece::Desktop,
            Channel::Deb,
            Action::Apply,
            PathBuf::from("/usr/bin/meltemi-desktop"),
        );
        let outcome = apply(
            &row,
            &mut Context {
                fetch: &fetch,
                sources: &Sources::default(),
                data_dir: &work,
                gh: None,
                daemon: &mut daemon,
                sessions_confirmed: false,
            },
        )
        .unwrap();
        let Outcome::RunThis { command, .. } = outcome else {
            panic!("expected a command, got {outcome:?}");
        };
        assert!(command.starts_with("sudo apt install "));
        assert!(command.ends_with("meltemi-desktop-Linux.deb"));
        let _ = std::fs::remove_dir_all(&work);
    }
}
