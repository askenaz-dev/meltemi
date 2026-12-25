// SPDX-License-Identifier: Apache-2.0

//! Which of a project's rules a person accepted on this machine
//! (reglas-de-un-repositorio-ajeno D1 to D5).
//!
//! A project keeps its rules in `.meltemi/permissions.toml`, inside the
//! repository, and whoever writes the repository writes that file. Its `deny`
//! rules govern as they are: restricting needs nobody's leave. Its `allow`
//! rules govern only once a person accepts them here, one by one and by what
//! they say.
//!
//! - **A rule is its five fields**: effect, tool, command prefix, `exact` and
//!   path prefix, exactly as the file was read. Two rules are the same when
//!   all five are; any difference, however small, is another rule, and it
//!   waits. The scope is not one of them: it is where the rule was read.
//! - **The acceptance lives in the user's configuration folder**,
//!   `<config>/accepted-rules/<project key>.toml`, and never in the
//!   repository. The engine seals that folder like the rules files
//!   ([`crate::tree`]): an agent that could write it would accept its own
//!   rules.
//! - **What cannot be told is not accepted.** A store nobody can read, one
//!   written for another folder, one that is a link, has another name or lives
//!   inside the project, and a root that does not resolve: then every `allow`
//!   of the project waits and asks.
//! - **What is accepted is what was seen.** A listing carries a fingerprint of
//!   everything it showed, in its order, and a change made with it is refused
//!   when the file says something else by then: a `git pull` may land between
//!   looking and accepting.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use meltemi_proto::{PermissionRule, PermissionRuleEffect, PermissionRuleScope};

/// The folder of the user's configuration where acceptances are kept.
pub const DIR: &str = "accepted-rules";

/// One change to the store at a time, from read to write: two people accepting
/// at once must not lose each other's rules.
static WRITING: Mutex<()> = Mutex::new(());

/// A rule as what it says, in the form the store keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Said {
    effect: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tool: Option<String>,
    #[serde(
        default,
        rename = "command-prefix",
        skip_serializing_if = "Option::is_none"
    )]
    command_prefix: Option<String>,
    exact: bool,
    #[serde(
        default,
        rename = "path-prefix",
        skip_serializing_if = "Option::is_none"
    )]
    path_prefix: Option<String>,
}

impl Said {
    fn of(rule: &PermissionRule) -> Self {
        Self {
            effect: match rule.effect {
                PermissionRuleEffect::Allow => "allow",
                PermissionRuleEffect::Deny => "deny",
            }
            .to_string(),
            tool: rule.tool.clone(),
            command_prefix: rule.command_prefix.clone(),
            exact: rule.exact,
            path_prefix: rule.path_prefix.clone(),
        }
    }

    /// The rule it is, as a rule of the project. `None` for an effect nobody
    /// writes: it is not a rule, and it accepts nothing.
    fn rule(&self) -> Option<PermissionRule> {
        let effect = match self.effect.as_str() {
            "allow" => PermissionRuleEffect::Allow,
            "deny" => PermissionRuleEffect::Deny,
            _ => return None,
        };
        Some(PermissionRule {
            effect,
            tool: self.tool.clone(),
            command_prefix: self.command_prefix.clone(),
            exact: self.exact,
            path_prefix: self.path_prefix.clone(),
            scope: PermissionRuleScope::Project,
        })
    }
}

/// An accepted rule and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    effect: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tool: Option<String>,
    #[serde(
        default,
        rename = "command-prefix",
        skip_serializing_if = "Option::is_none"
    )]
    command_prefix: Option<String>,
    exact: bool,
    #[serde(
        default,
        rename = "path-prefix",
        skip_serializing_if = "Option::is_none"
    )]
    path_prefix: Option<String>,
    /// When it was accepted, RFC 3339.
    at: String,
}

impl Kept {
    fn said(&self) -> Said {
        Said {
            effect: self.effect.clone(),
            tool: self.tool.clone(),
            command_prefix: self.command_prefix.clone(),
            exact: self.exact,
            path_prefix: self.path_prefix.clone(),
        }
    }

    fn new(said: Said, at: String) -> Self {
        Self {
            effect: said.effect,
            tool: said.tool,
            command_prefix: said.command_prefix,
            exact: said.exact,
            path_prefix: said.path_prefix,
            at,
        }
    }
}

/// The store of one project, as the file holds it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    /// The project's root, resolved: a store found under another root's key
    /// accepts nothing.
    root: String,
    #[serde(default)]
    accepted: Vec<Kept>,
    /// The rules a person saw and left without accepting.
    #[serde(default)]
    seen: Vec<Said>,
}

/// Whether two rules are the same rule: the five fields, exactly.
#[must_use]
pub fn same(one: &PermissionRule, other: &PermissionRule) -> bool {
    Said::of(one) == Said::of(other)
}

