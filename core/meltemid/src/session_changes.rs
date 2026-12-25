// SPDX-License-Identifier: Apache-2.0

//! What a session changed in the folder it works in (paneles-a-un-gesto D3).
//!
//! `session/changes` lists the files that differ from the session's restore
//! point, and `session/diff` gives the diff of one of them. Both read and
//! nothing else: the folder, the person's index, their branches and their stash
//! are as they were when the answer leaves.
//!
//! The comparison needs an index — git compares a folder against one — and the
//! person's is theirs. So it is made through a **private index**, a file under
//! the daemon's own data directory:
//!
//! 1. the person's index is copied there (a file copy; theirs is only read);
//! 2. `read-tree --reset <point>` turns the copy into the point's tree. What
//!    matches keeps the dates their index already knew, so only the files that
//!    differ are read again, which is what makes this cost what `git status`
//!    costs and not a reading of the whole project;
//! 3. `diff-files` says what changed or went missing, and `ls-files --others`
//!    what was not there, with the project's own ignore rules.
//!
//! No command here writes an object, a ref or the person's index: `read-tree`
//! and `update-index --refresh` write the private file and nothing else, and
//! every call that names it goes through [`PrivateIndex::git`], which is the
//! one place that says which index is meant. Nothing is staged, stashed,
//! checked out or collected.
//!
//! A session with no point to compare against — a folder that is not a
//! repository, most of all — says why, and lists the files its own log says the
//! agent wrote to: the tool calls that declare they edit, delete or move, and
//! that ran. There is no diff of those, because there is nothing to take it
//! from.
//!
//! What it sends is bounded, and says when it was cut: the list of files, the
//! diff of one, the length of a line. A binary file has no text to send. The
//! content of a file whose name says it holds secrets is not sent: the same
//! reading of a name that makes an agent ask before it opens one.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use serde_json::Value;

use meltemi_proto::{
    ChangeKind, ChangedFile, ChangesPoint, ChangesPointKind, NoPointReason, SessionChangesParams,
    SessionChangesResult, SessionDiffParams, SessionDiffResult, SessionEvent, SessionEventKind,
    error_codes,
};

use crate::rpc::RpcError;
use crate::server::DaemonState;
use crate::session_index::SessionRecord;
use crate::tree::SessionTree;

/// How many files one answer lists. Past it the answer says how many there
/// were and that it was cut.
pub const MOST_FILES: usize = 2_000;

/// How much diff one answer carries. Past it the diff ends at a line and says
/// it was cut: a file rewritten whole is read in an editor, not in a panel.
pub const MOST_DIFF_BYTES: usize = 256 * 1024;

/// How long one line of a diff may be before it is cut, and marked.
pub const LONGEST_DIFF_LINE: usize = 2_000;

/// How much of one new file is read to count its lines. A larger one is listed
/// without counts.
const MOST_COUNTED_BYTES: u64 = 4 * 1024 * 1024;

/// How much is read in all to count the lines of new files in one answer.
const COUNTING_BUDGET: u64 = 64 * 1024 * 1024;

/// How many new files are looked at to count their lines. A folder of
/// thousands that nobody ignored is listed, and not read one by one.
const MOST_COUNTED_FILES: usize = 10_000;

/// How many new files are hashed to see whether one of them is a file that
/// went missing, moved.
const MOST_RENAME_CANDIDATES: usize = 256;

/// How far back a conversation is followed for the stretch that took its point.
const MOST_STRETCHES: usize = 64;

/// How long a private index a crash left behind is kept.
const STALE_AFTER: Duration = Duration::from_secs(60 * 60);

/// What the daemon itself writes in a project: its checkpoints' registry, its
/// lanes and its record of human edits. None of it is what a session changed,
/// and none of it is listed or diffed.
const OWN: &[&str] = &[
    ".meltemi/checkpoints",
    ".meltemi/worktrees",
    ".meltemi/edits",
];

/// What git looks at the first of, to call a file binary.
const BINARY_PROBE: usize = 8_000;

/// `session/changes`.
pub async fn handle_changes(params: Value, state: &Arc<DaemonState>) -> Result<Value, RpcError> {
    let params: SessionChangesParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("session/changes: {e}")))?;
    let record = find_session(
        &state.data_dir,
        params.project_root.as_deref(),
        &params.session_id,
        "session/changes",
    )?;
    let data_dir = state.data_dir.clone();
    // Comparing a large project takes what `git status` takes there: off the
    // threads that serve every other request.
    let result = tokio::task::spawn_blocking(move || changes_of(&data_dir, &record))
        .await
        .map_err(RpcError::internal)?
        .map_err(RpcError::internal)?;
    Ok(serde_json::to_value(result).expect("SessionChangesResult serializes"))
}

/// `session/diff`.
pub async fn handle_diff(params: Value, state: &Arc<DaemonState>) -> Result<Value, RpcError> {
    let params: SessionDiffParams = serde_json::from_value(params)
        .map_err(|e| RpcError::invalid_params(format!("session/diff: {e}")))?;
    let record = find_session(
        &state.data_dir,
        params.project_root.as_deref(),
        &params.session_id,
        "session/diff",
    )?;
    let Some(path) = plain_relative(&params.path) else {
        return Err(RpcError::invalid_params(
            "session/diff: the path is one of `session/changes`: relative to the session's \
             folder, with no `..` in it",
        ));
    };
    let data_dir = state.data_dir.clone();
    let result = tokio::task::spawn_blocking(move || diff_of(&data_dir, &record, &path))
        .await
        .map_err(RpcError::internal)?
        .map_err(RpcError::internal)?;
    Ok(serde_json::to_value(result).expect("SessionDiffResult serializes"))
}

