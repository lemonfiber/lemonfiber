use std::collections::BTreeSet;
use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::mounted::Drive;
use lemonfiber_fixtures::ports::{Following, Stopped};

use super::super::testing::{items, older, stack, television_at, unwatching};
use super::{Library, forget_settled, settled};
use crate::app::{Command, Ctx, dispatch, supervise};
use crate::ports::filesystem::Presence;
use crate::ports::media::Kind;
use crate::ports::service::{CuratorId, FoundItem, SubtitledItem};
use crate::test_support::adapted::{answered, asked_at, refusing, running, taken, unavailable};
use crate::test_support::curators::{TELEVISION, curating};
use crate::test_support::subtitles::{self, operation, unsupported, watching_at};

const HOUR: u64 = crate::instant::HOUR;

fn ids(held: &[i64]) -> BTreeSet<CuratorId> {
    held.iter().copied().map(CuratorId::integer).collect()
}

fn finder(watched: &(String, u16), libraries: Vec<Answer>, forgets: Vec<Answer>) -> Arc<Fake> {
    Fake::by_path_in_turn(vec![
        (curating(TELEVISION, "library"), libraries),
        (
            operation("watching"),
            vec![answered(&watching_at(&watched.0, watched.1))],
        ),
        (operation("forget"), forgets),
        ("", vec![refusing()]),
    ])
}

async fn passes(ctx: &Ctx, http: &Arc<Fake>, hours: &[u64]) {
    for hour in hours {
        let mut at = ctx.clone().with_http(http.clone());
        at.seams.clock = Stopped::into_today(hour * HOUR);
        forget_settled(&at).await;
    }
}

fn forgotten(http: &Fake) -> Vec<SubtitledItem> {
    asked_at(&http.requests(), operation("forget"))
        .into_iter()
        .filter_map(|asked| serde_json::from_value(asked.get("item")?.clone()).ok())
        .collect()
}

fn library_reads(http: &Fake) -> usize {
    asks_of(http, curating(TELEVISION, "library"))
}

fn asks_of(http: &Fake, path: &str) -> usize {
    http.requests()
        .iter()
        .filter(|one| one.url.ends_with(path))
        .count()
}

#[test]
fn a_first_read_misses_nothing() {
    let (library, due) = settled(&Library::default(), ids(&[1, 2]), HOUR, HOUR);

    assert_eq!(library.held, ids(&[1, 2]));
    assert!(library.missed.is_empty());
    assert!(due.is_empty());
}

#[test]
fn an_item_is_due_only_once_two_reads_an_hour_apart_lack_it() {
    let first = Library {
        held: ids(&[1, 2]),
        ..Library::default()
    };
    let (missed, due) = settled(&first, ids(&[1]), HOUR, HOUR);
    assert!(due.is_empty());
    assert_eq!(missed.missed.get(&CuratorId::from(2)), Some(&HOUR));

    let (early, due) = settled(&missed, ids(&[1]), 2 * HOUR - 1, HOUR);
    assert!(due.is_empty());
    assert_eq!(early.missed.get(&CuratorId::from(2)), Some(&HOUR));

    let (_, due) = settled(&early, ids(&[1]), 2 * HOUR, HOUR);
    assert_eq!(due, [CuratorId::from(2)]);
}

#[test]
fn an_item_read_again_is_missed_no_longer() {
    let missed = Library {
        held: ids(&[1]),
        missed: [(CuratorId::from(2), HOUR)].into(),
    };

    let (library, due) = settled(&missed, ids(&[1, 2]), 3 * HOUR, HOUR);

    assert!(library.missed.is_empty());
    assert!(due.is_empty());
}

#[test]
fn a_kept_library_lists_each_missed_id_in_the_form_its_curator_answered_it() {
    let kept = Library {
        held: ids(&[1]),
        missed: [
            (CuratorId::integer(2), HOUR),
            (CuratorId::from("5f0c3b8e"), HOUR),
        ]
        .into(),
    };

    let written = serde_json::to_value(&kept).ok();
    let read = written
        .clone()
        .and_then(|value| serde_json::from_value::<Library>(value).ok());

    assert_eq!(
        written,
        Some(serde_json::json!({
            "held": [1],
            "missed": [[2, HOUR], ["5f0c3b8e", HOUR]],
        }))
    );
    assert_eq!(
        read.map(|library| library
            .missed
            .keys()
            .map(CuratorId::answered_as_integer)
            .collect::<Vec<_>>()),
        Some(vec![true, false])
    );
}

