use std::io::ErrorKind;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::ports::{Chance, Resolving};
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_random::Os;
use tokio::io::AsyncReadExt as _;

use super::{Far, LAST, REFUSED};
use crate::code::Code;
use crate::kept::Keeping;
use crate::meeting::known::{Met, Why};
use crate::tests::fixtures::{
    echoing, listening, offered, request, until, Calling, Said, Stack, Tested,
};
use crate::tests::fixtures::{HERE, OFTEN, ONCE, UNTIL};
use crate::wire::{Runs, Told};

#[tokio::test]
async fn what_is_asked_is_carried_to_the_one_server_and_its_answer_back() -> Tested {
    let (stack, home) = (Stack::new().await?, Scratch::new("home"));
    let server = echoing().await?;
    let far = Calling::with(&stack.code(server, ONCE), &home)?;
    assert!(far.reaches().await);
    assert!(far.says(&format!("carried to {server} and nowhere")).await);

    for path in ["/one", "/another"] {
        assert!(stack.carries(path).await, "{path}");
    }
    let heard = stack.met().heard;
    assert!(heard.is_some_and(|heard| heard.answers && heard.program == "0.20.0"));
    Ok(())
}

#[tokio::test]
async fn what_does_not_begin_as_a_request_does_never_reaches_the_server() -> Tested {
    let (stack, home) = (Stack::new().await?, Scratch::new("home"));
    let server = listening().await?;
    let far = Calling::with(&stack.code(server.local_addr()?, ONCE), &home)?;
    let heard = tokio::spawn(async move {
        let mut heard = Vec::new();
        while let Ok((mut stream, _)) = server.accept().await {
            let _ = stream.read_to_end(&mut heard).await;
            if !heard.is_empty() {
                break;
            }
        }
        heard
    });
    assert!(far.reaches().await);

    let refused = stack.answers("SSH-2.0-OpenSSH_9.9\r\n\r\n").await;
    assert_eq!(refused.unwrap_or_default(), "");
    let sent = request("/after");
    let _ = stack.answers(&sent).await;
    assert_eq!(heard.await?, sent.as_bytes());
    Ok(())
}

#[tokio::test]
async fn neither_the_secret_nor_the_key_is_kept_by_the_stack_and_the_secret_by_nobody() -> Tested {
    let (stack, home) = (Stack::new().await?, Scratch::new("home"));
    let far = Calling::with(&stack.code(echoing().await?, ONCE), &home)?;
    assert!(far.reaches().await);

    let joined = Keeping::within(&home).joined()?;
    let key = joined.and_then(|joined| joined.key).unwrap_or_default();
    assert_eq!(key.len(), 64);
    let met = std::fs::read_to_string(stack.kept.join("met"))?;
    let kept = std::fs::read_to_string(home.join("joined.json"))?;
    assert!(!met.contains(&key) && !met.contains(ONCE), "{met}");
    assert!(!kept.contains(ONCE), "{kept}");
    let said = far.said.lines().join("\n");
    assert!(!said.contains(&key) && !said.contains(ONCE), "{said}");
    Ok(())
}

#[tokio::test]
async fn the_program_shows_the_number_the_stack_has_and_again_after_it_started_again() -> Tested {
    let (stack, home) = (Stack::new().await?, Scratch::new("home"));
    let code = stack.code(echoing().await?, ONCE);
    let far = Calling::with(&code, &home)?;
    assert!(far.says("type this number").await);
    let number = stack.met().number;
    assert!(number.is_some());
    assert_eq!(far.number(), number);
    let shown = |far: &Calling| {
        let said = far.said.lines();
        said.iter()
            .filter(|line| line.contains("type this"))
            .count()
    };
    assert!(far.reaches().await);
    assert_eq!(shown(&far), 1);

    far.ended.abort();
    let _ = far.ended.await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let again = Calling::with(&code, &home)?;
    assert!(until(|| shown(&again) == 1).await);
    assert_eq!(again.number(), number);
    Ok(())
}

#[tokio::test]
async fn nothing_is_said_to_whoever_presents_another_certificate() -> Tested {
    let (stack, home) = (Stack::new().await?, Scratch::new("home"));
    let mut code = stack.code(echoing().await?, ONCE);
    code.certificate = "0".repeat(64);
    let far = Calling::with(&code, &home)?;

    assert!(far.says("not reached").await);
    assert_eq!(stack.met(), Met::default());
    Ok(())
}

