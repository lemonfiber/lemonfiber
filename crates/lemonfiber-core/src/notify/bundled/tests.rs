//! The household's own ntfy signed in to with its plugin's account, and no other server
//! ever handed that account.

use super::reached_with;
use crate::app::Ctx;
use crate::model::{BackendKind, BackendProof, ChosenBy};
use crate::notify::backends::{Backend, Held};
use crate::settings::{Keeping, Source};
use crate::test_support::{a_placed, an_installed};

/// The port this machine publishes the plugin's ntfy on.
const PUBLISHED: u16 = 2586;

/// The password the plugin's account was minted with.
const PASSWORD: &str = "minted-for-the-household-ntfy";

/// A machine running the ntfy plugin's service on [`PUBLISHED`], its password kept where
/// `kept`.
fn a_machine(named: &str, kept: bool) -> Ctx {
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named(&format!("bundled-{named}"));
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    lemonfiber_fixtures::stack::manifest_without(&dir, "seerr");
    let mut ctx = crate::test_support::a_context()
        .holding(dir_scratch)
        .over(crate::stack::Source::External(Box::leak(
            dir.clone().into_boxed_path(),
        )))
        .build();
    ctx.settings.env_file = Some(dir.join(".env"));
    let mut register = crate::plugin::Register::empty();
    let _ = register.record(an_installed(
        "ntfy",
        vec![a_placed("ntfy", &[], Some(PUBLISHED))],
    ));
    if let Some(at) = crate::app::plugins::kept_at(&ctx) {
        let _ = std::fs::write(at, register.to_json().unwrap_or_default());
    }
    if kept {
        if let Some(secrets) = crate::settings::secrets_at(&ctx) {
            let name = crate::settings::named("ntfy", "password");
            let _ = crate::settings::kept(
                &secrets,
                &[Keeping {
                    name: &name,
                    value: PASSWORD,
                    from: Source::Minted,
                    at: 0,
                }],
                ctx.seams.random.as_ref(),
                &|_| Ok(()),
            );
        }
    }
    ctx
}

/// A back-end speaking `kind` at `url`.
fn backend(kind: BackendKind, url: &str) -> Backend {
    Backend {
        id: "home".to_owned(),
        kind,
        url: url.to_owned(),
        topic: Some("stack".to_owned()),
        chosen_by: ChosenBy::Operator,
        hosted: false,
        members: None,
        receivers: Vec::new(),
        attempts: 3,
        delays: vec![1],
        proof: BackendProof::Unproven,
        testing: None,
        last: None,
        failures: Vec::new(),
        retry: None,
        owed: Vec::new(),
        added: 0,
    }
}

/// The token `backend` is reached with on `ctx` where nothing was handed over for it.
fn token(ctx: &Ctx, backend: &Backend) -> Option<String> {
    reached_with(ctx, backend, Held::default()).token
}

#[test]
fn the_households_own_ntfy_is_signed_in_to_as_its_plugins_account() {
    let ctx = a_machine("own", true);

    let signed = token(&ctx, &backend(BackendKind::Ntfy, "http://127.0.0.1:2586"));
    let named = token(&ctx, &backend(BackendKind::Ntfy, "http://localhost:2586"));
    let six = token(&ctx, &backend(BackendKind::Ntfy, "http://[::1]:2586"));

    assert_eq!(signed, Some(format!("lemonfiber:{PASSWORD}")));
    assert_eq!(named, signed);
    assert_eq!(six, signed);
}

#[test]
fn a_token_handed_over_is_the_one_used() {
    let ctx = a_machine("handed", true);
    let held = Held {
        token: Some("tk_operator".to_owned()),
        reader: None,
    };

    let used = reached_with(
        &ctx,
        &backend(BackendKind::Ntfy, "http://127.0.0.1:2586"),
        held.clone(),
    );

    assert_eq!(used, held);
}

#[test]
fn no_other_server_is_handed_the_account() {
    let ctx = a_machine("elsewhere", true);

    let handed: Vec<Option<String>> = [
        backend(BackendKind::Ntfy, "https://ntfy.sh"),
        backend(BackendKind::Ntfy, "http://192.168.1.20:2586"),
        backend(BackendKind::Ntfy, "http://127.0.0.1:8080"),
        backend(BackendKind::Webhook, "http://127.0.0.1:2586"),
        backend(BackendKind::Ntfy, "not an address"),
        backend(BackendKind::Ntfy, "unix:/run/ntfy.sock"),
        backend(BackendKind::Ntfy, "http://[2001:db8::1]:2586"),
    ]
    .iter()
    .map(|one| token(&ctx, one))
    .collect();

    assert_eq!(handed, [None, None, None, None, None, None, None]);
}

