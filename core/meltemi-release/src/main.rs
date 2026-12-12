// SPDX-License-Identifier: Apache-2.0

//! `meltemi-release`: the release tooling of this repository.
//!
//! ```text
//! meltemi-release version [--root <dir>]
//! meltemi-release set-version <x.y.z> [--root <dir>]
//! meltemi-release gate --commit <sha> [--main <ref>] [--root <dir>]
//! meltemi-release notes <x.y.z> [--root <dir>]
//! meltemi-release capabilities (--check | --version <x.y.z> --out <path> [--signed <assets>]) [--root <dir>]
//! meltemi-release changelog <x.y.z> [--until <yyyy-mm-dd>] [--report <path>] [--root <dir>]
//! ```
//!
//! `version` prints the version every carrier agrees on. `set-version` writes
//! every carrier and refreshes the workspace entries in `Cargo.lock`, refusing
//! a version that does not move forward. Automatic release CI uses it to stamp
//! isolated build checkouts, never to create bump commits on main. Maintainers
//! may also use it to introduce a deliberate minor/major source base.
//!
//! `gate` preserves the legacy manual-version inspection policy; automatic
//! release CI validates a successful source CI run and reserves its own version.
//! For local inspection, `gate`
//! it prints `release`, `version`, `tag` and `reason` as `key=value` lines,
//! ready to append to `$GITHUB_OUTPUT`. A "no" exits 0; carriers that disagree
//! exit 1, so the run turns red instead of quietly publishing nothing.
//!
//! `notes` prints the section of `CHANGELOG.md` for a version, which becomes
//! the release's notes (release-con-el-push D4).
//!
//! `changelog` writes that section: every change of `.meltemi/changes/archive/`
//! that no other section lists yet — with `--until`, only those archived up to
//! that date, which becomes the section's date (antes-de-anunciar D3). It is
//! the maintainer's step before `set-version`; it changes no version. With
//! `--report`, the section opens with the link to the test report of a release
//! one developer tried end to end, and rewriting it keeps that link
//! (release-para-un-desarrollador D3).
//!
//! Exit codes: 0 done, 1 refused or failed, 2 usage, 3 no notes for that
//! version (the pipeline then generates them).

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use meltemi_release::capabilities::CapabilityRecord;
use meltemi_release::{
    CARRIERS, Version, agreed_version, archived_changes, changelog_section, gate, is_date,
    lock_moved_only_the_workspace, read_from_tree, set_version, with_report, write_changelog,
};

const USAGE: &str = "usage: meltemi-release version [--root <dir>]\n       meltemi-release set-version <x.y.z> [--root <dir>]\n       meltemi-release gate --commit <sha> [--main <ref>] [--root <dir>]\n       meltemi-release notes <x.y.z> [--root <dir>]\n       meltemi-release capabilities (--check | --version <x.y.z> --out <path> [--signed <assets>]) [--root <dir>]\n       meltemi-release changelog <x.y.z> [--until <yyyy-mm-dd>] [--report <path>] [--root <dir>]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (root, rest) = match split_root(&args) {
        Ok(parts) => parts,
        Err(message) => return usage(&message),
    };
    let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
    let outcome = match rest.as_slice() {
        ["version"] => agreed_version(read_from_tree(&root)).map(|version| println!("{version}")),
        ["set-version", new] => match Version::parse(new) {
            Some(new) => set(&root, new),
            None => return usage(&format!("`{new}` is not a version of the form x.y.z")),
        },
        ["gate", "--commit", commit] => decide(&root, commit, "origin/main"),
        ["gate", "--commit", commit, "--main", main]
        | ["gate", "--main", main, "--commit", commit] => decide(&root, commit, main),
        ["notes", version] => match Version::parse(version) {
            Some(version) => return notes(&root, version),
            None => return usage(&format!("`{version}` is not a version of the form x.y.z")),
        },
        ["capabilities", "--check"] => {
            CapabilityRecord::read(&root).and_then(|record| record.check(&root))
        }
        [
            "capabilities",
            "--version",
            version,
            "--out",
            out,
            signed @ ..,
        ] => {
            let Some(version) = Version::parse(version) else {
                return usage("capabilities needs an x.y.z version");
            };
            let signed: Vec<_> = match signed {
                [] => Vec::new(),
                ["--signed", assets] => assets.split(',').collect(),
                _ => return usage("capabilities only accepts --signed after --out"),
            };
            capabilities(&root, version, out, &signed)
        }
        ["changelog", version, flags @ ..] => {
            let Some(version) = Version::parse(version) else {
                return usage(&format!("`{version}` is not a version of the form x.y.z"));
            };
            let (mut until, mut report) = (None, None);
            let mut flags = flags.iter();
            while let Some(flag) = flags.next() {
                let slot = match *flag {
                    "--until" => &mut until,
                    "--report" => &mut report,
                    other => return usage(&format!("unknown flag `{other}`")),
                };
                match flags.next() {
                    Some(value) => *slot = Some(*value),
                    None => return usage(&format!("`{flag}` needs a value")),
                }
            }
            if let Some(date) = until
                && !is_date(date)
            {
                return usage(&format!("`{date}` is not a date of the form yyyy-mm-dd"));
            }
            changelog(&root, version, until, report)
        }
        _ => return usage("unknown command"),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("meltemi-release: {message}");
            ExitCode::from(1)
        }
    }
}

