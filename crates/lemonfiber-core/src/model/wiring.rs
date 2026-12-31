//! What reaches what in this stack, and what changing one of those links costs.
//!
//! One of the report families the machine-readable contract is made of; they live in
//! separate files and are re-exported as one, so `crate::model::X` reads the same as it
//! always did.
//!
//! The listing is the answer to a question nothing could be asked before: *what does
//! this stack wire to what, and would anything else do?* Every service declared what
//! it could do and nothing said what asked, so the answer lived in an ordering edge, a
//! Compose variable and a service id in this crate's own source — three statements of
//! one fact, none of which said what the link was for.
//!
//! The substitution is the other half. Choosing which service fills a capability is
//! the change, and what it would cost is worked out and reported before it is made,
//! because every answer here is only worth having in advance.

use serde::Serialize;

use crate::wiring::{Substitution, Unfilled, Wired};

/// What this stack wires to what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct WiringReport {
    /// Every link, in the order the stack declares them.
    pub wired: Vec<Wired>,
    /// Every capability something asks for and nothing fills, naming what asked.
    ///
    /// Repeated out of the links above rather than left to be found among them: a
    /// stack with one unfilled ask among twenty working ones is a stack whose one
    /// problem is a line in a list, and a consumer that had to notice it would be
    /// the reason nobody did.
    pub unfilled: Vec<Unfilled>,
}

/// What substituting one service for another would come to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct SubstitutionReport {
    /// The change itself, and what it would leave with nothing filling it.
    pub substitution: Substitution,
    /// Whether it was written, or only worked out.
    ///
    /// A run that only says what it would do writes nothing and reports the same
    /// answer, so the two are told apart here rather than by the caller remembering
    /// which flags it passed.
    pub applied: bool,
    /// What this reading names itself, so a choice answering it can say which reading
    /// it answered.
    ///
    /// Named part by part — the choice itself, what fills the capability now, what asks
    /// for it, and what the change would leave unfilled — so a choice refused because the
    /// wiring moved is told which of those moved.
    pub agreement: String,
    /// Whether this was a rehearsal: what would have happened, with none of it done.
    ///
    /// Said in a field of its own so that a rehearsal is never told from the real run by
    /// its wording alone.
    pub rehearsed: bool,
    /// The operator's overlay and every service it changes, where there is one: merged
    /// over the project this choice would write, and held to nothing lemonfiber vets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unvetted: Option<crate::model::Unvetted>,
    /// Each stopped part the change starts whose container is created again first, because a
    /// network of the project it was on is gone or was made anew, or on a reading would be:
    /// what it keeps in its volumes stays.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub created_again: Vec<super::CreatedAgain>,
    /// Each other running service the change stops and starts again, or on a reading would: one
    /// whose entry or network it moves, and one inside the network of such a service.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub restarts: Vec<String>,
    /// Each part the change was to stop or start and could not, and each service it
    /// brought up that did not become healthy or answer, with why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unran: Vec<Unran>,
    /// What the service chosen is without until something else is run, and what to run.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub noted: Vec<String>,
    /// Each step after the act that did not come through, with why and what to do about it. The
    /// act held and is not undone for it. Absent where every such step came through, where the
    /// act owed none, and on a rehearsal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsettled: Vec<super::Unsettled>,
    /// What is said of each monitor the outside watcher lost to the act, its history with it,
    /// or would lose on a reading, or why it kept one back. Absent where it lost none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watched: Option<String>,
    /// Each of lemonfiber's own guards this act moved onto its plugin after its own
    /// change, or on a reading would move, for good and with no yes of its own; one it
    /// could not move stays on offer and says why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guards: Vec<crate::update::run::Moved>,
    /// Every grant to a third-party plugin of the credential of a service the change passes
    /// over, ended by it or on a reading that it would end; each says the plugin may still
    /// hold the credential.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ended: Vec<crate::credential::Ended>,
    /// What the choice means for inviting and for who signs in now, where the household
    /// would watch from a media server that holds none of the accounts lemonfiber makes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signing_in: Option<String>,
}

/// A part a substitution was to stop or start and could not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "SubstitutionUnran")]
pub struct Unran {
    /// The part's service.
    pub service: String,
    /// Why it was not.
    pub because: crate::error::Reason,
}