#[test]
fn a_library_an_earlier_build_kept_by_id_reads_each_key_as_the_json_it_was_written_as() {
    let read = serde_json::from_value::<Library>(serde_json::json!({
        "held": [1],
        "missed": { "2": HOUR, "5f0c3b8e": 2 * HOUR },
    }))
    .ok();

    assert_eq!(
        read.map(|library| library
            .missed
            .into_iter()
            .map(|(id, at)| (id.as_str().to_owned(), id.answered_as_integer(), at))
            .collect::<Vec<_>>()),
        Some(vec![
            ("2".to_owned(), true, HOUR),
            ("5f0c3b8e".to_owned(), false, 2 * HOUR),
        ])
    );
}

#[tokio::test]
async fn an_item_gone_from_two_reads_an_hour_apart_is_forgotten() {
    let ctx = stack("forgetting-removed");
    let http = finder(
        &television_at(&ctx),
        vec![items(&[1, 2]), items(&[1])],
        vec![taken()],
    );

    passes(&ctx, &http, &[1, 2]).await;
    assert!(forgotten(&http).is_empty());

    passes(&ctx, &http, &[3, 4]).await;
    assert_eq!(
        forgotten(&http),
        [SubtitledItem {
            which: Kind::Tv,
            id: lemonfiber_ports::service::CuratorId::from(2),
            episode: None,
        }]
    );
}

/// A finder removes the files it placed and leaves every other, so no more than that is said.
#[tokio::test]
async fn a_forgotten_item_is_said_to_have_lost_the_subtitles_placed_for_it_alone() {
    let ctx = stack("forgetting-said");
    let http = finder(
        &television_at(&ctx),
        vec![items(&[1, 2]), items(&[1])],
        vec![taken()],
    );
    let heard = Arc::new(Heard::default());
    let ctx = ctx.with_narrator(heard.clone());

    passes(&ctx, &http, &[1, 2, 3, 4]).await;

    let said: Vec<String> = heard
        .said()
        .into_iter()
        .filter(|line| line.contains("subtitles"))
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said.iter()
            .all(|line| line.contains("removed the subtitles it had placed for item 2,"))
    );
}

#[tokio::test]
async fn an_item_its_curator_files_by_text_is_not_forgotten_through_an_older_finder() {
    let ctx = older("forgetting-text-id");
    let library = |held: &[&CuratorId]| {
        answered(
            &held
                .iter()
                .map(|id| FoundItem {
                    id: (*id).clone(),
                    title: "title".to_owned(),
                    year: None,
                    monitored: true,
                    has_file: Some(true),
                    reference: None,
                })
                .collect::<Vec<_>>(),
        )
    };
    let (kept, numbered, named) = (
        CuratorId::integer(1),
        CuratorId::integer(2),
        CuratorId::from("5f0c3b8e"),
    );
    let http = finder(
        &television_at(&ctx),
        vec![library(&[&kept, &numbered, &named]), library(&[&kept])],
        vec![taken()],
    );

    passes(&ctx, &http, &[1, 2, 3, 4]).await;

    assert_eq!(
        forgotten(&http),
        [SubtitledItem {
            which: Kind::Tv,
            id: numbered,
            episode: None,
        }]
    );
}

#[tokio::test]
async fn an_empty_read_and_a_partial_read_forget_nothing() {
    let ctx = stack("forgetting-hiccup");
    let http = finder(
        &television_at(&ctx),
        vec![items(&[1, 2]), items(&[]), items(&[1]), items(&[1, 2])],
        vec![taken()],
    );

    passes(&ctx, &http, &[1, 2, 3, 4, 5, 6]).await;

    assert!(forgotten(&http).is_empty(), "{:?}", forgotten(&http));
    assert_eq!(library_reads(&http), 6);
}

#[tokio::test]
async fn the_libraries_are_read_once_an_hour() {
    let ctx = stack("forgetting-paced");
    let http = finder(&television_at(&ctx), vec![items(&[1])], vec![taken()]);

    for seconds in [HOUR, 2 * HOUR - 1] {
        let mut at = ctx.clone().with_http(http.clone());
        at.seams.clock = Stopped::into_today(seconds);
        forget_settled(&at).await;
    }

    assert_eq!(library_reads(&http), 1);
}

