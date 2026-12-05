// SPDX-License-Identifier: Apache-2.0

//! What is installed, which version it is and how it got there
//! (actualizar-desde-el-cliente design D2, D3).
//!
//! The channel decides what "update" means, so it is read from where the
//! executable actually lives, never from a setting someone could leave stale.
//! [`channel_of`] is pure — a path and a probe of what exists — so every rule
//! has a fixture test on every platform.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;

use super::version::Version;

/// One thing Meltemi installs that the IDE's client can update or name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Piece {
    /// `meltemi`, `meltemid` and the two ACP adapters: one archive.
    Core,
    /// The desktop client.
    Desktop,
    /// `mdg`, the Diagrams CLI.
    DiagramsCli,
}

impl Piece {
    /// The stable id the CLI and the desktop use for this piece: the same
    /// spelling as its JSON.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Desktop => "desktop",
            Self::DiagramsCli => "diagramsCli",
        }
    }

    /// The piece named by `id`, if any.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        [Self::Core, Self::Desktop, Self::DiagramsCli]
            .into_iter()
            .find(|piece| piece.id() == id)
    }
}

/// How a piece was installed, which is how it is updated (design D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Channel {
    /// Inside a Forge bundle: it moves with the bundle, never alone.
    ForgeBundle,
    /// A build tree (`target/debug`, `target/release`): its owner pulls.
    Source,
    /// `brew install meltemi`.
    Homebrew,
    /// `brew install --cask meltemi`.
    HomebrewCask,
    /// `scoop install meltemi`.
    Scoop,
    /// `winget install askenaz-dev.Meltemi` (the core archive).
    Winget,
    /// The core archive unpacked in a folder of the user's — what
    /// `install.ps1` and `install.sh` leave.
    Archive,
    /// The desktop's MSI.
    Msi,
    /// The desktop's app bundle, from the DMG.
    MacApp,
    /// The desktop's deb.
    Deb,
    /// A global npm package.
    Npm,
    /// Anything else.
    Unknown,
}

/// A piece found on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub piece: Piece,
    /// The executable this was read from.
    pub path: PathBuf,
    /// `None` when it could not be read: reported as such, not guessed.
    pub version: Option<Version>,
    pub channel: Channel,
}

/// Which surface is asking. The CLI is the core; the desktop is itself and
/// starts a core it finds (design D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Cli,
    Desktop,
}

/// How long `meltemi --version` may take when the desktop reads its core's
/// version. A binary that does not answer in this time is "version unknown".
pub const VERSION_BUDGET: Duration = Duration::from_secs(3);

/// The launcher every Forge bundle carries at its root, next to `bin\` and
/// `local\`.
const FORGE_LAUNCHER: &str = "Start-Meltemi.ps1";
/// The bundle manifest a CI-built Forge bundle will carry (umbrella D5).
const FORGE_MANIFEST: &str = "bundle.json";

/// The channel of an installed piece, from the path of its executable and a
/// probe of what exists (design D3). The order matters: a Forge bundle and a
/// build tree also hold a complete core folder, so they are looked at first.
#[must_use]
pub fn channel_of(piece: Piece, exe: &Path, exists: &dyn Fn(&Path) -> bool) -> Channel {
    if in_forge_bundle(exe, exists) {
        return Channel::ForgeBundle;
    }
    let text = normalized(exe);
    if piece != Piece::DiagramsCli && in_build_tree(exe) {
        return Channel::Source;
    }
    if text.contains("/cellar/meltemi/") {
        return Channel::Homebrew;
    }
    if text.contains("/caskroom/meltemi/") {
        return Channel::HomebrewCask;
    }
    if text.contains("/scoop/apps/meltemi/") {
        return Channel::Scoop;
    }
    if text.contains("/winget/packages/askenaz-dev.meltemi_") {
        return Channel::Winget;
    }
    match piece {
        Piece::Core => {
            let Some(dir) = exe.parent() else {
                return Channel::Unknown;
            };
            let complete = [
                "meltemi",
                "meltemid",
                "meltemi-claude-acp",
                "meltemi-codex-acp",
            ]
            .iter()
            .all(|stem| exists(&dir.join(exe_name(stem))));
            if complete {
                Channel::Archive
            } else {
                Channel::Unknown
            }
        }
        Piece::Desktop => desktop_channel(&text, exists),
        Piece::DiagramsCli => Channel::Unknown,
    }
}

