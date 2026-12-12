//! What the operator is told about a device key: its registration, its revoke, a
//! registration refused, a signature that did not verify, and an app the operator added
//! to or removed from the ones that may register one.

use crate::alert::{Alert, Moment};
use crate::app::Ctx;
use crate::error::{Problem, Severity};
use crate::PRODUCT;

use super::super::authenticator::PREFIX;
use super::super::Record;

/// What the alerts about device keys are filed under, ahead of the device key's name.
const CHECK: &str = "device-key.";

/// The kind every alert about a device key shares.
const ALERT_KIND: &str = "device-key";

/// Why a device key was revoked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Revoked {
    /// Somebody asked.
    Asked,
    /// The password it was registered under changed.
    PasswordChanged,
    /// The app that made it was taken off the apps this stack trusts.
    AppRemoved,
    /// The authenticator model that made it was taken off the models this stack trusts.
    ModelRemoved,
    /// Authenticator metadata the operator imported says the model that made it is
    /// revoked or compromised.
    Compromised,
    /// A configuration backup was restored, putting back a password and device keys
    /// from before whatever was revoked since.
    Restored,
}

/// What a device key's alert is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Heard {
    /// It was registered.
    Registered,
    /// It was revoked.
    Revoked(Revoked),
    /// A mint carried a signature it did not make.
    Misproved,
    /// A mint carried an assertion whose sign count did not rise.
    Copied,
}

/// Tell the operator, now and in the record of alerts, what became of a device key.
///
/// A revoke names every key the device key proved that still stands, since those stay.
pub(super) async fn heard(ctx: &Ctx, record: &Record, heard: &Heard) {
    let check = format!("{CHECK}{}", record.name);
    let (summary, mut meaning, mut remedy) = said(record, heard);
    if matches!(heard, Heard::Revoked(_)) {
        let proved = proved(ctx, &record.name);
        if !proved.is_empty() {
            meaning = format!(
                "{meaning} It proved the mint of the keys {}, which still stand.",
                proved.join(", ")
            );
            remedy = format!(
                "If those keys should go too, revoke them: {}",
                proved
                    .iter()
                    .map(|name| format!("{PRODUCT} key revoke {name}"))
                    .collect::<Vec<_>>()
                    .join("; ")
            );
        }
    }
    let happened = match heard {
        Heard::Registered => "registered".to_owned(),
        Heard::Revoked(_) => "revoked".to_owned(),
        Heard::Misproved => format!("misproved-{}", ctx.stamp()),
        Heard::Copied => format!("copied-{}", ctx.stamp()),
    };
    raised(ctx, &check, &happened, summary, meaning, remedy).await;
}

/// Tell the operator that registering a device key under `name` was refused, and why.
pub(super) async fn refused(ctx: &Ctx, name: &str, why: &Problem) {
    let check = format!("{CHECK}{name}");
    raised(
        ctx,
        &check,
        &format!("refused-{}", ctx.stamp()),
        format!("Registering a device key named {name} was refused"),
        format!(
            "Somebody who gave the operator password asked to register a device key, and it \
             was refused: {}",
            why.summary
        ),
        "If nobody here asked, change the password: whoever asked knows it".to_owned(),
    )
    .await;
}

/// Tell the operator that the maker `identity`, an app or an authenticator model, was
/// added to the ones `setting` names as those that may register a device key, where
/// `added`, or taken off them.
pub(super) async fn app(ctx: &Ctx, setting: &str, identity: &str, added: bool) {
    let maker = identity.strip_prefix(PREFIX).map_or_else(
        || format!("The app {identity}"),
        |model| format!("The authenticator model {model}"),
    );
    let (summary, meaning) = if added {
        (
            format!("{maker} may now register device keys"),
            "A phone running it, or a browser's authenticator of that model, can register a \
             key with the operator password, and that key can then prove the operator for a \
             mint."
                .to_owned(),
        )
    } else {
        (
            format!("{maker} may no longer register device keys"),
            "Every device key it registered was revoked.".to_owned(),
        )
    };
    raised(
        ctx,
        &format!("{CHECK}app.{identity}"),
        &format!(
            "{}-{}",
            if added { "added" } else { "removed" },
            ctx.stamp()
        ),
        summary,
        meaning,
        format!("If nobody here changed it, look at {setting} in {PRODUCT} settings"),
    )
    .await;
}

