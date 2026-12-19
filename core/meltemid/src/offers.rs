// SPDX-License-Identifier: Apache-2.0

//! The rules a person can make from a request, and what they see before making
//! one (permisos-sin-ruido D5, D8).
//!
//! The daemon is the one place that knows the project's root, whether the
//! session works in a lane that will be removed, and the facts the rules are
//! matched against. So the rules are built here, travel with the request, and
//! every surface shows these and no others.
//!
//! What is offered is what can be named. A rule on a tool alone would allow
//! every request of its kind, so a request that names neither a command nor a
//! file gets none — and says why, instead of a wider rule than anybody read.

use serde_json::Value;

use meltemi_proto::{
    NoRuleReason, PermissionOption, PermissionOptionKind, PermissionPreview, PermissionRule,
    PermissionRuleEffect, PermissionRuleScope,
};

use crate::permissions::{Asked, chains_another};
use crate::tree::SessionTree;

/// A command longer than this does not come back the same, and nobody reads it
/// whole inside a button.
const LONGEST_COMMAND: usize = 300;

/// How much of a change travels with the queue, which is sent whole to every
/// client on every change.
const PREVIEW_LINES: usize = 40;
const PREVIEW_LINE_CHARS: usize = 300;
/// Unchanged lines shown on each side of a change.
const CONTEXT: usize = 2;

/// Programs whose second word says nothing about what they will do: they run
/// what they are given, reach another machine, or delete.
const NOT_WIDENED: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "fish",
    "pwsh",
    "powershell",
    "cmd",
    "python",
    "python3",
    "py",
    "node",
    "deno",
    "bun",
    "ruby",
    "perl",
    "php",
    "npx",
    "pnpx",
    "bunx",
    "uvx",
    "pipx",
    "sudo",
    "doas",
    "env",
    "xargs",
    "eval",
    "exec",
    "time",
    "nohup",
    "timeout",
    "ssh",
    "scp",
    "rsync",
    "docker",
    "podman",
    "kubectl",
    "terraform",
    "aws",
    "gcloud",
    "az",
    "gh",
    "curl",
    "wget",
    "rm",
    "del",
    "rmdir",
    "find",
    "awk",
    "start",
    "open",
];

/// Second words that only hand over to a third.
const HANDS_OVER: &[&str] = &["run", "run-script"];
/// Second words that run whatever comes next.
const RUNS_ANYTHING: &[&str] = &["exec", "x", "dlx", "eval"];

/// The rules one request can become, or why there are none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Offers {
    /// For each scope, the one to propose first and then its other reach.
    pub rules: Vec<PermissionRule>,
    /// Why there are none.
    pub none: Option<NoRuleReason>,
}

impl Offers {
    /// No rule, and the reason.
    #[must_use]
    pub fn none(reason: NoRuleReason) -> Self {
        Self {
            rules: Vec::new(),
            none: Some(reason),
        }
    }
}

/// Builds the offers for a request. `keeps_rules` is whether a rule written in
/// this tree outlives the session: a task's lane is removed with everything in
/// it.
#[must_use]
pub fn for_request(
    asked: &Asked<'_>,
    options: &[PermissionOption],
    tree: &SessionTree,
    keeps_rules: bool,
) -> Offers {
    if !can_be_refused(options) {
        return Offers::none(NoRuleReason::Question);
    }
    let Some(tool) = asked.facts.tool.as_deref() else {
        return Offers::none(NoRuleReason::NoTool);
    };
    if !options
        .iter()
        .any(|option| option.kind == PermissionOptionKind::AllowOnce)
    {
        return Offers::none(NoRuleReason::NoSingleApproval);
    }
    let reaches = match &asked.facts.command {
        Some(command) => of_command(command),
        None => of_paths(asked, tree),
    };
    let reaches = match reaches {
        Ok(reaches) => reaches,
        Err(reason) => return Offers::none(reason),
    };
    let rule = |(scope, reach): (PermissionRuleScope, &Reach)| {
        let (command_prefix, path_prefix) = match reach {
            Reach::Command(prefix) => (Some(prefix.clone()), None),
            Reach::Path(prefix) => (None, Some(prefix.clone())),
        };
        PermissionRule {
            effect: PermissionRuleEffect::Allow,
            tool: Some(tool.to_string()),
            command_prefix,
            path_prefix,
            scope,
        }
    };
    let session = reaches
        .session
        .iter()
        .map(|reach| (PermissionRuleScope::Session, reach));
    let project = reaches
        .project
        .iter()
        .filter(|_| keeps_rules)
        .map(|reach| (PermissionRuleScope::Project, reach));
    Offers {
        rules: session.chain(project).map(rule).collect(),
        none: None,
    }
}

