use lemonfiber_fixtures::registered::{ELSEWHERE, REVISION};
use lemonfiber_sidecar::pass::{Key, LivePath, Paths, Renewals, KEY_BYTES, LIFETIME};

use super::{Confirmed, InQuery, ItemPath, Session, Watching, NONCE_BYTES};

/// The moment these passes are issued at.
const NOW: u64 = 1_800_000_000;

/// A live stream's id, in the shape the paths below declare.
const STREAM: &str = "abc123";

/// A key of no randomness, so a pass made with it is the same every run.
const fn key() -> Key {
    Key::of([3; KEY_BYTES])
}

/// The live-stream paths of a media server serving them under `/live/<id>/`.
fn watching() -> Watching {
    Watching::of(&Paths::of(
        vec![LivePath {
            pattern: "^/live/(?P<stream>[^/]+)/".to_owned(),
            parameter: None,
            stream: "^[a-z0-9]{6}$".to_owned(),
            bound: Vec::new(),
        }],
        Vec::new(),
    ))
    .unwrap_or_else(|refused| unreachable!("the paths compile: {refused}"))
}

/// Whether the request `forwarded` names is confirmed at `now` as carrying a pass good
/// for the live stream it names.
fn live(forwarded: &str, now: u64) -> bool {
    watching().confirms(&key(), forwarded, now, &Renewals::none()) == Some(Confirmed::Live)
}

/// A request for one of `stream`'s segments carrying `pass`.
fn forwarded(stream: &str, pass: &str) -> String {
    format!("/live/{stream}/segment7.ts?lfpass={pass}")
}

#[test]
fn a_pass_good_for_the_live_stream_the_path_names_is_confirmed() {
    let pass = key().issue(STREAM, "member-1", NOW);

    assert!(live(&forwarded(STREAM, &pass), NOW));
    assert!(!live(&forwarded(STREAM, &pass), NOW + LIFETIME));
}

#[test]
fn a_pass_for_another_live_stream_or_a_path_naming_none_is_refused() {
    let other = key().issue("zzz999", "member-1", NOW);
    let pass = key().issue(STREAM, "member-1", NOW);

    assert!(!live(&forwarded(STREAM, &other), NOW));
    assert!(!live(&format!("/movies/{STREAM}/x?lfpass={pass}"), NOW));
    assert!(!live(&forwarded("ABC123", &pass), NOW));
}

#[test]
fn a_path_the_upstream_could_read_otherwise_is_refused() {
    let pass = key().issue(STREAM, "member-1", NOW);
    for path in [
        format!("live/{STREAM}/s.ts"),
        format!("/live/{STREAM}/../zzz999/s.ts"),
        format!("/live/{STREAM}/./s.ts"),
        format!("/live/{STREAM}/s.ts/.."),
        format!("/live/{STREAM}//s.ts"),
        format!("/live/{STREAM}/%2e%2e/s.ts"),
        format!("/live/{STREAM}/..\\zzz999/s.ts"),
        format!("/live/{STREAM}/s.ts;x"),
        format!("/live/{STREAM}/s\u{7f}.ts"),
        format!("/live/{STREAM}/s\n.ts"),
        format!("/live/{STREAM}/s .ts"),
        format!("/live/{STREAM}/s\u{a0}.ts"),
    ] {
        assert!(!live(&format!("{path}?lfpass={pass}"), NOW), "{path:?}");
    }
    assert!(live(&format!("/live/{STREAM}/s.ts?lfpass={pass}"), NOW));
}

#[test]
fn a_pass_anywhere_but_one_lfpass_is_refused() {
    let pass = key().issue(STREAM, "member-1", NOW);
    for carried in [
        format!("/live/{STREAM}/s.ts"),
        format!("/live/{STREAM}/s.ts?lfpass"),
        format!("/live/{STREAM}/s.ts?LFPASS={pass}"),
        format!("/live/{STREAM}/s.ts?pass={pass}"),
        format!("/live/{STREAM}/s.ts?lfpass={pass}&lfpass={pass}"),
        format!("/live/{STREAM}/s.ts?lfpass={pass}#x"),
    ] {
        assert!(!live(&carried, NOW), "{carried}");
    }
    assert!(live(
        &format!("/live/{STREAM}/s.ts?other=1&lfpass={pass}"),
        NOW
    ));
}

