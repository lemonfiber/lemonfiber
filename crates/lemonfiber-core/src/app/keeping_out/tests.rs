use lemonfiber_fixtures::guarded::Kept;

use super::{made::Record, told, unrefused};
use crate::app_keys::DECLINE_APP;
use crate::ports::digest::sha256;
use crate::ports::service::Guarded;

fn keeping(keys: &[&str]) -> Guarded {
    let mut keys: Vec<String> = keys.iter().map(|key| sha256(key)).collect();
    keys.sort_unstable();
    Guarded {
        kept_out: keys,
        ..lemonfiber_fixtures::upstream::stream::guarded()
    }
}

/// How telling `guard` of `key`, just made and remembered, came out.
async fn telling(guard: &Kept, key: &str) -> Result<(), String> {
    let hash = sha256(key);
    let remembering = |held: &[String]| {
        let mut record = Record::default();
        record.kept_already(held);
        record.made(DECLINE_APP, "jellyfin", &hash);
        Ok(record)
    };
    let record = remembering(&[])?;
    told(guard, record, &hash, &remembering).await.map(drop)
}

#[tokio::test]
async fn a_new_key_is_named_beside_the_old_ones_and_nothing_else_changes() {
    let guard = Kept::default().enforcing(keeping(&["old"]));
    assert_eq!(telling(&guard, "new").await, Ok(()));
    assert_eq!(guard.enforced(), Some(keeping(&["old", "new"])));
}

#[tokio::test]
async fn a_guard_refusing_the_key_already_or_letting_nobody_in_is_handed_nothing() {
    let refusing = Kept::default().enforcing(keeping(&["new"]));
    for guard in [refusing, Kept::default()] {
        assert_eq!(telling(&guard, "new").await, Ok(()));
        assert!(guard.handed().is_empty());
    }
}

#[tokio::test]
async fn a_guard_not_taking_the_key_says_why_without_naming_it() {
    let guard = Kept::refusing().enforcing(keeping(&["old"]));
    let why = telling(&guard, "new").await.err().unwrap_or_default();
    assert!(why.contains("could not be told"), "{why}");
    assert!(!why.contains(&sha256("new")), "{why}");
    assert_eq!(guard.enforced(), Some(keeping(&["old"])));
}

#[tokio::test]
async fn a_guard_that_takes_the_key_and_does_not_refuse_it_stops_the_key() {
    let guard = Kept::default().enforcing(keeping(&["old"])).keyless();
    let why = telling(&guard, "new").await.err().unwrap_or_default();
    assert_eq!(guard.handed(), vec![keeping(&["old", "new"])]);
    for said in ["could not be told", "does not refuse 2"] {
        assert!(why.contains(said), "{said}: {why}");
    }
}

#[tokio::test]
async fn a_guard_not_answering_what_it_enforces_is_handed_nothing_and_stops_the_key() {
    let guard = Kept::default().untold();
    let why = telling(&guard, "new").await.err().unwrap_or_default();
    assert!(why.contains("could not be told"), "{why}");
    assert!(guard.handed().is_empty());
}

#[test]
fn keys_a_guard_leaves_out_are_counted() {
    let wanted = keeping(&["one", "two"]);
    assert_eq!(unrefused(&wanted, Some(&wanted)), None);
    for held in [Some(keeping(&["one"])), None] {
        let missing = if held.is_some() {
            "refuse 1 of"
        } else {
            "refuse 2 of"
        };
        assert!(
            unrefused(&wanted, held.as_ref()).is_some_and(|said| said.contains(missing)),
            "{held:?}"
        );
    }
}