/// Whether a request offers a way to say no. One that does not is the agent's
/// question, and no rule answers a question for a person (preguntas-del-agente).
#[must_use]
pub fn can_be_refused(options: &[PermissionOption]) -> bool {
    options.iter().any(|option| {
        matches!(
            option.kind,
            PermissionOptionKind::RejectOnce | PermissionOptionKind::RejectAlways
        )
    })
}

/// What a rule would match on.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Reach {
    Command(String),
    Path(String),
}

/// The reaches of each scope, the one to propose first at the front.
struct Reaches {
    session: Vec<Reach>,
    project: Vec<Reach>,
}

fn of_command(command: &str) -> Result<Reaches, NoRuleReason> {
    if calls_meltemi(command) {
        return Err(NoRuleReason::Meltemi);
    }
    if command.chars().count() > LONGEST_COMMAND || command.chars().any(char::is_control) {
        return Err(NoRuleReason::OneOff);
    }
    let reaches: Vec<Reach> = std::iter::once(command)
        .chain(widened(command))
        .map(|prefix| Reach::Command(prefix.to_string()))
        .collect();
    Ok(Reaches {
        session: reaches.clone(),
        project: reaches,
    })
}

/// Whether a command names Meltemi's own programs: a rule for one would let an
/// agent decide its own requests.
fn calls_meltemi(command: &str) -> bool {
    command
        .split(|c: char| !(c.is_alphanumeric() || matches!(c, '.' | '-' | '_')))
        .any(|word| {
            let word = word.to_lowercase();
            let name = word.strip_suffix(".exe").unwrap_or(&word);
            matches!(name, "meltemi" | "meltemid" | "meltemi-devclient")
        })
}

/// The words of a simple command that say what it does: the program and its
/// verb. `None` when a wider rule would allow more than those words tell.
fn widened(command: &str) -> Option<&str> {
    if chains_another(command) {
        return None;
    }
    let plain = |word: &&str| {
        !word.starts_with('-')
            && word
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ':' | '.' | '/' | '@'))
    };
    let mut words = command.split_whitespace();
    let program = words.next().filter(plain)?;
    let name = program.rsplit('/').next().unwrap_or(program).to_lowercase();
    let name = [".exe", ".cmd", ".bat", ".ps1"]
        .iter()
        .find_map(|ending| name.strip_suffix(ending))
        .unwrap_or(&name);
    if NOT_WIDENED.contains(&name) {
        return None;
    }
    let mut last = words.next().filter(plain)?;
    if RUNS_ANYTHING.contains(&last) {
        return None;
    }
    if HANDS_OVER.contains(&last) {
        last = words.next().filter(plain)?;
    }
    // Something has to follow, or it is the command itself.
    words.next()?;
    let end = last.as_ptr() as usize - command.as_ptr() as usize + last.len();
    command.get(..end)
}

