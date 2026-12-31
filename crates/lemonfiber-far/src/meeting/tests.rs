use std::io::ErrorKind;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_random::Os;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use tokio::sync::oneshot;

use super::known::{Met, Why};
use super::places::OF_ONE;
use super::presenting::Presenting;
use super::{arrived, Meeting};
use crate::tests::fixtures::{certified, echoing, offered, request, until};
use crate::tests::fixtures::{Caller, Calling, Said, Stack, Tested, ONCE, SELDOM};
use crate::wire::{Told, CARRY, YES};

/// Another secret than the first.
const AGAIN: &str = "ffffffffffffffffffffffffffffffff";

#[tokio::test]
async fn a_new_command_replaces_the_far_end_and_what_the_old_one_carries() -> Tested {
    let (stack, home, new) = (
        Stack::new().await?,
        Scratch::new("home"),
        Scratch::new("new"),
    );
    let server = echoing().await?;
    let old = Calling::with(&stack.code(server, ONCE), &home)?;
    assert!(old.reaches().await);
    let mut open = stack.opened(&request("/open")).await?;
    let mut word = vec![0_u8; "heard ".len() + request("/open").len()];
    open.read_exact(&mut word).await?;

    stack.offers(&offered(AGAIN))?;
    let next = Calling::with(&stack.code(server, AGAIN), &new)?;
    assert!(next.reaches().await);

    let mut rest = Vec::new();
    let ended = open.read_to_end(&mut rest).await;
    assert!(ended.is_err() || rest.is_empty());
    assert!(stack.carries("/new").await);
    Ok(())
}

#[tokio::test]
async fn who_waits_is_given_a_connection_of_the_far_end_spoken_with_now() -> Tested {
    let stack = Stack::new().await?;
    let old = Caller::calls(&stack, (1, 1), 1, Some(ONCE)).await?;
    assert_eq!(old.answer.told, Told::Taken);
    stack.offers(&offered(AGAIN))?;
    let mut new = Caller::calls(&stack, (2, 2), 1, Some(AGAIN)).await?;
    assert_eq!(new.answer.told, Told::Taken);

    let sent = request("/a");
    let (asked, answered) = tokio::join!(stack.answers(&sent), serving(&mut new, &sent));
    answered?;
    assert_eq!(asked?, "served");
    Ok(())
}

/// Have `caller` carry one request, which is `sent`, and answer it.
async fn serving(caller: &mut Caller, sent: &str) -> std::io::Result<()> {
    assert_eq!(caller.stream.read_u8().await?, CARRY);
    caller.stream.write_all(&[YES]).await?;
    caller.stream.flush().await?;
    let mut asked = vec![0_u8; sent.len()];
    caller.stream.read_exact(&mut asked).await?;
    assert_eq!(asked, sent.as_bytes());
    caller.stream.write_all(b"served").await?;
    caller.stream.shutdown().await
}

#[tokio::test]
async fn who_waits_goes_on_waiting_where_a_connection_ends_as_it_is_asked() -> Tested {
    let stack = Stack::new().await?;
    let mut gone = Caller::calls(&stack, (1, 1), 1, Some(ONCE)).await?;
    let sent = request("/a");
    let serving = async {
        assert_eq!(gone.stream.read_u8().await?, CARRY);
        drop(gone);
        let mut next = Caller::calls(&stack, (1, 1), 1, None).await?;
        serving(&mut next, &sent).await
    };
    let (asked, answered) = tokio::join!(stack.answers(&sent), serving);
    answered?;
    assert_eq!(asked?, "served");
    Ok(())
}

#[tokio::test]
async fn one_program_at_a_time_holds_a_key() -> Tested {
    let stack = Stack::new().await?;
    let first = Caller::calls(&stack, (1, 1), 1, Some(ONCE)).await?;
    let same = Caller::calls(&stack, (1, 1), 1, None).await?;
    let other = Caller::calls(&stack, (1, 1), 2, None).await?;
    let told = [&first, &same, &other].map(|caller| caller.answer.told);
    assert_eq!(told, [Told::Taken, Told::Taken, Told::Elsewhere]);
    assert_eq!(other.answer.nonce, None);

    drop((first, same));
    let mut taken = false;
    for _ in 0..200 {
        let later = Caller::calls(&stack, (1, 1), 2, None).await?;
        taken = later.answer.told == Told::Taken;
        if taken {
            break;
        }
    }
    assert!(taken, "it takes the place of one that went away");
    Ok(())
}

