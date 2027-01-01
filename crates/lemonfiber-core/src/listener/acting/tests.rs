//! What an act is served, and what is left once it ends.

use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::hosting::Hosting;

use super::super::drawing::{Drawing, prepared};
use super::super::record::Holder;
use super::super::tests::{desktop, keep, kept};
use super::super::{Keeping, Nowhere, opening};
use super::{HOSTED, Hostable, WITHIN, during, ended, outlasting, served};
use crate::ports::hosting::{Manager, Standing};

/// With no other run, the act serves it itself, and closes it as it lets go however it ends.
#[tokio::test]
async fn an_act_serves_it_itself_where_nothing_else_does_and_only_while_it_runs() {
    let (ctx, ports) = desktop("alone");
    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));

    let act = served(&ctx).await;
    assert!(act.is_ok());
    assert!(opening(&ctx).is_ok());
    assert_eq!(ports.ours().len(), 1);
    assert_eq!(kept(&ctx).by, Some(Holder::Act));

    let Ok(act) = act else {
        unreachable!("the act was served");
    };
    let left = outlasting(&ctx, act).await;
    assert!(left.is_err_and(|why| why.contains(HOSTED)));
    assert!(ports.ours().is_empty());
}

/// Where the job runs and only waited for the act, it is given the time to take the listener
/// over, and nothing is said to be missing.
#[tokio::test(start_paused = true)]
async fn the_job_that_waited_for_an_act_takes_it_over_as_the_act_ends() {
    let (ctx, ports) = desktop("taken-over");
    let name = Hostable::Metrics.name();
    let ctx = ctx.with_hosting(Hosting::holding(
        Manager::Launchd,
        name,
        Hosting::installed(name, Standing::Running),
    ));
    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));
    let Ok(act) = served(&ctx).await else {
        unreachable!("the act was served");
    };
    let _job = Keeping::beside(ctx.clone(), Holder::Metrics);
    tokio::time::sleep(Duration::from_secs(1)).await;

    assert_eq!(outlasting(&ctx, act).await, Ok(()));
    assert_eq!(kept(&ctx).by, Some(Holder::Metrics));
    assert_eq!(ports.ever(), (1, 2));
}

/// A run with no sockets is served by the run that holds the listener.
#[tokio::test(start_paused = true)]
async fn an_act_with_no_sockets_is_served_by_the_run_that_holds_it() {
    let (ctx, ports) = desktop("socketless");
    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));
    let _job = Keeping::beside(ctx.clone(), Holder::Metrics);
    tokio::time::sleep(Duration::from_secs(1)).await;
    let unable = ctx.clone().with_listening(Arc::new(Nowhere));

    assert!(served(&unable).await.is_ok());
    assert_eq!(ports.ever(), (1, 1));
}

/// Where the job holds it, the act waits for it and takes nothing over, and nothing is owed
/// once the act ends.
#[tokio::test(start_paused = true)]
async fn an_act_waits_for_the_run_that_holds_it_and_says_so() {
    let (ctx, ports) = desktop("beside-job");
    let heard = Arc::new(Heard::default());
    let ctx = ctx.with_narrator(Arc::clone(&heard) as Arc<dyn crate::ports::Narrator>);
    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));
    let _job = Keeping::beside(ctx.clone(), Holder::Metrics);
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
    assert!(
        served(&ctx)
            .await
            .is_err_and(|why| why.contains("another program"))
    );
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
    assert!(rehearsed.is_ok());
    assert!(ports.ours().is_empty());
}

/// What an act holds is served until it ends, whatever it readies again on the way, and only
/// then is it said, once, that nothing answers.
#[tokio::test]
async fn what_an_act_holds_is_let_go_of_and_said_as_the_act_ends() {
    let (ctx, ports) = desktop("held");
    let heard = Arc::new(Heard::default());
    let ctx = ctx.with_narrator(Arc::clone(&heard) as Arc<dyn crate::ports::Narrator>);
    ended(&ctx).await;
    ctx.act.hold(None);
    ended(&ctx).await;
    assert!(heard.said().is_empty());

    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));
    ctx.act.hold(Some(Err("the reason".to_owned())));
    ctx.act.hold(Some(served(&ctx).await));
    ctx.act.hold(Some(served(&ctx).await));
    ctx.act.hold(Some(Err("a later one".to_owned())));
    ctx.act.hold(None);
    assert_eq!(ports.ours().len(), 1);
    assert_eq!(ports.ever(), (1, 1));

    ended(&ctx).await;
    assert!(ports.ours().is_empty());
    let said = heard.said();
    assert!(
        matches!(said.as_slice(), [one] if one.contains(HOSTED)),
        "{said:?}"
    );

    ctx.act.hold(Some(Err("the reason".to_owned())));
    ended(&ctx).await;
    assert_eq!(heard.said().last().map(String::as_str), Some("the reason"));
}

/// An act stopped part-way, as a console stops a job, leaves no port served and neither lock
/// held, though what answers holds the act's own context.
#[tokio::test]
async fn an_act_stopped_part_way_leaves_nothing_served_and_no_lock_held() {
    let (ctx, ports) = desktop("stopped");
    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));
    let acting = ctx.acting();
    let (serves, serving) = tokio::sync::oneshot::channel();
    let act = tokio::spawn(async move {
        let work = async {
            acting.act.hold(Some(served(&acting).await));
            let _ = serves.send(());
            std::future::pending::<()>().await;
        };
        during(&acting, work).await;
    });
    assert_eq!(serving.await, Ok(()));
    let path = super::record::at(&ctx).unwrap_or_default();
    let locks = [super::record::serving(&path), super::record::acting(&path)];
    assert_eq!(ports.ours().len(), 1);
    for lock in &locks {
        assert!(crate::config::held::taken_elsewhere(lock), "{lock:?}");
    }

    act.abort();
    assert!(act.await.is_err_and(|ended| ended.is_cancelled()));
    assert!(ports.ours().is_empty());
    for lock in &locks {
        assert!(crate::config::held::Hold::tried(lock).is_some(), "{lock:?}");
    }
}

/// An act that ends with nothing here needing the listener takes back that it is wanted, and
/// owes nobody a word; not from under another act.
#[tokio::test]
async fn an_act_that_leaves_nothing_needing_it_says_nothing() {
    let (mut ctx, ports) = desktop("needless");
    ctx.stack = crate::test_support::stack();
    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));
    let path = super::record::at(&ctx).unwrap_or_default();
    let (Ok(first), Ok(second)) = (served(&ctx).await, served(&ctx).await) else {
        unreachable!("the act was served");
    };
    let another = crate::config::held::Hold::tried(&super::record::acting(&path));
    assert!(another.is_none(), "the act under way holds it");

    assert_eq!(outlasting(&ctx, second).await, Ok(()));
    assert!(kept(&ctx).wanted);
    assert_eq!(outlasting(&ctx, first).await, Ok(()));
    assert!(!kept(&ctx).wanted);
    assert!(ports.ours().is_empty());
}
