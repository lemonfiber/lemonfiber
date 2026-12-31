//! Undoing an ask for music, through the whole command: it deletes files, so it says how
//! many, takes a yes of its own, and says afterwards what became of them.

use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake as Transport};
use lemonfiber_fixtures::ports::Stopped;
use lemonfiber_fixtures::remembering::Remembering;
use lemonfiber_fixtures::typing::Typing;
use lemonfiber_fixtures::walking::Walking;

use super::flows::{asked, candidate, ctx, curator, journalled, kept, sent, the_house, ALBUM};
use crate::app::putting_back::{Agreed, Became, Reversal, EVERYTHING};
use crate::app::{claimed, dispatch, released, Command, Ctx, Outcome};
use crate::collected::store::Standing;
use crate::error::codes::undo::{DELETES_FILES, DELETION_MOVED};
use crate::error::Problem;
use crate::ports::occupancy::Occupant;
use crate::ports::service::CandidateState;
use crate::test_support::adapted::{answered, taken, unavailable};
use crate::wishing::tests::{account, call};

/// The folder the curator holds the album in, as it sees it.
const SEEN: &str = "/data/media/music/Miles Davis/Kind of Blue";

/// `many` files of one mebibyte in the folder the curator holds the album in.
fn holding(many: u32) -> Vec<Occupant> {
    (0..many)
        .map(|track| Occupant {
            path: PathBuf::from(format!(
                "/srv/data/media/music/Miles Davis/Kind of Blue/{track}.flac"
            )),
            bytes: 1 << 20,
            identity: None,
        })
        .collect()
}

/// A house whose curator was asked for an album and says since that its files are `at`, on a
/// machine whose disk holds in turn what `disk` says.
async fn asked_for(at: Answer, disk: Vec<Vec<Occupant>>, tag: &str) -> (Arc<Transport>, Ctx) {
    let transport = the_house(vec![
        call("requesting", account(true)),
        curator(
            "candidate",
            answered(&Some(candidate(CandidateState::MayAsk))),
        ),
        curator("files", at),
        curator("remove", taken()),
    ]);
    let ctx = ctx(&transport, tag).with_occupancy(Walking::in_turn(disk));
    if let Some(env) = ctx.settings.env_file.as_deref() {
        let held = std::fs::read_to_string(env).unwrap_or_default();
        let _ = std::fs::write(env, format!("{held}\nDATA_ROOT=/srv/data\n"));
    }
    let _ = asked(&ctx, "Ada", ALBUM).await;
    (transport, ctx)
}

fn seen() -> Answer {
    answered(&vec![SEEN.to_owned()])
}

/// Undo the ask, having said `agreed` to its files.
async fn undone(ctx: &Ctx, agreed: Agreed) -> Result<Reversal, Box<Problem>> {
    let run = journalled(ctx).first().map(|change| change.at);
    match dispatch(Command::Undo { run, agreed }, ctx).await {
        Ok(Outcome::Undo(reversal)) => Ok(reversal),
        Ok(_) => Ok(Reversal::default()),
        Err(problem) => Err(problem),
    }
}

fn code_of(undone: &Result<Reversal, Box<Problem>>) -> Option<&str> {
    undone.as_ref().err().map(|problem| problem.code.as_str())
}

/// What each title's files became, as a report says it.
fn became(undone: &Result<Reversal, Box<Problem>>) -> Vec<Option<Became>> {
    undone
        .iter()
        .flat_map(|report| &report.deletes)
        .map(|one| one.became.clone())
        .collect()
}

#[tokio::test]
async fn an_undo_that_deletes_files_is_refused_where_nobody_said_yes() {
    let (transport, ctx) = asked_for(seen(), vec![holding(12)], "undo-unasked").await;

    let refused = undone(&ctx, Agreed::Unasked).await;

    assert_eq!(code_of(&refused), Some(DELETES_FILES.as_str()));
    let said = format!("{refused:?}");
    assert!(
        said.contains("Kind of Blue: 12 files, 12.0 MiB") && said.contains(EVERYTHING),
        "{said}"
    );
    assert_eq!(sent(&transport, "remove"), 0);
    assert_eq!(kept(&ctx), [("music-1".to_owned(), Standing::Sent)]);
}

