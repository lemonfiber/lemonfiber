use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};

use super::righted;
use crate::app::targets::{hosted, record_secret, recorded_secret};
use crate::app::Ctx;
use crate::ports::service::Signed;
use crate::test_support::media;

/// The password the backup holds, and the one that replaced it.
const PASSWORDS: [&str; 2] = ["from-the-backup", "in-force-now"];

/// The media server signing its administrator in, or not.
fn signs_in(is_taken: bool) -> Answer {
    media::answered(&is_taken.then(|| Signed {
        id: "admin".to_owned(),
        token: "token".to_owned(),
    }))
}

/// A machine whose store holds the password in force and the one before it, whose media server
/// takes each password it is asked about as `taken` says in turn, and claims as `claims` says.
fn machine(name: &str, taken: &[bool], claims: bool, set: Answer) -> (Ctx, Arc<Fake>) {
    let env_file = crate::test_support::env_at(name, PASSWORDS[0]);
    let http = Fake::by_path_in_turn(vec![
        (
            media::identity("whoever"),
            taken.iter().copied().map(signs_in).collect(),
        ),
        (media::identity("claim"), vec![media::answered(&claims)]),
        (media::identity("standing"), vec![media::answered(&false)]),
        (
            media::identity("sessions"),
            vec![media::answered(&Vec::<Signed>::new())],
        ),
        (media::identity("replace_admin_password"), vec![set]),
    ]);
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(env_file.with_file_name("data").join("stack")),
            ..crate::config::Settings::default()
        })
        .holding(env_file)
        .build()
        .with_http(http.clone())
        .with_patience(std::time::Duration::ZERO);
    let ctx = media::reaching(ctx);
    let setting = server(&ctx).setting;
    assert!(record_secret(&ctx, &setting, PASSWORDS[1], "test").is_ok());
    (ctx, http)
}

/// The media server of `ctx`.
fn server(ctx: &Ctx) -> crate::app::targets::MediaServer {
    let manifest = ctx.stack.manifest().ok();
    let server = manifest.and_then(|manifest| hosted(ctx, &manifest));
    server.unwrap_or_else(|| unreachable!("the machine has a media server"))
}

/// What putting the password in force back on `ctx`'s media server came to.
async fn putting_back(ctx: &Ctx) -> Result<Option<String>, String> {
    match ctx.stack.manifest() {
        Ok(manifest) => righted(ctx, &manifest).await,
        Err(why) => unreachable!("the stack reads: {why:?}"),
    }
}

/// The password the media server's adapter holds.
fn handed(ctx: &Ctx) -> Option<String> {
    let at = server(ctx).filler.confined_to?;
    let text = std::fs::read(at.join(lemonfiber_contract::adapter::UPSTREAM_FILE)).ok()?;
    let held: serde_json::Value = serde_json::from_slice(&text).ok()?;
    Some(held.get("password")?.as_str()?.to_owned())
}

/// The password `operation` was asked to set each time, in order.
fn set_to(http: &Fake, operation: &str, field: &str) -> Vec<String> {
    media::asked(&http.requests(), operation)
        .iter()
        .filter_map(|asked| Some(asked.get(field)?.as_str()?.to_owned()))
        .collect()
}

/// The older password opens the server once, to put the one in force back, and is refused
/// afterwards; it is never kept as the one in force.
#[tokio::test(start_paused = true)]
async fn the_older_password_puts_the_one_in_force_back_and_opens_nothing_afterwards() {
    let taken = [false, true, false, true];
    let (ctx, http) = machine("admin-older", &taken, false, media::taken());

    assert_eq!(putting_back(&ctx).await, Ok(None));

    let set = set_to(&http, "replace_admin_password", "replacement");
    assert_eq!(set, [PASSWORDS[1]]);
    let tried = set_to(&http, "whoever", "password");
    let [older, current] = PASSWORDS;
    assert_eq!(tried, [current, older, older, current]);
    assert_eq!(handed(&ctx).as_deref(), Some(PASSWORDS[1]));
    let setting = server(&ctx).setting;
    assert_eq!(
        recorded_secret(&ctx, &setting).as_deref(),
        Some(PASSWORDS[1])
    );
}

/// A server that goes on taking the older password is not let out, and neither is one that would
/// not take the one in force.
#[tokio::test(start_paused = true)]
async fn a_server_the_older_password_still_opens_stays_stopped() {
    let (ctx, _) = machine("admin-still", &[false, true, true], false, media::taken());
    let why = putting_back(&ctx).await.err().unwrap_or_default();
    assert!(why.contains("still takes the earlier password"), "{why}");

    let refused = Answer::reply(500, "{}");
    let (ctx, _) = machine("admin-unset", &[false, true], false, refused);
    let why = putting_back(&ctx).await.err().unwrap_or_default();
    assert!(
        why.contains("was not seen to take the one in force"),
        "{why}"
    );
    assert_eq!(handed(&ctx).as_deref(), Some(PASSWORDS[1]));
}

/// Only the adapter came back, so the server takes the password in force and the adapter is handed
/// it.
#[tokio::test(start_paused = true)]
async fn an_adapter_that_came_back_alone_is_handed_the_password_in_force() {
    let (ctx, http) = machine("admin-adapter", &[true, false, true], false, media::taken());
    assert_eq!(putting_back(&ctx).await, Ok(None));
    assert_eq!(handed(&ctx).as_deref(), Some(PASSWORDS[1]));
    assert!(media::asked(&http.requests(), "replace_admin_password").is_empty());
}

/// A server from before it was given a password is given the one in force.
#[tokio::test(start_paused = true)]
async fn a_server_that_came_back_without_a_password_is_given_the_one_in_force() {
    let (ctx, http) = machine("admin-none", &[false, false], true, media::taken());
    assert_eq!(putting_back(&ctx).await, Ok(None));
    assert_eq!(set_to(&http, "claim", "password"), [PASSWORDS[1]]);
    assert_eq!(handed(&ctx).as_deref(), Some(PASSWORDS[1]));
}

/// One no to a password is not the last word, since an account closed over wrong ones says no to
/// the right one too. Where none known here opens it, that is said with what goes on.
#[tokio::test(start_paused = true)]
async fn a_password_nobody_here_knows_is_said_after_the_server_was_asked_again() {
    let (ctx, _) = machine(
        "admin-closed",
        &[false, false, true, false, true],
        false,
        media::taken(),
    );
    assert_eq!(putting_back(&ctx).await, Ok(None));

    let (ctx, http) = machine("admin-unknown", &[false], false, media::taken());
    let why = putting_back(&ctx).await.err().unwrap_or_default();
    assert!(why.contains("does not hold any more"), "{why}");
    assert_eq!(set_to(&http, "whoever", "password").len(), 4);
    assert!(media::asked(&http.requests(), "replace_admin_password").is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_server_that_does_not_answer_is_said_to_be_silent() {
    let (ctx, _) = machine("admin-silent", &[true], false, media::taken());
    let ctx = ctx.with_http(Fake::always(media::unavailable()));
    let why = putting_back(&ctx).await.err().unwrap_or_default();
    assert!(why.contains("did not answer"), "{why}");
}
