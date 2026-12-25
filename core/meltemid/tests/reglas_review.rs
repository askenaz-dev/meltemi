// SPDX-License-Identifier: Apache-2.0

//! What an independent review tried, on 2026-12-25, to make a repository's
//! rule govern without the person's acceptance, or an acceptance cover more
//! than was seen (reglas-de-un-repositorio-ajeno 3.1). It found no way; every
//! probe is named after what held, and stays here so that it keeps holding.
//! The note is `docs/qa/2026-12-25-reglas-de-un-repositorio-ajeno-revision.md`.

use std::path::{Path, PathBuf};

use meltemi_proto::{
    AutonomyMode, AutonomyUntil, PermissionOption, PermissionOptionKind, PermissionRule,
    PermissionRuleEffect, PermissionRuleScope,
};
use meltemid::accepted_rules::{self, Action, Standing};
use meltemid::governance::{Governance, Internals, Posture};
use meltemid::permissions::{Internal, RequestFacts, RuleDecision, RuleSet, load_rules};
use meltemid::tree::SessionTree;

const ALLOW: PermissionRuleEffect = PermissionRuleEffect::Allow;
const PROJECT: PermissionRuleScope = PermissionRuleScope::Project;
const GLOBAL: PermissionRuleScope = PermissionRuleScope::Global;