#[tokio::test]
async fn a_curator_the_finder_watches_elsewhere_is_left_alone() {
    let ctx = stack("forgetting-elsewhere");
    let http = finder(
        &("elsewhere".to_owned(), 1),
        vec![items(&[1, 2]), items(&[1])],
        vec![taken()],
    );

    passes(&ctx, &http, &[1, 2, 3, 4]).await;

    assert_eq!(library_reads(&http), 0);
    assert!(forgotten(&http).is_empty());
}

#[tokio::test]
async fn a_failed_forget_is_asked_again_at_the_next_read() {
    let ctx = stack("forgetting-failed");
    let http = finder(
        &television_at(&ctx),
        vec![items(&[1, 2]), items(&[1])],
        vec![unavailable(), taken()],
    );

    passes(&ctx, &http, &[1, 2, 3, 4, 5]).await;

    assert_eq!(forgotten(&http).len(), 2, "{:?}", forgotten(&http));
}

#[tokio::test]
async fn a_finder_that_cannot_forget_is_asked_once_a_read() {
    let ctx = stack("forgetting-unsupported");
    let http = finder(
        &television_at(&ctx),
        vec![items(&[1, 2, 3]), items(&[1])],
        vec![unsupported()],
    );

    passes(&ctx, &http, &[1, 2, 3]).await;

    assert_eq!(forgotten(&http).len(), 1, "{:?}", forgotten(&http));
}