/// Whether an `allow` names no command and no path: it grants everything of
/// its tool, or everything.
#[must_use]
pub fn is_broad(rule: &PermissionRule) -> bool {
    rule.effect == PermissionRuleEffect::Allow
        && rule.command_prefix.is_none()
        && rule.path_prefix.is_none()
}

/// What a person accepted, and saw, of one project's rules on this machine.
#[derive(Debug, Clone, Default)]
pub struct Acceptance {
    accepted: Vec<(Said, String)>,
    seen: Vec<Said>,
    /// Why nothing was taken as accepted, when something could not be read.
    pub diagnostics: Vec<String>,
}

impl Acceptance {
    /// Whether a rule of the project governs on this machine: an `allow` a
    /// person accepted, by its five fields. A `deny` needs no acceptance and is
    /// not answered for here.
    #[must_use]
    pub fn accepts(&self, rule: &PermissionRule) -> bool {
        rule.effect == PermissionRuleEffect::Allow && self.when(rule).is_some()
    }

    /// When a rule was accepted.
    #[must_use]
    pub fn when(&self, rule: &PermissionRule) -> Option<&str> {
        let said = Said::of(rule);
        self.accepted
            .iter()
            .find(|(kept, _)| *kept == said)
            .map(|(_, at)| at.as_str())
    }

    /// Whether a person saw a rule: accepted it once, or left it.
    #[must_use]
    pub fn saw(&self, rule: &PermissionRule) -> bool {
        let said = Said::of(rule);
        self.seen.contains(&said) || self.accepted.iter().any(|(kept, _)| *kept == said)
    }
}

/// Where the acceptance of a project is kept.
struct Place {
    /// The root, resolved.
    root: PathBuf,
    store: PathBuf,
}

impl Place {
    /// `None` when the root does not resolve: nobody can say which project it
    /// is, and so nothing of it is accepted.
    fn of(config_dir: &Path, root: &Path) -> Option<Self> {
        let root = std::fs::canonicalize(root).ok()?;
        let key = crate::paths::project_key(&root);
        Some(Self {
            store: config_dir.join(DIR).join(format!("{key}.toml")),
            root,
        })
    }

    fn root_text(&self) -> String {
        self.root.display().to_string()
    }
}

/// Why a store is not read.
enum Unread {
    /// Its contents cannot be read as an acceptance of this project. Nothing
    /// of it counts, and a change made now starts it again.
    Content(String),
    /// It is where nobody should write: a link, a file with another name, one
    /// inside the project. Nothing of it counts, and nothing is written there.
    Place(String),
}

impl Unread {
    fn why(&self) -> &str {
        match self {
            Self::Content(why) | Self::Place(why) => why,
        }
    }
}

/// Reads the store of a project, if there is one.
fn load(place: &Place) -> Result<Option<Stored>, Unread> {
    let metadata = match std::fs::symlink_metadata(&place.store) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Unread::Content(format!("cannot be read: {error}"))),
    };
    if is_link(&metadata) || !metadata.is_file() {
        return Err(Unread::Place("is not a plain file".into()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if metadata.nlink() > 1 {
            return Err(Unread::Place(
                "has another name somewhere else on the disk".into(),
            ));
        }
    }
    let real = std::fs::canonicalize(&place.store)
        .map_err(|error| Unread::Content(format!("cannot be resolved: {error}")))?;
    if real.starts_with(&place.root) {
        return Err(Unread::Place("lives inside the project".into()));
    }
    let text = std::fs::read_to_string(&real)
        .map_err(|error| Unread::Content(format!("cannot be read: {error}")))?;
    let stored: Stored = toml::from_str(&text)
        .map_err(|error| Unread::Content(format!("is not an acceptance of rules: {error}")))?;
    if stored.root != place.root_text() {
        return Err(Unread::Content(format!(
            "was written for another folder, {}",
            stored.root
        )));
    }
    Ok(Some(stored))
}

/// Whether the entry itself is a link: a symbolic link, or on Windows any
/// reparse point, junctions included.
fn is_link(metadata: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    metadata.is_symlink()
}

/// What a person accepted of the project at `root`, read from the user's
/// configuration in `config_dir`.
#[must_use]
pub fn read(config_dir: &Path, root: &Path) -> Acceptance {
    let Some(place) = Place::of(config_dir, root) else {
        return Acceptance::default();
    };
    match load(&place) {
        Ok(None) => Acceptance::default(),
        Ok(Some(stored)) => Acceptance {
            accepted: stored
                .accepted
                .iter()
                .map(|kept| (kept.said(), kept.at.clone()))
                .collect(),
            seen: stored.seen,
            diagnostics: Vec::new(),
        },
        Err(unread) => Acceptance {
            diagnostics: vec![format!(
                "{}: {}; no rule of this project is taken as accepted",
                place.store.display(),
                unread.why()
            )],
            ..Acceptance::default()
        },
    }
}

/// Where a rule of a project's file stands on this machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// An `allow` nobody accepted here: it does not govern.
    Waiting,
    /// An `allow` a person accepted here: it governs.
    Accepted,
    /// A `deny`: it governs always.
    Restriction,
}