/// Tell the operator that authenticator metadata numbered `serial` was imported, and
/// which device keys it revoked.
pub(super) async fn imported(ctx: &Ctx, serial: u64, revoked: &[String]) {
    let meaning = if revoked.is_empty() {
        "A browser's key is read against it from now on, in place of the file it replaced."
            .to_owned()
    } else {
        format!(
            "A browser's key is read against it from now on. It says the models that made \
             the device keys {} are revoked or compromised, so those were revoked.",
            revoked.join(", ")
        )
    };
    raised(
        ctx,
        &format!("{CHECK}metadata"),
        &format!("imported-{}", ctx.stamp()),
        format!("Authenticator metadata numbered {serial} was imported"),
        meaning,
        "If nobody here imported it, change the password: whoever did knows it".to_owned(),
    )
    .await;
}

/// The names of every key the device key `device` proved that still stands.
fn proved(ctx: &Ctx, device: &str) -> Vec<String> {
    crate::keys::run::at(ctx)
        .and_then(|path| crate::keys::Kept::at(&path).ok())
        .map(|kept| {
            kept.proved_with(device)
                .into_iter()
                .map(|record| record.name.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// The sentences an alert about `record` says.
fn said(record: &Record, heard: &Heard) -> (String, String, String) {
    let name = &record.name;
    match heard {
        Heard::Registered => (
            format!(
                "A device key named {name} was registered, held in {}",
                record.backing.written()
            ),
            format!(
                "Whatever holds it can prove the operator for a mint from now until it is \
                 revoked. It was made by {}.",
                record.app
            ),
            "If nobody here registered it, revoke it and change the password".to_owned(),
        ),
        Heard::Revoked(why) => (
            format!("The device key named {name} was revoked"),
            match why {
                Revoked::Asked => "Whatever holds it proves nothing from now on.".to_owned(),
                Revoked::PasswordChanged => "The password it was registered under changed, so \
                     whatever holds it proves nothing from now on."
                    .to_owned(),
                Revoked::AppRemoved => format!(
                    "The app that made it, {}, is no longer one this stack trusts.",
                    record.app
                ),
                Revoked::ModelRemoved => format!(
                    "The authenticator model that made it, {}, is no longer one this stack \
                     trusts.",
                    record.app.strip_prefix(PREFIX).unwrap_or(&record.app)
                ),
                Revoked::Compromised => format!(
                    "The authenticator metadata imported says the model that made it, {}, is \
                     revoked or compromised.",
                    record.app.strip_prefix(PREFIX).unwrap_or(&record.app)
                ),
                Revoked::Restored => "A backup was restored, which puts back a password and \
                     device keys from before anything revoked since, so every phone registers \
                     again."
                    .to_owned(),
            },
            "Register the key again if it should still prove the operator".to_owned(),
        ),
        Heard::Misproved => (
            format!("A mint carried a signature the device key named {name} did not make"),
            format!(
                "Somebody holding an operator session asked {PRODUCT} for a key and could not \
                 prove it with that phone. Nothing was minted."
            ),
            "If nobody here asked, change the password".to_owned(),
        ),
        Heard::Copied => (
            format!("A mint carried a count the device key named {name} had passed"),
            format!(
                "The authenticator holding it counts every signature, and this one counted no \
                 higher than the last, which is what a copy of it would show. Nothing was \
                 minted, and {PRODUCT} cannot tell the copy from the original."
            ),
            "If nobody here copied it, revoke it and register the security key again".to_owned(),
        ),
    }
}

/// Raise one alert about a device key, filed under `check` for what `happened`.
///
/// Recorded as delivered once said, because the narrator cannot fail.
async fn raised(
    ctx: &Ctx,
    check: &str,
    happened: &str,
    summary: String,
    meaning: String,
    remedy: String,
) {
    let alert = Alert {
        id: Some(Alert::named(check, happened)),
        check: check.to_owned(),
        kind: ALERT_KIND.to_owned(),
        notification: crate::alert::Notification::Problem,
        moment: Moment::Onset,
        severity: Severity::Warning,
        summary,
        meaning,
        remedies: vec![remedy],
        affected: vec![check.to_owned()],
        exit: None,
    };
    let mut outbox = crate::app::outbox::load(ctx);
    outbox.owe(vec![alert.clone()]);
    ctx.narrator.say(&alert.summary).await;
    outbox.delivered(&|_| 0);
    crate::app::outbox::save(ctx, &outbox);
}
