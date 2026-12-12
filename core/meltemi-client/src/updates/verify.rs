// SPDX-License-Identifier: Apache-2.0

//! Download and verify: nothing the updater downloads is opened, installed or
//! unpacked before it matches its release (actualizar-desde-el-cliente design
//! D6).
//!
//! The checksum comes from the `SHA256SUMS` of the SAME tag the manifest named,
//! so a release published in between cannot mix two versions. When `gh` is
//! installed, the release's attestation is verified as well, from the bundle
//! the release publishes — which works without a `gh` login.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use sha2::{Digest, Sha256};

use super::installed::{Channel, Installed, Piece, find_on_path};
use super::run::bounded;
use super::source::{Fetch, Sources};

/// The release's attestation bundle, published beside its assets.
pub const ATTESTATION: &str = "attestation.sigstore.json";
/// How long `gh attestation verify` may take.
pub const ATTESTATION_BUDGET: Duration = Duration::from_secs(90);
/// The repository and the workflow that sign every IDE release (docs/release.md).
const REPO: &str = "askenaz-dev/meltemi";
const SIGNER: &str = "askenaz-dev/meltemi/.github/workflows/release.yml";

/// Whether the attestation was verified.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Attestation {
    Verified,
    /// `gh` is not installed: only the checksum vouches for the file.
    NotChecked,
}

/// A file that matched its release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Downloaded {
    pub path: PathBuf,
    pub attestation: Attestation,
    pub(super) checksum: String,
}

/// Why a download was refused. The file is gone in every case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// It, or its `SHA256SUMS`, could not be downloaded.
    Download(String),
    /// The release's `SHA256SUMS` does not list it.
    NotListed(String),
    /// It does not match its checksum.
    Mismatch { expected: String, actual: String },
    /// `gh` could not verify its attestation; what `gh` said.
    Attestation(String),
    /// It could not be written or read here.
    Io(String),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Download(why) => write!(f, "the download failed: {why}"),
            Self::NotListed(name) => write!(f, "the release's SHA256SUMS does not list {name}"),
            Self::Mismatch { expected, actual } => write!(
                f,
                "the file does not match its published checksum (expected {expected}, got {actual}); it was deleted and nothing was opened"
            ),
            Self::Attestation(said) => write!(
                f,
                "gh could not verify the release's attestation ({said}); the file was deleted and nothing was opened"
            ),
            Self::Io(why) => write!(f, "{why}"),
        }
    }
}

/// The directory downloads of `tag` go to.
#[must_use]
pub fn download_dir(data_dir: &Path, tag: &str) -> PathBuf {
    data_dir.join("updates").join(tag)
}

/// Downloads `asset` of the IDE release `tag` and verifies it (design D6).
///
/// # Errors
///
/// [`Refused`], after deleting whatever was downloaded.
pub fn download_verified(
    fetch: &dyn Fetch,
    sources: &Sources,
    tag: &str,
    asset: &str,
    data_dir: &Path,
    gh: Option<&Path>,
) -> Result<Downloaded, Refused> {
    let dir = download_dir(data_dir, tag);
    std::fs::create_dir_all(&dir).map_err(|e| Refused::Io(format!("{}: {e}", dir.display())))?;
    let sums = fetch
        .text(&sources.ide_asset(tag, "SHA256SUMS"))
        .map_err(|e| Refused::Download(e.to_string()))?;
    let expected = listed(&sums, asset).ok_or_else(|| Refused::NotListed(asset.to_string()))?;
    let path = dir.join(asset);
    fetch
        .file(&sources.ide_asset(tag, asset), &path)
        .map_err(|e| Refused::Download(e.to_string()))?;
    let actual = match sha256_file(&path) {
        Ok(actual) => actual,
        Err(error) => {
            let _ = std::fs::remove_file(&path);
            return Err(Refused::Io(error.to_string()));
        }
    };
    if actual != expected {
        let _ = std::fs::remove_file(&path);
        return Err(Refused::Mismatch { expected, actual });
    }
    let Some(gh) = gh else {
        return Ok(Downloaded {
            path,
            checksum: expected,
            attestation: Attestation::NotChecked,
        });
    };
    let bundle = dir.join(ATTESTATION);
    let checked = fetch
        .file(&sources.ide_asset(tag, ATTESTATION), &bundle)
        .map_err(|e| e.to_string())
        .and_then(|()| attest(gh, &path, &bundle));
    let _ = std::fs::remove_file(&bundle);
    match checked {
        Ok(()) => Ok(Downloaded {
            path,
            checksum: expected,
            attestation: Attestation::Verified,
        }),
        Err(said) => {
            let _ = std::fs::remove_file(&path);
            Err(Refused::Attestation(said))
        }
    }
}