/// The session's record, by its id: within one project when a root is given,
/// across every project otherwise.
fn find_session(
    data_dir: &Path,
    project_root: Option<&str>,
    session_id: &str,
    method: &str,
) -> Result<SessionRecord, RpcError> {
    // The id names a file of the daemon's: only what the daemon mints is one.
    let safe = !session_id.is_empty()
        && session_id.len() <= 128
        && session_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !safe {
        return Err(RpcError::invalid_params(format!(
            "{method}: invalid session id"
        )));
    }
    let keys = match project_root {
        Some(root) => vec![crate::worktrees::log_key(Path::new(root))],
        None => crate::session_index::all_project_keys(data_dir),
    };
    keys.iter()
        .find_map(|key| record_in(data_dir, key, session_id))
        .ok_or_else(|| {
            RpcError::application(
                error_codes::SESSION_NOT_FOUND,
                "session not found",
                "session_not_found",
                format!("no session `{session_id}` is on record"),
                Some("List sessions with `meltemi sessions`.".into()),
            )
        })
}

fn record_in(data_dir: &Path, key: &str, session_id: &str) -> Option<SessionRecord> {
    crate::session_index::records_for_project(data_dir, key)
        .into_iter()
        .find(|record| record.session_id == session_id)
}

/// What a session is compared against, or why it cannot be.
enum Standing {
    Point(ChangesPoint),
    None(NoPointReason),
}

/// Finds the point of a session.
///
/// A lane compares against the revision it was cut from, which is what the
/// race board compares against. Any other session compares against the
/// checkpoint its own log says was taken — or, when it continues a
/// conversation, the one the stretch it continues took: a continuation takes
/// none of its own.
fn standing(data_dir: &Path, record: &SessionRecord) -> Standing {
    let tree = Path::new(&record.project_root);
    if !tree.is_dir() {
        return Standing::None(NoPointReason::TreeGone);
    }
    if !crate::git::is_repo(tree) {
        return Standing::None(NoPointReason::NotAGitRepo);
    }
    if let Some(owner) = crate::worktrees::owning_project(tree) {
        let lane = crate::worktrees::list(&owner)
            .into_iter()
            .find(|managed| same_place(Path::new(&managed.path), tree));
        return match lane.and_then(|lane| commit_of(tree, &lane.base_rev)) {
            Some(rev) => Standing::Point(ChangesPoint {
                kind: ChangesPointKind::LaneBase,
                rev,
                git_ref: None,
                taken_at: None,
                session_id: None,
            }),
            None => Standing::None(NoPointReason::NotTaken),
        };
    }

    let key = crate::worktrees::log_key(tree);
    let mut stretch = Some(record.clone());
    for _ in 0..MOST_STRETCHES {
        let Some(current) = stretch else { break };
        if let Some((git_ref, taken_at)) = checkpoint_in_log(data_dir, &key, &current.session_id) {
            return match commit_of(tree, &git_ref) {
                Some(rev) => Standing::Point(ChangesPoint {
                    kind: ChangesPointKind::Checkpoint,
                    rev,
                    git_ref: Some(git_ref),
                    taken_at: Some(taken_at),
                    session_id: Some(current.session_id),
                }),
                None => Standing::None(NoPointReason::Gone),
            };
        }
        stretch = current
            .resumed_from
            .as_deref()
            .and_then(|earlier| record_in(data_dir, &key, earlier));
    }
    if crate::git::head_rev(tree).is_none() {
        Standing::None(NoPointReason::NoHistory)
    } else {
        Standing::None(NoPointReason::NotTaken)
    }
}

/// Whether two spellings name one folder.
fn same_place(a: &Path, b: &Path) -> bool {
    a == b
        || match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        }
}

/// The commit a ref or a revision names in this repository, when it names one.
fn commit_of(tree: &Path, rev: &str) -> Option<String> {
    let name = format!("{rev}^{{commit}}");
    crate::git::run(tree, &["rev-parse", "--verify", "--quiet", &name])
        .ok()
        .map(|out| out.trim().to_string())
        .filter(|sha| !sha.is_empty())
}

/// The events of a session's log, one at a time, in order. Lines a reader of
/// today does not know are skipped: the log is append-only and its writers get
/// newer than its readers.
fn log_events(
    data_dir: &Path,
    project_key: &str,
    session_id: &str,
) -> impl Iterator<Item = SessionEvent> {
    use std::io::BufRead;
    let path = crate::session_index::sessions_dir(data_dir, project_key)
        .join(format!("{session_id}.jsonl"));
    std::fs::File::open(path)
        .ok()
        .into_iter()
        .flat_map(|file| std::io::BufReader::new(file).lines())
        .map_while(Result::ok)
        .filter_map(|line| serde_json::from_str::<SessionEvent>(&line).ok())
}

/// The checkpoint a session's own log says was taken for it: its ref, and when.
fn checkpoint_in_log(
    data_dir: &Path,
    project_key: &str,
    session_id: &str,
) -> Option<(String, String)> {
    log_events(data_dir, project_key, session_id).find_map(|event| match event.kind {
        SessionEventKind::CheckpointCreated { git_ref, .. } => Some((git_ref, event.ts)),
        _ => None,
    })
}

/// One tool call of a log, as its updates leave it.
#[derive(Default)]
struct ToolCall {
    /// Whether it declared a kind that acts on files.
    acts: bool,
    /// Whether it got past waiting, and did not fail.
    ran: bool,
    paths: Vec<String>,
}

