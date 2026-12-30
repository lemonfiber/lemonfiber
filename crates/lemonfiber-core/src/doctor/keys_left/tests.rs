//! What the diagnosis says of keys left at a media server.

use super::*;

/// The keys a test says may be left.
struct Leaving(Vec<Keys>);

impl Leaves for Leaving {
    fn left(&self) -> Vec<Keys> {
        self.0.clone()
    }
}

/// What the check finds where `left` is.
async fn found(left: Vec<Keys>) -> Vec<Finding> {
    let check = KeysLeftCheck::new(Arc::new(Leaving(left)));
    assert_eq!(check.category(), Category::Services);
    check.run().await
}

#[tokio::test]
async fn none_left_passes() {
    let said = found(Vec::new()).await;

    assert!(
        matches!(said.as_slice(), [one] if matches!(one.verdict, Verdict::Pass { note: None })),
        "{said:?}"
    );
}

/// The server, each name its keys are filed under and both ways to be rid of them are said.
#[tokio::test]
async fn keys_that_may_be_left_are_warned_of_with_what_takes_them_away() {
    let said = found(vec![Keys {
        server: "Jellyfin".to_owned(),
        names: vec!["lemonfiber-request-gate".to_owned(), "Seerr".to_owned()],
    }])
    .await;

    let [Finding {
        verdict: Verdict::Warn(problem),
        ..
    }] = said.as_slice()
    else {
        unreachable!("one warning is found: {said:?}");
    };
    assert_eq!(problem.code, KEYS_LEFT);
    let text = format!("{problem:?}");
    for part in [
        "Jellyfin (filed as lemonfiber-request-gate or Seerr)",
        "lemonfiber seed",
        "delete them in Jellyfin itself",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
}
