use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use serde_json::json;

use super::{opens_again, Changes};
use crate::app::Ctx;
use crate::config::Settings;
use crate::instant::Instant;
use crate::ports::service::Member;
use crate::test_support::{a_context, env_at, media};

/// When the older data was copied.
const COPIED: Instant = Instant::from_seconds(1_800_000_000);

/// What is said by a media server that answers `answer` where it is asked whose password was
/// changed, and what it was asked.
async fn said(answer: Answer) -> (Changes, Arc<Fake>) {
    let http = Fake::by_path(vec![(media::identity("passwords_changed"), answer)]);
    let env_file = env_at("older-password", "a-password");
    let ctx: Ctx = a_context()
        .engine(Arc::new(media::running()))
        .settings(Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(env_file.with_file_name("data").join("stack")),
            ..Settings::default()
        })
        .holding(env_file)
        .build()
        .with_http(http.clone());
    media::moved_in(&ctx);
    let Ok(manifest) = ctx.stack.manifest() else {
        unreachable!("the stack has a manifest")
    };
    (Changes::asked(&ctx, &manifest, COPIED).await, http)
}

/// Somebody known as `id`, with a password where `has_one`.
fn somebody(id: &str, has_one: bool) -> Member {
    media::member(id, id, has_one)
}

/// The names `changes` says the older password of works again of, and whether something of it could
/// not be told.
fn among(changes: &Changes, back: &[Member]) -> (Vec<String>, Option<String>) {
    let older = changes.among(back, "jellyfin");
    let names = older.whose.iter().map(|one| one.name.clone()).collect();
    (names, older.untold)
}

/// One changed in the very second the data was copied counts, and so does one the record gives no
/// moment for; one from before does not.
#[tokio::test]
async fn whoever_changed_their_password_since_is_named() {
    let at = |seconds: u64| json!(Instant::from_seconds(seconds));
    let (changes, http) = said(media::answered(&json!({
        "reaches_back": true,
        "changed": [
            { "member": "since", "at": at(COPIED.seconds() + 60) },
            { "member": "that-second", "at": at(COPIED.seconds()) },
            { "member": "undated", "at": null },
            { "member": "before", "at": at(COPIED.seconds() - 1) },
            { "member": "without-one", "at": at(COPIED.seconds() + 60) },
            { "member": "own", "at": at(COPIED.seconds() + 60) },
        ],
    })))
    .await;
    let mut own = media::member("own", crate::config::MEDIA_SERVER_ADMIN_USER, true);
    own.access.administrator = true;
    let mut back = ["since", "that-second", "undated", "before", "nobody"]
        .map(|id| somebody(id, true))
        .to_vec();
    back.extend([somebody("without-one", false), own]);

    let (names, untold) = among(&changes, &back);

    assert_eq!(names, ["since", "that-second", "undated"]);
    assert_eq!(untold, None);
    let asked = media::asked(&http.requests(), "passwords_changed");
    let from = asked.first().and_then(|asked| asked.get("since").cloned());
    assert_eq!(from, Some(at(COPIED.seconds() - 1)));
}

/// A record that begins later may miss somebody, and one that cannot be read names nobody: neither
/// is ever taken for nobody having changed one.
#[tokio::test]
async fn what_the_record_cannot_tell_is_said() {
    let short = json!({ "reaches_back": false, "changed": [{ "member": "since", "at": null }] });
    let (changes, _) = said(media::answered(&short)).await;
    let (names, untold) = among(&changes, &[somebody("since", true)]);
    assert_eq!(names, ["since"]);
    assert!(untold.is_some_and(|why| why.contains("there may be more")));

    let (changes, _) = said(media::refusing()).await;
    assert_eq!(changes, Changes::Untold);
    let (names, untold) = among(&changes, &[somebody("since", true)]);
    assert!(names.is_empty());
    assert!(untold.is_some_and(|why| why.contains("nobody can be named")));
}

/// Nothing that could be asked says nothing.
#[tokio::test]
async fn without_a_media_server_it_cannot_be_told() {
    let ctx = a_context().build();
    let Ok(manifest) = ctx.stack.manifest() else {
        unreachable!("the stack has a manifest")
    };
    assert_eq!(
        Changes::asked(&ctx, &manifest, COPIED).await,
        Changes::Untold
    );
}

#[test]
fn whoever_it_is_true_of_is_told_which_one_works_and_how_to_end_it() {
    let said = opens_again(&somebody("Bea", true), "jellyfin", "the update was undone");
    assert_eq!(said.target, "Bea");
    for part in [
        "when the update was undone",
        "the older one opens their account in jellyfin again",
        "lemonfiber reissue Bea",
    ] {
        let said = said.because.why();
        assert!(said.contains(part), "{part}: {said}");
    }
}
