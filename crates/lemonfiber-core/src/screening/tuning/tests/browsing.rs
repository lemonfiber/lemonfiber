//! A channel opened for a member's browser: the transcoded playlist alone, at the stack's
//! front door, on a pass sealing a session opened for that browser, closed with that
//! session, and every reason nothing is located.

use std::sync::Arc;

use lemonfiber_fixtures::declaring::enforceable;
use lemonfiber_fixtures::http::{Answer, Fake as Transport};
use lemonfiber_fixtures::ports::Chance;

use super::{answering_in_turn, code, ctx_over, evening, key, was_asked};
use crate::app::{Ctx, Live};
use crate::model::TunedReport;
use crate::pass::{File, Renewals, Session, SERVICE};
use crate::ports::service::{Declared, LivePath, Tuned, Unrated};
use crate::screening::tuned::{self, Open};
use crate::screening::tuning::browsed::session_device;
use crate::screening::tuning::tuned as asked;
use crate::test_support::media;

/// The device the browser keeps for itself.
const DEVICE: &str = "a-browser-0123";

/// The live stream the media server opens for Ada on `kids`, as its transcoding route
/// names it.
const STREAM: &str = "ls1";

/// The transcoded playlist of the live stream the media server opens.
const TRANSCODED: &str = "/media/0123456789abcdef0123456789abcdef/live.m3u8?LiveStreamId=ls1";

/// The token of the session the media server opens for the browser.
fn token() -> String {
    "fe".repeat(16)
}

/// What `enforceable` declares, and where `transcoding`, a transcoding route naming the
/// live stream in its `LiveStreamId` parameter.
fn declared(transcoding: bool) -> Declared {
    let mut declared = enforceable();
    if transcoding {
        declared.live.push(LivePath {
            pattern: "^/media/[^/]+/live\\.m3u8$".to_owned(),
            parameter: Some("LiveStreamId".to_owned()),
            stream: "^ls[0-9]+$".to_owned(),
            bound: Vec::new(),
        });
    }
    declared
}

/// Ada's household with every bundled part recorded and its proxy serving `home.lan`,
/// keyed, the media server declaring a transcoding route where `transcoding`.
fn reached(tag: &str, transcoding: bool) -> (Ctx, Arc<Transport>) {
    reached_answering(
        tag,
        transcoding,
        media::answered(&Some(opened(TRANSCODED))),
        media::answered(&Some(token())),
    )
}

/// The live stream the media server opens, its transcoded playlist at `transcoded`.
fn opened(transcoded: &str) -> Tuned {
    Tuned {
        closes_by: "closes-1".to_owned(),
        direct: "/media/live/0123456789abcdef0123456789abcdef/stream.ts".to_owned(),
        transcoded: transcoded.to_owned(),
    }
}

/// Ada's household as [`reached`] has it, the media server answering a tune with `tune`
/// and a sign-in with `signed_in`.
fn reached_answering(
    tag: &str,
    transcoding: bool,
    tune: Answer,
    signed_in: Answer,
) -> (Ctx, Arc<Transport>) {
    let routes = vec![
        (
            media::serve("declared"),
            vec![media::answered(&declared(transcoding))],
        ),
        (media::serve("tune"), vec![tune]),
        (media::serve("untune"), vec![media::answered(&())]),
        (media::serve("signed_in"), vec![signed_in]),
        (media::serve("sign_out"), vec![media::answered(&())]),
    ];
    let transport = answering_in_turn(Some(12), Unrated::LetThrough, &evening(), routes);
    let mut ctx = ctx_over(Arc::clone(&transport), tag).with_random(Arc::new(Chance::cycling()));
    crate::test_support::adapted::parts_recorded(&ctx);
    ctx.settings.household_domain = Some("home.lan".to_owned());
    let pass = crate::app::project::directory(&ctx)
        .unwrap_or_default()
        .join("config")
        .join(SERVICE);
    assert!(std::fs::create_dir_all(&pass).is_ok());
    assert!(std::fs::write(pass.join(File::Key.name()), key().written()).is_ok());
    (ctx, transport)
}

/// Kids, opened for Ada's browser.
fn in_the_browser() -> Live {
    Live::OpenInBrowser {
        channel: "kids".to_owned(),
        device: DEVICE.to_owned(),
    }
}

