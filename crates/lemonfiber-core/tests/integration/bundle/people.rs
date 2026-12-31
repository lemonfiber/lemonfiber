//! The logs that may say who in the household did what: which stay out, and how one is added.

use std::sync::Arc;

use lemonfiber_core::app::support::{run, Destination};
use lemonfiber_core::app::Ctx;
use lemonfiber_core::bundle::run::{collect, Wanted};
use lemonfiber_core::bundle::Contents;
use lemonfiber_core::error::codes::bundle::BUNDLE_UNCONFIRMED;
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::stack::Source;
use lemonfiber_fixtures::support::Reporting;

use super::{beside, ctx, ctx_at, filling, LEMONFIBER};
use crate::common::stack::project;

/// What Jellyfin 10.11.11 logs as a member signs in, and as what is played on it stops.
const JELLYFIN: [&str; 2] = [
    "[06:48:50] [INF] [4] Emby.Server.Implementations.Session.SessionManager: Current/Max \
     sessions for user ana: 1/0",
    "[06:49:31] [INF] [6] Emby.Server.Implementations.Session.SessionManager: Playback stopped \
     reported by app Probe 1.0 playing Alpha Probe (2010) [tmdbid-603]. Stopped at 40000 ms",
];

/// What the pinned Emby logs as a member pauses a film, and as they mark one as seen.
const EMBY: [&str; 2] = [
    "2026-12-31 07:02:42.873 Info SessionManager: Playback progress (Pause) reported by app \
     Probe 1.0 on Anas Phone playing Alpha Probe. Position: 20000 ms. PlaySessionId: s14. \
     IsPaused: True",
    "2026-12-31 07:02:57.887 Info PlaystateService-0HNR76NICJ5N8:00000001: http/1.1 POST \
     http://127.0.0.1:8096/Users/ec6b8e4e39474bad8076b1b4f688965f/PlayedItems/18. Source Ip: \
     \u{200c}\u{200d}\u{200d}172.17.0.1\u{200c}, UserAgent: Python-urllib/3.14",
];

/// A machine running `service`, filling `provides`, whose log says `line`.
fn saying(
    name: &str,
    (service, provides): (&str, &str),
    line: &str,
) -> (lemonfiber_fixtures::scratch::Scratch, Ctx) {
    let env = beside(name, &filling(service, provides));
    let mut context = ctx_at(Source::External(project()), true, None, env.to_path_buf());
    context.seams.engine = Arc::new(
        Reporting::holding(&[service], Lifecycle::Running, Health::Healthy).saying(service, line),
    );
    (env, context)
}

/// Everything `contents` holds but its first page.
fn holds(contents: &Contents) -> String {
    let bodies = contents.pieces.iter().map(|piece| piece.body.as_str());
    bodies.collect::<Vec<_>>().join("\n")
}

/// The log of a service that deals with the people of the household stays out whole, whoever
/// made it, and so does one nothing here knows; the first page names each with what it may
/// say.
#[tokio::test]
async fn a_log_that_may_say_who_did_what_stays_out_and_is_named() {
    for (name, provides, line, may_say) in [
        (
            "watched",
            "media.serve@1",
            "User ana came from 192.168.1.20",
            "who watched what",
        ),
        (
            "signed in",
            "media.serve@1.9",
            JELLYFIN[0],
            "who watched what",
        ),
        (
            "stopped",
            "media.serve@1.9",
            JELLYFIN[1],
            "who watched what",
        ),
        ("paused", "media.serve@1.9", EMBY[0], "who watched what"),
        ("marked", "media.serve@1.9", EMBY[1], "who watched what"),
        (
            "asked",
            "request.intake@1.2",
            "ana wants Alpha",
            "who asked for what",
        ),
        (
            "fronted",
            "proxy.front@1",
            "GET /alpha from 192.168.1.20",
            "the address of everybody",
        ),
        (
            "strange",
            "something.else@1",
            "ana was here",
            "nobody can tell",
        ),
    ] {
        let (_env, context) = saying(name, ("another", provides), line);
        let contents = collect(&context, LEMONFIBER, &Wanted::default())
            .await
            .unwrap_or_default();
        assert!(!holds(&contents).contains(line), "{name}");
        let page = contents.manifest();
        assert!(page.contains(&format!(
            "  another: {}",
            contents
                .terms
                .left_out
                .first()
                .map_or("", |log| &log.may_say)
        )));
        assert!(page.contains(may_say), "{name}: {page}");
    }
}

/// From a log that goes in, a line about what is played stays out all the same.
#[tokio::test]
async fn a_line_about_what_is_played_stays_out_of_every_log() {
    for (line, held) in [
        ("ana is playing Alpha", false),
        (JELLYFIN[1], false),
        (EMBY[0], false),
        (EMBY[1], false),
        ("the disk is full", true),
    ] {
        let (_env, context) = saying("played", ("another", "library.curate@1"), line);
        let contents = collect(&context, LEMONFIBER, &Wanted::default())
            .await
            .unwrap_or_default();
        assert_eq!(holds(&contents).contains(line), held, "{line}");
        assert!(contents.terms.left_out.is_empty());
    }
}

/// Added by name, a log goes in with the first page saying so; not before what it may say was
/// said and agreed to, and one that is not left out is not added.
#[tokio::test]
async fn a_log_left_out_is_added_by_name_once_what_it_may_say_was_agreed_to() {
    let line = "User ana is playing Alpha";
    let (_env, context) = saying("added", ("another", "media.serve@1"), line);
    let wanted = Wanted::default().adding(vec!["another".to_owned(), "nothing".to_owned()]);

    let refused = run(&context, &wanted, false, &Destination::Kept)
        .await
        .err();
    let said = refused.as_ref().and_then(|problem| problem.detail.clone());
    assert_eq!(
        refused.map(|problem| problem.code),
        Some(BUNDLE_UNCONFIRMED)
    );
    assert!(
        said.is_some_and(|said| said.contains("another may say who watched what")
            && said.contains("no log of nothing is left out"))
    );

    let contents = collect(&context, LEMONFIBER, &wanted)
        .await
        .unwrap_or_default();
    assert!(holds(&contents).contains(line));
    assert!(contents
        .manifest()
        .contains("LOGS ADDED BY THIS BUNDLE'S OPERATOR"));
    assert!(contents.terms.left_out.is_empty());
    assert!(contents
        .missing
        .iter()
        .any(|gap| gap.contains("no log of nothing")));
}

/// An engine that does not say what it holds leaves the logs out, and the first page says so.
#[tokio::test]
async fn an_engine_that_does_not_answer_is_said_to_have_kept_the_logs_out() {
    let context = ctx(Source::External(project()), false, None);
    let contents = collect(&context, LEMONFIBER, &Wanted::default())
        .await
        .unwrap_or_default();
    let missing = &contents.missing;
    assert!(
        missing
            .iter()
            .any(|gap| gap.contains("the logs could not be read")),
        "{missing:?}"
    );
    assert!(contents.pieces.iter().all(|piece| piece.name != "logs.txt"));
}
