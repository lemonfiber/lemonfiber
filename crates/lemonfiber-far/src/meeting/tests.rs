use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;

use crate::fixtures::{echoing, offered, Calling, Directory, Stack, Tested, ONCE};
use crate::meeting::known::Met;

#[tokio::test]
async fn a_new_command_replaces_the_far_end_and_what_the_old_one_carries() -> Tested {
    let (stack, home, new) = (Stack::new().await?, Directory::new()?, Directory::new()?);
    let server = echoing().await?;
    let old = Calling::with(&stack.code(server, ONCE), &home.0)?;
    assert!(old.says("reached").await);
    let mut open = TcpStream::connect(stack.asked).await?;
    let mut word = [0_u8; 6];
    open.read_exact(&mut word).await?;

    let again = "f".repeat(32);
    stack.offers(&offered(&again))?;
    let next = Calling::with(&stack.code(server, &again), &new.0)?;
    assert!(next.says("reached").await);

    let mut rest = Vec::new();
    let ended = open.read_to_end(&mut rest).await;
    assert!(ended.is_err() || rest.is_empty());
    assert_eq!(stack.asked("new").await?, "heard new");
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
