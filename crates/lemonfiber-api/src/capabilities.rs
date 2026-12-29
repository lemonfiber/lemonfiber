//! What this stack can do, as the credential that asked may do it.
//!
//! A client on a phone can be older or newer than the stack it talks to, so it reads
//! what the stack can do rather than deducing it from a version. Each capability is
//! named by the path the surface serves its request at, and the set is generated from
//! the lists the surface routes by: a request the surface gains is a capability it
//! declares, and one it does not have is absent.
//!
//! **Decided where every request is decided.** Whether this credential may have a
//! request is [`may`]'s answer for the command that request reaches, the one a
//! request itself meets, so there is no second permission model here. A request is
//! named by every argument any request could carry, which reaches its command
//! without carrying anything out: nothing here dispatches.
//!
//! **Absent is an operation the filler does not declare.** A request whose command asks an
//! operation its contract gained after its first minor is listed only where the service
//! asked for it declares a minor reaching that operation.
//!
//! **Unconfigured is a setting that is off.** A request the core refuses until a
//! setting this machine has switched off is turned back on is the stack's to offer
//! once it is, and is said to be so rather than missing or forbidden. So is an action this
//! machine is not set up for, whichever part is missing: what it is, is the operator's to
//! read elsewhere.

use std::collections::BTreeMap;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use lemonfiber_core::app::standing::{StackStanding, BROWSER_PUSH};
use lemonfiber_core::app::{Command, Ctx};
use lemonfiber_core::keys::Scope as KeyScope;
use lemonfiber_core::model::kind::CAPABILITIES as ANSWERED_UNDER;
use lemonfiber_core::model::Envelope;
use serde::Serialize;

use crate::actions::{reached, Arguments, ACTION};
use crate::admission::Caller;
use crate::entitled::{may, Door, Permitted};
use crate::read::enveloped;
use crate::read::published::{Ruled, BESIDE};
use crate::read::table::{self, Wanted};
use crate::router::Serving;
use crate::routing::Serves;
use crate::serve::operator_only;

mod stalled;

/// Where what this stack can do is read.
pub const CAPABILITIES: &str = "/api/capabilities";

/// What one capability comes to for the credential that asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "CapabilityState")]
pub enum Standing {
    /// This stack can do it, and this credential may.
    Available,
    /// The stack has it, and this machine is not set up for it: a setting is switched off,
    /// or something it needs is missing.
    Unconfigured,
    /// The stack has it, and this credential may not ask for it.
    Unpermitted,
}

/// Whose credential asked, as a client is told it.
///
/// Said rather than left to be inferred from which requests are permitted: a client
/// guessing a member from a missing read would guess wrong the day that read moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "CredentialScope")]
pub enum Scope {
    /// The operator: the password's session, or the token printed at this machine.
    Operator,
    /// A key that reads and acts on nothing.
    Read,
    /// A key that reads, and calls the actions the contract publishes for a key.
    Act,
    /// A household member: their own session, or a key scoped to them.
    Member,
}

impl Scope {
    /// The scope of `caller`.
    #[must_use]
    pub const fn of(caller: &Caller) -> Self {
        match caller {
            Caller::Machine | Caller::Operator => Self::Operator,
            Caller::Member(_) => Self::Member,
            Caller::Key(keyed) => match keyed.scope {
                KeyScope::Read => Self::Read,
                KeyScope::Act => Self::Act,
                KeyScope::Member { .. } => Self::Member,
            },
        }
    }
}

/// Every capability this stack has, by the path its request is served at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "Capabilities")]
pub struct Capabilities {
    /// The stack's own identifier, the one pairing material carries, to every credential
    /// alike: what tells two credentials apart from two stacks. Never the address or the
    /// certificate, which re-pairing exists to change. Absent only where this machine
    /// has nowhere to keep one.
    pub stack: Option<String>,
    /// Whose credential asked.
    pub scope: Scope,
    /// What each comes to for the credential that asked. A request this stack does
    /// not have is absent rather than listed as anything.
    pub capabilities: BTreeMap<String, Standing>,
    /// Each of a household member's own acts not working right now because a service it
    /// needs carries a mark, told in the household's words; absent to every other
    /// credential, and while no mark stalls an act this member may do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stalled: Vec<stalled::Stalled>,
}

/// The route the capabilities are read at.
#[must_use]
pub fn routes() -> Serves<Serving> {
    Serves::new().get(
        CAPABILITIES,
        |State(serving): State<Serving>, caller: Caller| async move {
            answered(&serving.ctx, &caller).await
        },
        &[ANSWERED_UNDER],
    )
}

