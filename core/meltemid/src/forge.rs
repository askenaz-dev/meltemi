// SPDX-License-Identifier: Apache-2.0

//! Project profiles are resolved and recorded by the installed Forge CLI.
//! The daemon owns the governed agent process and its native session identity.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use crate::config::{McpServerConfig, McpTransport};

pub const EXTENSION: &str = "dev.meltemi/forge-profile";
const DIAGRAMS: &str = "meltemi-diagrams";
const HARNESS: &str = "claude-code";

/// Resolve only an installed executable from an absolute PATH entry. A checkout
/// cannot select an executable through its project configuration or its cwd.
fn executable() -> Result<Option<PathBuf>> {
    if let Some(path) = std::env::var_os("MELTEMI_FORGE_BIN") {
        let path = PathBuf::from(path);
        ensure!(
            path.is_absolute() && path.is_file(),
            "MELTEMI_FORGE_BIN must name an installed executable by absolute path"
        );
        return Ok(Some(path));
    }
    let name = format!("meltemi-forge{}", std::env::consts::EXE_SUFFIX);
    Ok(
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join(&name))
            .find(|path| path.is_file()),
    )
}

async fn invoke<T: DeserializeOwned>(bin: &Path, root: &Path, args: &[&str]) -> Result<T> {
    let mut cmd = tokio::process::Command::new(bin);
    cmd.args(args)
        .arg("--project")
        .arg(root)
        .arg("--json")
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let output = tokio::time::timeout(Duration::from_secs(40), cmd.output())
        .await
        .context("Forge CLI timed out")??;
    if !output.status.success() {
        // The official CLI prefixes its public diagnosis. Do not relay native
        // stderr, tracebacks or serialized arguments to the IDE.
        let stderr = String::from_utf8_lossy(&output.stderr);
        let message = stderr
            .lines()
            .find_map(|s| s.strip_prefix("Forge: "))
            .unwrap_or("Run meltemi-forge doctor for this project.");
        let detail: String = message
            .chars()
            .filter(|c| !c.is_control())
            .take(500)
            .collect();
        bail!("Forge {} failed ({}). {}", args[0], output.status, detail);
    }
    serde_json::from_slice(&output.stdout).context("invalid Forge CLI JSON response")
}

#[derive(Deserialize, serde::Serialize)]
pub struct Profile {
    installation: String,
    profile: String,
    version: String,
    lock: String,
    harness: String,
    default: bool,
    diagrams: ProfileDestination,
}

#[derive(Deserialize, serde::Serialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
enum ProfileDestination {
    Folder { root: String },
    Account { project: Option<String> },
}

