//! What crosses to a third-party plugin only because the operator grants it.

use lemonfiber_manifest::container::Value;
use lemonfiber_manifest::Manifest;

use super::following::diagnosed;
use crate::credential::{Given, Granted, Revoked};
use crate::error::codes::plugin::{NO_GRANT, UNAIMED_CROSSING};
use crate::error::{Problem, Remedy, State};
use crate::instant::Instant;
use crate::journal::{Change, Kind};
use crate::plugin::first_party::{holds, FirstParty};
use crate::plugin::{Grant, Holding, Installed, Register};

use super::super::Ctx;

/// Refuse a plugin that is not one of `trusted` and declares a secret of another service
/// that names no capability of its own it is for, before anything is written.
///
/// # Errors
///
/// Where it declares one, naming the secret and whose credential it is.
pub(crate) fn aimed(would: &Installed, trusted: &[FirstParty]) -> Result<(), Box<Problem>> {
    if holds(trusted, would) {
        return Ok(());
    }
    crossing(would)
        .find(|secret| secret.serves.is_none())
        .map_or(Ok(()), |secret| {
            Err(Box::new(
                Problem::new(
                    UNAIMED_CROSSING,
                    format!(
                        "{}'s secret {} is {}'s credential and names no capability of {}'s own \
                         it is for",
                        would.plugin,
                        crate::text::plain(&secret.id),
                        crate::text::plain(&secret.of),
                        would.plugin
                    ),
                    "Nothing was written. A third-party plugin is granted another service's \
                     credential only for a capability it fills, one credential for each.",
                    Remedy::new(format!(
                        "Take it up with whoever published {}: each secret of another service \
                         names the capability of the plugin's own it is needed for",
                        would.plugin
                    )),
                )
                .in_state(State::Guided),
            ))
        })
}

/// Each grant `would` asks for where it is not one of `trusted`: every secret of another
/// service it declares, by the setting that service's credential is held under here, with
/// the capability it is for; then every credential a connection made for one of its asks
/// would carry, as the wiring the act would leave settles it, each once for each
/// credential and service whose it is and none a secret already asks. Nothing for a
/// first-party plugin, which the stack's credentials reach whole, and nothing for a service
/// holding no credential here.
pub(crate) fn asked(
    ctx: &Ctx,
    stack: &Manifest,
    others: &[Installed],
    would: &Installed,
    trusted: &[FirstParty],
) -> Vec<Grant> {
    if holds(trusted, would) {
        return Vec::new();
    }
    let mut every: Vec<Installed> = others
        .iter()
        .filter(|one| one.plugin != would.plugin)
        .cloned()
        .collect();
    every.push(would.clone());
    let fillers = crate::wiring::Fillers::trusting(
        stack,
        &every,
        &crate::app::targets::chosen_fillers(ctx),
        None,
        trusted,
    )
    .numbered(crate::app::targets::ordinals(ctx));
    let mut asked: Vec<Grant> = Vec::new();
    let mut ask = |grant: Grant| {
        if asked.iter().all(|one| !one.alike(&grant)) {
            asked.push(grant);
        }
    };
    for secret in crossing(would) {
        let Some(serves) = secret.serves.clone() else {
            continue;
        };
        let Some(credential) = fillers
            .service(&secret.of)
            .filter(|owner| owner.brought_by() != Some(would.plugin.as_str()))
            .and_then(|owner| fillers.credential(owner))
        else {
            continue;
        };
        ask(Grant {
            credential,
            of: secret.of.clone(),
            serves,
            asks: None,
            at: None,
        });
    }
    for carried in crate::seed::run::carried(&fillers) {
        if carried.plugin == would.plugin {
            ask(Grant {
                credential: carried.credential,
                of: carried.of,
                serves: carried.capability,
                asks: Some(carried.asks),
                at: None,
            });
        }
    }
    asked
}

/// Of `asking`, what an update of a plugin holding `held` names, and the grants it keeps:
/// every grant a secret asks, named again, and each credential an ask would carry that no
/// grant held covers; a held grant covering what an ask would carry is kept as it was
/// approved. A held grant for what the updated plugin no longer asks is in neither, and
/// ends with the update.
pub(crate) fn renamed(asking: Vec<Grant>, held: &[Grant]) -> (Vec<Grant>, Vec<Grant>) {
    let mut named = Vec::new();
    let mut kept = Vec::new();
    for grant in asking {
        match held.iter().find(|one| one.alike(&grant)) {
            Some(covering) if grant.asks.is_some() => kept.push(covering.clone()),
            _ => named.push(grant),
        }
    }
    (named, kept)
}

