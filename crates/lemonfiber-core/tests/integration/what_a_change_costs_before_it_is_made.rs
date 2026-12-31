//! Changing one setting, driven through the dispatcher: what the change would do,
//! what it takes to make it, and what happens to the file when it cannot be made.
//!
//! From here rather than only from a `#[cfg(test)]` module for the reason the forms
//! listing and the machine's own commands are: the app layer is compiled twice, and a
//! path exercised only in-crate has its coverage counted from the copy that never ran.
//! The envelope is serialised here too, since what a browser reads about a staged
//! change is the core's promise rather than the terminal's.
//!
//! **What is asserted is the file on disk beside the answer.** A report that said a
//! change was staged while the setting had already moved would be the failure the whole
//! gate exists to prevent, and a report is not evidence of its own truthfulness.

use std::path::{Path, PathBuf};

use lemonfiber_core::app::{dispatch, Command, Ctx, Outcome, Setting};
use lemonfiber_core::config::{
    store, Resending, Settings, DATA_ROOT_KEY, IDEMPOTENCY_KEYS_KEY, IDEMPOTENCY_MINUTES_KEY,
    INDEXER_APIKEY_KEY, PROVIDER_PORT_KEY,
};
use lemonfiber_core::model::ConfigReport;
use lemonfiber_core::reconfigure::{Cost, Stance};
use lemonfiber_fixtures::http::{Answer, Fake};

/// A search a Torznab indexer answers with, which proves a key.
const ANSWERED: &str = "<rss><channel><item/></channel></rss>";

/// A settings file at a scratch path of this test's own, holding `contents`.
fn env_at(name: &str, contents: &str) -> lemonfiber_fixtures::scratch::Scratch {
    let path = lemonfiber_fixtures::scratch::Scratch::new(&format!("review-{name}")).within(".env");
    assert!(
        std::fs::write(&path, contents).is_ok(),
        "the scratch settings file is written"
    );
    path
}

/// A machine whose settings live at `env_file`.
fn ctx(env_file: PathBuf) -> Ctx {
    lemonfiber_testing::a_live_context()
        .settings(Settings {
            env_file: Some(env_file),
            home: Some(PathBuf::from("/home/op")),
            ..Settings::default()
        })
        .build()
}

/// The same, reaching every service through a transport that answers `answer`.
fn reaching(env_file: PathBuf, answer: Answer) -> Ctx {
    ctx(env_file).with_http(Fake::always(answer))
}

/// What a change to one setting came to.
async fn changing(ctx: &Ctx, key: &str, value: &str, confirmed: bool) -> Option<ConfigReport> {
    let asked = Command::ConfigSet(Setting::to(key, value).typed().agreed(confirmed));
    match dispatch(asked, ctx).await {
        Ok(Outcome::Config(report)) => Some(report),
        _ => None,
    }
}

/// What a setting holds on disk now.
/// What `key` reads as at `path`, a credential from the secret store it is held in.
fn on_disk(path: &Path, key: &str) -> Option<String> {
    store::read(path)
        .ok()
        .map(|file| lemonfiber_core::stored_over(&ctx(path.to_path_buf()), file))
        .and_then(|file| file.get(key).map(str::to_owned))
}

#[tokio::test]
async fn a_consequential_change_is_staged_with_its_difference_and_its_cost() {
    let path = env_at("staged", "DATA_ROOT=/srv/old\n");
    let staged = changing(&ctx(path.to_path_buf()), DATA_ROOT_KEY, "/srv/new", false).await;

    let review = staged.as_ref().and_then(|report| report.review.clone());
    assert_eq!(
        review.as_ref().map(|review| review.stance),
        Some(Stance::Pending)
    );
    assert_eq!(
        review.as_ref().map(|review| review.change.cost),
        Some(Cost::Consequential)
    );
    assert_eq!(
        review.map(|review| (review.change.from, review.change.to)),
        Some((Some("/srv/old".to_owned()), "/srv/new".to_owned()))
    );
    assert!(
        staged
            .and_then(|report| report.consequence)
            .is_some_and(|said| said.contains("points at nothing")),
        "the sharpest consequence in the product was not stated before the change"
    );
    assert_eq!(
        on_disk(&path, DATA_ROOT_KEY).as_deref(),
        Some("/srv/old"),
        "a change nobody agreed to reached the file"
    );
}

#[tokio::test]
async fn the_same_change_confirmed_is_the_one_that_lands() {
    let path = env_at("confirmed", "DATA_ROOT=/srv/old\n");
    let applied = changing(&ctx(path.to_path_buf()), DATA_ROOT_KEY, "/srv/new", true).await;

    assert_eq!(
        applied.and_then(|report| report.review).map(|r| r.stance),
        Some(Stance::Applied)
    );
    assert_eq!(on_disk(&path, DATA_ROOT_KEY).as_deref(), Some("/srv/new"));
}

