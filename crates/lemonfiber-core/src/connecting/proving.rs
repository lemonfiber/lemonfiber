//! Proving the operator's own server before anything is changed for it: read from this
//! computer, from inside the stack and at the address the household opens, and found to be
//! one server, of a release it is connected at, at an address nothing secret would cross
//! another machine's network to in the clear.
//!
//! Each read asks the one path its manifest names, with no header, cookie or credential,
//! follows no redirect, and is held to a time and a size. One that cannot be made is a
//! refusal naming which of the three it was, never a pass on the other two.

use std::net::IpAddr;
use std::time::Duration;

use lemonfiber_manifest::container::{Own, Taken, ToldAt};

use super::address::Address;
use super::refusing::{refused, Unproven, Untold};
use super::stating::{stated, Stated};
use crate::app::Ctx;
use crate::error::Problem;
use crate::line::asking::{asked, Answered, Reached};
use crate::ports::http::{Fetched, Method, Request};

/// The most time one read may take.
pub(crate) const WITHIN: Duration = Duration::from_secs(10);

/// The most of an answer that is read, in bytes.
pub(crate) const MOST: usize = 64 * 1024;

/// The first status of a redirect, and the first past the last.
const REDIRECTS: std::ops::Range<u16> = 300..400;

/// The header a redirect says where it points in.
const LOCATION: &str = "location";

/// Where the server is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    /// This computer, at the address the operator gave.
    Here,
    /// A container, at that same address.
    Inside,
    /// This computer, at the address the household opens.
    Household,
}

/// What the operator gave to be proved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Given {
    /// The address of their server.
    pub(crate) address: Address,
    /// The address the household opens it at, where that is another.
    pub(crate) household: Option<Address>,
    /// The SHA-256 of the server's certificate the operator agreed to, where they did.
    pub(crate) certificate: Option<String>,
}

/// A server that was proved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Proved {
    /// What it says of itself.
    pub(crate) stated: Stated,
    /// The address of this machine it was reached at, where it is on this machine.
    pub(crate) this_machine: Option<IpAddr>,
}

/// Prove the server at what the operator `given`, as `own` says it is told and which
/// releases it is connected at.
///
/// # Errors
///
/// Why it is not proved, which leaves everything as it was.
pub(crate) async fn proved(ctx: &Ctx, own: &Own, given: &Given) -> Result<Proved, Box<Problem>> {
    judged(ctx, own, given)
        .await
        .map_err(|why| Box::new(refused(&why, given, own)))
}

/// What [`proved`] answers, its refusal not yet in words.
async fn judged(ctx: &Ctx, own: &Own, given: &Given) -> Result<Proved, Unproven> {
    let told = &own.told_at;
    let held = given.certificate.as_deref();
    let (stated, reached) = inside(ctx, &given.address, held, told).await?;
    let here = read(ctx, Place::Here, &given.address, held, told).await?;
    if here.id != stated.id {
        return Err(Unproven::Another(Place::Here));
    }
    if let Some(household) = given
        .household
        .as_ref()
        .filter(|one| **one != given.address)
    {
        let opened = read(ctx, Place::Household, household, None, told).await?;
        if opened.id != stated.id {
            return Err(Unproven::Another(Place::Household));
        }
    }
    match own.takes(&stated.version) {
        Taken::Yes => {}
        Taken::Older => return Err(Unproven::Older(stated)),
        Taken::Unproven => return Err(Unproven::OfNoMajor(stated)),
    }
    let this_machine = (!ctx.settings.docker.is_remote()).then_some(reached.address);
    let this_machine = match this_machine {
        Some(address) if ctx.seams.interfaces.held().await.contains(&address) => Some(address),
        _ => None,
    };
    if !given.address.encrypted() && this_machine.is_none() {
        return Err(Unproven::Unencrypted(stated));
    }
    Ok(Proved {
        stated,
        this_machine,
    })
}

/// What the server at `address` says of itself read from inside a container, and where that
/// container reached it.
async fn inside(
    ctx: &Ctx,
    address: &Address,
    held: Option<&str>,
    told: &ToldAt,
) -> Result<(Stated, Reached), Unproven> {
    let answered = asked(ctx, address.as_str(), held, &told.path)
        .await
        .map_err(|why| Unproven::Unread(Place::Inside, Untold::Unreached(why)))?;
    match answered {
        Answered::Untrusted { sha256 } => Err(Unproven::Certificate(sha256)),
        Answered::Unset { setting } => Err(Unproven::Unset(setting)),
        Answered::Told {
            reached,
            status,
            location,
            body,
        } => told_by(status, location.as_deref(), Some(body.as_bytes()), told)
            .map(|stated| (stated, reached))
            .map_err(|why| Unproven::Unread(Place::Inside, why)),
    }
}

/// What the server at `address` says of itself read from this computer.
async fn read(
    ctx: &Ctx,
    from: Place,
    address: &Address,
    held: Option<&str>,
    told: &ToldAt,
) -> Result<Stated, Unproven> {
    let request = Request {
        method: Method::Get,
        url: address.beneath(&told.path),
        headers: Vec::new(),
        body: None,
        pinned: None,
        deadline: Some(WITHIN),
    };
    let fetched: Fetched = ctx
        .seams
        .http
        .fetch_apart(&request, held, MOST)
        .await
        .map_err(|why| Unproven::Unread(from, Untold::Unreached(why.reason)))?;
    told_by(
        fetched.status,
        fetched.header(LOCATION),
        fetched.bytes.as_deref(),
        told,
    )
    .map_err(|why| Unproven::Unread(from, why))
}

/// What an answer of `status` says of the server: `location` where it says it points, and
/// `body` its whole body, or nothing where that was larger than is read.
fn told_by(
    status: u16,
    location: Option<&str>,
    body: Option<&[u8]>,
    told: &ToldAt,
) -> Result<Stated, Untold> {
    if REDIRECTS.contains(&status) {
        return Err(Untold::Redirected(location.map(str::to_owned)));
    }
    if !(200..300).contains(&status) {
        return Err(Untold::Status(status));
    }
    let body = body.ok_or(Untold::TooLarge)?;
    stated(body, told).map_err(Untold::Without)
}

#[cfg(test)]
mod tests;
