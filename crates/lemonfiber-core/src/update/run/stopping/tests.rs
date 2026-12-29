use std::sync::Arc;

use lemonfiber_fixtures::support::Reporting;

use super::super::moving::{Moved, Read};
use super::{missed, now, ran, Missed};
use crate::app::plugins::MoveOffered;
use crate::ports::docker::{Health, Lifecycle};
use crate::test_support::{a_context, env_at, media};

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
    }
}

/// An update that makes no backup stops only what its moves in place take the place of, and
/// one that takes nothing stops nothing.
#[tokio::test]
async fn an_update_without_a_backup_stops_only_what_it_moves() {
    let ctx = a_context()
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

/// What the household misses is told of the media server it watches on only where that is among
/// what stops.
#[tokio::test]
async fn nobody_watches_only_where_the_media_server_itself_stops() {
    let env_file = env_at("missed", "a-password");
    let ctx = a_context()
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(env_file.with_file_name("data").join("stack")),
            ..crate::config::Settings::default()
        })
        .holding(env_file)
        .build();
    let ctx = media::reaching(ctx);

    let stopped = ["jellyfin".to_owned(), "sonarr".to_owned()];
    assert_eq!(missed(&ctx, &stopped).watching.as_deref(), Some("jellyfin"));
    assert_eq!(missed(&ctx, &stopped[1..]), Missed::default());
}
