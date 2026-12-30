use super::{by_record, would_not_reset, Ended};

/// A reset that stopped short says whether its person is an administrator still.
#[test]
fn an_unfinished_reset_says_whether_they_administer_the_media_server_still() {
    let said = |administers| would_not_reset("ana", administers).meaning;
    assert!(said(true).contains("still an administrator"));
    assert!(said(false).contains("may be no administrator until it is finished"));
}

/// What is on record under a name is said to be signed out only where it is.
#[test]
fn what_is_on_record_is_said_to_be_signed_out_only_where_it_is() {
    let said = |sessions, watching| by_record(Ended { sessions, watching });
    assert!(said(true, false).contains("is signed out of lemonfiber"));
    assert!(said(false, false).contains("could not be signed out of"));
    assert!(said(true, true).contains("may go on until the media server answers"));
    assert!(!said(true, false).contains("live television"));
}
