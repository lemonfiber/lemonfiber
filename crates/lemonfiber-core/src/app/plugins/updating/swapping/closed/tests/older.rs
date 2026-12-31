//! An undo over older data of somebody who changed their password since.

use super::{house, keeping_out};
use crate::app::staying::{Changes, Staying};
use crate::test_support::media;

/// What an undo says, and whose account it switches off, where Ada and Bea are in the household
/// as `now` says and `changed` is what is told of changed passwords.
async fn undone(
    name: &str,
    now: &[&str],
    changed: Changes,
) -> (Vec<(String, String)>, Vec<String>) {
    let (ctx, http) = house(name, true);
    let mut now: Vec<_> = now.iter().map(|id| media::member(id, id, true)).collect();
    for one in now.iter_mut().take(1) {
        one.access.administrator = true;
    }
    let staying = Staying {
        now: Some(now),
        removed: Vec::new(),
        changed: Some(changed),
        ..Staying::default()
    };
    let (came, out) = keeping_out(&ctx, &staying)
        .await
        .unwrap_or_else(|| unreachable!("the media server is installed"));
    assert_eq!(came, Ok(()));
    let said = out
        .said
        .into_iter()
        .map(|one| (one.target, one.because.why()));
    let off = media::asked_about(&http.requests(), "suspend");
    (said.collect(), off)
}

/// Whoever changed their password since is named and stays on; whoever is kept out for another
/// reason is not named for this.
#[tokio::test(start_paused = true)]
async fn whoever_changed_their_password_since_is_named_and_stays_switched_on() {
    let changed = || Changes::Told {
        whose: vec!["a7f3".to_owned(), "b8e4".to_owned()],
        is_whole: true,
    };
    let (said, off) = undone("closed-older", &["a7f3", "b8e4"], changed()).await;
    let names: Vec<&str> = said.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["Ada", "Bea"]);
    assert!(said
        .iter()
        .all(|(_, why)| why.contains("the older one opens")));
    assert!(off.is_empty());

    let (said, off) = undone("closed-older-gone", &["a7f3"], changed()).await;
    let again: Vec<&str> = said
        .iter()
        .filter(|(_, why)| why.contains("the older one opens"))
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(again, ["Ada"]);
    assert_eq!(off, ["b8e4"]);
}

/// A media server set up anew since has a record of other accounts, so it names nobody of these.
#[tokio::test(start_paused = true)]
async fn a_media_server_set_up_anew_names_nobody_whose_older_password_works() {
    let changed = Changes::Told {
        whose: vec!["a7f3".to_owned()],
        is_whole: true,
    };
    let (said, _) = undone("closed-older-anew", &["another"], changed).await;
    assert!(said
        .iter()
        .all(|(_, why)| !why.contains("the older one opens")));
    let untold = said
        .iter()
        .any(|(_, why)| why.contains("nobody can be named"));
    assert!(untold, "{said:?}");
}