async fn tuning(ctx: &Ctx, live: Live) -> Option<TunedReport> {
    asked(ctx, "Ada", live).await.ok()
}

/// What is kept of the live streams opened in `ctx`.
fn kept(ctx: &Ctx) -> Vec<Open> {
    tuned::place(ctx)
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

#[tokio::test]
async fn a_browser_is_given_the_transcoded_playlist_alone_at_the_front_door_on_a_pass_sealing_its_session(
) {
    let (ctx, transport) = reached("browser-opened", true);
    let Some(report) = tuning(&ctx, in_the_browser()).await else {
        unreachable!("the channel opens");
    };

    assert_eq!(report.direct, None);
    assert_eq!(report.fingerprint, None);
    assert_eq!(report.unlocated, None);
    assert_eq!(report.stream.as_deref(), Some(STREAM));
    assert!(report.lapses.is_some());
    let transcoded = report.transcoded.unwrap_or_default();
    let Some(pass) = transcoded
        .strip_prefix("https://")
        .and_then(|at| at.split_once(&format!("{TRANSCODED}&lfpass=")))
        .filter(|(host, _)| host.ends_with(".home.lan"))
        .map(|(_, pass)| pass.to_owned())
    else {
        unreachable!("the playlist is at the front door with a pass: {transcoded}");
    };
    assert_eq!(
        key()
            .open_live(&pass, STREAM, 0, &Renewals::none())
            .map(|opened| opened.session),
        Some(Session {
            member: "a7f3".to_owned(),
            token: token(),
        })
    );
    assert!(!key().confirms(&pass, STREAM, 0, &Renewals::none()));
    let kept = kept(&ctx);
    assert_eq!(
        kept.iter()
            .map(|one| (one.browser.as_deref(), one.direct.as_deref()))
            .collect::<Vec<_>>(),
        vec![(Some(session_device("a7f3", DEVICE, STREAM).as_str()), None)]
    );
    let written = tuned::place(&ctx)
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    assert!(!written.contains(&token()) && !written.contains(&pass));
    assert!(was_asked(&transport, "signed_in"));
}

#[tokio::test]
async fn a_live_stream_opened_for_a_browser_is_not_renewed_and_stopping_it_ends_its_session() {
    let (ctx, transport) = reached("browser-stopped", true);
    assert!(tuning(&ctx, in_the_browser()).await.is_some());

    let renewal = tuning(&ctx, Live::Renew(STREAM.to_owned())).await;
    assert_eq!(
        renewal
            .and_then(|report| report.unlocated)
            .map(|why| why.code.to_string())
            .as_deref(),
        Some("PLAY-17")
    );
    assert!(tuning(&ctx, Live::Stop(STREAM.to_owned())).await.is_some());
    assert!(was_asked(&transport, "sign_out"));
    assert!(was_asked(&transport, "untune"));
    assert!(kept(&ctx).is_empty());
}

#[tokio::test]
async fn with_no_transcoding_route_naming_the_live_stream_it_is_closed_before_a_session_opens() {
    let (ctx, transport) = reached("browser-untranscoded", false);
    let Some(report) = tuning(&ctx, in_the_browser()).await else {
        unreachable!("the channel is answered");
    };

    assert_eq!(report.transcoded, None);
    assert!(report.unlocated.is_some());
    assert!(was_asked(&transport, "untune"));
    assert!(!was_asked(&transport, "signed_in"));
    assert!(kept(&ctx).is_empty());
}

#[tokio::test]
async fn a_device_not_shaped_like_one_or_a_house_with_no_front_door_opens_nothing() {
    let (ctx, transport) = reached("browser-no-device", true);
    let refused = asked(
        &ctx,
        "Ada",
        Live::OpenInBrowser {
            channel: "kids".to_owned(),
            device: "no".to_owned(),
        },
    )
    .await;
    assert_eq!(code(refused).as_deref(), Some("PLAY-3"));
    assert!(!was_asked(&transport, "tune"));

    let (mut doorless, transport) = reached("browser-doorless", true);
    doorless.settings.household_domain = None;
    let Some(report) = tuning(&doorless, in_the_browser()).await else {
        unreachable!("the channel is answered");
    };
    assert!(report.unlocated.is_some());
    assert!(!was_asked(&transport, "tune"));
}

/// The bodies of the requests the media server was sent at `operation`.
fn bodies(transport: &Transport, operation: &str) -> Vec<String> {
    transport
        .requests()
        .into_iter()
        .filter(|request| request.url.ends_with(&format!("/{operation}")))
        .map(|request| request.body.unwrap_or_default())
        .collect()
}

#[tokio::test]
async fn a_device_id_named_by_the_caller_is_never_the_one_signed_in_or_signed_out() {
    let (ctx, transport) = reached("browser-named-device", true);
    assert!(tuning(&ctx, in_the_browser()).await.is_some());
    assert!(tuning(&ctx, Live::Stop(STREAM.to_owned())).await.is_some());

    let derived = session_device("a7f3", DEVICE, STREAM);
    for operation in ["signed_in", "sign_out"] {
        let sent = bodies(&transport, operation);
        assert_eq!(sent.len(), 1, "{operation}");
        assert!(
            sent.iter()
                .all(|body| body.contains(&derived) && !body.contains(DEVICE)),
            "{operation}: {sent:?}"
        );
    }
    assert_ne!(derived, session_device("b8e4", DEVICE, STREAM));
    assert_ne!(derived, session_device("a7f3", DEVICE, "ls2"));
    assert!(crate::screening::a_device(&derived));
}

#[tokio::test]
async fn a_rehearsal_opens_no_live_stream_and_signs_nothing_in() {
    let (mut ctx, transport) = reached("browser-rehearsed", true);
    ctx.dry_run = true;
    let Some(report) = tuning(&ctx, in_the_browser()).await else {
        unreachable!("a rehearsal is answered");
    };
    assert!(
        report.rehearsed && report.transcoded.is_none(),
        "{report:?}"
    );
    assert!(!was_asked(&transport, "tune"));
    assert!(!was_asked(&transport, "signed_in"));
    assert!(kept(&ctx).is_empty());
}

#[tokio::test]
async fn a_server_with_no_live_tv_or_no_answer_to_the_tune_signs_nothing_in() {
    for (tag, tune, refusal) in [
        (
            "browser-no-live-tv",
            media::answered(&None::<Tuned>),
            "PLAY-10",
        ),
        ("browser-tune-unanswered", media::unavailable(), "PLAY-5"),
    ] {
        let (ctx, transport) = reached_answering(tag, true, tune, media::answered(&Some(token())));
        let refused = asked(&ctx, "Ada", in_the_browser()).await;
        assert_eq!(code(refused).as_deref(), Some(refusal), "{tag}");
        assert!(!was_asked(&transport, "signed_in"), "{tag}");
        assert!(kept(&ctx).is_empty(), "{tag}");
    }
}

#[tokio::test]
async fn a_session_the_server_will_not_open_closes_the_live_stream() {
    let (ctx, transport) = reached_answering(
        "browser-unsigned",
        true,
        media::answered(&Some(opened(TRANSCODED))),
        media::unavailable(),
    );
    let refused = asked(&ctx, "Ada", in_the_browser()).await;
    assert_eq!(code(refused).as_deref(), Some("PLAY-5"));
    assert!(was_asked(&transport, "untune"));
    assert!(kept(&ctx).is_empty());
}

#[tokio::test]
async fn a_playlist_the_front_door_cannot_place_closes_the_live_stream_and_ends_its_session() {
    let (ctx, transport) = reached_answering(
        "browser-unplaceable",
        true,
        media::answered(&Some(opened(
            "/media/0123{4567}/live.m3u8?LiveStreamId=ls1",
        ))),
        media::answered(&Some(token())),
    );
    let Some(report) = tuning(&ctx, in_the_browser()).await else {
        unreachable!("the channel is answered");
    };
    assert_eq!(report.transcoded, None);
    assert_eq!(
        report.unlocated.map(|why| why.code.to_string()).as_deref(),
        Some("PLAY-18")
    );
    assert!(was_asked(&transport, "sign_out"));
    assert!(was_asked(&transport, "untune"));
    assert!(kept(&ctx).is_empty());
}
