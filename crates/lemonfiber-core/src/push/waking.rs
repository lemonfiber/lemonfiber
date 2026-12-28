//! Waking the phones that asked to be woken: each one owed a message for each alert, sent
//! apart from every other phone's, each carrying an id its phone confirms it by.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Mutex};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;

use super::run::{said_as, waiting_at, GONE, HELD_FOR, MOST_OWED, WAITED_FOR};
use super::{sealing, vapid, Kept, Record, Said, Saying};
use crate::alert::{Alert, Named, Outside};
use crate::app::Ctx;
use crate::model::DeliveryOutcome;
use crate::notify::standing::{self, Goes};
use crate::ports::http::{Method, Request};

/// The deliveries under way, one to an endpoint, each apart from whatever reads the stack
/// and from every other endpoint's, so one that hangs delays nothing but itself.
#[derive(Debug, Clone, Default)]
pub struct Waking {
    /// The name of each endpoint a delivery is under way to.
    delivering: Arc<Mutex<BTreeSet<String>>>,
}

impl Waking {
    /// Owe every endpoint one message for each alert in `alerts` none has been owed, and
    /// start delivering to each endpoint owed any. Waits on no endpoint.
    pub fn owing(&self, ctx: &Arc<Ctx>, alerts: &[Alert]) {
        let Some(path) = waiting_at(ctx) else {
            return;
        };
        let browsers = crate::settings::browser_push(ctx);
        let services = Named::every(ctx);
        let mut owing = Vec::new();
        let written = crate::settings::kept::changed(&path, &mut |kept: &mut Kept| {
            let mut carried = BTreeSet::new();
            let fresh: Vec<Saying> = alerts
                .iter()
                .filter_map(|alert| said_as(alert).map(|said| (said, alert)))
                .filter(|(said, _)| carried.insert(said.clone()))
                .filter(|(said, _)| kept.told.as_ref().is_some_and(|told| !told.contains(said)))
                .map(|(_, alert)| saying(alert, &services))
                .collect();
            kept.told = Some(carried.into_iter().collect());
            for one in kept.endpoints.iter_mut().filter(|one| one.owner.is_none()) {
                owed(one, &fresh, browsers);
            }
            owing = kept
                .endpoints
                .iter()
                .filter(|one| !one.owing.is_empty())
                .map(|one| one.name.clone())
                .collect();
            Ok(())
        });
        for name in owing.into_iter().filter(|_| written.is_ok()) {
            self.delivering_to(ctx, &path, name);
        }
    }

    /// Deliver what `name` is owed, unless a delivery to it is already under way.
    ///
    /// One that has just found nothing owed can miss what is owed a moment later, and the
    /// next reading starts another for it.
    fn delivering_to(&self, ctx: &Arc<Ctx>, path: &Path, name: String) {
        let started = self
            .delivering
            .lock()
            .is_ok_and(|mut delivering| delivering.insert(name.clone()));
        if started {
            let delivering = Arc::clone(&self.delivering);
            let ctx = Arc::clone(ctx);
            let path = path.to_path_buf();
            tokio::spawn(async move {
                delivered(&ctx, &path, &name).await;
                let _ = delivering
                    .lock()
                    .map(|mut delivering| delivering.remove(&name));
            });
        }
    }
}

/// What a wake about `alert` says: what every other delivery of it says.
fn saying(alert: &Alert, services: &BTreeSet<Named>) -> Saying {
    Saying {
        title: crate::notify::sending::titled(alert.notification).to_owned(),
        says: Outside::of(alert, services),
    }
}

/// Owe `record` what `fresh` says, the newest kept where that is more than it may be owed;
/// and nothing at all where it is a browser's while browsers are not woken.
pub(super) fn owed(record: &mut Record, fresh: &[Saying], browsers: bool) {
    if asleep(record, browsers) {
        record.owing.clear();
        return;
    }
    record.owing.extend(fresh.iter().cloned());
    let over = record.owing.len().saturating_sub(MOST_OWED);
    record.owing.drain(..over);
}

/// Whether `record` is reached through a browser vendor's push service while browsers are
/// not woken.
fn asleep(record: &Record, browsers: bool) -> bool {
    !browsers && super::is_a_browsers(&record.endpoint)
}

/// Send `name` everything it is owed, one message at a time, each carrying an id its phone
/// confirms it by, until its distributor answers that it is gone: the endpoint stays, the
/// failure shown, until the phone or the operator removes it. A member's own phone is sent
/// something only while their account stands and is on.
async fn delivered(ctx: &Ctx, path: &Path, name: &str) {
    let browsers = crate::settings::browser_push(ctx);
    while let Some(owner) = owing_to(path, name, browsers) {
        let goes = ctx.dashboarding.standing.of(ctx, owner.as_deref()).await;
        if goes != Goes::Out {
            unsent(path, name, goes, crate::notify::now(ctx));
            return;
        }
        let Some((record, saying)) = next_owed(path, name, browsers) else {
            return;
        };
        let Some(id) = super::woken::fresh(ctx) else {
            return;
        };
        let (outcome, gone) = woke(ctx, &record, &id).await;
        let said = Said {
            id,
            title: saying.title,
            says: saying.says,
            at: crate::notify::now(ctx),
        };
        super::woken::sent(path, name, &said, &outcome);
        if gone {
            return;
        }
    }
}

