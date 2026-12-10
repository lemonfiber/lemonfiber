use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::passwords::a_password;
use lemonfiber_fixtures::ports::Chance;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::typing::Typing;

use super::{offered, replacing, Replacement};
use crate::admission::Credential;
use crate::app::Ctx;
use crate::certificate;
use crate::companion::comparable;
use crate::companion::tests::{machine, served_from};
use crate::error::codes::admit::NOT_THE_PASSWORD;
use crate::error::codes::pair::{CERTIFICATE_MOVED, NOWHERE};
use crate::error::Code;
use crate::journal::Kind;

/// A machine pairing from `at`, keeping its configuration beside it with the operator's
/// password set, typing `typed` where a password is asked for, and what it said.
fn a_machine(at: &Scratch, typed: &str) -> (Ctx, Arc<Heard>) {
    let heard = Arc::new(Heard::default());
    let mut ctx = machine(Some(at.to_path_buf()), Some("den"), None)
        .with_asking(Typing::answering_each(vec![typed.to_owned()]))
        .with_narrator(heard.clone());
    ctx.settings.env_file = Some(at.join(".env"));
    ctx.settings.stack_dir = Some(at.join("stack"));
    ctx.settings.admission = Some(at.join("admission.json"));
    let (Some(path), Ok(credential)) = (
        ctx.settings.admission.as_deref(),
        Credential::set(&a_password(), &Chance::cycling()),
    ) else {
        unreachable!("a password long enough is set");
    };
    assert!(crate::admission::keep(path, &credential).is_ok());
    (ctx, heard)
}

/// The fingerprint of the certificate kept at `at`, where one is and can be read.
fn kept(at: &Scratch) -> Option<String> {
    certificate::kept(&lemonfiber_adapters::Disk, at)
        .ok()
        .flatten()
        .map(|kept| kept.fingerprint)
}

