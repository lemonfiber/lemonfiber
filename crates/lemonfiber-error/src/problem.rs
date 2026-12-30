//! One shape for everything that goes wrong.
//!
//! What happened, what it means and what to do are struct fields rather than a
//! convention, so a problem that explains nothing cannot be constructed. The
//! wording lives here because all three surfaces must say the same thing;
//! colour, wrapping and placement are the surface's business.

use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize};

use crate::codes::Declared;

/// A stable identifier for a kind of problem.
///
/// Stability is the whole point: an operator who searches for a code should find
/// the same answer a year later. Every code is declared in the error crate's `codes`
/// module, and a code is never recycled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, schemars::JsonSchema)]
pub struct Code(&'static str);

impl Code {
    /// A code as the registry declares it.
    pub(crate) const fn declared(id: &'static str) -> Self {
        Self(id)
    }

    /// A code no problem lemonfiber raises carries, for a test that needs one.
    ///
    /// Present only in a build with the `testing` feature, which the workspace's
    /// crates take as a development dependency, so a code declared anywhere but
    /// [`crate::codes`] does not build.
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub const fn new(id: &'static str) -> Self {
        Self(id)
    }

    /// The code as it is shown, logged and searched for.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }

    /// How the code is declared, with everything published about it.
    #[must_use]
    pub fn declaration(self) -> Option<Declared> {
        crate::codes::declared(self)
    }

    /// The HTTP status a surface answering requests says a problem carrying this code
    /// with: the one it is declared with.
    #[must_use]
    pub fn status(self) -> u16 {
        self.declaration()
            .map_or(UNDECLARED_STATUS, Declared::status)
    }
}

impl std::fmt::Display for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

/// How much a problem matters.
///
/// Four levels, deliberately. More would not be applied consistently, and
/// inconsistent severity is worse than coarse severity.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "ProblemSeverity")]
pub enum Severity {
    /// Informational; nothing is required.
    Advisory,
    /// Degraded or risky, still working.
    Warning,
    /// Something is broken.
    Error,
    /// Consequences outside the machine, or data at risk.
    Critical,
}

/// Where a problem stands with respect to being fixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "ProblemState")]
pub enum State {
    /// A remedy is available here.
    Actionable,
    /// The operator must act, somewhere else.
    Guided,
    /// lemonfiber can fix this itself.
    Remediable,
    /// No known remedy; escalation is offered instead.
    Unknown,
    /// Acknowledged, and not re-shown until it recurs.
    Suppressed,
}

impl State {
    /// Whether a finding in this state is something lemonfiber could put right itself.
    ///
    /// The classification the operator sees is the one the problem already carries: a check
    /// says what kind of trouble it found when it raises it, and a second vocabulary invented
    /// here would be a second thing to keep in step with the first.
    #[must_use]
    pub const fn mendable(self) -> bool {
        matches!(self, Self::Remediable)
    }
}

/// One thing the operator can do about a problem.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Remedy {
    /// The action, phrased as something to do rather than something to know.
    pub action: String,
    /// Where to look, when that helps.
    pub detail: Option<String>,
}

impl Remedy {
    /// A remedy the operator can act on.
    #[must_use]
    pub fn new(action: impl Into<String>) -> Self {
        Self {
            action: action.into(),
            detail: None,
        }
    }

    /// Point the remedy at a command, a path or a log, with any credential in it withheld.
    #[must_use]
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(crate::withheld::withheld_text(&detail.into()));
        self
    }
}

impl From<&str> for Remedy {
    fn from(action: &str) -> Self {
        Self::new(action)
    }
}

impl From<&String> for Remedy {
    fn from(action: &String) -> Self {
        Self::new(action.as_str())
    }
}

/// The escalation offered when nothing better is known.
///
/// Admitting ignorance costs the operator a support bundle. Confident wrong
/// guidance costs them an afternoon, and costs us the trust that made them
/// believe the guidance in the first place.
fn escalation() -> Remedy {
    Remedy::new("Send a diagnostic bundle so this can be investigated")
        .with_detail("lemonfiber support")
}

