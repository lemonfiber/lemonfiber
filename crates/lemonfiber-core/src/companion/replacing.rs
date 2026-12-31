//! Replacing the certificate paired phones pin: read first, and carried out on the offer
//! that reading named, given with the operator password.
//!
//! The reading names the certificate presented now in the form a phone compares, what
//! every paired phone does once it is gone, the device keys and push endpoints
//! registered, and that a browser reaching a surface over it meets a new one. The offer
//! is built over the certificate in force, so a yes given for one that has since changed
//! is refused rather than spent on another.
//!
//! A replacement is journaled before it is made and raises an operator alert once it is,
//! and nothing undoes it: every phone paired against the one it replaced is paired again
//! with the material it answers.

use std::net::IpAddr;

use serde::Serialize;

use crate::alert::{Alert, Moment, Notification};
use crate::app::admitting::operator_proven;
use crate::app::Ctx;
use crate::error::codes::pair::CERTIFICATE_MOVED;
use crate::error::{Diagnose as _, Problem, Remedy, Severity, State};
use crate::journal::{Change, Kind};
use crate::PRODUCT;

use super::{comparable, kept_in, no_certificate, paired, Pairing, CONSEQUENCE};

/// The operation the journal entry of a replacement is written under.
const OPERATION: &str = "companion-certificate";

/// What a replacement changes, as the journal and its readers name it.
pub(crate) const PINNED: &str = "the certificate paired phones pin";

/// What the operator alert of a replacement is filed under.
const CHECK: &str = "companion.certificate";

/// The part of an offer a refusal names when it has moved.
const OFFERED: [&str; 1] = ["the certificate in force"];

/// What a browser reaching a surface over the certificate meets once it is replaced.
const BROWSERS: &str = "A browser reaching this machine's web interface over this certificate \
                        meets a new one, and asks whether to trust it.";

/// What reading or answering a replacement of the certificate came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "CertificateReport")]
pub struct Replacement {
    /// Whether it was replaced. Read without an offer, it is not, and what replacing it
    /// costs is what is said.
    pub replaced: bool,
    /// The certificate a phone pins: the new one where it was replaced, the one presented
    /// now where it was not, and nothing where none is kept or what is kept cannot be
    /// read. SHA-256 over its DER encoding, in lower-case hex.
    pub fingerprint: Option<String>,
    /// That fingerprint in the short form a person compares with what a phone shows.
    pub compare: Option<String>,
    /// What replacing it means for every phone already paired.
    pub consequence: String,
    /// What replacing it means for a browser reaching a surface over it.
    pub browsers: String,
    /// The device keys standing, by name: phones that prove the operator, each of which
    /// is paired again. Nothing where they could not be read.
    pub device_keys: Option<Vec<String>>,
    /// The push endpoints registered, by name, each on a phone that is paired again.
    /// Nothing where they could not be read.
    pub push_endpoints: Option<Vec<String>>,
    /// What answering this reading carries, with the operator password, to replace it.
    /// Nothing once it was replaced.
    pub offer: Option<String>,
    /// The pairing material for the new certificate, which a phone is paired again
    /// with. Nothing until it was replaced, or where none can be made.
    pub pairing: Option<Pairing>,
    /// Why no pairing material could be made for the new certificate, where none could.
    pub unpaired: Option<String>,
    /// Whether this was a rehearsal: what would have happened, with none of it done.
    ///
    /// Said in a field of its own so that a rehearsal is never told from the real run by
    /// its wording alone.
    pub rehearsed: bool,
}

