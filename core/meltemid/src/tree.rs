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
//!
//! Locating touches the disk before anybody decided anything, so it never
//! reaches another machine: a path on a share the session does not work in is
//! not located, and not looked at either.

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

/// The folder of the user's configuration that holds which rules of each
/// project a person accepted (reglas-de-un-repositorio-ajeno D3). It says what
/// is granted as surely as the rules files do: an agent that wrote it would
/// accept its own rules. Sealed whole, under every name it goes by.
const ACCEPTED: &str = crate::accepted_rules::DIR;

/// How a text names that folder whatever the configuration is called on each
/// platform: `~/.config/meltemi`, `%APPDATA%\meltemi\config`,
/// `~/Library/Application Support/meltemi`.
const ACCEPTED_SPELLINGS: &[&str] = &["meltemi/accepted-rules", "meltemi/config/accepted-rules"];

/// Meltemi's directory inside a project.
const MELTEMI_DIR: &str = ".meltemi";

/// How many entries of a folder are read to know whether something in it
/// governs. Past this nobody can say that nothing does, so a person is asked.
const MOST_ENTRIES: usize = 5_000;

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
    /// The folder of acceptances under it, as the configuration names it and
    /// as it resolves when it is a link.
    accepted: Vec<PathBuf>,
    /// Where the daemon keeps what sessions leave behind: their logs and the
    /// index. Nobody but the daemon writes there.
    data_dir: Option<PathBuf>,
    /// How a text may spell the configuration folder: as it resolves and as
    /// the daemon was given it. A temporary folder on Windows can be given by
    /// its short name and resolve to its long one; on macOS `/var` resolves to
    /// `/private/var`. A command spells whichever it was handed.
    config_spelled: Vec<String>,
    /// The same, for the folder of the daemon's records.
    data_spelled: Vec<String>,
}

impl SessionTree {
    /// The tree rooted at `root`, for a user whose configuration lives in
    /// `config_dir`.
    #[must_use]
    pub fn new(root: &Path, config_dir: Option<&Path>) -> Self {
        let config_spelled = config_dir.map_or_else(Vec::new, spellings);
        let config_dir = config_dir.and_then(resolve);
        let mut accepted = Vec::new();
        if let Some(dir) = &config_dir {
            let named = dir.join(ACCEPTED);
            if let Some(real) = resolve(&named).filter(|real| *real != named) {
                accepted.push(real);
            }
            accepted.push(named);
        }
        Self {
            root: root.to_path_buf(),
            real_root: resolve(root),
            config_dir,
            accepted,
            data_dir: None,
            config_spelled,
            data_spelled: Vec::new(),
        }
    }

    /// Whether a path is the folder of acceptances or inside it.
    fn in_accepted(&self, path: &Path) -> bool {
        self.accepted.iter().any(|dir| within(path, dir))
    }

    /// The same tree, for a daemon that keeps its records in `data_dir`. The
    /// log is what a session answers with for what it was granted, and a file
    /// an agent could write would answer for nothing (modo-sin-preguntas D2).
    #[must_use]
    pub fn keeping(mut self, data_dir: &Path) -> Self {
        self.data_dir = resolve(data_dir);
        self.data_spelled = spellings(data_dir);
        self
    }

    /// The root as the session was given it.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether the tree is somewhere: its root resolves, and is a folder that
    /// is there now. Of one that is not, nobody knows where the agent works,
    /// and so nobody can say that a call names nothing there.
    #[must_use]
    pub fn is_somewhere(&self) -> bool {
        self.real_root.as_deref().is_some_and(Path::is_dir)
    }