fn of_paths(asked: &Asked<'_>, tree: &SessionTree) -> Result<Reaches, NoRuleReason> {
    if asked.places.is_empty() || asked.places.iter().any(Option::is_none) {
        return Err(NoRuleReason::NoTarget);
    }
    if asked.any(|place| place.sealed) {
        return Err(NoRuleReason::Meltemi);
    }
    let places: Vec<_> = asked.places.iter().flatten().collect();
    let inside: Option<Vec<String>> = places.iter().map(|place| tree.relative(place)).collect();
    let Some(inside) = inside else {
        // Outside the project only the file itself, and only for the session: an
        // absolute path in a file the team shares is one person's disk.
        return match places.as_slice() {
            [only] => Ok(Reaches {
                session: vec![Reach::Path(only.real.display().to_string())],
                project: vec![],
            }),
            _ => Err(NoRuleReason::NoTarget),
        };
    };
    if inside
        .iter()
        .any(|path| path == ".meltemi" || path.starts_with(".meltemi/"))
    {
        return Err(NoRuleReason::Meltemi);
    }
    let folder = common_folder(&inside).filter(|_| !asked.any(|place| place.secret));
    match (inside.as_slice(), folder) {
        ([file], folder) if !file.is_empty() => {
            let file = Reach::Path(file.clone());
            let folder = folder.map(Reach::Path);
            Ok(Reaches {
                session: folder.iter().cloned().chain([file.clone()]).collect(),
                project: std::iter::once(file).chain(folder).collect(),
            })
        }
        ([_, _, ..], Some(folder)) => Ok(Reaches {
            session: vec![Reach::Path(folder.clone())],
            project: vec![Reach::Path(folder)],
        }),
        _ => Err(NoRuleReason::NoTarget),
    }
}

/// The folder every path is in, with its separator. `None` when that is the
/// whole project — there is a mode for that, and it says so — or a folder whose
/// files nobody should open by the handful.
fn common_folder(paths: &[String]) -> Option<String> {
    let folders: Vec<Vec<&str>> = paths
        .iter()
        .map(|path| {
            let mut parts: Vec<&str> = path.split('/').collect();
            parts.pop();
            parts
        })
        .collect();
    let first = folders.first()?;
    let shared = (0..first.len())
        .take_while(|&at| folders.iter().all(|folder| folder.get(at) == first.get(at)))
        .count();
    let shared = &first[..shared];
    // `.claude/` holds the settings that run commands, and everything under
    // `.git/` runs or is history. Below `.claude/` a folder is a folder.
    let root_of_one = shared.len() == 1 && shared[0].starts_with('.');
    if shared.is_empty() || root_of_one || shared.contains(&".git") {
        return None;
    }
    Some(format!("{}/", shared.join("/")))
}

/// What a request would change, read from the protocol's own `diff` content.
#[must_use]
pub fn preview_of(tool_call: &Value) -> Option<PermissionPreview> {
    let changes: Vec<(&str, Option<&str>, &str)> = tool_call
        .get("content")?
        .as_array()?
        .iter()
        .filter(|item| item["type"] == "diff")
        .filter_map(|item| {
            Some((
                item["path"].as_str()?,
                item["oldText"].as_str(),
                item["newText"].as_str()?,
            ))
        })
        .collect();
    let created = match changes.as_slice() {
        [] => return None,
        all => all.iter().all(|(_, old, _)| old.is_none()),
    };
    let several = changes.len() > 1;
    let mut lines = Vec::new();
    let mut omitted = 0;
    let room = PREVIEW_LINES / changes.len().clamp(1, PREVIEW_LINES / 4);
    for (path, old, new) in changes {
        if lines.len() >= PREVIEW_LINES {
            omitted += old.unwrap_or_default().lines().count() + new.lines().count();
            continue;
        }
        if several {
            lines.push(format!("@ {path}"));
        }
        let (shown, left) = changed(old.unwrap_or_default(), new, room);
        lines.extend(shown);
        omitted += left;
    }
    Some(PermissionPreview {
        created,
        lines: lines.into_iter().map(|line| short(&line)).collect(),
        omitted_lines: u32::try_from(omitted).unwrap_or(u32::MAX),
    })
}

