use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};

use super::{righted, Unrighted};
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
/// takes each password it is asked about as `taken` says in turn.
fn machine(name: &str, taken: &[bool], set: Answer) -> (Ctx, Arc<Fake>) {
    let env_file = crate::test_support::env_at(name, PASSWORDS[0]);
    let http = Fake::by_path_in_turn(vec![
        (
            media::identity("whoever"),
            taken.iter().copied().map(signs_in).collect(),
        ),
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
    for password in PASSWORDS {
        assert!(record_secret(&ctx, &setting, password, "test").is_ok());
    }
    (ctx, http)
}

/// The media server of `ctx`.
fn server(ctx: &Ctx) -> crate::app::targets::MediaServer {
    let manifest = ctx.stack.manifest().ok();
    let server = manifest.and_then(|manifest| hosted(ctx, &manifest));
    server.unwrap_or_else(|| unreachable!("the machine has a media server"))
}

/// What putting the password in force back on `ctx`'s media server came to.
async fn putting_back(ctx: &Ctx) -> Result<Option<String>, Unrighted> {
    match ctx.stack.manifest() {
        Ok(manifest) => righted(ctx, &manifest).await,
        Err(why) => unreachable!("the stack reads: {why:?}"),
    }
}

/// Why the server of `ctx` stays stopped.
async fn stays_stopped(ctx: &Ctx) -> String {
    match putting_back(ctx).await {
        Err(Unrighted::Shut(why)) => why,
        other => unreachable!("it stays stopped: {other:?}"),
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
    let (ctx, http) = machine("admin-older", &taken, media::taken());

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
    let (ctx, _) = machine("admin-still", &[false, true, true], media::taken());
    let why = stays_stopped(&ctx).await;
    assert!(why.contains("still takes the earlier password"), "{why}");

    let refused = Answer::reply(500, "{}");
    let (ctx, _) = machine("admin-unset", &[false, true], refused);
    let why = stays_stopped(&ctx).await;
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
    let (ctx, http) = machine("admin-adapter", &[true, false, true], media::taken());
    assert_eq!(putting_back(&ctx).await, Ok(None));
    assert_eq!(handed(&ctx).as_deref(), Some(PASSWORDS[1]));
    assert!(media::asked(&http.requests(), "replace_admin_password").is_empty());
}

/// A server from before it was given a password is given the one in force.
#[tokio::test(start_paused = true)]
async fn a_server_that_came_back_without_a_password_is_given_the_one_in_force() {
    let taken = [false, false, true, false, true];
    let (ctx, http) = machine("admin-none", &taken, media::taken());
    assert_eq!(putting_back(&ctx).await, Ok(None));
    let [older, current] = PASSWORDS;
    let set = set_to(&http, "replace_admin_password", "replacement");
    assert_eq!(set, [current]);
    let tried = set_to(&http, "whoever", "password");
    assert_eq!(tried, [current, older, "", "", current]);
    assert_eq!(handed(&ctx).as_deref(), Some(current));
}

/// Where such a server does not take the one in force, somebody at this machine has to give it
/// that one, so it is said under which name it is kept.
#[tokio::test(start_paused = true)]
async fn a_server_that_opens_without_a_password_and_takes_none_is_left_to_the_operator() {
    let refused = Answer::reply(500, "{}");
    let (ctx, _) = machine("admin-bare", &[false, false, true], refused);

    let came = putting_back(&ctx).await;

    assert!(
        matches!(&came, Err(Unrighted::Open { why, held_as })
            if why.contains("did not give") && *held_as == server(&ctx).setting),
        "{came:?}"
    );
    assert_eq!(handed(&ctx).as_deref(), Some(PASSWORDS[1]));
}

/// Data from before the first setup was finished leaves that setup to whoever reaches the server
/// first, so it is finished with the password in force.
#[tokio::test(start_paused = true)]
async fn a_server_that_was_never_set_up_is_set_up_with_the_password_in_force() {
    for (name, answer, is_done) in [
        ("admin-unfinished", media::taken(), true),
        ("admin-unfinishable", Answer::reply(500, "{}"), false),
    ] {
        let (ctx, _) = machine(name, &[], media::taken());
        let http = Fake::by_path_in_turn(vec![
            (
                media::identity("startup_completed"),
                vec![media::answered(&false)],
            ),
            (media::identity("create_admin"), vec![answer]),
        ]);
        let ctx = ctx.with_http(http.clone());

        let came = putting_back(&ctx).await;

        assert_eq!(came == Ok(None), is_done, "{came:?}");
        let said = format!("{came:?}");
        assert!(is_done || said.contains("before its first setup was finished"));
        assert_eq!(set_to(&http, "create_admin", "password"), [PASSWORDS[1]]);
        assert!(set_to(&http, "whoever", "password").is_empty());
    }
}

/// A media server says while it starts that its first setup is not finished, whatever it holds, so
/// one that does not take the setup is asked again, and its password is put back once it is up.
#[tokio::test(start_paused = true)]
async fn a_server_that_still_starts_is_not_taken_for_one_that_was_never_set_up() {
    let (ctx, _) = machine("admin-starting", &[], media::taken());
    let http = Fake::by_path_in_turn(vec![
        (
            media::identity("startup_completed"),
            vec![media::answered(&false), media::answered(&true)],
        ),
        (media::identity("create_admin"), vec![media::unavailable()]),
        (
            media::identity("whoever"),
            [true, false, true].into_iter().map(signs_in).collect(),
        ),
        (media::identity("standing"), vec![media::answered(&false)]),
        (
            media::identity("sessions"),
            vec![media::answered(&Vec::<Signed>::new())],
        ),
    ]);
    let patient = std::time::Duration::from_secs(5);
    let ctx = ctx.with_http(http.clone()).with_patience(patient);

    assert_eq!(putting_back(&ctx).await, Ok(None));

    assert_eq!(set_to(&http, "create_admin", "password").len(), 1);
    assert_eq!(handed(&ctx).as_deref(), Some(PASSWORDS[1]));
}

/// One no to a password is not the last word, since an account closed over wrong ones says no to
/// the right one too. Where none known here opens it, that is said with what goes on.
#[tokio::test(start_paused = true)]
async fn a_password_nobody_here_knows_is_said_after_the_server_was_asked_again() {
    let (ctx, _) = machine(
        "admin-closed",
        &[false, false, false, true, false, true],
        media::taken(),
    );
    assert_eq!(putting_back(&ctx).await, Ok(None));

    let (ctx, http) = machine("admin-unknown", &[false], media::taken());
    let why = stays_stopped(&ctx).await;
    assert!(why.contains("does not hold any more"), "{why}");
    assert_eq!(set_to(&http, "whoever", "password").len(), 6);
    assert!(media::asked(&http.requests(), "replace_admin_password").is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_server_that_does_not_answer_is_said_to_be_silent() {
    let (ctx, _) = machine("admin-silent", &[true], media::taken());
    let ctx = ctx.with_http(Fake::always(media::unavailable()));
    let why = stays_stopped(&ctx).await;
    assert!(why.contains("did not answer"), "{why}");

    let (ctx, _) = machine("admin-refusing", &[], media::taken());
    let refusing = Fake::by_path_in_turn(vec![(
        media::identity("whoever"),
        vec![media::unavailable()],
    )]);
    let why = stays_stopped(&ctx.with_http(refusing)).await;
    assert!(why.contains("did not answer: "), "{why}");
}

/// A server that takes neither password and then says nothing of opening without one stays stopped,
/// and so does one nothing here can ask.
#[tokio::test(start_paused = true)]
async fn a_server_that_goes_silent_or_cannot_be_asked_stays_stopped() {
    let (ctx, _) = machine("admin-quiet", &[], media::taken());
    let quiet = Fake::by_path_in_turn(vec![(
        media::identity("whoever"),
        vec![signs_in(false), signs_in(false), media::unavailable()],
    )]);
    let why = stays_stopped(&ctx.clone().with_http(quiet)).await;
    assert!(why.contains("did not"), "{why}");

    let mut unasked = ctx;
    unasked.seams.engine = Arc::new(lemonfiber_fixtures::support::Reporting::absent());
    let why = stays_stopped(&unasked).await;
    assert!(
        why.contains(
            "did not answer: the engine would not say where jellyfin-adapter is published"
        ),
        "{why}"
    );
}