fn desktop_channel(text: &str, exists: &dyn Fn(&Path) -> bool) -> Channel {
    if text.contains(".app/contents/macos/") {
        let cask = [
            "/opt/homebrew/Caskroom/meltemi",
            "/usr/local/Caskroom/meltemi",
        ]
        .iter()
        .any(|dir| exists(Path::new(dir)));
        return if cask {
            Channel::HomebrewCask
        } else {
            Channel::MacApp
        };
    }
    if text == "/usr/bin/meltemi-desktop" {
        return Channel::Deb;
    }
    // The MSI installs per machine under Program Files, or per user under
    // `%LOCALAPPDATA%\Programs`; both in a folder named for the product.
    let msi = [
        "/program files/meltemi/meltemi-desktop.exe",
        "/program files (x86)/meltemi/meltemi-desktop.exe",
        "/appdata/local/programs/meltemi/meltemi-desktop.exe",
    ]
    .iter()
    .any(|tail| text.ends_with(tail));
    if msi { Channel::Msi } else { Channel::Unknown }
}

/// Whether `exe` lives inside a Forge bundle: an ancestor, up to three levels
/// up, holds the bundle's launcher (or its manifest beside `local\`).
fn in_forge_bundle(exe: &Path, exists: &dyn Fn(&Path) -> bool) -> bool {
    exe.ancestors().skip(1).take(4).any(|dir| {
        exists(&dir.join(FORGE_LAUNCHER))
            || (exists(&dir.join(FORGE_MANIFEST)) && exists(&dir.join("local")))
    })
}

/// Whether `exe` sits in a cargo build tree.
fn in_build_tree(exe: &Path) -> bool {
    let parts: Vec<String> = exe
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
        .collect();
    parts
        .windows(2)
        .any(|pair| pair[0] == "target" && (pair[1] == "debug" || pair[1] == "release"))
}

/// The path with forward slashes and in lowercase, so one rule reads the same
/// on every platform. Only for matching, never for opening.
fn normalized(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/").to_lowercase()
}

fn exe_name(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_string()
    }
}

/// The pieces installed on this machine that `surface` can see (design D2).
#[must_use]
pub fn gather(surface: Surface) -> Vec<Installed> {
    let exists = |path: &Path| path.exists();
    let own = std::env::current_exe().ok();
    let mut found = Vec::new();
    match surface {
        Surface::Cli => {
            if let Some(exe) = own {
                found.push(Installed {
                    piece: Piece::Core,
                    channel: channel_of(Piece::Core, &exe, &exists),
                    version: Version::of_this_build(),
                    path: exe,
                });
            }
        }
        Surface::Desktop => {
            if let Some(exe) = own.clone() {
                found.push(Installed {
                    piece: Piece::Desktop,
                    channel: channel_of(Piece::Desktop, &exe, &exists),
                    version: Version::of_this_build(),
                    path: exe,
                });
            }
            if let Some(daemon) = daemon_binary(own.as_deref()) {
                let version = daemon
                    .parent()
                    .map(|dir| dir.join(exe_name("meltemi")))
                    .and_then(|cli| cli_version(&cli));
                found.push(Installed {
                    piece: Piece::Core,
                    channel: channel_of(Piece::Core, &daemon, &exists),
                    version,
                    path: daemon,
                });
            }
        }
    }
    if let Some(mdg) = diagrams_cli() {
        found.push(mdg);
    }
    found
}

/// The daemon the desktop would start: the same resolution as
/// `bootstrap::daemon_binary`, but only a file that exists counts.
fn daemon_binary(own: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = std::env::var_os(crate::bootstrap::ENV_DAEMON_BIN) {
        let path = PathBuf::from(path);
        return path.is_file().then_some(path);
    }
    if let Some(beside) = own
        .and_then(Path::parent)
        .map(|d| d.join(exe_name("meltemid")))
        && beside.is_file()
    {
        return Some(beside);
    }
    find_on_path(&[&exe_name("meltemid")])
}

/// `meltemi --version` → `meltemi 0.2.38`, within [`VERSION_BUDGET`].
fn cli_version(cli: &Path) -> Option<Version> {
    let said = super::run::bounded(cli, &["--version"], VERSION_BUDGET).ok()?;
    let line = said.stdout.lines().next()?;
    Version::parse(line.trim().strip_prefix("meltemi")?)
}

