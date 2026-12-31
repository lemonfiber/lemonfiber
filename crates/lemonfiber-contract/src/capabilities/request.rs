//! `request.intake`: what a request service is asked, the service the household asks for
//! what it wants through; and `request.gate`: what the gate it reaches the curators and
//! the media server through is asked.
//!
//! The request service itself (who it signs in through, which curators it hands requests
//! to, who it knows and what it tells them); what one member may ask for and what becomes
//! of one request; where the person who made a request already hears from it; the
//! notices everybody reads before they ask; and the titles beyond the house a member may
//! find and ask for. The gate is handed every route it admits at once, each with the
//! credential it presents and the tokens it admits, and answers each credential by its
//! SHA-256 alone.

use std::collections::BTreeSet;

use lemonfiber_ports::media::Kind;
use lemonfiber_ports::service::{
    Address, Addressing, Admitted, Approving, Arrivals, Asked, Asking, Credential, Detail,
    Endpoint, FulfilmentTarget, GateRecord, Gated, Gating, Headroom, HeldBack, Holding,
    HouseholdRequest, IdentitySource, MediaServerLink, Noticing, Occasion, Page, Protocol,
    QualityProfile, Quota, RegisteredTarget, Requesting, Requests, RouteOut, RoutingOut, Searching,
    Target, TargetFiling, Telling, Wish,
};

use super::{
    curator_address, CERTIFICATE_PIN, CURATOR, CURATOR_PORT, FOLDER, NAMED, PROFILE, TOKEN_HASH,
};
use crate::conformance::Placeholder;

/// The media server account the conformance cases link, find and ask for, in the shape a
/// media server's account id takes.
const MEMBER: &str = "c0f04a7e5e1d4b2a9c3f0e8d7b6a5c4d";

/// The host the conformance cases name the identity source on.
pub const IDENTITY_HOST: &str = "conformance-identity";

/// The port the conformance cases name the identity source on, where the recorder's
/// stand-in for it answers.
const IDENTITY_PORT: u16 = 58096;

/// The protocol the conformance cases name the identity source in: the native API of the
/// media server the bundle ships.
const IDENTITY_PROTOCOL: &str = "jellyfin";

/// The release of the identity source the recorder's stand-in answers it is.
const IDENTITY_VERSION: &str = "10.11.11";

/// The account the identity source holds for the owner the conformance cases sign in.
const OWNER: &str = "0a11ce0000000000000000000000000a";

/// What the identity source the recorder stands in for names itself by.
const SERVER: &str = "5e7e000000000000000000000000005e";

/// The key the identity source the recorder stands in for makes for whoever asks for one.
const SERVER_KEY: &str = "ce55000000000000000000000000000c";

/// The proxy the conformance cases route a request service through.
const PROXY: &str = "http://conformance-egress:3128";

/// The host outside the machine the conformance cases' proxy carries a request service to.
const CARRIED: &str = "api.themoviedb.org";

/// A member, a request and a title no request service holds.
const NOBODY: &str = "0";

/// A request no request service holds.
const NO_REQUEST: i64 = 0;

/// How many requests over how many days the conformance cases allow.
const QUOTA: Quota = Quota {
    requests: 5,
    days: 7,
};

/// The region the conformance cases ask a title's detail for.
const REGION: &str = "US";

/// The page of results the conformance cases ask for.
const PAGE: u32 = 1;

/// Where the conformance cases reach a curator.
fn endpoint() -> Endpoint {
    Endpoint {
        host: CURATOR.to_owned(),
        port: CURATOR_PORT,
        base: String::new(),
    }
}

/// Where the conformance cases reach the identity source.
fn identity_endpoint() -> Endpoint {
    Endpoint {
        host: IDENTITY_HOST.to_owned(),
        port: IDENTITY_PORT,
        base: String::new(),
    }
}

