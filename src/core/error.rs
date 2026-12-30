use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{action} {path}: {source}")]
    File {
        action: &'static str,
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("start test command `{command}`: {source}")]
    Command { command: String, source: std::io::Error },

    #[error("the test command was killed by signal {signal}, which says nothing about the rules")]
    Killed { signal: i32 },

    #[error("the test command does not stop when killed; stop it yourself")]
    Unstoppable,

    #[error("{location}: {message}")]
    Syntax { location: String, message: String },

    #[error("{0}")]
    Target(String),

    #[error("the tests fail on the original rules, so no result would mean anything; output: {log}")]
    BaselineFailed { log: PathBuf },

    #[error("the tests do not finish within {seconds} s on the original rules; raise --timeout")]
    BaselineTimedOut { seconds: u64 },

    #[error(
        "the tests passed on the original rules at the start, but not at the end, so `caught` proves nothing; \
         make them clean up what an earlier run left; output: {log}"
    )]
    NotRepeatable { log: PathBuf },

    #[error("no change gave a result: {summary}")]
    NothingTested { summary: String },

    #[error("{rule} changed since the run started; run again")]
    Changed { rule: String },

    #[error(
        "{rule} was replaced while it was mutated, so the tests did not see the change; \
         do not edit it during a run, and use a test command that does not rebuild the rules"
    )]
    Wiped { rule: String },

    #[error(
        "{rule} was edited while it was mutated and is left as it is; the original is in {record}. \
         Put the rule right, then {clear}"
    )]
    Edited {
        rule: String,
        record: String,
        clear: String,
    },

    #[error("another rulemutant run is using {0}")]
    Locked(String),

    /// On its own it means that the rules are back.
    #[error("interrupted")]
    Interrupted,

    #[error(
        "{rule} IS STILL CHANGED: {cause}. Put that right, then run `{command}`; the original is in {record}"
    )]
    StillChanged {
        rule: String,
        cause: Box<Error>,
        command: String,
        record: String,
    },

    #[error("{rule} is back, but the emulator may still have the changed rules: {cause}")]
    NotInForce { rule: String, cause: Box<Error> },

    #[error("{cause}. {restore}")]
    RestoreFailed { cause: Box<Error>, restore: Box<Error> },
}

impl Error {
    pub fn file(action: &'static str, path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::File {
            action,
            path: path.into(),
            source,
        }
    }
}