/// The files a session's own log says its agent wrote to.
///
/// Read from the agent's tool calls, which the log keeps verbatim: one that
/// declares it edits, deletes or moves, with every path it names — the same
/// reading the permission rules make of a request. A call that was only asked
/// for, or that failed, touched nothing: a refused write is announced, and
/// then reported as failed.
fn touched_by_log(data_dir: &Path, record: &SessionRecord) -> Vec<ChangedFile> {
    let root = Path::new(&record.project_root);
    let key = crate::worktrees::log_key(root);
    let mut calls: Vec<ToolCall> = Vec::new();
    let mut latest: HashMap<String, usize> = HashMap::new();
    for event in log_events(data_dir, &key, &record.session_id) {
        let SessionEventKind::AgentUpdate { update } = event.kind else {
            continue;
        };
        let text = |key: &str| update.get(key).and_then(Value::as_str);
        let announced = match text("sessionUpdate") {
            Some("tool_call") => true,
            Some("tool_call_update") => false,
            _ => continue,
        };
        let Some(id) = text("toolCallId") else {
            continue;
        };
        // An agent may give a later call the id of an earlier one: announcing
        // it again starts another call, and how that one ends says nothing of
        // the first.
        let at = match latest.get(id) {
            Some(at) if !announced => *at,
            _ => {
                calls.push(ToolCall::default());
                latest.insert(id.to_string(), calls.len() - 1);
                calls.len() - 1
            }
        };
        let call = &mut calls[at];
        if let Some(kind) = text("kind") {
            call.acts = matches!(kind, "edit" | "delete" | "move");
        }
        match text("status") {
            Some("in_progress" | "completed") => call.ran = true,
            Some("failed") => call.ran = false,
            _ => {}
        }
        for path in crate::permissions::RequestFacts::from_tool_call(&update).paths() {
            if !call.paths.iter().any(|known| known == path) {
                call.paths.push(path.to_string());
            }
        }
    }

    let tree = SessionTree::new(root, None);
    let mut files: Vec<ChangedFile> = Vec::new();
    for raw in calls
        .iter()
        .filter(|call| call.acts && call.ran)
        .flat_map(|call| &call.paths)
    {
        // Named from the session's folder when it is inside it; as the agent
        // wrote it when it is not, or when nobody can say where it is.
        let located = tree.guess(raw);
        let path = located
            .as_ref()
            .filter(|located| located.inside)
            .and_then(|located| tree.relative(located))
            .unwrap_or_else(|| raw.clone());
        if path.is_empty() || is_own(&path) || files.iter().any(|file| file.path == path) {
            continue;
        }
        files.push(ChangedFile {
            path,
            kind: ChangeKind::Touched,
            old_path: None,
            added: None,
            removed: None,
            binary: false,
            secret: located.is_some_and(|located| located.secret),
        });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
}

/// Where the private indexes live: under the daemon's data, which only this
/// user reads, and never inside a project.
fn scratch_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("scratch").join("changes")
}

/// Removes the private indexes a crash left behind. Best effort.
fn sweep(scratch: &Path) {
    let Ok(entries) = std::fs::read_dir(scratch) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let stale = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age > STALE_AFTER);
        if stale {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// An index of the daemon's own that holds the tree of a point, outside the
/// repository it reads. Removed when it goes out of scope.
struct PrivateIndex {
    path: PathBuf,
    tree: PathBuf,
}

impl PrivateIndex {
    /// Builds it for `rev`, starting from a copy of the person's index when
    /// there is one to copy.
    fn of(tree: &Path, rev: &str, scratch: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(scratch).map_err(|e| e.to_string())?;
        sweep(scratch);
        let own = Self {
            path: scratch.join(format!("{}.index", uuid::Uuid::new_v4())),
            tree: tree.to_path_buf(),
        };
        // Their index is read, never written, and read in one go: git replaces
        // it by renaming over it, and a reader that held it open would be in
        // the way. If it cannot be copied — there is none, or it is being
        // replaced this instant — the point is read on its own, and every file
        // is read to compare it.
        let seeded = users_index(tree).is_some_and(|theirs| own.seed_from(&theirs));
        if seeded && own.run(&["read-tree", "--reset", rev]).is_ok() {
            return Ok(own);
        }
        let _ = std::fs::remove_file(&own.path);
        own.run(&["read-tree", rev])?;
        Ok(own)
    }

    /// Copies their index, keeping the hour it was written at. Git tells a
    /// file it must read from one whose date it can trust by comparing the
    /// file's date with the index's own: a file written in the same second as
    /// the index is read again. A copy dated now would make every such file look
    /// unchanged where the clock counts in seconds, as git does on macOS. Without
    /// that hour the copy is not used, and every file is read.
    fn seed_from(&self, theirs: &Path) -> bool {
        let Ok(written) = std::fs::metadata(theirs).and_then(|meta| meta.modified()) else {
            return false;
        };
        let Ok(bytes) = std::fs::read(theirs) else {
            return false;
        };
        let kept = std::fs::write(&self.path, bytes).is_ok()
            && std::fs::File::options()
                .write(true)
                .open(&self.path)
                .and_then(|copy| copy.set_modified(written))
                .is_ok();
        if !kept {
            let _ = std::fs::remove_file(&self.path);
        }
        kept
    }

    /// A git command over this index, and no other.
    ///
    /// The settings that would make git write beside the person's index, start
    /// a watcher or run one of their hooks are turned off for the call: a split
    /// index keeps its shared half in the repository, a file-system monitor is
    /// a process, and `post-index-change` runs whenever an index is written.
    fn git(&self, args: &[&str]) -> Command {
        let no_hooks = format!("core.hooksPath={}.no-hooks", self.path.display());
        let mut command = Command::new("git");
        command
            .args(["--no-optional-locks", "--literal-pathspecs"])
            .args(["-c", "core.splitIndex=false"])
            .args(["-c", "core.fsmonitor=false"])
            .args(["-c", "core.untrackedCache=false"])
            .args(["-c", "index.sparse=false"])
            .args(["-c", &no_hooks])
            .args(args)
            .current_dir(&self.tree)
            .env("GIT_INDEX_FILE", &self.path)
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::null());
        command
    }

    /// Runs one to its end and answers what it printed.
    fn run(&self, args: &[&str]) -> Result<Vec<u8>, String> {
        let output = self
            .git(args)
            .output()
            .map_err(|e| format!("could not run git: {e}"))?;
        if output.status.success() {
            Ok(output.stdout)
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
        }
    }

    /// Runs one and reads at most `most` bytes of what it prints. Whether there
    /// was more is the second answer; the command is ended as soon as there is.
    fn run_bounded(&self, args: &[&str], most: usize) -> Result<(Vec<u8>, bool), String> {
        let mut child = self
            .git(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("could not run git: {e}"))?;
        let mut out = Vec::new();
        let mut stdout = child.stdout.take().expect("a piped stdout");
        let read = (&mut stdout)
            .take(most as u64 + 1)
            .read_to_end(&mut out)
            .map_err(|e| e.to_string());
        let cut = out.len() > most;
        if cut || read.is_err() {
            let _ = child.kill();
        }
        drop(stdout);
        let status = child.wait().map_err(|e| e.to_string())?;
        read?;
        if cut {
            out.truncate(most);
        } else if !status.success() {
            return Err(format!("git {} failed", args.first().unwrap_or(&"")));
        }
        Ok((out, cut))
    }
}

