use std::io::Cursor;
use std::sync::Arc;

use super::{archived, MOST};
use crate::held::Opening;

/// An archive of `entries`, each a name and what it holds, a directory where it holds nothing.
fn holding(entries: &[(&str, Option<Vec<u8>>)]) -> Opening {
    let mut packed = tar::Builder::new(Vec::new());
    for (name, held) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_mode(0o600);
        let body = held.clone().unwrap_or_default();
        header.set_size(body.len() as u64);
        if held.is_none() {
            header.set_entry_type(tar::EntryType::Directory);
        }
        assert!(packed
            .append_data(&mut header, name, Cursor::new(body))
            .is_ok());
    }
    let bytes = packed.into_inner().unwrap_or_default();
    Arc::new(move || Ok(Box::new(Cursor::new(bytes.clone()))))
}

#[tokio::test]
async fn the_files_compared_are_read_and_no_other() {
    let read = archived(holding(&[
        ("manifest.json", Some(b"{}".to_vec())),
        ("config", None),
        ("config/plugins.json", Some(b"installed".to_vec())),
        ("config/healing.json", Some(b"not compared".to_vec())),
        ("config/companion/certificate.pem", Some(b"pem".to_vec())),
        ("stack/compose.yml", Some(b"services".to_vec())),
        (
            "config/admission.json",
            Some(b"after the configuration".to_vec()),
        ),
    ]))
    .await;

    let Ok(read) = read else {
        unreachable!("the archive is read: {read:?}")
    };
    let names: Vec<&str> = read.keys().map(String::as_str).collect();
    assert_eq!(names, ["companion/certificate.pem", "plugins.json"]);
    assert_eq!(
        read.get("plugins.json").map(Vec::as_slice),
        Some(b"installed".as_slice())
    );
}

#[tokio::test]
async fn an_archive_that_cannot_be_read_or_holds_too_large_a_file_is_a_fault() {
    let unread: Opening = Arc::new(|| Err(std::io::Error::other("gone")));
    let why = archived(unread).await.err();
    assert!(why.is_some_and(|why| why.message.contains("gone")));

    let most = usize::try_from(MOST).unwrap_or_default();
    let large = holding(&[("config/.env", Some(vec![b'a'; most + 1]))]);
    let why = archived(large).await.err();
    assert!(why.is_some_and(|why| why.message.contains(".env in it is larger")));
}
