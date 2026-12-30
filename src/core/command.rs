use std::fs::File;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process_group};

use super::{Error, Result};

const POLL: Duration = Duration::from_millis(20);

/// Time for a wrapper to stop what it started elsewhere, such as a container.
const GRACE: Duration = Duration::from_secs(3);
const KILL_LIMIT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Passed,
    Failed,
    TimedOut,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TestRun {
    pub verdict: Verdict,
    pub duration: Duration,
}

pub trait TestRunner {
    fn run(&self, timeout: Option<Duration>) -> Result<TestRun>;
}

/// Runs the user's test command in its own process group, so that stopping it also stops what it started.
pub struct TestCommand {
    pub program: String,
    pub args: Vec<String>,
    /// Holds the output of the latest run.
    pub log: PathBuf,
    pub interrupted: Arc<AtomicBool>,
}

impl TestCommand {
    fn spawn(&self) -> Result<Child> {
        let log = File::create(&self.log).map_err(|e| Error::file("create", &self.log, e))?;
        let log_err = log.try_clone().map_err(|e| Error::file("open", &self.log, e))?;
        Command::new(&self.program)
            .args(&self.args)
            .stdin(Stdio::null())
            .stdout(log)
            .stderr(log_err)
            .process_group(0)
            .spawn()
            .map_err(|source| self.error(source))
    }

    fn error(&self, source: std::io::Error) -> Error {
        Error::Command {
            command: self.program.clone(),
            source,
        }
    }

    fn wait(&self, child: &mut Child, timeout: Option<Duration>) -> Result<Verdict> {
        let started = Instant::now();
        loop {
            let status = self.status(child)?;
            if self.interrupted.load(Ordering::Relaxed) {
                return Ok(Verdict::Interrupted);
            }
            if let Some(status) = status {
                return match status.signal() {
                    Some(signal) => Err(Error::Killed { signal }),
                    None if status.success() => Ok(Verdict::Passed),
                    None => Ok(Verdict::Failed),
                };
            }
            if timeout.is_some_and(|limit| started.elapsed() > limit) {
                return Ok(Verdict::TimedOut);
            }
            thread::sleep(POLL);
        }
    }

    fn status(&self, child: &mut Child) -> Result<Option<ExitStatus>> {
        child.try_wait().map_err(|source| self.error(source))
    }

    fn stopped_within(&self, child: &mut Child, limit: Duration) -> Result<bool> {
        let started = Instant::now();
        while self.status(child)?.is_none() {
            if started.elapsed() > limit {
                return Ok(false);
            }
            thread::sleep(POLL);
        }
        Ok(true)
    }

    /// Signals fail when nothing is left to signal, or when the command runs as another user.
    fn stop(&self, child: &mut Child) -> Result<()> {
        let group = Pid::from_child(child);
        if self.status(child)?.is_none() {
            let _ = kill_process_group(group, Signal::TERM);
            self.stopped_within(child, GRACE)?;
        }
        // Also after a normal exit: a leftover child could still be using the rules.
        let _ = kill_process_group(group, Signal::KILL);
        if self.stopped_within(child, KILL_LIMIT)? {
            Ok(())
        } else {
            Err(Error::Unstoppable)
        }
    }
}

impl TestRunner for TestCommand {
    fn run(&self, timeout: Option<Duration>) -> Result<TestRun> {
        let started = Instant::now();
        let mut child = self.spawn()?;
        let verdict = self.wait(&mut child, timeout);
        let duration = started.elapsed();
        self.stop(&mut child)?;
        Ok(TestRun {
            verdict: verdict?,
            duration,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(script: &str, dir: &tempfile::TempDir) -> TestCommand {
        TestCommand {
            program: "sh".into(),
            args: vec!["-c".into(), script.into()],
            log: dir.path().join("log"),
            interrupted: Arc::default(),
        }
    }

    #[test]
    fn exit_code_decides_the_verdict_and_output_is_logged() {
        let dir = tempfile::tempdir().unwrap();
        let passing = shell("echo out; echo err >&2", &dir);
        assert_eq!(passing.run(None).unwrap().verdict, Verdict::Passed);
        assert_eq!(std::fs::read_to_string(&passing.log).unwrap(), "out\nerr\n");
        let failing = shell("exit 3", &dir);
        assert_eq!(failing.run(None).unwrap().verdict, Verdict::Failed);
    }

    #[test]
    fn timeout_kills_the_whole_group() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("marker");
        let command = shell(&format!("(sleep 1; touch {}) & wait", marker.display()), &dir);
        let run = command.run(Some(Duration::from_millis(100))).unwrap();
        assert_eq!(run.verdict, Verdict::TimedOut);
        thread::sleep(Duration::from_millis(1200));
        assert!(!marker.exists());
    }

    #[test]
    fn a_stopped_command_may_clean_up_first() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("marker");
        let script = format!("trap 'touch {}; exit 1' TERM; sleep 30 & wait", marker.display());
        let run = shell(&script, &dir)
            .run(Some(Duration::from_millis(300)))
            .unwrap();
        assert_eq!(run.verdict, Verdict::TimedOut);
        assert!(marker.exists());
    }

    #[test]
    fn a_command_that_ignores_the_first_signal_is_killed() {
        let dir = tempfile::tempdir().unwrap();
        let command = shell("trap '' TERM; while :; do sleep 0.1; done", &dir);
        let run = command.run(Some(Duration::from_millis(100))).unwrap();
        assert_eq!(run.verdict, Verdict::TimedOut);
    }

    #[test]
    fn death_by_a_signal_is_not_a_failed_test() {
        let dir = tempfile::tempdir().unwrap();
        let result = shell("kill -KILL $$", &dir).run(None);
        assert!(matches!(result, Err(Error::Killed { signal: 9 })));
    }

    #[test]
    fn interrupt_stops_the_command() {
        let dir = tempfile::tempdir().unwrap();
        let command = shell("sleep 30", &dir);
        command.interrupted.store(true, Ordering::Relaxed);
        assert_eq!(command.run(None).unwrap().verdict, Verdict::Interrupted);
    }

    #[test]
    fn unknown_program_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let mut command = shell("", &dir);
        command.program = "rulemutant-no-such-program".into();
        assert!(matches!(command.run(None), Err(Error::Command { .. })));
    }
}