/// `gh`, if this system has it.
#[must_use]
pub fn gh() -> Option<PathBuf> {
    find_on_path(if cfg!(windows) { &["gh.exe"] } else { &["gh"] })
}

fn attest(gh: &Path, file: &Path, bundle: &Path) -> Result<(), String> {
    let file = file.to_string_lossy().into_owned();
    let bundle = bundle.to_string_lossy().into_owned();
    let said = bounded(
        gh,
        &[
            "attestation",
            "verify",
            &file,
            "--bundle",
            &bundle,
            "--repo",
            REPO,
            "--signer-workflow",
            SIGNER,
        ],
        ATTESTATION_BUDGET,
    )
    .map_err(|e| e.to_string())?;
    if said.status.success() {
        Ok(())
    } else {
        let line = said.last_line();
        Err(if line.is_empty() {
            format!("gh ended with {}", said.status)
        } else {
            line
        })
    }
}

/// The checksum `SHA256SUMS` lists for `name` (`<hex>  <name>`, or `*<name>`
/// in binary mode).
#[must_use]
pub fn listed(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, rest) = line.trim().split_once(char::is_whitespace)?;
        let listed = rest.trim_start().trim_start_matches('*');
        (listed == name && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
    })
}

/// The SHA-256 of a file, in lowercase hex.
///
/// # Errors
///
/// When the file cannot be read.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// Clears what earlier updates left: the downloads of every release, and the
/// `.old` binaries a core replacement renamed aside (design D6, D7). Best
/// effort: a file still in use stays until the next sweep.
pub fn sweep(data_dir: &Path, installed: &[Installed]) {
    if let Ok(entries) = std::fs::read_dir(data_dir.join("updates")) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }
    for item in installed {
        if item.piece != Piece::Core || item.channel != Channel::Archive {
            continue;
        }
        let Some(dir) = item.path.parent() else {
            continue;
        };
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                if entry.path().extension().is_some_and(|ext| ext == "old") {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use super::*;
    use crate::updates::source::FetchError;

    /// A release made of a map: text answers and file bodies by URL.
    #[derive(Default)]
    struct Release {
        bodies: HashMap<String, Vec<u8>>,
        asked: RefCell<Vec<String>>,
    }

    impl Fetch for Release {
        fn text(&self, url: &str) -> Result<String, FetchError> {
            self.asked.borrow_mut().push(url.to_string());
            self.bodies
                .get(url)
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .ok_or_else(|| FetchError::Failed("The requested URL returned error: 404".into()))
        }
        fn file(&self, url: &str, dest: &Path) -> Result<(), FetchError> {
            self.asked.borrow_mut().push(url.to_string());
            let body = self.bodies.get(url).ok_or_else(|| {
                FetchError::Failed("The requested URL returned error: 404".into())
            })?;
            std::fs::write(dest, body).map_err(|e| FetchError::Failed(e.to_string()))
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("meltemi-verify-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn hex(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    fn release(asset: &str, body: &[u8], listed_hash: &str) -> Release {
        let sources = Sources::default();
        let mut release = Release::default();
        release.bodies.insert(
            sources.ide_asset("v0.2.38", "SHA256SUMS"),
            format!("{listed_hash}  {asset}\n{}  other.txt\n", "a".repeat(64)).into_bytes(),
        );
        release
            .bodies
            .insert(sources.ide_asset("v0.2.38", asset), body.to_vec());
        release
    }

    #[test]
    fn a_matching_file_is_kept_and_named_unattested_without_gh() {
        let data = scratch("ok");
        let body = b"the msi";
        let fetch = release("meltemi-desktop-Windows.msi", body, &hex(body));
        let got = download_verified(
            &fetch,
            &Sources::default(),
            "v0.2.38",
            "meltemi-desktop-Windows.msi",
            &data,
            None,
        )
        .unwrap();
        assert_eq!(std::fs::read(&got.path).unwrap(), body);
        assert_eq!(got.attestation, Attestation::NotChecked);
        let _ = std::fs::remove_dir_all(&data);
    }

    // Scenario: Un checksum que no coincide no se abre
    #[test]
    fn a_checksum_that_does_not_match_is_refused_and_deleted() {
        let data = scratch("mismatch");
        let fetch = release("meltemi-Windows.zip", b"tampered", &hex(b"the real zip"));
        let refused = download_verified(
            &fetch,
            &Sources::default(),
            "v0.2.38",
            "meltemi-Windows.zip",
            &data,
            None,
        )
        .unwrap_err();
        assert!(matches!(refused, Refused::Mismatch { .. }), "{refused:?}");
        assert!(
            !download_dir(&data, "v0.2.38")
                .join("meltemi-Windows.zip")
                .exists()
        );
        assert!(refused.to_string().contains("nothing was opened"));
        let _ = std::fs::remove_dir_all(&data);
    }

    // Scenario: Todos los archivos son de la misma release
    #[test]
    fn every_file_comes_from_the_tag_that_was_asked() {
        let data = scratch("tag");
        let body = b"zip";
        let fetch = release("meltemi-Windows.zip", body, &hex(body));
        download_verified(
            &fetch,
            &Sources::default(),
            "v0.2.38",
            "meltemi-Windows.zip",
            &data,
            None,
        )
        .unwrap();
        for url in fetch.asked.borrow().iter() {
            assert!(
                url.contains("/download/v0.2.38/"),
                "{url} is not pinned to the tag"
            );
            assert!(!url.contains("/latest/"), "{url} could move under us");
        }
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_file_the_sums_do_not_list_is_never_downloaded() {
        let data = scratch("unlisted");
        let fetch = release("meltemi-Windows.zip", b"zip", &hex(b"zip"));
        let refused = download_verified(
            &fetch,
            &Sources::default(),
            "v0.2.38",
            "nope.exe",
            &data,
            None,
        )
        .unwrap_err();
        assert_eq!(refused, Refused::NotListed("nope.exe".into()));
        assert!(
            !fetch
                .asked
                .borrow()
                .iter()
                .any(|url| url.ends_with("nope.exe"))
        );
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_failing_attestation_refuses_the_file() {
        let data = scratch("attest");
        let body = b"zip";
        let mut fetch = release("meltemi-Windows.zip", body, &hex(body));
        fetch.bodies.insert(
            Sources::default().ide_asset("v0.2.38", ATTESTATION),
            b"{}".to_vec(),
        );
        // A `gh` that always refuses: the shell's own `false`, or a cmd that
        // exits 1.
        let dir = scratch("fake-gh");
        let fake = if cfg!(windows) {
            let path = dir.join("gh.cmd");
            std::fs::write(
                &path,
                "@echo off\r\necho Error: verifying with issuer sigstore.dev 1>&2\r\nexit /b 1\r\n",
            )
            .unwrap();
            path
        } else {
            let path = dir.join("gh");
            std::fs::write(
                &path,
                "#!/bin/sh\necho 'Error: verifying with issuer sigstore.dev' >&2\nexit 1\n",
            )
            .unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            path
        };
        let refused = download_verified(
            &fetch,
            &Sources::default(),
            "v0.2.38",
            "meltemi-Windows.zip",
            &data,
            Some(&fake),
        )
        .unwrap_err();
        assert_eq!(
            refused,
            Refused::Attestation("Error: verifying with issuer sigstore.dev".into())
        );
        assert!(
            !download_dir(&data, "v0.2.38")
                .join("meltemi-Windows.zip")
                .exists()
        );
        let _ = std::fs::remove_dir_all(&data);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_sums_are_read_in_both_modes() {
        let hash = "B".repeat(64);
        let sums = format!(
            "{hash}  meltemi-Linux.tar.gz\n{}  *meltemi-Windows.zip\n",
            "c".repeat(64)
        );
        assert_eq!(listed(&sums, "meltemi-Linux.tar.gz"), Some("b".repeat(64)));
        assert_eq!(listed(&sums, "meltemi-Windows.zip"), Some("c".repeat(64)));
        assert_eq!(listed(&sums, "meltemi"), None);
        assert_eq!(
            listed("short  meltemi-Windows.zip", "meltemi-Windows.zip"),
            None
        );
    }

    #[test]
    fn the_sweep_clears_downloads_and_old_binaries() {
        let data = scratch("sweep-data");
        let core = scratch("sweep-core");
        std::fs::create_dir_all(download_dir(&data, "v0.2.30")).unwrap();
        std::fs::write(download_dir(&data, "v0.2.30").join("x.zip"), "x").unwrap();
        std::fs::write(core.join("meltemid.exe.old"), "old").unwrap();
        std::fs::write(core.join("meltemid.exe"), "new").unwrap();
        sweep(
            &data,
            &[Installed {
                piece: Piece::Core,
                path: core.join("meltemi.exe"),
                version: None,
                channel: Channel::Archive,
            }],
        );
        assert!(!download_dir(&data, "v0.2.30").exists());
        assert!(!core.join("meltemid.exe.old").exists());
        assert!(core.join("meltemid.exe").exists());
        let _ = std::fs::remove_dir_all(&data);
        let _ = std::fs::remove_dir_all(&core);
    }
}
