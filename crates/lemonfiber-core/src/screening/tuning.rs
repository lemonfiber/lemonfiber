//! Live TV for one member: the channels their own account may watch, their guide, and a
//! channel's live stream opened for them on passes, renewed and closed.
//!
//! **Both questions are asked every time.** Which channels a member's own account may
//! watch is the media server's answer, read as that member and never as the adapter's
//! credential; whether the programme on one now is within their limits is read against
//! the server's own certificates. A channel opened is opened only where both allow it,
//! and each renewal asks both again, so a programme that moves outside a member's limits
//! stops being renewed.
//!
//! **A pass lapses with the programme it was admitted on.** It is good for
//! [`LIFETIME`] at most, and only until the programme on the channel then ends, so the
//! next programme is asked about before it is served; where a limit holds the member back
//! and that programme has no known end, for [`UNENDED`] alone.
//!
//! **A pass is issued only for bytes the guard asks about.** Each path the server
//! answers is held to the live-stream paths it declared, and a path none covers is given
//! no location and no pass.
//!
//! **A browser is given the transcoded playlist alone.** It is answered at the stack's
//! front door, on a pass sealing a session opened on the member's own account for that
//! browser, and only where a transcoding route names the live stream in its parameter,
//! which is the one place the pass service hands the guard that session. The session is
//! opened under a device id the core derives from the member, the browser and the live
//! stream, so closing it ends that session alone.

mod guide;

use crate::app::targets::Media;
use crate::app::{Ctx, Live};
use crate::error::codes::play::{
    NOT_A_DEVICE, NOT_ON_THEIR_SHELF, NOT_THEIR_STREAM, NO_LIVE_TV, PASSLESS, UNDECLARED, UNPLACED,
};
use crate::error::household::Obstacle;
use crate::error::Problem;
use crate::model::{ChannelsReport, TunedReport};
use crate::pass::{Key, Session, Watching, LIFETIME, NONCE_BYTES};
use crate::ports::service::{joined, Channel, Failure, Member};
use crate::rating::Limits;

pub(super) use guide::guide;

/// How long a pass is good for where a limit holds the member back and the programme it
/// was admitted on has no known end, in seconds.
pub(crate) const UNENDED: u64 = crate::instant::MINUTE;

use super::door::{self, Door};
use super::tuned::{self, Open};
use super::{a_device, browser, member, refused, server, unanswered};

/// The live TV channels `named` may watch, each with the programme on it now.
///
/// # Errors
///
/// A [`Problem`] where there is no server, the member is not in the household, or the
/// server does not answer.
pub(super) async fn channels(ctx: &Ctx, named: &str) -> Result<ChannelsReport, Box<Problem>> {
    let server = server(ctx).await?;
    let member = member(server.identity.as_ref(), named).await?;
    let channels = watchable(&server, &member).await?;
    Ok(ChannelsReport {
        member: member.name,
        id: member.id,
        channels,
        rehearsed: false,
    })
}

/// What asking about one live stream for `named` comes to: a channel opened on passes,
/// new passes for one the core opened, or one closed.
///
/// # Errors
///
/// A [`Problem`] where there is no server, the member is not in the household, the
/// channel is not one they may watch now, the live stream named is not one opened for
/// them, or the server does not answer.
pub(super) async fn tuned(ctx: &Ctx, named: &str, live: Live) -> Result<TunedReport, Box<Problem>> {
    let server = server(ctx).await?;
    let member = member(server.identity.as_ref(), named).await?;
    match live {
        Live::Open(channel) => opened(ctx, &server, &member, &channel).await,
        Live::OpenInBrowser { channel, device } => {
            browsed(ctx, &server, &member, &channel, &device).await
        }
        Live::Renew(stream) => {
            let open = theirs(ctx, &member, &stream)?;
            if open.browser.is_some() {
                return Ok(unlocated(
                    &open.channel,
                    &member,
                    Obstacle::new(PASSLESS, IN_A_BROWSER),
                ));
            }
            renewed(ctx, &server, &member, open).await
        }
        Live::Stop(stream) => {
            let open = theirs(ctx, &member, &stream)?;
            if !ctx.dry_run {
                tuned::closed(ctx, server.serve.as_ref(), |one| {
                    one.closes_by == open.closes_by
                })
                .await;
            }
            Ok(TunedReport {
                channel: open.channel,
                member: member.name,
                rehearsed: ctx.dry_run,
                ..TunedReport::default()
            })
        }
    }
}

