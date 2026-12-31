use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::erasing::HeldUp;
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::remembering::Remembering;

use super::{claimed, machine, over, process, released, Claim, ENDS};
use crate::app::engine::erased;
use crate::app::Ctx;

/// Where the claim is.
const LOCK: &str = "/config/lifecycle.lock";

/// A machine nothing is left running on, and its files.
fn holding() -> (Ctx, Arc<Remembering>) {
    let (ctx, _runner) = machine(&[]);
    let files = Arc::new(Remembering::default());
    (ctx.with_filesystem(Arc::clone(&files) as Arc<_>), files)
}

/// Let whatever this runtime was handed run.
async fn meanwhile() {
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn the_stack_is_given_back_once_the_claim_and_every_share_of_it_are_let_go_of() {
    for release in [true, false] {
        let (ctx, files) = holding();
        let claim = claimed(&ctx, "restore").await;
        assert!(claim.is_ok());
        let Ok(claim) = claim else { return };
        let (one, other) = (claim.share(), claim.share());
        if release {
            released(claim).await;
        } else {
            drop(claim);
        }
        drop(one);
        meanwhile().await;
        assert!(files.at(Path::new(LOCK)).is_some(), "a share is still held");
        let writing = tokio::task::spawn_blocking(move || drop(other));
        assert!(writing.await.is_ok());
        meanwhile().await;
        assert!(files.at(Path::new(LOCK)).is_none(), "released: {release}");
    }
}

/// The removal of `tree` ended in the middle holds the stack until it is over, whether or not
/// the claim lies in that tree.
async fn erasing_ended(tree: &'static str) {
    let (ctx, files) = holding();
    let eraser = Arc::new(HeldUp::default());
    let ctx = ctx.with_eraser(Arc::clone(&eraser) as Arc<_>);
    let job = tokio::spawn(async move {
        if let Ok(claim) = claimed(&ctx, "uninstall").await {
            let trees = vec![PathBuf::from(tree)];
            let _ = erased(&ctx, &claim, trees, None).await;
        }
    });
    eraser.began.notified().await;

    job.abort();
    assert!(job.await.is_err_and(|why| why.is_cancelled()));
    meanwhile().await;
    assert!(
        files.at(Path::new(LOCK)).is_some(),
        "it still removes {tree}"
    );

    eraser.go_on.notify_one();
    meanwhile().await;
    assert!(files.at(Path::new(LOCK)).is_none(), "{tree}");
}

#[tokio::test]
async fn an_erasing_that_is_ended_keeps_the_stack_until_what_it_removes_is_gone() {
    erasing_ended("/data").await;
    erasing_ended("/config").await;
}

#[tokio::test]
async fn a_claim_whose_giving_back_is_ended_is_given_back_all_the_same() {
    let (ctx, files) = holding();
    let claim = claimed(&ctx, "up").await;
    assert!(claim.is_ok());
    let Ok(claim) = claim else { return };
    let giving = released(claim);
    drop(giving);
    meanwhile().await;
    assert!(files.at(Path::new(LOCK)).is_none());
}

#[tokio::test]
async fn a_claim_with_nothing_in_it_is_left_to_whoever_is_writing_it() {
    let _alone = ENDS.lock().await;
    let (ctx, files) = holding();
    let claim = claimed(&ctx, "up").await;
    assert!(claim.is_ok());
    let Ok(claim) = claim else { return };
    let elsewhere = std::thread::spawn(move || drop(claim));
    assert!(elsewhere.join().is_ok());
    files.put(Path::new(LOCK), "");
    Claim::all_given_back().await;
    assert_eq!(files.at(Path::new(LOCK)).as_deref(), Some(""));
}

#[tokio::test]
async fn what_could_not_be_ended_is_said_by_name_with_what_becomes_of_it() {
    let (ctx, _runner) = machine(&[process(41, "docker")]);
    let heard = Arc::new(Heard::default());
    let ctx = ctx.with_narrator(Arc::clone(&heard) as Arc<_>);
    over(&ctx, "up").await;
    let said = heard.said().join(" / ");
    assert!(said.contains("docker (process 41)"), "{said}");
    assert!(said.contains("lemonfiber status names it"), "{said}");
}
