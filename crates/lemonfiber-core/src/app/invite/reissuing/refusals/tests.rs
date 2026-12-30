use super::would_not_reset;

/// A reset that stopped short says whether its person is an administrator still.
#[test]
fn an_unfinished_reset_says_whether_they_administer_the_media_server_still() {
    let said = |administers| would_not_reset("ana", administers).meaning;
    assert!(said(true).contains("still an administrator"));
    assert!(said(false).contains("may be no administrator until it is finished"));
}