#[test]
fn live_stream_paths_that_do_not_compile_or_place_no_stream_are_refused() {
    for (pattern, stream) in [
        ("^/live/(?P<stream>[^/]+", "^.+$"),
        ("^/live/(?P<item>[^/]+)/", "^.+$"),
        ("^/live/(?P<stream>[^/]+)/", "^(.+$"),
    ] {
        let live = Paths::of(
            vec![LivePath {
                pattern: pattern.to_owned(),
                parameter: None,
                stream: stream.to_owned(),
                bound: Vec::new(),
            }],
            Vec::new(),
        );
        assert!(Watching::of(&live).is_err(), "{pattern} {stream}");
    }
}

#[test]
fn a_live_stream_path_named_by_a_parameter_that_does_not_compile_is_refused_naming_it() {
    let live = Paths::of(
        vec![LivePath {
            pattern: "^/live/(".to_owned(),
            parameter: Some("channel".to_owned()),
            stream: "^.+$".to_owned(),
            bound: Vec::new(),
        }],
        Vec::new(),
    );
    assert_eq!(Watching::of(&live).err().as_deref(), Some("^/live/("));
}

const DIGEST: &str = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945";

#[test]
fn a_pin_is_this_releases_own_image_at_its_digest() {
    assert_eq!(
        super::pin("0.18.0", DIGEST),
        format!("ghcr.io/lemonfiber/lemonfiber:0.18.0@{DIGEST}")
    );
}

#[test]
fn a_pin_is_held_only_for_the_release_and_the_build_it_names_and_only_by_a_digest() {
    let pin = super::pin("0.18.0", DIGEST);
    let held = |pin: &str| super::held(pin, REVISION);
    assert_eq!(
        super::pinned(&held(&pin), "0.18.0", REVISION),
        Some(pin.clone())
    );
    assert_eq!(super::pinned(&held(&pin), "0.18.1", REVISION), None);
    assert_eq!(super::pinned(&held(&pin), "0.18", REVISION), None);
    assert_eq!(
        super::pinned(
            &held(&super::pin("0.18.0", "sha256:abc")),
            "0.18.0",
            REVISION
        ),
        None
    );
    assert_eq!(
        super::pinned(
            &held(&format!("example.invalid/lemonfiber:0.18.0@{DIGEST}")),
            "0.18.0",
            REVISION
        ),
        None
    );
    assert_eq!(
        super::pinned(&held(&format!("{pin} extra")), "0.18.0", REVISION),
        None
    );
}

#[test]
fn a_pin_kept_by_a_build_of_another_commit_or_of_none_is_not_held() {
    let pin = super::pin("0.18.0", DIGEST);
    assert_eq!(
        super::pinned(&super::held(&pin, ELSEWHERE), "0.18.0", REVISION),
        None
    );
    assert_eq!(super::pinned(&format!("{pin}\n"), "0.18.0", REVISION), None);
    assert_eq!(
        super::pinned(
            &format!("{}more\n", super::held(&pin, REVISION)),
            "0.18.0",
            REVISION
        ),
        None
    );
}

#[test]
fn the_pass_service_is_started_answering_at_its_address() {
    assert_eq!(
        super::command(std::net::SocketAddr::from(([10, 80, 96, 34], 8090))),
        ["pass", "--listen", "10.80.96.34:8090"]
    );
}

/// A live stream's id as a transcoding route names it in its query.
const TRANSCODED: &str = "aaaa_bbbb_cccc";

/// An item's id, in the shape the byte paths below declare.
const ITEM: &str = "0123456789abcdef0123456789abcdef";

