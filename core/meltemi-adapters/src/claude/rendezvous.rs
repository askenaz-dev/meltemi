// SPDX-License-Identifier: Apache-2.0

//! The private channel between the adapter and its own permission shim
//! (adaptadores-propios-acp task 3.3, design D5 as amended).
//!
//! The shim is this same binary, launched **by the piloted CLI** as one of its
//! MCP servers — which is what makes the channel a problem worth a module. The
//! design named an anonymous pipe inherited at launch; that cannot work here,
//! because the shim is not this process's child. It is a grandchild, spawned by
//! a runtime Meltemi does not control, and no handle of ours survives that trip
//! on Windows at all. The amendment is written up in the change's design; what
//! replaces the pipe keeps every property the pipe was there for:
//!
//! - **Private to the user.** A directory the adapter creates for one session,
//!   `0700` where the platform has modes, and inside the per-user temporary
//!   directory where it does not.
//! - **No port, no listener.** Nothing accepts connections; nothing is
//!   reachable by anything that cannot already read the user's own files.
//! - **No transport in the daemon.** The daemon never learns this exists: what
//!   reaches it is `session/request_permission`, exactly as from any agent.
//!
//! The cost is a poll, and it is paid where nobody can notice it: the thing
//! being waited on is a human deciding.
//!
//! One rule governs everything here. **A request that cannot be answered is
//! denied.** The shim denies when the adapter is gone, when the wait runs out,
//! when anything at all fails; there is no path through this module on which
//! silence becomes consent.
//!
//! The directory also holds the piloted CLI's configuration, and that is the
//! second reason this module has a cleaning rule of its own: see
//! [`sweep_stale`].

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

/// How often each side looks for the other's file.
///
/// Short enough to be invisible next to a human deciding, long enough that a
/// session waiting on an approval costs nothing measurable.
const POLL: Duration = Duration::from_millis(20);

/// How long the shim waits for a decision before denying.
///
/// Generous, because the answer may be a human who stepped away, and the CLI is
/// blocked on it anyway; finite, because a tool call that waits forever holds
/// the session open forever. The adapter going away is detected long before
/// this: its directory disappears.
const SHIM_PATIENCE: Duration = Duration::from_secs(60 * 60);

/// How long a channel is left alone before another session may remove it.
///
/// A whole day, and the width is the point — see [`sweep_stale`].
pub const STALE_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

/// The prefix of a file the shim writes to ask.
const ASK: &str = "ask-";
/// The prefix of a file the adapter writes to answer.
const ANSWER: &str = "answer-";
/// The suffix of a file that is still being written. Nothing reads one: both
/// sides write to it and rename, and a rename inside one directory is atomic on
/// every platform Meltemi supports.
const PARTIAL: &str = ".partial";

/// Which of the CLI's two ways of asking a question came through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    /// The hook in front of every call ([`super::gate`]).
    Gate,
    /// The permission tool, consulted for what the hook did not settle
    /// ([`super::shim`]).
    Prompt,
}

impl Via {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Gate => "gate",
            Self::Prompt => "prompt",
        }
    }
}

/// One question the shim is waiting on an answer for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// The file the question arrived in, which is deleted when it is answered.
    path: PathBuf,
    /// Who is asking.
    pub via: Via,
    /// Where the CLI is working, when the channel says: what a relative path
    /// and a search with no path are relative to.
    pub cwd: Option<PathBuf>,
    /// The project of the session. It is not where the CLI is working, which
    /// the agent can change: it is what may be read to show what a call changes.
    pub project: Option<PathBuf>,
    /// The tool the CLI wants to run.
    pub tool: String,
    /// The id of the call, when the CLI names one.
    pub tool_use_id: Option<String>,
    /// The arguments the tool would run with.
    pub input: Value,
}

impl Ask {
    /// A question that has not been put on any channel yet.
    #[must_use]
    pub fn about(
        via: Via,
        tool: &str,
        tool_use_id: Option<&str>,
        cwd: Option<&Path>,
        input: Value,
    ) -> Self {
        Self {
            path: PathBuf::new(),
            via,
            cwd: cwd.map(Path::to_path_buf),
            project: None,
            tool: tool.to_string(),
            tool_use_id: tool_use_id.map(str::to_string),
            input,
        }
    }
}

/// The adapter's side of the channel: the directory it owns for one session.
#[derive(Debug)]
pub struct Rendezvous {
    dir: PathBuf,
    /// The project of the session it belongs to.
    project: Option<PathBuf>,
}