#[tokio::test(start_paused = true)]
async fn a_rehearsed_undo_names_the_files_and_the_offer_that_deletes_them_once() {
    let disk = vec![holding(12), holding(12), holding(12), Vec::new()];
    let (transport, mut ctx) = asked_for(seen(), disk, "undo-offered").await;
    ctx.seams.clock = Stopped::into_today(60);

    let read = undone(&ctx.clone().rehearsing(), Agreed::Unasked)
        .await
        .unwrap_or_default();
    assert_eq!(
        read.deletes
            .iter()
            .map(|one| (one.title.as_str(), one.files, one.became.clone()))
            .collect::<Vec<_>>(),
        [("Kind of Blue", Some(12), None)]
    );
    assert_eq!(sent(&transport, "remove"), 0);

    let offer = Agreed::Offer(read.offer.unwrap_or_default());
    let put_back = undone(&ctx, offer.clone()).await;

    assert_eq!(became(&put_back), [Some(Became::Gone)], "{put_back:?}");
    assert!(put_back.is_ok_and(|report| report.offer.is_none() && report.left.is_empty()));
    assert_eq!(sent(&transport, "remove"), 1);
    assert!(kept(&ctx).is_empty());

    let again = undone(&ctx, offer).await;

    assert_eq!(code_of(&again), Some(DELETION_MOVED.as_str()));
    assert_eq!(sent(&transport, "remove"), 1);
}

