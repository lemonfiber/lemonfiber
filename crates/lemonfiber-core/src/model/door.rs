//! What the front-door surfaces answer with.
//!
//! One of the report families the machine-readable contract is made of; they live in
//! separate files and are re-exported as one, so `crate::model::X` reads the same as it
//! always did.

use serde::Serialize;

use crate::door::{Address, Chosen, Facing, Reaches};

/// Where the household's one front door stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "FrontDoorStanding")]
pub enum Standing {
    /// The door is the request surface, and it is running.
    Established,
    /// This stack has no request surface, so the library is the door — there is
    /// nothing here to ask for.
    LibraryOnly,
    /// There is a door and it is not answering.
    ///
    /// The service's own state. What fixes it is starting the service.
    Unreachable,
    /// There is a door, it is answering, and nothing here can say where another
    /// device would reach it.
    ///
    /// The other way a door is unreachable, and a different thing to do about it:
    /// the service is fine and the way to it is what is missing. Told apart from
    /// [`Standing::Unreachable`] because the two are fixed at opposite ends — one
    /// by starting a service, the other by giving this machine an address the
    /// household's devices can use — and a household member who cannot arrive
    /// needs to know which of the two they are looking at before they start
    /// blaming their own device.
    Stranded,
    /// There is a door, and it stays closed to the household until lemonfiber holds it.
    ///
    /// Whoever signed in to it first would become its owner, so no way there is handed out
    /// before a seed has made it the household's.
    Unopened,
    /// Nothing at all is published to the household: an operator-only configuration.
    #[serde(rename = "none")]
    Absent,
}

/// A service the household can reach that is not the front door, and why it is not.
///
/// Carried rather than left out, because the decision is the useful part: an operator
/// who can see that the index over every service was considered and refused has been
/// told something, where one shown a single name has only been given an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "FrontDoorBeside")]
pub struct Beside {
    /// The service, by the name it shows itself under, or for a household member by what
    /// it is to them.
    pub service: String,
    /// What it is to the household.
    pub facing: Facing,
    /// Why it is not somewhere to begin, or for a household member what it is to them.
    pub because: String,
    /// The address to hand somebody for this service, read from this machine at the
    /// moment of asking rather than remembered.
    ///
    /// **Carried because not-the-door is not nowhere.** A household member wanting to
    /// watch something, or to ask for something, wants the service that faces them —
    /// and which of the two happens to be the front door is an operator's
    /// arrangement, not an answer to their question. Without this a surface can hand
    /// them only whichever one the door turned out to be, and say nothing at all
    /// about the other.
    ///
    /// Absent where the stack declares no port for it, for the reason the door's own
    /// address is absent then: an address with no port on it is one a browser answers
    /// with a refusal, and the manifest is where a port is declared.
    pub address: Option<Address>,
    /// Whether the address answers from where the asking came from.
    pub reaches: Reaches,
    /// Why there is no address, where there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unaddressed: Option<String>,
}

/// The household's one front door: which service it is, where it stands, and what
/// else they can reach that is not it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct FrontDoorReport {
    /// Where the front door stands.
    pub standing: Standing,
    /// How this came to be the door: worked out from what the stack declares, named
    /// by the operator, or named by them and refused.
    ///
    /// Carried as a state rather than left to the sentence beneath it, for the reason
    /// the standing is: an operator whose setting was refused reads the sentence, and
    /// a browser, a script or a dashboard reads this.
    ///
    /// Absent for a household member.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chosen: Option<Chosen>,
    /// The service the household begins at, by the name it shows itself under, or for a
    /// household member by what it is to them. Absent where this stack publishes nothing
    /// they could begin at.
    pub service: Option<String>,
    /// The address to hand them, read from this machine at the moment of asking
    /// rather than remembered. Absent where there is no door, and where there is
    /// one on a machine that will say neither what it is called nor where it is.
    pub address: Option<Address>,
    /// Whether the address answers from where the asking came from.
    pub reaches: Reaches,
    /// Why there is no address, where there is a door and none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unaddressed: Option<String>,
    /// What that service is to them. Absent for the same reason.
    pub facing: Option<Facing>,
    /// What this comes to, in the words an operator would say it in, or a household
    /// member's for one — including, where there is no door, that there is none.
    pub meaning: String,
    /// Everything else the household can reach, and why none of it is the door.
    pub beside: Vec<Beside>,
}