/// The paths of a media server naming a transcoded live stream in `LiveStreamId`, serving
/// an item under `/videos/<id>/` and a photo's item in the `url` of `/photo`.
fn everything() -> Watching {
    Watching::of(&Paths::of(
        vec![
            LivePath {
                pattern: "(?i)^/live/(?P<stream>[^/]+)/".to_owned(),
                parameter: None,
                stream: "^[a-z0-9]{6}$".to_owned(),
                bound: Vec::new(),
            },
            LivePath {
                pattern: "(?i)^/videos/[^/]+/(?:live|master)\\.m3u8$".to_owned(),
                parameter: Some("LiveStreamId".to_owned()),
                stream: "^[a-z]{4}_[a-z]{4}_[a-z]{4}$".to_owned(),
                bound: Vec::new(),
            },
        ],
        vec![
            ItemPath {
                pattern: "(?i)^/videos/(?P<item>[^/]+)/".to_owned(),
                query: None,
                item: "^[0-9a-f]{32}$".to_owned(),
            },
            ItemPath {
                pattern: "^/photo$".to_owned(),
                query: Some(InQuery {
                    parameter: "url".to_owned(),
                    pattern: "/library/(?P<item>[0-9a-f]+)".to_owned(),
                }),
                item: "^[0-9a-f]{32}$".to_owned(),
            },
        ],
    ))
    .unwrap_or_else(|refused| unreachable!("the paths compile: {refused}"))
}

#[test]
fn a_transcoded_live_stream_is_read_from_its_one_parameter_alone() {
    let pass = key().issue(TRANSCODED, "member-1", NOW);
    let confirmed =
        |forwarded: &str| everything().confirms(&key(), forwarded, NOW, &Renewals::none());
    let at = format!("/videos/{ITEM}/live.m3u8");

    assert_eq!(
        confirmed(&format!("{at}?LiveStreamId={TRANSCODED}&lfpass={pass}")),
        Some(Confirmed::Live)
    );
    assert_eq!(
        everything().stream(&at, &format!("LiveStreamId={TRANSCODED}")),
        Some(TRANSCODED.to_owned())
    );
    for refused in [
        format!("{at}?livestreamid={TRANSCODED}&lfpass={pass}"),
        format!("{at}?LiveStreamId={TRANSCODED}&LiveStreamId={TRANSCODED}&lfpass={pass}"),
        format!("{at}?LiveStreamId={TRANSCODED}&liveStreamId=x&lfpass={pass}"),
        format!("{at}?LiveStreamId=aaaa%5Fbbbb_cccc%25&lfpass={pass}"),
        format!("{at}?LiveStreamId=aaaa+bbbb_cccc&lfpass={pass}"),
        format!("{at}?LiveStreamId=zzzz_bbbb_cccc&lfpass={pass}"),
        format!("{at}?LiveStreamId=&lfpass={pass}"),
    ] {
        assert_eq!(confirmed(&refused), None, "{refused}");
    }
    assert_eq!(
        confirmed(&format!(
            "{at}?LiveStreamId=aaaa%5Fbbbb%5Fcccc&lfpass={pass}"
        )),
        Some(Confirmed::Live)
    );
}

/// The live-stream path of a transcoder serving the live stream its `session` names and
/// reading the one its `path` names.
fn transcoding() -> Watching {
    Watching::of(&Paths::of(
        vec![LivePath {
            pattern: "^/video/:/transcode/universal/start\\.m3u8$".to_owned(),
            parameter: Some("session".to_owned()),
            stream: "^[a-z0-9]{6}$".to_owned(),
            bound: vec![InQuery {
                parameter: "path".to_owned(),
                pattern: "/livetv/sessions/(?P<stream>[a-z0-9]{6})/[a-z0-9]+/index\\.m3u8"
                    .to_owned(),
            }],
        }],
        Vec::new(),
    ))
    .unwrap_or_else(|refused| unreachable!("the paths compile: {refused}"))
}

#[test]
fn a_live_stream_a_second_parameter_names_is_confirmed_only_where_it_is_the_same_one() {
    let pass = key().issue(STREAM, "member-1", NOW);
    let at = "/video/:/transcode/universal/start.m3u8";
    let reading = |stream: &str| format!("%2Flivetv%2Fsessions%2F{stream}%2Fc1%2Findex.m3u8");
    let confirmed = |query: &str| {
        transcoding().confirms(&key(), &format!("{at}?{query}"), NOW, &Renewals::none())
    };
    let same = format!("session={STREAM}&path={}", reading(STREAM));

    assert_eq!(
        confirmed(&format!("{same}&lfpass={pass}")),
        Some(Confirmed::Live)
    );
    assert_eq!(transcoding().stream(at, &same), Some(STREAM.to_owned()));
    for refused in [
        format!("session={STREAM}&path={}", reading("zzz999")),
        format!("session={STREAM}"),
        format!("{same}&path={}", reading(STREAM)),
        format!("session={STREAM}&Path={}", reading(STREAM)),
        format!("session={STREAM}&path=%2Flibrary%2Fmetadata%2F5"),
        format!(
            "session={STREAM}&path=%252Flivetv%252Fsessions%252F{STREAM}%252Fc1%252Findex.m3u8"
        ),
    ] {
        assert_eq!(
            confirmed(&format!("{refused}&lfpass={pass}")),
            None,
            "{refused}"
        );
        assert_eq!(transcoding().stream(at, &refused), None, "{refused}");
    }
}