/// The channels `member`'s own account may watch whose programme now is within their
/// limits; none where their account may not watch live TV or the server has none.
async fn watchable(server: &Media, member: &Member) -> Result<Vec<Channel>, Box<Problem>> {
    let channels = reachable(server, member).await?;
    Ok(admitted(&limits(server, member).await?, channels))
}

/// The channels `member`'s own account may watch; none where it may not watch live TV
/// or the server has none.
async fn reachable(server: &Media, member: &Member) -> Result<Vec<Channel>, Box<Problem>> {
    match server.serve.channels(&member.id).await {
        Ok(channels) => Ok(channels),
        Err(Failure::Unsupported { .. }) => Ok(Vec::new()),
        Err(_) => Err(unanswered()),
    }
}

/// What `member` may be offered, by the server's own certificates.
async fn limits(server: &Media, member: &Member) -> Result<Limits, Box<Problem>> {
    Limits::certified(server.identity.as_ref(), &member.access)
        .await
        .ok_or_else(unanswered)
}

/// Those of `channels` whose programme now is within `limits`.
fn admitted(limits: &Limits, channels: Vec<Channel>) -> Vec<Channel> {
    channels
        .into_iter()
        .filter(|channel| {
            limits.admits(
                channel
                    .now
                    .as_ref()
                    .and_then(|now| now.certificate.as_deref()),
            )
        })
        .collect()
}

/// A channel a member was admitted to now, and whether a limit holds them back.
struct Admitted {
    channel: Channel,
    restricted: bool,
}

impl Admitted {
    /// When a pass issued `now` lapses: [`LIFETIME`] on, or when the programme on the
    /// channel ends where that is sooner, and [`UNENDED`] on where a limit holds the
    /// member back and no end of that programme is known.
    fn lapsing(&self, now: u64) -> u64 {
        let longest = now.saturating_add(LIFETIME);
        let ends = self
            .channel
            .now
            .as_ref()
            .and_then(|programme| programme.ends)
            .map(crate::instant::Instant::seconds)
            .filter(|ends| *ends > now);
        match ends {
            Some(ends) => ends.min(longest),
            None if self.restricted => now.saturating_add(UNENDED),
            None => longest,
        }
    }
}

/// The channel `channel`, refused unless it is one `member` may watch now.
async fn allowed(server: &Media, member: &Member, channel: &str) -> Result<Admitted, Box<Problem>> {
    let reachable = reachable(server, member).await?;
    if reachable.is_empty() {
        return Err(no_live_tv());
    }
    let limits = limits(server, member).await?;
    admitted(&limits, reachable)
        .into_iter()
        .find(|one| one.id == channel)
        .map(|channel| Admitted {
            channel,
            restricted: limits.restricted(),
        })
        .ok_or_else(|| {
            refused(
                NOT_ON_THEIR_SHELF,
                "That channel is not one this member may watch now",
            )
        })
}

/// The live stream `member` holds that names `stream`.
fn theirs(ctx: &Ctx, member: &Member, stream: &str) -> Result<Open, Box<Problem>> {
    tuned::theirs(ctx, &member.id, stream).ok_or_else(|| {
        refused(
            NOT_THEIR_STREAM,
            "That live stream is not one opened for this member",
        )
    })
}