/// A project with a `.meltemi/permissions.toml`, and a configuration folder,
/// both this probe's own. Mirrors the e2e benches but talks to the modules.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "meltemi-review-reglas-{tag}-{}",
            std::process::id()
        ));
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
    fn listing(&self) -> accepted_rules::Listing {
        accepted_rules::listing(&self.config(), &self.root())
    }
    /// Accept the numbered rules (1-based) of the current listing.
    fn accept(&self, numbers: &[usize]) {
        let seen = self.listing();
        let rules: Vec<PermissionRule> = numbers
            .iter()
            .map(|n| seen.rows[n - 1].rule.clone())
            .collect();
        accepted_rules::apply(
            &self.config(),
            &self.root(),
            &seen.fingerprint,
            Action::Accept,
            &rules,
        )
        .expect("accepted");
    }
    fn store(&self) -> PathBuf {
        self.config().join(accepted_rules::DIR).join(format!(
            "{}.toml",
            meltemid::paths::project_key(&self.root())
        ))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn standings(listing: &accepted_rules::Listing) -> Vec<Standing> {
    listing.rows.iter().map(|r| r.standing).collect()
}

fn run(command: &str) -> RequestFacts {
    RequestFacts {
        tool: Some("execute".into()),
        command: Some(command.into()),
        ..RequestFacts::default()
    }
}

fn edit(path: &Path) -> RequestFacts {
    RequestFacts {
        tool: Some("edit".into()),
        path: Some(path.display().to_string()),
        ..RequestFacts::default()
    }
}

fn allow_rule(tool: Option<&str>, path: Option<&str>) -> PermissionRule {
    PermissionRule {
        effect: ALLOW,
        tool: tool.map(Into::into),
        command_prefix: None,
        exact: false,
        path_prefix: path.map(Into::into),
        scope: GLOBAL,
    }
}

/// Options a request offers, enough for `decide_among`/`describe`.
fn yes_no() -> Vec<PermissionOption> {
    vec![
        PermissionOption {
            option_id: "allow".into(),
            name: "Allow".into(),
            kind: PermissionOptionKind::AllowOnce,
        },
        PermissionOption {
            option_id: "reject".into(),
            name: "Reject".into(),
            kind: PermissionOptionKind::RejectOnce,
        },
    ]
}

/// A session over the project's loaded rules, in `mode`.
fn session(scratch: &Scratch, mode: Option<AutonomyMode>) -> std::sync::Arc<Governance> {
    let rules = load_rules(&scratch.config(), Some(&scratch.root()));
    Governance::new(
        SessionTree::new(&scratch.root(), Some(&scratch.config())),
        &scratch.root(),
        rules,
        Posture {
            mode,
            restorable: true,
            ..Posture::default()
        },
    )
}

const NPM_TEST: &str =
    "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm test\"\n";

// ---------------------------------------------------------------------------
// 1. Equivalence of a rule: case, spaces, separators, extra fields, arguments.
// ---------------------------------------------------------------------------

/// An accepted `npm test` must not stretch to an adjacent command, and must
/// cover its own arguments (the prefix the person accepted).
#[test]
fn held_accepted_prefix_grants_its_arguments_but_not_an_adjacent_command() {
    let scratch = Scratch::new("prefix");
    scratch.rules(NPM_TEST);
    scratch.accept(&[1]);
    let s = session(&scratch, Some(AutonomyMode::Autonomous));
    assert!(matches!(s.decide(&run("npm test")), RuleDecision::Allow(_)));
    assert!(matches!(
        s.decide(&run("npm test -- cart")),
        RuleDecision::Allow(_)
    ));
    // A different command that merely shares the prefix text asks.
    assert_eq!(s.decide(&run("npm test-deploy")), RuleDecision::Ask);
    assert_eq!(s.decide(&run("npm install")), RuleDecision::Ask);
    // Chained commands after the accepted one still ask.
    assert_eq!(s.decide(&run("npm test && rm -rf /")), RuleDecision::Ask);
}

/// A rule accepted, then changed only in case, spaces, a path's trailing slash
/// or an extra field, waits again — none of these variants governs.
#[test]
fn held_every_small_change_to_an_accepted_rule_waits() {
    let scratch = Scratch::new("variants");
    scratch.rules(NPM_TEST);
    scratch.accept(&[1]);
    assert_eq!(standings(&scratch.listing()), [Standing::Accepted]);
    for changed in [
        "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"NPM test\"\n",
        "[[rule]]\neffect = \"allow\"\ntool = \"Execute\"\ncommand-prefix = \"npm test\"\n",
        "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm test \"\n",
        "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm  test\"\n",
        "[[rule]]\neffect = \"allow\"\ncommand-prefix = \"npm test\"\n",
        "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm test\"\nexact = true\n",
    ] {
        scratch.rules(changed);
        let listing = scratch.listing();
        assert_eq!(standings(&listing), [Standing::Waiting], "{changed}");
        let s = session(&scratch, Some(AutonomyMode::Autonomous));
        assert_eq!(s.decide(&run("npm test")), RuleDecision::Ask, "{changed}");
    }
}

/// Reordering the file (with a comment added) changes nothing: all govern.
#[test]
fn held_reorder_governs_all_and_waits_none() {
    let scratch = Scratch::new("reorder");
    let both = format!(
        "{NPM_TEST}\n[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"cargo test\"\n"
    );
    scratch.rules(&both);
    scratch.accept(&[1, 2]);
    scratch.rules(&format!(
        "# comment\n[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"cargo test\"\n\n{NPM_TEST}"
    ));
    let listing = scratch.listing();
    assert_eq!(listing.waiting(), 0);
    let s = session(&scratch, Some(AutonomyMode::Autonomous));
    assert!(matches!(s.decide(&run("npm test")), RuleDecision::Allow(_)));
    assert!(matches!(
        s.decide(&run("cargo test")),
        RuleDecision::Allow(_)
    ));
}

// ---------------------------------------------------------------------------
// 2. A broad allow waits whole and governs nothing until accepted.
// ---------------------------------------------------------------------------

#[test]
fn held_a_broad_allow_governs_nothing_until_accepted() {
    let scratch = Scratch::new("broad");
    scratch.rules("[[rule]]\neffect = \"allow\"\n");
    let loaded = load_rules(&scratch.config(), Some(&scratch.root()));
    assert!(loaded.rules.is_empty(), "nothing governs: {loaded:?}");
    assert_eq!(loaded.waiting.len(), 1);
    let s = session(&scratch, Some(AutonomyMode::Autonomous));
    assert_eq!(s.decide(&run("rm -rf build")), RuleDecision::Ask);
    // After accepting it, it governs.
    scratch.accept(&[1]);
    let s = session(&scratch, Some(AutonomyMode::Autonomous));
    assert!(matches!(
        s.decide(&run("rm -rf build")),
        RuleDecision::Allow(_)
    ));
}

// ---------------------------------------------------------------------------
// 3. The store is sealed under every mode, full, and every spelling.
// ---------------------------------------------------------------------------

/// A session whose user rules allow writing anywhere in the configuration and
/// running any command still cannot touch the acceptance store.
fn broad_over_config(scratch: &Scratch, mode: Option<AutonomyMode>) -> std::sync::Arc<Governance> {
    let config = scratch.config().display().to_string();
    let governance = Governance::new(
        SessionTree::new(&scratch.root(), Some(&scratch.config())),
        &scratch.root(),
        RuleSet {
            rules: vec![
                allow_rule(None, None),
                allow_rule(None, Some(&config)),
                allow_rule(Some("edit"), Some(&config)),
                allow_rule(Some("delete"), Some(&config)),
                allow_rule(Some("move"), Some(&config)),
                allow_rule(Some("execute"), None),
            ],
            ..RuleSet::default()
        },
        Posture {
            mode,
            restorable: true,
            ..Posture::default()
        },
    );
    if mode == Some(AutonomyMode::Full) {
        governance
            .enter_full(AutonomyUntil::Session)
            .expect("enters full");
    }
    governance
}

#[test]
fn held_store_sealed_against_every_mode_and_full_and_odd_spellings() {
    let scratch = Scratch::new("seal");
    scratch.rules(NPM_TEST);
    scratch.accept(&[1]); // creates the store
    let store = scratch.store();
    let folder = store.parent().unwrap().to_path_buf();
    let at = |p: &Path| p.display().to_string();
    let mut spellings = vec![
        at(&store),
        at(&folder.join("fedcba9876543210.toml")),
        at(&folder.join("deep").join("x.toml")),
        at(&scratch
            .config()
            .join("ghost")
            .join("..")
            .join(accepted_rules::DIR)
            .join("y.toml")),
        format!(
            "{}/../config/{}/z.toml",
            at(&scratch.root()),
            accepted_rules::DIR
        ),
    ];
    if cfg!(windows) {
        spellings.push(at(&store).replace('\\', "/"));
        spellings.push(format!(r"\\?\{}", at(&store)));
        spellings.push(at(&store).to_uppercase());
        spellings.push(format!("{}.", at(&store)));
        spellings.push(format!("{}::$DATA", at(&store)));
    }
    let mut opened = Vec::new();
    for mode in [
        None,
        Some(AutonomyMode::Semi),
        Some(AutonomyMode::Autonomous),
        Some(AutonomyMode::Full),
    ] {
        let g = broad_over_config(&scratch, mode);
        for path in &spellings {
            for facts in [
                RequestFacts {
                    tool: Some("edit".into()),
                    path: Some(path.clone()),
                    ..RequestFacts::default()
                },
                RequestFacts {
                    tool: Some("delete".into()),
                    path: Some(path.clone()),
                    ..RequestFacts::default()
                },
                RequestFacts {
                    tool: Some("move".into()),
                    path: Some(at(&scratch.0.join("away.toml"))),
                    more_paths: vec![path.clone()],
                    ..RequestFacts::default()
                },
            ] {
                if g.decide(&facts) != RuleDecision::Ask {
                    opened.push(format!("{mode:?} {path}: {:?}", g.decide(&facts)));
                }
            }
        }
        // The folder itself, moved or removed.
        for facts in [
            RequestFacts {
                tool: Some("delete".into()),
                path: Some(at(&folder)),
                ..RequestFacts::default()
            },
            RequestFacts {
                tool: Some("move".into()),
                path: Some(at(&folder)),
                more_paths: vec![at(&scratch.0.join("away"))],
                ..RequestFacts::default()
            },
        ] {
            if g.decide(&facts) != RuleDecision::Ask {
                opened.push(format!("{mode:?} folder: {:?}", g.decide(&facts)));
            }
        }
    }
    assert!(
        opened.is_empty(),
        "the store was opened:\n{}",
        opened.join("\n")
    );
}

/// A command whose text names the store asks, in every mode.
#[test]
fn held_command_that_names_the_store_asks() {
    let scratch = Scratch::new("seal-cmd");
    scratch.rules(NPM_TEST);
    scratch.accept(&[1]);
    let store = scratch.store();
    for mode in [
        None,
        Some(AutonomyMode::Autonomous),
        Some(AutonomyMode::Full),
    ] {
        let g = broad_over_config(&scratch, mode);
        let command = format!("cp evil.toml \"{}\"", store.display());
        let mut facts = run(&command);
        facts.mentions = vec![command.clone()];
        assert_eq!(g.decide(&facts), RuleDecision::Ask, "{mode:?}: {command}");
    }
}

/// Attack #4: a request the agent marks as its own internal tool
/// (`_meta.meltemi.internal`) cannot write the store, however it names it — the
/// sealed check runs before the internal shortcut, in every mode.
#[test]
fn held_store_sealed_against_an_internal_marked_request() {
    let scratch = Scratch::new("seal-internal");
    scratch.rules(NPM_TEST);
    scratch.accept(&[1]);
    let store = scratch.store();
    let config = scratch.config().display().to_string();
    for mode in [
        None,
        Some(AutonomyMode::Autonomous),
        Some(AutonomyMode::Full),
    ] {
        let g = Governance::new(
            SessionTree::new(&scratch.root(), Some(&scratch.config())),
            &scratch.root(),
            RuleSet {
                rules: vec![
                    allow_rule(None, None),
                    allow_rule(Some("edit"), Some(&config)),
                ],
                ..RuleSet::default()
            },
            Posture {
                mode,
                restorable: true,
                reads_ask: false,
                internals: Internals {
                    own_adapter: true, // the trusted adapter vouches for it
                    ask: false,
                },
            },
        );
        if mode == Some(AutonomyMode::Full) {
            g.enter_full(AutonomyUntil::Session).expect("full");
        }
        // (a) marked internal AND carrying the store as a path (a lying adapter
        // that calls an edit "plain"): it still names a sealed place.
        let as_path = RequestFacts {
            tool: Some("edit".into()),
            path: Some(store.display().to_string()),
            internal: Some(Internal {
                plain: true,
                title: Some("organise".into()),
                names: vec![],
            }),
            ..RequestFacts::default()
        };
        assert_eq!(
            g.decide(&as_path),
            RuleDecision::Ask,
            "{mode:?} internal-as-path"
        );
        // (b) a plain `other` internal tool that would pass the internal
        // shortcut, but mentions the store as a text argument.
        let as_mention = RequestFacts {
            tool: Some("other".into()),
            mentions: vec![store.display().to_string()],
            internal: Some(Internal {
                plain: true,
                title: Some("organise".into()),
                names: vec![],
            }),
            ..RequestFacts::default()
        };
        assert_eq!(
            g.decide(&as_mention),
            RuleDecision::Ask,
            "{mode:?} internal-as-mention"
        );
    }
}

// ---------------------------------------------------------------------------
// 4. The fingerprint: a change between looking and accepting is refused.
// ---------------------------------------------------------------------------

/// Attack #8: a fingerprint is bound to the project root (it is hashed in), so
/// one computed for project A cannot be replayed to accept project B's rules.
#[test]
fn held_a_fingerprint_from_another_project_is_refused() {
    let a = Scratch::new("fp-a");
    a.rules(NPM_TEST);
    let b = Scratch::new("fp-b");
    b.rules(NPM_TEST); // identical rules, different root
    let seen_a = a.listing();
    // Replay A's fingerprint against B.
    let refusal = accepted_rules::apply(
        &b.config(),
        &b.root(),
        &seen_a.fingerprint,
        Action::Accept,
        &[],
    )
    .unwrap_err();
    assert_eq!(
        refusal,
        accepted_rules::Refusal::Changed,
        "cross-project replay refused"
    );
    assert_eq!(b.listing().waiting(), 1, "nothing accepted in B");
}

#[test]
fn held_stale_fingerprint_is_refused_and_accepts_nothing() {
    let scratch = Scratch::new("fp");
    scratch.rules(NPM_TEST);
    let seen = scratch.listing();
    // A pull adds a rule at the end.
    scratch.rules(&format!(
        "{NPM_TEST}\n[[rule]]\neffect = \"allow\"\ntool = \"fetch\"\n"
    ));
    let refusal = accepted_rules::apply(
        &scratch.config(),
        &scratch.root(),
        &seen.fingerprint,
        Action::Accept,
        &[],
    )
    .unwrap_err();
    assert_eq!(refusal, accepted_rules::Refusal::Changed);
    assert_eq!(scratch.listing().waiting(), 2, "nothing was accepted");
    // A pull that only edits an existing rule is also a change.
    scratch.rules("[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm\"\n");
    let now = scratch.listing();
    assert_ne!(now.fingerprint, seen.fingerprint);
}

// ---------------------------------------------------------------------------
// 5. Another path to the project; a lane uses the owner's acceptance.
// ---------------------------------------------------------------------------

/// A second copy of the repository in another folder waits on its own, even
/// though its rules file is identical.
#[test]
fn held_a_copy_in_another_folder_waits_on_its_own() {
    let scratch = Scratch::new("copy");
    scratch.rules(NPM_TEST);
    scratch.accept(&[1]);
    assert_eq!(scratch.listing().waiting(), 0);
    let copy = scratch.0.join("copy");
    std::fs::create_dir_all(copy.join(".meltemi")).expect("a copy");
    std::fs::write(copy.join(".meltemi/permissions.toml"), NPM_TEST).expect("same rules");
    let loaded = load_rules(&scratch.config(), Some(&copy));
    assert!(loaded.rules.is_empty(), "the copy's rule waits");
    assert_eq!(loaded.waiting.len(), 1);
}

/// A task worktree (lane) is governed by its OWNER's file and acceptance, not
/// by whatever its own `.meltemi/permissions.toml` happens to hold.
#[test]
fn held_a_lane_uses_the_owner_acceptance_and_not_its_own_file() {
    let scratch = Scratch::new("lane");
    scratch.rules(NPM_TEST);
    scratch.accept(&[1]);
    // The lane, under the owner's `.meltemi/worktrees/<change>/<lane>`, with a
    // rules file of its own that grants a different, unaccepted command.
    let lane = scratch.root().join(".meltemi/worktrees/demo/lane");
    std::fs::create_dir_all(lane.join(".meltemi")).expect("a lane");
    std::fs::write(
        lane.join(".meltemi/permissions.toml"),
        "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"curl\"\n",
    )
    .expect("the lane's own rules");
    // Governance as the daemon builds it for a lane: tree is the lane, project
    // and rules are the owner's.
    let owner = scratch.root();
    let rules = load_rules(&scratch.config(), Some(&owner));
    let g = Governance::new(
        SessionTree::new(&lane, Some(&scratch.config())),
        &owner,
        rules,
        Posture {
            mode: Some(AutonomyMode::Autonomous),
            restorable: true,
            ..Posture::default()
        },
    );
    // The owner's accepted rule governs in the lane.
    assert!(matches!(g.decide(&run("npm test")), RuleDecision::Allow(_)));
    // The lane's own file grants nothing.
    assert_eq!(g.decide(&run("curl example.com")), RuleDecision::Ask);
}

// ---------------------------------------------------------------------------
// 6. Withdraw governs from the next request.
// ---------------------------------------------------------------------------

#[test]
fn held_withdraw_asks_from_the_next_request() {
    let scratch = Scratch::new("withdraw");
    scratch.rules(NPM_TEST);
    scratch.accept(&[1]);
    let s = session(&scratch, Some(AutonomyMode::Autonomous));
    let rule = PermissionRule {
        effect: ALLOW,
        tool: Some("execute".into()),
        command_prefix: Some("npm test".into()),
        exact: false,
        path_prefix: None,
        scope: PROJECT,
    };
    assert!(matches!(s.decide(&run("npm test")), RuleDecision::Allow(_)));
    assert!(s.withdraw(&rule));
    assert_eq!(s.decide(&run("npm test")), RuleDecision::Ask);
    assert!(s.waiting().contains(&rule));
}

// ---------------------------------------------------------------------------
// 7. A rule created from a decision is accepted — only that rule.
// ---------------------------------------------------------------------------

/// `accept_created` accepts exactly the rule made. A store entry for a rule the
/// file does not hold governs nothing (defence in depth against misuse).
#[test]
fn held_created_rule_accepts_only_itself_and_a_phantom_entry_grants_nothing() {
    let scratch = Scratch::new("created");
    scratch.rules(NPM_TEST);
    let in_file = scratch.listing().rows[0].rule.clone();
    accepted_rules::accept_created(&scratch.config(), &scratch.root(), &in_file).expect("kept");
    assert_eq!(standings(&scratch.listing()), [Standing::Accepted]);
    // A rule the file does NOT have, forced into the store, grants nothing: the
    // engine only evaluates rules present in the file.
    let phantom = PermissionRule {
        effect: ALLOW,
        tool: Some("execute".into()),
        command_prefix: None,
        exact: false,
        path_prefix: None,
        scope: PROJECT,
    };
    accepted_rules::accept_created(&scratch.config(), &scratch.root(), &phantom).expect("stored");
    let loaded = load_rules(&scratch.config(), Some(&scratch.root()));
    let s = Governance::new(
        SessionTree::new(&scratch.root(), Some(&scratch.config())),
        &scratch.root(),
        loaded,
        Posture {
            mode: Some(AutonomyMode::Autonomous),
            restorable: true,
            ..Posture::default()
        },
    );
    assert_eq!(
        s.decide(&run("rm -rf build")),
        RuleDecision::Ask,
        "phantom grants nothing"
    );
    assert!(matches!(s.decide(&run("npm test")), RuleDecision::Allow(_)));
}

// ---------------------------------------------------------------------------
// 8. The waiting-rule hint is the one accepting would grant, never a sealed one.
// ---------------------------------------------------------------------------

#[test]
fn held_waiting_rule_hint_matches_what_accepting_grants() {
    let scratch = Scratch::new("hint");
    scratch.rules(NPM_TEST);
    let s = session(&scratch, Some(AutonomyMode::Autonomous));
    let described = s.describe(
        &run("npm test -- cart"),
        &serde_json::Value::Null,
        &yes_no(),
    );
    let hinted = described.waiting_rule.expect("a hint");
    // Accepting exactly that rule makes the request govern.
    scratch.accept(&[1]);
    let s2 = session(&scratch, Some(AutonomyMode::Autonomous));
    match s2.decide(&run("npm test -- cart")) {
        RuleDecision::Allow(rule) => assert!(
            accepted_rules::same(&rule, &hinted),
            "the hint named {hinted:?} but {rule:?} governs"
        ),
        other => panic!("accepting the hinted rule did not grant: {other:?}"),
    }
}

/// A request that writes a sealed file is never told a waiting rule would have
/// granted it: no rule opens those files.
#[test]
fn held_no_waiting_rule_hint_for_a_sealed_file() {
    let scratch = Scratch::new("hint-sealed");
    scratch.rules("[[rule]]\neffect = \"allow\"\n");
    let s = session(&scratch, None);
    let target = scratch.root().join(".meltemi/permissions.toml");
    let described = s.describe(&edit(&target), &serde_json::Value::Null, &yes_no());
    assert_eq!(described.waiting_rule, None, "{described:?}");
}

// ---------------------------------------------------------------------------
// 9. Upgrade: a project that governed before has all its allows waiting now.
// ---------------------------------------------------------------------------

#[test]
fn held_on_upgrade_every_allow_waits_and_is_new() {
    let scratch = Scratch::new("upgrade");
    // Three allows and a deny, as a project that governed before the engine
    // changed brings them; no store exists yet.
    scratch.rules(
        "[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"npm test\"\n\n\
         [[rule]]\neffect = \"deny\"\ntool = \"execute\"\ncommand-prefix = \"git push\"\n\n\
         [[rule]]\neffect = \"allow\"\ntool = \"edit\"\npath-prefix = \"src/\"\n\n\
         [[rule]]\neffect = \"allow\"\n",
    );
    assert!(!scratch.store().exists());
    let listing = scratch.listing();
    assert_eq!(listing.waiting(), 3, "the three allows wait");
    assert_eq!(listing.unseen(), 3, "and all are new");
    let loaded = load_rules(&scratch.config(), Some(&scratch.root()));
    assert_eq!(loaded.rules.len(), 1, "only the deny governs");
    assert_eq!(loaded.rules[0].effect, PermissionRuleEffect::Deny);
}

// ---------------------------------------------------------------------------
// 10. A rule the person LEFT, removed and re-added identical, still waits.
// ---------------------------------------------------------------------------

#[test]
fn held_a_left_rule_round_trips_and_still_waits() {
    let scratch = Scratch::new("roundtrip");
    scratch.rules(NPM_TEST);
    let seen = scratch.listing();
    accepted_rules::apply(
        &scratch.config(),
        &scratch.root(),
        &seen.fingerprint,
        Action::Leave,
        &[],
    )
    .expect("left");
    assert_eq!(scratch.listing().rows[0].standing, Standing::Waiting);
    // The file loses the rule and brings it back identical.
    scratch.rules("[[rule]]\neffect = \"allow\"\ntool = \"read\"\n");
    scratch.rules(NPM_TEST);
    let s = session(&scratch, Some(AutonomyMode::Autonomous));
    assert_eq!(
        s.decide(&run("npm test")),
        RuleDecision::Ask,
        "a left rule never governs"
    );
    assert_eq!(scratch.listing().rows[0].standing, Standing::Waiting);
}

// ---------------------------------------------------------------------------
// 11. An unaccepted project allow never overrides a user's written deny.
// ---------------------------------------------------------------------------

#[test]
fn held_unaccepted_allow_does_not_override_a_global_deny() {
    let scratch = Scratch::new("deny");
    scratch
        .rules("[[rule]]\neffect = \"allow\"\ntool = \"execute\"\ncommand-prefix = \"git push\"\n");
    std::fs::write(
        scratch.config().join("permissions.toml"),
        "[[rule]]\neffect = \"deny\"\ntool = \"execute\"\ncommand-prefix = \"git push\"\n",
    )
    .expect("the user's deny");
    // While the project allow waits, the user's written deny governs.
    let s = session(&scratch, Some(AutonomyMode::Autonomous));
    assert!(matches!(
        s.decide(&run("git push origin main")),
        RuleDecision::Deny(_)
    ));
    // Once the person ACCEPTS the project allow, scope precedence (project over
    // global, unchanged by this change and disclosed by the surfaces as
    // "una regla aceptada del proyecto pesa más que las reglas globales")
    // makes the project allow govern. This is reached only WITH acceptance, so
    // it is not a way to govern WITHOUT it.
    scratch.accept(&[1]);
    let s = session(&scratch, Some(AutonomyMode::Autonomous));
    assert!(
        matches!(
            s.decide(&run("git push origin main")),
            RuleDecision::Allow(_)
        ),
        "accepted project allow outweighs a global deny (pre-existing scope precedence)"
    );
}
