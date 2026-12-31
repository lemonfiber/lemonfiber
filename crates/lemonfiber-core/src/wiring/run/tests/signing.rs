//! A media server chosen with signing in along: one entry in the journal, one undo.

use super::parting::engine;
use super::regenerating::{a_plugin_media_server_as, journal, recorded_as_installed};
use super::{agreed, asked, fill, listing, recorded, substituting};
use crate::app::Filling;
use crate::journal::Kind;
use crate::wiring::{FILLS_KEY, FILLS_WHY_KEY};

/// What the settings hold once signing in went along.
const BOTH: &str = "identity.source=server,media.serve=server";

/// A context named `named` beside a plugin's media server that does what the stack's does,
/// and where its settings are kept.
fn beside(named: &str) -> (crate::app::Ctx, std::path::PathBuf) {
    let (ctx, _) = engine(named, 0);
    a_plugin_media_server_as(&ctx, |server| {
        server.provides.push("media.serve".to_owned());
        server.media_types = vec!["movies".to_owned(), "tv".to_owned()];
    });
    let at = ctx
        .settings
        .env_file
        .as_deref()
        .and_then(|env| env.parent()?.parent())
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default();
    (ctx, at)
}

/// The service the decline service asks who is in the household.
fn signs_in(ctx: &crate::app::Ctx) -> Option<Vec<String>> {
    listing(ctx)
        .ok()
        .and_then(|report| asked(&report, "decline", "identity.source"))
}

#[tokio::test]
async fn both_choices_are_one_entry_in_the_journal_and_one_undo_takes_both_back() {
    let (ctx, at) = beside("signing-undone");

    let made = agreed(&ctx, fill("media.serve", "server")).await.ok();

    assert_eq!(
        made.map(|report| (report.applied, report.substitution.along.len())),
        Some((true, 1))
    );
    assert_eq!(recorded(&at).as_deref(), Some(BOTH));
    let changes = journal(&ctx);
    let set: Vec<&crate::journal::Change> = changes
        .iter()
        .filter(|change| matches!(&change.kind, Kind::Set { key, .. } if key == FILLS_KEY))
        .collect();
    assert!(
        matches!(set.as_slice(), [one] if matches!(&one.kind,
            Kind::Set { previous: None, current, .. } if current == BOTH)),
        "{set:?}"
    );

    let stamp = set.first().map(|change| change.at);
    let back =
        crate::app::putting_back::undo(&ctx, stamp, &crate::app::putting_back::Agreed::Unasked)
            .await;

    assert!(back.is_ok(), "{back:?}");
    assert_eq!(recorded(&at), None);
}

#[tokio::test]
async fn the_stacks_server_chosen_back_is_signed_in_through_again() {
    let (ctx, _) = beside("signing-back");
    let there = agreed(&ctx, fill("media.serve", "server")).await;
    assert!(there.is_ok(), "{there:?}");
    assert_eq!(signs_in(&ctx), Some(vec!["server".to_owned()]));

    let back = agreed(&ctx, fill("media.serve", "jellyfin")).await;

    assert!(back.is_ok(), "{back:?}");
    assert_eq!(signs_in(&ctx), Some(vec!["jellyfin".to_owned()]));
}

#[tokio::test]
async fn a_reading_names_what_goes_along_and_writes_nothing() {
    let (ctx, at) = beside("signing-read");

    let read = substituting(&ctx, &fill("media.serve", "server"))
        .await
        .ok();

    let named: Option<Vec<(String, String)>> = read.map(|report| {
        report
            .substitution
            .along
            .into_iter()
            .map(|one| (one.capability, one.called))
            .collect()
    });
    assert_eq!(
        named,
        Some(vec![(
            "identity.source".to_owned(),
            "server the stand-in".to_owned()
        )])
    );
    assert_eq!(recorded(&at), None);
    assert!(journal(&ctx).is_empty());
}

#[tokio::test]
async fn what_was_said_of_the_choice_that_goes_along_goes_with_the_choice_it_was_for() {
    let (ctx, at) = beside("signing-said");
    let said = |capability: &str, service: &str, reason: &str| Filling {
        reason: Some(reason.to_owned()),
        ..fill(capability, service)
    };
    let first = agreed(&ctx, said("identity.source", "jellyfin", "known")).await;
    assert!(first.is_ok(), "{first:?}");

    let made = agreed(&ctx, said("media.serve", "server", "faster")).await;

    assert!(made.is_ok(), "{made:?}");
    let held = crate::config::store::read(&at.join("config").join(".env"))
        .ok()
        .and_then(|held| held.get(FILLS_WHY_KEY).map(str::to_owned));
    assert_eq!(held.as_deref(), Some("media.serve=faster"));
}

#[tokio::test]
async fn an_answer_to_a_reading_with_less_going_along_names_signing_in() {
    let (ctx, _) = beside("signing-moved");
    let read = substituting(&ctx, &fill("media.serve", "server")).await;
    let Ok(read) = read else {
        unreachable!("a choice of a media server is read: {read:?}")
    };
    let alone = crate::wiring::Substitution {
        along: Vec::new(),
        ..read.substitution
    };

    assert_eq!(
        crate::agreement::differs(
            &crate::wiring::run::offer(&alone, read.signing_in.as_deref(), &read.restarts),
            &read.agreement,
            &crate::wiring::run::OFFERED
        ),
        vec!["where the household would watch and sign in"]
    );
}

