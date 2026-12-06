// SPDX-License-Identifier: Apache-2.0

//! Where the latest versions are asked, and the system `curl` that asks
//! (actualizar-desde-el-cliente design D4).
//!
//! Every request is a plain, unauthenticated GET of a public URL. Nothing of
//! the user travels: no installed version, no machine, no account, no header
//! of ours — the user agent is `curl`'s own default. The [`Fetch`] trait is the
//! seam the tests use, so no test ever touches the network.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::run::{RunError, bounded};

/// The canonical releases of the IDE. The same base `install.ps1` and
/// `install.sh` use, and the same override variable.
pub const RELEASES: &str = "https://github.com/askenaz-dev/meltemi/releases";
/// Overrides [`RELEASES`] for a mirror, as the installers already allow.
pub const ENV_RELEASES: &str = "MELTEMI_BASE_URL";
/// The npm registry the Diagrams CLI is published to.
pub const NPM_REGISTRY: &str = "https://registry.npmjs.org";
/// Overrides [`NPM_REGISTRY`].
pub const ENV_NPM_REGISTRY: &str = "MELTEMI_NPM_REGISTRY";
/// The Diagrams releases, for their notes.
pub const DIAGRAMS_RELEASES: &str = "https://github.com/askenaz-dev/meltemi-diagrams/releases";

/// How long asking for a latest version may take.
pub const ASK_BUDGET: Duration = Duration::from_secs(20);
/// How long one download may take.
pub const DOWNLOAD_BUDGET: Duration = Duration::from_secs(600);

/// The addresses the updater asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sources {
    releases: String,
    npm: String,
}

impl Default for Sources {
    fn default() -> Self {
        Self::new(RELEASES, NPM_REGISTRY)
    }
}

impl Sources {
    #[must_use]
    pub fn new(releases: &str, npm: &str) -> Self {
        Self {
            releases: releases.trim_end_matches('/').to_string(),
            npm: npm.trim_end_matches('/').to_string(),
        }
    }

    /// The canonical addresses, or the mirrors the environment names.
    #[must_use]
    pub fn from_env() -> Self {
        let read = |name: &str, default: &str| {
            std::env::var(name)
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| default.to_string())
        };
        Self::new(
            &read(ENV_RELEASES, RELEASES),
            &read(ENV_NPM_REGISTRY, NPM_REGISTRY),
        )
    }

    /// The manifest of the IDE's latest release, through the host's
    /// version-free redirector (it spends no API quota).
    #[must_use]
    pub fn ide_manifest(&self) -> String {
        format!("{}/latest/download/release-manifest.json", self.releases)
    }

    /// One asset of the release `tag`: everything after the manifest is pinned
    /// to the tag it named, so a release published in between never mixes two
    /// versions.
    #[must_use]
    pub fn ide_asset(&self, tag: &str, name: &str) -> String {
        format!("{}/download/{tag}/{name}", self.releases)
    }

    /// The page of the release `tag`.
    #[must_use]
    pub fn ide_notes(&self, tag: &str) -> String {
        format!("{}/tag/{tag}", self.releases)
    }

    /// The page of the latest release, for what the updater cannot apply.
    #[must_use]
    pub fn ide_latest_page(&self) -> String {
        format!("{}/latest", self.releases)
    }

    /// The `latest` dist-tag of the Diagrams CLI.
    #[must_use]
    pub fn diagrams_latest(&self) -> String {
        format!("{}/@meltemi/diagrams-cli/latest", self.npm)
    }

    /// The page of a Diagrams release.
    #[must_use]
    pub fn diagrams_notes(version: &str) -> String {
        format!("{DIAGRAMS_RELEASES}/tag/v{version}")
    }

    /// Whether a mirror is a local folder (`file://`), which only the tests
    /// and a deliberate local mirror do. Nothing else ever leaves HTTPS.
    #[must_use]
    pub fn allows_file(&self) -> bool {
        self.releases.starts_with("file://") || self.npm.starts_with("file://")
    }
}

/// Why a request got no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    /// The system has no `curl`.
    NoCurl,
    /// `curl` ran and failed, or did not finish.
    Failed(String),
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoCurl => write!(f, "this system has no curl"),
            Self::Failed(why) => write!(f, "{why}"),
        }
    }
}

/// What asks the network. [`Curl`] in the product, a map in the tests.
pub trait Fetch {
    /// The body at `url`, as text.
    ///
    /// # Errors
    ///
    /// [`FetchError`] when there is no answer.
    fn text(&self, url: &str) -> Result<String, FetchError>;

    /// Writes the body at `url` to `dest`.
    ///
    /// # Errors
    ///
    /// [`FetchError`] when there is no answer; `dest` is then removed.
    fn file(&self, url: &str, dest: &Path) -> Result<(), FetchError>;
}

/// The system's own `curl` (umbrella D2).
#[derive(Debug, Clone)]
pub struct Curl {
    program: Option<PathBuf>,
    allow_file: bool,
}

impl Curl {
    /// The `curl` this system ships: `System32\curl.exe` on Windows 10 1803
    /// and later — by its full path, so nothing earlier on the `PATH` can stand
    /// in for it — otherwise `curl` on the `PATH`.
    #[must_use]
    pub fn system(sources: &Sources) -> Self {
        Self {
            program: system_curl(),
            allow_file: sources.allows_file(),
        }
    }

