use lemonfiber_ports::service::{
    AnnounceDecision, AnnounceDestinations, AnnounceReplay, Announcing as _, Handed, OriginalSwitch,
};

use super::{by_hand, Watched};

#[tokio::test]
async fn a_watcher_with_nothing_to_say_says_so_of_everything_but_its_filters() {
    let watcher = Watched::with(vec![by_hand("7", true)]);
    let replayed = AnnounceReplay {
        line: "a line".to_owned(),
        tracker: "tracker".to_owned(),
        filter: None,
    };
    let given = AnnounceDestinations {
        dry_run: false,
        destinations: Vec::new(),
    };
    assert!(watcher.channels().await.is_ok_and(|all| all.is_empty()));
    assert!(watcher.held().await.is_ok_and(|all| all.is_empty()));
    assert!(watcher.unparsed().await.is_ok_and(|none| none.lines == 0));
    assert!(watcher.destinations().await.is_ok_and(|all| all.is_empty()));
    assert!(watcher.reload().await.is_ok_and(|all| all.len() == 1));
    let decided = watcher.replay(&replayed).await;
    assert!(decided.is_ok_and(|decided| decided == AnnounceDecision::Unparsed));
    let tested = watcher.test_line("a filter").await;
    assert!(tested.is_ok_and(|tested| tested.is_none()));
    let handed = watcher.use_destinations(&given).await;
    assert!(handed.is_ok_and(|handed| handed == Handed::Unchanged));
}

#[tokio::test]
async fn a_deaf_watcher_answers_a_switch_and_switches_nothing() {
    let watcher = Watched::with(vec![by_hand("7", true)]);
    let off = OriginalSwitch {
        id: "7".to_owned(),
        enabled: false,
        made_into: "a".to_owned(),
    };
    watcher.deaf(true);
    assert!(watcher
        .switch_original(&off)
        .await
        .is_ok_and(|standing| standing.there && standing.enabled));
    watcher.deaf(false);
    assert!(watcher
        .switch_original(&off)
        .await
        .is_ok_and(|standing| standing.there && !standing.enabled));
}
