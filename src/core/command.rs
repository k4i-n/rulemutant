use std::fs::File;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process_group};

use super::{Error, Result};

const POLL: Duration = Duration::from_millis(20);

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
            if let Some(status) = child.try_wait().map_err(|source| self.error(source))? {
                if self.interrupted.load(Ordering::Relaxed) {
                    return Ok(Verdict::Interrupted);
                }
                return Ok(if status.success() {
                    Verdict::Passed
                } else {
                    Verdict::Failed
                });
            }
            if self.interrupted.load(Ordering::Relaxed) {
                return Ok(Verdict::Interrupted);
            }
            if timeout.is_some_and(|limit| started.elapsed() > limit) {
                return Ok(Verdict::TimedOut);
            }
            thread::sleep(POLL);
        }
    }
}

impl TestRunner for TestCommand {
    fn run(&self, timeout: Option<Duration>) -> Result<TestRun> {
        let started = Instant::now();
        let mut child = self.spawn()?;
        let group = Pid::from_child(&child);
        let verdict = self.wait(&mut child, timeout);
        // Also after a normal exit: a leftover child could still be using the rules. Fails when none is left.
        let _ = kill_process_group(group, Signal::KILL);
        child.wait().map_err(|source| self.error(source))?;
        Ok(TestRun {
            verdict: verdict?,
            duration: started.elapsed(),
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
