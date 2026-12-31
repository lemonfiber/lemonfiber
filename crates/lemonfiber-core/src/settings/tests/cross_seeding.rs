//! The indexers kept out of cross-seeding, handed over as the setting moves.

use std::sync::Arc;

use super::changing::{agreed, machine, recorded, running, Machine};
use crate::app::Ctx;

/// The cross-seed tool's plugin and its adapter, as the bundle pins them.
const CROSS_SEED: crate::test_support::adapted::Adapted = crate::test_support::adapted::Adapted {
    plugin: "cross-seed",
    adapter: "cross-seed-adapter",
    port: 18_101,
};

/// Where the cross-seed tool is handed its indexers' feeds.
const USE_INDEXERS: &str = "/lemonfiber/torrent.crossseed/v1/use_indexers";

/// A machine whose cross-seed tool asks for every indexer and is answered two, each part
/// running.
fn cross_seeding(name: &str) -> (Ctx, Arc<lemonfiber_fixtures::http::Fake>) {
    use crate::test_support::adapted;
    use crate::test_support::indexer::{searching, INDEXER};

    let feed = |named: &str| crate::ports::service::TorznabFeed {
        name: named.to_owned(),
        url: format!("http://prowlarr:9696/{named}/api"),
        api_key: "a-key".to_owned(),
    };
    let http = lemonfiber_fixtures::http::Fake::by_path(vec![
        (
            "/lemonfiber/adapter/v1/ready",
            adapted::answered(&serde_json::json!(true)),
        ),
        (
            searching("feeds"),
            adapted::answered(&[feed("A Source"), feed("Another")]),
        ),
        (
            USE_INDEXERS,
            adapted::answered(&crate::ports::service::Handed::Changed),
        ),
    ]);
    let Machine { ctx, .. } = machine(name, running(&[]));
    let mut ctx = ctx.with_http(http.clone());
    if let Some(mut tool) = CROSS_SEED.installed() {
        for placed in &mut tool.services {
            if placed.service == CROSS_SEED.plugin {
                placed.asks = vec![crate::plugin::Asking {
                    native: None,
                    capability: "indexer.search".to_owned(),
                    each: true,
                    files: None,
                    media_types: Vec::new(),
                }];
            }
        }
        CROSS_SEED.moved_in_as(&ctx, tool);
    }
    INDEXER.moved_in(&ctx);
    ctx.seams.engine = Arc::new(adapted::running(&[CROSS_SEED, INDEXER]));
    (ctx, http)
}

/// The indexers each hand-over over `http` named.
fn handed_over(http: &lemonfiber_fixtures::http::Fake) -> Vec<Vec<String>> {
    crate::test_support::adapted::asked_at(&http.requests(), USE_INDEXERS)
        .into_iter()
        .filter_map(|asked| {
            let given = asked.get("given")?.get("indexers")?.clone();
            let feeds: Vec<crate::ports::service::TorznabFeed> =
                serde_json::from_value(given).ok()?;
            Some(feeds.into_iter().map(|feed| feed.name).collect())
        })
        .collect()
}

#[tokio::test]
async fn an_indexer_kept_out_is_handed_over_at_once_and_again_once_that_is_undone() {
    let (ctx, http) = cross_seeding("cross-seed-handed");
    let named = crate::settings::own::CROSS_SEED_EXCLUDED;
    let left_out = agreed(&ctx, named, Some("A Source")).await;
    assert!(
        left_out
            .as_ref()
            .is_ok_and(|report| report.unsettled.is_empty()),
        "{left_out:?}"
    );
    assert_eq!(handed_over(&http), [["Another"]]);

    let undone = crate::app::putting_back::undo(
        &ctx,
        Some(ctx.stamp()),
        &crate::app::putting_back::Agreed::Unasked,
    )
    .await;
    assert!(undone.is_ok(), "{undone:?}");
    let both = vec!["A Source".to_owned(), "Another".to_owned()];
    assert_eq!(handed_over(&http).last(), Some(&both));
}

#[tokio::test]
async fn a_change_the_cross_seed_tool_could_not_be_told_of_says_it_searches_as_before() {
    let (mut ctx, http) = cross_seeding("cross-seed-stopped");
    let named = crate::settings::own::CROSS_SEED_EXCLUDED;
    ctx.seams.engine = Arc::new(crate::test_support::indexer::INDEXER.running());
    let left_out = agreed(&ctx, named, Some("A Source")).await;
    assert!(
        left_out
            .as_ref()
            .is_ok_and(|report| report.unsettled.iter().any(|one| one
                .why
                .why()
                .contains("still searches what it was handed before"))),
        "{left_out:?}"
    );
    let undone = crate::app::putting_back::undo(
        &ctx,
        Some(ctx.stamp()),
        &crate::app::putting_back::Agreed::Unasked,
    )
    .await;
    assert!(
        undone
            .as_ref()
            .is_ok_and(|undone| undone.noted.iter().any(|one| one
                .because
                .why()
                .contains("still searches what it was handed before"))),
        "{undone:?}"
    );
    assert!(handed_over(&http).is_empty());
}

#[tokio::test]
async fn the_indexers_kept_out_of_cross_seeding_are_recorded_where_nothing_cross_seeds() {
    let machine = machine("cross-seed-excluded", running(&[]));
    let named = crate::settings::own::CROSS_SEED_EXCLUDED;

    let left_out = agreed(&machine.ctx, named, Some("A Source")).await;

    assert!(left_out.is_ok(), "{left_out:?}");
    assert_eq!(recorded(&machine, named).as_deref(), Some("A Source"));
    assert_eq!(
        crate::settings::cross_seed_excluded(&machine.ctx),
        Ok(vec!["A Source".to_owned()])
    );
}

/// Where the stack cannot be read, the indexers left out are recorded and handed to nothing, and
/// that is said.
#[tokio::test]
async fn indexers_left_out_that_cannot_be_handed_over_are_said_not_to_be() {
    let machine = machine("cross-seed-excluded-unread", running(&[]));
    let register = crate::app::targets::beside_env(&machine.ctx, crate::config::paths::PLUGINS);
    assert!(std::fs::write(register.unwrap_or_default(), "not a register").is_ok());

    let still = Box::pin(crate::seed::run::rehanded(&machine.ctx)).await;

    assert!(
        matches!(still.as_slice(), [one] if one.step.contains("cross-seeding searches")),
        "{still:?}"
    );
}
