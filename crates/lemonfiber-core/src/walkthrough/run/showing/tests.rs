use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::http::{Answer, Fake as Transport};
use lemonfiber_fixtures::ports::Ticking;
use lemonfiber_fixtures::shelved::Shelf;

use super::super::fixtures::{ctx_library_only, ctx_watching, Fake, Listening};
use super::super::walk::Walk;
use super::{holds, shown, AGAIN, LONGEST};
use crate::app::Ctx;
use crate::ports::media::TitleKind;
use crate::test_support::media;
use crate::walkthrough::Step;

/// `ctx` with this much patience, its clock moving five seconds on each reading.
fn patient(mut ctx: Ctx, patience: Duration) -> Ctx {
    ctx.seams.clock = Arc::new(Ticking::by(AGAIN));
    ctx.patience = patience;
    ctx
}

/// Whether `shelf` shows a film to a walk over `ctx`, what the walk said, and how long it
/// slept.
async fn waited(ctx: &Ctx, shelf: &Shelf, kinds: &[TitleKind]) -> (bool, Vec<String>, Duration) {
    let heard = Listening::default();
    let began = tokio::time::Instant::now();
    let found = shown(&mut Walk::new(ctx, &heard), shelf, kinds, "Sintel").await;
    let said = heard.lines().into_iter().map(|line| line.detail).collect();
    (found, said, began.elapsed())
}

/// How often the media server was asked to look, and how often what it shows after that.
fn scanned_then_looked(asked: &Transport) -> (usize, usize) {
    let urls: Vec<String> = asked.requests().into_iter().map(|one| one.url).collect();
    let after = urls
        .iter()
        .skip_while(|url| !url.contains(media::serve("rescan")));
    (
        after
            .clone()
            .filter(|url| url.contains(media::serve("rescan")))
            .count(),
        after
            .filter(|url| url.contains(media::serve("has_item")))
            .count(),
    )
}

#[tokio::test]
async fn what_a_walk_imported_is_scanned_for_before_it_is_looked_for() {
    let mut ctx = ctx_watching(&Fake::default());
    let asked = Fake::default().transport();
    ctx.seams.http = asked.clone();
    let report = crate::app::walkthrough(&ctx, Some("Sintel"), &Listening::default()).await;

    assert!(report.is_ok_and(|report| report.stopped.is_none()));
    assert_eq!(scanned_then_looked(&asked), (1, 1));
}

#[tokio::test(start_paused = true)]
async fn what_the_server_shows_at_once_is_not_waited_for() {
    let ctx = patient(ctx_watching(&Fake::default()), LONGEST);
    let (found, said, slept) =
        waited(&ctx, &Shelf::holding(Some(true)), &[TitleKind::Movies]).await;
    assert!(found);
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(slept, Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn a_server_that_never_shows_it_is_waited_for_two_minutes_and_said_so_once() {
    let ctx = patient(ctx_watching(&Fake::default()), LONGEST * 2);
    for shelf in [Shelf::holding(Some(false)), Shelf::holding(None)] {
        let (found, said, slept) = waited(&ctx, &shelf, &[TitleKind::Movies]).await;
        assert!(!found);
        assert_eq!(
            said,
            ["waiting up to 2m for the media server to show it; leaving now undoes nothing"]
        );
        assert!(
            slept >= LONGEST.saturating_sub(AGAIN) && slept <= LONGEST,
            "{slept:?}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_run_told_to_wait_less_waits_less_here_too() {
    let ctx = patient(ctx_watching(&Fake::default()), Duration::from_secs(20));
    let (found, said, slept) =
        waited(&ctx, &Shelf::holding(Some(false)), &[TitleKind::Movies]).await;
    assert!(!found);
    assert!(
        said.iter().any(|line| line.contains("up to 20s")),
        "{said:?}"
    );
    assert!(slept <= Duration::from_secs(20), "{slept:?}");
}

#[tokio::test(start_paused = true)]
async fn a_server_serving_no_kind_of_title_is_not_waited_for() {
    let ctx = patient(ctx_watching(&Fake::default()), LONGEST);
    let (found, said, slept) = waited(&ctx, &Shelf::holding(Some(true)), &[]).await;
    assert!(!found);
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(slept, Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn a_title_the_server_shows_only_after_it_has_looked_ends_the_walk_as_there() {
    let mut ctx = patient(ctx_library_only(&Fake::default()), LONGEST);
    let asked = Transport::by_path_in_turn(vec![
        (media::serve("rescan"), vec![Answer::reply(200, "null")]),
        (
            media::serve("has_item"),
            vec![
                Answer::reply(200, "false"),
                Answer::reply(200, "false"),
                Answer::reply(200, "true"),
            ],
        ),
    ]);
    ctx.seams.http = asked.clone();
    let heard = Listening::default();
    let report = crate::app::walkthrough(&ctx, Some("Sintel"), &heard).await;

    assert_eq!(scanned_then_looked(&asked), (1, 3));

    assert!(report.is_ok_and(|report| report.stopped.is_none()));
    let lines = heard.lines();
    assert_eq!(lines.last().map(|line| line.step), Some(Step::Available));
    assert!(
        lines
            .iter()
            .any(|line| line.detail.starts_with("waiting up to")),
        "{lines:?}"
    );
}

#[tokio::test]
async fn a_library_holding_one_kind_of_title_it_serves_is_found_holding_it_whichever_kind_it_is() {
    for kind in TitleKind::ALL {
        assert!(
            holds(&Shelf::holding_only(kind), &TitleKind::ALL, "").await,
            "{kind:?}"
        );
        assert!(
            holds(&Shelf::holding_only(kind), &[kind], "").await,
            "{kind:?}"
        );
    }
}

#[tokio::test]
async fn a_server_is_not_asked_for_a_kind_it_does_not_serve() {
    let books = Shelf::holding_only(TitleKind::Books);
    assert!(!holds(&books, &[TitleKind::Audiobooks, TitleKind::Podcasts], "").await);
}

#[tokio::test]
async fn a_server_serving_no_kind_of_title_is_found_holding_nothing() {
    assert!(!holds(&Shelf::holding(Some(true)), &[], "").await);
}