/// What answers as the identity source the conformance cases sign a request service in
/// through while it is recorded: the media server's sign-in of the owner the cases name,
/// the key it makes and lists for whoever asks, what it says it is, and the accounts it
/// holds, the owner and the member the cases link; and nothing more.
#[must_use]
pub fn identity_answering() -> lemonfiber_ports::serving::StandIn {
    use lemonfiber_ports::serving::{Host, Hosts, Said};
    use serde_json::json;
    let account = |id: &str, name: &str, administrator: bool| {
        json!({
            "Id": id,
            "Name": name,
            "ServerId": SERVER,
            "HasPassword": true,
            "Policy": { "IsAdministrator": administrator, "IsDisabled": false, "EnableAllFolders": true },
            "Configuration": {},
        })
    };
    let about = json!({
        "Id": SERVER,
        "ServerName": NAMED,
        "Version": IDENTITY_VERSION,
        "ProductName": "Jellyfin Server",
        "LocalAddress": format!("http://{IDENTITY_HOST}:{IDENTITY_PORT}"),
        "StartupWizardCompleted": true,
    })
    .to_string();
    lemonfiber_ports::serving::StandIn {
        port: IDENTITY_PORT,
        tls: None,
        hosts: Hosts::Any(Host {
            headers: Vec::new(),
            answers: vec![
                Said::json(
                    "POST",
                    "/Users/AuthenticateByName",
                    json!({ "User": account(OWNER, NAMED, true), "AccessToken": SERVER_KEY, "ServerId": SERVER })
                        .to_string(),
                ),
                Said::empty("POST", "/Auth/Keys"),
                Said::json(
                    "GET",
                    "/Auth/Keys",
                    json!({
                        "Items": [{ "Id": 1, "AccessToken": SERVER_KEY, "AppName": "{query:App}", "IsActive": true }],
                        "TotalRecordCount": 1,
                        "StartIndex": 0,
                    })
                    .to_string(),
                ),
                Said::json("GET", "/System/Info/Public", about.clone()),
                Said::json("GET", "/System/Info", about),
                Said::json(
                    "GET",
                    "/Users",
                    json!([account(OWNER, NAMED, true), account(MEMBER, "member", false)]).to_string(),
                ),
            ],
        }),
    }
}

/// The string at `pointer` in this contract's answer to `operation`.
fn earlier(operation: &str, pointer: &str) -> String {
    Placeholder::answer(intake::CAPABILITY, intake::MAJOR, operation, pointer).written()
}

/// The identity source the conformance cases sign the request service in through.
fn identity() -> IdentitySource {
    IdentitySource {
        at: format!("http://{IDENTITY_HOST}:{IDENTITY_PORT}"),
        protocol: Protocol(IDENTITY_PROTOCOL.to_owned()),
        credential: Some(Credential::UserPass {
            username: NAMED.to_owned(),
            password: Placeholder::Minted.written(),
        }),
        members_sign_in: true,
    }
}

/// The identity source the conformance cases finish a request service's setup through:
/// the one they sign it in through, carrying a key in place of the owner's password.
fn keyed() -> IdentitySource {
    IdentitySource {
        credential: Some(Credential::ApiKey(Placeholder::Minted.written())),
        ..identity()
    }
}

/// The identity source the conformance cases ask about its owner with: the one they sign it
/// in through, carrying no credential.
fn uncredentialed() -> IdentitySource {
    IdentitySource {
        credential: None,
        ..identity()
    }
}

/// The way out of the machine the conformance cases hand a request service: the proxy,
/// one host it is carried to, and the curator reached without it.
fn routed() -> RouteOut {
    RouteOut {
        proxy: Some(PROXY.to_owned()),
        carried: BTreeSet::from([CARRIED.to_owned()]),
        direct: BTreeSet::from([CURATOR.to_owned()]),
    }
}

