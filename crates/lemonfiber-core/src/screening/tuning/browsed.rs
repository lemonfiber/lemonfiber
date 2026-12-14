//! A channel opened for a member's browser: the transcoded playlist alone, at the stack's
//! front door, on a pass sealing a session opened for that browser under a device id the
//! core derives, and that pass renewed by the name the pass service knows it by.

use crate::app::targets::Media;
use crate::app::Ctx;
use crate::error::codes::play::{NOT_A_DEVICE, PASSLESS, UNPLACED};
use crate::error::household::Obstacle;
use crate::error::Problem;
use crate::model::TunedReport;
use crate::pass::{renewed_as, Key, Session, Watching, NONCE_BYTES};
use crate::ports::service::{joined, Failure, Member};

use super::super::door;
use super::super::tuned::{self, Browsed, Open};
use super::super::{a_device, browser, refused, signed_in, signed_in_as};
use super::{allowed, failed, no_live_tv, unlocated, watching, KEYLESS, UNRENEWED};

/// Open `channel`'s live stream for `member`'s browser `device`, and answer where its
/// transcoded playlist is served at the stack's front door, on a pass sealing a session
/// opened on their own account for that browser.
pub(super) async fn browsed(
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
        Err(failure) => return Err(failed(&failure)),
    };
    let Some(stream) = transcoding(&ready.watching, &opened.transcoded) else {
        let _ = server.serve.untune(&opened.closes_by).await;
        return Ok(unlocated(Obstacle::new(UNPLACED, UNTRANSCODED)));
    };
    let browsed = Browsed {
        signed_in_as: signed_in_as(&[&member.id, device, &stream]),
        renewed_as: None,
    };
    let token = match signed_in(server, member, &browsed.signed_in_as).await {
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
        browser: Some(browsed),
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
            Some((
                joined(&ready.base, &door::passed(path, &pass))?,
                renewed_as(&pass)?,
            ))
        });
    let Some((transcoded, renewal)) = located else {
        tuned::closed(ctx, server.serve.as_ref(), &|one| {
            one.closes_by == open.closes_by
        })
        .await;
        return Ok(unlocated(Obstacle::new(UNPLACED, UNPLACEABLE)));
    };
    tuned::answered(ctx, &open.closes_by, &renewal);
    Ok(TunedReport {
        channel: open.channel,
        member: member.name.clone(),
        stream: Some(stream),
        transcoded: Some(transcoded),
        lapses: Some(lapses),
        ..TunedReport::default()
    })
}

/// The pass the live stream `open`, opened for `member`'s browser as `browsed` keeps,
/// was answered with, held good as long again as a pass issued now is, where the channel
/// is still one they may watch now; the browser plays on at the location it was answered.
pub(super) async fn renewed(
    ctx: &Ctx,
    server: &Media,
    member: &Member,
    open: Open,
    browsed: Browsed,
) -> Result<TunedReport, Box<Problem>> {
    let admitted = allowed(server, member, &open.channel).await?;
    let unlocated = |why| unlocated(&open.channel, member, why);
    if let Err(why) = door::for_a_browser(ctx) {
        return Ok(unlocated(why));
    }
    let Some(renewal) = browsed.renewed_as else {
        return Ok(unlocated(Obstacle::new(PASSLESS, UNANSWERED)));
    };
    if ctx.dry_run {
        return Ok(TunedReport {
            channel: open.channel,
            member: member.name.clone(),
            rehearsed: true,
            ..TunedReport::default()
        });
    }
    let lapses = admitted.lapsing(ctx.seconds());
    if !crate::app::project::passing::held(ctx, &[renewal], &member.id, lapses) {
        return Ok(unlocated(Obstacle::new(PASSLESS, UNRENEWED)));
    }
    tuned::renewed(ctx, &open.closes_by, lapses);
    Ok(TunedReport {
        channel: open.channel,
        member: member.name.clone(),
        stream: open.streams.into_iter().next(),
        lapses: Some(lapses),
        ..TunedReport::default()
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

/// The live stream a transcoding route covering `path` names in its parameter.
fn transcoding(watching: &Watching, path: &str) -> Option<String> {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    watching.transcoding(path, query)
}

/// Said where the transcoded playlist the media server answered is on no transcoding
/// route naming the live stream in its parameter.
const UNTRANSCODED: &str = "The media server answered a transcoded playlist on no transcoding \
                            route it declared naming the live stream in its parameter, so the \
                            guard would not hand a browser's session on and nothing plays in a \
                            browser. The live stream was closed.";

/// Said where the transcoded playlist could not be placed at the front door with its pass.
const UNPLACEABLE: &str = "The transcoded playlist the media server answered could not be \
                           placed at the stack's front door with its pass, so nothing plays in \
                           a browser. The live stream was closed and its session ended.";

/// Said where a live stream opened for a browser is asked to be renewed before any pass
/// was answered for it.
const UNANSWERED: &str = "No pass was answered for this live stream yet, so there is none to \
                          renew. Ask for the channel again to watch it.";