/// What an update of `was` to `would`, over the plugins `without` it, names and keeps, as
/// [`renamed`] parts them, with `would` granted each named one as approved at `stamp`.
pub(crate) fn asked_again(
    ctx: &Ctx,
    stack: &Manifest,
    (without, was): (&Register, &Installed),
    would: &mut Installed,
    stamp: Instant,
) -> (Vec<Grant>, Vec<Grant>) {
    let trusted = crate::plugin::first_party::EMBEDDED;
    let (named, kept) = renamed(
        asked(ctx, stack, without.installed(), would, trusted),
        &was.granted,
    );
    would.granted = approved(&named, Some(stamp));
    (named, kept)
}

/// What an update of `was` to `would` comes to for the grants: where it acts, `would` holds
/// every grant `kept` and each of `named` approved in `consent`, and declines the rest;
/// where it does not, the grants it would end, as its reading states them: each of `was`'s
/// neither kept nor named, and every grant lapsing across the update.
pub(crate) fn updating(
    ctx: &Ctx,
    (stack, held, without): (&Manifest, &Register, &Register),
    (was, would): (&Installed, &mut Installed),
    (named, kept): (&[Grant], &[Grant]),
    (consent, acting, stamp): (&super::Consent, bool, Instant),
) -> Vec<crate::credential::Ended> {
    if acting {
        let (given, declined) = decided(&would.plugin, &would.granted, consent, Some(stamp));
        would.granted = kept.iter().cloned().chain(given).collect();
        would.declined = declined;
        return Vec::new();
    }
    let mut previewed = without.clone();
    let _ = previewed.record(Installed {
        granted: kept.iter().chain(&would.granted).cloned().collect(),
        ..would.clone()
    });
    let (_, lapsing) = ending_now(ctx, stack, held.installed(), previewed.installed());
    was.granted
        .iter()
        .filter(|one| !kept.iter().any(|it| it.alike(one)) && !named.iter().any(|it| it.alike(one)))
        .map(|one| crate::credential::Ended::of(&was.plugin, one))
        .chain(lapsing)
        .collect()
}

/// Of `named`, which `plugin`'s reading names, each the operator approved in `consent`
/// stamped at `stamp`, and each they declined.
pub(crate) fn decided(
    plugin: &str,
    named: &[Grant],
    consent: &super::Consent,
    stamp: Option<Instant>,
) -> (Vec<Grant>, Vec<Grant>) {
    let (given, refused): (Vec<Grant>, Vec<Grant>) = named
        .iter()
        .cloned()
        .partition(|grant| consent.approved.contains(&grant.approval(plugin)));
    (approved(&given, stamp), approved(&refused, None))
}

/// Each of `grants` stamped as approved at `stamp`.
pub(crate) fn approved(grants: &[Grant], stamp: Option<Instant>) -> Vec<Grant> {
    grants
        .iter()
        .map(|grant| Grant {
            at: stamp,
            ..grant.clone()
        })
        .collect()
}

/// Journal, under `plugin`'s operation at `stamp`, every grant of `was` that `now` does
/// not keep as ended and every grant of `now` as given.
///
/// # Errors
///
/// Where there is no journal to write to, or it would not take them.
pub(crate) fn journalled(
    ctx: &Ctx,
    plugin: &str,
    was: &[Grant],
    now: &[Grant],
    stamp: Instant,
) -> Result<(), Box<Problem>> {
    let ended = was
        .iter()
        .filter(|held| !now.contains(held))
        .map(|held| (held, false));
    let given = now
        .iter()
        .filter(|grant| !was.contains(grant))
        .map(|grant| (grant, true));
    let changes: Vec<Change> = ended
        .chain(given)
        .map(|(grant, given)| change(plugin, grant, given, stamp))
        .collect();
    if changes.is_empty() {
        return Ok(());
    }
    let paths = crate::app::targets::layout(ctx)
        .ok_or_else(|| diagnosed(&crate::config::store::Failure::Nowhere))?;
    crate::app::recover::journalled(&paths.journal(), &changes)
        .map_err(|failure| diagnosed(&failure))
}

/// The journalled change of `plugin` being given `grant`, or of the grant ending.
fn change(plugin: &str, grant: &Grant, given: bool, stamp: Instant) -> Change {
    Change {
        at: stamp,
        operation: crate::plugin::owner(plugin),
        target: grant.credential.clone(),
        kind: Kind::Granted {
            plugin: plugin.to_owned(),
            grant: grant.clone(),
            given,
        },
    }
}

/// The parts revoking a grant is offered over, as a refusal names them.
pub(super) const REVOKING: [&str; 2] = ["the grant it ends", "what it would restart"];