/// The sentence on where a household watches and signs in belongs to a choice of either.
#[tokio::test]
async fn only_a_choice_of_where_to_watch_or_sign_in_says_a_household_is_between_two() {
    let (ctx, _) = beside("signing-between");
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let installed = crate::app::plugins::read(&ctx).ok();
    let chosen = crate::wiring::Chosen::read(Some("identity.source=jellyfin,media.serve=server"));

    let said = |capability: &str| {
        let (manifest, installed) = (manifest.as_ref()?, installed.as_ref()?);
        crate::wiring::run::signing_in(&ctx, manifest, installed, (capability, &chosen))
    };

    for capability in ["media.serve", "identity.source"] {
        assert!(
            said(capability).is_some_and(|said| {
                said.starts_with("With this choice the household watches from ")
                    && said.contains("signs the household in through ")
            }),
            "{capability}"
        );
    }
    assert_eq!(said("indexer.search"), None);
}

#[tokio::test]
async fn no_other_media_server_is_chosen_while_the_operators_own_is_connected() {
    let (ctx, at) = beside("signing-connected");
    crate::test_support::connected_as(&ctx, "jellyfin");

    for capability in ["media.serve", "identity.source"] {
        let refused = substituting(&ctx, &fill(capability, "server")).await;
        let code = refused.err().map(|problem| problem.code);
        assert_eq!(
            code,
            Some(crate::error::codes::connect::ALREADY_CONNECTED),
            "{capability}"
        );
    }
    assert_eq!(recorded(&at), None);
}

#[tokio::test]
async fn the_choice_a_connected_server_stands_in_is_not_put_back() {
    let (ctx, at) = beside("signing-connected-undo");
    let made = agreed(&ctx, fill("media.serve", "server")).await;
    assert!(made.is_ok(), "{made:?}");
    let stamp = journal(&ctx)
        .iter()
        .find(|change| matches!(&change.kind, Kind::Set { key, .. } if key == FILLS_KEY))
        .map(|change| change.at);
    crate::test_support::connected_as(&ctx, "server");

    let back =
        crate::app::putting_back::undo(&ctx, stamp, &crate::app::putting_back::Agreed::Unasked)
            .await;

    assert_eq!(
        back.err().map(|problem| problem.code),
        Some(crate::error::codes::connect::ALREADY_CONNECTED)
    );
    assert_eq!(recorded(&at).as_deref(), Some(BOTH));
}

/// A context named `named` whose media server is a plugin's, its adapter in front of it and
/// chosen, beside the stack's own.
async fn fronted(named: &str) -> (crate::app::Ctx, std::path::PathBuf) {
    let (ctx, at) = beside(named);
    recorded_as_installed(
        &ctx,
        crate::test_support::a_media_server_of(&["movies", "tv"]),
    );
    let chosen = agreed(&ctx, fill("media.serve", "media-adapter")).await;
    assert!(chosen.is_ok(), "{chosen:?}");
    crate::test_support::connected_as(&ctx, "media-upstream");
    (ctx, at)
}

#[tokio::test]
async fn signing_in_alone_is_not_moved_from_the_adapter_of_a_connected_server() {
    let (ctx, at) = fronted("signing-fronted").await;
    let before = recorded(&at);

    for capability in ["identity.source", "media.serve"] {
        let refused = substituting(&ctx, &fill(capability, "server")).await;
        assert_eq!(
            refused.err().map(|problem| problem.code),
            Some(crate::error::codes::connect::ALREADY_CONNECTED),
            "{capability}"
        );
    }
    assert_eq!(recorded(&at), before);
}

#[tokio::test]
async fn the_choice_of_a_connected_servers_adapter_is_not_put_back() {
    let (ctx, at) = fronted("signing-fronted-undo").await;
    let before = recorded(&at);
    let stamp = journal(&ctx)
        .iter()
        .find(|change| matches!(&change.kind, Kind::Set { key, .. } if key == FILLS_KEY))
        .map(|change| change.at);
    assert!(stamp.is_some());

    let back =
        crate::app::putting_back::undo(&ctx, stamp, &crate::app::putting_back::Agreed::Unasked)
            .await;

    assert_eq!(
        back.err().map(|problem| problem.code),
        Some(crate::error::codes::connect::ALREADY_CONNECTED)
    );
    assert_eq!(recorded(&at), before);
}

/// While the server lemonfiber runs takes its place again, what is left to do is said, not that
/// another is connected.
#[tokio::test]
async fn a_place_being_taken_back_is_kept_and_said_as_that() {
    let (ctx, _) = fronted("signing-returning").await;
    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::CONNECTED);
    let written = at.as_ref().and_then(|at| std::fs::read_to_string(at).ok());
    let returning = written
        .map(|text| text.replacen('{', "{\"returning\":true,", 1))
        .unwrap_or_default();
    assert!(at.is_some_and(|at| std::fs::write(at, returning).is_ok()));

    let refused = substituting(&ctx, &fill("media.serve", "server")).await;

    assert_eq!(
        refused.err().map(|problem| problem.code),
        Some(crate::error::codes::connect::OURS_NOT_BACK)
    );
}
