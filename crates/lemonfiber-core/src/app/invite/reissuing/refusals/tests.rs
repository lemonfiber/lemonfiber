use super::{by_record, would_not_reset};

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
    assert!(by_record(true).contains("is signed out of lemonfiber"));
    assert!(by_record(false).contains("could not be signed out of"));
}