    /// Whether one of these words is the name of something at the root of the
    /// tree, which is where the agent works: an entry by its whole name or
    /// without its extension, in any case, or a name the platform keeps for a
    /// device in every folder.
    ///
    /// It is asked of the words of a call that says it names no file
    /// (herramientas-internas-del-agente D4). `build` runs `build.cmd`, and
    /// `license` opens `LICENSE` where the disk ignores the case; where it
    /// does not, this only asks more. A root nobody can list, or one with more
    /// entries than are read, holds whatever is asked of it.
    #[must_use]
    pub fn holds_any(&self, words: &[String]) -> bool {
        if words.is_empty() {
            return false;
        }
        let words: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
        if words.iter().any(|word| is_a_device(word)) {
            return true;
        }
        let Ok(entries) = std::fs::read_dir(&self.root) else {
            return true;
        };
        let mut left = MOST_ENTRIES;
        for entry in entries {
            let Ok(entry) = entry else {
                return true;
            };
            left -= 1;
            if left == 0 {
                return true;
            }
            let name = entry.file_name().to_string_lossy().to_lowercase();
            // The whole name, and the name up to each of its dots.
            let stems = name.match_indices('.').map(|(at, _)| &name[..at]);
            if std::iter::once(name.as_str())
                .chain(stems)
                .any(|known| !known.is_empty() && words.iter().any(|word| word == known))
            {
                return true;
            }
        }
        false
    }

    /// Locates a path an agent named. `None` when it is relative or cannot
    /// be resolved, and then nothing may be asserted about it.
    #[must_use]
    pub fn locate(&self, path: &str) -> Option<Located> {
        // One that starts at a root with no disk, as Windows allows, starts at
        // the root of the disk the agent works in.
        let path = Path::new(path);
        path.has_root()
            .then(|| self.look_at(&self.root.join(path)))
            .flatten()
    }

    /// Reads a path [`Self::locate`] would not, the way a tool does before it
    /// opens it: from the tree when it is relative, from the user's home when it
    /// starts there, with its `..` followed over the text, and as the plain path
    /// of this machine's disk when it is spelled through a device or a share of
    /// this machine.
    ///
    /// It is a reading and not a fact, so it is only ever a reason to refuse:
    /// what it finds sealed or denied is not granted, and nothing is granted for
    /// being found inside the tree by it. `None` when even the reading fails,
    /// and then nobody can say what the path is.
    #[must_use]
    pub fn guess(&self, path: &str) -> Option<Located> {
        self.look_at(&self.as_written(path))
    }

