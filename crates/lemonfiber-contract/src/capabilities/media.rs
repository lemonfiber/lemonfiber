//! `media.serve`: what a media server is asked, the service the household watches what it
//! holds on.
//!
//! What the house holds and what one member may watch; what is playing; one title, what
//! is part-way and how far it got; a title's pictures; opening and closing a device's own
//! session, and approving the code another device shows; whether
//! the library holds something yet; how each series it holds is filed, and reading one
//! item afresh; standing behind the front door, with the keys it holds for the stack's
//! own services; what a guard in front of it enforces; the certificate its internal
//! TLS port presents; a library for each media type the stack files; and live TV, the
//! channels one member may watch, each one's guide, and a channel's live stream opened on
//! their account.

use lemonfiber_ports::instant::Instant;
use lemonfiber_ports::media::{Kind, TitleKind, MEDIA};
use lemonfiber_ports::service::{
    Allowing, AppKeys, Applied, Astray, Channel, Dated, Declared, Declaring, Encrypting, FiledAt,
    Fronted, Furnished, Furnishing, Heard, HowFar, Image, Item, ItemDetail, ItemProgress, Library,
    Listing, OutsideAccount, OutsideServer, Picture, Playback, Played, Recounting, Reporting,
    Screening, SeriesHeld, Streaming, TitleAsked, TitlePlays, Tuned, Tuning, Upkeep, PICTURE_MOST,
    SERIES_MOST,
};
use serde_json::Value;

use super::{
    media_case, wire, FOLDER, NOWHERE, PROXY, TOLD_AT, TOLD_EVERY, TOLD_PINNED, TOLD_WITH,
};
use crate::conformance::Placeholder;

/// The most a picture's answer carries: its bytes written as base64, and room for the rest.
const PICTURE_ANSWER: usize = PICTURE_MOST.div_ceil(3) * 4 + 1024;

/// The most one series' line in an answer carries.
const SERIES_LINE: usize = 512;

/// The most an answer of every series carries.
const SERIES_ANSWER: usize = SERIES_MOST as usize * SERIES_LINE;

/// The most an answer of when each account last played what was asked after carries.
const TITLES_ANSWER: usize = 8 * crate::client::LARGEST;

/// The device the conformance cases open a session for.
const DEVICE: &str = "conformance-device";

/// The app the conformance cases file a key under.
const APP: &str = "lemonfiber-conformance";

/// How many the conformance cases ask a list for at most.
const MOST: u32 = 10;

/// How far into an item the conformance cases say a member got, in seconds.
const POSITION: u64 = 60;

/// A catalogue reference nothing goes by.
const NO_REFERENCE: i64 = 0;

/// A term no library holds anything for.
const TERM: &str = "conformance";

/// How many hours from now the conformance cases ask a guide across.
const GUIDED: u32 = 12;

/// A code no device shows, which the conformance cases ask to approve.
const UNHELD: &str = "000000";

/// A live stream nothing opened, which the conformance cases close.
const UNTUNED: &str = "conformance-live-stream";

/// An origin a browser reads it from.
const ORIGIN: &str = "https://watch.example";

/// The console's origin, which a browser plays in.
const CONSOLE: &str = "https://console.example:8443";

/// The household's first account, as `identity.source` answered it.
fn member() -> String {
    Placeholder::answer(
        super::identity::source::CAPABILITY,
        super::identity::source::MAJOR,
        "household",
        "/0/id",
    )
    .written()
}

/// The key this contract's `mint` case answered.
fn minted() -> String {
    Placeholder::answer(serve::CAPABILITY, serve::MAJOR, "mint", "").written()
}

