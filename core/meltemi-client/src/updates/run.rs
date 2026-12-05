// SPDX-License-Identifier: Apache-2.0

//! A helper program run with a deadline: `curl`, `gh`, `tar`, `npm`,
//! `meltemi --version`.
//!
//! Its output is drained on its own threads while the deadline runs, so a
//! program that writes a lot (npm does) can never fill a pipe and wait forever
//! on a reader that is waiting on it. A program that outlives its budget is
//! killed: the updater never waits without a bound, the same rule as `doctor`.

use std::io::Read;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// What a program said.
#[derive(Debug, Clone)]
pub struct Said {
    pub status: ExitStatus,
    pub stdout: String,
    pub stderr: String,
}

impl Said {
    /// The last non-empty line of stderr, else of stdout: what to quote when it
    /// failed.
    #[must_use]
    pub fn last_line(&self) -> String {
        [&self.stderr, &self.stdout]
            .iter()
            .find_map(|text| {
                text.lines()
                    .map(str::trim)
                    .rfind(|line| !line.is_empty())
                    .map(str::to_string)
            })
            .unwrap_or_default()
    }
}

/// Why a program could not be run to its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    /// There is no such program.
    Missing,
    /// It did not finish within its budget and was ended.
    TimedOut(Duration),
    /// It could not be started, or its output could not be read.
    Failed(String),
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => write!(f, "it is not installed"),
            Self::TimedOut(budget) => write!(f, "no answer within {}s", budget.as_secs()),
            Self::Failed(why) => write!(f, "{why}"),
        }
    }
}

/// Runs `program` with `args` and no stdin, and waits at most `budget`.
///
/// # Errors
///
/// [`RunError`] when it is missing, cannot start or does not finish in time. A
/// program that finishes with a non-zero status is NOT an error here: the
/// caller reads [`Said::status`].
pub fn bounded(program: &Path, args: &[&str], budget: Duration) -> Result<Said, RunError> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: an update from the desktop must not flash a console.
        command.creation_flags(0x0800_0000);
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(RunError::Missing);
        }
        Err(error) => return Err(RunError::Failed(error.to_string())),
    };
    let drain = |stream: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut text = Vec::new();
            if let Some(mut stream) = stream {
                let _ = stream.read_to_end(&mut text);
            }
            String::from_utf8_lossy(&text).into_owned()
        })
    };
    let stdout = drain(
        child
            .stdout
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
    );
    let stderr = drain(
        child
            .stderr
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
    );
    let deadline = Instant::now() + budget;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(RunError::TimedOut(budget));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(error) => return Err(RunError::Failed(error.to_string())),
        }
    };
    let stdout = stdout.join().unwrap_or_default();
    let stderr = stderr.join().unwrap_or_default();
    Ok(Said {
        status,
        stdout,
        stderr,
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn a_missing_program_is_missing() {
        let nowhere = PathBuf::from("meltemi-no-such-program-for-the-updater");
        assert_eq!(
            bounded(&nowhere, &[], Duration::from_secs(2)).unwrap_err(),
            RunError::Missing
        );
    }

    #[test]
    fn its_output_and_status_are_kept() {
        let (program, args): (&str, &[&str]) = if cfg!(windows) {
            ("cmd", &["/C", "echo said & echo oops 1>&2 & exit 3"])
        } else {
            ("sh", &["-c", "echo said; echo oops >&2; exit 3"])
        };
        let said = bounded(Path::new(program), args, Duration::from_secs(10)).unwrap();
        assert_eq!(said.status.code(), Some(3));
        assert!(said.stdout.contains("said"));
        assert_eq!(said.last_line(), "oops");
    }

    #[test]
    fn a_program_that_outlives_its_budget_is_ended() {
        let (program, args): (&str, &[&str]) = if cfg!(windows) {
            (
                "powershell",
                &["-NoProfile", "-Command", "Start-Sleep -Seconds 30"],
            )
        } else {
            ("sh", &["-c", "sleep 30"])
        };
        let started = Instant::now();
        let error = bounded(Path::new(program), args, Duration::from_millis(1500)).unwrap_err();
        assert_eq!(error, RunError::TimedOut(Duration::from_millis(1500)));
        assert!(started.elapsed() < Duration::from_secs(20));
    }
}