impl Drop for PrivateIndex {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        let mut lock = self.path.clone().into_os_string();
        lock.push(".lock");
        let _ = std::fs::remove_file(lock);
    }
}

/// Where the person's index is, for this tree: a lane has its own.
fn users_index(tree: &Path) -> Option<PathBuf> {
    let out = crate::git::run(tree, &["rev-parse", "--git-path", "index"]).ok()?;
    let path = PathBuf::from(out.trim());
    let path = if path.is_absolute() {
        path
    } else {
        tree.join(path)
    };
    path.is_file().then_some(path)
}

fn is_own(path: &str) -> bool {
    OWN.iter().any(|own| {
        path.strip_prefix(own)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    })
}

/// A file that changed or went missing, as `diff-files` reads it.
struct Tracked {
    path: String,
    deleted: bool,
    /// The blob the point holds for it.
    blob: String,
    added: Option<u32>,
    removed: Option<u32>,
    binary: bool,
}

/// Reads `diff-files --raw --numstat -z`: first a record and a path for every
/// file, then its counts.
fn read_tracked(out: &[u8]) -> Vec<Tracked> {
    let mut tracked: Vec<Tracked> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut fields = out
        .split(|byte| *byte == 0)
        .map(String::from_utf8_lossy)
        .filter(|field| !field.is_empty());
    while let Some(field) = fields.next() {
        if let Some(record) = field.strip_prefix(':') {
            let Some(path) = fields.next() else { break };
            let mut parts = record.split(' ');
            let blob = parts.nth(2).unwrap_or_default().to_string();
            let status = parts.nth(1).unwrap_or_default();
            at.insert(path.to_string(), tracked.len());
            tracked.push(Tracked {
                path: path.into_owned(),
                deleted: status.starts_with('D'),
                blob,
                added: None,
                removed: None,
                binary: false,
            });
        } else {
            let mut parts = field.splitn(3, '\t');
            let (Some(added), Some(removed), Some(path)) =
                (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let Some(entry) = at.get(path).and_then(|at| tracked.get_mut(*at)) else {
                continue;
            };
            entry.binary = added == "-";
            entry.added = added.parse().ok();
            entry.removed = removed.parse().ok();
        }
    }
    tracked
}

/// The lines of a new file, and whether it is binary, reading no more than the
/// bound of one file and of one answer allow. `None` when it was not read.
fn count_new_file(full: &Path, budget: &mut u64) -> Option<(u32, bool)> {
    let meta = std::fs::symlink_metadata(full).ok()?;
    // A link is not followed: where it leads may be outside the folder.
    if !meta.file_type().is_file() || meta.len() > MOST_COUNTED_BYTES || meta.len() > *budget {
        return None;
    }
    let bytes = std::fs::read(full).ok()?;
    *budget = budget.saturating_sub(bytes.len() as u64);
    if bytes.iter().take(BINARY_PROBE).any(|byte| *byte == 0) {
        return Some((0, true));
    }
    Some((lines_of(&bytes), false))
}

/// How many lines git would count: one per line end, and one more for a last
/// line that has none.
fn lines_of(bytes: &[u8]) -> u32 {
    let ends = bytes.iter().filter(|byte| **byte == b'\n').count();
    let unfinished = usize::from(bytes.last().is_some_and(|last| *last != b'\n'));
    u32::try_from(ends + unfinished).unwrap_or(u32::MAX)
}

/// The blobs git would store for these files, in order: what a moved file is
/// recognised by. Nothing is stored.
fn blobs_of(index: &PrivateIndex, paths: &[&str]) -> Vec<String> {
    use std::io::Write;
    let Ok(mut child) = index
        .git(&["hash-object", "--stdin-paths"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return Vec::new();
    };
    let mut stdin = child.stdin.take().expect("a piped stdin");
    let list: String = paths.iter().map(|path| format!("{path}\n")).collect();
    // Written from its own thread: git answers as it reads, and a pipe that
    // nobody empties stops both ends.
    let out = std::thread::scope(|scope| {
        scope.spawn(move || {
            let _ = stdin.write_all(list.as_bytes());
        });
        let mut out = String::new();
        let _ = child
            .stdout
            .take()
            .expect("a piped stdout")
            .read_to_string(&mut out);
        out
    });
    let _ = child.wait();
    let blobs: Vec<String> = out.lines().map(str::to_string).collect();
    if blobs.len() == paths.len() {
        blobs
    } else {
        Vec::new()
    }
}

/// Every file that differs between the point and the folder, by path.
fn compare(tree: &Path, rev: &str, scratch: &Path) -> Result<Vec<ChangedFile>, String> {
    let index = PrivateIndex::of(tree, rev, scratch)?;
    // The plumbing calls modified any file whose date it does not know. This
    // reads those once and writes what it learns in the private index. It ends
    // in an error whenever a file differs, which is the ordinary case.
    let _ = index.run(&["update-index", "-q", "--refresh"]);

    // The session's folder and nothing above it, named from it: a project may
    // be one folder of a larger repository.
    let tracked = read_tracked(&index.run(&[
        "diff-files",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
        "--no-abbrev",
        "--relative",
        "--raw",
        "--numstat",
        "-z",
        "--",
        ".",
    ])?);
    let others = index.run(&[
        "ls-files",
        "--others",
        "--exclude-standard",
        "-z",
        "--",
        ".",
    ])?;
    let mut new: Vec<String> = others
        .split(|byte| *byte == 0)
        .map(|path| String::from_utf8_lossy(path).into_owned())
        // A folder that is a repository of its own is listed as one entry, and
        // is not a file of this one.
        .filter(|path| !path.is_empty() && !path.ends_with('/') && !is_own(path))
        .collect();

    let mut files: Vec<ChangedFile> = Vec::new();
    let mut missing: Vec<Tracked> = Vec::new();
    for entry in tracked {
        if is_own(&entry.path) {
            continue;
        }
        if entry.deleted {
            missing.push(entry);
        } else {
            files.push(ChangedFile {
                path: entry.path,
                kind: ChangeKind::Modified,
                old_path: None,
                added: entry.added,
                removed: entry.removed,
                binary: entry.binary,
                secret: false,
            });
        }
    }

    // A file that went missing and a new one with the very same content are one
    // file, moved. Nothing less than the same content is called a move.
    if !missing.is_empty() && !new.is_empty() {
        let candidates: Vec<&str> = new
            .iter()
            .map(String::as_str)
            .filter(|path| !path.contains('\n') && !path.starts_with('"'))
            .filter(|path| {
                std::fs::symlink_metadata(tree.join(path)).is_ok_and(|meta| {
                    meta.file_type().is_file() && meta.len() <= MOST_COUNTED_BYTES
                })
            })
            .take(MOST_RENAME_CANDIDATES)
            .collect();
        let blobs = blobs_of(&index, &candidates);
        let mut moved_to: Vec<(String, String)> = candidates
            .iter()
            .zip(blobs)
            .map(|(path, blob)| ((*path).to_string(), blob))
            .collect();
        missing.retain(|gone| {
            let name = |path: &str| path.rsplit('/').next().map(str::to_string);
            let same = |(path, blob): &(String, String)| {
                *blob == gone.blob && name(path) == name(&gone.path)
            };
            let found = moved_to
                .iter()
                .position(same)
                .or_else(|| moved_to.iter().position(|(_, blob)| *blob == gone.blob));
            let Some(found) = found else { return true };
            let (path, _) = moved_to.remove(found);
            new.retain(|candidate| *candidate != path);
            files.push(ChangedFile {
                path,
                kind: ChangeKind::Renamed,
                old_path: Some(gone.path.clone()),
                added: Some(0),
                removed: Some(0),
                binary: false,
                secret: false,
            });
            false
        });
    }

    for gone in missing {
        files.push(ChangedFile {
            path: gone.path,
            kind: ChangeKind::Deleted,
            old_path: None,
            added: gone.added,
            removed: gone.removed,
            binary: gone.binary,
            secret: false,
        });
    }
    let mut budget = COUNTING_BUDGET;
    for (nth, path) in new.into_iter().enumerate() {
        let counted = (nth < MOST_COUNTED_FILES)
            .then(|| count_new_file(&tree.join(&path), &mut budget))
            .flatten();
        files.push(ChangedFile {
            path,
            kind: ChangeKind::Added,
            old_path: None,
            added: counted
                .filter(|(_, binary)| !binary)
                .map(|(lines, _)| lines),
            removed: counted.filter(|(_, binary)| !binary).map(|_| 0),
            binary: counted.is_some_and(|(_, binary)| binary),
            secret: false,
        });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

/// Whether the name of a file of the tree says it usually holds secrets: the
/// reading the permission rules make of a path an agent asks to open.
fn holds_secrets(tree: &SessionTree, relative: &str) -> bool {
    let full = tree.root().join(relative);
    tree.locate(&full.display().to_string())
        .is_some_and(|located| located.secret)
}

/// `session/changes`, for a session on record.
pub fn changes_of(data_dir: &Path, record: &SessionRecord) -> Result<SessionChangesResult, String> {
    let tree = PathBuf::from(&record.project_root);
    let answer = |point, no_point, files: Vec<ChangedFile>| {
        let total = u32::try_from(files.len()).unwrap_or(u32::MAX);
        let sum = |count: fn(&ChangedFile) -> Option<u32>| {
            files.iter().filter_map(count).map(u64::from).sum::<u64>()
        };
        let (added, removed) = (sum(|file| file.added), sum(|file| file.removed));
        let truncated = files.len() > MOST_FILES;
        let mut files = files;
        files.truncate(MOST_FILES);
        SessionChangesResult {
            session_id: record.session_id.clone(),
            tree: record.project_root.clone(),
            point,
            no_point,
            files,
            total,
            added,
            removed,
            truncated,
        }
    };
    match standing(data_dir, record) {
        Standing::Point(point) => {
            let files = compare(&tree, &point.rev, &scratch_dir(data_dir))?;
            let mut result = answer(Some(point), None, files);
            let names = SessionTree::new(&tree, None);
            for file in &mut result.files {
                file.secret = holds_secrets(&names, &file.path);
            }
            Ok(result)
        }
        // Nothing to compare against: what the log says the agent wrote to.
        Standing::None(reason) => Ok(answer(None, Some(reason), touched_by_log(data_dir, record))),
    }
}

/// A path of `session/changes` as a client sends it back: relative, with `/`,
/// and with nothing in it but names.
fn plain_relative(path: &str) -> Option<String> {
    use std::path::Component;
    let path = path.replace('\\', "/");
    let plain = !path.is_empty()
        && !Path::new(&path).is_absolute()
        && !path.starts_with('/')
        && !path.contains(':')
        && Path::new(&path)
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
    plain.then_some(path)
}

/// `session/diff`, for a session on record and a path already read as plain.
pub fn diff_of(
    data_dir: &Path,
    record: &SessionRecord,
    path: &str,
) -> Result<SessionDiffResult, String> {
    let empty = SessionDiffResult {
        session_id: record.session_id.clone(),
        path: path.to_string(),
        diff: String::new(),
        truncated: false,
        binary: false,
        secret: false,
        no_point: None,
    };
    let point = match standing(data_dir, record) {
        Standing::Point(point) => point,
        Standing::None(reason) => {
            return Ok(SessionDiffResult {
                no_point: Some(reason),
                ..empty
            });
        }
    };
    let tree = PathBuf::from(&record.project_root);
    // What the daemon writes there is not part of the comparison.
    if is_own(path) {
        return Ok(empty);
    }
    let names = SessionTree::new(&tree, None);
    let located = names.locate(&tree.join(path).display().to_string());
    if located.as_ref().is_some_and(|located| located.secret) {
        return Ok(SessionDiffResult {
            secret: true,
            ..empty
        });
    }

    let index = PrivateIndex::of(&tree, &point.rev, &scratch_dir(data_dir))?;
    let listed = |args: &[&str]| -> Result<Vec<String>, String> {
        let mut args = args.to_vec();
        args.extend(["-z", "--", path]);
        Ok(index
            .run(&args)?
            .split(|byte| *byte == 0)
            .map(|name| String::from_utf8_lossy(name).into_owned())
            .filter(|name| !name.is_empty())
            .collect())
    };

    // New since the point, and not ignored: git has nothing to diff it against,
    // so it is read here, bounded, and never through a link or out of the tree.
    if listed(&["ls-files", "--others", "--exclude-standard"])? == [path] {
        let inside = located.is_some_and(|located| located.inside);
        return Ok(match new_file_diff(&tree.join(path), path, inside) {
            NewFile::Text { diff, truncated } => SessionDiffResult {
                diff,
                truncated,
                ..empty
            },
            NewFile::Binary => SessionDiffResult {
                binary: true,
                ..empty
            },
            NewFile::Unread => empty,
        });
    }
    // Anything else is diffed only if the point holds exactly that file: a
    // folder, an ignored file or a name nobody has is not one.
    if listed(&["ls-files"])? != [path] {
        return Ok(empty);
    }
    let (out, cut) = index.run_bounded(
        &[
            "diff-files",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--no-color",
            "--relative",
            "-p",
            "--",
            path,
        ],
        MOST_DIFF_BYTES,
    )?;
    let (diff, truncated) = readable(&out, cut, MOST_DIFF_BYTES);
    // A file whose date the private index does not know and whose content is
    // the point's prints its heading and nothing under it.
    if !cut && diff.lines().count() <= 1 {
        return Ok(empty);
    }
    if diff
        .lines()
        .take_while(|line| !line.starts_with("@@"))
        .any(|line| line.starts_with("Binary files "))
    {
        return Ok(SessionDiffResult {
            binary: true,
            ..empty
        });
    }
    Ok(SessionDiffResult {
        diff,
        truncated,
        ..empty
    })
}

/// What a new file gives to read.
enum NewFile {
    Text {
        diff: String,
        truncated: bool,
    },
    Binary,
    /// A link, something that is not a file, or a file nobody could open.
    Unread,
}

/// The diff of a file the point does not hold: every line of it, added.
fn new_file_diff(full: &Path, path: &str, inside: bool) -> NewFile {
    let is_file = std::fs::symlink_metadata(full).is_ok_and(|meta| meta.file_type().is_file());
    if !inside || !is_file {
        return NewFile::Unread;
    }
    let Ok(file) = std::fs::File::open(full) else {
        return NewFile::Unread;
    };
    let mut bytes = Vec::new();
    if file
        .take(MOST_DIFF_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return NewFile::Unread;
    }
    if bytes.iter().take(BINARY_PROBE).any(|byte| *byte == 0) {
        return NewFile::Binary;
    }
    let cut = bytes.len() > MOST_DIFF_BYTES;
    bytes.truncate(MOST_DIFF_BYTES);
    let unfinished = bytes.last().is_some_and(|last| *last != b'\n');
    let heading = |lines: usize| {
        format!(
            "diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n\
             @@ -0,0 +1,{lines} @@\n"
        )
    };
    // Every line is sent with its sign, and the bounds are on what is sent.
    let text = String::from_utf8_lossy(&bytes);
    let whole = if cut {
        text.rfind('\n').map_or("", |end| &text[..=end])
    } else {
        &text
    };
    let signed: String = whole.lines().map(|line| format!("+{line}\n")).collect();
    let room = MOST_DIFF_BYTES.saturating_sub(heading(usize::MAX).len());
    let (body, truncated) = readable(signed.as_bytes(), false, room);
    let truncated = truncated || cut;
    let mut diff = heading(body.lines().count());
    diff.push_str(&body);
    if unfinished && !truncated {
        diff.push_str("\\ No newline at end of file\n");
    }
    NewFile::Text { diff, truncated }
}

/// Text a surface can print as it is: no more than `most` bytes of it, what
/// was cut ends at a line, no line is longer than a screen can pan, and nothing
/// in it is a control character — a file can hold the sequences that move a
/// terminal's cursor or rename its window, and a diff is printed by more than
/// one surface. `cut` says the bytes themselves stop short of the whole.
fn readable(raw: &[u8], cut: bool, most: usize) -> (String, bool) {
    let mut truncated = cut;
    let text = String::from_utf8_lossy(raw);
    let mut text: &str = &text;
    if cut {
        text = text.rfind('\n').map_or("", |end| &text[..=end]);
    }
    let mut out = String::with_capacity(text.len().min(most));
    for line in text.lines() {
        let start = out.len();
        let printable = line.chars().filter(|c| *c == '\t' || !c.is_control());
        for (kept, c) in printable.enumerate() {
            if kept == LONGEST_DIFF_LINE {
                out.push('…');
                truncated = true;
                break;
            }
            out.push(c);
        }
        out.push('\n');
        // Bytes that are not text are sent as the sign that stands for them,
        // which is longer: the bound is checked on what leaves.
        if out.len() > most {
            out.truncate(start);
            truncated = true;
            break;
        }
    }
    (out, truncated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plumbing_is_read_record_by_record() {
        // One modified with its counts, one binary, one deleted, and a path
        // with a space and a tab in it: `-z` keeps every one whole.
        let zeros = "0".repeat(40);
        let out = format!(
            ":100644 100644 {a} {zeros} M\0src/a.rs\0\
             :100644 100644 {b} {zeros} M\0logo.png\0\
             :100644 000000 {c} {zeros} D\0old name\t1.txt\0\
             12\t3\tsrc/a.rs\0-\t-\tlogo.png\x000\t40\told name\t1.txt\0",
            a = "a".repeat(40),
            b = "b".repeat(40),
            c = "c".repeat(40),
        );
        let read = read_tracked(out.as_bytes());
        assert_eq!(read.len(), 3);
        assert_eq!(
            (read[0].path.as_str(), read[0].added, read[0].removed),
            ("src/a.rs", Some(12), Some(3))
        );
        assert!(!read[0].deleted && !read[0].binary);
        assert_eq!(read[0].blob, "a".repeat(40));
        assert!(read[1].binary && read[1].added.is_none() && read[1].removed.is_none());
        assert_eq!(read[2].path, "old name\t1.txt");
        assert!(read[2].deleted);
        assert_eq!((read[2].added, read[2].removed), (Some(0), Some(40)));
    }

    #[test]
    fn lines_are_counted_as_git_counts_them() {
        assert_eq!(lines_of(b""), 0);
        assert_eq!(lines_of(b"a\n"), 1);
        assert_eq!(lines_of(b"a\nb"), 2);
        assert_eq!(lines_of(b"a\r\nb\r\n"), 2);
    }

    #[test]
    fn only_a_plain_relative_path_is_diffed() {
        assert_eq!(plain_relative("src/a.rs").as_deref(), Some("src/a.rs"));
        assert_eq!(plain_relative("src\\a.rs").as_deref(), Some("src/a.rs"));
        for refused in [
            "",
            "../outside.txt",
            "src/../../outside.txt",
            "/etc/passwd",
            "C:/Users/x/.ssh/id_rsa",
            "C:\\Users\\x",
            "./a.rs",
            "a.rs:stream",
        ] {
            assert_eq!(plain_relative(refused), None, "{refused}");
        }
    }

    #[test]
    fn the_copy_of_their_index_keeps_the_hour_it_was_written_at() {
        // Git reads again a file written in the same second as the index; a
        // copy dated now would hide those files where the clock counts in
        // seconds. The copy keeps the original's date.
        let dir = std::env::temp_dir().join(format!(
            "meltemi-index-hour-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let theirs = dir.join("index");
        std::fs::write(&theirs, b"DIRC").unwrap();
        let then =
            std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        std::fs::File::options()
            .write(true)
            .open(&theirs)
            .unwrap()
            .set_modified(then)
            .unwrap();
        let own = PrivateIndex {
            path: dir.join("own.index"),
            tree: dir.clone(),
        };
        assert!(own.seed_from(&theirs));
        assert_eq!(std::fs::read(&own.path).unwrap(), b"DIRC");
        assert_eq!(
            std::fs::metadata(&own.path).unwrap().modified().unwrap(),
            then,
            "the copy is dated when their index was written"
        );
        // Nothing to copy, nothing seeded.
        let none = PrivateIndex {
            path: dir.join("none.index"),
            tree: dir.clone(),
        };
        assert!(!none.seed_from(&dir.join("missing")));
        assert!(!none.path.exists());
        drop(own);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_the_daemon_writes_is_not_a_change() {
        for own in [
            ".meltemi/checkpoints",
            ".meltemi/checkpoints/registry.jsonl",
            ".meltemi/worktrees/dark-mode/1-1-lane/a.rs",
            ".meltemi/edits/events.jsonl",
        ] {
            assert!(is_own(own), "{own}");
        }
        for theirs in [
            ".meltemi/config.toml",
            ".meltemi/checkpoints-notes.md",
            ".meltemi/changes/a/tasks.md",
            "src/.meltemi/checkpoints/x",
        ] {
            assert!(!is_own(theirs), "{theirs}");
        }
    }

    /// A data directory of this test's own, with one session's log in it made
    /// of these agent updates, and the record that names it.
    fn logged(tag: &str, root: &Path, updates: &[Value]) -> (PathBuf, SessionRecord) {
        let data =
            std::env::temp_dir().join(format!("meltemi-changes-ut-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let key = crate::worktrees::log_key(root);
        let dir = crate::session_index::sessions_dir(&data, &key);
        std::fs::create_dir_all(&dir).expect("a sessions folder");
        let mut lines =
            String::from("{\"v\":1,\"ts\":\"t\",\"type\":\"of_a_later_daemon\"}\nnot json\n");
        for update in updates {
            let event = SessionEvent {
                v: meltemi_proto::SESSION_EVENT_VERSION,
                ts: "2026-12-24T10:00:00Z".into(),
                kind: SessionEventKind::AgentUpdate {
                    update: update.clone(),
                },
            };
            lines.push_str(&serde_json::to_string(&event).expect("an event"));
            lines.push('\n');
        }
        std::fs::write(dir.join("sess-1.jsonl"), lines).expect("a log");
        let record: SessionRecord = serde_json::from_value(serde_json::json!({
            "sessionId": "sess-1",
            "agentCommand": ["mock-agent"],
            "projectRoot": root.display().to_string(),
            "startedAt": "2026-12-24T10:00:00Z",
        }))
        .expect("a record");
        (data, record)
    }

    #[test]
    fn the_log_says_which_files_the_agent_wrote_to() {
        use serde_json::json;
        let scratch = crate::tree::tests::Scratch::new("changes-log");
        let root = scratch.repo();
        let at = |relative: &str| scratch.at(relative);
        let call = |id: &str, kind: &str, status: &str, path: &str| {
            json!({ "sessionUpdate": "tool_call", "toolCallId": id, "kind": kind,
                    "status": status, "locations": [{ "path": path }] })
        };
        let ends = |id: &str, status: &str| json!({ "sessionUpdate": "tool_call_update", "toolCallId": id, "status": status });
        let outside = std::env::temp_dir()
            .join("meltemi-changes-ut-elsewhere.toml")
            .display()
            .to_string();
        let (data, record) = logged(
            "log",
            &root,
            &[
                json!({ "sessionUpdate": "agent_message_chunk",
                        "content": { "type": "text", "text": "editing src/said.rs" } }),
                // Announced, then done: the ordinary edit.
                call("1", "edit", "pending", &at("src/a.rs")),
                ends("1", "completed"),
                // A read is not a write, however it ended.
                call("2", "read", "completed", &at("src/read.rs")),
                // Asked for and refused: announced, then failed.
                call("3", "edit", "pending", &at("src/refused.rs")),
                ends("3", "failed"),
                // Still waiting to be decided.
                call("4", "delete", "pending", &at("src/waiting.rs")),
                // A delete that ran, a move with both its ends, and the file of
                // a diff nobody listed in `locations`.
                call("5", "delete", "completed", &at("src/gone.rs")),
                json!({ "sessionUpdate": "tool_call", "toolCallId": "6", "kind": "move",
                        "status": "in_progress",
                        "rawInput": { "old_path": at("src/from.rs"), "new_path": at("src/to.rs") } }),
                json!({ "sessionUpdate": "tool_call", "toolCallId": "7", "kind": "edit",
                        "status": "completed",
                        "content": [{ "type": "diff", "path": at("docs/b.md"),
                                      "oldText": null, "newText": "b" }] }),
                // The kind arrives with the update that ends it.
                json!({ "sessionUpdate": "tool_call", "toolCallId": "8",
                        "locations": [{ "path": at("src/late.rs") }] }),
                json!({ "sessionUpdate": "tool_call_update", "toolCallId": "8",
                        "kind": "edit", "status": "completed" }),
                // The same file twice, a secret, and a file outside the folder.
                call("9", "edit", "completed", &at("src/a.rs")),
                call("10", "edit", "completed", &at(".env")),
                call("11", "edit", "completed", &outside),
                // An id used again: the second call failed, the first one ran.
                call("1", "edit", "pending", &at("src/second.rs")),
                ends("1", "failed"),
            ],
        );

        let files = touched_by_log(&data, &record);
        let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                ".env",
                outside.as_str(),
                "docs/b.md",
                "src/a.rs",
                "src/from.rs",
                "src/gone.rs",
                "src/late.rs",
                "src/to.rs",
            ],
            "what ran and wrote, once each, by path"
        );
        assert!(files.iter().all(|file| file.kind == ChangeKind::Touched
            && file.added.is_none()
            && file.removed.is_none()));
        let secrets: Vec<&str> = files
            .iter()
            .filter(|file| file.secret)
            .map(|file| file.path.as_str())
            .collect();
        assert_eq!(secrets, [".env"]);

        // A session with no log at all touched nothing anybody can name.
        let nobody = SessionRecord {
            session_id: "sess-2".into(),
            ..record
        };
        assert!(touched_by_log(&data, &nobody).is_empty());
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn what_is_sent_can_be_printed() {
        // An escape sequence, a carriage return and a bell do not reach a
        // terminal; a tab is still a tab.
        let (text, truncated) = readable(
            b"+\x1b]0;owned\x07 a\tb\r\n-plain\n",
            false,
            MOST_DIFF_BYTES,
        );
        assert_eq!(text, "+]0;owned a\tb\n-plain\n");
        assert!(!truncated);

        // Cut by the bound: it ends at the last whole line, and says so.
        let (text, truncated) = readable(b"+one\n+two\n+thr", true, MOST_DIFF_BYTES);
        assert_eq!(text, "+one\n+two\n");
        assert!(truncated);

        // Bytes that are not text grow when they are replaced, and the bound
        // holds on what leaves.
        let mut latin = Vec::new();
        for _ in 0..MOST_DIFF_BYTES / 100 {
            latin.push(b'+');
            latin.extend(std::iter::repeat_n(0xE9u8, 98));
            latin.push(b'\n');
        }
        let (text, truncated) = readable(&latin, false, MOST_DIFF_BYTES);
        assert!(text.len() <= MOST_DIFF_BYTES && text.ends_with('\n') && truncated);

        // A line longer than the bound is cut, marked, and counted as a cut.
        let long = format!("+{}\n+next\n", "x".repeat(LONGEST_DIFF_LINE + 50));
        let (text, truncated) = readable(long.as_bytes(), false, MOST_DIFF_BYTES);
        let first = text.lines().next().expect("a line");
        assert_eq!(first.chars().count(), LONGEST_DIFF_LINE + 1);
        assert!(first.ends_with('…'));
        assert!(text.ends_with("+next\n") && truncated);
    }
}
