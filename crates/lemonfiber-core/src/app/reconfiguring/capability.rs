//! Reading what adding or dropping a way of downloading would come to.
//!
//! The stack says what a protocol runs, the walk says what it asks for, and the
//! download clients say what is still coming down under it. All three are read
//! here and decided in [`crate::reconfigure::protocols`].

use crate::dashboard::Protocol;
use crate::reconfigure::protocols::{changed, dropped, kept, opened, stopped};
use crate::reconfigure::{Active, Findings};

use super::Ctx;

/// Fill in what changing `key` to `value` does to the ways of downloading.
///
/// Nothing at all for a setting that decides neither, and nothing for a change
/// that leaves them where they are — a report about a protocol nobody touched
/// would be a warning nobody caused.
pub(crate) async fn opening(ctx: &Ctx, found: &mut Findings, key: &str, value: &str) {
    let before = ctx.settings.protocols;
    let Some(after) = changed(before, key, value) else {
        return;
    };
    if after == before {
        return;
    }
    found.opens = opened(before, after);
    found.keeps = kept(before, after, ctx.settings.data_root.as_deref());
    if let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) {
        let supporting = |protocols| crate::config::Supported {
            protocols,
            vpn_declined: ctx.settings.vpn_declined,
        };
        found.stops = stopped(
            &manifest,
            &crate::app::plugins::profiled(ctx),
            supporting(before),
            supporting(after),
        );
    }
    let gone = dropped(before, after);
    if !gone.is_empty() {
        (found.active, found.active_unread) = interrupted(ctx, &gone).await;
    }
}

/// The protocols changing `key` to `value` takes away: none where it takes none away, so
/// `--wait` on such a change waits for nothing.
pub(crate) fn dropped_protocols(ctx: &Ctx, key: &str, value: &str) -> Vec<Protocol> {
    let before = ctx.settings.protocols;
    changed(before, key, value)
        .map(|after| dropped(before, after))
        .unwrap_or_default()
}

/// What is still coming down over the protocols `gone`, and each client of them that did
/// not say.
///
/// A client moving another protocol is not asked: the change does not stop it, so what it
/// is downloading is in no danger. The clients are asked through the same read a teardown
/// makes, so "what is in flight" has one answer on this machine.
async fn interrupted(
    ctx: &Ctx,
    gone: &[Protocol],
) -> (Vec<Active>, Vec<super::super::engine::Unread>) {
    let clients = super::super::engine::Clients::Moving(gone);
    let read = super::super::engine::coming_down(ctx, clients).await;
    let active = read
        .downloads
        .into_iter()
        .map(|download| Active {
            protocol: match download.protocol {
                Protocol::Usenet => "usenet".to_owned(),
                Protocol::Torrent => "torrent".to_owned(),
            },
            name: download.name,
            progress: download.progress,
        })
        .collect();
    (active, read.unread)
}