#[tokio::test]
async fn a_far_end_that_is_not_wanted_throws_its_key_away_and_calls_no_more() -> Tested {
    let (stack, home) = (Stack::with(HERE, OFTEN).await?, Scratch::new("home"));
    let code = stack.code(echoing().await?, ONCE);
    let far = Calling::with(&code, &home)?;
    assert!(far.reaches().await);

    let mut away = offered(ONCE);
    away.wanted = false;
    stack.offers(&away)?;

    tokio::time::timeout(Duration::from_secs(60), far.ended).await??;
    let kept = Keeping::within(&home).join(&code, &Os)?;
    assert_eq!(kept.key, None, "the same command wakes it no more");
    let again = Calling::with(&code, &home)?;
    tokio::time::timeout(Duration::from_secs(60), again.ended).await??;
    let said = again.said.lines().join("\n");
    assert!(said.contains("no longer wants") && !said.contains("carried"));
    Ok(())
}

#[tokio::test]
async fn a_server_that_is_away_is_told_apart_from_a_far_end_that_is() -> Tested {
    let (stack, home) = (Stack::with(HERE, OFTEN).await?, Scratch::new("home"));
    let gone = listening().await?.local_addr()?;
    let far = Calling::with(&stack.code(gone, ONCE), &home)?;
    assert!(far.reaches().await);

    assert!(stack.met().heard.is_some_and(|heard| !heard.answers));
    let answer = stack.answers(&request("/a")).await;
    assert_eq!(answer.unwrap_or_default(), "");
    Ok(())
}

#[tokio::test]
async fn a_server_that_goes_away_is_noticed_while_nobody_asks() -> Tested {
    let (stack, home) = (Stack::with(HERE, OFTEN).await?, Scratch::new("home"));
    let server = listening().await?;
    let far = Calling::with(&stack.code(server.local_addr()?, ONCE), &home)?;
    assert!(far.reaches().await);
    let answers = |wanted: bool| {
        let heard = stack.met().heard;
        heard.is_some_and(|heard| heard.answers == wanted)
    };
    assert!(until(|| answers(true)).await);
    drop(server);
    assert!(until(|| answers(false)).await);
    Ok(())
}

#[tokio::test]
async fn a_command_used_too_late_joins_nobody() -> Tested {
    let (stack, home) = (Stack::new().await?, Scratch::new("home"));
    stack.now.store(UNTIL + 1, Ordering::SeqCst);
    let far = Calling::with(&stack.code(echoing().await?, ONCE), &home)?;

    assert!(far.says("does not know").await);
    let met = stack.met();
    assert_eq!(met.key, None);
    assert_eq!(met.refused.map(|one| one.why), Some(Why::Late));
    assert_eq!(far.number(), None);
    Ok(())
}