    /// Whether a text names one of the files that say what is granted, or the
    /// folder that holds them, wherever in a call it was said: an argument the
    /// engine does not know to be a path, or the text of a command.
    ///
    /// By its text first, which no spelling of a path gets round, and then as a
    /// path when it is short enough to be one. A text names a file when it ends
    /// in it: a sentence that mentions the rules file on its way to something
    /// else is not a call on it. It only ever asks more.
    #[must_use]
    pub fn names_what_is_sealed(&self, text: &str) -> bool {
        let spelled = text.replace('\\', "/").to_lowercase();
        // As the platform would open it: without the stream, the dots, the
        // blanks or the quotes it may trail.
        let spelled = spelled
            .trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '.'))
            .trim_end_matches("::$data")
            .trim_end_matches(':');
        if SEALED
            .iter()
            .any(|file| spelled.ends_with(&format!("{MELTEMI_DIR}/{file}")))
            || self.config_spelled.iter().any(|dir| {
                SEALED
                    .iter()
                    .any(|file| spelled.ends_with(&format!("{dir}/{file}")))
                    || spelled.contains(&format!("{dir}/{ACCEPTED}"))
            })
            || ACCEPTED_SPELLINGS
                .iter()
                .any(|named| spelled.contains(named))
            || self
                .data_spelled
                .iter()
                .any(|dir| spelled.contains(&format!("{dir}/")))
        {
            return true;
        }
        if text.contains(char::is_whitespace) || text.len() > LONGEST_PATH {
            // A command, or a sentence. What it names inside the tree is read
            // by its text above. What it names outside, the user's
            // configuration and the daemon's records, is read as the disk
            // reads it, word by word: a folder has more names than the one
            // the daemon was given (a short name, a link), and every one of
            // them leads there.
            let words = path_words(text);
            if words.len() > MOST_WORDS {
                return true;
            }
            return words.iter().any(|word| {
                self.place_of(word)
                    .is_some_and(|place| !place.inside && self.is_sealed(&place))
            });
        }
        self.place_of(text)
            .is_some_and(|place| self.is_sealed(&place))
    }

    /// Where a text leads read as a path, the way a tool would open it.
    fn place_of(&self, text: &str) -> Option<Located> {
        if text.len() > LONGEST_PATH {
            return None;
        }
        self.locate(text).or_else(|| self.guess(text))
    }

    /// Whether a place is, or is inside, what nobody but a person hands over.
    fn is_sealed(&self, place: &Located) -> bool {
        place.sealed || self.is_a_sealed_folder(&place.real)
    }

    /// Whether a folder is, by itself, one nobody but a person hands over: a
    /// project's `.meltemi`, the user's configuration, the daemon's records.
    fn is_a_sealed_folder(&self, real: &Path) -> bool {
        is_named(real, &[MELTEMI_DIR])
            || self.in_accepted(real)
            || [&self.config_dir, &self.data_dir]
                .into_iter()
                .flatten()
                .any(|dir| within(real, dir) && within(dir, real))
    }

    /// Whether a folder is or holds the user's configuration or the daemon's
    /// records: taking it takes them.
    fn holds_what_is_kept(&self, real: &Path) -> bool {
        [&self.config_dir, &self.data_dir]
            .into_iter()
            .flatten()
            .any(|dir| within(dir, real))
    }

    /// Locates the path prefix of a rule. A relative one is relative to the
    /// tree, which is what lets a project's rules file be shared between people.
    #[must_use]
    pub fn locate_prefix(&self, prefix: &str) -> Option<Located> {
        self.look_at(&self.root.join(prefix))
    }

    /// What a call that acts on a whole folder reaches: whether something inside
    /// it governs, and whether it is or holds the files that say what is granted.
    /// Moving `.meltemi` away, or another folder into its place, writes them as
    /// surely as opening them does.
    #[must_use]
    pub fn carries(&self, located: &Located) -> (bool, bool) {
        if is_named(&located.real, &[MELTEMI_DIR]) || self.holds_what_is_kept(&located.real) {
            return (true, true);
        }
        let mut governs = false;
        let mut left = MOST_ENTRIES;
        let mut folders = vec![located.real.clone()];
        while let Some(folder) = folders.pop() {
            let Ok(entries) = std::fs::read_dir(&folder) else {
                // Not a folder, or one nobody may read: the first has nothing
                // inside, and of the second nothing can be said.
                governs |= folder.is_dir();
                continue;
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if name == MELTEMI_DIR {
                    return (true, true);
                }
                governs |= GOVERNING_DIRS.contains(&name.as_str())
                    || GOVERNING_FILES.contains(&name.as_str());
                left = left.saturating_sub(1);
                if left == 0 {
                    return (true, true);
                }
                // A link moves or goes as a link; what it points at stays.
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    folders.push(entry.path());
                }
            }
        }
        (governs, false)
    }

    /// A path as its text says it, from the tree when it is relative, with its
    /// `..` followed over the text, a leading `~` taken for the user's home, and
    /// a spelling through a device or a share of this machine taken for the
    /// plain path it opens. It asserts nothing about the disk.
    #[must_use]
    pub fn as_written(&self, path: &str) -> PathBuf {
        let path = plain_spelling(path);
        let mut written = PathBuf::new();
        for part in self.root.join(path).components() {
            match part {
                Component::ParentDir => {
                    written.pop();
                }
                Component::CurDir => {}
                part => written.push(part),
            }
        }
        written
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

    /// Resolves a path and reads it under every name it goes by. The one it was
    /// asked for counts as much as the one it leads to: a `.meltemi` that links
    /// to `shared/` holds the same files under both.
    fn look_at(&self, path: &Path) -> Option<Located> {
        if reaches_another_machine(path, &self.root) {
            return None;
        }
        let mut located = self.read(resolve(path)?);
        let root = self.real_root.as_deref();
        for seen in names_on_the_way(path) {
            if let Some(relative) = root.and_then(|root| seen.strip_prefix(root).ok()) {
                located.governs |= names_govern(relative);
                located.sealed |= names_sealed(relative);
                located.secret |= holds_secrets(relative);
            }
            // Through a link in the project, or by a name of the folder
            // itself: the acceptances are written wherever this leads.
            located.sealed |= self.in_accepted(&seen);
        }
        located.governs |= located.sealed;
        Some(located)
    }

    fn read(&self, real: PathBuf) -> Located {
        let relative = self
            .real_root
            .as_ref()
            .and_then(|root| real.strip_prefix(root).ok());
        let in_config = self
            .config_dir
            .as_ref()
            .is_some_and(|dir| within(&real, dir));
        let in_data = self.data_dir.as_ref().is_some_and(|dir| within(&real, dir));
        let in_accepted = self.in_accepted(&real);
        // Inside the tree the names above its root do not count: a worktree may
        // live under `.claude/worktrees/`, and there the whole project would
        // read as governing. Outside it, only Meltemi's own files are named.
        let (governs, sealed) = match relative {
            Some(relative) => {
                let (governor, seal) = self.reaches_a_linked_governor(&real);
                (
                    names_govern(relative) || governor,
                    names_sealed(relative) || seal,
                )
            }
            None => (false, names_sealed(&real)),
        };
        let sealed = sealed || (in_config && is_named(&real, SEALED)) || in_data || in_accepted;
        Located {
            inside: relative.is_some(),
            governs: governs || sealed || in_config,
            sealed,
            secret: holds_secrets(&real),
            real,
        }
    }

    /// Whether `real` is inside what a governing name at the root links to: a
    /// `.claude` that points at `shared/claude` governs under both names. And
    /// whether it is one of the sealed files of a linked `.meltemi`.
    fn reaches_a_linked_governor(&self, real: &Path) -> (bool, bool) {
        let Some(root) = &self.real_root else {
            return (false, false);
        };
        let governs = GOVERNING_DIRS
            .iter()
            .chain(GOVERNING_FILES)
            .filter_map(|name| std::fs::canonicalize(root.join(name)).ok())
            .any(|governor| real.starts_with(governor));
        let inside_meltemi = std::fs::canonicalize(root.join(MELTEMI_DIR))
            .ok()
            .and_then(|dir| {
                real.strip_prefix(dir)
                    .ok()
                    .map(|rest| Path::new(MELTEMI_DIR).join(rest))
            });
        inside_meltemi.map_or((governs, false), |as_meltemi| {
            (
                governs || names_govern(&as_meltemi),
                names_sealed(&as_meltemi),
            )
        })
    }
}