#[tokio::test]
async fn a_rehearsal_reads_nothing() {
    let mut ctx = stack("forgetting-rehearsed");
    let http = finder(&television_at(&ctx), vec![items(&[1])], vec![taken()]);
    ctx.dry_run = true;

    passes(&ctx, &http, &[1]).await;

    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn a_stack_that_will_not_read_is_left_alone() {
    let ctx = stack("forgetting-unread");
    let http = finder(&television_at(&ctx), vec![items(&[1])], vec![taken()]);
    let mut before = ctx.clone().with_http(http.clone());
    before.seams.clock = Stopped::at(HOUR);

    forget_settled(&before).await;

    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn a_stack_whose_finder_watches_no_curator_reads_no_library() {
    let ctx = unwatching("forgetting-unwatching");
    let fillers = crate::seed::run::settled_fillers(&ctx);
    assert!(
        fillers
            .as_ref()
            .is_some_and(|fillers| fillers.service(subtitles::ADAPTER).is_some()
                && super::super::watching(fillers).is_empty())
    );
    let http = finder(
        &("sonarr".to_owned(), 8989),
        vec![items(&[1, 2]), items(&[1])],
        vec![taken()],
    );

    passes(&ctx, &http, &[1, 2, 3]).await;

    assert_eq!(library_reads(&http), 0);
    assert!(forgotten(&http).is_empty());
}

#[tokio::test]
async fn a_finder_that_cannot_be_asked_is_left_alone() {
    let mut ctx = stack("forgetting-finder-stopped");
    ctx.seams.engine = Arc::new(running(&[TELEVISION]));
    let http = finder(
        &television_at(&ctx),
        vec![items(&[1, 2]), items(&[1])],
        vec![taken()],
    );

    passes(&ctx, &http, &[1, 2, 3]).await;

    assert_eq!(library_reads(&http), 0);
    assert!(forgotten(&http).is_empty());
}

#[tokio::test]
async fn a_watch_the_finder_will_not_say_forgets_nothing() {
    let ctx = stack("forgetting-watch-refused");
    let http = Fake::by_path(vec![
        (operation("watching"), refusing()),
        (operation("forget"), taken()),
        ("", refusing()),
    ]);

    passes(&ctx, &http, &[1, 2, 3]).await;

    assert_eq!(asks_of(&http, operation("watching")), 3);
    assert_eq!(library_reads(&http), 0);
    assert!(forgotten(&http).is_empty());
}

#[tokio::test]
async fn a_library_that_will_not_read_forgets_nothing() {
    let ctx = stack("forgetting-library-refused");
    let http = finder(&television_at(&ctx), vec![refusing()], vec![taken()]);

    passes(&ctx, &http, &[1, 2, 3]).await;

    assert_eq!(library_reads(&http), 3);
    assert!(forgotten(&http).is_empty());
}

#[tokio::test]
async fn a_curator_that_cannot_be_asked_forgets_nothing() {
    let mut ctx = stack("forgetting-curator-stopped");
    ctx.seams.engine = Arc::new(running(&[subtitles::MOVED]));
    let http = finder(
        &television_at(&ctx),
        vec![items(&[1, 2]), items(&[1])],
        vec![taken()],
    );

    passes(&ctx, &http, &[1, 2, 3]).await;

    assert_eq!(asks_of(&http, operation("watching")), 3);
    assert_eq!(library_reads(&http), 0);
    assert!(forgotten(&http).is_empty());
}

#[tokio::test]
async fn the_settle_interval_the_operator_records_paces_the_reads_and_the_forgetting() {
    const QUARTER: u64 = 15 * crate::instant::MINUTE;
    let ctx = stack("forgetting-settle-recorded");
    if let Some(env) = ctx.settings.env_file.as_deref() {
        let settings = env.with_file_name(crate::config::paths::SETTINGS);
        let recorded = crate::settings::store::recorded(
            &settings,
            &[(crate::settings::own::SUBTITLE_SETTLE.0, Some("15"))].into(),
        );
        assert!(recorded.is_ok());
    }
    let http = finder(
        &television_at(&ctx),
        vec![items(&[1, 2]), items(&[1])],
        vec![taken()],
    );

    for seconds in [QUARTER, 2 * QUARTER - 1, 2 * QUARTER, 3 * QUARTER] {
        let mut at = ctx.clone().with_http(http.clone());
        at.seams.clock = Stopped::into_today(seconds);
        forget_settled(&at).await;
    }

    assert_eq!(library_reads(&http), 3);
    assert_eq!(
        forgotten(&http),
        [SubtitledItem {
            which: Kind::Tv,
            id: lemonfiber_ports::service::CuratorId::from(2),
            episode: None,
        }]
    );
}

/// The guard itself reads the libraries an hour apart while its drive holds, and asks for the
/// forgetting at the second read that misses the item, no sooner.
#[tokio::test(start_paused = true)]
async fn the_guard_reads_the_libraries_and_forgets_what_settled_gone() {
    const LOOKS_AN_HOUR: usize = 12;
    let every = std::time::Duration::from_secs(HOUR / 12);
    for (name, hours, reads, gone) in [
        ("forgetting-guard-early", 2, 2, 0),
        ("forgetting-guard", 3, 3, 1),
    ] {
        let mut ctx = stack(name);
        let http = finder(
            &television_at(&ctx),
            vec![items(&[1, 2]), items(&[1])],
            vec![taken()],
        );
        ctx.settings.data_root = Some("/data".into());
        ctx.seams.clock = Following::started();
        let ctx = ctx.with_http(http.clone());
        // One look before the watch begins, and the last of the hour is the next hour's read.
        let drive = Drive::playing(vec![Presence::On(9); hours * LOOKS_AN_HOUR]);

        let report = supervise(&ctx, &drive, &["tv".to_owned()], every).await;

        assert!(report.is_ok_and(|report| report.reason.contains("no longer present")));
        assert_eq!(library_reads(&http), reads, "{name}");
        assert_eq!(forgotten(&http).len(), gone, "{name}");
        assert!(
            forgotten(&http)
                .iter()
                .all(|item| item.id == CuratorId::from(2)),
            "{name}"
        );
    }
}

/// A seed pass made once the item is due forgets nothing: that is the guard's alone.
#[tokio::test(start_paused = true)]
async fn a_seed_pass_forgets_nothing() {
    let ctx = stack("forgetting-seeded");
    let http = finder(
        &television_at(&ctx),
        vec![items(&[1, 2]), items(&[1])],
        vec![taken()],
    );
    passes(&ctx, &http, &[1, 2]).await;
    let mut due = ctx.clone().with_http(http.clone());
    due.seams.clock = Stopped::into_today(3 * HOUR);

    assert!(dispatch(Command::Seed, &due).await.is_ok());
    assert!(forgotten(&http).is_empty(), "{:?}", forgotten(&http));

    forget_settled(&due).await;
    assert_eq!(forgotten(&http).len(), 1, "{:?}", forgotten(&http));
}
