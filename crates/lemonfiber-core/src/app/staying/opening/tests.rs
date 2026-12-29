use lemonfiber_fixtures::http::Fake;

use super::{is_offered, source, Openings, TRIED_FROM};
use crate::app::Ctx;
use crate::plugin::Installed;
use crate::ports::service::{Member, Opening, Untried};
use crate::test_support::{a_context, env_at, media};

/// The media server's plugin, its adapter speaking `identity.source` at `minor`.
fn speaking(minor: u32) -> Installed {
    let mut installed = media::moved().unwrap_or_else(|| unreachable!("the bundle pins it"));
    for placed in &mut installed.services {
        for spoken in &mut placed.speaks {
            if spoken.starts_with(source::CAPABILITY) {
                *spoken = lemonfiber_contract::spoken_at(source::CAPABILITY, source::MAJOR, minor);
            }
        }
    }
    installed
}

/// A machine whose media server answers each try with `opening`, and what it is asked.
fn house(name: &str, opening: &Opening) -> (Ctx, std::sync::Arc<Fake>) {
    let env_file = env_at(name, "a-password");
    let http = Fake::by_path(vec![(
        media::identity("opens_without_password"),
        media::answered(opening),
    )]);
    let ctx = a_context()
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(env_file.with_file_name("data").join("stack")),
            ..crate::config::Settings::default()
        })
        .holding(env_file)
        .build()
        .with_http(http.clone());
    (media::reaching(ctx), http)
}

/// What trying each of `accounts` told on `ctx`, whose adapter speaks at `minor`.
async fn tried(ctx: &Ctx, minor: u32, accounts: &[Member]) -> Openings {
    let manifest = ctx.stack.manifest().ok();
    let manifest = manifest.unwrap_or_else(|| unreachable!("the stack reads"));
    let server = crate::app::targets::identity(ctx, &manifest).await;
    let server = server.unwrap_or_else(|| unreachable!("the adapter runs"));
    Openings::tried(ctx, (&speaking(minor), server.as_ref()), accounts.iter()).await
}

#[test]
fn the_try_is_offered_from_the_minor_that_declares_it() {
    let declared = source::capability();
    let since = declared
        .operations
        .iter()
        .find(|one| one.name == "opens_without_password")
        .map(|one| one.since);
    assert_eq!(since, Some(TRIED_FROM));
    assert!(is_offered(&speaking(TRIED_FROM)));
    assert!(!is_offered(&speaking(TRIED_FROM - 1)));
}

/// Lemonfiber's own account, one switched off and one whose invitation nobody took up are
/// left alone, and so is everybody where the adapter does not offer the try.
#[tokio::test]
async fn only_accounts_a_try_says_something_of_are_tried() {
    let (ctx, http) = house("opening-whom", &Opening::Opens);
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let offer = r#"{"c3":{"offered":"2026-01-01T10:00:00Z","lapses":"2099-01-03T10:00:00Z"}}"#;
    assert!(std::fs::write(env.with_file_name("invitations.json"), offer).is_ok());
    let ada = media::member("a7f3", "Ada", true);
    let mut own = media::member("own", "admin", true);
    own.access.administrator = true;
    let mut off = media::member("off", "Bea", true);
    off.access.disabled = true;
    let invited = media::member("c3", "Cy", false);
    let all = [ada.clone(), own, off, invited.clone()];

    let none = tried(&ctx, TRIED_FROM - 1, &all).await;

    assert_eq!(none, Openings::default());
    assert!(http.requests().is_empty());

    let told = tried(&ctx, TRIED_FROM, &all).await;

    let asked = media::asked_about(&http.requests(), "opens_without_password");
    assert_eq!(asked, ["a7f3"]);
    assert_eq!(told.asks(&ada), Ok(false));
    assert_eq!(told.asks(&invited), Ok(false));
}

/// An account that could not be tried, or whose service did not answer, is not known.
#[tokio::test]
async fn what_could_not_be_tried_is_not_known() {
    let ada = media::member("a7f3", "Ada", true);
    let locked = Opening::Untried {
        because: Untried::Locked,
    };
    let (ctx, _) = house("opening-locked", &locked);
    let told = tried(&ctx, TRIED_FROM, std::slice::from_ref(&ada)).await;
    assert_eq!(told.asks(&ada), Err(&Untried::Locked));

    let (ctx, _) = house("opening-asks", &Opening::Asks);
    let told = tried(&ctx, TRIED_FROM, std::slice::from_ref(&ada)).await;
    assert_eq!(told.asks(&ada), Ok(true));

    let ctx = ctx.with_http(Fake::always(media::unavailable()));
    let told = tried(&ctx, TRIED_FROM, std::slice::from_ref(&ada)).await;
    assert!(told.asks(&ada).is_err());
}