    fn args<'a>(&self, budget_text: &'a str) -> Vec<&'a str> {
        let protocols = if self.allow_file {
            "=https,file"
        } else {
            "=https"
        };
        vec![
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            protocols,
            "--proto-redir",
            protocols,
            "--max-time",
            budget_text,
        ]
    }

    fn run(&self, mut args: Vec<&str>, budget: Duration) -> Result<String, FetchError> {
        let program = self.program.as_ref().ok_or(FetchError::NoCurl)?;
        let url = args.pop().unwrap_or_default();
        args.push("--");
        args.push(url);
        // A little longer than curl's own `--max-time`, so curl gets to say why.
        let said =
            bounded(program, &args, budget + Duration::from_secs(5)).map_err(|e| match e {
                RunError::Missing => FetchError::NoCurl,
                other => FetchError::Failed(other.to_string()),
            })?;
        if said.status.success() {
            Ok(said.stdout)
        } else {
            let why = said.last_line();
            Err(FetchError::Failed(if why.is_empty() {
                format!("curl ended with {}", said.status)
            } else {
                why
            }))
        }
    }
}

impl Fetch for Curl {
    fn text(&self, url: &str) -> Result<String, FetchError> {
        let budget_text = ASK_BUDGET.as_secs().to_string();
        let mut args = self.args(&budget_text);
        args.push(url);
        self.run(args, ASK_BUDGET)
    }

    fn file(&self, url: &str, dest: &Path) -> Result<(), FetchError> {
        let budget_text = DOWNLOAD_BUDGET.as_secs().to_string();
        let dest_text = dest.to_string_lossy().into_owned();
        let mut args = self.args(&budget_text);
        args.push("--output");
        args.push(&dest_text);
        args.push(url);
        let result = self.run(args, DOWNLOAD_BUDGET).map(drop);
        if result.is_err() {
            let _ = std::fs::remove_file(dest);
        }
        result
    }
}

fn system_curl() -> Option<PathBuf> {
    if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let shipped = PathBuf::from(root).join("System32").join("curl.exe");
        if shipped.is_file() {
            return Some(shipped);
        }
        return super::installed::find_on_path(&["curl.exe"]);
    }
    super::installed::find_on_path(&["curl"])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_addresses_are_the_public_releases() {
        let sources = Sources::default();
        assert_eq!(
            sources.ide_manifest(),
            "https://github.com/askenaz-dev/meltemi/releases/latest/download/release-manifest.json"
        );
        assert_eq!(
            sources.ide_asset("v0.2.38", "SHA256SUMS"),
            "https://github.com/askenaz-dev/meltemi/releases/download/v0.2.38/SHA256SUMS"
        );
        assert_eq!(
            sources.diagrams_latest(),
            "https://registry.npmjs.org/@meltemi/diagrams-cli/latest"
        );
        assert!(!sources.allows_file());
    }

    #[test]
    fn a_mirror_is_trimmed_and_only_file_mirrors_allow_file() {
        let sources = Sources::new("file:///C:/mirror/releases/", "https://npm.example/");
        assert_eq!(
            sources.ide_manifest(),
            "file:///C:/mirror/releases/latest/download/release-manifest.json"
        );
        assert_eq!(
            sources.diagrams_latest(),
            "https://npm.example/@meltemi/diagrams-cli/latest"
        );
        assert!(sources.allows_file());
    }

    #[test]
    fn curl_is_asked_for_https_only_and_with_a_deadline() {
        let curl = Curl {
            program: None,
            allow_file: false,
        };
        let args = curl.args("20");
        let joined = args.join(" ");
        assert!(
            joined.contains("--proto =https --proto-redir =https"),
            "{joined}"
        );
        assert!(joined.contains("--max-time 20"), "{joined}");
        assert!(joined.contains("--fail"), "{joined}");
        // Nothing of the user: no header, no user agent, no cookie of ours.
        for never in [
            "-H",
            "--header",
            "-A",
            "--user-agent",
            "-b",
            "--cookie",
            "-u",
        ] {
            assert!(!args.contains(&never), "{never} must not be sent");
        }
    }

    #[test]
    fn without_curl_the_answer_says_so() {
        let curl = Curl {
            program: None,
            allow_file: false,
        };
        assert_eq!(
            curl.text("https://example.invalid").unwrap_err(),
            FetchError::NoCurl
        );
    }

    #[test]
    fn the_system_curl_reads_a_file_mirror() {
        let Some(program) = system_curl() else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("meltemi-curl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("hello.txt");
        std::fs::write(&file, "hola").unwrap();
        let url = format!(
            "file:///{}",
            file.to_string_lossy()
                .replace('\\', "/")
                .trim_start_matches('/')
        );
        let curl = Curl {
            program: Some(program),
            allow_file: true,
        };
        assert_eq!(curl.text(&url).unwrap(), "hola");
        let copy = dir.join("copy.txt");
        curl.file(&url, &copy).unwrap();
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "hola");
        // Without the mirror's permission, file:// is refused.
        let strict = Curl {
            program: system_curl(),
            allow_file: false,
        };
        assert!(strict.text(&url).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
