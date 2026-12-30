use lemonfiber_fixtures::announcing::{by_hand, Watched};

use super::super::tests::machine;
use super::*;
use crate::automations::kept_as;
use crate::ports::service::AnnounceOriginal;

#[test]
fn a_cap_over_an_hour_a_day_or_a_week_is_a_limit_and_any_other_is_none() {
    for (window, per) in [
        (3_600, Some("hour")),
        (86_400, Some("day")),
        (604_800, Some("week")),
        (60, None),
    ] {
        let limit = limit_of(GrabCap { grabs: 2, window });
        assert_eq!(limit.map(|limit| limit.per), per.map(str::to_owned));
    }
}

#[tokio::test]
async fn a_filter_somebody_made_is_read_with_what_a_copy_of_it_would_leave_behind() {
    let mut unnamed = by_hand("8", true);
    unnamed.set = None;
    let watcher = Watched::with(vec![by_hand("7", true), unnamed]);
    let holds = holds_of(&watcher).await;
    assert!(holds.is_ok_and(|holds| matches!(
        holds.filters.as_slice(),
        [Seen { ours: false, beyond: 2, id, .. }, Seen { id: none, .. }]
            if id == "7" && none.is_empty()
    )));
    watcher.silent(&["choices"]);
    assert!(holds_of(&watcher).await.is_err());
}

#[test]
fn a_copy_says_how_its_original_stands_in_the_watcher() {
    let ctx = machine("reading-original");
    let mut rule = crate::test_support::an_announce_rule("films");
    rule.original = Some(AnnounceOriginal {
        id: "7".to_owned(),
        name: "by hand".to_owned(),
        was_on: true,
    });
    kept_as(&ctx, &rule);
    let state = |held: Option<&[AnnounceFilter]>| {
        let read = own(&ctx, held);
        read.into_iter()
            .find_map(|(kept, _)| kept.original.map(|original| original.state))
    };
    assert_eq!(state(None), Some(OriginalState::Unread));
    assert_eq!(state(Some(&[])), Some(OriginalState::Gone));
    assert_eq!(state(Some(&[by_hand("7", true)])), Some(OriginalState::On));
    assert_eq!(
        state(Some(&[by_hand("7", false)])),
        Some(OriginalState::Off)
    );
}