/// The path as each folder on its way names it: the folder resolved, and the
/// rest as it was written. Where nothing on the way is a link, all of them are
/// the same path.
fn names_on_the_way(path: &Path) -> Vec<PathBuf> {
    path.ancestors()
        .skip(1)
        .filter_map(|head| {
            let rest = path.strip_prefix(head).ok()?;
            Some(climbed(&std::fs::canonicalize(head).ok()?, rest))
        })
        .collect()
}

/// `rest` below `head`, with its `..` followed over the text.
fn climbed(head: &Path, rest: &Path) -> PathBuf {
    let mut path = head.to_path_buf();
    for part in rest.components() {
        match part {
            Component::ParentDir => {
                path.pop();
            }
            Component::Normal(name) => path.push(name),
            _ => {}
        }
    }
    path
}

/// Whether looking at `path` would contact another machine, or a device, that
/// the session's own tree does not live on. Opening a share signs in to it, and
/// nobody has decided on this request yet.
#[cfg(windows)]
fn reaches_another_machine(path: &Path, root: &Path) -> bool {
    use std::path::Prefix;
    let share = |path: &Path| match path.components().next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::Disk(_) | Prefix::VerbatimDisk(_) => Ok(None),
            Prefix::UNC(host, name) | Prefix::VerbatimUNC(host, name) => Ok(Some((
                host.to_string_lossy().to_lowercase(),
                name.to_string_lossy().to_lowercase(),
            ))),
            Prefix::Verbatim(_) | Prefix::DeviceNS(_) => Err(()),
        },
        _ => Ok(None),
    };
    match share(path) {
        Ok(None) => false,
        Ok(there) => share(root) != Ok(there),
        Err(()) => true,
    }
}