/// `mdg` on the `PATH`, its version from its own `package.json` and its
/// channel. The version is read from the file rather than by running Node: a
/// read cannot hang and cannot run anything (design D2).
fn diagrams_cli() -> Option<Installed> {
    let names: &[&str] = if cfg!(windows) {
        &["mdg.cmd", "mdg.exe", "mdg"]
    } else {
        &["mdg"]
    };
    let path = find_on_path(names)?;
    let exists = |p: &Path| p.exists();
    if in_forge_bundle(&path, &exists) {
        return Some(Installed {
            piece: Piece::DiagramsCli,
            version: None,
            channel: Channel::ForgeBundle,
            path,
        });
    }
    let (manifest, npm) = diagrams_manifest(&path);
    let version = manifest
        .and_then(|file| std::fs::read_to_string(file).ok())
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .filter(|json| json["name"] == "@meltemi/diagrams-cli")
        .and_then(|json| json["version"].as_str().and_then(Version::parse));
    Some(Installed {
        piece: Piece::DiagramsCli,
        channel: if npm && version.is_some() {
            Channel::Npm
        } else {
            Channel::Unknown
        },
        version,
        path,
    })
}

/// Where `mdg`'s `package.json` is, and whether it is npm's own global layout.
///
/// Windows: npm writes `mdg.cmd` into its prefix, beside
/// `node_modules\@meltemi\diagrams-cli\`. Elsewhere `bin/mdg` is a link into
/// `<prefix>/lib/node_modules/@meltemi/diagrams-cli/dist/bin.js`. Other
/// managers (pnpm keeps a `.pnpm` store) are found, but not npm's.
fn diagrams_manifest(mdg: &Path) -> (Option<PathBuf>, bool) {
    if cfg!(windows) {
        let manifest = mdg.parent().map(|dir| {
            dir.join("node_modules")
                .join("@meltemi")
                .join("diagrams-cli")
                .join("package.json")
        });
        return match manifest {
            Some(file) if file.is_file() => (Some(file), true),
            _ => (None, false),
        };
    }
    let Ok(real) = std::fs::canonicalize(mdg) else {
        return (None, false);
    };
    let text = normalized(&real);
    let npm =
        text.contains("/lib/node_modules/@meltemi/diagrams-cli/") && !text.contains("/.pnpm/");
    let manifest = real
        .ancestors()
        .skip(1)
        .take(4)
        .map(|dir| dir.join("package.json"))
        .find(|file| file.is_file());
    (manifest, npm)
}