/// Open `channel`'s live stream for `member`, and answer where it is served.
async fn opened(
    ctx: &Ctx,
    server: &Media,
    member: &Member,
    channel: &str,
) -> Result<TunedReport, Box<Problem>> {
    let admitted = allowed(server, member, channel).await?;
    let unlocated = |why| unlocated(channel, member, why);
    let ready = match ready(ctx, server).await {
        Ok(ready) => ready,
        Err(why) => return Ok(unlocated(why)),
    };
    if ctx.dry_run {
        return Ok(rehearsed(channel, member, ready));
    }
    let opened = match server.serve.tune(&member.id, channel).await {
        Ok(Some(opened)) => opened,
        Ok(None) | Err(Failure::Unsupported { .. }) => return Err(no_live_tv()),
        Err(_) => return Err(unanswered()),
    };
    let issued = admitted.lapsing(ctx.seconds());
    let open = Open {
        member: member.id.clone(),
        channel: channel.to_owned(),
        closes_by: opened.closes_by,
        direct: covered(&ready.watching, &opened.direct),
        transcoded: covered(&ready.watching, &opened.transcoded),
        streams: Vec::new(),
        issued,
        lapses: issued,
        browser: None,
    };
    let streams: Vec<String> = [&open.direct, &open.transcoded]
        .into_iter()
        .flatten()
        .filter_map(|path| named(&ready.watching, path))
        .collect();
    if streams.is_empty() {
        let _ = server.serve.untune(&open.closes_by).await;
        return Ok(unlocated(Obstacle::new(UNPLACED, UNCOVERED)));
    }
    let open = Open { streams, ..open };
    let report = located(&ready, member, &open, issued);
    tuned::kept(ctx, open);
    Ok(report)
}

/// Open `channel`'s live stream for `member`'s browser `device`, and answer where its
/// transcoded playlist is served at the stack's front door, on a pass sealing a session
/// opened on their own account for that browser.
async fn browsed(
    ctx: &Ctx,
    server: &Media,
    member: &Member,
    channel: &str,
    device: &str,
) -> Result<TunedReport, Box<Problem>> {
    if !a_device(device) {
        return Err(refused(NOT_A_DEVICE, "That is not a device id"));
    }
    let admitted = allowed(server, member, channel).await?;
    let unlocated = |why| unlocated(channel, member, why);
    let ready = match browsing(ctx, server).await {
        Ok(ready) => ready,
        Err(why) => return Ok(unlocated(why)),
    };
    if ctx.dry_run {
        return Ok(TunedReport {
            channel: channel.to_owned(),
            member: member.name.clone(),
            rehearsed: true,
            ..TunedReport::default()
        });
    }
    let opened = match server.serve.tune(&member.id, channel).await {
        Ok(Some(opened)) => opened,
        Ok(None) | Err(Failure::Unsupported { .. }) => return Err(no_live_tv()),
        Err(_) => return Err(unanswered()),
    };
    let Some(stream) = transcoding(&ready.watching, &opened.transcoded) else {
        let _ = server.serve.untune(&opened.closes_by).await;
        return Ok(unlocated(Obstacle::new(UNPLACED, UNTRANSCODED)));
    };
    let signed_in_as = session_device(&member.id, device, &stream);
    let token = match browser::opened(server, member, &signed_in_as).await {
        Ok(token) => token,
        Err(problem) => {
            let _ = server.serve.untune(&opened.closes_by).await;
            return Err(problem);
        }
    };
    let lapses = admitted.lapsing(ctx.seconds());
    let open = Open {
        member: member.id.clone(),
        channel: channel.to_owned(),
        closes_by: opened.closes_by,
        direct: None,
        transcoded: Some(opened.transcoded),
        streams: vec![stream.clone()],
        issued: lapses,
        lapses,
        browser: Some(signed_in_as),
    };
    tuned::kept(ctx, open.clone());
    let session = Session {
        member: member.id.clone(),
        token,
    };
    let located = ready
        .key
        .seal_live(&stream, &session, ready.nonce, lapses)
        .and_then(|pass| {
            let path = open.transcoded.as_deref()?;
            joined(&ready.base, &door::passed(path, &pass))
        });
    let Some(transcoded) = located else {
        tuned::closed(ctx, server.serve.as_ref(), |one| {
            one.closes_by == open.closes_by
        })
        .await;
        return Ok(unlocated(Obstacle::new(PASSLESS, browser::UNSEALED)));
    };
    Ok(TunedReport {
        channel: open.channel,
        member: member.name.clone(),
        stream: Some(stream),
        transcoded: Some(transcoded),
        lapses: Some(lapses),
        ..TunedReport::default()
    })
}

