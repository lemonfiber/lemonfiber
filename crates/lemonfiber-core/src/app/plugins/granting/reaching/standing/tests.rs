use std::path::PathBuf;

use super::{brought_up_to_date, ReadHere};
use crate::app::Ctx;
use crate::doctor::reaching::Reads as _;
use crate::plugin::Installed;
use crate::test_support::letting::{
    a_renderer, a_renderer_let_through, listened, opening, recorded, PORT, RENDERER,
    RENDERER_ADAPTER,
};

/// A machine holding `installed`, the core listened on at `port`, its project written from it.
fn machine(name: &str, installed: &Installed, port: Option<u16>) -> Ctx {
    let env = crate::test_support::env_without_password(&format!("standing-{name}"));
    let stack: PathBuf = env.with_file_name("data").join("stack");
    let ctx = crate::test_support::a_context()
        .over(crate::test_support::unguarded_stack())
        .settings(crate::config::Settings {
            env_file: Some(env.to_path_buf()),
            companion: env.parent().map(std::path::Path::to_path_buf),
            stack_dir: Some(stack),
            ..crate::config::Settings::default()
        })
        .engine(std::sync::Arc::new(
            lemonfiber_fixtures::support::Reporting::holding(
                &[],
                crate::ports::docker::Lifecycle::Running,
                crate::ports::docker::Health::Healthy,
            ),
        ))
        .holding(env)
        .build();
    recorded(&ctx, installed.clone());
    if let Some(port) = port {
        listened(&ctx, port);
    }
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    crate::test_support::fencing::kept(&ctx, &directory, installed);
    written(&ctx, installed);
    ctx
}

/// Write the project of `installed` on `ctx`'s machine, as it reads now.
fn written(ctx: &Ctx, installed: &Installed) {
    let text = ctx
        .stack
        .manifest()
        .map(|manifest| {
            crate::app::project::current(ctx, &manifest, std::slice::from_ref(installed)).text
        })
        .unwrap_or_default();
    assert!(crate::app::project::kept(ctx, &text).is_ok());
}

/// Each service the doctor reads on `ctx`'s machine, whether it is let through and whether its
/// fence is an older one.
async fn read(ctx: &Ctx) -> (Vec<(String, bool, bool)>, crate::doctor::reaching::Read) {
    let Ok(stack) = ctx.stack.manifest() else {
        unreachable!("the stack parses");
    };
    let read = ReadHere::of(ctx, &stack).read().await.unwrap_or_default();
    let each = read
        .reaching
        .iter()
        .map(|one| (one.service.clone(), one.granted, one.older))
        .collect();
    (each, read)
}

#[tokio::test]
async fn a_fence_opened_where_the_core_listens_stands_as_it_should() {
    let ctx = machine("current", &a_renderer_let_through(), Some(PORT));

    let (each, read) = read(&ctx).await;

    assert_eq!(
        each,
        [
            (RENDERER.to_owned(), true, false),
            (RENDERER_ADAPTER.to_owned(), true, false)
        ]
    );
    assert_eq!(read.opening, Some(Ok(opening())));
    assert!(read.silent.is_some());
}

/// **A fence still opening an older port is named, and so is one still open after its grant
/// ended**, until each is created again.
#[tokio::test]
async fn a_fence_opening_an_older_port_or_after_its_grant_is_an_older_one() {
    let ctx = machine("moved", &a_renderer_let_through(), Some(PORT));
    listened(&ctx, PORT + 1);
    let (each, _) = read(&ctx).await;
    assert!(
        each.len() == 2 && each.iter().all(|(_, _, older)| *older),
        "{each:?}"
    );

    written(&ctx, &a_renderer_let_through());
    let (each, _) = read(&ctx).await;
    assert!(each.iter().all(|(_, _, older)| !*older), "{each:?}");

    recorded(&ctx, a_renderer());
    let (each, read) = read(&ctx).await;
    assert!(
        each.len() == 2 && each.iter().all(|(_, granted, older)| !*granted && *older),
        "{each:?}"
    );
    assert_eq!(read.opening, None);
    assert_eq!(read.silent, None);
}

#[tokio::test]
async fn a_fence_closed_since_the_core_listened_nowhere_is_older_once_it_does() {
    let ctx = machine("opened-late", &a_renderer_let_through(), None);
    let (each, read) = read(&ctx).await;
    assert!(each.iter().all(|(_, _, older)| !*older), "{each:?}");
    assert!(matches!(read.opening, Some(Err(_))), "{read:?}");

    listened(&ctx, PORT);
    let (each, _) = self::read(&ctx).await;
    assert!(each.iter().all(|(_, _, older)| *older), "{each:?}");
}

#[tokio::test]
async fn a_record_that_cannot_be_read_is_said_and_not_taken_as_nothing() {
    let ctx = machine("unread", &a_renderer(), Some(PORT));
    if let Some(kept) = crate::app::plugins::kept_at(&ctx) {
        let _ = std::fs::write(kept, "{");
    }
    let Ok(stack) = ctx.stack.manifest() else {
        unreachable!("the stack parses");
    };

    assert!(ReadHere::of(&ctx, &stack).read().await.is_err());
}

#[tokio::test]
async fn nothing_that_does_not_run_is_created_again() {
    let installed = a_renderer_let_through();
    let ctx = machine("stopped", &installed, Some(PORT));
    listened(&ctx, PORT + 1);
    let Ok(stack) = ctx.stack.manifest() else {
        unreachable!("the stack parses");
    };
    let reaching = super::every(&ctx, &stack, std::slice::from_ref(&installed));

    assert_eq!(brought_up_to_date(&ctx, &reaching).await, None);
    assert_eq!(
        brought_up_to_date(&ctx.clone().rehearsing(), &reaching).await,
        None
    );
}

#[tokio::test]
async fn a_service_the_project_puts_behind_no_fence_has_none_that_is_older() {
    let ctx = machine("unfenced", &a_renderer_let_through(), Some(PORT));
    assert!(crate::app::project::kept(&ctx, "services: {}\n").is_ok());

    let (each, _) = read(&ctx).await;

    assert!(
        each.len() == 2 && each.iter().all(|(_, _, older)| !*older),
        "{each:?}"
    );
}