/// Something that went wrong, in the form an operator can act on.
#[derive(Debug, Clone, PartialEq, Eq, schemars::JsonSchema)]
pub struct Problem {
    /// The stable identifier for this kind of problem.
    pub code: Code,
    /// How much it matters.
    pub severity: Severity,
    /// Where it stands with respect to being fixed.
    pub state: State,
    /// What happened, in one plain sentence.
    pub summary: String,
    /// What it means for the operator.
    pub meaning: String,
    /// What to do, most likely first.
    pub remedies: Vec<Remedy>,
    /// The underlying technical detail, available but never leading.
    pub detail: Option<String>,
    /// The problem that produced this one, where several share a root.
    pub cause: Option<Box<Problem>>,
    /// Every step a run declares, with what each came to, where the problem ended a run
    /// of steps part-way; absent from every other problem.
    ///
    /// Data beside the detail rather than in it, so a client reads what changed
    /// somewhere going back cannot reach without parsing a sentence written for a person.
    #[schemars(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Stepped>,
    /// How many whole seconds to wait before asking again, where the refusal says.
    #[schemars(default, skip_serializing_if = "Option::is_none")]
    pub retry_after: Option<u64>,
    /// The argument that was refused, spelled as the request spells it, where one was.
    #[schemars(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// The lines of a service it quotes, which only the operator is handed.
    #[schemars(skip)]
    lines: Vec<String>,
}

/// Written out as the operator is told it: the detail, and after it every line it quotes.
impl Serialize for Problem {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let beside = usize::from(!self.steps.is_empty())
            + usize::from(self.retry_after.is_some())
            + usize::from(self.field.is_some());
        let mut said = serializer.serialize_struct("Problem", 8 + beside)?;
        said.serialize_field("code", &self.code)?;
        said.serialize_field("severity", &self.severity)?;
        said.serialize_field("state", &self.state)?;
        said.serialize_field("summary", &self.summary)?;
        said.serialize_field("meaning", &self.meaning)?;
        said.serialize_field("remedies", &self.remedies)?;
        said.serialize_field("detail", &self.detail_to_the_operator())?;
        said.serialize_field("cause", &self.cause)?;
        if !self.steps.is_empty() {
            said.serialize_field("steps", &self.steps)?;
        }
        if let Some(left) = &self.retry_after {
            said.serialize_field("retry_after", left)?;
        }
        if let Some(field) = &self.field {
            said.serialize_field("field", field)?;
        }
        said.end()
    }
}

/// What one step of a run that stopped part-way came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ProblemStep")]
pub struct Stepped {
    /// The recipe the step belongs to.
    pub recipe: String,
    /// The step's id within it.
    pub step: String,
    /// What it came to.
    pub came: Came,
    /// Whether it reached somewhere other than the plugin's own services, which going
    /// back cannot undo.
    pub landed: bool,
}

/// What one step of a recipe came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "StepCame")]
pub enum Came {
    /// It was answered with what it should be, and took what it captures.
    Answered,
    /// Its guard did not hold, so it was not made.
    Skipped,
    /// An earlier step did not come to what it should, so this one was not made.
    NotReached,
    /// Nothing answered it.
    Unreachable,
    /// It was not sent: its host stands for an address not out on the internet, or
    /// could not be resolved.
    Refused,
    /// It was not sent: a value it carries may not go where it was going.
    Withheld,
    /// It was not sent: the operator refused its host, or one a step it depends on calls,
    /// so nothing was asked.
    Declined,
    /// It was answered with something other than what it expects.
    Unexpected,
    /// Its answer held nothing where a capture reads.
    Uncaptured,
    /// Its answer was larger than any answer a recipe reads.
    Oversized,
}

