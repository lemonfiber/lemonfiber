//! What a member plays: the grant their client plays on, what a title is, how far through
//! it they got, and the progress a player reports back.
//!
//! **Every answer is the media server's, about the member's own account.** It applies
//! their library access and age limit before it answers, so nothing here filters, and a
//! title outside their limits is answered as absent — the same answer a title the
//! household does not hold gets, so the one cannot be told from the other.
//!
//! **Every location is the core's.** Each title is located at the guarded front door
//! with the fingerprint the door presents, so a client is handed a whole address it can
//! pin and never builds one.

mod browser;
pub mod door;
pub mod grants;
pub mod guarded;
mod tuned;
mod tuning;

use crate::app::targets::{media, Media};
use crate::app::{Ctx, Outcome, Viewing, Whom};
use crate::error::codes::play::{
    NOBODY_NAMED, NOTHING_TO_PLAY_FROM, NOT_AN_ITEM, NOT_A_DEVICE, NOT_IN_THE_HOUSEHOLD,
    NOT_ON_THEIR_SHELF, NOT_THEIR_PASS, NOT_THEIR_STREAM, NO_LIVE_TV, NO_SUCH_PICTURE,
    SERVER_SILENT, SIGNS_NO_DEVICE_IN,
};
use crate::error::{Code, Diagnose as _, Problem, Remedy, State};
use crate::model::{GrantReport, Octets, PartWayReport, TitleReport, WatchedReport};
use crate::ports::service::{Household, HowFar, Image, Member, Picture, PICTURE_MOST};

use door::{placed, progressed};

/// Every refusal a member's viewing answers with, which a client names by its code.
pub const REFUSALS: [Code; 12] = [
    NOT_AN_ITEM,
    NOT_ON_THEIR_SHELF,
    NOT_A_DEVICE,
    NOTHING_TO_PLAY_FROM,
    SERVER_SILENT,
    NOBODY_NAMED,
    NOT_IN_THE_HOUSEHOLD,
    SIGNS_NO_DEVICE_IN,
    NO_SUCH_PICTURE,
    NO_LIVE_TV,
    NOT_THEIR_STREAM,
    NOT_THEIR_PASS,
];

/// How many titles a member's part-way list answers with.
pub const A_FEW: u32 = 24;

/// The raster images a picture is passed on as, which carry nothing a browser runs.
pub const RASTER: [Raster; 5] = [
    Raster {
        media_type: "image/jpeg",
        opens: |bytes| bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
    },
    Raster {
        media_type: "image/png",
        opens: |bytes| bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
    },
    Raster {
        media_type: "image/webp",
        opens: |bytes| bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
    },
    Raster {
        media_type: "image/gif",
        opens: |bytes| bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
    },
    Raster {
        media_type: "image/avif",
        opens: |bytes| {
            bytes.get(4..8) == Some(b"ftyp") && matches!(bytes.get(8..12), Some(b"avif" | b"avis"))
        },
    },
];

/// One raster image a picture may be passed on as.
#[derive(Debug, Clone, Copy)]
pub struct Raster {
    /// Its media type.
    pub media_type: &'static str,
    /// Whether bytes open as one.
    pub opens: fn(&[u8]) -> bool,
}

/// The picture as the core passes it on, where it is answered as a raster image, its
/// bytes open as that image does, and it is at most [`PICTURE_MOST`] bytes.
pub(crate) fn passed_on(image: Image) -> Option<Octets> {
    let declared = image
        .media_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim();
    let raster = RASTER
        .into_iter()
        .find(|raster| raster.media_type.eq_ignore_ascii_case(declared))?;
    (image.bytes.len() <= PICTURE_MOST && (raster.opens)(&image.bytes)).then_some(Octets {
        media_type: raster.media_type,
        bytes: image.bytes,
    })
}

/// What one of a member's viewing requests comes to.
///
/// # Errors
///
/// The [`Problem`] the request is refused with.
pub(crate) async fn viewed(ctx: &Ctx, viewing: Viewing) -> Result<Outcome, Box<Problem>> {
    match viewing {
        Viewing::Title { member, id } => title(ctx, &member, &id).await.map(Outcome::Title),
        Viewing::PartWay { member, most } => {
            part_way(ctx, &member, most).await.map(Outcome::PartWay)
        }
        Viewing::Grant { member, device } => {
            granted(ctx, &member, &device).await.map(Outcome::Granted)
        }
        Viewing::Watched {
            member,
            id,
            how_far,
        } => watched(ctx, &member, &id, how_far)
            .await
            .map(Outcome::Watched),
        Viewing::Channels { member } => tuning::channels(ctx, &member).await.map(Outcome::Channels),
        Viewing::Guide { member } => tuning::guide(ctx, &member).await.map(Outcome::Guide),
        Viewing::Tune { member, live } => {
            tuning::tuned(ctx, &member, live).await.map(Outcome::Tuned)
        }
        Viewing::Play { member, id, from } => browser::played(ctx, &member, &id, from)
            .await
            .map(Outcome::Play),
    }
}