impl Standing {
    fn as_str(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Accepted => "accepted",
            Self::Restriction => "restriction",
        }
    }
}

/// One rule of a project's file, as it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The rule, as the file says it.
    pub rule: PermissionRule,
    pub standing: Standing,
    /// Whether it waits and nobody saw it yet.
    pub new: bool,
    /// When it was accepted.
    pub accepted_at: Option<String>,
}

/// An accepted rule the file no longer has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gone {
    pub rule: PermissionRule,
    pub accepted_at: String,
}

/// What a project's rules file brings, and where each rule stands.
#[derive(Debug, Clone)]
pub struct Listing {
    /// The root, resolved when it resolves.
    pub root: PathBuf,
    /// The rules file.
    pub file: PathBuf,
    /// Whether the file is there.
    pub exists: bool,
    /// Its rules, in the order of the file.
    pub rows: Vec<Row>,
    /// The accepted rules it no longer has.
    pub gone: Vec<Gone>,
    /// What the listing showed, in its order: the token a change is made with.
    pub fingerprint: String,
    /// What could not be read: entries skipped, a store that does not count.
    pub diagnostics: Vec<String>,
}

impl Listing {
    /// How many rules wait.
    #[must_use]
    pub fn waiting(&self) -> u32 {
        self.rows
            .iter()
            .filter(|row| row.standing == Standing::Waiting)
            .count() as u32
    }

    /// How many of them nobody saw yet.
    #[must_use]
    pub fn unseen(&self) -> u32 {
        self.rows.iter().filter(|row| row.new).count() as u32
    }
}

/// What the project at `root` brings in its rules file, and where each rule
/// stands for the user whose configuration is in `config_dir`.
#[must_use]
pub fn listing(config_dir: &Path, root: &Path) -> Listing {
    let file = root.join(".meltemi").join("permissions.toml");
    let exists = file.is_file();
    let project = crate::permissions::project_rules(root);
    let acceptance = read(config_dir, root);
    let rows: Vec<Row> = project
        .rules
        .into_iter()
        .map(|rule| {
            let standing = match rule.effect {
                PermissionRuleEffect::Deny => Standing::Restriction,
                PermissionRuleEffect::Allow if acceptance.accepts(&rule) => Standing::Accepted,
                PermissionRuleEffect::Allow => Standing::Waiting,
            };
            Row {
                new: standing == Standing::Waiting && !acceptance.saw(&rule),
                accepted_at: (standing == Standing::Accepted)
                    .then(|| acceptance.when(&rule).map(str::to_string))
                    .flatten(),
                standing,
                rule,
            }
        })
        .collect();
    let gone = acceptance
        .accepted
        .iter()
        .filter(|(said, _)| !rows.iter().any(|row| Said::of(&row.rule) == *said))
        .filter_map(|(said, at)| {
            Some(Gone {
                rule: said.rule()?,
                accepted_at: at.clone(),
            })
        })
        .collect();
    let resolved = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let mut listing = Listing {
        fingerprint: String::new(),
        root: resolved,
        file,
        exists,
        rows,
        gone,
        diagnostics: project
            .diagnostics
            .into_iter()
            .chain(acceptance.diagnostics)
            .collect(),
    };
    listing.fingerprint = fingerprint(&listing);
    listing
}

/// The fingerprint of what a listing shows: the root, and every rule with its
/// number, its standing and its five fields, and what is gone. Sixteen hex
/// digits: a file crafted to give the same token as the one a person read would
/// take longer to find than anybody waits.
fn fingerprint(listing: &Listing) -> String {
    let rows: Vec<(usize, &str, Said)> = listing
        .rows
        .iter()
        .enumerate()
        .map(|(at, row)| (at + 1, row.standing.as_str(), Said::of(&row.rule)))
        .collect();
    let gone: Vec<Said> = listing
        .gone
        .iter()
        .map(|gone| Said::of(&gone.rule))
        .collect();
    let shown = serde_json::to_string(&(listing.root.display().to_string(), rows, gone))
        .expect("a listing serializes");
    let digest = Sha256::digest(shown.as_bytes());
    digest[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// What a person does with the rules of a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// They govern from now on.
    Accept,
    /// They were seen, and keep waiting.
    Leave,
    /// They stop governing, and wait again.
    Withdraw,
}

/// Why a change was not made. Nothing was accepted, left or withdrawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The file says something else than what was seen.
    Changed,
    /// A rule named is not one the action can take: not waiting to be accepted
    /// or left, not accepted to be withdrawn. Or none was named to withdraw.
    NotThere(String),
    /// The root does not resolve.
    NoProject,
    /// The store could not be written, or is where nobody should write.
    Unwritable(String),
}