#[test]
fn a_live_stream_a_parameter_names_is_confirmed_only_where_the_paths_own_group_names_it_too() {
    let watching = Watching::of(&Paths::of(
        vec![LivePath {
            pattern: "^/video/:/transcode/universal/session/(?P<stream>[a-z0-9]{6})/base/"
                .to_owned(),
            parameter: Some("session".to_owned()),
            stream: "^[a-z0-9]{6}$".to_owned(),
            bound: Vec::new(),
        }],
        Vec::new(),
    ))
    .unwrap_or_else(|refused| unreachable!("the paths compile: {refused}"));
    let pass = key().issue(STREAM, "member-1", NOW);
    let confirmed = |path: &str, session: &str| {
        watching.confirms(
            &key(),
            &format!("{path}?session={session}&lfpass={pass}"),
            NOW,
            &Renewals::none(),
        )
    };
    let segment =
        |stream: &str| format!("/video/:/transcode/universal/session/{stream}/base/00001.ts");

    assert_eq!(confirmed(&segment(STREAM), STREAM), Some(Confirmed::Live));
    assert_eq!(confirmed(&segment("zzz999"), STREAM), None);
    assert_eq!(
        watching.stream(&segment("zzz999"), &format!("session={STREAM}")),
        None
    );
    assert_eq!(watching.stream(&segment(STREAM), ""), None);
}

#[test]
fn the_pass_service_is_told_the_parameters_a_live_stream_path_binds() {
    let mut declared = lemonfiber_fixtures::declaring::enforceable();
    let bound = lemonfiber_ports::service::Bound {
        parameter: "path".to_owned(),
        pattern: "^/live/(?P<stream>[0-9a-f]{32})$".to_owned(),
    };
    for live in &mut declared.live {
        live.bound = vec![bound.clone()];
    }

    let told = super::told(&declared).live;
    let expected = [InQuery {
        parameter: bound.parameter.clone(),
        pattern: bound.pattern.clone(),
    }];

    assert!(!told.is_empty());
    assert!(told.iter().all(|live| live.bound == expected));
}

#[test]
fn a_request_without_the_live_streams_parameter_is_held_to_the_byte_paths() {
    let at = format!("/videos/{ITEM}/live.m3u8");
    let confirmed =
        |forwarded: &str| everything().confirms(&key(), forwarded, NOW, &Renewals::none());

    assert_eq!(
        confirmed(&format!("{at}?lfpass={}", sealed(ITEM))),
        Some(Confirmed::Item(session()))
    );
    assert_eq!(
        confirmed(&format!(
            "{at}?lfpass={}",
            key().issue(TRANSCODED, "member-1", NOW)
        )),
        None
    );
    assert_eq!(
        confirmed(&format!(
            "{at}?livestreamid={TRANSCODED}&lfpass={}",
            sealed(ITEM)
        )),
        None
    );
}

/// The session the item passes below seal.
fn session() -> Session {
    Session {
        member: "member-1".to_owned(),
        token: "ab".repeat(16),
    }
}

/// An item pass for `item`, sealed at `NOW`.
fn sealed(item: &str) -> String {
    key()
        .seal(item, &session(), [9; NONCE_BYTES], NOW)
        .unwrap_or_else(|| unreachable!("a session seals"))
}