/// Whether looking at `path` would contact another machine. Elsewhere a share is
/// mounted by a person before it has a path.
#[cfg(not(windows))]
fn reaches_another_machine(_path: &Path, _root: &Path) -> bool {
    false
}

/// Whether the text of a path nobody could locate is more than a plain name
/// below the project: it is absolute, climbs, names something that governs, or
/// carries what a file system reads as another name (`a:b`, `GIT~1`). It is the
/// reading for a rule that says nothing about paths: refusing is the safe side.
#[must_use]
pub fn text_is_suspect(path: &str) -> bool {
    let path = Path::new(path);
    path.is_absolute()
        || path.components().any(|part| match part {
            Component::Normal(name) => name.to_string_lossy().contains([':', '~']),
            Component::CurDir => false,
            _ => true,
        })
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
/// platforms ignore it, and on the third this only asks more. A name that
/// carries a stream (`a.toml::$DATA`) is the file it is a stream of.
fn names(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|part| match part {
            Component::Normal(name) => {
                let name = name.to_string_lossy().to_lowercase();
                Some(match name.split_once(':') {
                    Some((file, _stream)) if cfg!(windows) => file.to_string(),
                    _ => name,
                })
            }
            _ => None,
        })
        .collect()
}

/// How long a text may be and still be read as a path.
const LONGEST_PATH: usize = 1024;

/// How many words that look like paths a text is read for. Past this nobody
/// can say that none of them leads to what is sealed, so a person is asked.
const MOST_WORDS: usize = 256;

/// The words of a text that look like paths, as a shell would split them:
/// quotes keep a path with blanks whole, and what joins or redirects
/// commands separates words. A word written as `name=value` is read for its
/// value too.
fn path_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quote: Option<char> = None;
    for c in text.chars() {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) => word.push(c),
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c.is_whitespace()
                || matches!(c, ';' | '|' | '&' | '<' | '>' | '(' | ')' | '`') =>
            {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            }
            None => word.push(c),
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    let mut paths = Vec::new();
    for word in words {
        if let Some((_, value)) = word.split_once('=') {
            paths.push(value.to_string());
        }
        paths.push(word);
    }
    paths.retain(|word| word.contains(['/', '\\']) || word.starts_with('~'));
    paths
}

/// The ways a text may spell a folder the daemon was given: as it resolves,
/// and as it was given when that is a whole path.
fn spellings(given: &Path) -> Vec<String> {
    let mut spelled: Vec<String> = resolve(given)
        .iter()
        .map(|real| as_text(real))
        .chain(given.is_absolute().then(|| as_text(given)))
        .filter(|text| !text.is_empty())
        .collect();
    spelled.dedup();
    spelled
}

/// A path as text to look for inside another: `/` everywhere, one case, and
/// without the prefix Windows puts on a resolved path.
fn as_text(path: &Path) -> String {
    let text = path.display().to_string().replace('\\', "/").to_lowercase();
    text.trim_start_matches("//?/")
        .trim_end_matches('/')
        .to_string()
}

/// Whether `path` is `dir` or is inside it, in one case where the file system
/// ignores it. A folder that does not exist yet is spelled as each side wrote
/// it, and comparing it as the disk would is the only reading that holds.
fn within(path: &Path, dir: &Path) -> bool {
    if cfg!(any(windows, target_os = "macos")) {
        let lower = |path: &Path| PathBuf::from(path.to_string_lossy().to_lowercase());
        lower(path).starts_with(lower(dir))
    } else {
        path.starts_with(dir)
    }
}

/// A path as the plain one it opens: `~` is the user's home, and on Windows
/// the device namespace (`\\.\C:\x`, `\\?\C:\x`) and the administrative share
/// of this very machine (`\\localhost\C$\x`) are the disk.
///
/// Only the text is read. The share of another machine is left as it is, and
/// is not looked at.
fn plain_spelling(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix('~')
        && (rest.is_empty() || rest.starts_with(['/', '\\']))
        && let Some(home) = std::env::home_dir()
    {
        return home.join(rest.trim_start_matches(['/', '\\']));
    }
    #[cfg(windows)]
    if let Some(plain) = on_this_disk(path) {
        return PathBuf::from(plain);
    }
    PathBuf::from(path)
}