#[test]
fn with_no_password_kept_nothing_is_signed_in_with() {
    let ctx = a_machine("unkept", false);

    assert_eq!(
        token(&ctx, &backend(BackendKind::Ntfy, "http://127.0.0.1:2586")),
        None
    );
}

#[test]
fn a_stack_that_cannot_be_read_hands_the_account_to_nobody() {
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named("bundled-unread");
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let ctx = crate::test_support::a_context()
        .holding(dir_scratch)
        .over(crate::stack::Source::External(Box::leak(
            dir.into_boxed_path(),
        )))
        .build();

    assert_eq!(
        token(&ctx, &backend(BackendKind::Ntfy, "http://127.0.0.1:2586")),
        None
    );
}

/// The household's own ntfy added on `ctx` at `topic`, and the topic it was kept with.
async fn added(ctx: &Ctx, url: &str, topic: Option<&str>) -> Result<Option<String>, String> {
    let adding = crate::notify::configuring::Adding {
        id: "home".to_owned(),
        kind: BackendKind::Ntfy,
        url: url.to_owned(),
        topic: topic.map(str::to_owned),
        token: None,
        reader: None,
        hosted: false,
        attempts: None,
        delays: None,
    };
    crate::notify::configuring::asked(
        ctx,
        crate::notify::configuring::Asked::Add(Box::new(adding)),
    )
    .await
    .map_err(|problem| problem.code.to_string())?;
    Ok(crate::notify::backends::at(ctx)
        .and_then(|path| crate::notify::backends::kept(&path).ok())
        .and_then(|kept| kept.backends.into_iter().next())
        .and_then(|one| one.topic))
}

#[tokio::test]
async fn the_households_own_ntfy_is_posted_to_under_lemonfibers_topics_alone() {
    let named = a_machine("topic-none", true);
    let chosen = a_machine("topic-chosen", true);
    let outside = a_machine("topic-outside", true);
    let bare = a_machine("topic-bare", true);

    assert_eq!(
        added(&named, "http://127.0.0.1:2586", None).await,
        Ok(Some("lemonfiber-alerts".to_owned()))
    );
    assert_eq!(
        added(&chosen, "http://127.0.0.1:2586", Some("lemonfiber-house")).await,
        Ok(Some("lemonfiber-house".to_owned()))
    );
    assert_eq!(
        added(&outside, "http://127.0.0.1:2586", Some("stack")).await,
        Err("NOTIFY-6".to_owned())
    );
    assert_eq!(
        added(&bare, "http://127.0.0.1:2586", Some("lemonfiber-")).await,
        Err("NOTIFY-6".to_owned())
    );
}

#[tokio::test]
async fn another_ntfy_keeps_the_topic_it_was_given() {
    let ctx = a_machine("topic-elsewhere", true);

    assert_eq!(
        added(&ctx, "https://ntfy.home.example", Some("stack")).await,
        Ok(Some("stack".to_owned()))
    );
}

/// What the household's ntfy says of lemonfiber's sign-in where it answers `status`, and
/// what it was asked with.
async fn signed_in_to(status: u16) -> (Option<bool>, String) {
    let http = lemonfiber_fixtures::http::Fake::always(lemonfiber_fixtures::http::Answer::reply(
        status, "",
    ));
    let ctx = a_machine(&format!("signs-in-{status}"), true).with_http(http.clone());
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let fillers = manifest.map(|manifest| crate::app::targets::fillers_here(&ctx, &manifest));
    let said = match fillers.as_ref().and_then(|fillers| fillers.service("ntfy")) {
        Some(ntfy) => super::signed_in(&ctx, ntfy).await,
        None => None,
    };
    let asked = http
        .requests()
        .first()
        .map(|request| request.url.clone())
        .unwrap_or_default();
    (said, asked)
}

#[tokio::test]
async fn ntfy_says_whether_it_lets_lemonfiber_read_its_topics() {
    for (status, said) in [
        (200, Some(true)),
        (401, Some(false)),
        (403, Some(false)),
        (500, None),
    ] {
        let (answered, asked) = signed_in_to(status).await;

        assert_eq!(answered, said, "{status}");
        assert_eq!(asked, "http://127.0.0.1:2586/lemonfiber-alerts/auth");
    }
}
