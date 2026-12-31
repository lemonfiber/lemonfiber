use std::sync::Arc;

use lemonfiber_fixtures::support::Reporting;

use super::super::moving::{Moved, Read};
use super::{now, ran};
use crate::app::plugins::MoveOffered;
use crate::ports::docker::{Health, Lifecycle};

/// The curator's move in place, read.
fn moving() -> Read {
    Read {
        offered: MoveOffered {
            plugin: "sonarr".to_owned(),
            service: "sonarr".to_owned(),
            configured_by: None,
            from: None,
            shipped_in: None,
            withdrawn: None,
            changes: Vec::new(),
            interrupts: Vec::new(),
            taking: Vec::new(),
            reaching: Vec::new(),
            approvals: Vec::new(),
        },
        agreement: Ok("its-install".to_owned()),
        taking: Vec::new(),
        reaching: Vec::new(),
        approvals: Vec::new(),
        standing: Vec::new(),
        changes: Vec::new(),
        interrupts: vec!["sonarr".to_owned()],
        watched: None,
    }
}

/// The curator's move in place, `taken` or not.
fn moved(taken: bool) -> Moved {
    Moved {
        plugin: "sonarr".to_owned(),
        service: "sonarr".to_owned(),
        from: None,
        taken,
        why: None,
        unsettled: Vec::new(),
        watched: None,
    }
}

/// An update that makes no backup stops only what its moves in place take the place of, and
/// one that takes nothing stops nothing.
#[tokio::test]
async fn an_update_without_a_backup_stops_only_what_it_moves() {
    let ctx = crate::test_support::a_context()
        .engine(Arc::new(Reporting::holding(
            &["jellyfin", "sonarr"],
            Lifecycle::Running,
            Health::Healthy,
        )))
        .build();

    assert_eq!(now(&ctx, false, &[moving()]).await, ["sonarr"]);
    assert_eq!(now(&ctx, true, &[]).await, ["jellyfin", "sonarr"]);
    assert!(now(&ctx, false, &[]).await.is_empty());
}

/// What a run stopped is what it stopped for its backup, and without one what the moves it took
/// stopped.
#[test]
fn a_run_says_what_it_stopped_and_not_what_it_left_running() {
    let told = ["sonarr".to_owned()];
    let every = vec!["jellyfin".to_owned(), "sonarr".to_owned()];

    assert_eq!(ran(every.clone(), &told, &[moved(false)]), every);
    assert_eq!(ran(Vec::new(), &told, &[moved(true)]), told);
    assert!(ran(Vec::new(), &told, &[moved(false)]).is_empty());
}