#[test]
fn an_item_pass_is_confirmed_with_its_session_on_its_items_routes_alone() {
    let pass = sealed(ITEM);
    let confirmed = |forwarded: &str, now: u64| {
        everything().confirms(&key(), forwarded, now, &Renewals::none())
    };

    for route in [
        format!("/videos/{ITEM}/master.m3u8?lfpass={pass}"),
        format!("/videos/{ITEM}/hls1/main/0.ts?runtimeTicks=0&lfpass={pass}"),
        format!("/photo?url=%2Flibrary%2F{ITEM}&lfpass={pass}"),
    ] {
        assert_eq!(
            confirmed(&route, NOW),
            Some(Confirmed::Item(session())),
            "{route}"
        );
        assert_eq!(confirmed(&route, NOW + LIFETIME), None, "{route}");
    }
    let other = "fedcba9876543210fedcba9876543210";
    for refused in [
        format!("/videos/{other}/master.m3u8?lfpass={pass}"),
        format!("/photo?url=%2Flibrary%2F{other}&lfpass={pass}"),
        format!("/photo?url=%2Flibrary%2F{ITEM}&url=%2Flibrary%2F{other}&lfpass={pass}"),
        format!(
            "/videos/{ITEM}/master.m3u8?lfpass={}",
            key().issue(ITEM, "member-1", NOW)
        ),
        format!("/elsewhere/{ITEM}?lfpass={pass}"),
    ] {
        assert_eq!(confirmed(&refused, NOW), None, "{refused}");
    }
}

/// A nonce drawn from the system's random source.
fn drawn() -> [u8; NONCE_BYTES] {
    ring::rand::generate::<[u8; NONCE_BYTES]>(&ring::rand::SystemRandom::new()).map_or_else(
        |_| unreachable!("the system's random source answers"),
        ring::rand::Random::expose,
    )
}

/// A browser's live-stream pass for `stream`, sealed to lapse a pass's lifetime after
/// `NOW`.
fn sealed_live(stream: &str) -> String {
    key()
        .seal_live(stream, &session(), drawn(), NOW + LIFETIME)
        .unwrap_or_else(|| unreachable!("a session seals"))
}

#[test]
fn a_browsers_live_pass_is_confirmed_with_its_session_on_a_transcoding_route_naming_its_stream_alone(
) {
    let pass = sealed_live(TRANSCODED);
    let confirmed = |forwarded: &str, now: u64, renewals: &Renewals| {
        everything().confirms(&key(), forwarded, now, renewals)
    };
    let route = format!("/videos/{ITEM}/live.m3u8?LiveStreamId={TRANSCODED}&lfpass={pass}");

    assert_eq!(
        confirmed(&route, NOW, &Renewals::none()),
        Some(Confirmed::BrowserLive(session()))
    );
    assert_eq!(confirmed(&route, NOW + LIFETIME, &Renewals::none()), None);
    let mut renewals = Renewals::none();
    if let Some(name) = super::renewed_as(&pass) {
        renewals.passes.insert(
            name,
            super::Renewed {
                member: "member-1".to_owned(),
                lapses: NOW + 2 * LIFETIME,
            },
        );
    }
    assert_eq!(
        confirmed(&route, NOW + LIFETIME, &renewals),
        Some(Confirmed::BrowserLive(session()))
    );
    let tuners = sealed_live(STREAM);
    let other = sealed_live("zzzz_bbbb_cccc");
    for refused in [
        format!("/live/{STREAM}/segment7.ts?lfpass={tuners}"),
        format!("/videos/{ITEM}/master.m3u8?lfpass={}", sealed_live(ITEM)),
        format!("/videos/{ITEM}/live.m3u8?LiveStreamId={TRANSCODED}&lfpass={other}"),
        format!("/videos/{ITEM}/live.m3u8?LiveStreamId={TRANSCODED}&lfpass={pass}x"),
        format!(
            "/videos/{ITEM}/live.m3u8?LiveStreamId={TRANSCODED}&lfpass={}",
            sealed(TRANSCODED)
        ),
    ] {
        assert_eq!(
            confirmed(&refused, NOW, &Renewals::none()),
            None,
            "{refused}"
        );
    }
}

#[test]
fn only_a_transcoding_route_names_a_live_stream_a_browser_is_given() {
    let at = format!("/videos/{ITEM}/live.m3u8");

    assert_eq!(
        everything().transcoding(&at, &format!("LiveStreamId={TRANSCODED}")),
        Some(TRANSCODED.to_owned())
    );
    assert_eq!(
        everything().transcoding(&format!("/live/{STREAM}/"), ""),
        None
    );
    assert_eq!(
        everything().stream(&format!("/live/{STREAM}/"), ""),
        Some(STREAM.to_owned())
    );
    assert_eq!(everything().transcoding(&at, ""), None);
}