/// What a change did.
#[derive(Debug, Clone)]
pub struct Applied {
    /// The rules as they stand now.
    pub listing: Listing,
    /// The rules that govern now and did not.
    pub accepted: Vec<PermissionRule>,
    /// The rules that stopped governing.
    pub withdrawn: Vec<PermissionRule>,
    /// The rules that were seen and keep waiting.
    pub left: Vec<PermissionRule>,
}

/// Accepts, leaves or withdraws rules of the project at `root`, if the file
/// still says what the listing with `fingerprint` showed. `rules` names them;
/// none, to accept or leave, means every one that waits.
///
/// # Errors
///
/// A [`Refusal`], and then nothing changed.
pub fn apply(
    config_dir: &Path,
    root: &Path,
    fingerprint: &str,
    action: Action,
    rules: &[PermissionRule],
) -> Result<Applied, Refusal> {
    let _writing = WRITING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let seen = listing(config_dir, root);
    if seen.fingerprint != fingerprint {
        return Err(Refusal::Changed);
    }
    let place = Place::of(config_dir, root).ok_or(Refusal::NoProject)?;
    let wanted = match action {
        Action::Accept | Action::Leave => Standing::Waiting,
        Action::Withdraw => Standing::Accepted,
    };
    let standing: Vec<&Row> = seen
        .rows
        .iter()
        .filter(|row| row.standing == wanted)
        .collect();
    let mut targets: Vec<PermissionRule> = Vec::new();
    if rules.is_empty() {
        if action == Action::Withdraw {
            return Err(Refusal::NotThere("name the rules to withdraw".into()));
        }
        for row in &standing {
            if !targets.iter().any(|known| same(known, &row.rule)) {
                targets.push(row.rule.clone());
            }
        }
    } else {
        for rule in rules {
            let Some(row) = standing.iter().find(|row| same(&row.rule, rule)) else {
                return Err(Refusal::NotThere(format!(
                    "the rule is not {} in this project's file",
                    wanted.as_str()
                )));
            };
            if !targets.iter().any(|known| same(known, &row.rule)) {
                targets.push(row.rule.clone());
            }
        }
    }
    let mut stored = writable(&place)?;
    let in_file: Vec<Said> = seen
        .rows
        .iter()
        .filter(|row| row.rule.effect == PermissionRuleEffect::Allow)
        .map(|row| Said::of(&row.rule))
        .collect();
    let now = crate::clock::now_rfc3339();
    for target in &targets {
        let said = Said::of(target);
        match action {
            Action::Accept => {
                if !stored.accepted.iter().any(|kept| kept.said() == said) {
                    stored.accepted.push(Kept::new(said, now.clone()));
                }
            }
            Action::Leave => {
                if !stored.seen.contains(&said) {
                    stored.seen.push(said);
                }
            }
            Action::Withdraw => {
                stored.accepted.retain(|kept| kept.said() != said);
                if !stored.seen.contains(&said) {
                    stored.seen.push(said);
                }
            }
        }
    }
    // What the file no longer has is forgotten: an acceptance that outlived its
    // rule would accept it again the day somebody brought it back.
    stored
        .accepted
        .retain(|kept| in_file.contains(&kept.said()));
    stored.seen.retain(|said| in_file.contains(said));
    write(&place, &stored)?;
    let (mut accepted, mut withdrawn, mut left) = (Vec::new(), Vec::new(), Vec::new());
    match action {
        Action::Accept => accepted = targets,
        Action::Leave => left = targets,
        Action::Withdraw => withdrawn = targets,
    }
    Ok(Applied {
        listing: listing(config_dir, root),
        accepted,
        withdrawn,
        left,
    })
}

/// Accepts every rule that waits, as a listing read now shows them: what a
/// person does who looks at the rules and accepts them all. The surfaces call
/// [`listing`] and then [`apply`] with the fingerprint they showed.
///
/// # Errors
///
/// A [`Refusal`], and then nothing changed.
pub fn accept_all_listed(config_dir: &Path, root: &Path) -> Result<Applied, Refusal> {
    let seen = listing(config_dir, root);
    apply(config_dir, root, &seen.fingerprint, Action::Accept, &[])
}

