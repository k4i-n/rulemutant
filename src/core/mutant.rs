use std::ops::Range;

use serde::Serialize;

/// Byte range in a rule's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub fn range(self) -> Range<usize> {
        self.start..self.end
    }

    pub fn of(self, text: &str) -> &str {
        &text[self.range()]
    }

    pub fn contains(self, other: Span) -> bool {
        self.start <= other.start && other.end <= self.end
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub span: Span,
    pub replacement: String,
}

impl Edit {
    pub fn apply(&self, text: &str) -> String {
        let mut edited = text.to_owned();
        edited.replace_range(self.span.range(), &self.replacement);
        edited
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Operator {
    DropCondition,
    DropAlternative,
    FlipComparison,
    AlwaysTrue,
    AlwaysFalse,
    RemoveNot,
    WidenAccess,
}

impl Operator {
    pub const ALL: [Operator; 7] = [
        Operator::DropCondition,
        Operator::DropAlternative,
        Operator::FlipComparison,
        Operator::AlwaysTrue,
        Operator::AlwaysFalse,
        Operator::RemoveNot,
        Operator::WidenAccess,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Operator::DropCondition => "drop-condition",
            Operator::DropAlternative => "drop-alternative",
            Operator::FlipComparison => "flip-comparison",
            Operator::AlwaysTrue => "always-true",
            Operator::AlwaysFalse => "always-false",
            Operator::RemoveNot => "remove-not",
            Operator::WidenAccess => "widen-access",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|operator| operator.name() == name)
    }
}

/// What a mutation does to access. Ordered by risk, highest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Effect {
    Opens,
    Changes,
    Closes,
}

impl Effect {
    #[must_use]
    pub fn negated(self) -> Self {
        match self {
            Effect::Opens => Effect::Closes,
            Effect::Changes => Effect::Changes,
            Effect::Closes => Effect::Opens,
        }
    }
}

/// One change to one rule text, as a language module proposes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mutation {
    pub operator: Operator,
    pub effect: Effect,
    pub edit: Edit,
    /// The expression the change is about.
    pub subject: Span,
    /// The reason given for not trying this change.
    pub ignored: Option<String>,
}

/// A mutation of a named rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mutant {
    pub rule: String,
    pub mutation: Mutation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Caught,
    Missed,
    /// Missed, and so is every other change to the same condition.
    NotTested,
    TimedOut,
    Invalid,
    Ignored,
}

impl Outcome {
    pub const ALL: [Outcome; 6] = [
        Outcome::Caught,
        Outcome::Missed,
        Outcome::NotTested,
        Outcome::TimedOut,
        Outcome::Invalid,
        Outcome::Ignored,
    ];

    pub fn is_gap(self) -> bool {
        matches!(self, Outcome::Missed | Outcome::NotTested | Outcome::TimedOut)
    }

    pub fn label(self) -> &'static str {
        match self {
            Outcome::Caught => "caught",
            Outcome::Missed => "missed",
            Outcome::NotTested => "not tested",
            Outcome::TimedOut => "timed out",
            Outcome::Invalid => "invalid",
            Outcome::Ignored => "ignored",
        }
    }
}
