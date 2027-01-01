//! A media server chosen that would leave media with nothing to serve them.

use super::{ctx, fill, recorded, substituting};
use crate::error::Problem;
use crate::error::codes::wire::MEDIA_UNSERVED;
use crate::wiring::run::{bringing, unserved};

/// What refusing `navidrome` in the place of `jellyfin` says on `ctx`, over `media`.
fn refused(ctx: &crate::app::Ctx, media: &[&str]) -> Problem {
    let media: Vec<String> = media.iter().map(|one| (*one).to_owned()).collect();
    unserved::problem(
        ctx,
        (&manifest(ctx), &[]),
        ("navidrome", "jellyfin"),
        &media,
    )
}

/// The stack `ctx` stands on.
fn manifest(ctx: &crate::app::Ctx) -> lemonfiber_manifest::Manifest {
    ctx.stack
        .manifest()
        .unwrap_or_else(|why| unreachable!("the stack a test stands on reads: {why:?}"))
}

/// The first remedy of `problem`: what to do, and the command that does it.
fn first(problem: &Problem) -> (String, Option<String>) {
    problem
        .remedies
        .first()
        .map(|one| (one.action.clone(), one.detail.clone()))
        .unwrap_or_default()
}

/// A server of music alone does not fill what films and series are served through, and
/// nothing is recorded.
#[tokio::test]
async fn a_server_of_music_alone_is_refused_in_the_place_of_one_of_films() {
    let (ctx, at) = ctx("unserved");

    let refused = substituting(&ctx, &fill("media.serve", "navidrome")).await;

    let why = refused.err();
    assert_eq!(why.as_ref().map(|why| why.code), Some(MEDIA_UNSERVED));
    assert!(
        why.is_some_and(|why| why.summary.contains("films and series")),
        "the media left are named"
    );
    assert_eq!(recorded(&at), None);
}

/// Nothing this build carries serves films beside another server, so another choice is what
/// is left to make.
#[test]
fn media_nothing_serves_beside_another_leave_another_choice() {
    let (ctx, _) = ctx("unserved-films");

    assert_eq!(
        first(&refused(&ctx, &["movies", "tv", "music"])),
        (
            "Choose a media server that serves films, series and music as well".to_owned(),
            Some("lemonfiber wiring".to_owned())
        )
    );
}

/// What would serve them beside the one chosen is named with the start that installs it,
/// beside every form the last start named.
#[test]
fn media_a_part_this_build_carries_serves_beside_it_name_the_start_that_installs_it() {
    let (ctx, _) = ctx("unserved-music");
    let held = "Start a form that holds Navidrome, then choose again".to_owned();
    let library = Some("lemonfiber up library".to_owned());

    let never_started = first(&refused(&ctx, &["music"]));
    let mut returning = crate::autostart::run::load(&ctx);
    returning.started(&["tv".to_owned()]);
    crate::autostart::run::save(&ctx, &returning);
    let beside_tv = first(&refused(&ctx, &["music"]));
    returning.stopped();
    crate::autostart::run::save(&ctx, &returning);
    let stopped = first(&refused(&ctx, &["music"]));

    assert_eq!(never_started, (held.clone(), library.clone()));
    assert_eq!(
        beside_tv,
        (
            "Start Navidrome beside what runs now, then choose again".to_owned(),
            Some("lemonfiber up tv library".to_owned())
        )
    );
    assert_eq!(stopped, (held, library));
}

/// A part the build offers and no form holds is installed by asking for it.
#[test]
fn a_part_no_form_holds_is_installed_by_asking_for_it() {
    let (ctx, _) = ctx("unserved-offered");
    let emby = bringing::carried(&[], &|part| part.plugin.id == "emby");

    let brought = bringing::brought(&ctx, &manifest(&ctx), &emby).map(|one| one.remedy());

    assert_eq!(
        brought.map(|remedy| (remedy.action, remedy.detail)),
        Some((
            "Install Emby, then choose again".to_owned(),
            Some("lemonfiber plugin install emby".to_owned())
        ))
    );
}

/// A part installed here is not named as one to install.
#[test]
fn a_part_installed_here_is_not_one_to_install() {
    let installed = crate::test_support::adapted::installed_parts();

    let missing = bringing::carried(&installed, &|part| part.plugin.id == "navidrome");

    assert!(missing.is_empty(), "{missing:?}");
}