/// The passes the live stream `open` the core opened for `member` was answered with,
/// held good as long again as a pass issued now is, where the channel is still one they
/// may watch now.
async fn renewed(
    ctx: &Ctx,
    server: &Media,
    member: &Member,
    open: Open,
) -> Result<TunedReport, Box<Problem>> {
    let admitted = allowed(server, member, &open.channel).await?;
    let ready = match ready(ctx, server).await {
        Ok(ready) => ready,
        Err(why) => return Ok(unlocated(&open.channel, member, why)),
    };
    if ctx.dry_run {
        return Ok(rehearsed(&open.channel, member, ready));
    }
    let lapses = admitted.lapsing(ctx.seconds());
    let passes: Vec<String> = [&open.direct, &open.transcoded]
        .into_iter()
        .flatten()
        .filter_map(|path| passed(&ready, member, &open, path))
        .collect();
    if !crate::app::project::passing::renewed(ctx, &passes, &member.id, lapses) {
        return Ok(unlocated(
            &open.channel,
            member,
            Obstacle::new(PASSLESS, UNRENEWED),
        ));
    }
    tuned::renewed(ctx, &open.closes_by, lapses);
    Ok(located(&ready, member, &open, lapses))
}

/// How many bytes of the digest a browser's live session's device id is written from.
const SESSION_DEVICE_BYTES: usize = 16;

/// The device id a session for `member`'s browser `device` on the live stream `stream` is
/// opened under: 32 lower-case hex digits of SHA-256 over the three, each with its length
/// in front. Signing it out ends only the session the core opened for that live stream,
/// never one another member holds on a device id they named.
fn session_device(member: &str, device: &str, stream: &str) -> String {
    let mut bound = Vec::new();
    for field in [member, device, stream] {
        bound.extend_from_slice(&(field.len() as u64).to_be_bytes());
        bound.extend_from_slice(field.as_bytes());
    }
    let digest = ring::digest::digest(&ring::digest::SHA256, &bound);
    crate::secret::render(
        digest
            .as_ref()
            .get(..SESSION_DEVICE_BYTES)
            .unwrap_or_default(),
    )
}

/// Everything a live stream's location is built from.
struct Ready {
    /// The guarded door's address.
    base: String,
    /// SHA-256 over the certificate the door presents.
    fingerprint: String,
    /// The key passes are issued with.
    key: Key,
    /// The live-stream paths the media server declared, compiled.
    watching: Watching,
}

/// Everything a live stream's location is built from, or why nothing can be located.
async fn ready(ctx: &Ctx, server: &Media) -> Result<Ready, Obstacle> {
    let (base, fingerprint) = match door::standing(ctx, server.serve.as_ref()).await {
        Door::At {
            base, fingerprint, ..
        } => (base, fingerprint),
        Door::Unknown(why) => return Err(why),
    };
    Ok(Ready {
        base,
        fingerprint,
        key: crate::app::project::passing::key(ctx).ok_or((PASSLESS, KEYLESS))?,
        watching: watching(server).await?,
    })
}

/// Everything a live stream's location in a browser is built from.
struct Browsing {
    /// The stack's front door's address for a browser.
    base: String,
    /// The key passes are sealed with.
    key: Key,
    /// The live-stream paths the media server declared, compiled.
    watching: Watching,
    /// The nonce the pass is sealed behind.
    nonce: [u8; NONCE_BYTES],
}

/// Everything a live stream's location in a browser is built from, or why nothing can be
/// located.
async fn browsing(ctx: &Ctx, server: &Media) -> Result<Browsing, Obstacle> {
    Ok(Browsing {
        base: door::for_a_browser(ctx)?,
        key: crate::app::project::passing::key(ctx).ok_or((PASSLESS, KEYLESS))?,
        watching: watching(server).await?,
        nonce: browser::nonce(ctx).ok_or((PASSLESS, browser::UNSEALED))?,
    })
}

/// The live-stream paths `server` declared, compiled, or why they are not held.
async fn watching(server: &Media) -> Result<Watching, Obstacle> {
    let declared = door::declared(server.serve.as_ref()).await?;
    Watching::of(&crate::pass::told(&declared))
        .ok()
        .ok_or((UNDECLARED, UNCOMPILED))
        .map_err(Obstacle::from)
}

