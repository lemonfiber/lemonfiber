//! Which grants an act ends because the service whose credential each carries is gone,
//! passed over or holds it under another setting, and ending them.

use lemonfiber_manifest::Manifest;

use crate::error::Problem;
use crate::instant::Instant;
use crate::plugin::{Grant, Holding, Installed, Owner, Register};

use super::super::super::Ctx;

/// Every grant a plugin of `installed` holds that the wiring `installed` and `chosen`
/// leave ending: the service whose credential it carries is gone, passed over for what
/// the plugin asks, or holds that credential under another setting; or, on the operator's
/// own, no service of the plugin fills the capability it is handed for.
pub(crate) fn lapsing(
    ctx: &Ctx,
    stack: &Manifest,
    installed: &[Installed],
    chosen: &crate::wiring::Chosen,
) -> Vec<(String, Grant)> {
    let fillers = crate::wiring::Fillers::of(stack, installed, chosen, None)
        .numbered(crate::app::targets::ordinals(ctx));
    installed
        .iter()
        .flat_map(|one| {
            let fillers = &fillers;
            one.granted
                .iter()
                .filter(move |grant| match &grant.owner {
                    Owner::Service(of) => fillers.service(of).is_none_or(|owner| {
                        fillers.passed_over(owner)
                            || fillers.credential(owner).as_deref()
                                != Some(grant.credential.as_str())
                    }),
                    Owner::Operator => crate::wiring::Entrusted::named(&grant.credential)
                        .and_then(|entrusted| super::filled_by(fillers, entrusted, &one.plugin))
                        .is_none(),
                })
                .map(|grant| (one.plugin.clone(), grant.clone()))
        })
        .collect()
}

/// Every grant the plugins of `after` hold that an act leaving `after` from `before` ends:
/// each lapsing once it is made, and each already lapsing before it, so a grant whose
/// service was gone or passed over never crosses again on a service the act brings back.
pub(crate) fn lapsing_across(
    ctx: &Ctx,
    stack: &Manifest,
    (before, after): (&[Installed], &[Installed]),
    (chose, chosen): (&crate::wiring::Chosen, &crate::wiring::Chosen),
) -> Vec<(String, Grant)> {
    let mut ending = lapsing(ctx, stack, after, chosen);
    for (plugin, grant) in lapsing(ctx, stack, before, chose) {
        let held = after
            .iter()
            .any(|one| one.plugin == plugin && one.granted.contains(&grant));
        if held && !ending.contains(&(plugin.clone(), grant.clone())) {
            ending.push((plugin, grant));
        }
    }
    ending
}

/// What an act leaving `after` from `before` ends, as [`lapsing_across`] finds it, and each
/// as the act's reading states it.
pub(crate) fn ending(
    ctx: &Ctx,
    stack: &Manifest,
    installed: (&[Installed], &[Installed]),
    chosen: (&crate::wiring::Chosen, &crate::wiring::Chosen),
) -> (Vec<(String, Grant)>, Vec<crate::credential::Ended>) {
    let lapsing = lapsing_across(ctx, stack, installed, chosen);
    let ended = lapsing
        .iter()
        .map(|(plugin, grant)| crate::credential::Ended::of(plugin, grant))
        .collect();
    (lapsing, ended)
}

/// What an act leaving `after` from `before` ends under the fillers the operator chose, as
/// [`ending`] states it.
pub(crate) fn ending_now(
    ctx: &Ctx,
    stack: &Manifest,
    before: &[Installed],
    after: &[Installed],
) -> (Vec<(String, Grant)>, Vec<crate::credential::Ended>) {
    let chosen = crate::app::targets::chosen_fillers(ctx);
    ending(ctx, stack, (before, after), (&chosen, &chosen))
}

/// What removing `going` from `held` ends: every grant of another plugin lapsing across
/// the removal, and, as its reading states them, `going`'s own grants and those.
pub(crate) fn removed_with(
    ctx: &Ctx,
    stack: &Manifest,
    held: &Register,
    going: &Installed,
) -> (Vec<(String, Grant)>, Vec<crate::credential::Ended>) {
    let mut without = held.clone();
    without.forget(&going.plugin);
    let (lapsing, _) = ending_now(ctx, stack, held.installed(), without.installed());
    let ended = going
        .granted
        .iter()
        .map(|grant| (going.plugin.as_str(), grant))
        .chain(
            lapsing
                .iter()
                .map(|(plugin, grant)| (plugin.as_str(), grant)),
        )
        .map(|(plugin, grant)| crate::credential::Ended::of(plugin, grant))
        .collect();
    (lapsing, ended)
}

/// End each of `ending`, journalled under its plugin's operation at `stamp`, with the record
/// beside `after` written without them, every secrets file that read one written again and
/// each plugin's services that read one restarted. Answers what each end leaves, and why
/// services did not restart where they did not.
///
/// # Errors
///
/// Where the journal, the record or a secrets file cannot be written.
pub(crate) async fn ended(
    ctx: &Ctx,
    after: &mut Register,
    ending: &[(String, Grant)],
    stamp: Instant,
) -> Result<(Vec<crate::credential::Ended>, Option<String>), Box<Problem>> {
    if ending.is_empty() {
        return Ok((Vec::new(), None));
    }
    let mut restarts = Vec::new();
    for (plugin, grant) in ending {
        super::journalled(ctx, plugin, std::slice::from_ref(grant), &[], stamp)?;
        if let Some(one) = after.holds(plugin) {
            restarts.extend(super::readers(one, &grant.owner));
        }
        after.regrant(plugin, grant, false);
    }
    crate::app::record::keep(crate::app::plugins::kept_at(ctx).as_deref(), after)?;
    crate::settings::files::reread_now(ctx, &Holding::Withheld)?;
    let running = crate::settings::running(ctx, &restarts).await;
    let unrestarted = crate::settings::restarted(ctx, &running).await;
    Ok((
        ending
            .iter()
            .map(|(plugin, grant)| crate::credential::Ended::of(plugin, grant))
            .collect(),
        unrestarted,
    ))
}
