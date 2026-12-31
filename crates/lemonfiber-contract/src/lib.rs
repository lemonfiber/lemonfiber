//! What the core asks of whatever fills a capability, and how an adapter answers.
//!
//! A capability's contract is the ports the core calls for it, spoken over HTTP to an
//! adapter a plugin ships beside what it runs. Each capability is declared once, with the
//! crate's `contract!` macro, as the port methods it carries. From that one declaration
//! come the wire types each call crosses as, a client that implements every one of those
//! ports by asking an adapter, a dispatcher an adapter serves them through, and the
//! descriptors the published documents are generated from. So the core, an adapter and the
//! documents cannot disagree about a call: there is one place it is written.
//!
//! **Every answer is a stranger's.** An adapter is a plugin's code in a container of its
//! own. What it answers is decoded against the operation's types and nothing else: an
//! unknown field, a wrong type, a status the contract does not declare, a body past the
//! bound or an answer past the deadline is refused and never read ([`client`]).

pub mod adapter;
mod ahead;
pub mod asked;
pub mod capabilities;
pub mod carrying;
pub mod client;
pub mod conformance;
mod dated;
mod declare;
pub mod documents;
pub mod instants;
pub mod offering;
pub mod released;
mod schema;

use std::future::Future;
use std::pin::Pin;

use declare::contract;
pub mod wire;
mod worded;

pub use adapter::Served;
pub use client::{Bounds, Contracted};
pub use lemonfiber_ports::service::Failure;
pub use offering::{Named, Offered, Offers, Reasoned, Spoken};
pub use wire::Refusal;
pub use worded::{held_at, Handed, Unwithheld, Withholding, EACH};

/// The path every operation sits under: `/lemonfiber/<capability>/v<major>/<operation>`.
#[must_use]
pub fn path(capability: &str, major: u32, operation: &str) -> String {
    format!("/lemonfiber/{capability}/v{major}/{operation}")
}

/// A contract as a service names it: `capability@major`.
#[must_use]
pub fn spoken(capability: &str, major: u32) -> String {
    format!("{capability}@{major}")
}

/// A contract as a service names it up to a minor: `capability@major.minor`.
#[must_use]
pub fn spoken_at(capability: &str, major: u32, minor: u32) -> String {
    format!("{}.{minor}", spoken(capability, major))
}

/// The capability a contract named `capability@major` is of.
#[must_use]
pub fn capability_of(spoken: &str) -> Option<&str> {
    spoken.split_once('@').map(|(capability, _)| capability)
}

/// A contract as a service names it, read: its capability, its major, and the minor it
/// declares, `0` where it names none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Declared<'a> {
    /// The capability, as the vocabulary names it.
    pub capability: &'a str,
    /// The contract's major.
    pub major: u32,
    /// The minor it answers up to.
    pub minor: u32,
}

/// `spoken` read as `capability@major` or `capability@major.minor`; none where it is
/// neither.
#[must_use]
pub fn declared(spoken: &str) -> Option<Declared<'_>> {
    let number = |digits: &str| {
        (!digits.is_empty()
            && digits.bytes().all(|digit| digit.is_ascii_digit())
            && (digits == "0" || !digits.starts_with('0')))
        .then(|| digits.parse::<u32>().ok())
        .flatten()
    };
    let (capability, version) = spoken.split_once('@')?;
    let (major, minor) = match version.split_once('.') {
        Some((major, minor)) => (number(major)?, number(minor)?),
        None => (number(version)?, 0),
    };
    (!capability.is_empty()).then_some(Declared {
        capability,
        major,
        minor,
    })
}

/// The minor `speaks` declares for `capability` at `major`, `0` where it names the
/// contract without one; none where it does not name the contract.
#[must_use]
pub fn declared_minor(speaks: &[String], capability: &str, major: u32) -> Option<u32> {
    speaks
        .iter()
        .filter_map(|spoken| declared(spoken))
        .find(|one| one.capability == capability && one.major == major)
        .map(|one| one.minor)
}

/// Whether `speaks` names `capability` at `major`, at whatever minor.
#[must_use]
pub fn speaks(speaks: &[String], capability: &str, major: u32) -> bool {
    declared_minor(speaks, capability, major).is_some()
}

/// An answer read as one operation's, by a client asked it: what the core makes of it.
type Reading = for<'c> fn(
    &'c Contracted,
    &'static str,
    u32,
    &'static str,
    Bounds,
) -> Pin<Box<dyn Future<Output = Result<(), Failure>> + Send + 'c>>;