/// The curator the request service lists first, as the conformance cases hand it back.
fn listed_target() -> RegisteredTarget {
    RegisteredTarget {
        id: earlier("fulfilment_targets", "/0/id"),
        at: endpoint(),
        key: earlier("fulfilment_targets", "/0/key"),
        kind: Kind::Tv,
    }
}

/// The quality profile and folder the conformance cases hand a curator over at.
fn filing() -> TargetFiling {
    TargetFiling {
        profile: QualityProfile {
            id: PROFILE,
            name: NAMED.to_owned(),
        },
        folder: FOLDER.to_owned(),
    }
}

/// The account the request service holds for the member the conformance cases link.
fn member() -> String {
    earlier("member_for", "")
}

crate::contract! {
    /// `request.intake`: a request service.
    pub mod intake = "request.intake" @ 1 holds [
        crate::Held::kept("requests", "Requests and their history"),
    ] {
        impl Requests {
            /// Hold an owner through an identity source, so it answers its key.
            fn establish(refer source: &IdentitySource as IdentitySource) -> () where asks = Asked { source: identity() };
            /// Whether its owner has yet to sign in through an identity source.
            fn owner_due(refer source: &IdentitySource as IdentitySource) -> bool where since = 4, asks = Asked { source: uncredentialed() };
            /// Whether it has been set up already.
            fn initialized() -> bool where asks = Asked {};
            /// Sign the household in through an identity source, and finish setting up.
            fn configure_identity(refer source: &IdentitySource as IdentitySource) -> () where asks = Asked { source: keyed() };
            /// Whether it answers to the key it is asked with, as its owner.
            fn answers() -> () where asks = Asked {};
            /// Every request the household has made.
            fn requests() -> Vec<HouseholdRequest> where asks = Asked {};
            /// Give each of these identity-source members an account.
            fn link_members(slice members: &[String] as String) -> () where asks = Asked { members: vec![MEMBER.to_owned()] };
            /// The account it holds for one identity-source member, if any.
            fn member_for(str media_server_id: &str) -> Option<String> where asks = Asked { media_server_id: MEMBER.to_owned() };
            /// What one identity-source member may ask for, if it holds them.
            fn requesting(str media_server_id: &str) -> Option<Requesting> where asks = Asked { media_server_id: MEMBER.to_owned() };
            /// Make what one member asks for wait for approval.
            fn approval_first(str id: &str) -> () where asks = Asked { id: member() };
            /// Take one member's account away, with everything it asked for.
            fn remove_member(str id: &str) -> () where asks = Asked { id: NOBODY.to_owned() };
            /// What it tells the household about.
            fn telling() -> Telling where asks = Asked {};
            /// Set what it tells the household about.
            fn tell(refer telling: &Telling as Telling) -> () where asks = Asked {
                telling: Telling {
                    enabled: true,
                    occasions: BTreeSet::from([Occasion::Arrived]),
                    others: false,
                },
            };
            /// Hand it one more curator.
            fn add_fulfilment_target(refer target: &FulfilmentTarget as FulfilmentTarget) -> () where asks = Asked {
                target: FulfilmentTarget {
                    name: NAMED.to_owned(),
                    at: endpoint(),
                    moved_from: None,
                    key: Placeholder::Minted.written(),
                    kind: Kind::Tv,
                    profile: filing().profile,
                    folder: filing().folder,
                },
            };
            /// The curators it hands requests to.
            fn fulfilment_targets() -> Vec<RegisteredTarget> where secret = &["/*/key"], asks = Asked {};
            /// Point a curator it holds somewhere else, with a new key.
            fn move_fulfilment_target(
                refer held: &RegisteredTarget as RegisteredTarget,
                refer at: &Endpoint as Endpoint,
                str key: &str,
            ) -> () where asks = Asked {
                held: listed_target(),
                at: endpoint(),
                key: Placeholder::Minted.written(),
            };
            /// The quality profile a curator it holds fetches at and the folder it files into.
            fn fulfilment_target_filing(
                refer held: &RegisteredTarget as RegisteredTarget,
            ) -> TargetFiling where since = 2, asks = Asked { held: listed_target() };
            /// Have a curator it holds fetch at another quality profile and file into another
            /// folder.
            fn refile_fulfilment_target(
                refer held: &RegisteredTarget as RegisteredTarget,
                refer filing: &TargetFiling as TargetFiling,
            ) -> () where since = 2, asks = Asked { held: listed_target(), filing: filing() };
            /// Whether it reaches the curator of one kind at an endpoint with a key.
            fn test_fulfilment_target(
                value kind: Kind,
                refer at: &Endpoint as Endpoint,
                str key: &str,
            ) -> () where asks = Asked { kind: Kind::Tv, at: endpoint(), key: Placeholder::Minted.written() };
            /// Where it reaches the identity source after sign-in, and with what.
            fn media_server_link() -> MediaServerLink where secret = &["/key"], asks = Asked {};
            /// Reach the identity source somewhere else, with a new key.
            fn link_media_server(refer at: &Endpoint as Endpoint, str key: &str) -> () where asks = Asked { at: identity_endpoint(), key: Placeholder::Minted.written() };
            /// The name it files a media server key it mints for itself under.
            fn minted_as() -> String where since = 1, asks = Asked {};
            /// Whether it has an owner, read without any key.
            fn owned() -> bool where since = 4, asks = Asked {};
            /// End every session, everybody's, from the service's next start on, asked while it stands stopped.
            fn end_sessions() -> () where since = 4, asks = Asked {};
            /// Learn from the media server's libraries and from these curators what has arrived, and say what that switched on, what stays off and why, and what else it switched on, until that is heard.
            fn follow_arrivals(
                slice ours: &[RegisteredTarget] as RegisteredTarget,
                slice heard: &[String] as String,
            ) -> Arrivals where since = 4, asks = Asked { ours: vec![listed_target()], heard: vec![NAMED.to_owned()] };
        }
        impl Approving {
            /// What the household may ask for where nobody chose otherwise.
            fn asking() -> Asking where asks = Asked {};
            /// Set what the household may ask for.
            fn set_asking(refer asking: &Asking as Asking) -> () where asks = Asked { asking: Asking { approves_own: false, quota: Some(QUOTA) } };
            /// What one member has left to ask for.
            fn left(str id: &str) -> Headroom where asks = Asked { id: member() };
            /// Hold one member to a quota, or to none.
            fn set_quota(str id: &str, value quota: Option<Quota>) -> () where asks = Asked { id: member(), quota: Some(QUOTA) };
            /// Whether what one member asks for arrives without approval.
            fn approves_own(str id: &str, value may: bool) -> () where asks = Asked { id: member(), may: false };
            /// Approve or turn down one waiting request.
            fn decide(value request: i64, value approve: bool) -> () where asks = Asked { request: NO_REQUEST, approve: false };
            /// What one member may ask for, as taking their asking away would take it.
            fn may_ask(str id: &str) -> Holding where since = 4, asks = Asked { id: member() };
            /// Take one member's asking away, and say what was taken.
            fn hold_requests(str id: &str) -> Holding where asks = Asked { id: member() };
            /// Give one member back what was taken.
            fn release_requests(str id: &str, value holding: Holding) -> () where asks = Asked { id: member(), holding: Holding { taken: 0 } };
        }
        impl Addressing {
            /// Where the person who made one request already hears from the service.
            fn reachable(value request: i64) -> Vec<Address> where secret = &["/*/pushbullet/token", "/*/pushover/application", "/*/pushover/user"], asks = Asked { request: NO_REQUEST };
        }
        impl Noticing {
            /// Show exactly these notices, in this order.
            fn set_notices(slice notices: &[String] as String) -> () where asks = Asked { notices: vec![NAMED.to_owned()] };
        }
        impl Searching {
            /// One page of the titles of these kinds a term finds.
            fn search(str term: &str, slice kinds: &[Kind] as Kind, value page: u32) -> Page where asks = Asked { term: NAMED.to_owned(), kinds: vec![Kind::Movies], page: PAGE };
            /// What one title is, with its certification in a region.
            fn detail(value kind: Kind, str id: &str, str region: &str) -> Option<Detail> where asks = Asked { kind: Kind::Movies, id: NOBODY.to_owned(), region: REGION.to_owned() };
            /// Ask for a title on behalf of one member, or as the request service's owner.
            fn ask(opt_str member: Option<&str>, refer wish: &Wish as Wish) -> Asked where asks = Asked {
                member: Some(member()),
                wish: Wish {
                    id: NOBODY.to_owned(),
                    kind: Kind::Movies,
                    seasons: Vec::new(),
                },
            };
        }
        impl RoutingOut {
            /// The proxy it reaches hosts outside the machine through, the hosts that proxy
            /// carries it to, and the hosts it reaches without it.
            fn route_out() -> RouteOut where since = 3, asks = Asked {};
            /// Reach hosts outside the machine through this proxy, to the hosts it carries
            /// it to, and these hosts without it. With no proxy, every one of its own fetches
            /// from a host outside the machine is off, and each host reached without one stays
            /// reached.
            fn set_route_out(refer route: &RouteOut as RouteOut) -> () where since = 3, asks = Asked { route: routed() };
        }
    }
}