/// End `plugin`'s grant of `credential`, or say what ending it would do where no offer
/// is answered or this is a rehearsal, with the record of what is installed as it then
/// stands.
///
/// The credential is written out of every secrets file that read it and the plugin's
/// services reading it restart, journalled as one operation an undo reverses. What the
/// plugin was handed while it held the grant it may have kept, which only replacing the
/// credential takes back.
///
/// # Errors
///
/// Where the record cannot be read, the plugin holds no such grant, the offer moved, or
/// the journal, the record or a secrets file cannot be written.
pub(crate) async fn revoke(
    ctx: &Ctx,
    plugin: &str,
    credential: &str,
    agreement: Option<&str>,
) -> Result<(Revoked, Register), Box<Problem>> {
    let held = super::read(ctx)?;
    let one = held.holds(plugin);
    let grant = one.and_then(|one| {
        one.granted
            .iter()
            .find(|grant| grant.credential.eq_ignore_ascii_case(credential.trim()))
    });
    let (Some(one), Some(grant)) = (one, grant) else {
        return Err(Box::new(no_grant(plugin, credential, one, &[])));
    };
    let restarts = readers(one, &grant.of);
    let offer = crate::agreement::parted(&[
        &[&serde_json::to_string(grant).unwrap_or_default()],
        &[&restarts.join("\n")],
    ]);
    let consent = super::Consent {
        agreement: agreement.map(str::to_owned),
        ..super::Consent::default()
    };
    let mut revoked = Revoked {
        grant: Granted::of(plugin, grant),
        restarts,
        agreement: offer.clone(),
        ended: false,
        held: true,
        rotate: crate::plugin::rotate_command(&grant.credential),
        unrestarted: None,
    };
    if !super::offering::acting(ctx, &consent, plugin, &offer, &REVOKING, &[])? {
        return Ok((revoked, held));
    }
    let grant = grant.clone();
    let stamp = ctx.stamp();
    journalled(ctx, plugin, std::slice::from_ref(&grant), &[], stamp)?;
    let mut after = held;
    after.regrant(plugin, &grant, false);
    super::super::record::keep(super::kept_at(ctx).as_deref(), &after)?;
    crate::settings::files::reread_now(ctx, &crate::plugin::Holding::Withheld)?;
    let running = crate::settings::running(ctx, &revoked.restarts).await;
    revoked.unrestarted = crate::settings::restarted(ctx, &running).await;
    revoked.ended = true;
    Ok((revoked, after))
}

/// The parts granting a credential waiting for a grant is offered over, as a refusal names
/// them.
pub(super) const GIVING: [&str; 2] = ["the grant it gives", "what it would restart"];

/// Give `plugin` the credential held as `credential` that waits for a grant, or say what
/// giving it would do where no offer is answered or this is a rehearsal, with the record of
/// what is installed as it then stands.
///
/// The grant holds the credential's setting and the service whose credential it is now.
/// The credential is written into every secrets file of the plugin that reads it and the
/// plugin's services reading it restart, journalled as one operation an undo reverses; a
/// connection one of its asks makes carries it from the next seed.
///
/// # Errors
///
/// Where the stack or the record cannot be read, the plugin waits for no such grant, the
/// offer moved, or the journal, the record or a secrets file cannot be written.
pub(crate) async fn grant(
    ctx: &Ctx,
    plugin: &str,
    credential: &str,
    agreement: Option<&str>,
) -> Result<(Given, Register), Box<Problem>> {
    let held = super::read(ctx)?;
    let stack = super::writing::stack_manifest(ctx)?;
    let waits = waiting(ctx, &stack, held.installed());
    let one = held.holds(plugin);
    let found = waits.iter().find(|(whose, grant)| {
        whose == plugin && grant.credential.eq_ignore_ascii_case(credential.trim())
    });
    let (Some(one), Some((_, grant))) = (one, found) else {
        let waiting: Vec<&str> = waits
            .iter()
            .filter(|(whose, _)| whose == plugin)
            .map(|(_, grant)| grant.credential.as_str())
            .collect();
        return Err(Box::new(no_grant(plugin, credential, one, &waiting)));
    };
    let restarts = readers(one, &grant.of);
    let offer = crate::agreement::parted(&[
        &[&serde_json::to_string(grant).unwrap_or_default()],
        &[&restarts.join("\n")],
    ]);
    let consent = super::Consent {
        agreement: agreement.map(str::to_owned),
        ..super::Consent::default()
    };
    let mut given = Given {
        grant: Granted::waiting(plugin, grant),
        restarts,
        agreement: offer.clone(),
        given: false,
        unrestarted: None,
    };
    if !super::offering::acting(ctx, &consent, plugin, &offer, &GIVING, &[])? {
        return Ok((given, held));
    }
    let stamp = ctx.stamp();
    let grant = Grant {
        at: Some(stamp),
        ..grant.clone()
    };
    journalled(ctx, plugin, &[], std::slice::from_ref(&grant), stamp)?;
    let mut after = held;
    after.regrant(plugin, &grant, true);
    super::super::record::keep(super::kept_at(ctx).as_deref(), &after)?;
    crate::settings::files::reread_now(ctx, &crossing_as(ctx, &stack, &after, &grant))?;
    let running = crate::settings::running(ctx, &given.restarts).await;
    given.unrestarted = crate::settings::restarted(ctx, &running).await;
    given.grant = Granted::of(plugin, &grant);
    given.given = true;
    Ok((given, after))
}

