use std::collections::BTreeSet;
use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::ports::Stopped;

use super::{forget_settled, settled, Library, SETTLING};
use crate::app::Ctx;
use crate::ports::media::Kind;
use crate::ports::service::{FoundItem, SubtitledItem};
use crate::test_support::a_context;
use crate::test_support::adapted::{answered, asked_at, refusing, taken, unavailable};
use crate::test_support::curators::{self, curating, TELEVISION};
use crate::test_support::subtitles::{self, operation, unsupported, watching_at};

const HOUR: u64 = SETTLING.as_secs();

fn ids(held: &[i64]) -> BTreeSet<i64> {
    held.iter().copied().collect()
}

fn items(held: &[i64]) -> Answer {
    let found: Vec<FoundItem> = held
        .iter()
        .map(|id| FoundItem {
            id: *id,
            title: format!("title {id}"),
            year: None,
            monitored: true,
            has_file: Some(true),
        })
        .collect();
    answered(&found)
}

fn stack(name: &str) -> Ctx {
    curators::reaching(scratch(name), &[TELEVISION, subtitles::MOVED])
}

fn unmoved(name: &str) -> Ctx {
    curators::reaching(scratch(name), &[TELEVISION])
}

fn scratch(name: &str) -> Ctx {
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named(name);
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let env = dir.join(".env");
    let _ = std::fs::write(&env, "");
    let mut ctx = a_context().holding(dir_scratch).build();
    ctx.settings.env_file = Some(env);
    ctx.settings.stack_dir = Some(dir.join("data").join("stack"));
    ctx
}

fn television_at(ctx: &Ctx) -> (String, u16) {
    let found = crate::seed::run::settled_fillers(ctx).and_then(|fillers| {
        super::super::watching(&fillers)
            .into_iter()
            .flat_map(|one| one.curators)
            .find_map(|(_, which, at)| (which == Kind::Tv).then(|| (at.host.clone(), at.port)))
    });
    assert!(found.is_some(), "the finder watches no television curator");
    found.unwrap_or_default()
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
    http.requests()
        .iter()
        .filter(|one| one.url.ends_with(curating(TELEVISION, "library")))
        .count()
}

#[test]
fn a_first_read_misses_nothing() {
    let (library, due) = settled(&Library::default(), ids(&[1, 2]), HOUR);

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
    let (missed, due) = settled(&first, ids(&[1]), HOUR);
    assert!(due.is_empty());
    assert_eq!(missed.missed.get(&2), Some(&HOUR));

    let (early, due) = settled(&missed, ids(&[1]), 2 * HOUR - 1);
    assert!(due.is_empty());
    assert_eq!(early.missed.get(&2), Some(&HOUR));

    let (_, due) = settled(&early, ids(&[1]), 2 * HOUR);
    assert_eq!(due, [2]);
}

#[test]
fn an_item_read_again_is_missed_no_longer() {
    let missed = Library {
        held: ids(&[1]),
        missed: [(2, HOUR)].into(),
    };

    let (library, due) = settled(&missed, ids(&[1, 2]), 3 * HOUR);

    assert!(library.missed.is_empty());
    assert!(due.is_empty());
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
            id: 2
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
async fn a_finder_speaking_no_contract_is_left_alone() {
    let ctx = unmoved("forgetting-unspoken");
    let http = finder(
        &("sonarr".to_owned(), 8989),
        vec![items(&[1, 2]), items(&[1])],
        vec![taken()],
    );

    passes(&ctx, &http, &[1, 2, 3]).await;

    assert_eq!(library_reads(&http), 0);
    assert!(forgotten(&http).is_empty());
}
