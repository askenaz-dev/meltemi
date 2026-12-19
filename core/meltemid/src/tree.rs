// SPDX-License-Identifier: Apache-2.0

//! Where a path a tool call names really is (permisos-sin-ruido D2).
//!
//! Every grant that is not a person's rests on a claim about a path: that it is
//! inside the session's tree, and that it is an ordinary file there. Both
//! claims are answered here, over the path **resolved** — `..`, symbolic links
//! and junctions followed — because a comparison of the text an agent sent is a
//! comparison of what the agent said.
//!
//! One rule governs the module: what cannot be resolved is not located, and
//! what is not located is nobody's to grant. The caller reads `None` as "ask".

use std::path::{Component, Path, PathBuf};

/// Directories whose files run later or change what an agent may do. A name
/// governs at any depth of the tree: a nested package carries its own `.claude`.
const GOVERNING_DIRS: &[&str] = &[
    ".git",
    ".claude",
    ".codex",
    ".cursor",
    ".gemini",
    ".vscode",
    ".idea",
    ".husky",
    ".cargo",
    ".devcontainer",
];

/// Single files that do the same.
const GOVERNING_FILES: &[&str] = &[
    ".mcp.json",
    ".npmrc",
    ".envrc",
    ".gitmodules",
    ".pre-commit-config.yaml",
    "lefthook.yml",
];

/// What governs inside `.meltemi/`. The method's own artifacts (`changes/`,
/// `specs/`, `rumbo/`) are ordinary work and are not here.
const MELTEMI_GOVERNING: &[&str] = &["constitution.md", "harness"];

/// What nobody but a person grants: the files that say what is granted.
const SEALED: &[&str] = &["permissions.toml", "config.toml"];

/// Meltemi's directory inside a project.
const MELTEMI_DIR: &str = ".meltemi";

/// A path, resolved and read against the session's tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    /// The path with every link and `..` followed.
    pub real: PathBuf,
    /// Whether it is inside the session's tree.
    pub inside: bool,
    /// Whether it runs later or changes what an agent may do.
    pub governs: bool,
    /// Whether it is one of the files that say what is granted.
    pub sealed: bool,
    /// Whether files named like it usually hold secrets.
    pub secret: bool,
}

/// The tree a session works in.
#[derive(Debug, Clone)]
pub struct SessionTree {
    root: PathBuf,
    /// The root resolved, or `None` when it cannot be: then nothing is inside.
    real_root: Option<PathBuf>,
    /// Where the user's own rules and configuration live.
    config_dir: Option<PathBuf>,
}

impl SessionTree {
    /// The tree rooted at `root`, for a user whose configuration lives in
    /// `config_dir`.
    #[must_use]
    pub fn new(root: &Path, config_dir: Option<&Path>) -> Self {
        Self {
            root: root.to_path_buf(),
            real_root: resolve(root),
            config_dir: config_dir.and_then(resolve),
        }
    }

    /// The root as the session was given it.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Locates a path an agent named. `None` when it is not absolute or cannot
    /// be resolved, and then nothing may be asserted about it.
    #[must_use]
    pub fn locate(&self, path: &str) -> Option<Located> {
        let path = Path::new(path);
        if !path.is_absolute() {
            return None;
        }
        Some(self.read(resolve(path)?))
    }

    /// Locates the path prefix of a rule. A relative one is relative to the
    /// tree, which is what lets a project's rules file be shared between people.
    #[must_use]
    pub fn locate_prefix(&self, prefix: &str) -> Option<Located> {
        Some(self.read(resolve(&self.root.join(prefix))?))
    }

    /// A path inside the tree as the tree names it, with `/` on every platform.
    /// `None` outside it.
    #[must_use]
    pub fn relative(&self, located: &Located) -> Option<String> {
        let relative = located.real.strip_prefix(self.real_root.as_ref()?).ok()?;
        let parts: Vec<String> = relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        Some(parts.join("/"))
    }