/// The first of `names` found in a directory of the `PATH`.
pub(crate) fn find_on_path(names: &[&str]) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).find_map(|dir| {
        names
            .iter()
            .map(|name| dir.join(name))
            .find(|candidate| candidate.is_file())
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    /// A probe over a fixed set of paths, compared as written.
    fn probe(paths: &[&str]) -> impl Fn(&Path) -> bool {
        let set: HashSet<String> = paths.iter().map(|p| normalized(Path::new(p))).collect();
        move |path: &Path| set.contains(&normalized(path))
    }

    fn core_set(dir: &str) -> Vec<String> {
        [
            "meltemi",
            "meltemid",
            "meltemi-claude-acp",
            "meltemi-codex-acp",
        ]
        .iter()
        .map(|stem| format!("{dir}/{}", exe_name(stem)))
        .collect()
    }

    #[test]
    fn a_folder_with_the_whole_core_is_the_archive_channel() {
        let set = core_set("/home/ana/.local/bin");
        let refs: Vec<&str> = set.iter().map(String::as_str).collect();
        let exe = PathBuf::from("/home/ana/.local/bin").join(exe_name("meltemi"));
        assert_eq!(
            channel_of(Piece::Core, &exe, &probe(&refs)),
            Channel::Archive
        );
    }

    #[test]
    fn a_folder_missing_an_adapter_is_not_the_archive() {
        let exe = PathBuf::from("/opt/tools").join(exe_name("meltemi"));
        let only = format!("/opt/tools/{}", exe_name("meltemid"));
        assert_eq!(
            channel_of(Piece::Core, &exe, &probe(&[only.as_str()])),
            Channel::Unknown
        );
    }

    #[test]
    fn a_forge_bundle_wins_over_a_complete_core_folder() {
        let root = "C:/Users/ana/Meltemi-0.1.0-Windows-x64";
        let mut set = core_set(&format!("{root}/bin"));
        set.push(format!("{root}/Start-Meltemi.ps1"));
        let refs: Vec<&str> = set.iter().map(String::as_str).collect();
        let exe = PathBuf::from(format!("{root}/bin")).join(exe_name("meltemi"));
        assert_eq!(
            channel_of(Piece::Core, &exe, &probe(&refs)),
            Channel::ForgeBundle
        );
        let desktop = PathBuf::from(format!("{root}/bin/meltemi-desktop.exe"));
        assert_eq!(
            channel_of(Piece::Desktop, &desktop, &probe(&refs)),
            Channel::ForgeBundle
        );
        let mdg = PathBuf::from(format!("{root}/diagrams/node/mdg.cmd"));
        assert_eq!(
            channel_of(Piece::DiagramsCli, &mdg, &probe(&refs)),
            Channel::ForgeBundle
        );
    }

    #[test]
    fn a_bundle_manifest_counts_only_beside_its_local_folder() {
        let root = "/srv/forge";
        let exe = PathBuf::from("/srv/forge/bin/meltemi-desktop");
        let alone = format!("{root}/bundle.json");
        assert_ne!(
            channel_of(Piece::Desktop, &exe, &probe(&[alone.as_str()])),
            Channel::ForgeBundle
        );
        let local = format!("{root}/local");
        assert_eq!(
            channel_of(
                Piece::Desktop,
                &exe,
                &probe(&[alone.as_str(), local.as_str()])
            ),
            Channel::ForgeBundle
        );
    }

    #[test]
    fn a_build_tree_is_source_and_wins_over_a_complete_folder() {
        let set = core_set("C:/meltemi/ide/target/release");
        let refs: Vec<&str> = set.iter().map(String::as_str).collect();
        for exe in [
            PathBuf::from("C:/meltemi/ide/target/release").join(exe_name("meltemi")),
            PathBuf::from("/home/ana/meltemi/target/debug/meltemi-desktop"),
        ] {
            let piece = if exe.to_string_lossy().contains("desktop") {
                Piece::Desktop
            } else {
                Piece::Core
            };
            assert_eq!(
                channel_of(piece, &exe, &probe(&refs)),
                Channel::Source,
                "{exe:?}"
            );
        }
    }

    #[test]
    fn the_package_managers_are_read_from_their_paths() {
        let none = probe(&[]);
        let cases = [
            (
                "/opt/homebrew/Cellar/meltemi/0.2.38/bin/meltemi",
                Channel::Homebrew,
            ),
            (
                "C:/Users/ana/scoop/apps/meltemi/current/meltemi.exe",
                Channel::Scoop,
            ),
            (
                "C:/Users/ana/AppData/Local/Microsoft/WinGet/Packages/askenaz-dev.Meltemi_Microsoft.Winget.Source_8wekyb3d8bbwe/meltemi.exe",
                Channel::Winget,
            ),
        ];
        for (path, channel) in cases {
            assert_eq!(
                channel_of(Piece::Core, Path::new(path), &none),
                channel,
                "{path}"
            );
        }
    }

    #[test]
    fn the_desktop_installers_are_read_from_their_paths() {
        let none = probe(&[]);
        let cases = [
            ("C:/Program Files/Meltemi/meltemi-desktop.exe", Channel::Msi),
            (
                "C:/Users/ana/AppData/Local/Programs/Meltemi/meltemi-desktop.exe",
                Channel::Msi,
            ),
            (
                "/Applications/Meltemi.app/Contents/MacOS/meltemi-desktop",
                Channel::MacApp,
            ),
            ("/usr/bin/meltemi-desktop", Channel::Deb),
            ("D:/tools/Meltemi/meltemi-desktop.exe", Channel::Unknown),
        ];
        for (path, channel) in cases {
            assert_eq!(
                channel_of(Piece::Desktop, Path::new(path), &none),
                channel,
                "{path}"
            );
        }
    }

    #[test]
    fn a_cask_is_told_from_a_dragged_app() {
        let exe = Path::new("/Applications/Meltemi.app/Contents/MacOS/meltemi-desktop");
        assert_eq!(
            channel_of(
                Piece::Desktop,
                exe,
                &probe(&["/opt/homebrew/Caskroom/meltemi"])
            ),
            Channel::HomebrewCask
        );
    }

    #[test]
    fn piece_ids_round_trip() {
        for piece in [Piece::Core, Piece::Desktop, Piece::DiagramsCli] {
            assert_eq!(Piece::from_id(piece.id()), Some(piece));
        }
        assert_eq!(Piece::from_id("forge"), None);
    }
}