impl Problem {
    /// A problem with a known remedy.
    ///
    /// A remedy is required rather than optional because an error without one is
    /// a dead end, and "I'll add the remedy later" is how a model like this
    /// erodes one message at a time.
    ///
    /// Its severity is the one its code is declared with, so what a problem says
    /// and what the registry publishes about its code cannot differ.
    #[must_use]
    pub fn new(
        code: Code,
        summary: impl Into<String>,
        meaning: impl Into<String>,
        remedy: Remedy,
    ) -> Self {
        Self {
            code,
            severity: code
                .declaration()
                .map_or(Severity::Error, Declared::severity),
            state: State::Actionable,
            summary: summary.into(),
            meaning: meaning.into(),
            remedies: vec![remedy],
            detail: None,
            cause: None,
            steps: Vec::new(),
            retry_after: code.declaration().and_then(Declared::retry_after),
            lines: Vec::new(),
            field: None,
        }
    }

    /// A problem under `code`, meaning and remedied as the registry declares it.
    #[must_use]
    pub fn declared(code: Code, summary: impl Into<String>) -> Self {
        let declared = code.declaration();
        Self::new(
            code,
            summary,
            declared.map_or("", Declared::meaning),
            Remedy::new(declared.map_or("", Declared::remedy)),
        )
    }

    /// A problem lemonfiber does not know how to fix.
    ///
    /// Constructing this is the honest path when no remedy is known, and it
    /// still carries somewhere to go, so the four parts hold.
    #[must_use]
    pub fn unknown(code: Code, summary: impl Into<String>, meaning: impl Into<String>) -> Self {
        Self {
            state: State::Unknown,
            ..Self::new(code, summary, meaning, escalation())
        }
    }

    /// Offer a further remedy, less likely than those already listed.
    #[must_use]
    pub fn or_try(mut self, remedy: Remedy) -> Self {
        self.remedies.push(remedy);
        self
    }

    /// Record where this problem stands, when it is not simply actionable.
    #[must_use]
    pub const fn in_state(mut self, state: State) -> Self {
        self.state = state;
        self
    }

    /// Carry what every step of a run that stopped part-way came to.
    #[must_use]
    pub fn with_steps(mut self, steps: Vec<Stepped>) -> Self {
        self.steps = steps;
        self
    }

    /// Attach the underlying technical detail, with any credential in it withheld.
    ///
    /// Detail is where a service's own words are quoted verbatim, and a service that
    /// echoes its configuration back in an error message is an ordinary thing rather
    /// than an exotic one. So the withholding happens here rather than at each of the
    /// dozens of call sites: a rule you have to remember at every one of them is a
    /// rule that holds until somebody is in a hurry.
    #[must_use]
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(crate::withheld::withheld_text(&detail.into()));
        self
    }

    /// `reason` beneath the detail it carries, and every line `reason` quotes apart from it.
    #[must_use]
    pub fn beneath(self, reason: &crate::Reason) -> Self {
        let said: Vec<String> = self.detail.iter().cloned().chain([reason.why()]).collect();
        self.with_detail(said.join("; ")).quoting(reason.lines())
    }

    /// Quote `lines` a service wrote, after any already quoted, with any credential in them
    /// withheld.
    #[must_use]
    pub fn quoting(mut self, lines: impl IntoIterator<Item = String>) -> Self {
        self.lines.extend(
            lines
                .into_iter()
                .map(|line| crate::withheld::withheld_text(&line)),
        );
        self
    }

    /// The detail, and after it every line it quotes: what only the operator is told.
    #[must_use]
    pub fn detail_to_the_operator(&self) -> Option<String> {
        let said: Vec<&str> = self
            .detail
            .iter()
            .chain(&self.lines)
            .map(String::as_str)
            .collect();
        (!said.is_empty()).then(|| said.join("\n"))
    }

    /// The problem as a key that is no member's is answered with it: without the lines a
    /// service wrote, which only the operator is handed.
    #[must_use]
    pub fn for_a_key(&self) -> Self {
        Self {
            lines: Vec::new(),
            cause: self.cause.as_ref().map(|cause| Box::new(cause.for_a_key())),
            ..self.clone()
        }
    }

    /// Say that asking again is refused for `left`, in whole seconds and never less than one.
    #[must_use]
    pub fn waiting(mut self, left: std::time::Duration) -> Self {
        self.retry_after = Some(left.as_secs().max(1));
        self
    }

    /// Name the argument that was refused, spelled as the request spells it.
    #[must_use]
    pub fn about(mut self, field: impl Into<String>) -> Self {
        self.field = Some(field.into());
        self
    }

    /// Attribute this problem to a root cause.
    #[must_use]
    pub fn caused_by(mut self, cause: Self) -> Self {
        self.cause = Some(Box::new(cause));
        self
    }

    /// The HTTP status a surface answering requests says this problem with: the one
    /// its code is declared with.
    #[must_use]
    pub fn status(&self) -> u16 {
        self.code.status()
    }
}