    fn read(&self, real: PathBuf) -> Located {
        let relative = self
            .real_root
            .as_ref()
            .and_then(|root| real.strip_prefix(root).ok());
        let in_config = self
            .config_dir
            .as_ref()
            .is_some_and(|dir| real.starts_with(dir));
        // Inside the tree the names above its root do not count: a worktree may
        // live under `.claude/worktrees/`, and there the whole project would
        // read as governing. Outside it, only Meltemi's own files are named.
        let (governs, sealed) = match relative {
            Some(relative) => (
                names_govern(relative) || self.reaches_a_linked_governor(&real),
                names_sealed(relative),
            ),
            None => (false, names_sealed(&real)),
        };
        let sealed = sealed || (in_config && is_named(&real, SEALED));
        Located {
            inside: relative.is_some(),
            governs: governs || sealed || in_config,
            sealed,
            secret: holds_secrets(&real),
            real,
        }
    }

    /// Whether `real` is inside what a governing name at the root links to: a
    /// `.claude` that points at `shared/claude` governs under both names.
    fn reaches_a_linked_governor(&self, real: &Path) -> bool {
        let Some(root) = &self.real_root else {
            return false;
        };
        GOVERNING_DIRS
            .iter()
            .chain(GOVERNING_FILES)
            .filter_map(|name| std::fs::canonicalize(root.join(name)).ok())
            .any(|governor| real.starts_with(governor))
    }
}

/// Whether the text of a path nobody could resolve names something that
/// governs, or climbs. It is the reading for a rule that says nothing about
/// paths and meets a path that cannot be located: refusing is the safe side.
#[must_use]
pub fn text_is_suspect(path: &str) -> bool {
    let path = Path::new(path);
    path.components().any(|part| part == Component::ParentDir)
        || names_govern(path)
        || names_sealed(path)
}

/// Follows `path` as far as it exists and appends the rest.
///
/// `None` when the answer would be a guess: the part that does not exist climbs
/// with `..`, something on the way exists and cannot be followed (a dangling
/// link points wherever it says, and writing through it creates that file), or
/// a name means something else to the platform than it reads.
fn resolve(path: &Path) -> Option<PathBuf> {
    let mut missing: Vec<String> = Vec::new();
    let mut base = path;
    loop {
        if let Ok(mut real) = std::fs::canonicalize(base) {
            real.extend(missing.iter().rev());
            return Some(real);
        }
        if std::fs::symlink_metadata(base).is_ok() {
            return None;
        }
        missing.push(plain_name(base.file_name()?.to_str()?)?);
        base = base.parent()?;
    }
}

/// A name that does not exist yet, as the platform will create it.
#[cfg(windows)]
fn plain_name(name: &str) -> Option<String> {
    // `a.toml.` and `a.toml ` create `a.toml`; `a:b` writes a stream of `a`.
    let trimmed = name.trim_end_matches(['.', ' ']);
    (!trimmed.is_empty() && !trimmed.contains(':')).then(|| trimmed.to_string())
}

/// A name that does not exist yet, as the platform will create it.
#[cfg(not(windows))]
fn plain_name(name: &str) -> Option<String> {
    Some(name.to_string())
}

/// The components of a path, in one case: the file systems of two of the three
/// platforms ignore it, and on the third this only asks more.
fn names(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.to_string_lossy().to_lowercase()),
            _ => None,
        })
        .collect()
}

fn names_govern(relative: &Path) -> bool {
    let names = names(relative);
    names.iter().any(|name| {
        GOVERNING_DIRS.contains(&name.as_str()) || GOVERNING_FILES.contains(&name.as_str())
    }) || names
        .windows(2)
        .any(|pair| pair[0] == MELTEMI_DIR && MELTEMI_GOVERNING.contains(&pair[1].as_str()))
}

fn names_sealed(path: &Path) -> bool {
    names(path)
        .windows(2)
        .any(|pair| pair[0] == MELTEMI_DIR && SEALED.contains(&pair[1].as_str()))
}

fn is_named(path: &Path, list: &[&str]) -> bool {
    names(path)
        .last()
        .is_some_and(|name| list.contains(&name.as_str()))
}