fn capabilities(root: &Path, version: Version, out: &str, signed: &[&str]) -> Result<(), String> {
    let record = CapabilityRecord::read(root)?;
    record.check(root)?;
    let path = Path::new(out);
    std::fs::write(path, record.release_json(version, signed)?)
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn usage(message: &str) -> ExitCode {
    eprintln!("meltemi-release: {message}");
    eprintln!("{USAGE}");
    ExitCode::from(2)
}

/// Takes `--root <dir>` out of the arguments; the root defaults to `.`.
fn split_root(args: &[String]) -> Result<(PathBuf, Vec<String>), String> {
    let mut root = PathBuf::from(".");
    let mut rest = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--root" {
            root = iter
                .next()
                .map(PathBuf::from)
                .ok_or_else(|| "`--root` needs a directory".to_string())?;
        } else {
            rest.push(arg.clone());
        }
    }
    Ok((root, rest))
}

/// Prints the changelog section of `version`, or exits 3 when there is none.
fn notes(root: &Path, version: Version) -> ExitCode {
    let changelog = std::fs::read_to_string(root.join("CHANGELOG.md")).unwrap_or_default();
    match changelog_section(&changelog, version) {
        Some(section) => {
            println!("{section}");
            ExitCode::SUCCESS
        }
        None => {
            eprintln!("meltemi-release: CHANGELOG.md has no section for {version}");
            ExitCode::from(3)
        }
    }
}

/// Writes the changelog section of `version` from the archive, opened by the
/// link to the test report when one is named. A report that is not in the
/// repository is refused before anything is written.
fn changelog(
    root: &Path,
    version: Version,
    until: Option<&str>,
    report: Option<&str>,
) -> Result<(), String> {
    let path = root.join("CHANGELOG.md");
    if let Some(report) = report
        && !root.join(report).is_file()
    {
        return Err(format!(
            "the report `{report}` is not in the repository; write it before linking it"
        ));
    }
    let before = std::fs::read_to_string(&path).unwrap_or_default();
    let archived = archived_changes(root)?;
    let mut after = write_changelog(&before, version, until, &archived);
    if let Some(report) = report {
        after = with_report(&after, version, report)
            .ok_or_else(|| format!("CHANGELOG.md has no section for {version}"))?;
    }
    std::fs::write(&path, &after).map_err(|e| format!("{}: {e}", path.display()))?;
    let section = changelog_section(&after, version).unwrap_or_default();
    let count = section
        .lines()
        .filter(|line| line.starts_with("- "))
        .count();
    println!("CHANGELOG.md: section {version} lists {count} archived change(s)");
    Ok(())
}

/// Prints the gate's decision as `key=value` lines.
fn decide(root: &Path, commit: &str, main: &str) -> Result<(), String> {
    let decision = gate(root, commit, main)?;
    println!("release={}", decision.release);
    println!("version={}", decision.version);
    println!("tag={}", decision.version.tag());
    println!("reason={}", decision.reason);
    Ok(())
}

/// Sets the version and refreshes the lockfile, or leaves the tree exactly as
/// it was found.
fn set(root: &Path, new: Version) -> Result<(), String> {
    let mut originals: Vec<(PathBuf, String)> = Vec::new();
    let mut files: Vec<PathBuf> = CARRIERS.iter().map(|c| root.join(c.path)).collect();
    files.push(root.join("Cargo.lock"));
    files.dedup();
    for file in &files {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        originals.push((file.clone(), text));
    }
    let restore = |why: String| -> String {
        for (file, text) in &originals {
            let _ = std::fs::write(file, text);
        }
        format!("{why}; every file was put back as it was")
    };

    let changed = set_version(root, new)?;
    let lock_before = &originals.last().expect("Cargo.lock was read").1;
    let status = Command::new("cargo")
        .args(["update", "--workspace"])
        .current_dir(root)
        .status()
        .map_err(|e| restore(format!("cargo update --workspace could not start: {e}")))?;
    if !status.success() {
        return Err(restore(format!(
            "cargo update --workspace failed ({status})"
        )));
    }
    let lock_after = std::fs::read_to_string(root.join("Cargo.lock"))
        .map_err(|e| restore(format!("Cargo.lock: {e}")))?;
    lock_moved_only_the_workspace(lock_before, &lock_after).map_err(restore)?;

    for path in &changed {
        println!("  {}", path.display());
    }
    println!("  Cargo.lock");
    println!(
        "version {new} written in this checkout; automatic CI publishes approved main sources"
    );
    Ok(())
}