/// The status of a problem whose code no family declares, which only a test builds.
const UNDECLARED_STATUS: u16 = 500;

/// A problem's schema, written out rather than referred to.
///
/// A tagged variant that carries a problem writes the problem's fields beside
/// its tag, so the schema for that variant has to describe them in the same
/// object. Referring to `Problem` there leaves `$ref` as a sibling of
/// `properties`, and readers disagree about that shape: draft-07 discards the
/// siblings, 2020-12 composes them, and the generators reading this contract
/// split the same way — one keeps the tag and loses the diagnosis, the other
/// loses the tag. Written out, there is only one object to read.
pub fn problem_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
    <Problem as schemars::JsonSchema>::json_schema(generator)
}

/// Turns a typed error into the problem an operator sees.
///
/// Every error type in this crate implements it, which is what keeps the error
/// model from being something each subsystem reinvents.
pub trait Diagnose {
    /// The operator-facing form of this error.
    fn problem(&self) -> Problem;
}

/// The same problem, however many times it happened.
///
/// Twenty services failing to start for one reason is one thing wrong, and a screen
/// listing it twenty times reads as twenty — which is both harder to act on and
/// frightening in a way the situation does not warrant. So identical problems are
/// folded, and the count is kept rather than discarded: "this happened twelve times"
/// is information, and losing it would be the opposite mistake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repeated {
    /// The problem itself, as it was first reported.
    pub problem: Problem,
    /// How many times it happened. Always at least one.
    pub times: usize,
}

impl Repeated {
    /// Whether this happened more than once.
    #[must_use]
    pub(crate) const fn is_repeated(&self) -> bool {
        self.times > 1
    }

    /// How to say the count, or nothing where there is nothing to say — one
    /// occurrence is just the problem, and "1 time" reads as a bug in the product.
    #[must_use]
    pub fn said(&self) -> Option<String> {
        self.is_repeated()
            .then(|| format!("this happened {} times", self.times))
    }
}

/// Fold identical problems into one apiece, keeping the count and the order they
/// were first seen.
///
/// Identity is the code and the summary together: the same code with a different
/// summary is the same *kind* of problem about two different things — two root
/// folders, two services — and folding those would report one and hide the other.
#[must_use]
pub fn folded(problems: Vec<Problem>) -> Vec<Repeated> {
    let mut order: Vec<(Code, String)> = Vec::new();
    let mut seen: std::collections::HashMap<(Code, String), Repeated> =
        std::collections::HashMap::new();
    for problem in problems {
        let key = (problem.code, problem.summary.clone());
        if let Some(already) = seen.get_mut(&key) {
            already.times += 1;
        } else {
            order.push(key.clone());
            seen.insert(key, Repeated { problem, times: 1 });
        }
    }
    order
        .into_iter()
        .filter_map(|key| seen.remove(&key))
        .collect()
}

#[cfg(test)]
mod tests;
