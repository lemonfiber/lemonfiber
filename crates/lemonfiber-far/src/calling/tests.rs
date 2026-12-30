use std::sync::atomic::Ordering;

use crate::fixtures::{echoing, listening, offered, until, Calling, Directory, Stack, Tested};
use crate::fixtures::{ONCE, UNTIL};
use crate::kept::Keeping;
use crate::meeting::known::{Met, Why};

#[tokio::test]
async fn what_is_asked_is_carried_to_the_one_server_and_its_answer_back() -> Tested {
    let (stack, home) = (Stack::new().await?, Directory::new()?);
    let far = Calling::with(&stack.code(echoing().await?, ONCE), &home.0)?;
    assert!(far.says("reached").await);

    for sent in ["one", "another"] {
        assert_eq!(stack.asked(sent).await?, format!("heard {sent}"));
    }
    let heard = stack.met().heard;
    assert!(heard.is_some_and(|heard| heard.answers && heard.program == "0.20.0"));
    Ok(())
}

#[tokio::test]
async fn neither_the_secret_nor_the_key_is_kept_by_the_stack_and_the_secret_by_nobody() -> Tested {
    let (stack, home) = (Stack::new().await?, Directory::new()?);
    let far = Calling::with(&stack.code(echoing().await?, ONCE), &home.0)?;
    assert!(far.says("reached").await);

    let joined = Keeping::within(&home.0).joined()?;
    let key = joined.and_then(|joined| joined.key).unwrap_or_default();
    assert_eq!(key.len(), 64);
    let met = std::fs::read_to_string(stack.directory.0.join("met"))?;
    let kept = std::fs::read_to_string(home.0.join("joined.json"))?;
    assert!(!met.contains(&key) && !met.contains(ONCE), "{met}");
    assert!(!kept.contains(ONCE), "{kept}");
    Ok(())
}

#[tokio::test]
async fn nothing_is_said_to_whoever_presents_another_certificate() -> Tested {
    let (stack, home) = (Stack::new().await?, Directory::new()?);
    let mut code = stack.code(echoing().await?, ONCE);
    code.certificate = "0".repeat(64);
    let far = Calling::with(&code, &home.0)?;

    assert!(far.says("not reached").await);
    assert_eq!(stack.met(), Met::default());
    Ok(())
}

#[tokio::test]
async fn a_far_end_that_is_not_wanted_throws_its_key_away_and_calls_no_more() -> Tested {
    let (stack, home) = (Stack::new().await?, Directory::new()?);
    let code = stack.code(echoing().await?, ONCE);
    let far = Calling::with(&code, &home.0)?;
    assert!(far.says("reached").await);

    let mut away = offered(ONCE);
    away.wanted = false;
    stack.offers(&away)?;
    let _ = stack.asked("anything").await;

    tokio::time::timeout(std::time::Duration::from_secs(60), far.ended).await??;
    let kept = Keeping::within(&home.0).join(&code, &lemonfiber_random::Os)?;
    assert_eq!(kept.key, None, "the same command wakes it no more");
    Ok(())
}

#[tokio::test]
async fn a_server_that_is_away_is_told_apart_from_a_far_end_that_is() -> Tested {
    let (stack, home) = (Stack::new().await?, Directory::new()?);
    let gone = listening().await?.local_addr()?;
    let far = Calling::with(&stack.code(gone, ONCE), &home.0)?;
    assert!(far.says("reached").await);

    assert!(stack.met().heard.is_some_and(|heard| !heard.answers));
    assert_eq!(stack.asked("anything").await.unwrap_or_default(), "");
    Ok(())
}

#[tokio::test]
async fn a_command_used_too_late_joins_nobody() -> Tested {
    let (stack, home) = (Stack::new().await?, Directory::new()?);
    stack.now.store(UNTIL + 1, Ordering::SeqCst);
    let far = Calling::with(&stack.code(echoing().await?, ONCE), &home.0)?;

    assert!(far.says("does not know").await);
    let met = stack.met();
    assert_eq!(met.key, None);
    assert_eq!(met.refused.map(|one| one.why), Some(Why::Late));
    Ok(())
}

#[tokio::test]
async fn a_second_use_before_connecting_is_finished_cuts_both_off() -> Tested {
    let (stack, home, other) = (Stack::new().await?, Directory::new()?, Directory::new()?);
    let code = stack.code(echoing().await?, ONCE);
    let first = Calling::with(&code, &home.0)?;
    assert!(first.says("reached").await);
    let second = Calling::with(&code, &other.0)?;
    assert!(second.says("does not know").await);

    let met = stack.met();
    assert_eq!(met.key, None);
    assert_eq!(met.tried.len(), 1);
    assert_eq!(stack.asked("anything").await.unwrap_or_default(), "");
    Ok(())
}

#[tokio::test]
async fn a_second_use_afterwards_is_refused_and_cuts_nothing() -> Tested {
    let (stack, home, other) = (Stack::new().await?, Directory::new()?, Directory::new()?);
    let code = stack.code(echoing().await?, ONCE);
    let first = Calling::with(&code, &home.0)?;
    assert!(first.says("reached").await);
    let mut settled = offered(ONCE);
    settled.settled = true;
    stack.offers(&settled)?;
    let second = Calling::with(&code, &other.0)?;
    assert!(second.says("does not know").await);

    assert!(until(|| stack.met().tried.len() == 1).await);
    assert_eq!(stack.asked("still").await?, "heard still");
    Ok(())
}