/// The case of one media type an operation bound to a kind of media is asked for.
#[derive(Debug, Clone)]
pub struct MediaCase {
    /// The media type.
    pub media_type: &'static str,
    /// What its conformance case posts instead of the operation's own case.
    pub asks: serde_json::Value,
    /// The minor of its major its case was added at, `0` where it came with the operation.
    pub since: u32,
}

/// One case of an operation beyond its own, asked in its place after every other case of its
/// contract, and answered: a refusal proves it only where the operation is not offered.
#[derive(Debug, Clone)]
pub struct Step {
    /// The case's name.
    pub case: &'static str,
    /// The operation it asks.
    pub operation: &'static str,
    /// What it posts, its placeholders still to be filled.
    pub asks: serde_json::Value,
    /// The minor of its major it was added at.
    pub since: u32,
    /// What its answer holds, where it is held to more than its operation's answer is.
    pub shows: Option<Shows>,
}

/// What the answer to a [`Step`] holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shows {
    /// Where in the answer, as a JSON pointer.
    pub pointer: &'static str,
    /// What is there.
    pub value: serde_json::Value,
    /// The earlier step that brings it about: where that one is not offered, nothing is.
    pub once: &'static str,
}

/// One operation of one capability's contract: what it is called, and the shapes of what
/// is asked and what is answered.
#[derive(Debug, Clone)]
pub struct Operation {
    /// The capability it belongs to, as the vocabulary names it.
    pub capability: &'static str,
    /// The contract's major.
    pub major: u32,
    /// Its name, which is the port method's.
    pub name: &'static str,
    /// The schema of what is asked.
    pub asked: schemars::Schema,
    /// The schema of what is answered.
    pub answered: schemars::Schema,
    /// What its answer is held to.
    pub bounds: Bounds,
    /// Each place its answer holds a secret, as a JSON pointer in which `*` is each of a list,
    /// `""` where the whole answer is one.
    pub secret: &'static [&'static str],
    /// What its conformance case posts, its placeholders still to be filled.
    pub asks: serde_json::Value,
    /// For an operation bound to a kind of media, what its case for each media type posts
    /// instead, by media type; none for every other operation.
    pub filed: Vec<MediaCase>,
    /// Whether its own case is asked beside those of [`Operation::filed`], of every
    /// adapter whatever its upstream files.
    pub unfiled_too: bool,
    /// Whether it may answer that what it applied is in force once the upstream restarts.
    pub restarts: bool,
    /// The statuses its conformance case is to be refused with, where what the case asks
    /// is something the operation must refuse; nothing where the case is to be answered.
    pub refused: Option<&'static [u16]>,
    /// The minor of its major it was added at, `0` for those the major was published with.
    pub since: u32,
    /// How its answer is read.
    reads: Reading,
}

impl Operation {
    /// Whether its own case is asked: where it is bound to no kind of media, or its own
    /// case is asked beside those of each.
    #[must_use]
    pub fn asks_its_own_case(&self) -> bool {
        self.filed.is_empty() || self.unfiled_too
    }

    /// The operation `name` of `capability`'s major, asked as `A` and answered as `R`.
    #[must_use]
    pub fn new<A, R>(capability: &'static str, major: u32, name: &'static str) -> Self
    where
        A: schemars::JsonSchema,
        R: schemars::JsonSchema + serde::de::DeserializeOwned + Send + 'static,
    {
        Self {
            capability,
            major,
            name,
            asked: marked_for(capability, schemars::schema_for!(A)),
            answered: marked_for(capability, schemars::schema_for!(R)),
            bounds: Bounds::STANDARD,
            secret: &[],
            asks: serde_json::Value::Null,
            filed: Vec::new(),
            unfiled_too: false,
            restarts: lemonfiber_ports::service::may_restart::<R>(),
            refused: None,
            since: 0,
            reads: read_as::<R>,
        }
    }

    /// The same operation, its conformance case posting `asks`.
    #[must_use]
    pub fn asking<A: serde::Serialize>(mut self, asks: &A) -> Self {
        self.asks = serde_json::to_value(asks).unwrap_or_default();
        self
    }

