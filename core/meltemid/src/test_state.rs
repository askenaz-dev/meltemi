// SPDX-License-Identifier: Apache-2.0

//! Where a test daemon keeps its data (pruebas-sin-restos).
//!
//! A test that opens a daemon has to find nothing in it. The process id alone
//! does not promise that: the system gives the same number to another process
//! later, and that one would open what the first left behind — sessions that
//! ended hours ago, listed as the project's.
//!
//! So each process takes a folder nobody has used, once. Two daemons of one test
//! under the same tag still share their state, which is how a restart is tested.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The folder of the system's temporary one where test state is kept.
const PARENT: &str = "meltemid-state";

/// How long what a test left is kept, for whoever wants to look at a failure.
const KEPT: Duration = Duration::from_secs(24 * 60 * 60);

/// Where the state of the test daemon `tag` lives in this process: its `data`
/// and its `config`. A test that prepares either before opening the daemon asks
/// here, because the place cannot be worked out.
#[must_use]
pub fn base(tag: &str) -> PathBuf {
    static HOME: OnceLock<PathBuf> = OnceLock::new();
    HOME.get_or_init(|| {
        let parent = std::env::temp_dir().join(PARENT);
        sweep(&parent, KEPT);
        unused(&parent, std::process::id())
    })
    .join(tag)
}

/// Creates a folder for the process `pid` that no earlier one can have used,
/// whatever number it had.
fn unused(parent: &Path, pid: u32) -> PathBuf {
    std::fs::create_dir_all(parent).expect("the folder of the test state");
    loop {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let home = parent.join(format!("{pid}-{now:x}"));
        match std::fs::create_dir(&home) {
            Ok(()) => return home,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => panic!(
                "no folder for the test state at {}: {error}",
                home.display()
            ),
        }
    }
}

/// Removes what earlier runs left longer ago than `older_than`. Best effort: a
/// test never fails because of what another one left.
fn sweep(parent: &Path, older_than: Duration) {
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let aged = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|touched| touched.elapsed().ok())
            .is_some_and(|age| age >= older_than);
        if aged {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of this test's own, so that it sweeps nobody else's.
    fn parent(tag: &str) -> PathBuf {
        base("test-state").join(tag)
    }

    #[test]
    fn a_process_with_a_number_somebody_had_finds_nothing() {
        let parent = parent("reused");
        let earlier = unused(&parent, 41);
        std::fs::create_dir_all(earlier.join("watch/data")).expect("a state");
        std::fs::write(earlier.join("watch/data/session.jsonl"), "{}").expect("a session");

        let later = unused(&parent, 41);
        assert_ne!(later, earlier);
        assert_eq!(
            std::fs::read_dir(&later).expect("its folder").count(),
            0,
            "what the earlier one left is not there"
        );
        assert!(earlier.join("watch/data/session.jsonl").exists());
    }

    #[test]
    fn one_process_keeps_its_state_between_two_daemons() {
        // How a test restarts a daemon: the same tag, twice.
        let first = base("restart");
        std::fs::create_dir_all(&first).expect("a state");
        std::fs::write(first.join("kept"), "x").expect("something to find");
        assert!(base("restart").join("kept").exists());
        assert_ne!(base("other"), first);
    }

    #[test]
    fn what_was_left_goes_after_a_day_and_not_before() {
        let parent = parent("sweep");
        let left = unused(&parent, 7);
        std::fs::write(left.join("log"), "x").expect("something in it");
        sweep(&parent, KEPT);
        assert!(left.exists(), "somebody may want to look at a failure");
        sweep(&parent, Duration::ZERO);
        assert!(!left.exists());
        // Nothing to sweep is not a failure.
        sweep(&parent.join("nowhere"), KEPT);
    }
}