#[test]
fn a_query_naming_a_parameter_in_any_but_plain_letters_is_refused() {
    let live = key().issue(TRANSCODED, "member-1", NOW);
    let item = sealed(ITEM);
    let at = format!("/videos/{ITEM}/live.m3u8");
    for refused in [
        format!("{at}?LiveStreamId={TRANSCODED}&LiveStream%49d=zzzz_bbbb_cccc&lfpass={live}"),
        format!("{at}?LiveStreamId={TRANSCODED}&lf%70ass={live}&lfpass={live}"),
        format!("{at}?LiveStreamId={TRANSCODED}&Live+StreamId=x&lfpass={live}"),
        format!("/videos/{ITEM}/master.m3u8?Live%53treamId={TRANSCODED}&lfpass={item}"),
    ] {
        assert_eq!(
            everything().confirms(&key(), &refused, NOW, &Renewals::none()),
            None,
            "{refused}"
        );
    }
    assert_eq!(
        everything().stream(&at, &format!("LiveStreamId={TRANSCODED}&x%41=1")),
        None
    );
}

#[test]
fn the_pass_service_is_told_each_path_with_the_parameter_it_finds_an_item_in() {
    let mut declared = lemonfiber_fixtures::declaring::enforceable();
    let Some(mut photo) = declared.bytes.first().cloned() else {
        unreachable!("an enforceable declaration serves bytes under one path");
    };
    photo.pattern = "^/photo$".to_owned();
    photo.query = Some(lemonfiber_ports::service::InQuery {
        parameter: "url".to_owned(),
        pattern: "/library/(?P<item>[0-9a-f]+)".to_owned(),
    });
    declared.bytes.push(photo);

    assert_eq!(
        super::told(&declared),
        Paths::of(
            vec![LivePath {
                pattern: "^/media/live/(?P<stream>[^/]+)/".to_owned(),
                parameter: None,
                stream: "^[0-9a-f]{32}$".to_owned(),
                bound: Vec::new(),
            }],
            vec![
                ItemPath {
                    pattern: "^/media/(?P<item>[^/]+)/bytes$".to_owned(),
                    query: None,
                    item: "^[0-9a-f]{32}$".to_owned(),
                },
                ItemPath {
                    pattern: "^/photo$".to_owned(),
                    query: Some(InQuery {
                        parameter: "url".to_owned(),
                        pattern: "/library/(?P<item>[0-9a-f]+)".to_owned(),
                    }),
                    item: "^[0-9a-f]{32}$".to_owned(),
                },
            ],
        )
    );
}

#[test]
fn a_request_read_more_than_one_way_is_refused_whether_or_not_a_parameter_is_bound() {
    let pass = key().issue(STREAM, "member-1", NOW);
    let at = "/video/:/transcode/universal/start.m3u8";
    let path = format!("path=%2Flivetv%2Fsessions%2F{STREAM}%2Fc1%2Findex.m3u8");
    for (route, query) in [
        (at.to_owned(), format!("session={STREAM};x=B&{path}")),
        (
            at.to_owned(),
            format!("session={STREAM}&{path}&x=B;session=zzz999"),
        ),
        (
            at.replace(".m3u8", "%2em3u8"),
            format!("session={STREAM}&{path}"),
        ),
        (
            at.replace("/universal", "%2Funiversal"),
            format!("session={STREAM}&{path}"),
        ),
        (at.to_owned(), format!("session={STREAM}&{path}&na:me=1")),
    ] {
        assert_eq!(
            transcoding().confirms(
                &key(),
                &format!("{route}?{query}&lfpass={pass}"),
                NOW,
                &Renewals::none()
            ),
            None,
            "{route}?{query}"
        );
        assert_eq!(
            transcoding().stream(&route, &query),
            None,
            "{route}?{query}"
        );
    }
    for (route, query) in [
        (format!("/live/{STREAM}/s.ts"), "x=1;y=2".to_owned()),
        (format!("/live/{STREAM}/s%2ets"), String::new()),
        (format!("/live/{STREAM}/s.ts"), "na:me=1".to_owned()),
    ] {
        assert!(
            !live(&format!("{route}?{query}&lfpass={pass}"), NOW),
            "{route}?{query}"
        );
        assert_eq!(watching().stream(&route, &query), None, "{route}?{query}");
    }
}
