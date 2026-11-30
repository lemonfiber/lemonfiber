//! A channel opened for a member's browser: the transcoded playlist alone, at the stack's
//! front door, on a pass sealing a session opened for that browser under a device id the
//! core derives.

use crate::app::targets::Media;
use crate::app::Ctx;
use crate::error::codes::play::{NOT_A_DEVICE, PASSLESS, UNPLACED};
use crate::error::household::Obstacle;
use crate::error::Problem;
use crate::model::TunedReport;
use crate::pass::{Key, Session, Watching, NONCE_BYTES};
use crate::ports::service::{joined, Failure, Member};

use super::super::door;
use super::super::tuned::{self, Open};
use super::super::{a_device, browser, refused};
use super::{allowed, no_live_tv, unanswered, unlocated, watching, KEYLESS};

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
        tuned::closed(ctx, server.serve.as_ref(), &|one| {
            one.closes_by == open.closes_by
        })
        .await;
        return Ok(unlocated(Obstacle::new(UNPLACED, UNPLACEABLE)));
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

/// How many bytes of the digest a browser's live session's device id is written from.
const SESSION_DEVICE_BYTES: usize = 16;

/// The device id a session for `member`'s browser `device` on the live stream `stream` is
/// opened under: 32 lower-case hex digits of SHA-256 over the three, each with its length
/// in front. Signing it out ends only the session the core opened for that live stream,
/// never one another member holds on a device id they named.
pub(super) fn session_device(member: &str, device: &str, stream: &str) -> String {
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