/// What a browser is handed about a staged change, which is the core's promise
/// rather than anything the terminal decided about how to say it.
#[tokio::test]
async fn a_staged_change_serialises_with_its_difference_and_where_it_stands() {
    let path = env_at("envelope", "DATA_ROOT=/srv/old\n");
    let asked = Command::ConfigSet(Setting::to(DATA_ROOT_KEY, "/srv/new").typed());
    let json = dispatch(asked, &ctx(path.to_path_buf()))
        .await
        .ok()
        .map(Outcome::envelope)
        .and_then(|envelope| envelope.to_json())
        .unwrap_or_default();

    assert!(json.contains(r#""kind":"config""#), "{json}");
    assert!(json.contains(r#""stance":"pending""#), "{json}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&json)
            .ok()
            .and_then(|read| read.pointer("/data/review/change/cost").cloned()),
        Some(serde_json::Value::from("consequential")),
        "{json}"
    );
    assert!(json.contains(r#""from":"/srv/old""#), "{json}");
    assert!(json.contains(r#""to":"/srv/new""#), "{json}");
}

#[tokio::test]
async fn a_replacement_key_the_indexer_refuses_leaves_the_working_one_in_place() {
    let path = env_at(
        "refused",
        "INDEXER_URL=https://indexer.example/api\nINDEXER_APIKEY=old-key\n",
    );
    let ctx = reaching(path.to_path_buf(), Answer::reply(401, ""));
    let outcome = changing(&ctx, INDEXER_APIKEY_KEY, "mistyped", false).await;

    let review = outcome.and_then(|report| report.review);
    assert_eq!(
        review.as_ref().map(|review| review.stance),
        Some(Stance::Blocked)
    );
    assert!(
        review
            .and_then(|review| review.refusal)
            .map(|why| why.why())
            .is_some_and(|why| why.contains("the one in force was kept")),
        "the refusal says nothing about what was kept"
    );
    assert_eq!(
        on_disk(&path, INDEXER_APIKEY_KEY).as_deref(),
        Some("old-key")
    );
}

#[tokio::test]
async fn a_replacement_key_the_indexer_accepts_is_the_one_that_lands() {
    let path = env_at(
        "accepted",
        "INDEXER_URL=https://indexer.example/api\nINDEXER_APIKEY=old-key\n",
    );
    let ctx = reaching(path.to_path_buf(), Answer::reply(200, ANSWERED));
    let outcome = changing(&ctx, INDEXER_APIKEY_KEY, "new-key", false).await;

    assert_eq!(
        outcome.and_then(|report| report.review).map(|r| r.stance),
        Some(Stance::Applied)
    );
    assert_eq!(
        on_disk(&path, INDEXER_APIKEY_KEY).as_deref(),
        Some("new-key")
    );
}

/// A value the product cannot read is not a credential question at all: nothing
/// could be dialled and nothing could correct it, so the file is left alone.
#[tokio::test]
async fn a_value_that_cannot_be_read_leaves_the_file_alone_and_says_why() {
    let path = env_at(
        "unreadable",
        "USENET_HOST=news.example.net\nUSENET_PORT=563\nUSENET_USER=someone\n\
         USENET_PASS=old-pass\nUSENET_TLS=on\n",
    );
    let outcome = changing(
        &ctx(path.to_path_buf()),
        PROVIDER_PORT_KEY,
        "not-a-port",
        true,
    )
    .await;

    let review = outcome.and_then(|report| report.review);
    assert_eq!(
        review.as_ref().map(|review| review.stance),
        Some(Stance::Blocked)
    );
    assert!(
        review
            .and_then(|review| review.refusal)
            .map(|why| why.why())
            .is_some_and(|why| why.contains("1 to 65535")),
        "the refusal names nothing a port could be corrected to"
    );
    assert_eq!(on_disk(&path, PROVIDER_PORT_KEY).as_deref(), Some("563"));
}

#[tokio::test]
async fn how_long_and_how_many_resent_actions_are_remembered_is_refused_outside_its_range() {
    let path = env_at("resending", "");
    let machine = ctx(path.to_path_buf());
    for (key, value) in [
        (IDEMPOTENCY_MINUTES_KEY, "0"),
        (IDEMPOTENCY_MINUTES_KEY, "an hour"),
        (IDEMPOTENCY_KEYS_KEY, "4097"),
    ] {
        let review = changing(&machine, key, value, true)
            .await
            .and_then(|report| report.review);
        let stance = review.as_ref().map(|review| review.stance);
        assert_eq!(stance, Some(Stance::Blocked), "{key}={value}");
        let refusal = review
            .and_then(|review| review.refusal)
            .map(|why| why.why())
            .unwrap_or_default();
        assert!(refusal.contains(key), "{refusal}");
        assert_eq!(on_disk(&path, key), None, "{key}={value}");
    }
}

#[tokio::test]
async fn how_long_and_how_many_resent_actions_are_remembered_is_written_and_read_back() {
    let path = env_at("resending-kept", "");
    let machine = ctx(path.to_path_buf());
    changing(&machine, IDEMPOTENCY_MINUTES_KEY, "45", true).await;
    changing(&machine, IDEMPOTENCY_KEYS_KEY, "64", true).await;
    let read = store::read(&path)
        .map(|file| Resending::from_env(&file))
        .ok();
    assert_eq!(
        read,
        Some(Resending {
            within: std::time::Duration::from_secs(45 * 60),
            at_most: 64,
        })
    );
}