/// What one title is, as the member it was asked for may see it.
///
/// # Errors
///
/// A [`Problem`] where the id names nothing the server could hold, where the title is
/// not on the member's shelf, and where there is no server or it does not answer.
async fn title(ctx: &Ctx, whose: &Whom, id: &str) -> Result<TitleReport, Box<Problem>> {
    if !an_item(id) {
        return Err(not_an_item());
    }
    let server = server(ctx).await?;
    let member = match whose {
        Whom::Named(named) => Some(member(server.identity.as_ref(), named).await?),
        Whom::Defaults => None,
    };
    let title = server
        .serve
        .title(member.as_ref().map(|member| member.id.as_str()), id)
        .await
        .map_err(|_| unanswered())?
        .ok_or_else(|| refused(NOT_ON_THEIR_SHELF, "That title is not on this shelf"))?;
    let door = door::standing(ctx, server.serve.as_ref()).await;
    let (member, id) = member.map_or_else(Default::default, |member| (member.name, member.id));
    Ok(TitleReport {
        member,
        id,
        title: Some(placed(title, &door, ctx.seams.random.as_ref())),
        rehearsed: false,
    })
}

/// One of a title's pictures, as the member it was asked for may see it.
///
/// # Errors
///
/// A [`Problem`] where the id names nothing the server could hold, where the title is
/// not on the member's shelf or has no such picture, where what the server answered is
/// not a raster image of at most [`PICTURE_MOST`] bytes, and where there is no server or
/// it does not answer.
pub(crate) async fn picture(
    ctx: &Ctx,
    whose: &Whom,
    id: &str,
    which: Picture,
) -> Result<Octets, Box<Problem>> {
    if !an_item(id) {
        return Err(not_an_item());
    }
    let server = server(ctx).await?;
    let member = match whose {
        Whom::Named(named) => Some(member(server.identity.as_ref(), named).await?),
        Whom::Defaults => None,
    };
    server
        .serve
        .picture(member.as_ref().map(|member| member.id.as_str()), id, which)
        .await
        .map_err(|_| unanswered())?
        .and_then(passed_on)
        .ok_or_else(|| refused(NO_SUCH_PICTURE, "That title has no such picture"))
}

/// What one member was part-way through, most recent first.
///
/// # Errors
///
/// A [`Problem`] where nobody is named, where there is no server, and where the member
/// is not in the household. A server that will not say is answered as unread.
async fn part_way(ctx: &Ctx, whose: &Whom, most: u32) -> Result<PartWayReport, Box<Problem>> {
    let Whom::Named(named) = whose else {
        return Err(nobody());
    };
    let server = server(ctx).await?;
    let member = member(server.identity.as_ref(), named).await?;
    let Ok(part_way) = server.serve.part_way(&member.id, most).await else {
        return Ok(PartWayReport {
            member: member.name,
            id: member.id,
            findings: vec![crate::error::household::Obstacle::new(
                SERVER_SILENT,
                UNREAD,
            )],
            ..PartWayReport::default()
        });
    };
    let door = door::standing(ctx, server.serve.as_ref()).await;
    Ok(PartWayReport {
        member: member.name,
        id: member.id,
        part_way: part_way
            .into_iter()
            .map(|one| progressed(one, &door, ctx.seams.random.as_ref()))
            .collect(),
        available: true,
        findings: Vec::new(),
        rehearsed: false,
    })
}

/// Open a session on `member`'s own account for one of their devices, under a device id
/// the core derives from the member and that device, and answer the token it plays with.
///
/// The token is answered once and nothing keeps it: the core records only the day the
/// member's client last spoke, which is what bounds the grant.
///
/// # Errors
///
/// A [`Problem`] where the device is not named by a device id, there is no server, the
/// member is not in the household, the server signs no device in by code, or it does
/// not answer.
async fn granted(ctx: &Ctx, named: &str, device: &str) -> Result<GrantReport, Box<Problem>> {
    if !a_device(device) {
        return Err(refused(NOT_A_DEVICE, "That is not a device id"));
    }
    let server = server(ctx).await?;
    let member = member(server.identity.as_ref(), named).await?;
    let lasts_until = grants::until(ctx.today())
        .map(grants::written)
        .unwrap_or_default();
    if ctx.dry_run {
        return Ok(GrantReport {
            member: member.name,
            lasts_until,
            rehearsed: true,
            ..GrantReport::default()
        });
    }
    let token = signed_in(&server, &member, &signed_in_as(&[&member.id, device])).await?;
    grants::renewed(ctx, &member.id);
    Ok(GrantReport {
        member: member.name,
        granted: true,
        token: Some(token),
        lasts_until,
        rehearsed: false,
    })
}