crate::contract! {
    /// `media.serve`: a media server.
    pub mod serve = "media.serve" @ 1 holds [
        crate::Held::kept("libraries", "Libraries as the operator arranged them"),
        crate::Held::kept("watch-history", "Watch history and progress"),
        crate::Held::kept("devices", "Devices signed in"),
    ] {
        impl Screening {
            /// Open a session on one member's account for one of their devices.
            fn signed_in(str member: &str, str device: &str) -> Option<String> where secret = &[""], asks = Asked {
                member: member(),
                device: DEVICE.to_owned(),
            };
            /// One title, as one member may see it, or as anybody may.
            fn title(opt_str member: Option<&str>, str id: &str) -> Option<ItemDetail> where asks = Asked {
                member: None,
                id: NOWHERE.to_owned(),
            };
            /// What one member has part-way through.
            fn part_way(str member: &str, value most: u32) -> Vec<ItemProgress> where asks = Asked {
                member: member(),
                most: MOST,
            };
            /// Record how far one member got through one item.
            fn progressed(str member: &str, str id: &str, refer how_far: &HowFar as HowFar) -> () where asks = Asked {
                member: member(),
                id: NOWHERE.to_owned(),
                how_far: HowFar { position: POSITION, ended: false },
            };
            /// Sign one device out of the session it was opened.
            fn sign_out(str device: &str) -> () where asks = Asked { device: DEVICE.to_owned() };
            /// Approve the code a device shows for one member's account alone, answering whether it was approved.
            fn approve_code(str member: &str, str code: &str) -> bool where since = 9, asks = Asked {
                member: member(),
                code: UNHELD.to_owned(),
            };
            /// One of a title's pictures, as one member may see it.
            fn picture(opt_str member: Option<&str>, str id: &str, value which: Picture) -> Option<Image> where largest = PICTURE_ANSWER, asks = Asked {
                member: None,
                id: NOWHERE.to_owned(),
                which: Picture::Poster,
            };
            /// What one member may watch, or what an account with every library holds.
            fn holdings(opt_str member: Option<&str>, value most: u32) -> Vec<Item> where asks = Asked {
                member: None,
                most: MOST,
            };
            /// What is playing, for one member or everybody.
            fn playing(opt_str member: Option<&str>) -> Vec<Playback> where asks = Asked { member: None };
        }
        impl Library {
            /// Whether the library holds an item of one kind for a term yet.
            fn has_item(value kind: TitleKind, str term: &str) -> bool where asks = Asked {
                kind: TitleKind::Movies,
                term: TERM.to_owned(),
            };
            /// Look over the library again.
            fn rescan() -> () where asks = Asked {};
        }
        impl Upkeep {
            /// Every series it holds, with how many seasons it answers for each and how many
            /// episodes of the series it holds, whether or not filed under it.
            fn series_held(value most: u32) -> Vec<SeriesHeld> where largest = SERIES_ANSWER, asks = Asked { most: MOST };
            /// Look at the files of one item again.
            fn refresh(str id: &str) -> () where asks = Asked { id: NOWHERE.to_owned() };
        }
        impl AppKeys {
            /// Every key filed under an app's name.
            fn filed_as(str app: &str) -> Vec<String> where asks = Asked { app: APP.to_owned() };
            /// Mint a key filed under an app's name.
            fn mint(str app: &str) -> String where secret = &[""], asks = Asked { app: APP.to_owned() };
            /// When each key filed under an app's name was made and last used.
            fn dated(str app: &str) -> Vec<Dated> where asks = Asked { app: APP.to_owned() };
            /// Whether it answers to a key alone.
            fn answers_to(str key: &str) -> () where asks = Asked { key: minted() };
            /// Revoke a key.
            fn revoke(str key: &str) -> () where asks = Asked { key: minted() };
            /// What it holds under an app's name that is no key it made.
            fn astray(str app: &str) -> Vec<Astray> where since = 1, asks = Asked { app: APP.to_owned() };
            /// The account of the key filed under an app's name, as the outside service holding the server's accounts knows it.
            fn account(str app: &str) -> OutsideAccount where since = 2, asks = Asked { app: APP.to_owned() };
            /// The server as the outside service holding its accounts lists it.
            fn listed_as() -> OutsideServer where since = 2, asks = Asked {};
        }
        impl Fronted {
            /// The addresses trusted to name the client.
            fn known_proxies() -> Vec<String> where asks = Asked {};
            /// Trust one address alone to name the client.
            fn trust_only(str address: &str) -> () where asks = Asked { address: PROXY.to_owned() };
            /// The origins a browser may read it from.
            fn allowed_origins() -> Vec<String> where asks = Asked {};
            /// Allow one origin alone.
            fn allow_only(str origin: &str) -> () where asks = Asked { origin: ORIGIN.to_owned() };
            /// Start again, so it reads what was written.
            fn restart() -> () where asks = Asked {};
        }
        impl Allowing {
            /// Allow exactly these origins, the front door's and the console's.
            fn allow_origins(slice origins: &[String] as String) -> () where since = 4, asks = Asked {
                origins: vec![ORIGIN.to_owned(), CONSOLE.to_owned()],
            };
        }
        impl Declaring {
            /// What a guard in front of it enforces, and where it serves each item.
            fn declared() -> Declared where asks = Asked {};
        }
        impl Furnishing {
            /// Add a library for each media type whose folder exists and no library reads, and say which a library reads.
            fn furnish(slice filed: &[FiledAt] as FiledAt) -> Vec<Furnished> where asks = Asked {
                filed: vec![FiledAt { media_type: MEDIA[0].to_owned(), folder: FOLDER.to_owned() }],
            };
        }
        impl Encrypting {
            /// Serve the internal TLS port with the PKCS#12 at this path inside the upstream's container, whose certificate has this SHA-256.
            fn serve_tls(str path: &str, str pin: &str) -> Applied where asks = Asked {
                path: Placeholder::Certificate.written(),
                pin: Placeholder::Pinned.written(),
            };
        }
        impl Recounting {
            /// Send each happening to the core's address, pinning the certificate it presents
            /// there, with the key the core minted for it, polling every so many seconds where
            /// it polls; answers how it hears, or nothing where it stopped.
            fn events(opt_str address: Option<&str>, opt_str pin: Option<&str>, opt_str key: Option<&str>, value every: Option<u32>) -> Option<Heard> where since = 3, asks = Asked { address: Some(TOLD_AT.to_owned()), pin: Some(TOLD_PINNED.to_owned()), key: Some(TOLD_WITH.to_owned()), every: Some(TOLD_EVERY) };
        }
        impl Reporting {
            /// Each session playing now, for every account.
            fn sessions() -> Vec<Streaming> where since = 11, asks = Asked {};
            /// The plays the server's playback reporting holds from an instant on, oldest first, or nothing where it keeps none.
            fn played(value since: Instant, value most: u32) -> Option<Vec<Played>> where since = 11, asks = Asked {
                since: Instant::EPOCH,
                most: MOST,
            };
            /// When each account last played each film or each episode of a series asked after, in whichever copy the library holds, or nothing for one it holds none of.
            fn last_played(slice titles: &[TitleAsked] as TitleAsked) -> Vec<Option<TitlePlays>> where since = 12, largest = TITLES_ANSWER, asks = Asked {
                titles: vec![TitleAsked { kind: Kind::Movies, reference: NO_REFERENCE, title: TERM.to_owned() }],
            };
        }
        impl Tuning {
            /// The live TV channels one member's own account may watch, each with what is on it now.
            fn channels(str member: &str) -> Vec<Channel> where since = 4, asks = Asked { member: member() };
            /// The guide of each channel one member's own account may watch, across a number of hours from now.
            fn guide(str member: &str, value hours: u32) -> Vec<Listing> where since = 5, asks = Asked { member: member(), hours: GUIDED };
            /// Open one channel's live stream on one member's own account, where it may watch it.
            fn tune(str member: &str, str channel: &str) -> Option<Tuned> where since = 4, asks = Asked {
                member: member(),
                channel: NOWHERE.to_owned(),
            };
            /// Close a live stream by the id it was opened under.
            fn untune(str closes_by: &str) -> () where since = 4, asks = Asked { closes_by: UNTUNED.to_owned() };
        }
    }
}

