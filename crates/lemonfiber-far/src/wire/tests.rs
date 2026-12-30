use std::io::{Cursor, ErrorKind};

use super::{heard, say, spoken, Told, LONGEST, PROTOCOL};

#[tokio::test]
async fn a_line_is_heard_as_it_was_said_and_no_longer_than_one_may_be() {
    let mut said = Vec::new();
    assert!(say(&mut said, &Told::Taken).await.is_ok());
    let told = heard::<Told>(&mut Cursor::new(said)).await;
    assert_eq!(told.ok(), Some(Told::Taken));

    let endless = vec![b'a'; LONGEST + 2];
    let refused = heard::<Told>(&mut Cursor::new(endless)).await;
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
