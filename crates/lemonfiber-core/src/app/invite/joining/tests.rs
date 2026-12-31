use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::ports::{moment, Renamed, DAY};
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::FixedRandom;

use super::{carrying, written, Joining, Secret};
use crate::app::Ctx;
use crate::companion::{served, Material};
use crate::config::Settings;
use crate::instant::Instant;
use crate::platform::Environment;
use crate::ports::service::Member;
use crate::test_support::a_context;

/// The stopped clock's seconds, and forty-eight hours on from them.
const IN_TWO_DAYS: Instant = moment(2 * DAY);

/// The stack's identifier sixteen bytes counting up from zero make.
const STACK: &str = "000102030405060708090a0b0c0d0e0f";

fn material() -> Material {
    Material {
        address: "https://den.local:8443".to_owned(),
        fingerprint: "ab".repeat(32),
        expires: Instant::EPOCH,
        stack: "a1b2".to_owned(),
    }
}

fn ana() -> Member {
    Member {
        id: "9".to_owned(),
        name: "Ana Lu".to_owned(),
        ..Member::default()
    }
}

/// A machine served encrypted on the network from a directory of its own, keeping its
/// record of offers in another, minting from `random`.
fn served_machine(named: &str, random: Option<Vec<u8>>) -> (Ctx, PathBuf) {
    let companion_scratch = Scratch::new(&format!("{named}-companion"));
    let companion = companion_scratch.to_path_buf();
    let _ = crate::certificate::kept_or_made(&lemonfiber_adapters::Disk, &companion);
    let _ = served::record(
        &companion,
        served::Served {
            port: 8443,
            encrypted: true,
            network: true,
        },
    );
    let kept_scratch = Scratch::new(&format!("{named}-kept"));
    let kept = kept_scratch.to_path_buf();
    let ctx = a_context()
        .holding(kept_scratch)
        .holding(companion_scratch)
        .settings(Settings {
            companion: Some(companion),
            env_file: Some(kept.join(".env")),
            ..Settings::default()
        })
        .environment(Environment::MacOs)
        .build()
        .with_site(Renamed::called(Some("den")))
        .with_random(Arc::new(FixedRandom(random)));
    (ctx, kept)
}

#[test]
fn a_link_carries_its_parameters_in_order_each_percent_encoded() {
    let link = written(&material(), IN_TWO_DAYS, "Ana Lu+é", Some("c1"));

    assert_eq!(
        link,
        format!(
            "lemonfiber://join?address=https%3A%2F%2Fden.local%3A8443&fingerprint={}&stack=a1b2\
             &expires={IN_TWO_DAYS}&name=Ana%20Lu%2B%C3%A9&claim=c1",
            "ab".repeat(32)
        )
    );
}

#[test]
fn a_link_with_nothing_to_claim_carries_no_claim() {
    let link = written(&material(), Instant::from_seconds(5), "ana", None);

    assert!(link.ends_with("&expires=5&name=ana"), "{link}");
    assert!(!link.contains("claim"), "{link}");
}

#[tokio::test]
async fn an_offer_on_a_machine_served_encrypted_is_handed_a_link_that_claims_it() {
    let (ctx, kept) = served_machine("joining-made", Some((0..16).collect()));
    let secret = Secret {
        value: "a-secret".to_owned(),
        until: IN_TWO_DAYS,
    };

    let said = carrying(&ctx, &ana(), Some(&secret)).await;

    let fingerprint = ctx
        .settings
        .companion
        .as_deref()
        .and_then(|at| {
            crate::certificate::kept(&lemonfiber_adapters::Disk, at)
                .ok()
                .flatten()
        })
        .map(|held| held.fingerprint)
        .unwrap_or_default();
    assert_eq!(
        said,
        Joining {
            join: Some(format!(
                "lemonfiber://join?address=https%3A%2F%2Fden.local%3A8443&fingerprint=\
                 {fingerprint}&stack={STACK}&expires={IN_TWO_DAYS}&name=Ana%20Lu&claim=a-secret"
            )),
            unjoinable: None,
        }
    );
    let _ = std::fs::remove_dir_all(kept);
}

#[tokio::test]
async fn somebody_already_in_the_house_is_handed_a_link_with_nothing_to_claim() {
    let (ctx, kept) = served_machine("joining-joined", Some((0..16).collect()));

    let said = carrying(&ctx, &ana(), None).await;

    let link = said.join.unwrap_or_default();
    assert!(
        link.ends_with(&format!("&expires={IN_TWO_DAYS}&name=Ana%20Lu")),
        "{link}"
    );
    let _ = std::fs::remove_dir_all(kept);
}

/// Where the surface was never served encrypted on the network there is no address to
/// pin, so the link is left out and the reason pairing would give is said, naming no
/// command.
#[tokio::test]
async fn a_machine_never_served_encrypted_says_why_it_has_no_link() {
    let companion = Scratch::new("joining-unserved");
    let ctx = a_context()
        .settings(Settings {
            companion: Some(companion.to_path_buf()),
            ..Settings::default()
        })
        .holding(companion)
        .build();

    let secret = Secret {
        value: "a-secret".to_owned(),
        until: IN_TWO_DAYS,
    };

    let said = carrying(&ctx, &ana(), Some(&secret)).await;

    let reason = said.unjoinable.unwrap_or_default();
    assert!(said.join.is_none());
    assert!(
        reason.starts_with("The app cannot be handed this invitation, because ")
            && reason.contains("encrypted")
            && reason.ends_with('.')
            && !reason.contains('`'),
        "{reason}"
    );
}

#[test]
fn a_refusal_with_no_remedy_is_said_without_one() {
    let mut problem = crate::error::Problem::new(
        crate::error::codes::pair::NOWHERE,
        "nothing answers",
        "",
        crate::error::Remedy::new("unused"),
    );
    problem.remedies.clear();

    assert_eq!(
        super::unjoinable(&problem).unjoinable.as_deref(),
        Some("The app cannot be handed this invitation, because nothing answers.")
    );
}

/// Somebody who was on the connected server before lemonfiber is handed no link at all.
#[tokio::test]
async fn somebody_who_was_there_before_is_handed_no_link() {
    let (ctx, kept) = served_machine("joining-before", Some((0..16).collect()));
    let record = r#"{"service":"jellyfin","mark":"a1b2c3",
        "server":{"id":"4815162342","name":"Living room","version":"12.4"},
        "address":"http://192.168.1.20:8096",
        "line":{"address":"http://192.168.1.20:8096","port":8096,"tls_port":8920}}"#;
    let _ = std::fs::write(kept.join(crate::config::paths::CONNECTED), record);

    let said = carrying(&ctx, &ana(), None).await;

    assert_eq!(said.join, None);
    assert!(said
        .unjoinable
        .is_some_and(|why| why.contains("password they")));
}
