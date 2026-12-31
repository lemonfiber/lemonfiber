use std::io::{Cursor, ErrorKind};
use std::time::Duration;

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

use super::{heard, passed, say, spoken, Answer, Told, LONGEST, PROTOCOL};

#[tokio::test]
async fn a_line_is_heard_as_it_was_said_and_no_longer_than_one_may_be() {
    let taken = Answer {
        told: Told::Taken,
        nonce: Some("1".to_owned()),
    };
    let mut said = Vec::new();
    assert!(say(&mut said, &taken).await.is_ok());
    let told = heard::<Answer>(&mut Cursor::new(said)).await;
    assert_eq!(told.ok(), Some(taken));

    let endless = vec![b'a'; LONGEST + 2];
    let refused = heard::<Answer>(&mut Cursor::new(endless)).await;
    assert_eq!(
        refused.err().map(|why| why.kind()),
        Some(ErrorKind::InvalidData)
    );
}

#[test]
fn the_version_before_is_spoken_with_and_no_older_one() {
    assert!(spoken(PROTOCOL, "0.20.0"));
    assert!(spoken(PROTOCOL - 1, "0.20.0"));
    assert!(!spoken(PROTOCOL + 1, "0.20.0"));
}

#[tokio::test(start_paused = true)]
async fn a_connection_ends_once_neither_side_says_anything_for_long() {
    let idle = Duration::from_secs(10);
    let ((mut one, near), (far, mut other)) = (tokio::io::duplex(64), tokio::io::duplex(64));
    let passing = tokio::spawn(passed(near, far, idle));
    let mut word = [0_u8; 4];
    for _ in 0..3 {
        tokio::time::sleep(idle / 2).await;
        assert!(one.write_all(b"word").await.is_ok());
        assert!(other.read_exact(&mut word).await.is_ok());
    }
    assert!(!passing.is_finished());
    tokio::time::sleep(idle + Duration::from_secs(1)).await;
    assert!(passing.is_finished());
}