    /// What `client` answers this operation comes to, read as the core reads it: the
    /// answer's status, size and shape held to the contract.
    ///
    /// # Errors
    ///
    /// As [`Contracted::about`].
    pub async fn judged(&self, client: &Contracted) -> Result<(), Failure> {
        (self.reads)(client, self.capability, self.major, self.name, self.bounds).await
    }

    /// The same operation, its answer bounded at `largest` bytes.
    #[must_use]
    pub const fn within(mut self, largest: usize) -> Self {
        self.bounds.largest = largest;
        self
    }

    /// The same operation, its answer awaited for `deadline`.
    #[must_use]
    pub const fn awaited(mut self, deadline: std::time::Duration) -> Self {
        self.bounds.deadline = deadline;
        self
    }

    /// The same operation, its answer holding a credential at each pointer of `secret`.
    #[must_use]
    pub const fn holding(mut self, secret: &'static [&'static str]) -> Self {
        self.secret = secret;
        self
    }

    /// The same operation, its conformance case to be refused with one of `refused`
    /// where any is named.
    #[must_use]
    pub const fn refusing(mut self, refused: Option<&'static [u16]>) -> Self {
        self.refused = refused;
        self
    }

    /// The same operation, added to its major at the minor `since`.
    #[must_use]
    pub const fn added_at(mut self, since: u32) -> Self {
        self.since = since;
        self
    }

    /// Where it is asked.
    #[must_use]
    pub fn path(&self) -> String {
        path(self.capability, self.major, self.name)
    }
}

/// Ask `client` one operation and read its answer as `R`, keeping nothing of it.
fn read_as<'c, R: serde::de::DeserializeOwned + Send + 'static>(
    client: &'c Contracted,
    capability: &'static str,
    major: u32,
    name: &'static str,
    bounds: Bounds,
) -> Pin<Box<dyn Future<Output = Result<(), Failure>> + Send + 'c>> {
    Box::pin(async move {
        client
            .call::<(), R>(
                &client::Call {
                    capability,
                    major,
                    operation: name,
                    since: 0,
                    bounds,
                    described: &serde_json::Value::Null,
                    secret: &[],
                },
                &(),
            )
            .await
            .map(drop)
    })
}

/// One capability's contract: its name, its major and its operations.
#[derive(Debug, Clone)]
pub struct Capability {
    /// The capability, as the vocabulary names it.
    pub name: &'static str,
    /// The major this build speaks.
    pub major: u32,
    /// Every operation, in the order they are declared.
    pub operations: Vec<Operation>,
    /// Each case asked in its place after every other, in the order they are asked.
    pub steps: Vec<Step>,
    /// Each kind of thing a filler of it holds that lemonfiber does not seed.
    pub holds: &'static [Held],
}

impl Capability {
    /// The highest minor any of its operations, any case of one, or any field of what one
    /// is asked or answers was added at.
    #[must_use]
    pub fn highest_minor(&self) -> u32 {
        self.operations
            .iter()
            .flat_map(|operation| {
                std::iter::once(operation.since)
                    .chain(operation.filed.iter().map(|case| case.since))
                    .chain(dated::minors(operation.asked.as_value()))
                    .chain(dated::minors(operation.answered.as_value()))
            })
            .chain(self.steps.iter().map(|step| step.since))
            .max()
            .unwrap_or(0)
    }
}

/// `schema` as `capability` publishes it: a field more than one contract carries is marked with
/// the minor `capability` gained it at.
fn marked_for(capability: &str, schema: schemars::Schema) -> schemars::Schema {
    let mut value = serde_json::Value::from(schema);
    dated::mark(capability, &mut value);
    schemars::Schema::try_from(value).unwrap_or_default()
}

/// One kind of thing a filler of a contract holds that lemonfiber does not seed, and
/// whether the contract carries it from one filler to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Held {
    /// Its stable id.
    pub kind: &'static str,
    /// The words a rehearsal names it in.
    pub said: &'static str,
    /// Whether an operation of the contract carries it from one filler to another.
    pub carried: bool,
}

impl Held {
    /// A kind a filler holds and the contract carries to no other filler.
    #[must_use]
    pub const fn kept(kind: &'static str, said: &'static str) -> Self {
        Self {
            kind,
            said,
            carried: false,
        }
    }

    /// A kind a filler holds and an operation of the contract carries to another filler.
    #[must_use]
    pub const fn carried(kind: &'static str, said: &'static str) -> Self {
        Self {
            kind,
            said,
            carried: true,
        }
    }
}

#[cfg(test)]
mod tests;
