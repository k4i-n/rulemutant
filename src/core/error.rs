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

    #[error("{location}: {message}")]
    Syntax { location: String, message: String },

    #[error("{0}")]
    Target(String),

    #[error("the tests fail on the original rules, so no result would mean anything; output: {log}")]
    BaselineFailed { log: PathBuf },

    #[error(
        "the test command replaced {rule} while it was mutated, so the tests did not see the change; \
         use a test command that does not rebuild the rules"
    )]
    Wiped { rule: String },

    #[error(
        "{rule} was edited while it was mutated and is left as it is; \
         the original is in {journal}. Put the rules right, then delete that file"
    )]
    Edited { rule: String, journal: PathBuf },

    #[error("an earlier {kind} run stopped before restoring its rules; run `rulemutant restore`")]
    Leftover { kind: String },

    #[error("another rulemutant run is using {0}")]
    Locked(PathBuf),

    #[error("interrupted; the original rules are back")]
    Interrupted,

    #[error("{cause}; restoring the rules also failed: {restore}. Run `rulemutant restore`")]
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
