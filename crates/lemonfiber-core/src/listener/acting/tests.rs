//! What an act is served, and what is left once it ends.

use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::heard::Heard;

use super::super::drawing::{prepared, Drawing};
use super::super::record::Holder;
use super::super::tests::{desktop, keep, kept};
use super::super::{keeping, Nowhere};
use super::{outlasting, served, HOSTED, WITHIN};

/// With no other run, the act serves it itself, and closes it as it lets go however it ends.
#[tokio::test]
async fn an_act_serves_it_itself_where_nothing_else_does_and_only_while_it_runs() {
    let (ctx, ports) = desktop("alone");
    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));

    let act = served(&ctx).await;
    assert!(act.as_ref().is_ok_and(|act| act.opening.is_ok()));
    assert_eq!(ports.ours().len(), 1);
    assert_eq!(kept(&ctx).by, Some(Holder::Act));

    let Ok(act) = act else {
        unreachable!("the act was served");
    };
    let left = outlasting(&ctx, act).await;
    assert!(left.is_err_and(|why| why.contains(HOSTED)));
    assert!(ports.ours().is_empty());
}

/// Where the job holds it, the act waits for it and takes nothing over, and nothing is owed
/// once the act ends.
#[tokio::test(start_paused = true)]
async fn an_act_waits_for_the_run_that_holds_it_and_says_so() {
    let (ctx, ports) = desktop("beside-job");
    let heard = Arc::new(Heard::default());
    let ctx = ctx.with_narrator(Arc::clone(&heard) as Arc<dyn crate::ports::Narrator>);
    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));
    let _job = keeping(ctx.clone(), Holder::Metrics);
    tokio::time::sleep(Duration::from_secs(1)).await;
    keep(&ctx, &mut |kept| kept.port = Some(31_000));

    let act = served(&ctx).await;
    assert!(heard.said().iter().any(|line| line.contains("waiting for")));
    assert_eq!(ports.ours(), vec![(Ipv4Addr::LOCALHOST, 31_000).into()]);
    assert_eq!(kept(&ctx).by, Some(Holder::Metrics));
    let Ok(act) = act else {
        unreachable!("the job served it");
    };
    assert_eq!(outlasting(&ctx, act).await, Ok(()));
}

#[tokio::test(start_paused = true)]
async fn an_act_is_told_why_nothing_serves_it() {
    let (ctx, ports) = desktop("why-not");
    assert!(served(&ctx).await.is_err(), "nothing here needs it");

    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));
    let unable = ctx.clone().with_listening(Arc::new(Nowhere));
    assert!(served(&unable).await.is_err_and(|why| why.contains(HOSTED)));

    ports.taken_by_another(kept(&ctx).port.unwrap_or_default());
    assert!(served(&ctx)
        .await
        .is_err_and(|why| why.contains("another program")));
    assert!(ports.ours().is_empty());
}

/// A run holding the listener without serving it on the port kept is given its time and no
/// more.
#[tokio::test(start_paused = true)]
async fn an_act_waits_no_longer_than_its_bound() {
    let (ctx, _ports) = desktop("bounded");
    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));
    let path = super::record::at(&ctx).unwrap_or_default();
    let stuck = crate::config::held::Hold::tried(&super::record::serving(&path));
    assert!(stuck.is_some());

    let began = tokio::time::Instant::now();
    assert!(served(&ctx).await.is_err_and(|why| why.contains("40")));
    assert!(began.elapsed() >= WITHIN && began.elapsed() < WITHIN * 2);
}

#[tokio::test]
async fn a_rehearsal_is_served_nothing_and_answers_what_a_run_last_served() {
    let (ctx, ports) = desktop("rehearsing");
    let rehearsing = ctx.clone().rehearsing();
    assert!(served(&rehearsing).await.is_err());

    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));
    drop(served(&ctx).await);
    let rehearsed = served(&rehearsing).await;
    assert!(rehearsed.is_ok_and(|act| act.opening.is_ok()));
    assert!(ports.ours().is_empty());
}