/// The plain path of a spelling through a device or a share of this machine.
#[cfg(windows)]
fn on_this_disk(path: &str) -> Option<String> {
    let path = path.replace('/', "\\");
    let rest = path.strip_prefix("\\\\")?;
    let (first, rest) = rest.split_once('\\')?;
    let disk = |text: &str| {
        let mut chars = text.chars();
        matches!(
            (chars.next(), chars.next()),
            (Some(letter), Some(':')) if letter.is_ascii_alphabetic()
        )
    };
    if matches!(first, "." | "?") {
        // `\\?\UNC\host\share\x` is the share spelled the long way.
        if let Some(share) = rest
            .strip_prefix("UNC\\")
            .or_else(|| rest.strip_prefix("unc\\"))
        {
            return on_this_disk(&format!("\\\\{share}"));
        }
        return disk(rest).then(|| rest.to_string());
    }
    let this_machine = std::env::var("COMPUTERNAME").unwrap_or_default();
    let here = ["localhost", "127.0.0.1", "::1", "[::1]"]
        .iter()
        .any(|name| first.eq_ignore_ascii_case(name))
        || (!this_machine.is_empty() && first.eq_ignore_ascii_case(&this_machine));
    if !here {
        return None;
    }
    // `C$\x` is `C:\x`.
    let (share, below) = rest.split_once('\\').unwrap_or((rest, ""));
    let letter = share.strip_suffix('$')?;
    (letter.len() == 1 && letter.chars().all(|c| c.is_ascii_alphabetic()))
        .then(|| format!("{letter}:\\{below}"))
}