/// Read what replacing the certificate costs, or replace it where `agreement` answers
/// the offer that reading names now and the password asked for is the operator's.
///
/// A rehearsal is the reading, whatever it was given.
///
/// # Errors
///
/// A [`Problem`] where there is nowhere to keep a certificate, the password is not the
/// operator's or has been tried too often from `from`, the offer answered is not the one
/// that stands now, the journal cannot be written, or the new certificate cannot be made.
pub async fn replacing(
    ctx: &Ctx,
    agreement: Option<&str>,
    from: Option<IpAddr>,
) -> Result<Replacement, Box<Problem>> {
    let directory = kept_in(ctx)?;
    let in_force = crate::certificate::kept(ctx.seams.confined.as_ref(), directory)
        .ok()
        .flatten()
        .map(|kept| kept.fingerprint);
    let offer = offered(in_force.as_deref());
    let Some(answered) = agreement.filter(|_| !ctx.dry_run) else {
        return Ok(read(ctx, in_force, offer));
    };
    operator_proven(ctx, from).await?;
    let moved = crate::agreement::differs(answered, &offer, &OFFERED);
    if !moved.is_empty() {
        return Err(Box::new(certificate_moved(&offer)));
    }
    journalled(ctx, in_force.clone())?;
    let made = crate::certificate::replaced(ctx.seams.confined.as_ref(), directory)
        .map_err(|why| Box::new(no_certificate(&why.to_string())))?;
    told(ctx, &made.fingerprint).await;
    let (pairing, unpaired) = match paired(ctx).await {
        Ok(pairing) => (Some(pairing), None),
        Err(why) => (None, Some(why.with_why())),
    };
    Ok(Replacement {
        replaced: true,
        compare: Some(comparable(&made.fingerprint)),
        fingerprint: Some(made.fingerprint),
        offer: None,
        pairing,
        unpaired,
        ..read(ctx, None, String::new())
    })
}

/// What replacing the certificate `in_force` would cost, and the offer that answers it,
/// read without writing anything.
fn read(ctx: &Ctx, in_force: Option<String>, offer: String) -> Replacement {
    Replacement {
        replaced: false,
        compare: in_force.as_deref().map(comparable),
        fingerprint: in_force,
        consequence: CONSEQUENCE.to_owned(),
        browsers: BROWSERS.to_owned(),
        device_keys: crate::device_keys::run::standing_names(ctx),
        push_endpoints: crate::push::run::listed_for(ctx, None).ok().map(|listing| {
            listing
                .endpoints
                .into_iter()
                .map(|endpoint| endpoint.name)
                .collect()
        }),
        offer: Some(offer),
        pairing: None,
        unpaired: None,
        rehearsed: false,
    }
}

/// The offer a replacement of the certificate `in_force` is answered with: over its
/// fingerprint, or over nothing where none is kept or what is kept cannot be read.
fn offered(in_force: Option<&str>) -> String {
    crate::agreement::parted(&[&[in_force.unwrap_or_default()]])
}

/// Write the replacement of the certificate `previous` to the journal, before it is made.
fn journalled(ctx: &Ctx, previous: Option<String>) -> Result<(), Box<Problem>> {
    let paths = crate::app::targets::layout(ctx)
        .ok_or_else(|| Box::new(crate::config::store::Failure::Nowhere.problem()))?;
    let change = Change {
        at: ctx.stamp(),
        operation: OPERATION.to_owned(),
        target: PINNED.to_owned(),
        kind: Kind::Repinned { previous },
    };
    crate::app::recover::journalled(&paths.journal(), &[change])
        .map_err(|failure| Box::new(failure.problem()))
}

/// Tell the operator, now and in the record of alerts, that the certificate was replaced.
async fn told(ctx: &Ctx, fingerprint: &str) {
    crate::app::outbox::raised(
        ctx,
        Alert {
            id: Some(Alert::named(CHECK, format!("replaced-{}", ctx.stamp()))),
            check: CHECK.to_owned(),
            kind: OPERATION.to_owned(),
            notification: Notification::Problem,
            moment: Moment::Onset,
            severity: Severity::Warning,
            summary: "The certificate paired phones pin was replaced".to_owned(),
            meaning: format!(
                "{CONSEQUENCE} A phone paired from now on pins {}.",
                comparable(fingerprint)
            ),
            remedies: vec![
                Remedy::new("Pair each phone again")
                    .with_detail(format!("{PRODUCT} companion pair")),
                Remedy::new(
                    "If nobody here replaced it, change the password: whoever did knows it",
                ),
            ],
            affected: vec![CHECK.to_owned()],
            exit: None,
        },
    )
    .await;
}

/// The refusal of a yes given for a certificate that has since changed.
fn certificate_moved(offer: &str) -> Problem {
    Problem::new(
        CERTIFICATE_MOVED,
        "the certificate phones pin is not the one this replacement was read for",
        "It changed since the replacement was read, so nothing was replaced.",
        Remedy::new("Read the replacement again, and answer the offer it gives now")
            .with_detail(format!("the offer that stands now is {offer}")),
    )
    .in_state(State::Actionable)
}

#[cfg(test)]
mod tests;
