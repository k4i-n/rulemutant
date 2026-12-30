use serde::{Deserialize, Serialize};

use super::Result;
use super::mutant::Mutant;

/// A rule text the target holds: a rules file, or one clause of a policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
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

/// One change to one rule, with what it takes to undo it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub rule: String,
    pub original: String,
    pub mutated: String,
}

/// Where rules live. A target keeps a record of the change it holds, in a place that any later run on
/// the same rules finds, whatever folder it starts in. Only one run at a time holds a target.
pub trait Target {
    fn rules(&self) -> Result<Vec<Rule>>;
    fn mutants(&self, rules: &[Rule]) -> Result<Vec<Mutant>>;
    fn check(&self, id: &str, text: &str) -> Result<Validity>;
    /// The current text, or `None` when the rule no longer exists.
    fn read(&self, id: &str) -> Result<Option<String>>;
    /// Records the change, then writes `text`, which reads back as `change.mutated`. In force when this returns.
    /// Fails with [`Error::Changed`](super::Error::Changed), and changes nothing, when the rule is not the original.
    fn apply(&self, change: &Change, text: &str) -> Result<()>;
    /// Undoes the change and drops its record, also when the record is already lost. Safe to call twice.
    /// Fails with [`Error::Changed`](super::Error::Changed) when others replaced the rule and there is nothing to undo.
    /// Returns how the rule reads now: it can differ in form from the original, but not in meaning.
    fn restore(&self, change: &Change) -> Result<String>;
    /// Undoes what a killed run left. Returns the rules it put back.
    fn recover(&self) -> Result<Vec<String>>;
}