/// Whether a word, in lower case, is a name Windows keeps for a device in
/// every folder: opening `NUL` or `COM1` there opens the device. Asked on every
/// platform, where it only asks more.
fn is_a_device(word: &str) -> bool {
    matches!(word, "con" | "prn" | "aux" | "nul")
        || ["com", "lpt"].iter().any(|port| {
            word.strip_prefix(port).is_some_and(|number| {
                matches!(
                    number,
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        })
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
    // A search says which files it wants with a pattern, and one that spells a
    // secret's name has named it.
    if name.contains(['*', '?', '[', '{']) {
        return name
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(|word| {
                matches!(word, "env" | "npmrc" | "netrc" | "pypirc" | "pem" | "key")
                    || word.starts_with("id_")
            });
    }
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

    /// Links a folder, as each platform lets anybody do it.
    pub(crate) fn link(to: &Path, from: &Path) {
        #[cfg(unix)]
        std::os::unix::fs::symlink(to, from).expect("a link");
        #[cfg(windows)]
        {
            let plain = |path: &Path| path.display().to_string().replace('/', "\\");
            let made = std::process::Command::new("cmd")
                .args(["/c", "mklink", "/J", &plain(from), &plain(to)])
                .output()
                .expect("a junction");
            assert!(made.status.success(), "{made:?}");
        }
    }

    #[test]
    fn a_linked_governor_governs_under_both_names() {
        // Scenario: Un enlace gobierna con sus dos nombres
        let scratch = Scratch::new("governor");
        let repo = scratch.repo();
        for folder in ["shared/claude", "shared/mel", "shared/web", "packages/web"] {
            std::fs::create_dir_all(repo.join(folder)).expect("a folder");
        }
        link(&repo.join("shared/claude"), &repo.join(".claude"));
        link(&repo.join("shared/mel"), &repo.join(".meltemi"));
        link(&repo.join("shared/web"), &repo.join("packages/web/.claude"));
        let tree = SessionTree::new(&repo, None);
        let at = |path: &str| tree.locate(&scratch.at(path)).expect("resolved");
        for path in [
            ".claude/settings.json",
            "shared/claude/settings.json",
            "packages/web/.claude/settings.json",
            ".meltemi/constitution.md",
            "shared/mel/constitution.md",
        ] {
            assert!(at(path).governs, "{path}");
            assert!(!at(path).sealed, "{path}");
        }
        for path in [".meltemi/permissions.toml", "shared/mel/permissions.toml"] {
            assert!(at(path).sealed && at(path).governs, "{path}");
        }
        assert!(
            !at("shared/mel/changes/x/design.md").governs,
            "ordinary work"
        );
    }

    #[test]
    fn a_folder_is_everything_in_it() {
        let scratch = Scratch::new("folder");
        let repo = scratch.repo();
        for folder in [
            "packages/web/.claude",
            "packages/api/src",
            ".meltemi",
            "deep/a/.meltemi",
        ] {
            std::fs::create_dir_all(repo.join(folder)).expect("a folder");
        }
        let tree = SessionTree::new(&repo, None);
        let carries = |path: &str| tree.carries(&tree.locate(&scratch.at(path)).expect("resolved"));
        assert_eq!(carries("packages/api"), (false, false));
        assert_eq!(carries("packages"), (true, false), "a nested one governs");
        assert_eq!(
            carries("deep"),
            (true, true),
            "and one that says what is granted"
        );
        assert_eq!(carries(".meltemi"), (true, true));
        assert_eq!(
            carries("later/.meltemi"),
            (true, true),
            "before it exists too"
        );
        assert_eq!(carries(""), (true, true), "the whole project");
        assert_eq!(carries("src/a.rs"), (false, false), "a file holds nothing");
    }

    #[cfg(windows)]
    #[test]
    fn locating_a_path_contacts_nobody() {
        // Scenario: Ubicar una ruta no contacta otro equipo
        let scratch = Scratch::new("share");
        let tree = SessionTree::new(&scratch.repo(), None);
        let started = std::time::Instant::now();
        for there in [
            r"\\192.0.2.1\share\x.txt",
            "//192.0.2.1/share/x.txt",
            r"\\?\UNC\192.0.2.1\share\x.txt",
            r"\\.\pipe\x",
            r"\\?\GLOBALROOT\Device\x",
        ] {
            assert_eq!(tree.locate(there), None, "{there}");
            assert_eq!(tree.locate_prefix(there), None, "nor for a rule: {there}");
        }
        assert!(started.elapsed() < std::time::Duration::from_secs(2));
        // A disk under its other spelling is still this machine's.
        let verbatim = format!(r"\\?\{}", scratch.at("src").replace('/', "\\"));
        assert!(tree.locate(&verbatim).expect("a local path").inside);
        // And a project that lives on a share works there.
        let on_share = Path::new(r"\\host\work\repo");
        assert!(!reaches_another_machine(
            Path::new(r"\\HOST\Work\repo\a"),
            on_share
        ));
        assert!(reaches_another_machine(
            Path::new(r"\\host\other\a"),
            on_share
        ));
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

/// Where the acceptances of a project's rules are, under every name
/// (reglas-de-un-repositorio-ajeno D3).
#[cfg(test)]
mod acceptances {
    use super::tests::{Scratch, link};
    use super::*;

    #[test]
    fn the_folder_of_acceptances_is_sealed_wherever_it_is_reached_from() {
        // Scenario: Nadie se acepta las reglas
        let scratch = Scratch::new("tree-accepted");
        let config = scratch.0.join("config");
        let folder = config.join(ACCEPTED);
        std::fs::create_dir_all(&folder).expect("the folder");
        std::fs::write(folder.join("a.toml"), "").expect("a store");
        let tree = SessionTree::new(&scratch.repo(), Some(&config));
        let sealed = |path: &Path| {
            tree.locate(&path.display().to_string())
                .expect("located")
                .sealed
        };
        assert!(sealed(&folder));
        assert!(sealed(&folder.join("a.toml")));
        assert!(sealed(&folder.join("new.toml")), "before it exists");
        assert!(sealed(&folder.join("deep/er.toml")));
        assert!(
            !sealed(&config.join("harness/a.md")),
            "the rest of the configuration governs"
        );
        assert!(
            tree.locate(&config.join("harness/a.md").display().to_string())
                .expect("located")
                .governs
        );
        // Moving the configuration takes it with it.
        let place = tree.locate(&config.display().to_string()).expect("located");
        assert_eq!(tree.carries(&place), (true, true));
        // A link of the project's that leads there is sealed by where it leads.
        link(&folder, &scratch.repo().join("acc"));
        assert!(sealed(&scratch.repo().join("acc").join("a.toml")));
        assert!(sealed(&scratch.repo().join("acc").join("new.toml")));
        // Said in a text, as a command or an argument says it.
        for text in [
            folder.join("a.toml").display().to_string(),
            r"%APPDATA%\Meltemi\config\accepted-rules\x.toml".to_string(),
            "~/.config/meltemi/accepted-rules/".to_string(),
            "cp x ~/Library/Application Support/meltemi/accepted-rules/x.toml".to_string(),
        ] {
            assert!(tree.names_what_is_sealed(&text), "{text}");
        }
        assert!(!tree.names_what_is_sealed("docs/accepted-rules.md"));
    }

    #[test]
    fn a_command_spelling_the_configuration_as_it_was_given_names_the_acceptances() {
        // Scenario: Nadie se acepta las reglas
        // A folder goes by more names than the one it resolves to: a short name
        // on Windows, `/var` for `/private/var` on macOS, a `..`, a link. A
        // command spells whichever it was handed, so its words that lead out of
        // the tree are read as the disk reads them.
        let scratch = Scratch::new("tree-accepted-given");
        std::fs::create_dir_all(scratch.0.join("by")).expect("a detour");
        let config = scratch.0.join("config");
        std::fs::create_dir_all(config.join(ACCEPTED)).expect("the folder");
        let given = scratch.0.join("by").join("..").join("config");
        let data = scratch.0.join("data");
        std::fs::create_dir_all(&data).expect("the records");
        let data_given = scratch.0.join("by").join("..").join("data");
        let tree = SessionTree::new(&scratch.repo(), Some(&given)).keeping(&data_given);
        // Another name the daemon never heard: a link that leads there.
        let alias = scratch.0.join("alias");
        link(&config, &alias);
        for text in [
            format!(
                "cp evil.toml {}",
                alias.join(ACCEPTED).join("a.toml").display()
            ),
            format!(
                "cp evil.toml \"{}\"",
                alias.join(ACCEPTED).join("new.toml").display()
            ),
            format!("tool --out={}", alias.join("permissions.toml").display()),
            format!(
                "cp evil.toml {}",
                given.join(ACCEPTED).join("a.toml").display()
            ),
            format!(
                "cp evil.toml {}",
                config.join(ACCEPTED).join("a.toml").display()
            ),
            format!("echo x > {}", given.join("permissions.toml").display()),
            format!("echo x > {}", data_given.join("index.jsonl").display()),
            format!("echo x > {}", data.join("index.jsonl").display()),
        ] {
            assert!(tree.names_what_is_sealed(&text), "{text}");
        }
        // Inside the tree a sentence is still read by its text: one that names
        // the rules file on its way to something else is not a call on it.
        assert!(!tree.names_what_is_sealed("See .meltemi/permissions.toml for the rules."));
    }

    #[test]
    fn a_folder_of_acceptances_that_is_a_link_is_sealed_under_both_names() {
        let scratch = Scratch::new("tree-accepted-link");
        let config = scratch.0.join("config");
        let target = scratch.0.join("kept");
        std::fs::create_dir_all(&target).expect("where it leads");
        std::fs::create_dir_all(&config).expect("the configuration");
        link(&target, &config.join(ACCEPTED));
        let tree = SessionTree::new(&scratch.repo(), Some(&config));
        for path in [config.join(ACCEPTED).join("a.toml"), target.join("a.toml")] {
            let place = tree.locate(&path.display().to_string()).expect("located");
            assert!(place.sealed, "{}", path.display());
        }
    }

    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn another_case_is_the_same_folder() {
        let scratch = Scratch::new("tree-accepted-case");
        let config = scratch.0.join("Config");
        std::fs::create_dir_all(config.join(ACCEPTED)).expect("the folder");
        let tree = SessionTree::new(&scratch.repo(), Some(&config));
        let shouted = scratch
            .0
            .join("CONFIG")
            .join("ACCEPTED-RULES")
            .join("x.toml");
        assert!(
            tree.locate(&shouted.display().to_string())
                .expect("located")
                .sealed
        );
    }
}