#[tokio::test]
async fn a_second_use_before_connecting_is_finished_cuts_both_off() -> Tested {
    let (stack, home) = (Stack::with(HERE, OFTEN).await?, Scratch::new("home"));
    let other = Scratch::new("other");
    let code = stack.code(echoing().await?, ONCE);
    let first = Calling::with(&code, &home)?;
    assert!(first.reaches().await);
    let second = Calling::with(&code, &other)?;
    assert!(second.says("does not know").await);
    assert_eq!(second.number(), None);

    assert!(first.says("does not know").await);
    let met = stack.met();
    assert_eq!((met.key, met.number), (None, None));
    assert_eq!(met.tried.len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_second_use_afterwards_is_refused_and_cuts_nothing() -> Tested {
    let (stack, home) = (Stack::new().await?, Scratch::new("home"));
    let other = Scratch::new("other");
    let code = stack.code(echoing().await?, ONCE);
    let first = Calling::with(&code, &home)?;
    assert!(first.reaches().await);
    let mut settled = offered(ONCE);
    settled.settled = true;
    stack.offers(&settled)?;
    let second = Calling::with(&code, &other)?;
    assert!(second.says("does not know").await);

    assert!(until(|| stack.met().tried.len() == 1).await);
    assert!(stack.carries("/still").await);
    Ok(())
}

#[tokio::test]
async fn a_name_is_looked_up_and_one_nobody_knows_reaches_nothing() -> Tested {
    let (stack, home) = (Stack::new().await?, Scratch::new("home"));
    let other = Scratch::new("other");
    let mut code = stack.code(echoing().await?, ONCE);
    code.stack = format!("stack.test:{}", stack.called.port());
    let lost = Calling::with(&code, &other)?;
    assert!(lost.says("no name is known").await);
    let far = Calling::finding(&code, &home, &Resolving::standing_for(&[HERE]))?;
    assert!(far.reaches().await);
    Ok(())
}

#[tokio::test]
async fn a_server_on_another_machine_is_not_reached() -> Tested {
    let home = Scratch::new("home");
    let code = |server: &str| Code {
        stack: "192.0.2.1:1".to_owned(),
        certificate: "0".repeat(64),
        server: server.to_owned(),
        secret: ONCE.to_owned(),
    };
    let far = far(&home, &code("192.0.2.1:8096"), &Said::default())?;
    let refused = far.reached().await.err().map(|why| why.to_string());
    assert!(refused.is_some_and(|why| why.contains("not on this machine")));
    Ok(())
}

/// The far end `code` joins, kept in `home`, that calls nobody yet.
fn far(home: &Scratch, code: &Code, said: &Said) -> Result<Arc<Far>, Box<dyn std::error::Error>> {
    let keeping = Keeping::within(home);
    let joined = keeping.join(code, &Os)?;
    Ok(Far::new(
        (keeping, joined),
        ("0.20.0", Runs::Always),
        (Resolving::failing("no name is known"), &Os),
        said.saying(),
    )?)
}

#[tokio::test]
async fn what_puts_each_refusal_right_is_said() -> Tested {
    let (stack, home) = (Stack::new().await?, Scratch::new("home"));
    let said = Said::default();
    let far = far(&home, &stack.code(echoing().await?, ONCE), &said)?;
    let last = || said.lines().last().cloned().unwrap_or_default();

    assert_eq!(far.not_taken(Told::Outdated), REFUSED);
    assert!(last().contains("newer version"));
    assert_eq!(far.not_taken(Told::Elsewhere), LAST);
    assert!(last().contains("another program"));

    std::fs::create_dir_all(home.join("joined.json.writing").join("held"))?;
    assert_eq!(far.not_taken(Told::Leave), REFUSED);
    assert!(last().contains("could not be thrown away on disk"));
    assert_eq!(far.joined().key, None);
    let refused = far.introduced().await.err().map(|why| why.kind());
    assert_eq!(refused, Some(ErrorKind::PermissionDenied));
    Ok(())
}

#[tokio::test]
async fn a_machine_that_gives_no_random_number_starts_nothing() -> Tested {
    let home = Scratch::new("home");
    let stack = Stack::new().await?;
    let keeping = Keeping::within(&home);
    let joined = keeping.join(&stack.code(echoing().await?, ONCE), &Os)?;
    let made = Far::new(
        (keeping, joined),
        ("0.20.0", Runs::Always),
        (
            Resolving::failing("no name is known"),
            &Chance::exactly(None),
        ),
        Said::default().saying(),
    );
    assert_eq!(made.err(), Some("this machine gave no random number"));
    Ok(())
}

#[tokio::test]
async fn a_command_that_is_taken_back_leaves_no_key_known_and_the_next_one_joins() -> Tested {
    let (stack, home) = (Stack::with(HERE, OFTEN).await?, Scratch::new("home"));
    let server = echoing().await?;
    let far = Calling::with(&stack.code(server, ONCE), &home)?;
    assert!(far.reaches().await);
    let number = stack.met().number.unwrap_or_default();

    let again = "f".repeat(32);
    let mut next = offered(&again);
    next.withdrawn = Some(offered(ONCE).secret);
    stack.offers(&next)?;
    tokio::time::timeout(Duration::from_secs(60), far.ended).await??;
    let met = stack.met();
    assert_eq!((met.key.as_deref(), met.number.as_deref()), (None, None));
    assert!(!met.shows(&number) && !met.shows(""));

    let anew = Calling::with(&stack.code(server, &again), &home)?;
    assert!(anew.reaches().await);
    let shown = anew.number().unwrap_or_default();
    assert!(stack.met().shows(&shown) && stack.met().shows(&shown.replace(' ', "")));
    assert!(!stack.met().shows("") && !stack.met().shows("12345"));
    Ok(())
}
