use super::Result;
use super::mutant::{Mutant, Span};

/// A rule text the target holds: a rules file, or one clause of a policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// Stable across runs, so a later run can restore it.
    pub id: String,
    /// What the report calls it.
    pub name: String,
    pub text: String,
    /// Whether line numbers in the text mean something to the user.
    pub has_lines: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Validity {
    /// The rule compiles. `stored` is what [`Target::read`] returns once it is written.
    Valid {
        stored: String,
    },
    Invalid {
        reason: String,
    },
}

/// Where rules live. The loop only reads, checks and writes whole rule texts.
pub trait Target {
    fn rules(&self) -> Result<Vec<Rule>>;
    fn mutants(&self, rules: &[Rule]) -> Result<Vec<Mutant>>;
    fn check(&self, id: &str, text: &str) -> Result<Validity>;
    /// The current text, or `None` when the rule no longer exists.
    fn read(&self, id: &str) -> Result<Option<String>>;
    /// The text must be in force when this returns.
    fn write(&self, id: &str, text: &str) -> Result<()>;
}

/// An expression in a rule, and whether the tests ever evaluated it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Covered {
    pub span: Span,
    pub evaluated: bool,
}

/// Tells which parts of a rule the last test run evaluated.
pub trait Coverage {
    /// `None` when there is nothing to go on.
    fn expressions(&self) -> Result<Option<Vec<Covered>>>;
}