#[tokio::test(start_paused = true)]
async fn files_a_curator_kept_are_said_to_be_there_still_and_the_history_says_so() {
    let disk = vec![holding(12), holding(3)];
    let (_, ctx) = asked_for(seen(), disk, "undo-kept").await;
    let marked = |ctx: &Ctx| {
        crate::app::history::history(ctx)
            .map(|report| {
                report
                    .changes
                    .iter()
                    .map(|change| (change.deletes_files, change.did.clone()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    assert!(matches!(marked(&ctx).as_slice(), [(true, _)]));

    let put_back = undone(&ctx, Agreed::Standing).await;

    assert_eq!(
        became(&put_back),
        [Some(Became::Kept {
            files: 3,
            bytes: 3 << 20
        })]
    );
    let after = marked(&ctx);
    assert!(
        matches!(after.as_slice(), [(false, said), (false, _)]
            if said.contains("3 files, 3.0 MiB still there 10 seconds after")),
        "{after:?}"
    );
    let deleted = crate::app::history::history(&ctx)
        .ok()
        .and_then(|report| report.changes.first().cloned());
    assert!(deleted.is_some_and(|change| {
        change.reversal == crate::rollback::Reversal::None
            && change.deleted.is_some_and(|one| one.files == Some(12))
    }));
}

#[tokio::test(start_paused = true)]
async fn an_undo_waits_for_files_that_go_after_the_answer() {
    let disk = vec![holding(12), holding(12), holding(4), Vec::new()];
    let (_, ctx) = asked_for(seen(), disk, "undo-slow").await;

    let put_back = undone(&ctx, Agreed::Standing).await;

    assert_eq!(became(&put_back), [Some(Became::Gone)], "{put_back:?}");
}

#[tokio::test]
async fn a_yes_to_what_has_changed_since_deletes_nothing() {
    let disk = vec![holding(12), holding(13)];
    let (transport, ctx) = asked_for(seen(), disk, "undo-moved").await;
    let read = undone(&ctx.clone().rehearsing(), Agreed::Unasked)
        .await
        .unwrap_or_default();

    let refused = undone(&ctx, Agreed::Offer(read.offer.unwrap_or_default())).await;

    assert_eq!(code_of(&refused), Some(DELETION_MOVED.as_str()));
    assert!(format!("{refused:?}").contains("13 files"), "{refused:?}");
    assert_eq!(sent(&transport, "remove"), 0);
}

/// The question is put before the stack is held, so nobody waits for an answer, and nobody who
/// is to answer waits for the stack.
#[tokio::test(start_paused = true)]
async fn whoever_is_present_is_asked_while_another_operation_holds_the_stack() {
    let disk = vec![holding(12), Vec::new()];
    let (transport, mut ctx) = asked_for(seen(), disk, "undo-asked-beside").await;
    ctx.seams.filesystem = Arc::new(Remembering::default());
    let backup = claimed(&ctx, "backup").await;
    assert!(backup.is_ok());
    let typing = Typing::answering("n");
    let began = tokio::time::Instant::now();

    let answer = undone(&ctx.with_asking(typing.clone()), Agreed::Unasked).await;

    assert_eq!(code_of(&answer), Some(DELETES_FILES.as_str()));
    assert_eq!(typing.asked().len(), 1);
    assert_eq!(began.elapsed(), std::time::Duration::ZERO);
    assert_eq!(sent(&transport, "remove"), 0);
    if let Ok(backup) = backup {
        released(backup).await;
    }
}

#[tokio::test(start_paused = true)]
async fn whoever_is_present_is_asked_and_only_a_yes_deletes() {
    for (typed, removed) in [("n", 0), ("", 0), ("y", 1), ("Yes", 1)] {
        let disk = vec![holding(12), holding(12), Vec::new()];
        let (transport, ctx) = asked_for(seen(), disk, &format!("undo-typed-{typed}")).await;
        let typing = Typing::answering(typed);

        let answer = undone(&ctx.with_asking(typing.clone()), Agreed::Unasked).await;

        assert_eq!(answer.is_ok(), removed == 1, "{typed}: {answer:?}");
        assert_eq!(sent(&transport, "remove"), removed, "{typed}");
        let questions = typing.asked();
        assert!(
            questions.len() == 1
                && questions.iter().all(|(question, secret)| {
                    question.contains("Kind of Blue: 12 files, 12.0 MiB")
                        && question.contains(EVERYTHING)
                        && !secret
                }),
            "{questions:?}"
        );
    }
}

#[tokio::test]
async fn files_that_cannot_be_counted_are_said_so_and_still_take_a_yes() {
    let elsewhere = answered(&vec!["/config/Kind of Blue".to_owned()]);
    let climbing = answered(&vec!["/data/../etc".to_owned()]);
    for (at, why, tag) in [
        (unavailable(), "did not say where they are", "unsaid"),
        (
            elsewhere,
            "named a place outside the data folder",
            "elsewhere",
        ),
        (
            climbing,
            "named a place outside the data folder",
            "climbing",
        ),
        (seen(), "not all of them were found", "unfound"),
    ] {
        let (transport, ctx) = asked_for(at, vec![Vec::new()], &format!("undo-{tag}")).await;

        let refused = undone(&ctx, Agreed::Unasked).await;

        assert_eq!(code_of(&refused), Some(DELETES_FILES.as_str()), "{tag}");
        let said = format!("{refused:?}");
        assert!(
            said.contains("an unknown number of files") && said.contains(why),
            "{tag}: {said}"
        );
        assert_eq!(sent(&transport, "remove"), 0, "{tag}");

        let told = undone(&ctx, Agreed::Standing).await;

        assert!(
            matches!(became(&told).as_slice(), [Some(Became::Unread { why: said })]
                if said.contains(why)),
            "{tag}: {told:?}"
        );
        assert_eq!(sent(&transport, "remove"), 1, "{tag}");
    }
}

#[tokio::test]
async fn an_ask_nothing_was_fetched_for_is_undone_at_once() {
    let none = answered(&Vec::<String>::new());
    let (transport, ctx) = asked_for(none, vec![Vec::new()], "undo-empty").await;

    let put_back = undone(&ctx, Agreed::Unasked).await;

    assert!(put_back.is_ok_and(|report| report.deletes.is_empty()));
    assert_eq!(sent(&transport, "remove"), 1);
}

#[tokio::test]
async fn files_are_not_said_to_be_gone_where_the_curator_refused_to_remove_them() {
    let transport = the_house(vec![
        call("requesting", account(true)),
        curator(
            "candidate",
            answered(&Some(candidate(CandidateState::MayAsk))),
        ),
        curator("remove", unavailable()),
    ]);
    let ctx = ctx(&transport, "undo-refused");
    let _ = asked(&ctx, "Ada", ALBUM).await;

    let put_back = undone(&ctx, Agreed::Standing).await;

    assert_eq!(became(&put_back), [None]);
    assert!(put_back.is_ok_and(|report| report.left.len() == 1));
    assert_eq!(journalled(&ctx).len(), 1);
}

/// Files whose folder cannot be read are not known, and a title whose ask is on record no more
/// goes by the curator's reference for it.
#[tokio::test]
async fn files_that_cannot_be_read_are_not_known_and_a_title_unrecorded_goes_by_its_reference() {
    let (transport, ctx) = asked_for(seen(), Vec::new(), "undo-unread").await;
    let ctx = ctx.with_occupancy(Walking::refusing("denied"));
    let asks = crate::app::targets::beside_env(&ctx, crate::config::paths::ASKS);
    assert!(asks.is_some_and(|asks| std::fs::remove_file(asks).is_ok()));

    let read = undone(&ctx.rehearsing(), Agreed::Unasked)
        .await
        .unwrap_or_default();

    assert!(
        matches!(read.deletes.as_slice(), [one]
            if one.title == one.reference && one.files.is_none() && one.uncounted.is_some()),
        "{read:?}"
    );
    assert_eq!(sent(&transport, "remove"), 0);
}