/// `path`, where a live-stream path covers it and names a live stream in it.
fn covered(watching: &Watching, path: &str) -> Option<String> {
    named(watching, path).map(|_| path.to_owned())
}

/// The live stream a transcoding route covering `path` names in its parameter.
fn transcoding(watching: &Watching, path: &str) -> Option<String> {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    watching.transcoding(path, query)
}

/// The live stream the first live-stream path covering `path` names in it.
fn named(watching: &Watching, path: &str) -> Option<String> {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    watching.stream(path, query)
}

/// The pass `member` holds for the live stream `path` of `open` names: the same one
/// every time, written to lapse when `open`'s passes were first issued to.
fn passed(ready: &Ready, member: &Member, open: &Open, path: &str) -> Option<String> {
    Some(
        ready
            .key
            .issued(&named(&ready.watching, path)?, &member.id, open.issued),
    )
}

/// Where each of `open`'s paths is served at the door, each carrying `member`'s pass for
/// the live stream it names, which lapses at `lapses`.
fn located(ready: &Ready, member: &Member, open: &Open, lapses: u64) -> TunedReport {
    let at = |path: &Option<String>| {
        let path = path.as_deref()?;
        let pass = passed(ready, member, open, path)?;
        joined(&ready.base, &door::passed(path, &pass))
    };
    TunedReport {
        channel: open.channel.clone(),
        member: member.name.clone(),
        stream: open.streams.first().cloned(),
        direct: at(&open.direct),
        transcoded: at(&open.transcoded),
        fingerprint: Some(ready.fingerprint.clone()),
        lapses: Some(lapses),
        unlocated: None,
        rehearsed: false,
    }
}

/// What opening or renewing `channel` for `member` would come to at the door `ready`
/// holds, with nothing opened and no pass issued.
fn rehearsed(channel: &str, member: &Member, ready: Ready) -> TunedReport {
    TunedReport {
        channel: channel.to_owned(),
        member: member.name.clone(),
        fingerprint: Some(ready.fingerprint),
        rehearsed: true,
        ..TunedReport::default()
    }
}

/// Nothing located for `channel`, and `why`.
fn unlocated(channel: &str, member: &Member, why: Obstacle) -> TunedReport {
    TunedReport {
        channel: channel.to_owned(),
        member: member.name.clone(),
        unlocated: Some(why),
        ..TunedReport::default()
    }
}

/// The refusal for a member with no live TV.
fn no_live_tv() -> Box<Problem> {
    refused(NO_LIVE_TV, "There is no live TV for this member")
}

/// Said where the pass service has no key to issue passes with.
const KEYLESS: &str = "The pass service has no key yet, so no pass can be issued for a live \
                       stream. It is made when the stack starts with a guard in front of the \
                       media server.";

/// Said where the media server's live-stream paths do not compile.
const UNCOMPILED: &str = "The media server declared live-stream paths the core cannot hold a \
                          request to, so no pass is issued for a live stream.";

/// Said where no live-stream path covers a path the media server answered.
const UNCOVERED: &str = "The media server answered paths for the live stream that none of the \
                         live-stream paths it declared covers, so the guard would not ask about \
                         them and no pass is issued. The live stream was closed.";

/// Said where the transcoded playlist the media server answered is on no transcoding
/// route naming the live stream in its parameter.
const UNTRANSCODED: &str = "The media server answered a transcoded playlist on no transcoding \
                            route it declared naming the live stream in its parameter, so the \
                            guard would not hand a browser's session on and nothing plays in a \
                            browser. The live stream was closed.";

/// Said where a live stream opened for a browser is asked to be renewed.
const IN_A_BROWSER: &str = "A live stream opened for a browser is held until its pass lapses \
                            and is not renewed. Ask for the channel again to go on watching it.";

/// Said where the pass service could not be told a renewal.
const UNRENEWED: &str = "The pass service could not be told the passes are held for longer, \
                         so they lapse when they were issued to. Check the project directory \
                         can be written.";

#[cfg(test)]
mod tests;