/// Where `grant`'s credential is read from once it crosses: the secret store, where
/// lemonfiber minted it, and otherwise the setting it is held under.
fn crossing_as(ctx: &Ctx, stack: &Manifest, after: &Register, grant: &Grant) -> Holding {
    crate::wiring::Fillers::of(
        stack,
        after.installed(),
        &crate::app::targets::chosen_fillers(ctx),
        None,
    )
    .service(&grant.of)
    .and_then(|owner| owner.minted.clone())
    .map_or_else(
        || Holding::Crossing(grant.credential.clone()),
        Holding::Store,
    )
}

/// Every credential a third-party plugin of `installed` asks for, by a secret or an ask,
/// that no grant it holds covers, each with the plugin waiting for it: declined, or of a
/// service its asks came to reach after its install or that replaced the one its grant
/// was given for.
pub(crate) fn waiting(
    ctx: &Ctx,
    stack: &Manifest,
    installed: &[Installed],
) -> Vec<(String, Grant)> {
    let trusted = crate::plugin::first_party::EMBEDDED;
    installed
        .iter()
        .flat_map(|one| {
            asked(ctx, stack, installed, one, trusted)
                .into_iter()
                .filter(|grant| !one.granted.iter().any(|held| held.alike(grant)))
                .map(|grant| (one.plugin.clone(), grant))
        })
        .collect()
}

/// Every grant a plugin of `installed` holds that the wiring `installed` and `chosen`
/// leave ending: the service whose credential it carries is gone, passed over for what
/// the plugin asks, or holds that credential under another setting.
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
                .filter(move |grant| {
                    fillers.service(&grant.of).is_none_or(|owner| {
                        fillers.passed_over(owner)
                            || fillers.credential(owner).as_deref()
                                != Some(grant.credential.as_str())
                    })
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
        journalled(ctx, plugin, std::slice::from_ref(grant), &[], stamp)?;
        if let Some(one) = after.holds(plugin) {
            restarts.extend(readers(one, &grant.of));
        }
        after.regrant(plugin, grant, false);
    }
    super::super::record::keep(super::kept_at(ctx).as_deref(), after)?;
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

/// Each service of `one` whose environment reads a secret of `of`.
fn readers(one: &Installed, of: &str) -> Vec<String> {
    let crossing: Vec<&str> = one
        .declared
        .secrets
        .iter()
        .filter(|secret| secret.of == of)
        .map(|secret| secret.id.as_str())
        .collect();
    one.services
        .iter()
        .filter(|placed| {
            placed.fields.env.values().any(|value| {
                matches!(value, Value::Secret(named) if crossing.contains(&named.secret.as_str()))
            })
        })
        .map(|placed| placed.service.clone())
        .collect()
}

/// A revoke or a grant naming a grant `plugin` neither holds nor waits for, with the
/// grants it holds and those it waits for.
fn no_grant(plugin: &str, credential: &str, one: Option<&Installed>, waiting: &[&str]) -> Problem {
    let holds: Vec<&str> = one
        .iter()
        .flat_map(|one| one.granted.iter().map(|grant| grant.credential.as_str()))
        .collect();
    let held = if holds.is_empty() {
        "it holds none".to_owned()
    } else {
        format!("it holds {}", holds.join(", "))
    };
    let waits = if waiting.is_empty() {
        String::new()
    } else {
        format!(" and waits for {}", waiting.join(", "))
    };
    Problem::new(
        NO_GRANT,
        format!(
            "{} holds and waits for no grant of {}",
            crate::text::plain(plugin),
            crate::text::plain(credential)
        ),
        "Nothing was changed.",
        Remedy::new(
            "Name one of the grants the plugin holds or waits for, as lemonfiber credentials \
             lists them",
        ),
    )
    .with_detail(format!("{held}{waits}"))
    .in_state(State::Guided)
}

/// Every secret of `would` that is another service's credential.
fn crossing(would: &Installed) -> impl Iterator<Item = &crate::plugin::Secret> {
    would.declared.secrets.iter().filter(move |secret| {
        !crate::plugin::own_secret(&would.plugin, crate::plugin::services_of(would), &secret.of)
    })
}

#[cfg(test)]
mod tests;