/// Accepts a rule a person just made from a request they decided: they saw it
/// whole, and it was written to the project's file by Meltemi (D4).
///
/// # Errors
///
/// The reason it could not be kept: the rule still governs the live sessions,
/// and the next one will ask for it.
pub fn accept_created(config_dir: &Path, root: &Path, rule: &PermissionRule) -> Result<(), String> {
    if rule.effect != PermissionRuleEffect::Allow {
        return Ok(());
    }
    let _writing = WRITING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let place = Place::of(config_dir, root).ok_or("the project's folder does not resolve")?;
    let mut stored = writable(&place).map_err(|refusal| match refusal {
        Refusal::Unwritable(why) => why,
        other => format!("{other:?}"),
    })?;
    let said = Said::of(rule);
    if !stored.accepted.iter().any(|kept| kept.said() == said) {
        stored
            .accepted
            .push(Kept::new(said, crate::clock::now_rfc3339()));
    }
    write(&place, &stored).map_err(|refusal| match refusal {
        Refusal::Unwritable(why) => why,
        other => format!("{other:?}"),
    })
}

/// The store as it is, to be changed: one whose contents cannot be read starts
/// again, and one that is where nobody should write is refused.
fn writable(place: &Place) -> Result<Stored, Refusal> {
    match load(place) {
        Ok(Some(stored)) => Ok(stored),
        Ok(None) | Err(Unread::Content(_)) => Ok(Stored {
            root: place.root_text(),
            ..Stored::default()
        }),
        Err(Unread::Place(why)) => Err(Refusal::Unwritable(format!(
            "{} {why}",
            place.store.display()
        ))),
    }
}

