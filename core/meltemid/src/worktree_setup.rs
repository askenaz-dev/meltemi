// SPDX-License-Identifier: Apache-2.0

//! Setup comes from the worktree's fixed commit. A local approval pins the project
//! and commit independently of any repository configuration or agent request.

use std::{
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    process::Stdio,
    sync::atomic::Ordering,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{git, rpc::RpcError, session::Registration};

const FILES: usize = 16;
const BYTES: u64 = 16 * 1024 * 1024;

#[derive(Deserialize)]
struct ProjectConfig {
    #[serde(rename = "worktree-setup")]
    setup: Option<Plan>,
}

#[derive(Deserialize, Serialize)]
struct Plan {
    #[serde(default)]
    command: Vec<String>,
    #[serde(default)]
    copy: Vec<String>,
}

impl Plan {
    fn read(root: &Path, base: &str) -> Result<Option<Self>, String> {
        let path = format!("{base}:.meltemi/config.toml");
        if git::run(root, &["cat-file", "-e", &path]).is_err() {
            return Ok(None);
        }
        let text = git::run(root, &["show", &path])?;
        let parsed = toml::from_str::<ProjectConfig>(&text)
            .map_err(|_| "The committed .meltemi/config.toml is invalid.")?;
        let Some(plan) = parsed.setup else {
            return Ok(None);
        };
        if plan.command.is_empty() && plan.copy.is_empty() {
            return Ok(None);
        }
        if plan.copy.len() > FILES {
            return Err(format!("Worktree setup can copy at most {FILES} files."));
        }
        if plan
            .command
            .first()
            .is_some_and(|command| command.trim().is_empty())
        {
            return Err("Worktree setup needs a nonempty executable.".into());
        }
        let mut paths = std::collections::HashSet::new();
        for name in &plan.copy {
            validate_relative(name)?;
            if !paths.insert(name.to_ascii_lowercase()) {
                return Err("Worktree setup lists the same copy path twice.".into());
            }
        }
        Ok(Some(plan))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    project_root: String,
    #[serde(default)]
    action: Action,
    fingerprint: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    #[default]
    Inspect,
    Trust,
    Revoke,
}

fn fingerprint(root: &Path, base: &str) -> String {
    let project = crate::paths::project_key(root);
    Sha256::digest(format!("{project}\0{base}").as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn trust_file(config_dir: &Path, root: &Path) -> PathBuf {
    config_dir
        .join("worktree-setup")
        .join(crate::paths::project_key(root))
}

fn trusted(path: &Path, fingerprint: &str) -> bool {
    std::fs::read_to_string(path).is_ok_and(|saved| saved.trim() == fingerprint)
}

pub(crate) fn request(params: Value, config_dir: &Path) -> Result<Value, RpcError> {
    let request: Request = serde_json::from_value(params).map_err(RpcError::invalid_params)?;
    let root = PathBuf::from(&request.project_root);
    let base = git::head_rev(&root)
        .ok_or_else(|| RpcError::invalid_params("Worktree setup needs a committed Git project."))?;
    let path = trust_file(config_dir, &root);
    if matches!(request.action, Action::Revoke) {
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(RpcError::internal(error)),
        }
    }
    let plan = Plan::read(&root, &base).map_err(RpcError::invalid_params)?;
    let hash = fingerprint(&root, &base);
    if matches!(request.action, Action::Trust) {
        if request.fingerprint.as_deref() != Some(hash.as_str()) || plan.is_none() {
            return Err(RpcError::invalid_params(
                "Worktree setup changed. Inspect the exact command and file list again.",
            ));
        }
        crate::context::atomic_write(&path, &hash).map_err(RpcError::internal)?;
    }
    Ok(
        json!({ "plan": plan, "commit": base, "fingerprint": hash, "trusted": trusted(&path, &hash) }),
    )
}

fn validate_relative(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.contains(['\\', ':', '\0'])
        || name.split('/').any(|part| {
            part.is_empty() || matches!(part, "." | "..") || part.eq_ignore_ascii_case(".git")
        })
        || Path::new(name)
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(
            "Setup copy paths must be project-relative, use / and stay outside .git.".into(),
        );
    }
    Ok(())
}

fn is_link(metadata: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Includes junctions and other reparse points.
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    metadata.is_symlink()
}

fn checked_path(root: &Path, name: &str) -> Result<PathBuf, String> {
    let mut path = root.to_path_buf();
    for part in name.split('/') {
        path.push(part);
        match std::fs::symlink_metadata(&path) {
            Ok(metadata) if is_link(&metadata) => {
                return Err(format!("Setup copy path {name} crosses a link."));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(path)
}

/// Both trees must ignore copied files. The dispatcher stages all ordinary
/// changes at the end of a worker's turn.
fn copy_ignored(root: &Path, tree: &Path, files: &[String]) -> Result<(), String> {
    let mut left = BYTES;
    let mut pending = Vec::new();
    for name in files {
        let from = checked_path(root, name)?;
        let to = checked_path(tree, name)?;
        for root in [root, tree] {
            if git::run(root, &["check-ignore", "-q", "--", name]).is_err() {
                return Err(format!(
                    "Setup file {name} must be Git-ignored in both worktrees."
                ));
            }
        }
        let handle = std::fs::File::open(&from).map_err(|error| format!("{name}: {error}"))?;
        if !handle.metadata().is_ok_and(|metadata| metadata.is_file()) {
            return Err(format!("Setup file {name} must be a regular file."));
        }
        let mut data = Vec::new();
        handle
            .take(left + 1)
            .read_to_end(&mut data)
            .map_err(|error| error.to_string())?;
        left = left.checked_sub(data.len() as u64).ok_or_else(|| {
            format!(
                "Setup copies are limited to {} MiB total.",
                BYTES / (1024 * 1024)
            )
        })?;
        if to.exists() {
            if !to
                .metadata()
                .is_ok_and(|metadata| metadata.is_file() && metadata.len() == data.len() as u64)
                || std::fs::read(&to).map_err(|error| error.to_string())? != data
            {
                return Err(format!("Setup cannot replace existing file {name}."));
            }
        } else {
            pending.push((to, data));
        }
    }
    for (to, data) in pending {
        let Some(parent) = to.parent() else {
            return Err("Invalid setup destination.".into());
        };
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&to)
            .map_err(|error| error.to_string())?;
        if let Err(error) = file.write_all(&data) {
            drop(file);
            let _ = std::fs::remove_file(&to);
            return Err(error.to_string());
        }
    }
    Ok(())
}

pub(crate) async fn run(
    root: &Path,
    tree: &Path,
    base: &str,
    config_dir: &Path,
    reg: &Registration,
    log: &tokio::sync::Mutex<crate::session_log::SessionLog>,
) -> Result<(), String> {
    let Some(plan) = Plan::read(root, base)? else {
        return Ok(());
    };
    let hash = fingerprint(root, base);
    let mut events = log.lock().await;
    let git_dir = git::run(tree, &["rev-parse", "--absolute-git-dir"])?;
    let marker = Path::new(git_dir.trim()).join("meltemi-setup-completed");
    if !trusted(&trust_file(config_dir, root), &hash) {
        let _ = events.append(meltemi_proto::SessionEventKind::WorktreeSetup {
            stage: "untrusted".into(),
            detail: None,
        });
        return Ok(());
    }
    // The checkpoint owner can reuse a prepared lane. A dirty unprepared lane
    // cannot be distinguished safely from preexisting user work.
    if trusted(&marker, &hash) && tree.join(".git").is_file() {
        return Ok(());
    }
    let _ = events.append(meltemi_proto::SessionEventKind::WorktreeSetup {
        stage: "copy".into(),
        detail: None,
    });
    drop(events);
    if !git::run(tree, &["status", "--porcelain"])?.is_empty() {
        return Err("Worktree setup needs a clean worktree.".into());
    }
    copy_ignored(root, tree, &plan.copy)?;
    if let Some((program, args)) = plan.command.split_first() {
        let _ = log
            .lock()
            .await
            .append(meltemi_proto::SessionEventKind::WorktreeSetup {
                stage: "command".into(),
                detail: None,
            });
        run_command(tree, program, args, reg).await?;
    }
    if !git::run(tree, &["status", "--porcelain"])?.is_empty()
        || git::head_rev(tree).as_deref() != Some(base)
    {
        return Err("Setup changed files or refs tracked by Git. Review the worktree before running an agent.".into());
    }
    crate::context::atomic_write(&marker, &hash).map_err(|error| error.to_string())?;
    let _ = log
        .lock()
        .await
        .append(meltemi_proto::SessionEventKind::WorktreeSetup {
            stage: "completed".into(),
            detail: None,
        });
    Ok(())
}

async fn run_command(
    tree: &Path,
    program: &str,
    args: &[String],
    reg: &Registration,
) -> Result<(), String> {
    let cancel = reg.cancel.notified();
    tokio::pin!(cancel);
    cancel.as_mut().enable();
    if reg.cancelled.load(Ordering::Acquire) {
        return Err("Worktree setup cancelled.".into());
    }
    let scope = meltemi_process::Scope::new().map_err(|error| error.to_string())?;
    let mut command = tokio::process::Command::new(program);
    command.args(args).current_dir(tree).kill_on_drop(true);
    // Script output may contain credentials. The session audit receives stages
    // and exit status, never the script's stdout or stderr.
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    if let Some(id) = child.id() {
        scope.adopt_pid(id).map_err(|error| error.to_string())?;
    }
    tokio::select! {
        status = child.wait() => {
            let status = status.map_err(|error| error.to_string())?;
            if !status.success() {
                return Err(format!("Worktree setup executable failed ({status})."));
            }
        }
        _ = tokio::time::sleep(Duration::from_secs(300)) => {
            let _ = scope.end();
            let _ = child.kill().await;
            return Err("Worktree setup exceeded five minutes.".into());
        }
        _ = &mut cancel => {
            let _ = scope.end();
            let _ = child.kill().await;
            return Err("Worktree setup cancelled.".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::SessionRegistry;

    fn git_fixture(root: &Path) {
        std::fs::create_dir_all(root.join(".meltemi")).unwrap();
        git::run(root, &["init", "-q"]).unwrap();
        std::fs::write(root.join(".gitignore"), "fixture.cache\n").unwrap();
        std::fs::write(root.join("fixture.cache"), "setup fixture").unwrap();
        std::fs::write(root.join(".meltemi/config.toml"),
            "[worktree-setup]\ncommand = ['git', 'rev-parse', '--is-inside-work-tree']\ncopy = ['fixture.cache']\n",
        ).unwrap();
        git::run(root, &["add", "-A"]).unwrap();
        git::run(
            root,
            &[
                "-c",
                "user.name=Setup Test",
                "-c",
                "user.email=setup@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-qm",
                "Setup fixture",
            ],
        )
        .unwrap();
    }

    #[tokio::test]
    async fn setup_copies_ignored_inputs_only_after_trust_and_refuses_a_stale_fingerprint() {
        let dir = std::env::temp_dir().join(format!("meltemi-setup-{}", uuid::Uuid::new_v4()));
        let root = dir.join("root");
        let tree = dir.join("worker");
        let config = dir.join("user");
        git_fixture(&root);
        let base = git::head_rev(&root).unwrap();
        git::run(
            &root,
            &["worktree", "add", "--detach", tree.to_str().unwrap(), &base],
        )
        .unwrap();
        let reg = SessionRegistry::default()
            .register("test", vec![], root.display().to_string())
            .await;
        let log = tokio::sync::Mutex::new(
            crate::session_log::SessionLog::create(&dir, "project", "test").unwrap(),
        );
        let scope = json!({"projectRoot":root});
        let inspection = request(scope.clone(), &config).unwrap();
        let hash = inspection["fingerprint"].as_str().unwrap();
        assert_eq!(inspection["trusted"], false);
        assert!(
            request(
                json!({"projectRoot":root,"action":"trust","fingerprint":"stale"}),
                &config
            )
            .is_err()
        );
        run(&root, &tree, &base, &config, &reg, &log).await.unwrap();
        assert!(!tree.join("fixture.cache").exists());

        assert_eq!(
            request(
                json!({"projectRoot":root,"action":"trust","fingerprint":hash}),
                &config
            )
            .unwrap()["trusted"],
            true
        );
        run(&root, &tree, &base, &config, &reg, &log).await.unwrap();
        assert_eq!(
            std::fs::read_to_string(tree.join("fixture.cache")).unwrap(),
            "setup fixture"
        );
        assert!(
            git::run(&tree, &["status", "--porcelain"])
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            request(json!({"projectRoot":root,"action":"revoke"}), &config).unwrap()["trusted"],
            false
        );
        assert_eq!(request(scope, &config).unwrap()["trusted"], false);
        drop(log);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn setup_paths_cannot_escape_a_worktree_or_write_git_metadata() {
        for path in [
            "../sample",
            "D:/sample",
            "./sample",
            "test\\sample",
            ".git/config",
            "a/.GIT",
            "a//file",
        ] {
            assert!(validate_relative(path).is_err(), "{path}");
        }
        assert!(validate_relative("tmp/sample.cache").is_ok());
    }
}