impl Rendezvous {
    /// Creates the directory this session's shim will find.
    ///
    /// # Errors
    ///
    /// Returns the I/O error when the directory cannot be created or hardened.
    pub fn open(dir: PathBuf) -> std::io::Result<Self> {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        harden(&dir)?;
        Ok(Self { dir, project: None })
    }

    /// Says which project its questions are about.
    #[must_use]
    pub fn for_project(mut self, root: &Path) -> Self {
        self.project = Some(root.to_path_buf());
        self
    }

    /// The address the shim is told to find, as a string a command line can
    /// carry.
    #[must_use]
    pub fn address(&self) -> &Path {
        &self.dir
    }

    /// Waits for the next question, however long that takes.
    ///
    /// Cancellation safe, and deliberately so: this is a branch of the turn
    /// loop, and losing the race to another branch must not lose a question. A
    /// question is only removed when it is answered, so a poll that was
    /// interrupted finds it again.
    pub async fn next_ask(&self) -> Ask {
        loop {
            if let Some(ask) = self.pending() {
                return ask;
            }
            tokio::time::sleep(POLL).await;
        }
    }

    /// Answers a question and removes it.
    pub fn answer(&self, ask: &Ask, payload: &Value) {
        let name = ask
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_prefix(ASK))
            .unwrap_or_default()
            .to_string();
        let _ = write_atomically(&self.dir.join(format!("{ANSWER}{name}")), payload);
        // Removed only now: a question that vanished before its answer existed
        // would be a question nobody ever answers.
        let _ = std::fs::remove_file(&ask.path);
    }

    /// Removes the channel. The shim reads that as the adapter being gone, and
    /// denies whatever it was waiting on rather than waiting out its patience.
    pub fn close(&self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }

    /// The oldest question nobody has answered yet.
    fn pending(&self) -> Option<Ask> {
        let mut asks: Vec<PathBuf> = std::fs::read_dir(&self.dir)
            .ok()?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with(ASK) && !name.ends_with(PARTIAL))
            })
            .collect();
        asks.sort();
        asks.into_iter().find_map(|path| {
            let asked: Value = serde_json::from_str(&std::fs::read_to_string(&path).ok()?).ok()?;
            Some(Ask {
                // A question that does not say which way it came is put to a
                // person like any other: only the prompt tool is ever answered
                // from memory.
                via: match asked.get("via").and_then(Value::as_str) {
                    Some("prompt") => Via::Prompt,
                    _ => Via::Gate,
                },
                cwd: asked.get("cwd").and_then(Value::as_str).map(PathBuf::from),
                project: self.project.clone(),
                tool: asked
                    .get("tool")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                tool_use_id: asked
                    .get("toolUseId")
                    .and_then(Value::as_str)
                    .filter(|id| !id.is_empty())
                    .map(str::to_string),
                input: asked.get("input").cloned().unwrap_or(Value::Null),
                path,
            })
        })
    }
}

/// Removes the channels of sessions that cannot still be running.
///
/// This exists because of how an adapter ends. The channel is also where the
/// piloted CLI's configuration is written, and that configuration carries the
/// environment values the daemon already resolved for the session's MCP
/// servers — a copy of the user's own secrets. [`Rendezvous::close`] removes it
/// when a session ends in order, and that is **not** the path that usually
/// runs: the daemon ends an adapter by killing it, and a killed process runs no
/// cleanup at all. Nothing inside this process can change that — a kill leaves
/// no code of ours running, on any platform — so without a sweep every session
/// ever run would leave one such directory behind for the life of the machine.
///
/// The rule is **age**, and the alternative was considered and refused: asking
/// the operating system whether the owning process is still alive means both a
/// dependency this crate does not have and a process id, and process ids are
/// reused. Age is honest and needs nobody's permission.
///
/// Age is measured over the directory *and* everything in it, which makes it a
/// genuine liveness signal rather than a proxy for start time: every tool call
/// of a governed session creates and removes a file in here, so a live session
/// touches its channel constantly, and one that has not been touched in a day
/// has not run a tool in a day. The threshold is wide on purpose — the cost of
/// sweeping a channel that was still live is a denial and never an approval
/// (the shim reads the absence as "nobody can decide this" and says no), but a
/// denial is still a session disturbed, and nothing this side of a day can be a
/// session the user is watching.
///
/// Channels this very process opened are never candidates, whatever their age:
/// this runs while sessions of our own are open.
///
/// Best effort throughout — a session must never fail to open because the
/// leftover of another one could not be read. Returns how many it removed.
pub fn sweep_stale(parent: &Path, prefix: &str, older_than: Duration) -> usize {
    let family = format!("{prefix}-");
    let ours = format!("{family}{}-", std::process::id());
    let Ok(entries) = std::fs::read_dir(parent) else {
        return 0;
    };
    let mut swept = 0;
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !name.starts_with(&family) || name.starts_with(&ours) {
            continue;
        }
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        if last_touched(&path).is_some_and(|age| age >= older_than)
            && std::fs::remove_dir_all(&path).is_ok()
        {
            swept += 1;
        }
    }
    swept
}