/// Writes the store, after making sure its folder is not inside the project.
fn write(place: &Place, stored: &Stored) -> Result<(), Refusal> {
    let unwritable = |why: String| Refusal::Unwritable(format!("{}: {why}", place.store.display()));
    let folder = place
        .store
        .parent()
        .ok_or_else(|| unwritable("no folder".into()))?;
    std::fs::create_dir_all(folder).map_err(|error| unwritable(error.to_string()))?;
    let real = std::fs::canonicalize(folder).map_err(|error| unwritable(error.to_string()))?;
    if real.starts_with(&place.root) {
        return Err(unwritable("the folder is inside the project".into()));
    }
    let text = toml::to_string(stored).map_err(|error| unwritable(error.to_string()))?;
    crate::context::atomic_write(&place.store, &text).map_err(|error| unwritable(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project and a configuration folder of this test's own.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(tag: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("meltemi-accepted-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("repo/.meltemi")).expect("a project");
            std::fs::create_dir_all(dir.join("config")).expect("a configuration");
            Self(dir)
        }
        fn root(&self) -> PathBuf {
            self.0.join("repo")
        }
        fn config(&self) -> PathBuf {
            self.0.join("config")
        }
        fn rules(&self, text: &str) {
            std::fs::write(self.root().join(".meltemi/permissions.toml"), text).expect("rules");
        }
        fn listing(&self) -> Listing {
            listing(&self.config(), &self.root())
        }
        fn store(&self) -> PathBuf {
            Place::of(&self.config(), &self.root())
                .expect("a project")
                .store
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const THREE: &str = "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm test\"\n\n\
                         [[rule]]\neffect = \"deny\"\ntool = \"execute\"\ncommand-prefix = \"git push\"\n\n\
                         [[rule]]\neffect = \"allow\"\ntool = \"edit\"\npath-prefix = \"src/\"\n";

    fn standings(listing: &Listing) -> Vec<Standing> {
        listing.rows.iter().map(|row| row.standing).collect()
    }

    #[test]
    fn nothing_is_accepted_until_a_person_accepts_it_and_a_deny_always_governs() {
        let scratch = Scratch::new("fresh");
        scratch.rules(THREE);
        let listing = scratch.listing();
        assert_eq!(
            standings(&listing),
            [Standing::Waiting, Standing::Restriction, Standing::Waiting]
        );
        assert_eq!((listing.waiting(), listing.unseen()), (2, 2));
        assert!(!scratch.store().exists(), "looking writes nothing");
    }

    #[test]
    fn accepting_by_the_fingerprint_seen_and_refusing_another() {
        let scratch = Scratch::new("accept");
        scratch.rules(THREE);
        let seen = scratch.listing();
        assert_eq!(
            apply(
                &scratch.config(),
                &scratch.root(),
                "0000000000000000",
                Action::Accept,
                &[]
            )
            .unwrap_err(),
            Refusal::Changed
        );
        let first = seen.rows[0].rule.clone();
        let applied = apply(
            &scratch.config(),
            &scratch.root(),
            &seen.fingerprint,
            Action::Accept,
            std::slice::from_ref(&first),
        )
        .expect("accepted");
        assert_eq!(applied.accepted, [first]);
        assert_eq!(
            standings(&applied.listing),
            [Standing::Accepted, Standing::Restriction, Standing::Waiting]
        );
        assert!(
            applied.listing.rows[0].accepted_at.is_some(),
            "with its date"
        );
        // The old fingerprint no longer says what the file says.
        assert_eq!(
            apply(
                &scratch.config(),
                &scratch.root(),
                &seen.fingerprint,
                Action::Accept,
                &[]
            )
            .unwrap_err(),
            Refusal::Changed
        );
        // A deny is not one to accept.
        let deny = seen.rows[1].rule.clone();
        let now = scratch.listing();
        assert!(matches!(
            apply(
                &scratch.config(),
                &scratch.root(),
                &now.fingerprint,
                Action::Accept,
                &[deny]
            ),
            Err(Refusal::NotThere(_))
        ));
    }

    #[test]
    fn a_rule_is_its_five_fields_and_any_change_is_another_rule() {
        // Scenario: Una regla que cambia vuelve a esperar
        // Scenario: Reordenar el archivo no pide nada
        let scratch = Scratch::new("fields");
        scratch.rules(THREE);
        let seen = scratch.listing();
        apply(
            &scratch.config(),
            &scratch.root(),
            &seen.fingerprint,
            Action::Accept,
            &[],
        )
        .expect("accept all");
        // Reordered, with a comment: nothing waits.
        scratch.rules(
            "# reordered\n[[rule]]\neffect = \"allow\"\ntool = \"edit\"\npath-prefix = \"src/\"\n\n\
             [[rule]]\neffect = \"deny\"\ntool = \"execute\"\ncommand-prefix = \"git push\"\n\n\
             [[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm test\"\n",
        );
        assert_eq!(scratch.listing().waiting(), 0);
        // Each field on its own, and the case and the blanks of a field.
        for changed in [
            "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm\"\n",
            "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm test \"\n",
            "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"NPM test\"\n",
            "[[rule]]\neffect = \"allow\"\ntool = \"Execute\"\ncommand-prefix = \"npm test\"\n",
            "[[rule]]\neffect = \"allow\"\ncommand-prefix = \"npm test\"\n",
            "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm test\"\nexact = true\n",
            "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm test\"\npath-prefix = \"src/\"\n",
            "[[rule]]\neffect = \"allow\"\ntool = \"edit\"\npath-prefix = \"src\"\n",
            "[[rule]]\neffect = \"allow\"\ntool = \"edit\"\npath-prefix = \"./src/\"\n",
            "[[rule]]\neffect = \"allow\"\ntool = \"edit\"\npath-prefix = \"SRC/\"\n",
        ] {
            scratch.rules(changed);
            let listing = scratch.listing();
            assert_eq!(standings(&listing), [Standing::Waiting], "{changed}");
            assert!(listing.rows[0].new, "and nobody saw it: {changed}");
        }
    }

    #[test]
    fn leaving_remembers_it_was_seen_and_grants_nothing() {
        // Scenario: Dejar no concede
        let scratch = Scratch::new("leave");
        scratch.rules(THREE);
        let seen = scratch.listing();
        let applied = apply(
            &scratch.config(),
            &scratch.root(),
            &seen.fingerprint,
            Action::Leave,
            &[],
        )
        .expect("left");
        assert_eq!(applied.left.len(), 2);
        assert_eq!(
            standings(&applied.listing),
            [Standing::Waiting, Standing::Restriction, Standing::Waiting]
        );
        assert_eq!(
            (applied.listing.waiting(), applied.listing.unseen()),
            (2, 0)
        );
        // A new rule is new again.
        let mut more = THREE.to_string();
        more.push_str(
            "\n[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"cargo test\"\n",
        );
        scratch.rules(&more);
        assert_eq!(
            (scratch.listing().waiting(), scratch.listing().unseen()),
            (3, 1)
        );
    }

    #[test]
    fn withdrawing_takes_it_back_and_what_is_gone_is_forgotten_on_the_next_change() {
        // Scenario: Retirar devuelve la pregunta
        let scratch = Scratch::new("withdraw");
        scratch.rules(THREE);
        let seen = scratch.listing();
        apply(
            &scratch.config(),
            &scratch.root(),
            &seen.fingerprint,
            Action::Accept,
            &[],
        )
        .expect("accept all");
        let accepted = scratch.listing();
        let first = accepted.rows[0].rule.clone();
        assert!(
            matches!(
                apply(
                    &scratch.config(),
                    &scratch.root(),
                    &accepted.fingerprint,
                    Action::Withdraw,
                    &[]
                ),
                Err(Refusal::NotThere(_))
            ),
            "withdrawing names what it withdraws"
        );
        let applied = apply(
            &scratch.config(),
            &scratch.root(),
            &accepted.fingerprint,
            Action::Withdraw,
            std::slice::from_ref(&first),
        )
        .expect("withdrawn");
        assert_eq!(applied.withdrawn, [first]);
        assert_eq!(applied.listing.rows[0].standing, Standing::Waiting);
        assert!(!applied.listing.rows[0].new, "it was seen");

        // The file loses the other accepted rule: it is shown as gone, and
        // forgotten when the person next accepts or leaves.
        scratch.rules(
            "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm test\"\n",
        );
        let now = scratch.listing();
        assert_eq!(now.gone.len(), 1, "{now:?}");
        let applied = apply(
            &scratch.config(),
            &scratch.root(),
            &now.fingerprint,
            Action::Leave,
            &[],
        )
        .expect("left");
        assert!(applied.listing.gone.is_empty());
        // And bringing it back makes it wait.
        scratch.rules(THREE);
        assert_eq!(scratch.listing().rows[2].standing, Standing::Waiting);
    }

    #[test]
    fn a_store_nobody_can_read_accepts_nothing_and_says_why() {
        let scratch = Scratch::new("unreadable");
        scratch.rules(THREE);
        let seen = scratch.listing();
        apply(
            &scratch.config(),
            &scratch.root(),
            &seen.fingerprint,
            Action::Accept,
            &[],
        )
        .expect("accept all");
        let store = scratch.store();
        let good = std::fs::read_to_string(&store).expect("the store");
        assert!(
            good.contains("npm test") && good.contains("at = "),
            "{good}"
        );
        let table: toml::Table = toml::from_str(&good).expect("a table");
        let edited = |edit: &dyn Fn(&mut toml::Table)| {
            let mut table = table.clone();
            edit(&mut table);
            toml::to_string(&table).expect("a store")
        };
        let first_entry = |table: &mut toml::Table| -> toml::Table {
            table["accepted"].as_array().expect("entries")[0]
                .as_table()
                .expect("an entry")
                .clone()
        };
        for (broken, why) in [
            ("not toml = = =".to_string(), "is not an acceptance"),
            (
                edited(&|table| {
                    let root = table.remove("root").expect("a root");
                    table.insert("rooted".into(), root);
                }),
                "is not an acceptance",
            ),
            (
                edited(&|table| {
                    table.insert("more".into(), toml::Value::Integer(1));
                }),
                "is not an acceptance",
            ),
            (
                edited(&|table| {
                    let mut entry = first_entry(table);
                    entry.remove("exact");
                    table["accepted"].as_array_mut().expect("entries")[0] = entry.into();
                }),
                "is not an acceptance",
            ),
            (
                edited(&|table| {
                    let mut entry = first_entry(table);
                    entry.insert("scope".into(), "global".into());
                    table["accepted"].as_array_mut().expect("entries")[0] = entry.into();
                }),
                "is not an acceptance",
            ),
            (
                edited(&|table| {
                    table.insert("root".into(), "C:/elsewhere".into());
                }),
                "another folder",
            ),
        ] {
            std::fs::write(&store, &broken).expect("a broken store");
            let acceptance = read(&scratch.config(), &scratch.root());
            assert!(
                !acceptance.accepts(&seen.rows[0].rule),
                "nothing is accepted: {broken}"
            );
            assert!(
                acceptance.diagnostics.iter().any(|d| d.contains(why)),
                "{why}: {:?}",
                acceptance.diagnostics
            );
            assert_eq!(scratch.listing().waiting(), 2, "{broken}");
        }
        // A folder where the store should be.
        std::fs::remove_file(&store).expect("gone");
        std::fs::create_dir_all(&store).expect("a folder in its place");
        assert!(!read(&scratch.config(), &scratch.root()).accepts(&seen.rows[0].rule));
        assert!(matches!(
            apply(
                &scratch.config(),
                &scratch.root(),
                &scratch.listing().fingerprint,
                Action::Accept,
                &[]
            ),
            Err(Refusal::Unwritable(_))
        ));
    }

    #[test]
    fn a_root_that_does_not_resolve_has_nothing_accepted() {
        let scratch = Scratch::new("noroot");
        let ghost = scratch.0.join("ghost");
        assert!(!read(&scratch.config(), &ghost).accepts(&PermissionRule {
            effect: PermissionRuleEffect::Allow,
            tool: None,
            command_prefix: None,
            exact: false,
            path_prefix: None,
            scope: PermissionRuleScope::Project,
        }));
        let listing = listing(&scratch.config(), &ghost);
        assert!(listing.rows.is_empty());
        assert_eq!(
            apply(
                &scratch.config(),
                &ghost,
                &listing.fingerprint,
                Action::Accept,
                &[]
            )
            .unwrap_err(),
            Refusal::NoProject
        );
    }

    #[test]
    fn nothing_in_the_project_can_be_its_acceptance() {
        // A configuration folder inside the repository: what it holds is the
        // repository's to write, and accepts nothing.
        let scratch = Scratch::new("inside");
        scratch.rules(THREE);
        let inside = scratch.root().join("dotfiles/meltemi");
        std::fs::create_dir_all(&inside).expect("a folder in the repository");
        let seen = listing(&inside, &scratch.root());
        assert!(matches!(
            apply(
                &inside,
                &scratch.root(),
                &seen.fingerprint,
                Action::Accept,
                &[]
            ),
            Err(Refusal::Unwritable(_))
        ));
        // Written by hand, as the repository would bring it.
        let place = Place::of(&inside, &scratch.root()).expect("a project");
        std::fs::create_dir_all(place.store.parent().unwrap()).expect("its folder");
        let stored = Stored {
            root: place.root_text(),
            accepted: seen
                .rows
                .iter()
                .map(|row| Kept::new(Said::of(&row.rule), "2026-12-24T00:00:00Z".into()))
                .collect(),
            seen: Vec::new(),
        };
        std::fs::write(&place.store, toml::to_string(&stored).unwrap()).expect("a store");
        let acceptance = read(&inside, &scratch.root());
        assert!(!acceptance.accepts(&seen.rows[0].rule));
        assert!(
            acceptance
                .diagnostics
                .iter()
                .any(|d| d.contains("inside the project")),
            "{:?}",
            acceptance.diagnostics
        );
    }

    #[test]
    fn a_store_that_is_a_link_accepts_nothing() {
        let scratch = Scratch::new("link");
        scratch.rules(THREE);
        let seen = scratch.listing();
        apply(
            &scratch.config(),
            &scratch.root(),
            &seen.fingerprint,
            Action::Accept,
            &[],
        )
        .expect("accept all");
        let store = scratch.store();
        let elsewhere = scratch.0.join("elsewhere.toml");
        std::fs::rename(&store, &elsewhere).expect("moved away");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&elsewhere, &store).expect("a link");
        #[cfg(windows)]
        if std::os::windows::fs::symlink_file(&elsewhere, &store).is_err() {
            // Creating a file link needs a privilege this account may not
            // have; a hard link is what anybody can make.
            std::fs::hard_link(&elsewhere, &store).expect("a hard link");
            // A hard link is a plain file on Windows, and its second name is
            // not visible to the standard library: what is read is the
            // person's own store, under its own key.
            return;
        }
        let acceptance = read(&scratch.config(), &scratch.root());
        assert!(!acceptance.accepts(&seen.rows[0].rule));
        assert!(
            acceptance
                .diagnostics
                .iter()
                .any(|d| d.contains("not a plain file")),
            "{:?}",
            acceptance.diagnostics
        );
    }

    #[test]
    fn another_folder_waits_on_its_own_and_another_spelling_is_the_same_folder() {
        // Scenario: La copia en otra carpeta espera por su cuenta
        let scratch = Scratch::new("copies");
        scratch.rules(THREE);
        let seen = scratch.listing();
        apply(
            &scratch.config(),
            &scratch.root(),
            &seen.fingerprint,
            Action::Accept,
            &[],
        )
        .expect("accept all");
        let copy = scratch.0.join("copy");
        std::fs::create_dir_all(copy.join(".meltemi")).expect("a copy");
        std::fs::write(copy.join(".meltemi/permissions.toml"), THREE).expect("the same rules");
        assert_eq!(listing(&scratch.config(), &copy).waiting(), 2);
        // Moving the project makes it ask again.
        let moved = scratch.0.join("moved");
        std::fs::rename(scratch.root(), &moved).expect("moved");
        assert_eq!(listing(&scratch.config(), &moved).waiting(), 2);
        std::fs::rename(&moved, scratch.root()).expect("back");
        assert_eq!(scratch.listing().waiting(), 0);
        // The same folder, written with `..` and, where the disk ignores it,
        // in another case.
        let climbed = scratch.0.join("copy/../repo");
        assert_eq!(listing(&scratch.config(), &climbed).waiting(), 0);
        if cfg!(windows) {
            let shouted = PathBuf::from(scratch.root().display().to_string().to_uppercase());
            assert_eq!(listing(&scratch.config(), &shouted).waiting(), 0);
        }
    }

    #[test]
    fn a_created_rule_is_accepted_without_a_fingerprint() {
        let scratch = Scratch::new("created");
        scratch.rules(THREE);
        let rule = scratch.listing().rows[2].rule.clone();
        accept_created(&scratch.config(), &scratch.root(), &rule).expect("kept");
        assert_eq!(
            standings(&scratch.listing()),
            [Standing::Waiting, Standing::Restriction, Standing::Accepted]
        );
    }
}
