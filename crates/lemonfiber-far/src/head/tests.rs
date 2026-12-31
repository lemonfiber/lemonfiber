use std::io::{Cursor, ErrorKind};

use tokio::io::AsyncWriteExt as _;

use super::{read, LONGEST};

async fn refused(sent: &[u8]) -> Option<ErrorKind> {
    let read = read(&mut Cursor::new(sent)).await;
    read.err().map(|why| why.kind())
}

#[tokio::test]
async fn a_request_is_read_with_what_came_after_it() {
    let sent = b"POST /a HTTP/1.1\r\nHost: media\r\nContent-Length: 4\r\n\r\nbody";
    assert_eq!(read(&mut Cursor::new(sent)).await.ok(), Some(sent.to_vec()));

    let (mut near, mut far) = tokio::io::duplex(8);
    let sending = tokio::spawn(async move { near.write_all(sent).await });
    let slowly = read(&mut far).await.unwrap_or_default();
    assert!(sent.starts_with(&slowly) && slowly.ends_with(b"\r\n\r\nbody"));
    assert!(sending.await.is_ok());
}

#[tokio::test]
async fn anything_but_a_request_for_a_path_is_not() {
    for sent in [
        "SSH-2.0-OpenSSH_9.9\r\n\r\n",
        "GET / HTTP/1.0\r\n\r\n",
        "GET http://elsewhere/ HTTP/1.1\r\n\r\n",
        "CONNECT /a HTTP/1.1\r\n\r\n",
        "\0\0\0\x08\x04\r\n\r\n",
    ] {
        assert_eq!(
            refused(sent.as_bytes()).await,
            Some(ErrorKind::InvalidData),
            "{sent}"
        );
    }
    assert_eq!(
        refused(b"GET / HTTP/1.1\r\n").await,
        Some(ErrorKind::UnexpectedEof)
    );
    let mut endless = b"GET / HTTP/1.1\r\nA: ".to_vec();
    endless.resize(LONGEST + 1, b'a');
    assert_eq!(refused(&endless).await, Some(ErrorKind::InvalidData));
}