/// How long ago anything in a channel was last written, created or removed.
///
/// `None` when the platform declines to say or answers with the future, and
/// both of those read as "leave it alone": a directory whose age is unknown is
/// not a directory to delete.
fn last_touched(dir: &Path) -> Option<Duration> {
    let mut newest = std::fs::metadata(dir).ok()?.modified().ok()?;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.filter_map(Result::ok) {
            if let Ok(modified) = entry.metadata().and_then(|about| about.modified())
                && modified > newest
            {
                newest = modified;
            }
        }
    }
    SystemTime::now().duration_since(newest).ok()
}

/// The shim's side: asks the adapter and waits for what it decides.
///
/// Returns `None` when no decision could be obtained — the adapter is gone, the
/// wait ran out, the channel could not be written. Every one of those is a
/// denial at the caller, and none of them is a maybe.
#[must_use]
pub fn ask(dir: &Path, asking: &Ask) -> Option<Value> {
    let id = format!("{}-{}", std::process::id(), now_nanos());
    let question = serde_json::json!({
        "via": asking.via.as_str(),
        "cwd": asking.cwd,
        "tool": asking.tool,
        "toolUseId": asking.tool_use_id,
        "input": asking.input,
    });
    if !write_atomically(&dir.join(format!("{ASK}{id}.json")), &question) {
        // A question nobody could ask is a question nobody will answer. Waiting
        // out the patience for it would turn a full disk into an hour-long
        // stall; the rule of this module is that anything which fails is a
        // denial, and it applies to the asking too.
        return None;
    }

    let answer = dir.join(format!("{ANSWER}{id}.json"));
    let deadline = Instant::now() + SHIM_PATIENCE;
    while Instant::now() < deadline {
        if let Ok(said) = std::fs::read_to_string(&answer) {
            let _ = std::fs::remove_file(&answer);
            return serde_json::from_str(&said).ok();
        }
        if !dir.exists() {
            // The session that governs this call is over. Nothing here may
            // decide on its behalf.
            return None;
        }
        std::thread::sleep(POLL);
    }
    None
}

/// Writes a file whole or not at all: written beside itself, then renamed.
///
/// Answers whether the file is now there, because on this channel a write that
/// did not happen has to become a denial rather than a wait.
fn write_atomically(path: &Path, value: &Value) -> bool {
    let partial = path.with_extension(format!(
        "{}{PARTIAL}",
        path.extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
    ));
    std::fs::write(&partial, value.to_string()).is_ok() && std::fs::rename(&partial, path).is_ok()
}

/// A monotonic-enough tag so two questions from one process never collide.
fn now_nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_nanos())
        .unwrap_or_default()
}

