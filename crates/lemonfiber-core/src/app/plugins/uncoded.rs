//! A part an install or an update left open, since nobody entered the code its claim takes:
//! stopped again, and said with where that code is shown and what enters it.

use std::path::Path;

use futures_util::future::BoxFuture;

use crate::app::{Ctx, Entered, Settling};
use crate::error::Remedy;
use crate::model::{Unsettled, Waiting};
use crate::plugin::{Installed, Installs, Placed, Proving, Verdict};
use crate::settings::run::Awaited;

/// Each part of `would` that one of `proofs` read open for want of the code its claim takes,
/// stopped again with each service started with it, and how it stands.
pub(super) async fn stopped(ctx: &Ctx, would: &Installed, proofs: &[Proving]) -> Vec<Unsettled> {
    let mut said = Vec::new();
    for proving in proofs {
        let Some(Verdict::Open { why }) = &proving.came_to else {
            continue;
        };
        let adapter = would
            .services
            .iter()
            .find(|placed| proving.of.as_ref() == Some(&placed.service));
        let Some(adapter) = adapter else { continue };
        let part = would.upstream_of(adapter).unwrap_or(adapter);
        let (why, left) = Box::pin(crate::app::engine::first::stopped_open(
            ctx,
            &part.service,
            why,
        ))
        .await;
        let stands = if left.is_empty() {
            "stopped until its code is entered"
        } else {
            "still running, though it was to be stopped"
        };
        said.push(Unsettled {
            step: format!("{} is installed, and {stands}", part.called()),
            why,
            remedy: remedy(would, adapter, part),
        });
    }
    said
}

/// Each code the plugin `installs` says was installed or updated waits for asked, as [`asked`]
/// does, once that act is done and holds nothing; each part that waits no longer named no longer.
/// What could not be entered.
pub(super) async fn asked_after(ctx: &Ctx, installs: &mut Installs) -> Vec<Unsettled> {
    let updated = installs.update.as_mut().map(|update| &mut update.install);
    let done = installs.install.as_deref_mut().or(updated);
    let Some(install) = done.filter(|one| one.recorded) else {
        return Vec::new();
    };
    let plugin = install.would.plugin.clone();
    let own = |one: &Awaited| one.installed.plugin == plugin;
    let unsettled = asked(ctx, &own).await;
    still(ctx, &mut install.waiting);
    unsettled
}

/// `waiting` less each service that waits no longer, where somebody could be asked for what it
/// waited for.
pub(crate) fn still(ctx: &Ctx, waiting: &mut Vec<Waiting>) {
    let manifest = ctx.stack.manifest().ok().filter(|_| ctx.asking.present());
    let Some(manifest) = manifest.filter(|_| !waiting.is_empty()) else {
        return;
    };
    let register = crate::app::plugins::read_or_empty(ctx);
    let now = crate::settings::run::waiting(ctx, &manifest, register.installed());
    waiting.retain(|one| now.iter().any(|held| held.service == one.service));
}

/// Each code that one of `among` waits for asked of the operator, where there is one to ask, and
/// entered where they give it, which starts and claims its part where a form that holds it runs;
/// each that could not be entered.
pub(crate) fn asked<'a>(
    ctx: &'a Ctx,
    among: &'a (dyn Fn(&Awaited) -> bool + Sync),
) -> BoxFuture<'a, Vec<Unsettled>> {
    Box::pin(asking(ctx, among))
}

/// What [`asked`] comes to, which entering a code may come round to again.
async fn asking(ctx: &Ctx, among: &(dyn Fn(&Awaited) -> bool + Sync)) -> Vec<Unsettled> {
    let mut unsettled = Vec::new();
    if ctx.dry_run || !ctx.asking.present() {
        return unsettled;
    }
    for one in crate::settings::run::awaited(ctx) {
        if !among(&one) {
            continue;
        }
        let typed = ctx.asking.secret(&format!("{} ({})", one.why, one.setting));
        if typed.is_empty() {
            continue;
        }
        let entering = Settling::Secret {
            secret: one.setting.clone(),
            value: Entered::new(typed),
        };
        if let Err(refused) = Box::pin(crate::settings::run::settings(ctx, &entering)).await {
            unsettled.push(Unsettled {
                step: format!("{} entered", one.setting),
                why: crate::app::engine::worded(&refused),
                remedy: Remedy::new("Put that right, then enter a code again")
                    .with_detail(format!("lemonfiber settings secret {}", one.setting)),
            });
        }
    }
    unsettled
}

/// Where the code `adapter` claims `part` of `would` with is shown, and the command that enters
/// it and starts the part.
fn remedy(would: &Installed, adapter: &Placed, part: &Placed) -> Remedy {
    let codes = would.codes(adapter);
    let (shown, entering): (Vec<&str>, Vec<String>) = would
        .declared
        .secrets
        .iter()
        .filter(|secret| codes.contains(&secret.id))
        .map(|secret| {
            let setting = crate::settings::named(&would.plugin, &secret.id);
            let entering = format!("lemonfiber settings secret {setting}");
            (secret.why.as_str(), entering)
        })
        .unzip();
    Remedy::new(format!(
        "Get the code: {}. Entering it starts {}",
        shown.join("; "),
        part.called()
    ))
    .with_detail(entering.join(" and "))
}

/// The image of each service of `would` that waits for the code a part is claimed with, among
/// `waiting`, fetched, since such a code may lapse before a fetch is done. One that is not
/// fetched here is fetched by the start that follows the code.
pub(super) async fn fetched(ctx: &Ctx, would: &Installed, stack: &Path, waiting: &[String]) {
    let coded: Vec<String> = would
        .services
        .iter()
        .filter(|placed| waiting.contains(&placed.service) && !would.codes(placed).is_empty())
        .map(|placed| placed.service.clone())
        .collect();
    if !coded.is_empty() {
        super::proving::fetched(ctx, would, stack, coded).await;
    }
}