/// Whose phone `name` is, where it is owed something and may be woken: the operator's where
/// no member is named.
fn owing_to(path: &Path, name: &str, browsers: bool) -> Option<Option<String>> {
    let kept: Kept = crate::settings::kept::read(path).ok()?;
    kept.endpoints
        .into_iter()
        .find(|one| one.name == name && !one.owing.is_empty() && !asleep(one, browsers))
        .map(|one| one.owner)
}

/// Drop what `name` is owed where it `goes` nowhere, and otherwise keep it, said among its
/// failures.
fn unsent(path: &Path, name: &str, goes: Goes, now: u64) {
    let _ = crate::settings::kept::changed(path, &mut |kept: &mut Kept| {
        for one in kept.endpoints.iter_mut().filter(|one| one.name == name) {
            if goes == Goes::Nowhere {
                one.owing.clear();
            } else {
                standing::waiting(&mut one.failures, super::woken::MOST_KEPT, now);
            }
        }
        Ok(())
    });
}

/// `name`'s record and what the message about to be sent says, no longer owed: nothing
/// where it owes none, is a browser's while browsers are not woken, has been removed, or the
/// record cannot be written, so nothing is sent twice.
fn next_owed(path: &Path, name: &str, browsers: bool) -> Option<(Record, Saying)> {
    let mut next = None;
    let written = crate::settings::kept::changed(path, &mut |kept: &mut Kept| {
        next = kept
            .endpoints
            .iter_mut()
            .find(|one| one.name == name && !one.owing.is_empty() && !asleep(one, browsers))
            .map(|one| {
                let saying = one.owing.remove(0);
                (one.clone(), saying)
            });
        Ok(())
    });
    written.ok().and(next)
}

/// The message that wakes `record` carrying `id`, where its keys can be read: only that the
/// stack has something to say, the id the phone confirms it by, and the name the endpoint
/// was registered under, which the phone confirms it beside.
fn sealed_for(record: &Record, id: &str) -> Option<Vec<u8>> {
    let public = URL_SAFE_NO_PAD.decode(&record.p256dh).ok()?;
    let secret = URL_SAFE_NO_PAD.decode(&record.auth).ok()?;
    sealing::sealed(&public, &secret, carried(record, id).as_bytes())
}

/// What the message that wakes `record` carrying `id` holds, before it is encrypted.
fn carried(record: &Record, id: &str) -> String {
    serde_json::json!({ "wake": true, "id": id, "name": record.name }).to_string()
}

/// Send `record` one message carrying `id`, and what became of it: taken by its
/// distributor, or failed with what the distributor answered; and whether the distributor
/// answered that the endpoint is gone.
async fn woke(ctx: &Ctx, record: &Record, id: &str) -> (DeliveryOutcome, bool) {
    let Some(sealed) = sealed_for(record, id) else {
        let unreadable = DeliveryOutcome::Failed("its keys cannot be encrypted to".to_owned());
        return (unreadable, false);
    };
    let Some(signed) = vapid::authorisation(ctx, &record.endpoint, crate::notify::now(ctx)) else {
        let unsigned =
            DeliveryOutcome::Failed("this stack's waking key cannot be read or made".to_owned());
        return (unsigned, false);
    };
    let request = Request {
        method: Method::Post,
        url: record.endpoint.clone(),
        headers: vec![
            ("Content-Encoding".to_owned(), "aes128gcm".to_owned()),
            (
                "Content-Type".to_owned(),
                "application/octet-stream".to_owned(),
            ),
            ("TTL".to_owned(), HELD_FOR.to_string()),
            ("Urgency".to_owned(), "high".to_owned()),
            ("Authorization".to_owned(), signed),
        ],
        body: None,
        pinned: None,
        deadline: None,
    };
    let sent = tokio::time::timeout(WAITED_FOR, ctx.seams.http.send_octets(&request, &sealed));
    match sent.await {
        Ok(Ok(answered)) if (200..300).contains(&answered.status) => (DeliveryOutcome::Sent, false),
        Ok(Ok(answered)) if GONE.contains(&answered.status) => (
            DeliveryOutcome::Failed(format!(
                "{}: its distributor no longer holds it, so the phone registers again",
                answered.status
            )),
            true,
        ),
        Ok(Ok(answered)) => (DeliveryOutcome::Failed(answered.status.to_string()), false),
        Ok(Err(why)) => (
            DeliveryOutcome::Failed(format!(
                "{} could not be reached: {}",
                super::named(
                    &super::host_of(&record.endpoint),
                    &super::fingerprint_of(&record.endpoint)
                ),
                crate::error::withheld::without_credentials(&why.reason)
            )),
            false,
        ),
        Err(_) => (
            DeliveryOutcome::Failed("it did not answer in time".to_owned()),
            false,
        ),
    }
}

#[cfg(test)]
mod tests;
