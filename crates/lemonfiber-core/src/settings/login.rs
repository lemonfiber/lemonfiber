//! The secrets of a VPN login, given in one act with the settings they go with: tried
//! together, and kept together or not at all.

use std::collections::BTreeMap;
use std::path::Path;

use lemonfiber_manifest::Manifest;

use crate::app::{Ctx, Entered};
use crate::config::paths::{SECRETS, SETTINGS};
use crate::config::store::Failure;
use crate::config::VPN_PROVIDER_KEY;
use crate::error::codes::setting::{A_SECRET, HALF_A_LOGIN, UNWRITABLE_VALUE};
use crate::error::{Diagnose as _, Problem, Remedy};
use crate::platform::HOST_OS;
use crate::plugin::{Holding, Installed};
use crate::wizard::Guarded;

use super::changing::Asked;
use super::readers::{self, Readers};
use super::secrets::{kept_moving, Moving, Replacing};
use super::trying::{self, half, together, Given, Proof};
use super::{legacy, Keeping, Resolved, Source, Stores};

/// Each setting an act moves, with what it is to hold, or nothing where it is cleared.
type Changing<'a> = BTreeMap<&'a str, Option<&'a str>>;

/// The settings and secrets as the act `asked` leaves them, `changing` being what it moves of
/// them, with what proves the login it gives, where it gives one.
///
/// # Errors
///
/// The refusal where it names a secret that is no part of the login, gives only a part of one,
/// or moves the provider without the login that goes with it.
pub(super) fn proving(
    ctx: &Ctx,
    stack: (&Manifest, &[Installed]),
    (asked, changing): (&Asked<'_>, &Changing<'_>),
    readers: &Readers,
) -> Result<(Resolved, Option<Proof>), Box<Problem>> {
    let resolved = Resolved::of(ctx, Some(stack.0), stack.1);
    let leaving = leaves_a_provider(&resolved, changing);
    let held = leaving && signed_in(ctx, trying::login(ctx, stack, &resolved).as_ref());
    let given: Vec<&str> = asked.secrets.keys().copied().collect();
    let after = resolved.changed(changing).entering(&given);
    let login = trying::login(ctx, stack, &after);
    let parts = login.as_ref().map(Proof::parts).unwrap_or_default();
    let needed = login.as_ref().map(Proof::needed).unwrap_or_default();
    let values = written(changing);
    if given.is_empty() {
        return if held && !needed.is_empty() {
            Err(Box::new(provider_alone(&values, &needed)))
        } else {
            Ok((after, None))
        };
    }
    if let Some(other) = given.iter().find(|secret| !parts.contains(*secret)) {
        return Err(Box::new(no_part(other, readers)));
    }
    let secrets = Stores::of(ctx).secrets;
    let missing: Vec<&str> = needed
        .iter()
        .copied()
        .filter(|part| !given.contains(part))
        .filter(|part| leaving || secrets.value(part).is_none())
        .collect();
    if !missing.is_empty() {
        return Err(Box::new(half(&given, &missing, &values)));
    }
    Ok((after, login))
}

/// Try the login `taken` gives the egress guard with the settings it gives beside it, as setup
/// is answered with them, and say what that was seen to do; nothing where it gives no secret
/// or nothing tries one, and nothing tried on a rehearsal. Nothing of it is kept here.
///
/// # Errors
///
/// The refusal of a login that did not hold, that nothing answered or that could not be tried,
/// and where the stack cannot be read.
pub(crate) async fn signing_in(ctx: &Ctx, taken: &Guarded) -> Result<Option<String>, Box<Problem>> {
    if ctx.dry_run || taken.secrets.is_empty() {
        return Ok(None);
    }
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;
    let register = crate::app::plugins::read(ctx)?;
    let changing: Changing<'_> = taken
        .settings
        .iter()
        .map(|(name, value)| (name.as_str(), Some(value.as_str())))
        .collect();
    let entered: BTreeMap<&str, Entered> = taken
        .secrets
        .iter()
        .map(|(name, value)| {
            let value = crate::validate::pasted(value);
            (name.as_str(), Entered::new(value))
        })
        .collect();
    let given: Given<'_> = entered.iter().map(|(name, value)| (*name, value)).collect();
    given
        .iter()
        .try_for_each(|(secret, value)| super::entering::writable(secret, value))?;
    let names: Vec<&str> = given.keys().copied().collect();
    let resolved = Resolved::of(ctx, Some(&manifest), register.installed())
        .changed(&changing)
        .entering(&names);
    match trying::login(ctx, (&manifest, register.installed()), &resolved) {
        Some(proof) => proof
            .tried(ctx, &given)
            .await
            .map(|tried| Some(tried.said())),
        None => Ok(None),
    }
}

/// Whether `changing` moves the VPN provider from one the operator chose.
fn leaves_a_provider(resolved: &Resolved, changing: &Changing<'_>) -> bool {
    changing.iter().any(|(setting, value)| {
        legacy::setting_key(setting) == Some(VPN_PROVIDER_KEY)
            && value.is_some()
            && resolved
                .setting(setting)
                .is_some_and(|held| !held.is_empty())
    })
}

