use super::super::{journalled, unwatched};
use super::scratch;
use crate::config::held;
use crate::journal::{Change, Kind};

/// What was watched is taken out of the journal only by whoever holds it, as a change is
/// recorded, so neither writes over the other.
#[test]
fn what_was_watched_is_not_taken_out_of_a_journal_that_cannot_be_held() {
    let dir = scratch("journal-unheld");
    let path = dir.join("journal.jsonl");
    let change = Change {
        at: lemonfiber_fixtures::ports::STAMPED,
        operation: "cleanup".to_owned(),
        target: "radarr".to_owned(),
        kind: Kind::cleaned("/data/movies/The Matrix.mkv"),
    };
    assert!(journalled(&path, &[change]).is_ok());
    let before = std::fs::read_to_string(&path).ok();
    let lock = held::beside(&path);
    assert!(std::fs::remove_file(&lock).is_ok());
    assert!(std::fs::create_dir(&lock).is_ok());

    assert!(unwatched(&path).is_err(), "nothing was taken out");
    assert_eq!(std::fs::read_to_string(&path).ok(), before);

    assert!(std::fs::remove_dir(&lock).is_ok());
    assert!(matches!(unwatched(&path), Ok(1)));
}