/// The operation each media type is given a library by.
const FURNISH: &str = "furnish";

/// The operation asked whether the library holds an item of one kind.
const HAS_ITEM: &str = "has_item";

/// Where a case of [`HAS_ITEM`] posts the kind it asks for.
const KIND: &str = "/kind";

/// The minor at which [`HAS_ITEM`] is asked once for each kind of title but the one its
/// own case asks.
const EACH_KIND_HELD: u32 = 6;

/// The minor at which [`HAS_ITEM`] is asked for comics.
const COMICS_HELD: u32 = 7;

/// `media.serve`, the operation giving a library asked once for each media type, with
/// the folder the conformance cases file into, and the operation asking whether the
/// library holds an item asked once for each kind of title beside its own case.
#[must_use]
pub fn capability() -> crate::Capability {
    let mut served = serve::capability();
    for operation in &mut served.operations {
        match operation.name {
            FURNISH => {
                operation.filed = MEDIA
                    .iter()
                    .map(|media_type| {
                        media_case(
                            &operation.asks,
                            "/filed/0/media_type",
                            media_type,
                            Value::String((*media_type).to_owned()),
                            0,
                        )
                    })
                    .collect();
            }
            HAS_ITEM => {
                let own = operation.asks.pointer(KIND).cloned();
                operation.filed = TitleKind::ALL
                    .iter()
                    .map(|kind| (kind.media_type(), wire(kind), held_since(*kind)))
                    .filter(|(_, kind, _)| Some(kind) != own.as_ref())
                    .map(|(media_type, kind, since)| {
                        media_case(&operation.asks, KIND, media_type, kind, since)
                    })
                    .collect();
                operation.unfiled_too = true;
            }
            _ => {}
        }
    }
    served
}

/// The minor at which [`HAS_ITEM`] is first asked for `kind`.
fn held_since(kind: TitleKind) -> u32 {
    if kind == TitleKind::Comics {
        COMICS_HELD
    } else {
        EACH_KIND_HELD
    }
}
