//! Handing an announce watcher the filters lemonfiber keeps.

use super::*;

/// The announce watcher declaring the minor that makes filters.
fn making_filters() -> crate::plugin::Installed {
    let mut installed = announce();
    for placed in &mut installed.services {
        placed.speaks = vec!["release.announce@1.1".to_owned()];
    }
    installed
}

/// What the pass came to of the filters lemonfiber keeps.
async fn of_filters(ctx: &crate::app::Ctx, fillers: &crate::wiring::Fillers) -> Vec<Wiring> {
    let mut wirings = super::super::super::automating::seed_automations(ctx, fillers).await;
    wirings.retain(|one| one.connection.ends_with("filters") || one.connection.contains("leaving"));
    wirings
}

#[tokio::test]
async fn the_filters_kept_are_handed_to_the_watcher_and_an_original_on_again_is_said() {
    use crate::ports::service::AnnounceOriginal;
    use lemonfiber_fixtures::announcing::{by_hand, Watched};

    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-filters");
    let watcher = Arc::new(Watched::with(vec![by_hand("7", false)]));
    let http = crate::test_support::announcing::serving(&watcher);
    let mut ctx = contracted_ctx(&project, "autobrr", true, http);
    let fillers = beside(&project, (ANNOUNCING, making_filters()), None);
    assert!(of_filters(&ctx, &fillers).await.is_empty());
    let mut rule = crate::test_support::an_announce_rule("films");
    rule.original = Some(AnnounceOriginal {
        id: "7".to_owned(),
        name: "by hand".to_owned(),
        was_on: false,
    });
    crate::automations::kept_as(&ctx, &rule);

    watcher.silent(&["use_filters"]);
    let failed = of_filters(&ctx, &fillers).await;
    assert!(
        matches!(failed.as_slice(), [one] if matches!(one.state, State::Failed { .. })),
        "{failed:?}"
    );
    watcher.silent(&[]);
    ctx.dry_run = true;
    let rehearsed = of_filters(&ctx, &fillers).await;
    assert!(
        matches!(rehearsed.as_slice(), [one] if matches!(one.state, State::WouldWire { .. })),
        "{rehearsed:?}"
    );
    ctx.dry_run = false;
    for state in [State::Wired, State::AlreadyWired] {
        let wirings = of_filters(&ctx, &fillers).await;
        assert_eq!(
            states(&wirings),
            [("autobrr the stand-in holding lemonfiber's filters", &state)]
        );
    }
    watcher.changed(|filters| {
        for one in filters {
            one.enabled = true;
        }
    });
    let wirings = of_filters(&ctx, &fillers).await;
    assert!(
        matches!(wirings.as_slice(), [_, astray]
            if astray.connection.ends_with("leaving by hand as it is")
                && matches!(&astray.state, State::Skipped { reason } if reason.contains("both grab"))),
        "{wirings:?}"
    );
}

#[tokio::test]
async fn a_watcher_whose_plugin_makes_no_filters_yet_is_handed_none_and_that_is_said() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-filters-behind");
    let watcher = Arc::new(lemonfiber_fixtures::announcing::Watched::default());
    let http = crate::test_support::announcing::serving(&watcher);
    let ctx = contracted_ctx(&project, "autobrr", true, http);
    crate::automations::kept_as(&ctx, &crate::test_support::an_announce_rule("films"));

    let wirings = of_filters(&ctx, &beside(&project, (ANNOUNCING, announce()), None)).await;

    assert!(
        matches!(wirings.as_slice(), [one] if matches!(one.state, State::Skipped { .. })),
        "{wirings:?}"
    );
    assert!(watcher.told().is_empty());
}
