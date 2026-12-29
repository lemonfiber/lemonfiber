use async_trait::async_trait;

use super::screening::{picture_path, ABSENT};
use super::{Jellyfin, Speaking, AUTHORIZATION_HEADER};
use adapter_kit_jellyfin::client::Dialect;
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{
    Addressee, Answers, BytePath, Declared, Declaring, Failure, Held, LivePath, Locations, Naming,
    Picture, Ports, Presentation, Question, Statuses, Token, BASE, ITEM, TOKEN,
};

const PORT: u16 = 8096;

const GUARDED: u16 = 8920;

pub(super) const INTERNAL_TLS: u16 = 8920;

const PREFIXED: &str = "(?i)^(?:/emby|/mediabrowser)?";

const ITEM_SEGMENT: &str = "(?P<item>[^/]+)";

const STREAM_SEGMENT: &str = "(?P<stream>[^/]+)";

const ITEM_ID: &str = "(?i)^[0-9a-f]{8}-?[0-9a-f]{4}-?[0-9a-f]{4}-?[0-9a-f]{4}-?[0-9a-f]{12}$";

const HEX: &str = "^[0-9a-f]{32}$";

const LIVE_STREAM: &str =
    "^[0-9a-f]{32}_[0-9a-f]{32}_(?:[0-9a-z]{1,32}_[0-9a-f]{32}_)?[0-9a-f]{32}$";

const TRANSCODED_LIVE: &str =
    "Videos/[^/]+/(?:(?:master|live)\\.m3u8|hls/[0-9a-f]{32}/[0-9a-f]{32}[0-9]+\\.(?:ts|mp4))$";

const TOKEN_PARAMETERS: [&str; 2] = ["ApiKey", "api_key"];

const ITEM_PARAMETER: &str = "itemId";

pub(super) const LIVE_STREAM_PARAMETER: &str = "LiveStreamId";

pub(super) const SOURCE_PARAMETER: &str = "MediaSourceId";

const MAY: Statuses = Statuses { from: 200, to: 299 };

const NO_SESSION: u16 = 401;

const NOT_FROM_THERE: u16 = 403;

const KEYED: &str = "(?:Videos|Audio|LiveTv/LiveStreamFiles|LiveTv/LiveRecordings)";

const UNKEYED: &str = "Videos/(?:ActiveEncodings|MergeVersions)$";

/// The paths of its first setup, which only lemonfiber asks, past the door.
const FIRST_SETUP: &str = "Startup(?:/|$)";

const BY_NAME: &str = "(?:Artists|Genres|MusicGenres|Persons|Studios)";

const STREAMED: &str = "VideoCodec=h264,hevc&AudioCodec=aac,mp3,ac3,eac3&SegmentContainer=mp4";

const BROWSED: &str =
    "VideoCodec=h264&AudioCodec=aac&TranscodingMaxAudioChannels=2&SegmentContainer=mp4";

fn refusing() -> Vec<Naming> {
    [ITEM_PARAMETER, LIVE_STREAM_PARAMETER]
        .map(|parameter| Naming {
            parameter: parameter.to_owned(),
            held: Held::Refused,
        })
        .to_vec()
}

fn byte_path(route: &str, exempt: Vec<String>, naming: Vec<Naming>) -> BytePath {
    BytePath {
        pattern: format!("{PREFIXED}/{route}"),
        query: None,
        space: None,
        item: ITEM_ID.to_owned(),
        exempt,
        naming,
    }
}

fn declared() -> Declared {
    let mut trickplay = refusing();
    trickplay.push(Naming {
        parameter: SOURCE_PARAMETER.to_owned(),
        held: Held::Asked {
            shape: HEX.to_owned(),
        },
    });
    Declared {
        bytes: vec![
            byte_path(
                &format!("Videos/{ITEM_SEGMENT}/Trickplay(?:/|$)"),
                Vec::new(),
                trickplay,
            ),
            byte_path(
                &format!("{KEYED}/{ITEM_SEGMENT}(?:/|$)"),
                vec![format!("{PREFIXED}/{UNKEYED}")],
                refusing(),
            ),
            byte_path(
                &format!("Items/{ITEM_SEGMENT}/(?:Images|Download|File)(?:/|$)"),
                Vec::new(),
                refusing(),
            ),
        ],
        live: vec![
            LivePath {
                pattern: format!("{PREFIXED}/LiveTv/LiveStreamFiles/{STREAM_SEGMENT}/stream\\."),
                parameter: None,
                stream: HEX.to_owned(),
                bound: Vec::new(),
            },
            LivePath {
                pattern: format!("{PREFIXED}/{TRANSCODED_LIVE}"),
                parameter: Some(LIVE_STREAM_PARAMETER.to_owned()),
                stream: LIVE_STREAM.to_owned(),
                bound: Vec::new(),
            },
        ],
        refused: vec![
            format!("{PREFIXED}/{BY_NAME}/[^/]+/Images(?:/|$)"),
            format!("{PREFIXED}/Branding/Splashscreen/?$"),
            format!("{PREFIXED}/{FIRST_SETUP}"),
        ],
        question: Some(Question {
            method: Method::Get,
            path: format!("/Items/{ITEM}"),
            to: Addressee::Upstream,
            answers: Answers {
                may: vec![MAY],
                may_not: vec![Statuses::only(ABSENT)],
                no_session: vec![Statuses::only(NO_SESSION)],
                not_from_there: vec![Statuses::only(NOT_FROM_THERE)],
            },
        }),
        token: Token {
            presented: Presentation::Header {
                name: AUTHORIZATION_HEADER.to_owned(),
                value: Speaking::carrying(TOKEN),
            },
            shape: HEX.to_owned(),
            parameters: TOKEN_PARAMETERS.map(str::to_owned).to_vec(),
            headers: Vec::new(),
        },
        locations: Locations {
            stream: format!("{BASE}/Videos/{ITEM}/master.m3u8?MediaSourceId={ITEM}&{STREAMED}"),
            poster: format!("{BASE}{}", picture_path(ITEM, Picture::Poster)),
            backdrop: format!("{BASE}{}", picture_path(ITEM, Picture::Backdrop)),
            playlist: Some(format!(
                "{BASE}/Videos/{ITEM}/master.m3u8?MediaSourceId={ITEM}&{BROWSED}"
            )),
        },
        ports: Ports {
            upstream: PORT,
            encrypted: Some(GUARDED),
            internal_tls: Some(INTERNAL_TLS),
        },
    }
}

#[async_trait]
impl Declaring for Jellyfin {
    async fn declared(&self) -> Result<Declared, Failure> {
        Ok(declared())
    }
}