/// The lines that differ, with a little of what surrounds them, and how many
/// were left out. Both sides get their part of the room: forty removed lines
/// that hide what replaces them would show half of a change.
fn changed(old: &str, new: &str, room: usize) -> (Vec<String>, usize) {
    let (old, new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let same = |pairs: usize, at: &dyn Fn(usize) -> bool| (0..pairs).take_while(|&i| at(i)).count();
    let shortest = old.len().min(new.len());
    let head = same(shortest, &|i| old[i] == new[i]);
    let tail = same(shortest - head, &|i| {
        old[old.len() - 1 - i] == new[new.len() - 1 - i]
    });
    let before = &new[head.saturating_sub(CONTEXT)..head];
    let after = &new[new.len() - tail..(new.len() - tail + CONTEXT).min(new.len())];
    let removed = &old[head..old.len() - tail];
    let added = &new[head..new.len() - tail];

    let room = room.saturating_sub(before.len() + after.len()).max(2);
    let half = room / 2;
    let show_removed = removed
        .len()
        .min(half.max(room.saturating_sub(added.len())));
    let show_added = added.len().min(room - show_removed);
    let omitted = removed.len() - show_removed + added.len() - show_added;

    let mark = |sign: char, lines: &[&str]| -> Vec<String> {
        lines.iter().map(|line| format!("{sign}{line}")).collect()
    };
    let mut lines = mark(' ', before);
    lines.extend(mark('-', &removed[..show_removed]));
    lines.extend(mark('+', &added[..show_added]));
    // What follows a cut is not what follows the last line shown.
    if omitted == 0 {
        lines.extend(mark(' ', after));
    }
    (lines, omitted)
}

/// A line nobody has to scroll sideways for, and that carries no control
/// characters to the surface that prints it.
fn short(line: &str) -> String {
    let mut clean: String = line
        .chars()
        .map(|c| if c == '\t' { ' ' } else { c })
        .filter(|c| !c.is_control())
        .take(PREVIEW_LINE_CHARS + 1)
        .collect();
    if clean.chars().count() > PREVIEW_LINE_CHARS {
        clean = clean.chars().take(PREVIEW_LINE_CHARS).collect();
        clean.push('…');
    }
    clean
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::permissions::RequestFacts;
    use crate::tree::tests::Scratch;
    use serde_json::json;

    const SESSION: PermissionRuleScope = PermissionRuleScope::Session;
    const PROJECT: PermissionRuleScope = PermissionRuleScope::Project;

    fn option(id: &str, kind: PermissionOptionKind) -> PermissionOption {
        PermissionOption {
            option_id: id.into(),
            name: id.into(),
            kind,
        }
    }

    fn yes_and_no() -> Vec<PermissionOption> {
        vec![
            option("allow", PermissionOptionKind::AllowOnce),
            option("reject", PermissionOptionKind::RejectOnce),
        ]
    }

    fn offers_in(scratch: &Scratch, facts: &RequestFacts, keeps: bool) -> Offers {
        let tree = SessionTree::new(&scratch.repo(), None);
        for_request(&Asked::new(facts, &tree), &yes_and_no(), &tree, keeps)
    }

    /// The reaches of one scope, as text.
    fn reaches(offers: &Offers, scope: PermissionRuleScope) -> Vec<&str> {
        offers
            .rules
            .iter()
            .filter(|rule| rule.scope == scope)
            .map(|rule| {
                rule.command_prefix
                    .as_deref()
                    .or(rule.path_prefix.as_deref())
                    .expect("no rule is offered on a tool alone")
            })
            .collect()
    }

    fn runs(command: &str) -> RequestFacts {
        RequestFacts {
            tool: Some("execute".into()),
            command: Some(command.into()),
            ..RequestFacts::default()
        }
    }

    fn edits(paths: &[String]) -> RequestFacts {
        RequestFacts {
            tool: Some("edit".into()),
            command: None,
            path: paths.first().cloned(),
            more_paths: paths.iter().skip(1).cloned().collect(),
        }
    }

    #[test]
    fn a_command_brings_its_rule_from_the_first_request() {
        // Scenario: Un comando trae su regla desde la primera petición
        let scratch = Scratch::new("offers-command");
        let offers = offers_in(&scratch, &runs("npm test"), true);
        assert_eq!(reaches(&offers, SESSION), ["npm test"]);
        assert_eq!(reaches(&offers, PROJECT), ["npm test"]);
        assert_eq!(offers.none, None);

        let with_more = offers_in(&scratch, &runs("npm test -- cart"), true);
        assert_eq!(
            reaches(&with_more, SESSION),
            ["npm test -- cart", "npm test"],
            "the exact one first, and then its verb"
        );
    }

    #[test]
    fn a_wider_reach_is_offered_only_when_its_words_say_what_it_does() {
        // Scenario: Un intérprete no se ofrece ampliado
        for (command, wider) in [
            ("cargo test --workspace", Some("cargo test")),
            ("git status --short", Some("git status")),
            ("npm run test -- cart", Some("npm run test")),
            ("./scripts/check.sh all now", Some("./scripts/check.sh all")),
            ("python -c \"print(1)\"", None),
            ("npm run test", None),
            ("npm exec something else", None),
            ("npx prettier --write .", None),
            ("bash -c ls", None),
            ("rm -rf build dist", None),
            ("gh pr merge 1", None),
            ("git -c core.editor=x commit now", None),
            ("cargo test && rm -rf ~", None),
            ("cargo test | tee out", None),
            ("FOO=1 cargo test all", None),
            ("ls", None),
        ] {
            assert_eq!(widened(command), wider, "{command}");
        }
    }

    #[test]
    fn writing_a_file_offers_its_folder_for_the_session_and_itself_for_the_project() {
        // Scenario: Editar un archivo propone su carpeta para la sesión
        // Scenario: Una edición repetida no propone permitir toda edición
        let scratch = Scratch::new("offers-file");
        let of = |path: &str| offers_in(&scratch, &edits(&[scratch.at(path)]), true);
        let agent = of(".claude/agents/planner.md");
        assert_eq!(
            reaches(&agent, SESSION),
            [".claude/agents/", ".claude/agents/planner.md"]
        );
        assert_eq!(
            reaches(&agent, PROJECT),
            [".claude/agents/planner.md", ".claude/agents/"]
        );
        // The project itself is never a folder to offer, nor is the one that
        // holds the settings an agent runs by, nor anything under `.git`.
        for path in [
            "README.md",
            ".claude/settings.json",
            ".git/hooks/pre-commit",
        ] {
            assert_eq!(reaches(&of(path), SESSION), [path], "{path}");
        }
        let both = offers_in(
            &scratch,
            &edits(&[scratch.at("src/a/x.rs"), scratch.at("src/b.rs")]),
            true,
        );
        assert_eq!(reaches(&both, SESSION), ["src/"]);
    }

    #[test]
    fn outside_the_project_only_the_file_and_only_for_the_session() {
        let scratch = Scratch::new("offers-outside");
        let offers = offers_in(&scratch, &edits(&[scratch.at("../notes.md")]), true);
        assert_eq!(offers.rules.len(), 1);
        assert_eq!(offers.rules[0].scope, SESSION);
        assert!(
            offers.rules[0]
                .path_prefix
                .as_deref()
                .is_some_and(|path| path.ends_with("notes.md"))
        );
    }

    #[test]
    fn a_lane_that_will_be_removed_keeps_no_rule() {
        // Scenario: En un worktree de tarea no se ofrece regla
        let scratch = Scratch::new("offers-lane");
        let offers = offers_in(&scratch, &runs("cargo test"), false);
        assert_eq!(reaches(&offers, SESSION), ["cargo test"]);
        assert!(reaches(&offers, PROJECT).is_empty());
    }

    #[test]
    fn without_a_rule_there_is_a_reason() {
        // Scenario: Sin herramienta no se ofrece regla
        // Scenario: Sin comando ni ruta no se ofrece regla
        // Scenario: Ninguna regla del terminal alcanza la configuración de Meltemi
        let scratch = Scratch::new("offers-none");
        let why = |facts: &RequestFacts| offers_in(&scratch, facts, true).none;
        assert_eq!(why(&RequestFacts::default()), Some(NoRuleReason::NoTool));
        assert_eq!(
            why(&RequestFacts {
                tool: Some("edit".into()),
                ..RequestFacts::default()
            }),
            Some(NoRuleReason::NoTarget)
        );
        for path in [".meltemi/permissions.toml", ".meltemi/changes/x/design.md"] {
            assert_eq!(
                why(&edits(&[scratch.at(path)])),
                Some(NoRuleReason::Meltemi),
                "{path}"
            );
        }
        for command in [
            "meltemi approve perm-1",
            "cd x && C:\\bin\\meltemi.exe status",
        ] {
            assert_eq!(
                why(&runs(command)),
                Some(NoRuleReason::Meltemi),
                "{command}"
            );
        }
        assert_eq!(why(&runs("cat <<EOF\nx\nEOF")), Some(NoRuleReason::OneOff));
        assert_eq!(
            why(&runs(&"x".repeat(LONGEST_COMMAND + 1))),
            Some(NoRuleReason::OneOff)
        );

        let tree = SessionTree::new(&scratch.repo(), None);
        let facts = runs("ls");
        let asked = Asked::new(&facts, &tree);
        let question = [option("this", PermissionOptionKind::AllowOnce)];
        assert_eq!(
            for_request(&asked, &question, &tree, true).none,
            Some(NoRuleReason::Question)
        );
        let always = [
            option("always", PermissionOptionKind::AllowAlways),
            option("no", PermissionOptionKind::RejectOnce),
        ];
        assert_eq!(
            for_request(&asked, &always, &tree, true).none,
            Some(NoRuleReason::NoSingleApproval)
        );
    }

    #[test]
    fn a_write_shows_its_change_and_how_much_is_missing() {
        // Scenario: Una escritura muestra su cambio
        let of = |old: Option<&str>, new: &str| {
            preview_of(&json!({"content": [
                {"type": "diff", "path": "a.md", "oldText": old, "newText": new}
            ]}))
            .expect("a diff")
        };
        let new = of(None, "one\ntwo\n");
        assert!(new.created);
        assert_eq!(new.lines, ["+one", "+two"]);
        assert_eq!(new.omitted_lines, 0);

        let edited = of(Some("a\nb\nc\nd\ne\nf"), "a\nb\nc\nD\ne\nf");
        assert!(!edited.created);
        assert_eq!(edited.lines, [" b", " c", "-d", "+D", " e", " f"]);

        let long = "x\n".repeat(200);
        let replaced = of(Some(&long), &"y\n".repeat(200));
        assert_eq!(replaced.lines.len(), PREVIEW_LINES);
        assert!(replaced.lines.iter().any(|line| line.starts_with('-')));
        assert!(replaced.lines.iter().any(|line| line.starts_with('+')));
        assert_eq!(replaced.omitted_lines, 400 - 40);

        // A hostile line reaches nobody's terminal as it came.
        assert_eq!(of(None, "a\u{1b}[2Jb").lines, ["+a[2Jb"]);
        assert_eq!(preview_of(&json!({"kind": "execute"})), None);
    }

    #[test]
    fn several_files_are_each_named() {
        let preview = preview_of(&json!({"content": [
            {"type": "diff", "path": "a.md", "oldText": null, "newText": "one"},
            {"type": "diff", "path": "b.md", "oldText": "x", "newText": "y"}
        ]}))
        .expect("two diffs");
        assert!(!preview.created);
        assert_eq!(preview.lines, ["@ a.md", "+one", "@ b.md", "-x", "+y"]);
    }
}