pub async fn profiles(root: &Path) -> Result<Vec<Profile>> {
    match executable()? {
        Some(bin) => invoke(&bin, root, &["list", "profiles"]).await,
        None => Ok(Vec::new()),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Prepared {
    installation: Option<String>,
    profile: String,
    version: String,
    lock: String,
    harness: String,
    ticket: String,
    plugin: Option<PathBuf>,
    system_prompt: Option<String>,
    input_drawing: Option<Value>,
    diagrams: Diagrams,
}

#[derive(Deserialize)]
struct Diagrams {
    server: Server,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Server {
    Stdio { command: String, args: Vec<String> },
}

pub struct Launch {
    bin: PathBuf,
    root: PathBuf,
    plan: Prepared,
    resumed_from: Option<String>,
    pub input_context: Option<String>,
}

/// A local marker records that an IDE session requires a Forge lock on resume.
/// Its contents contain neither a ticket nor any project instructions.
pub fn marker(data_dir: &Path, key: &str, session_id: &str) -> PathBuf {
    crate::session_index::sessions_dir(data_dir, key).join(format!("{session_id}.forge"))
}

fn is_managed_adapter(argv: &[String]) -> bool {
    argv.first()
        .and_then(|bin| Path::new(bin).file_stem())
        .is_some_and(|bin| bin.eq_ignore_ascii_case("meltemi-claude-acp"))
}

impl Launch {
    pub async fn new(
        root: &Path,
        argv: &[String],
        profile: Option<&str>,
        installation: Option<&str>,
        resume: Option<&str>,
        input: Option<&meltemi_proto::ForgeDrawing>,
    ) -> Result<Option<Self>> {
        ensure!(
            profile.is_none() || installation.is_none(),
            "select a Forge profile or an exact installation"
        );
        if !is_managed_adapter(argv) {
            ensure!(
                profile.is_none() && installation.is_none() && resume.is_none() && input.is_none(),
                "Forge profiles currently require the Meltemi Claude Code adapter"
            );
            return Ok(None);
        }
        let Some(bin) = executable()? else {
            ensure!(
                profile.is_none() && installation.is_none() && resume.is_none() && input.is_none(),
                "install meltemi-forge to use this session profile"
            );
            return Ok(None);
        };
        let mut args = vec!["prepare", "--harness", HARNESS];
        if let Some(session) = resume {
            args.extend(["--resume", session]);
        } else if let Some(selected) = installation {
            ensure!(!selected.is_empty(), "Forge installation id is empty");
            args.extend(["--installation", selected]);
        } else if let Some(selected) = profile {
            ensure!(!selected.is_empty(), "Forge profile id is empty");
            args.extend(["--profile", selected]);
        } else {
            let rows: Vec<Profile> = invoke(&bin, root, &["list", "profiles"]).await?;
            if !rows.iter().any(|row| row.default && row.harness == HARNESS) {
                ensure!(
                    input.is_none(),
                    "select an installed Forge profile for this drawing"
                );
                return Ok(None);
            }
        }
        let revision = input.and_then(|ref_| ref_.revision).map(|r| r.to_string());
        if let Some(input) = input {
            args.extend([
                "--input-path",
                &input.path,
                "--input-diagram",
                &input.diagram,
            ]);
            if let Some(revision) = revision.as_deref() {
                args.extend(["--input-revision", revision]);
            }
        }
        let plan: Prepared = invoke(&bin, root, &args).await?;
        if let Some(selected) = installation {
            ensure!(
                plan.installation.as_deref() == Some(selected),
                "Forge returned a different installation"
            );
        }
        ensure!(
            plan.harness == HARNESS
                && !plan.profile.is_empty()
                && !plan.version.is_empty()
                && !plan.ticket.is_empty()
                && !plan.lock.is_empty(),
            "Forge returned an incomplete profile"
        );
        if let Some(plugin) = &plan.plugin {
            ensure!(
                plugin.is_absolute() && plugin.is_dir(),
                "the locked Forge plugin is missing"
            );
        }
        let input_context = if let Some(input) = input {
            let reference = plan
                .input_drawing
                .as_ref()
                .context("Forge did not retain the requested input revision")?;
            ensure!(
                reference["path"] == input.path,
                "Forge returned a different input path"
            );
            let source = verified_text(reference, "sourceFile", "sha256")?;
            Some(json!({"path":input.path,"diagram":input.diagram,"sha256":reference["sha256"],"source":source}).to_string())
        } else {
            None
        };
        Ok(Some(Self {
            bin,
            root: root.into(),
            plan,
            input_context,
            resumed_from: resume.map(str::to_owned),
        }))
    }

    pub fn meta(&self) -> Map<String, Value> {
        Map::from_iter([(
            EXTENSION.into(),
            json!({"plugin":self.plan.plugin,"systemPrompt":self.plan.system_prompt}),
        )])
    }

    pub fn add_server(&self, servers: &mut Vec<McpServerConfig>) -> Result<()> {
        ensure!(
            !servers.iter().any(|s| s.name == DIAGRAMS),
            "a configured MCP server already uses the reserved meltemi-diagrams name"
        );
        let Server::Stdio { command, args } = &self.plan.diagrams.server;
        ensure!(!command.is_empty(), "missing Diagrams MCP program");
        servers.push(McpServerConfig {
            name: DIAGRAMS.into(),
            transport: McpTransport::Stdio {
                command: command.clone(),
                args: args.clone(),
                env: Vec::new(),
            },
        });
        Ok(())
    }

    pub async fn bind(&self, ide: &str, native: &str) -> Result<()> {
        let mut args = vec![
            "bind",
            "--ide-session",
            ide,
            "--native-session",
            native,
            "--lock",
            &self.plan.lock,
            "--harness",
            HARNESS,
            "--ticket",
            &self.plan.ticket,
        ];
        if let Some(parent) = &self.resumed_from {
            args.extend(["--resumed-from", parent]);
        }
        let _: Value = invoke(&self.bin, &self.root, &args).await?;
        Ok(())
    }

    pub async fn finish(&self, ide: &str, status: &str) -> Result<()> {
        let _: Value = invoke(
            &self.bin,
            &self.root,
            &["finish", "--ide-session", ide, "--status", status],
        )
        .await?;
        Ok(())
    }
}

/// Historical sessions keep the recorded harness even when they predate Forge.
pub async fn observe(record: &crate::session_index::SessionRecord) -> Result<Value> {
    let root = Path::new(&record.project_root);
    let Some(bin) = executable()? else {
        return Ok(Value::Null);
    };
    let Some(harness) = record
        .agent_id
        .as_deref()
        .or_else(|| is_managed_adapter(&record.agent_command).then_some(HARNESS))
    else {
        return Ok(Value::Null);
    };
    let profiles: Vec<Profile> = invoke(&bin, root, &["list", "profiles"]).await?;
    if profiles.is_empty() {
        return Ok(Value::Null);
    }
    let status = match record.final_status {
        Some(meltemi_proto::TurnStatus::Completed) => "completed",
        Some(meltemi_proto::TurnStatus::Cancelled) => "cancelled",
        Some(_) => "failed",
        None => "interrupted",
    };
    let mut args = vec![
        "observe",
        "--ide-session",
        &record.session_id,
        "--harness",
        harness,
        "--status",
        status,
    ];
    if let Some(native) = &record.agent_session_id {
        args.extend(["--native-session", native]);
    }
    invoke(&bin, root, &args).await
}

pub async fn session(root: &Path, id: &str) -> Result<Value> {
    let bin = executable()?.context("install meltemi-forge to inspect the session")?;
    invoke(&bin, root, &["session", "--ide-session", id]).await
}

pub async fn capture(
    root: &Path,
    id: &str,
    phase: &str,
    path: &str,
    diagram: &str,
    revision: Option<u64>,
) -> Result<Value> {
    if !matches!(phase, "input" | "output") {
        bail!("expected an input or output diagram");
    }
    let bin = executable()?.context("install meltemi-forge to capture the diagram")?;
    let mut args = vec![
        "capture",
        "--ide-session",
        id,
        "--phase",
        phase,
        "--path",
        path,
        "--diagram",
        diagram,
    ];
    let revision = revision.map(|r| r.to_string());
    if let Some(rev) = revision.as_deref() {
        args.extend(["--revision", rev]);
    }
    invoke(&bin, root, &args).await
}

/// Only the session's captured reference is accepted. A client cannot turn
/// the drawing viewer into a reader for arbitrary local paths.
pub async fn drawing(root: &Path, id: &str, phase: &str) -> Result<Value> {
    ensure!(matches!(phase, "input" | "output"), "invalid drawing phase");
    let mut binding = session(root, id).await?;
    if binding["drawings"][phase].get("version").is_some() {
        let bin = executable()?.context("install meltemi-forge to access a private version")?;
        binding = invoke(
            &bin,
            root,
            &["session", "--ide-session", id, "--check-private"],
        )
        .await?;
        ensure!(
            binding["drawings"][phase]["privateVersionStatus"] == "verified",
            "private version unavailable with the current account"
        );
    }
    let reference = &binding["drawings"][phase];
    let source = verified_text(reference, "sourceFile", "sha256")?;
    let svg = verified_text(reference, "previewFile", "previewSha256")?;
    Ok(json!({"source":source, "preview":svg, "sha256":reference["sha256"]}))
}

fn verified_text(reference: &Value, file: &str, hash: &str) -> Result<String> {
    use sha2::{Digest, Sha256};
    let path = Path::new(reference[file].as_str().context("snapshot file missing")?);
    let digest = reference[hash]
        .as_str()
        .context("snapshot digest missing")?;
    ensure!(path.is_absolute(), "invalid snapshot path");
    let bytes = std::fs::read(path).context("snapshot file unavailable")?;
    let actual: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    ensure!(actual == digest, "captured file failed verification");
    Ok(String::from_utf8(bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_drawing_with_a_replaced_source_cannot_open() {
        let file = std::env::temp_dir().join(format!("forge-drawing-{}", uuid::Uuid::new_v4()));
        std::fs::write(&file, b"abc").unwrap();
        let reference = json!({"sourceFile": file, "sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"});
        assert_eq!(
            verified_text(&reference, "sourceFile", "sha256").unwrap(),
            "abc"
        );
        std::fs::write(&file, b"replacement").unwrap();
        assert!(verified_text(&reference, "sourceFile", "sha256").is_err());
        std::fs::remove_file(file).unwrap();
    }
}