/// A new session on `member`'s own account under the device id `signed_in_as`, and its
/// token.
async fn signed_in(
    server: &Media,
    member: &Member,
    signed_in_as: &str,
) -> Result<String, Box<Problem>> {
    server
        .serve
        .signed_in(&member.id, signed_in_as)
        .await
        .map_err(|_| unanswered())?
        .ok_or_else(|| {
            refused(
                SIGNS_NO_DEVICE_IN,
                "The media server signs no device in by code",
            )
        })
}

/// How many bytes of the digest a device id the core signs a session in under is
/// written from.
const SIGNED_IN_AS_BYTES: usize = 16;

/// The device id the core signs a session in under for what `bound` names, the member
/// first: 32 lower-case hex digits of SHA-256 over each, with its length in front.
///
/// The media server signs a device out by its id alone, across every account, so a
/// session is never opened under an id a caller named: signing it out then ends only the
/// session the core opened for that member, never one somebody else holds under an id
/// they chose.
fn signed_in_as(bound: &[&str]) -> String {
    let mut written = Vec::new();
    for field in bound {
        written.extend_from_slice(&(field.len() as u64).to_be_bytes());
        written.extend_from_slice(field.as_bytes());
    }
    let digest = ring::digest::digest(&ring::digest::SHA256, &written);
    crate::secret::render(
        digest
            .as_ref()
            .get(..SIGNED_IN_AS_BYTES)
            .unwrap_or_default(),
    )
}

/// Record how far through one title `member` is, as their own progress.
///
/// # Errors
///
/// A [`Problem`] where the id names nothing the server could hold, there is no server,
/// the member is not in the household, or the server does not answer.
async fn watched(
    ctx: &Ctx,
    named: &str,
    id: &str,
    how_far: HowFar,
) -> Result<WatchedReport, Box<Problem>> {
    if !an_item(id) {
        return Err(not_an_item());
    }
    let server = server(ctx).await?;
    let member = member(server.identity.as_ref(), named).await?;
    if !ctx.dry_run {
        server
            .serve
            .progressed(&member.id, id, &how_far)
            .await
            .map_err(|_| unanswered())?;
    }
    Ok(WatchedReport {
        id: id.to_owned(),
        position: how_far.position,
        ended: how_far.ended,
        rehearsed: ctx.dry_run,
    })
}

/// The grant to play of a member whose client spoke, and until when it holds.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct Renewed {
    /// The member, by the id their session or key names.
    pub member: String,
    /// The last day the grant holds unless their client speaks again, as `YYYY-MM-DD`.
    pub lasts_until: String,
    /// Whether this was a rehearsal, which renews nothing.
    pub rehearsed: bool,
}

/// Renew the grant of a member whose client just spoke to the core.
pub(crate) fn spoke(ctx: &Ctx, member: &str) -> Renewed {
    let renewed = if ctx.dry_run {
        ctx.today()
    } else {
        grants::renewed(ctx, member)
    };
    Renewed {
        member: member.to_owned(),
        lasts_until: grants::until(renewed)
            .map(grants::written)
            .unwrap_or_default(),
        rehearsed: ctx.dry_run,
    }
}

/// Sign out the devices that played on grants that ran out.
///
/// Quietly nothing where there is no server to ask: the next run that can reach one
/// does it.
pub(crate) async fn lapsed(ctx: &Ctx) {
    if ctx.dry_run {
        return;
    }
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        return;
    };
    if let Some(server) = media(ctx, &manifest).await {
        grants::ended(ctx, &server).await;
    }
}

/// Close every live stream opened for `member`, sign out every device a grant or a
/// browser's pass opened a session on their account for, and forget every pass of theirs
/// that was renewed, as they leave the household.
///
/// Asked before their account goes, while the media server can still say which sessions
/// are theirs. Quietly nothing where there is no server to ask.
pub(crate) async fn leaving(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest, member: &str) {
    if let Some(server) = media(ctx, manifest).await {
        tuned::closed(ctx, server.serve.as_ref(), &|one| one.member == member).await;
        grants::signed_out(&server, member).await;
    }
    crate::app::project::passing::unrenewed(ctx, member);
}