/// The capabilities, in the envelope every read answers with.
async fn answered(ctx: &Ctx, caller: &Caller) -> Response {
    let standing = crate::standing::weighed(ctx).await;
    let said = Envelope::new(ANSWERED_UNDER, &declared(&standing, caller)).to_json();
    enveloped(StatusCode::OK, said)
}

/// What this stack can do as `standing` says it stands, as `caller` may do it.
#[must_use]
pub fn declared(standing: &StackStanding, caller: &Caller) -> Capabilities {
    let actions = crate::actions::OFFERED.iter().map(|action| {
        (
            served_at(action),
            Door::Acting,
            reached(action, Arguments::naming_everything()).ok(),
        )
    });
    let reads = table::OFFERED.iter().map(|read| {
        (
            (*read).to_owned(),
            Door::Reading,
            table::named(read, Wanted::naming_everything()).ok(),
        )
    });
    let mut capabilities: BTreeMap<String, Standing> = actions
        .chain(reads)
        .filter_map(|(path, door, command)| {
            let command = command.filter(|command| reaches(standing, command))?;
            Some((path, offered(standing, caller, door, command)))
        })
        .collect();
    for unready in &standing.unready {
        let action = served_at(unready.action.action());
        if let Some(offered @ Standing::Available) = capabilities.get_mut(&action) {
            *offered = Standing::Unconfigured;
        }
    }
    let beside: Vec<(String, Standing)> = BESIDE
        .iter()
        .filter_map(|(read, ruled)| {
            let standing = match ruled {
                Ruled::AllButAMember => Some(match operator_only(caller) {
                    Some(_) => Standing::Unpermitted,
                    None => Standing::Available,
                }),
                Ruled::As(table_read) => capabilities.get(*table_read).copied(),
            };
            standing.map(|standing| ((*read).to_owned(), standing))
        })
        .collect();
    capabilities.extend(beside);
    capabilities.extend(
        crate::revoking::permitted(caller)
            .into_iter()
            .map(|(path, permitted)| {
                let standing = if permitted {
                    Standing::Available
                } else {
                    Standing::Unpermitted
                };
                (path.to_owned(), standing)
            }),
    );
    capabilities.insert(
        crate::push_endpoints::PUSH_KEY.to_owned(),
        waking(standing, caller),
    );
    let scope = Scope::of(caller);
    Capabilities {
        stack: standing.stack.clone(),
        scope,
        stalled: if scope == Scope::Member {
            stalled::stalled(&standing.stalled, &capabilities)
        } else {
            Vec::new()
        },
        capabilities,
    }
}

/// What subscribing a browser to be woken comes to for `caller`: a member may only while
/// this stack wakes browsers.
fn waking(standing: &StackStanding, caller: &Caller) -> Standing {
    match crate::push_endpoints::owner(caller) {
        Err(_) => Standing::Unpermitted,
        Ok(Some(_)) if is_off(standing, BROWSER_PUSH) => Standing::Unconfigured,
        Ok(_) => Standing::Available,
    }
}

/// Whether `setting` is off, as `standing` says.
fn is_off(standing: &StackStanding, setting: &str) -> bool {
    standing.switched_off.iter().any(|off| off == setting)
}

/// The path the action named `action` is served at.
pub(crate) fn served_at(action: &str) -> String {
    ACTION.replace("{action}", action)
}

/// Whether the service asked for the operation `command` asks that its contract gained
/// after its first minor declares a minor reaching it, as `standing` says; a command
/// asking no such operation always does.
fn reaches(standing: &StackStanding, command: &Command) -> bool {
    command
        .needed_operation()
        .is_none_or(|needed| standing.reaches.contains(&needed.named()))
}

/// What one request comes to for `caller`: what [`may`] answers for its command at the
/// door it arrives at, and whether a setting it needs is off as `standing` says.
fn offered(standing: &StackStanding, caller: &Caller, door: Door, command: Command) -> Standing {
    match may(caller, door, command) {
        Permitted::Nothing | Permitted::NotForAKey(_) => Standing::Unpermitted,
        Permitted::This(command) => match command
            .needed_setting()
            .filter(|setting| is_off(standing, setting))
        {
            Some(_) => Standing::Unconfigured,
            None => Standing::Available,
        },
    }
}

#[cfg(test)]
mod tests;