/// Whether any part of the login `proof` proves is held.
fn signed_in(ctx: &Ctx, proof: Option<&Proof>) -> bool {
    let secrets = Stores::of(ctx).secrets;
    proof.is_some_and(|proof| {
        proof
            .parts()
            .iter()
            .any(|part| secrets.value(part).is_some())
    })
}

/// Each setting of `changing` given a value, as it is written on the command line.
fn written(changing: &Changing<'_>) -> Vec<String> {
    changing
        .iter()
        .filter_map(|(setting, value)| value.map(|value| format!("{setting}={value}")))
        .map(|given| crate::shell::typed(&given, HOST_OS))
        .collect()
}

/// Every value `asked` gives, by the secret it is given for.
///
/// # Errors
///
/// The refusal naming the first that is not given, is empty or spans lines.
pub(super) fn given<'a>(asked: &Asked<'a>) -> Result<Given<'a>, Box<Problem>> {
    let mut given = Given::new();
    for (&secret, value) in &asked.secrets {
        let value: &Entered = value.ok_or_else(|| Box::new(super::entering::unwritable(secret)))?;
        super::entering::writable(secret, value)?;
        given.insert(secret, value);
    }
    Ok(given)
}

/// Every service of `regenerates`, and every one that reads a secret `asked` gives.
pub(super) fn read_by(readers: &Readers, asked: &Asked<'_>, regenerates: &[String]) -> Vec<String> {
    let reading: Vec<_> = asked
        .secrets
        .keys()
        .filter_map(|secret| readers.secrets.get(*secret))
        .flatten()
        .cloned()
        .collect();
    let mut services = [regenerates.to_vec(), readers::services(&reading)].concat();
    services.sort();
    services.dedup();
    services
}

/// Keep `given` beside the environment file at `env` together with what `changing` moves, all
/// of it journalled first through `journalled`, which is handed what each secret
/// replaces.
///
/// # Errors
///
/// Where a store or the journal cannot be read or written; then none of it is kept.
pub(super) fn kept(
    ctx: &Ctx,
    env: &Path,
    (given, changing): (&Given<'_>, &Changing<'_>),
    journalled: &dyn Fn(&[Replacing]) -> Result<(), Failure>,
) -> Result<(), Failure> {
    let settings = env.with_file_name(SETTINGS);
    super::store::settled(&settings)?;
    let at = ctx.seconds();
    let keeping: Vec<Keeping<'_>> = given
        .iter()
        .map(|(name, value)| Keeping {
            name,
            value: value.as_str(),
            from: Source::Operator,
            at,
        })
        .collect();
    let moving: Moving = changing
        .iter()
        .map(|(name, value)| ((*name).to_owned(), value.map(str::to_owned)))
        .collect();
    kept_moving(
        &env.with_file_name(SECRETS),
        &keeping,
        &moving,
        ctx.seams.random.as_ref(),
        journalled,
    )?;
    super::store::settled(&settings)
}

/// Write every secrets file that reads one of `given` again.
///
/// # Errors
///
/// Where one cannot be written.
pub(super) fn reread(ctx: &Ctx, given: &Given<'_>) -> Result<(), Box<Problem>> {
    given
        .keys()
        .try_for_each(|secret| super::files::reread_now(ctx, &Holding::Store((*secret).to_owned())))
}

/// The provider moves, as `values` writes it on the command line, while the login held is for
/// the one before it; `parts` is what a login for it is made of.
fn provider_alone(values: &[String], parts: &[&str]) -> Problem {
    Problem::new(
        HALF_A_LOGIN,
        "The VPN login lemonfiber holds is for the provider you have now",
        "Nothing was changed. With another provider that login opens no tunnel, and everything \
         behind the VPN would stop.",
        Remedy::new("Give the new provider and its login together, so they are tried together")
            .with_detail(together(values, parts)),
    )
}

/// `name` is no part of the VPN login the settings of this act ask for.
fn no_part(name: &str, readers: &Readers) -> Problem {
    if readers.settings.contains_key(name) || super::own::is_core(name) {
        return Problem::new(
            UNWRITABLE_VALUE,
            format!("{name} is a setting, and no value was given for it"),
            "Nothing was changed. Only a secret is given by its name alone.",
            Remedy::new("Give its value with it")
                .with_detail(format!("lemonfiber settings set {name}=<value>")),
        );
    }
    if !readers.secrets.contains_key(name) {
        return super::entering::no_such(name);
    }
    Problem::new(
        A_SECRET,
        format!("{name} is no part of the VPN login these settings ask for"),
        "Nothing was changed. Only the parts of a VPN login are given together with settings, \
         because they are tried together.",
        Remedy::new("Enter it on its own")
            .with_detail(format!("lemonfiber settings secret {name}")),
    )
}

#[cfg(test)]
mod tests;