/// The origin a browser plays a title from, as a content security policy names it:
/// its scheme, host and port alone.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(transparent)]
#[schemars(rename = "PlayOrigin")]
pub struct Origin(String);

impl Origin {
    /// The origin `address` is served from, where it is an `http` or `https` address
    /// whose host is an IP address or a name of letters, digits, hyphens and dots alone.
    #[must_use]
    pub fn of(address: &str) -> Option<Self> {
        let url = url::Url::parse(address).ok()?;
        if !matches!(url.scheme(), "http" | "https") {
            return None;
        }
        let plain = match url.host()? {
            url::Host::Domain(name) => name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'.'),
            url::Host::Ipv4(_) | url::Host::Ipv6(_) => true,
        };
        plain.then(|| Self(url.origin().ascii_serialization()))
    }

    /// The origin as a policy names it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The origin of the stack's front door a browser plays a title from, where the core
/// knows one.
pub(crate) fn plays_from(ctx: &Ctx) -> Option<Origin> {
    door::for_a_browser(ctx)
        .ok()
        .as_deref()
        .and_then(Origin::of)
}

/// How often a serving process closes the live streams whose passes lapsed unrenewed.
pub const UNTUNED_EVERY: std::time::Duration = std::time::Duration::from_secs(60);

/// How many live streams whose passes lapsed unrenewed were closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct Untuned {
    /// How many were closed.
    pub closed: usize,
}

/// Close every live stream whose pass lapsed unrenewed.
pub(crate) async fn untuned(ctx: &Ctx) -> Untuned {
    Untuned {
        closed: tuned::lapsed(ctx).await,
    }
}

/// Whether `id` is shaped like an item the media server files: thirty-two hex digits,
/// with or without the four dashes.
///
/// Held to that before it goes anywhere near a path, so a caller cannot reach another
/// endpoint by naming one.
#[must_use]
pub fn an_item(id: &str) -> bool {
    let digits: Vec<char> = id.chars().filter(|letter| *letter != '-').collect();
    let dashed = id.len() == 36
        && id
            .char_indices()
            .all(|(at, letter)| (letter == '-') == matches!(at, 8 | 13 | 18 | 23));
    (id.len() == 32 || dashed) && digits.len() == 32 && digits.iter().all(char::is_ascii_hexdigit)
}

/// Whether `device` is shaped like the id a player keeps for the device it plays on:
/// eight to sixty-four letters, digits and dashes.
///
/// Held to that before it goes anywhere near the media server, where it is written
/// between quotes it must not be able to close.
#[must_use]
pub fn a_device(device: &str) -> bool {
    (DEVICE_SHORTEST..=DEVICE_LONGEST).contains(&device.len())
        && device
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '-')
}

/// The fewest characters a device id has.
const DEVICE_SHORTEST: usize = 8;

/// The most characters a device id has.
const DEVICE_LONGEST: usize = 64;

/// The stack's media server, signed in as its administrator.
async fn server(ctx: &Ctx) -> Result<Media, Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;
    media(ctx, &manifest).await.ok_or_else(|| {
        refused(
            NOTHING_TO_PLAY_FROM,
            "There is no media server to play from",
        )
    })
}

/// The member a name or an id means.
async fn member(server: &dyn Household, named: &str) -> Result<Member, Box<Problem>> {
    if named.trim().is_empty() {
        return Err(nobody());
    }
    let accounts = server.household().await.map_err(|_| unanswered())?;
    crate::app::held::account(&accounts, named)
        .cloned()
        .ok_or_else(|| {
            refused(
                NOT_IN_THE_HOUSEHOLD,
                "Nobody in this household is known by that",
            )
        })
}

/// Said where what was part-way through could not be read.
const UNREAD: &str = "The media server would not say what was part-way through, so it is \
                      reported as unread rather than as nothing.";

/// A refusal under `code`, with the registry's meaning and remedy.
fn refused(code: crate::error::Code, summary: &str) -> Box<Problem> {
    let declared = code.declaration();
    Box::new(
        Problem::new(
            code,
            summary,
            declared.map_or("", |declared| declared.meaning()),
            Remedy::new(declared.map_or("", |declared| declared.remedy())),
        )
        .in_state(State::Guided),
    )
}

/// The refusal for an id that names nothing the server could hold.
fn not_an_item() -> Box<Problem> {
    refused(NOT_AN_ITEM, "That is not a title the household could hold")
}

/// The refusal for nobody named.
fn nobody() -> Box<Problem> {
    refused(NOBODY_NAMED, "Nobody was named")
}

/// The refusal for a server that did not answer.
fn unanswered() -> Box<Problem> {
    refused(SERVER_SILENT, "The media server did not answer")
}

#[cfg(test)]
mod tests;