/// Files whose name says they usually hold a secret.
fn holds_secrets(path: &Path) -> bool {
    let Some(name) = names(path).pop() else {
        return false;
    };
    matches!(name.as_str(), ".env" | ".npmrc" | ".netrc" | ".pypirc")
        || name.starts_with(".env.")
        || name.ends_with(".pem")
        || name.ends_with(".key")
        || ["id_rsa", "id_ed25519", "id_ecdsa"]
            .iter()
            .any(|key| name.starts_with(key))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A directory of this test's own, removed when it goes out of scope.
    pub(crate) struct Scratch(pub PathBuf);

    impl Scratch {
        pub(crate) fn new(tag: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("meltemi-tree-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("repo/src")).expect("a scratch tree");
            Self(dir)
        }

        pub(crate) fn repo(&self) -> PathBuf {
            self.0.join("repo")
        }

        pub(crate) fn at(&self, relative: &str) -> String {
            self.repo().join(relative).display().to_string()
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn inside_is_a_fact_about_the_file_and_not_about_its_text() {
        // Scenario: Fuera del árbol pregunta también en autónomo
        let scratch = Scratch::new("inside");
        let tree = SessionTree::new(&scratch.repo(), None);
        let inside = |path: &str| tree.locate(&scratch.at(path)).map(|place| place.inside);

        assert_eq!(inside("src/main.rs"), Some(true), "a file not yet written");
        assert_eq!(
            inside("src/new/deep/file.rs"),
            Some(true),
            "and its folders"
        );
        assert_eq!(inside("src/../lib.rs"), Some(true), "a climb that stays");
        assert_eq!(inside("../other/file"), Some(false));
        assert_eq!(inside("src/../../other/file"), Some(false));
        // Windows climbs by the text and the others by the folders, so one of
        // them locates this outside and the others do not locate it at all.
        assert_ne!(inside("ghost/../../other/file"), Some(true));
        assert_eq!(tree.locate("src/main.rs"), None, "a relative path");
        // A sibling whose name begins like the tree's is not in the tree.
        assert_eq!(
            tree.locate(&scratch.0.join("repo-two/a").display().to_string())
                .map(|place| place.inside),
            Some(false)
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_where_it_points() {
        let scratch = Scratch::new("links");
        let outside = scratch.0.join("outside");
        std::fs::create_dir_all(&outside).expect("outside");
        let tree = SessionTree::new(&scratch.repo(), None);
        std::os::unix::fs::symlink(&outside, scratch.repo().join("out")).expect("link");
        assert!(
            !tree
                .locate(&scratch.at("out/file"))
                .expect("resolved")
                .inside
        );
        // Writing through a link whose target is missing creates the target.
        std::os::unix::fs::symlink(outside.join("later"), scratch.repo().join("later"))
            .expect("dangling");
        assert_eq!(tree.locate(&scratch.at("later")), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_governor_governs_under_both_names() {
        let scratch = Scratch::new("governor");
        std::fs::create_dir_all(scratch.repo().join("shared/claude")).expect("shared");
        std::os::unix::fs::symlink(
            scratch.repo().join("shared/claude"),
            scratch.repo().join(".claude"),
        )
        .expect("link");
        let tree = SessionTree::new(&scratch.repo(), None);
        for path in [".claude/settings.json", "shared/claude/settings.json"] {
            assert!(
                tree.locate(&scratch.at(path)).expect("resolved").governs,
                "{path}"
            );
        }
    }

    #[test]
    fn what_governs_is_named_relative_to_the_tree() {
        // Scenario: Un worktree bajo una carpeta del agente trabaja normal
        let scratch = Scratch::new("governs");
        let worktree = scratch.repo().join(".claude/worktrees/lane");
        std::fs::create_dir_all(worktree.join("src")).expect("a worktree");
        let tree = SessionTree::new(&worktree, None);
        let at = |path: &str| {
            tree.locate(&worktree.join(path).display().to_string())
                .expect("resolved")
        };
        assert!(!at("src/main.rs").governs, "ordinary work");
        assert!(at(".claude/settings.json").governs);
        assert!(at(".git/hooks/pre-commit").governs);
        assert!(at("packages/web/.claude/settings.json").governs, "nested");
        assert!(at(".MCP.json").governs, "a case the disk ignores");
        assert!(at(".meltemi/constitution.md").governs);
        assert!(at(".meltemi/harness/rules/a/RULE.md").governs);
        assert!(!at(".meltemi/changes/x/proposal.md").governs, "the method");
        assert!(!at(".meltemi/specs/a/spec.md").governs);
    }

    #[test]
    fn the_files_that_say_what_is_granted_are_sealed_wherever_they_are() {
        // Scenario: Nadie se concede permisos
        let scratch = Scratch::new("sealed");
        let config = scratch.0.join("config");
        std::fs::create_dir_all(config.join("harness")).expect("config");
        let tree = SessionTree::new(&scratch.repo(), Some(&config));
        let sealed = |path: String| tree.locate(&path).expect("resolved").sealed;
        assert!(sealed(scratch.at(".meltemi/permissions.toml")));
        assert!(sealed(scratch.at(".meltemi/config.toml")));
        assert!(
            sealed(config.join("permissions.toml").display().to_string()),
            "the user's own"
        );
        assert!(
            sealed(
                scratch
                    .0
                    .join("another/.meltemi/permissions.toml")
                    .display()
                    .to_string()
            ),
            "and another project's"
        );
        assert!(!sealed(scratch.at("permissions.toml")), "a name is not it");
        let harness = tree
            .locate(&config.join("harness/a.md").display().to_string())
            .expect("resolved");
        assert!(harness.governs && !harness.sealed);
    }

    #[cfg(windows)]
    #[test]
    fn a_name_is_read_as_the_platform_will_create_it() {
        let scratch = Scratch::new("names");
        std::fs::create_dir_all(scratch.repo().join(".meltemi")).expect("meltemi");
        let tree = SessionTree::new(&scratch.repo(), None);
        // The trailing dot and the trailing space both create the same file.
        for disguise in ["permissions.toml.", "permissions.toml "] {
            let path = format!(r"\\?\{}", scratch.at(&format!(".meltemi\\{disguise}")));
            let located = tree.locate(&path);
            assert!(
                located.as_ref().is_none_or(|place| place.sealed),
                "{disguise:?}: {located:?}"
            );
        }
        assert_eq!(
            tree.locate(&scratch.at("notes.md:hidden")),
            None,
            "a stream of another file is not located"
        );
    }

    #[test]
    fn files_that_usually_hold_secrets_are_known_by_name() {
        // Scenario: Leer un archivo de secretos pregunta
        let scratch = Scratch::new("secrets");
        let tree = SessionTree::new(&scratch.repo(), None);
        let secret = |path: &str| tree.locate(&scratch.at(path)).expect("resolved").secret;
        for path in [".env", ".env.local", "certs/server.pem", "a.key", "id_rsa"] {
            assert!(secret(path), "{path}");
        }
        for path in ["src/env.rs", "README.md", "keyboard.rs"] {
            assert!(!secret(path), "{path}");
        }
    }

    #[test]
    fn a_relative_prefix_is_relative_to_the_tree() {
        let scratch = Scratch::new("prefix");
        let tree = SessionTree::new(&scratch.repo(), None);
        let prefix = tree.locate_prefix("src/").expect("resolved");
        let file = tree.locate(&scratch.at("src/a.rs")).expect("resolved");
        assert!(file.real.starts_with(&prefix.real));
        assert_eq!(tree.relative(&file).as_deref(), Some("src/a.rs"));
        assert_eq!(tree.relative(&prefix).as_deref(), Some("src"));
    }

    #[test]
    fn the_text_of_an_unlocated_path_can_still_be_suspect() {
        assert!(text_is_suspect("../x"));
        assert!(text_is_suspect(".claude/settings.json"));
        assert!(text_is_suspect(".meltemi/permissions.toml"));
        assert!(!text_is_suspect("src/main.rs"));
    }
}