/// Where the conformance cases' gate reaches the media server.
const MEDIA_SERVER_AT: &str = "https://conformance-media-server:8920";

/// The path segment the conformance cases' gate answers the media server's route under.
const MEDIA_SERVER_PATH: &str = "media-server";

/// The media server's major the conformance cases' gate forwards to.
const MEDIA_SERVER_MAJOR: u32 = 10;

/// One route the conformance cases' gate admits to `target` at `address`, under `path`,
/// forwarding to `majors`.
fn gated(target: Target, path: &str, address: String, majors: Vec<u32>) -> Gated {
    Gated {
        target,
        path: path.to_owned(),
        address,
        majors,
        credential: Placeholder::Minted.written(),
        tokens: vec![TOKEN_HASH.to_owned()],
    }
}

crate::contract! {
    /// `request.gate`: the gate the request service reaches through.
    pub mod gate = "request.gate" @ 1 holds [
        crate::Held::kept("record", "Its record of refusals and forwarded removals"),
    ] {
        impl Gating {
            /// Admit every route in place of the ones it admits.
            fn admit(slice routes: &[Gated] as Gated) -> () where asks = Asked {
                routes: vec![
                    gated(
                        Target::Curator { media_type: Kind::Tv.media_type().to_owned() },
                        Kind::Tv.media_type(),
                        curator_address(),
                        Vec::new(),
                    ),
                    gated(
                        Target::MediaServer { pins: vec![CERTIFICATE_PIN.to_owned()] },
                        MEDIA_SERVER_PATH,
                        MEDIA_SERVER_AT.to_owned(),
                        vec![MEDIA_SERVER_MAJOR],
                    ),
                ],
            };
            /// Every route it admits, each credential by its SHA-256.
            fn admitted() -> Vec<Admitted> where asks = Asked {};
            /// Admit only these token hashes on one route, every credential left as it is.
            fn admit_tokens(str route: &str, slice tokens: &[String] as String) -> () where asks = Asked {
                route: Kind::Tv.media_type().to_owned(),
                tokens: vec![TOKEN_HASH.to_owned()],
            };
            /// Every refusal and forwarded removal recorded after one entry.
            fn record(value after: u64) -> GateRecord where asks = Asked { after: 0 };
            /// Every route nothing is forwarded on now because its media server runs a version
            /// the route does not support.
            fn held_back() -> Vec<HeldBack> where since = 1, asks = Asked {};
        }
    }
}