/// Makes the directory the user's own, where the platform says so with modes.
#[cfg(unix)]
fn harden(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

/// On Windows the per-user temporary directory is already the user's own, and
/// so is everything created inside it: the inherited ACL grants the owner and
/// the system, and nobody else. There is nothing to tighten that is not already
/// tight.
#[cfg(windows)]
fn harden(_dir: &Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn scratch(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "meltemi-rendezvous-test-{}-{tag}-{}",
            std::process::id(),
            now_nanos()
        ))
    }

    #[tokio::test]
    async fn a_question_reaches_the_adapter_and_the_answer_reaches_the_shim() {
        // Scenario: Permiso decidido por el proxy vigente
        //
        // The whole channel, in the direction it actually runs: the shim (here,
        // a blocking thread, as it is a process of its own in life) asks, the
        // adapter's loop picks the question up, and what the adapter decided is
        // what the shim hands back to the CLI.
        let dir = scratch("round-trip");
        let rendezvous = Rendezvous::open(dir.clone())
            .expect("the channel opens")
            .for_project(Path::new("/project"));

        let asking = std::thread::spawn({
            let dir = dir.clone();
            move || {
                ask(
                    &dir,
                    &Ask::about(
                        Via::Prompt,
                        "Write",
                        Some("toolu_1"),
                        Some(Path::new("/repo")),
                        json!({"file_path": "NOTES.md"}),
                    ),
                )
            }
        });

        let question = rendezvous.next_ask().await;
        assert_eq!(question.tool, "Write");
        assert_eq!(question.tool_use_id.as_deref(), Some("toolu_1"));
        assert_eq!(question.input["file_path"], "NOTES.md");
        assert_eq!(question.via, Via::Prompt);
        assert_eq!(question.cwd.as_deref(), Some(Path::new("/repo")));
        assert_eq!(question.project.as_deref(), Some(Path::new("/project")));
        rendezvous.answer(&question, &json!({"behavior": "allow"}));

        let answered = asking.join().expect("the shim finished");
        assert_eq!(answered.expect("a decision came back")["behavior"], "allow");
        rendezvous.close();
        assert!(!dir.exists(), "the channel leaves nothing behind");
    }

    #[test]
    fn a_shim_whose_adapter_is_gone_gets_no_decision_at_all() {
        // Scenario: Permiso decidido por el proxy vigente
        //
        // The one failure mode this channel must have: no answer, never a
        // guess. The caller turns that into a denial, which is the only thing
        // it may be turned into.
        //
        // It is also the fast path: the question could not even be written, so
        // the answer comes back at once instead of after the patience — a
        // channel that cannot be written to is not a channel that is thinking.
        let dir = scratch("gone");
        let asked_at = Instant::now();
        assert!(
            ask(&dir, &Ask::about(Via::Gate, "Bash", None, None, json!({}))).is_none(),
            "a channel that does not exist decides nothing"
        );
        assert!(
            asked_at.elapsed() < SHIM_PATIENCE,
            "and says so without waiting out its patience"
        );
    }

    #[test]
    fn a_channel_no_session_can_be_using_is_removed_by_the_next_one() {
        // Scenario: Canal de una sesión muerta retirado en la apertura siguiente
        //
        // The channel of a killed adapter holds that session's resolved
        // configuration, secrets included, and nothing runs when a process is
        // killed — so the next session is what has to remove it. Both halves of
        // the rule are pinned here, because each on its own would be a bug: the
        // sweep must reach a dead session's channel, and it must not reach one
        // that could still be alive.
        let parent = scratch("sweep");
        std::fs::create_dir_all(&parent).expect("a parent to sweep");
        let prefix = "meltemi-sweep-fixture";

        // Two channels of adapters that are not this process, one of them
        // holding what such a directory really holds.
        let dead = parent.join(format!("{prefix}-{}-a", std::process::id() + 1));
        Rendezvous::open(dead.clone()).expect("a dead session's channel");
        std::fs::write(dead.join("mcp.json"), r#"{"env":{"TOKEN":"resolved"}}"#)
            .expect("with the configuration it would have written");
        let other = parent.join(format!("{prefix}-{}-b", std::process::id() + 2));
        Rendezvous::open(other.clone()).expect("another one");
        // One of ours, and one directory that is not a channel at all.
        let ours = parent.join(format!("{prefix}-{}-live", std::process::id()));
        Rendezvous::open(ours.clone()).expect("a channel of this very process");
        let stranger = parent.join("not-a-channel");
        std::fs::create_dir_all(&stranger).expect("someone else's directory");

        assert_eq!(
            sweep_stale(&parent, prefix, STALE_AFTER),
            0,
            "a channel touched moments ago belongs to a session that may be live"
        );
        assert!(dead.exists(), "so nothing is removed yet");

        assert_eq!(
            sweep_stale(&parent, prefix, Duration::ZERO),
            2,
            "aged out, the channels of other processes go"
        );
        assert!(
            !dead.exists() && !other.exists(),
            "and the configuration inside them goes with them"
        );
        assert!(
            ours.exists(),
            "a channel of this very process is never a candidate, at any age"
        );
        assert!(
            stranger.exists(),
            "and nothing that is not a channel of ours is touched"
        );

        let _ = std::fs::remove_dir_all(&parent);
    }

    #[tokio::test]
    async fn a_question_stays_until_it_is_answered() {
        // The adapter's side is a branch of the turn loop and can lose the race
        // to another branch at any moment. A question that were removed when it
        // was read would be a question nobody ever answers.
        let dir = scratch("kept");
        let rendezvous = Rendezvous::open(dir.clone()).expect("the channel opens");
        assert!(write_atomically(
            &dir.join(format!("{ASK}1.json")),
            &json!({"tool": "Read", "input": {}}),
        ));

        let first = rendezvous.next_ask().await;
        let again = rendezvous.next_ask().await;
        assert_eq!(first, again, "reading a question does not consume it");

        rendezvous.answer(&first, &json!({"behavior": "deny", "message": "no"}));
        assert!(
            !first.path.exists(),
            "answering it is what consumes it: {}",
            first.path.display()
        );
        rendezvous.close();
    }
}
