//! What the operator is told about a key: its mint, its collection, its revoke and the
//! lapse of a claim nobody collected.

use crate::alert::{Alert, Moment};
use crate::app::Ctx;
use crate::error::{Remedy, Severity};
use crate::PRODUCT;

use super::super::Record;
use super::{ALERT_KIND, CHECK};

/// What a key's alert is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Heard {
    /// It was minted.
    Minted,
    /// It was collected with its claim, from the address named where it is known.
    Collected {
        /// The address it was collected from.
        from: Option<String>,
    },
    /// It was revoked.
    Revoked,
    /// Its claim lapsed with nobody having collected it, so it was revoked.
    Lapsed,
    /// A backup put back its claim uncollected, so the restore revoked it.
    Restored,
}

/// Tell the operator, now and in the record of alerts, what became of a key.
pub(super) async fn heard(ctx: &Ctx, record: &Record, heard: Heard) {
    crate::app::outbox::raised(ctx, alert(record, &heard)).await;
}

/// The alert a key raises, naming the key and its scope.
///
/// A key is minted, collected and revoked at most once each, and a name is never minted
/// again, so which of those happened is all that tells its alerts apart.
fn alert(record: &Record, heard: &Heard) -> Alert {
    let scope = record.scope.written();
    let (summary, meaning, remedy) = match heard {
        Heard::Minted => (
            format!(
                "A key named {} was minted, with the scope {scope}",
                record.name
            ),
            format!(
                "Whoever holds it can reach {PRODUCT} as far as {scope} admits, from now until \
                 it is revoked."
            ),
            Remedy::new("If nobody meant to mint it, revoke it")
                .with_detail(format!("{PRODUCT} key revoke {}", record.name)),
        ),
        Heard::Collected { from } => (
            format!(
                "The key named {} was collected, with the scope {scope}, for {}",
                record.name,
                record.purpose.written()
            ),
            format!(
                "Whatever collected it holds the key now, from {}, as far as {scope} admits, \
                 until it is revoked.",
                from.as_deref()
                    .unwrap_or("an address that could not be told")
            ),
            Remedy::new("If nothing you meant collected it, revoke it")
                .with_detail(format!("{PRODUCT} key revoke {}", record.name)),
        ),
        Heard::Revoked => (
            format!(
                "The key named {} was revoked, with the scope {scope}",
                record.name
            ),
            "Whatever held it is refused from its next request.".to_owned(),
            Remedy::new("Mint a new key for anything that still needs one"),
        ),
        Heard::Lapsed => (
            format!(
                "The key named {} was revoked, because nothing collected it in time",
                record.name
            ),
            "Its claim stopped collecting anything, so the key never had a secret and nothing \
             holds it."
                .to_owned(),
            Remedy::new("Mint it as a claim again, and collect it within ten minutes"),
        ),
        Heard::Restored => (
            format!(
                "The key named {} was revoked, because a backup brought its claim back",
                record.name
            ),
            "The backup held it waiting to be collected, and it may have been collected since, so \
             its claim collects nothing."
                .to_owned(),
            Remedy::new("Mint a new claim for the program, where it still needs a key"),
        ),
    };
    let check = format!("{CHECK}{}", record.name);
    let happened = match heard {
        Heard::Minted => "minted",
        Heard::Collected { .. } => "collected",
        Heard::Revoked | Heard::Lapsed | Heard::Restored => "revoked",
    };
    Alert {
        id: Some(Alert::named(&check, happened)),
        check: check.clone(),
        kind: ALERT_KIND.to_owned(),
        notification: crate::alert::Notification::Problem,
        moment: Moment::Onset,
        severity: Severity::Warning,
        summary,
        meaning,
        remedies: vec![remedy],
        affected: vec![check],
        exit: None,
    }
}
