//! How long a member's grant to play lasts, the sessions it opened, and ending the ones
//! that ran out.
//!
//! The media server's sessions do not lapse on their own, so the core keeps the facts
//! that bound them: the last day each member's client spoke to it, and every device id
//! it signed a session in under for them. A grant lasts [`LASTS`] days from then. One
//! that ran out has the sessions under those ids ended, and only those: a session the
//! media server lists for the member that the core did not open is never ended here,
//! whatever device id or client it names.

use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_manifest::Date;

use crate::app::targets::Media;
use crate::app::Ctx;

/// How many days a grant lasts after the member's client last spoke to the core.
pub const LASTS: i64 = 30;

use crate::config::paths::GRANTS as KEPT;

/// One member's grant: the last day their client spoke to the core, and the device ids
/// the core signed a session in under for them that it has not yet seen ended.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Grant {
    /// The last day their client spoke to the core, as `YYYY-MM-DD`.
    renewed: String,
    /// The device ids of the sessions the core opened on their account.
    signed_in_as: BTreeSet<String>,
}

/// Each member's grant, by the id the media server files them under.
type Kept = BTreeMap<String, Grant>;

/// A date as it is kept and said: `YYYY-MM-DD`.
#[must_use]
pub fn written(date: Date) -> String {
    format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
}

/// The last day a grant renewed on `renewed` holds.
#[must_use]
pub fn until(renewed: Date) -> Option<Date> {
    let days = EPOCH.days_until(renewed).saturating_add(LASTS);
    Date::from_unix_seconds(days.saturating_mul(SECONDS_A_DAY))
}

/// The day the Unix epoch began, which [`Date::from_unix_seconds`] counts from.
const EPOCH: Date = Date {
    year: 1970,
    month: 1,
    day: 1,
};

/// Seconds in a day.
const SECONDS_A_DAY: i64 = 86_400;

/// What is kept, or nothing kept where there is no file or it will not read.
fn read(ctx: &Ctx) -> Kept {
    crate::app::targets::beside_env(ctx, KEPT)
        .and_then(|path| lemonfiber_platform::fs::text(path).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Write what is kept.
fn write(ctx: &Ctx, kept: &Kept) -> Result<(), crate::config::store::Failure> {
    let Some(path) = crate::app::targets::beside_env(ctx, KEPT) else {
        return Ok(());
    };
    let text = serde_json::to_string_pretty(kept).unwrap_or_default();
    crate::config::store::write(&path, &text)
}

/// Record that `member`'s client spoke to the core today, renewing their grant.
///
/// Written only where the day moved, so a client asking every few seconds does not
/// rewrite the file each time.
pub(crate) fn renewed(ctx: &Ctx, member: &str) -> Date {
    held(ctx, member, None)
}

/// Record that the core signed a session in on `member`'s account under the device id
/// `signed_in_as`, renewing their grant, so the session is ended with it.
pub(crate) fn opened(ctx: &Ctx, member: &str, signed_in_as: &str) -> Date {
    held(ctx, member, Some(signed_in_as))
}

/// Renew `member`'s grant today, keeping `signed_in_as` with it where one is named;
/// the file is written only where either moved.
fn held(ctx: &Ctx, member: &str, signed_in_as: Option<&str>) -> Date {
    let today = ctx.today();
    let said = written(today);
    let mut kept = read(ctx);
    let grant = kept.entry(member.to_owned()).or_default();
    let mut moved = grant.renewed != said;
    grant.renewed = said;
    if let Some(id) = signed_in_as {
        moved |= grant.signed_in_as.insert(id.to_owned());
    }
    if moved {
        let _ = write(ctx, &kept);
    }
    today
}

/// Forget `member`'s grant and every device id kept with it, where they left the
/// household; whether nothing of it is kept any more.
pub(crate) fn forgotten(ctx: &Ctx, member: &str) -> bool {
    let text = crate::app::targets::beside_env(ctx, KEPT).map(lemonfiber_platform::fs::text);
    let mut kept: Kept = match text {
        None => return true,
        Some(Err(why)) => return why.kind() == std::io::ErrorKind::NotFound,
        Some(Ok(text)) => match serde_json::from_str(&text) {
            Ok(kept) => kept,
            Err(_) => return false,
        },
    };
    kept.remove(member).is_none() || write(ctx, &kept).is_ok()
}

/// Whether `grant` ran out on or before `today`.
fn ran_out(grant: &Grant, today: Date) -> bool {
    Date::parse(&grant.renewed).is_none_or(|renewed| renewed.days_until(today) > LASTS)
}

/// The members whose grant ran out on or before `today`.
#[must_use]
fn lapsed(kept: &Kept, today: Date) -> Vec<String> {
    kept.iter()
        .filter(|(_, grant)| ran_out(grant, today))
        .map(|(member, _)| member.clone())
        .collect()
}

/// End the sessions the core opened on every grant that ran out, and forget each grant
/// once none of them is left.
///
/// A grant one of whose sessions could not be ended keeps that id, so the next run tries
/// again rather than forgetting a session that is still open.
pub(crate) async fn ended(ctx: &Ctx, server: &Media) {
    for member in lapsed(&read(ctx), ctx.today()) {
        signed_out(ctx, server, &member).await;
    }
}

/// End every session the core opened on `member`'s account and still keeps, forgetting
/// each id the media server confirms ended, and the grant with the last of them where it
/// ran out.
pub(crate) async fn signed_out(ctx: &Ctx, server: &Media, member: &str) {
    let Some(asked) = read(ctx).remove(member) else {
        return;
    };
    let mut ended = BTreeSet::new();
    for id in &asked.signed_in_as {
        if server.serve.sign_out(id).await.is_ok() {
            ended.insert(id.clone());
        }
    }
    let mut kept = read(ctx);
    if forgot(&mut kept, member, &asked, &ended, ctx.today()) {
        let _ = write(ctx, &kept);
    }
}

/// `ended`, the ids of `asked` whose sessions the media server confirmed ended, forgotten
/// from `member`'s grant as `kept` reads now, and the grant with them where it ran out
/// and keeps none; whether `kept` moved.
///
/// A grant renewed since `asked` was read keeps every id: the member's client came back
/// while the sessions were being ended, and may have opened one again under an id just
/// ended, so the next run that finds the grant lapsed ends it again.
fn forgot(
    kept: &mut Kept,
    member: &str,
    asked: &Grant,
    ended: &BTreeSet<String>,
    today: Date,
) -> bool {
    let Some(grant) = kept.get_mut(member) else {
        return false;
    };
    if grant.renewed != asked.renewed {
        return false;
    }
    let before = grant.signed_in_as.len();
    grant.signed_in_as.retain(|id| !ended.contains(id));
    if grant.signed_in_as.is_empty() && ran_out(grant, today) {
        kept.remove(member);
        return true;
    }
    grant.signed_in_as.len() != before
}

#[cfg(test)]
mod tests;