/// The journal the machine keeps, as kinds.
fn journaled(ctx: &Ctx) -> Vec<Kind> {
    crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .map(|journal| {
            journal
                .changes()
                .iter()
                .map(|change| change.kind.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// The code `ctx` refuses a yes to `offer` with.
async fn refused(ctx: &Ctx, offer: &str) -> Option<Code> {
    replacing(ctx, Some(offer), None)
        .await
        .err()
        .map(|problem| problem.code)
}

/// The reading names the certificate presented now and its comparable form, what
/// replacing it costs paired phones and browsers, the device keys and push endpoints on
/// phones, and the offer over that certificate, and replaces nothing.
#[tokio::test]
async fn the_reading_says_what_it_costs_and_replaces_nothing() {
    let at = served_from("companion-replacing-read", 8443);
    let (ctx, heard) = a_machine(&at, &a_password());
    let before = kept(&at);

    let read = replacing(&ctx, None, None).await;

    let Ok(read) = read else {
        unreachable!("a certificate kept is read: {read:?}");
    };
    assert!(!read.replaced && !read.rehearsed);
    assert_eq!(read.fingerprint, before);
    assert_eq!(read.compare, before.as_deref().map(comparable));
    assert!(read.consequence.contains("paired again"));
    assert!(read.browsers.contains("browser"));
    assert_eq!(read.device_keys, Some(Vec::new()));
    assert_eq!(read.push_endpoints, Some(Vec::new()));
    assert_eq!(read.offer, Some(offered(before.as_deref())));
    assert!(read.pairing.is_none() && read.unpaired.is_none());
    assert_eq!(kept(&at), before);
    assert!(journaled(&ctx).is_empty() && heard.said().is_empty());
}

/// The yes with the operator's password replaces it, journals it as nothing undoes it,
/// tells the operator, and answers the material a phone is paired again with.
#[tokio::test]
async fn the_yes_with_the_password_replaces_it_and_answers_new_material() {
    let at = served_from("companion-replacing-yes", 8443);
    let (ctx, heard) = a_machine(&at, &a_password());
    let before = kept(&at);

    let done = replacing(&ctx, Some(&offered(before.as_deref())), None).await;

    let after = kept(&at);
    assert_ne!(after, before);
    let Ok(Replacement {
        replaced: true,
        fingerprint,
        compare,
        offer: None,
        pairing: Some(pairing),
        unpaired: None,
        ..
    }) = done
    else {
        unreachable!("the replacement is answered with its material: {done:?}");
    };
    assert_eq!(fingerprint, after);
    assert_eq!(compare, after.as_deref().map(comparable));
    assert_eq!(Some(pairing.material.fingerprint), after);
    assert_eq!(journaled(&ctx), vec![Kind::Repinned { previous: before }]);
    assert_eq!(
        heard.said(),
        vec!["The certificate paired phones pin was replaced".to_owned()]
    );
}

/// A yes with a password that is not the operator's replaces nothing.
#[tokio::test]
async fn a_yes_without_the_password_replaces_nothing() {
    let at = served_from("companion-replacing-mistyped", 8443);
    let (ctx, _) = a_machine(&at, "not it");
    let before = kept(&at);

    assert_eq!(
        refused(&ctx, &offered(before.as_deref())).await,
        Some(NOT_THE_PASSWORD)
    );
    assert_eq!(kept(&at), before);
    assert!(journaled(&ctx).is_empty());
}

/// A yes given for a certificate other than the one in force is refused with its own
/// code, naming the offer that stands now.
#[tokio::test]
async fn a_yes_for_another_certificate_is_refused() {
    let at = served_from("companion-replacing-moved", 8443);
    let (ctx, _) = a_machine(&at, &a_password());
    let before = kept(&at);

    let moved = replacing(&ctx, Some("00000000"), None).await;

    assert!(
        moved
            .as_ref()
            .is_err_and(|problem| problem.code == CERTIFICATE_MOVED
                && problem.remedies.iter().any(|remedy| remedy
                    .detail
                    .as_deref()
                    .is_some_and(|detail| detail.contains(&offered(before.as_deref()))))),
        "{moved:?}"
    );
    assert_eq!(kept(&at), before);
}

/// A rehearsal is the reading, whatever offer it carries.
#[tokio::test]
async fn a_rehearsal_is_the_reading() {
    let at = served_from("companion-replacing-rehearsed", 8443);
    let (ctx, _) = a_machine(&at, &a_password());
    let before = kept(&at);

    let read = replacing(&ctx.rehearsing(), Some(&offered(before.as_deref())), None).await;

    assert!(read.is_ok_and(|read| !read.replaced && read.offer.is_some()));
    assert_eq!(kept(&at), before);
}

/// What cannot be read is no certificate to name: the reading offers over none, and the
/// yes to it replaces what was kept, recording that nothing was read.
#[tokio::test]
async fn what_cannot_be_read_is_replaced_over_nothing() {
    let at = Scratch::new("companion-replacing-unreadable");
    let _ = std::fs::write(at.join("key.pem"), "half");
    let (ctx, _) = a_machine(&at, &a_password());

    let read = replacing(&ctx, None, None).await;
    assert!(
        read.as_ref()
            .is_ok_and(|read| read.fingerprint.is_none() && read.offer == Some(offered(None))),
        "{read:?}"
    );

    let done = replacing(&ctx, Some(&offered(None)), None).await;

    let after = kept(&at);
    assert!(after.is_some());
    assert!(
        done.as_ref().is_ok_and(|done| done.replaced
            && done.fingerprint == after
            && done.pairing.is_none()
            && done.unpaired.is_some()),
        "never served, no material is made: {done:?}"
    );
    assert_eq!(journaled(&ctx), vec![Kind::Repinned { previous: None }]);
}

/// With nowhere to keep a certificate, there is nothing to read or replace.
#[tokio::test]
async fn nowhere_to_keep_one_is_refused() {
    let ctx = machine(None, None, None);
    assert_eq!(
        replacing(&ctx, None, None)
            .await
            .err()
            .map(|problem| problem.code),
        Some(NOWHERE)
    );
}

/// The reading names the device keys standing, and none revoked.
#[tokio::test]
async fn the_reading_names_only_the_device_keys_standing() {
    let at = served_from("companion-replacing-keys", 8443);
    let (ctx, _) = a_machine(&at, &a_password());
    let record = |name: &str, revoked: Option<&str>| {
        serde_json::json!({
            "name": name,
            "public_key": "AAAA",
            "fingerprint": name.repeat(64).get(..64),
            "backing": "tee",
            "app": "ios:ABCDE12345.app.lemon",
            "registered": "2026-01-01T00:00:00Z",
            "under": "f".repeat(64),
            "revoked": revoked,
        })
    };
    let kept = serde_json::json!({
        "schema": 1,
        "written_by": "0.0.0",
        "keys": [record("a", None), record("b", Some("2026-02-01T00:00:00Z"))],
    });
    let Some(path) = crate::device_keys::run::at(&ctx) else {
        unreachable!("the machine keeps its configuration somewhere")
    };
    assert!(std::fs::write(path, kept.to_string()).is_ok());

    let read = replacing(&ctx, None, None).await;

    assert_eq!(
        read.ok().and_then(|read| read.device_keys),
        Some(vec!["a".to_owned()])
    );
}

/// A yes that cannot be journaled replaces nothing, nor one with nowhere to journal it.
#[tokio::test]
async fn a_yes_that_cannot_be_journaled_replaces_nothing() {
    let at = served_from("companion-replacing-unjournaled", 8443);
    let (ctx, _) = a_machine(&at, &a_password());
    let before = kept(&at);
    let Some(paths) = crate::app::targets::layout(&ctx) else {
        unreachable!("the machine has a layout")
    };
    assert!(std::fs::create_dir_all(paths.journal()).is_ok());

    assert!(refused(&ctx, &offered(before.as_deref())).await.is_some());
    assert_eq!(kept(&at), before);

    let elsewhere = served_from("companion-replacing-nowhere", 8443);
    let (mut unlaid, _) = a_machine(&elsewhere, &a_password());
    unlaid.settings.stack_dir = None;
    let before = kept(&elsewhere);
    assert_eq!(
        refused(&unlaid, &offered(before.as_deref())).await,
        Some(crate::error::codes::config::CONFIG_NOWHERE)
    );
    assert_eq!(kept(&elsewhere), before);
}

/// A certificate that cannot be written is refused once the replacement is journaled.
#[tokio::test]
async fn a_certificate_that_cannot_be_written_is_refused() {
    let at = Scratch::new("companion-replacing-unwritable");
    assert!(std::fs::create_dir_all(at.join("key.pem")).is_ok());
    let (ctx, _) = a_machine(&at, &a_password());

    let refused = refused(&ctx, &offered(None)).await;

    assert!(refused.is_some());
    assert_eq!(journaled(&ctx), vec![Kind::Repinned { previous: None }]);
}

/// A replacement is reversed by leaving it: the certificate it replaced is not kept.
#[test]
fn a_replacement_is_reversed_by_leaving_it() {
    let replaced = crate::journal::Change {
        at: crate::instant::Instant::from_seconds(1),
        operation: super::OPERATION.to_owned(),
        target: super::PINNED.to_owned(),
        kind: Kind::Repinned { previous: None },
    };
    assert_eq!(replaced.undo().action, crate::journal::Action::Unrepinned);
}
