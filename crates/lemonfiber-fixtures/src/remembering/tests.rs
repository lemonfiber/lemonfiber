use super::*;

/// What is written is read back until it is removed, and every other question is
/// answered as a filesystem that only keeps writes answers it.
#[tokio::test]
async fn what_is_written_is_read_back_until_removed() {
    let disk = Remembering::default();
    let at = Path::new("/stack/claim");

    disk.write(at, "ours").await;
    assert_eq!(disk.read(at).await.as_deref(), Some("ours"));
    disk.remove(at).await;
    assert_eq!(disk.read(at).await, None);

    assert_eq!(disk.canonicalize(at).await.ok(), Some(at.to_path_buf()));
    assert!(disk.touch(at).await.is_ok());
    assert!(disk.link(at, Path::new("/stack/other")).await.is_ok());
    assert!(disk.identify(at).await.is_err());
    assert!(disk.ownership(at).await.is_none());
    assert!(matches!(disk.describe(at).await.kind, FsKind::Linking(_)));
}

/// Every file is as old as a test says, and one of a filesystem no test dated is of no age.
#[tokio::test]
async fn a_file_was_written_when_a_test_says_it_was() {
    let disk = Remembering::default();
    let at = Path::new("/stack/claim");
    assert_eq!(disk.written_at(at).await, None);
    disk.dated(SystemTime::UNIX_EPOCH);
    assert_eq!(disk.written_at(at).await, Some(SystemTime::UNIX_EPOCH));
    assert_eq!(crate::files::Files::empty().written_at(at).await, None);
}

#[tokio::test]
async fn a_full_disk_keeps_what_it_held_and_nothing_written_after() {
    let disk = Remembering::default();
    let at = Path::new("/stack/claim");
    disk.write(at, "ours").await;
    disk.fill();
    disk.write(at, "theirs").await;
    assert_eq!(disk.read(at).await.as_deref(), Some("ours"));
}

#[tokio::test]
async fn a_read_that_is_cut_off_answers_nothing_once() {
    let disk = Remembering::default();
    let at = Path::new("/stack/claim");
    disk.write(at, "ours").await;
    disk.cut_off();
    assert_eq!(disk.read(at).await, None);
    assert_eq!(disk.read(at).await.as_deref(), Some("ours"));
}