#[tokio::test]
async fn a_caller_that_does_not_hold_the_key_it_names_is_told_nothing() -> Tested {
    let stack = Stack::new().await?;
    let refused = Caller::calls(&stack, (1, 2), 1, Some(ONCE)).await;
    assert!(refused.is_err());
    assert_eq!(stack.met(), Met::default());
    Ok(())
}

#[tokio::test]
async fn a_caller_that_does_not_speak_so_is_told_nothing() -> Tested {
    let stack = Stack::new().await?;
    let mut stream = TcpStream::connect(stack.called).await?;
    stream.write_all(b"GET / HTTP/1.1\r\n\r\n").await?;
    let mut said = Vec::new();
    let _ = stream.read_to_end(&mut said).await;
    let said = String::from_utf8_lossy(&said).into_owned();
    assert!(!said.contains("HTTP"), "{said}");
    assert_eq!(stack.met(), Met::default());
    Ok(())
}

#[tokio::test]
async fn nobody_but_the_line_is_carried() -> Tested {
    let elsewhere = IpAddr::from([192, 0, 2, 7]);
    let (stack, home) = (Stack::with(elsewhere, SELDOM).await?, Scratch::new("home"));
    let far = Calling::with(&stack.code(echoing().await?, ONCE), &home)?;
    assert!(far.reaches().await);
    assert!(stack.answers(&request("/a")).await.is_err());
    Ok(())
}

#[tokio::test]
async fn a_second_use_of_the_secret_is_named() -> Tested {
    let stack = Stack::new().await?;
    let first = Caller::calls(&stack, (1, 1), 1, Some(ONCE)).await?;
    let second = Caller::calls(&stack, (2, 2), 1, Some(ONCE)).await?;
    assert!(first.answer.nonce.is_some());
    assert_eq!(second.answer.told, Told::Refused);
    assert!(
        until(|| stack
            .met()
            .tried
            .first()
            .is_some_and(|one| one.why == Why::Used))
        .await
    );
    assert_eq!(stack.met().number, None);
    Ok(())
}

#[tokio::test]
async fn a_connection_that_could_not_be_taken_is_none() {
    assert!(arrived(Err(ErrorKind::Other.into())).await.is_none());
}

/// The stack's end that keeps what it keeps in `kept`, called and asked by nobody.
fn alone(kept: &Scratch, met: &str) -> Result<Arc<Meeting>, Box<dyn std::error::Error>> {
    let (certificate, key) = certified()?;
    Ok(Meeting::new(
        (kept.join("offered"), kept.join(met)),
        Presenting::with(certificate, key)?,
        (Arc::new(|| 1), Arc::new(Os)),
        Said::default().saying(),
    )?)
}

#[test]
fn what_was_met_and_cannot_be_read_is_not_written_over() -> Tested {
    let kept = Scratch::new("met");
    std::fs::create_dir(kept.join("met"))?;
    assert!(alone(&kept, "met").is_err());
    Ok(())
}

#[tokio::test]
async fn who_went_away_while_they_waited_is_passed_over() -> Tested {
    let kept = Scratch::new("met");
    let meeting = alone(&kept, "met")?;
    let ((gone, left), (waits, _receiver)) = (oneshot::channel(), oneshot::channel());
    drop(left);
    assert!(meeting.again(gone) && meeting.again(waits));
    assert!(meeting.next().await.is_some_and(|next| !next.is_closed()));
    Ok(())
}

#[tokio::test]
async fn one_address_does_not_hold_every_place_for_a_caller() -> Tested {
    let stack = Stack::new().await?;
    let mut held = Vec::new();
    for _ in 0..OF_ONE {
        held.push(TcpStream::connect(stack.called).await?);
    }
    let mut more = TcpStream::connect(stack.called).await?;
    let mut said = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), more.read_to_end(&mut said)).await?;
    assert!(said.is_empty());

    held.clear();
    let mut taken = false;
    for _ in 0..200 {
        taken = Caller::calls(&stack, (1, 1), 1, Some(ONCE)).await.is_ok();
        if taken {
            break;
        }
    }
    assert!(taken, "a place that is left is given again");
    Ok(())
}

#[tokio::test]
async fn what_the_line_does_not_encrypt_is_not_carried() -> Tested {
    let stack = Stack::new().await?;
    let mut stream = TcpStream::connect(stack.line).await?;
    stream.write_all(request("/a").as_bytes()).await?;
    let mut said = Vec::new();
    let _ = tokio::time::timeout(SELDOM, stream.read_to_end(&mut said)).await?;
    assert!(!said.starts_with(b"HTTP"));
    Ok(())
}
