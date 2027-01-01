//! Waking the phones that asked to be woken: each one owed a message for each alert, sent
//! apart from every other phone's, each carrying an id its phone confirms it by.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Mutex};

use lunarlight_http::{Headers, Response};
use lunarlight_webpush::Answer;

use super::run::{MOST_OWED, WAITED_FOR, said_as, waiting_at};
use super::{Kept, Record, Said, Saying};
use crate::alert::{Alert, Named, Outside};
use crate::app::Ctx;
use crate::model::DeliveryOutcome;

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
/// failure shown, until the phone or the operator removes it.
async fn delivered(ctx: &Ctx, path: &Path, name: &str) {
    let browsers = crate::settings::browser_push(ctx);
    while let Some((record, saying)) = next_owed(path, name, browsers) {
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

/// Send `record` one message carrying `id`, and what became of it: taken by its
/// distributor, or failed with what the distributor answered; and whether the distributor
/// answered that the endpoint is gone.
async fn woke(ctx: &Ctx, record: &Record, id: &str) -> (DeliveryOutcome, bool) {
    let (request, sealed) = match super::request::written(ctx, record, id).await {
        Ok(written) => written,
        Err(why) => return (DeliveryOutcome::Failed(why.to_owned()), false),
    };
    let sent = tokio::time::timeout(WAITED_FOR, ctx.seams.http.send_octets(&request, &sealed));
    match sent.await {
        Ok(Ok(answered)) => became(answered.status),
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

/// What became of a message its distributor answered with `status`, and whether the endpoint
/// is gone.
fn became(status: u16) -> (DeliveryOutcome, bool) {
    match Answer::read(&Response::new(status, Headers::new(), Vec::new())) {
        Answer::Created => (DeliveryOutcome::Sent, false),
        Answer::Gone => (
            DeliveryOutcome::Failed(format!(
                "{status}: its distributor no longer holds it, so the phone registers again"
            )),
            true,
        ),
        _ => (DeliveryOutcome::Failed(status.to_string()), false),
    }
}

#[cfg(test)]
mod tests;
