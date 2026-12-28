//! What crosses to a third-party plugin, and which plugin reaches the core from behind a
//! fence, only because the operator grants it.

use lemonfiber_manifest::container::Value;
use lemonfiber_manifest::Manifest;

use super::following::diagnosed;
use crate::credential::{Given, Granted, Revoked};
use crate::error::codes::plugin::{NO_GRANT, UNAIMED_CROSSING};
use crate::error::{Problem, Remedy, State};
use crate::instant::Instant;
use crate::journal::{Change, Kind};
use crate::plugin::first_party::{holds, FirstParty};
use crate::plugin::{Grant, Holding, Installed, Owner, Register};

use super::super::Ctx;

/// Refuse a plugin that is not one of `trusted` and declares a secret of another service
/// that names no capability of its own it is for, and any plugin asking itself for what only
/// the operator gives, before anything is written.
///
/// # Errors
///
/// Where it declares one, naming the secret and whose credential it is, or asks for that.
pub(crate) fn aimed(would: &Installed, trusted: &[FirstParty]) -> Result<(), Box<Problem>> {
    reaching::unasked_by_its_manifest(would)?;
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

/// Each grant `would` asks for: whoever's it is, one for each of its services that reaches the
/// core from behind its fence; and what [`crossed`] says it asks for besides.
pub(crate) fn asked(
    ctx: &Ctx,
    stack: &Manifest,
    others: &[Installed],
    would: &Installed,
    trusted: &[FirstParty],
) -> Vec<Grant> {
    let every: Vec<Installed> = others
        .iter()
        .filter(|one| one.plugin != would.plugin)
        .chain(std::iter::once(would))
        .cloned()
        .collect();
    let chosen = crate::app::targets::chosen_fillers(ctx);
    crate::app::project::reaching_the_core(ctx, stack, &every, &chosen)
        .into_iter()
        .filter(|(plugin, _)| *plugin == would.plugin)
        .map(|(_, need)| need)
        .chain(crossed(ctx, stack, others, would, trusted))
        .collect()
}

/// Each credential `would` asks for where it is not one of `trusted`: every secret of another
/// service it declares, by the setting that service's credential is held under here, with
/// the capability it is for; then every credential a connection made for one of its asks
/// would carry, as the wiring the act would leave settles it, each once for each
/// credential and service whose it is and none a secret already asks; then each credential
/// of the operator's the core hands the filler of a capability a service of it would fill,
/// whether or not the settings hold it. Nothing for a first-party plugin, which the stack's
/// credentials reach whole, and nothing for a service holding no credential here.
fn crossed(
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
            owner: Owner::Service(secret.of.clone()),
            serves,
            asks: None,
            at: None,
        });
    }
    for carried in crate::seed::run::carried(&fillers) {
        if carried.plugin == would.plugin {
            ask(Grant {
                credential: carried.credential,
                owner: Owner::Service(carried.of),
                serves: carried.capability,
                asks: Some(carried.asks),
                at: None,
            });
        }
    }
    for entrusted in crate::wiring::ENTRUSTED {
        if let Some(filling) = filled_by(&fillers, entrusted, &would.plugin) {
            ask(Grant {
                credential: entrusted.setting.to_owned(),
                owner: Owner::Operator,
                serves: entrusted.capability.to_owned(),
                asks: Some(filling),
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
    let trusted = crate::plugin::first_party::TRUSTED;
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
    let still: Vec<Grant> = kept.iter().chain(named).cloned().collect();
    unkept(was, &still).into_iter().chain(lapsing).collect()
}

/// Each grant `was` holds that no grant of `still` is alike, as a report states it ended.
pub(crate) fn unkept(was: &Installed, still: &[Grant]) -> Vec<crate::credential::Ended> {
    was.granted
        .iter()
        .filter(|one| !still.iter().any(|it| it.alike(one)))
        .map(|one| crate::credential::Ended::of(&was.plugin, one))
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
/// not keep as ended and every grant of `now` as given, and stop the keys the core minted for
/// each service that may no longer reach it.
///
/// # Errors
///
/// Where there is no journal to write to, or it would not take them, or a key the core minted
/// for a service no longer let reach it still works.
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
        .map_err(|failure| diagnosed(&failure))?;
    reaching::keys_ended(ctx, was, now)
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

/// End `plugin`'s grant of `credential`, every one letting it reach the core where that is
/// what `credential` names, or say what ending it would do where no offer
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
    if names_the_core(credential) {
        return reaching::revoke(ctx, plugin, agreement).await;
    }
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
    let restarts = readers(one, grant);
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
        rotate: Some(crate::plugin::rotate_command(&grant.credential)),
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
    revoked.unrestarted = crate::settings::restarted_where_running(ctx, &revoked.restarts).await;
    revoked.ended = true;
    Ok((revoked, after))
}

/// The parts granting a credential waiting for a grant is offered over, as a refusal names
/// them.
pub(super) const GIVING: [&str; 2] = ["the grant it gives", "what it would restart"];

/// Give `plugin` the credential held as `credential` that waits for a grant, or let it reach
/// the core where that is what `credential` names, or say what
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
    if names_the_core(credential) {
        return reaching::grant(ctx, plugin, agreement).await;
    }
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
    let restarts = readers(one, grant);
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
        core: None,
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
    given.unrestarted = crate::settings::restarted_where_running(ctx, &given.restarts).await;
    given.grant = Granted::of(plugin, &grant);
    given.given = true;
    Ok((given, after))
}

/// Whether `credential`, as a grant or a revoke names it, names reaching the core.
fn names_the_core(credential: &str) -> bool {
    credential.trim().eq_ignore_ascii_case(crate::plugin::CORE)
}

/// Where `grant`'s credential is read from once it crosses: the secret store, where
/// lemonfiber minted it, and otherwise the setting it is held under.
fn crossing_as(ctx: &Ctx, stack: &Manifest, after: &Register, grant: &Grant) -> Holding {
    let fillers = crate::wiring::Fillers::of(
        stack,
        after.installed(),
        &crate::app::targets::chosen_fillers(ctx),
        None,
    );
    grant
        .of()
        .and_then(|of| fillers.service(of))
        .and_then(|owner| owner.minted.clone())
        .map_or_else(
            || Holding::Crossing(grant.credential.clone()),
            Holding::Store,
        )
}

/// Every service of a plugin of `installed` that reaches the core from behind its fence and is
/// not let to, by its plugin; and every credential a third-party plugin of `installed` asks
/// for, by a secret, an ask or a service filling what an operator's credential is handed for,
/// that no grant it holds covers, each with the plugin waiting for it: declined, never asked,
/// or of a service its asks came to reach after its install or that replaced the one its grant
/// was given for.
pub(crate) fn waiting(
    ctx: &Ctx,
    stack: &Manifest,
    installed: &[Installed],
) -> Vec<(String, Grant)> {
    let trusted = crate::plugin::first_party::TRUSTED;
    let closed = reaching::every(ctx, stack, installed)
        .into_iter()
        .filter(|one| !one.granted)
        .map(|one| (one.plugin, one.grant));
    installed
        .iter()
        .flat_map(|one| {
            crossed(ctx, stack, installed, one, trusted)
                .into_iter()
                .filter(|grant| !one.granted.iter().any(|held| held.alike(grant)))
                .map(|grant| (one.plugin.clone(), grant))
        })
        .chain(closed)
        .collect()
}

/// Each service of `one` that `grant` starts again where it is given or ended: each whose
/// environment reads a secret of the service whose credential it is, and the one it lets
/// reach the core, whose fence is created again; none for the operator's own, which crosses
/// over a contract and never in an environment.
fn readers(one: &Installed, grant: &Grant) -> Vec<String> {
    let of = match &grant.owner {
        Owner::Service(of) => of,
        Owner::Operator => return Vec::new(),
        Owner::Core => {
            return grant
                .reaching()
                .filter(|service| one.services.iter().any(|placed| placed.service == *service))
                .map(str::to_owned)
                .into_iter()
                .collect()
        }
    };
    let crossing: Vec<&str> = one
        .declared
        .secrets
        .iter()
        .filter(|secret| secret.of == *of)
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

mod lapses;
mod operators;
pub(crate) mod reaching;
pub(crate) use lapses::{ended, ending, ending_now, lapsing, removed_with};
pub(crate) use operators::{filled_by, OperatorsWaiting};

#[cfg(test)]
mod tests;
