//! What undoing an update of a plugin is refused with.

use std::path::PathBuf;

use crate::app::engine::shortfalls;
use crate::error::codes::undo::CANNOT_SUCCEED;
use crate::error::{Problem, Remedy};
use crate::journal::Change;
use crate::plugin::{Installed, Update, told_apart};

/// The last update of `plugin` cannot be undone for `why`, with nothing changed.
pub(in crate::app::plugins) fn cannot(
    plugin: &str,
    why: &str,
    remedy: impl Into<String>,
) -> Box<Problem> {
    Box::new(Problem::new(
        CANNOT_SUCCEED,
        format!("The update of {plugin} cannot be undone"),
        format!("{why}. Nothing was changed."),
        Remedy::new(remedy),
    ))
}

/// The last update of `plugin` cannot be undone, since `name` was replaced after it and only
/// the data that would go back holds the older one: not before that replacement is, where it
/// is `returnable`, and not any more otherwise.
pub(super) fn replaced_since(plugin: &str, name: &str, returnable: bool) -> Box<Problem> {
    let why = format!(
        "{name} was replaced after the update, and only the data that would go back holds the \
         older one, so nothing could sign in with the one held now"
    );
    if returnable {
        let first = "Undo that replacement first, then undo the update";
        return cannot(plugin, &why, first);
    }
    let why = format!(
        "{why}. That replacement cannot be undone any more: it was replaced again since, or left \
         the change record. So this update cannot be undone any more either"
    );
    cannot(plugin, &why, from_source(plugin))
}

/// What brings a version of `plugin` on that is not kept.
pub(super) fn from_source(plugin: &str) -> String {
    format!(
        "Install the version you want with lemonfiber plugin update {plugin} and its source. An \
         earlier one starts on the data {plugin} has now, which it may not be able to read: \
         undo that update where it does not work"
    )
}

/// [`from_source`] where the version before is kept still, what that costs said first.
fn past_the_kept(plugin: &str) -> String {
    format!(
        "Any update of {plugin}, the one named here among them, replaces the version kept and the \
         older data kept with it. {}",
        from_source(plugin)
    )
}

/// Refuse to put `was`, the version `change` replaced with `now`, back where it was
/// `withdrawn` since.
///
/// # Errors
///
/// Why it was withdrawn, where it was.
pub(super) fn withdrawn_since(
    change: &Change,
    (was, now): (&Installed, &Installed),
    withdrawn: Option<&str>,
) -> Result<(), Box<Problem>> {
    let Some(why) = withdrawn else {
        return Ok(());
    };
    let why = format!(
        "{} {} was withdrawn: {why}",
        was.plugin,
        told_apart(was, now).0
    );
    Err(cannot(&change.target, &why, from_source(&was.plugin)))
}

/// What `account` leaves of a plugin whose version could not be put back whole.
fn unwhole(account: &Update) -> String {
    let back = account.install.reversed.clone().unwrap_or_default();
    let left = back
        .left
        .iter()
        .map(|one| format!("{}: {}", one.target, one.because));
    let stopped = format!("{} stays stopped", account.interrupts.join(", "));
    let stopped =
        (!crate::app::plugins::reversing::stands(&back, &account.plugin)).then_some(stopped);
    left.chain(stopped).collect::<Vec<_>>().join("; ")
}

/// The data of before `change` is back with people in it who were removed since, and neither
/// they nor that data could be taken away again: `shut`, which leads the household there,
/// stays stopped.
fn kept_out(change: &Change, account: &Update, shut: &[String]) -> Problem {
    let plugin = &account.plugin;
    let named = shut.iter().flat_map(|one| ["--service", one.as_str()]);
    let start: Vec<&str> = [crate::PRODUCT, "up"].into_iter().chain(named).collect();
    Problem::new(
        CANNOT_SUCCEED,
        format!(
            "The household cannot come in: {} is stopped",
            shut.join(" and ")
        ),
        format!(
            "Undoing the update of {} put its data of before back, with which somebody could \
             come in who must stay out, and {plugin} {} could not be put back whole: {}. So that \
             nobody does, what leads the household there stays stopped.",
            change.target,
            account.from,
            unwhole(account)
        ),
        Remedy::new(format!(
            "Fix what stands in the way, then start it again. The command puts {plugin} {} and \
             its data back first, in which nobody removed is, and starts nothing while it cannot",
            account.from
        ))
        .with_detail(start.join(" ")),
    )
    .with_detail(account.stopped.clone().unwrap_or_default())
}

/// The version `change` replaced was put back on and did not hold, as `account` says: `shut`
/// stays stopped for it, and where it `is_lasting` no other try ends otherwise. Each of `unsaid`
/// was left as the newer version had it, which may be why.
pub(super) fn unheld(
    change: &Change,
    account: &Update,
    (shut, is_lasting): (&[String], bool),
    unsaid: &[PathBuf],
) -> Problem {
    if !shut.is_empty() {
        return kept_out(change, account, shut);
    }
    let why = account.stopped.clone().unwrap_or_else(|| {
        let install = &account.install;
        format!(
            "a proof it declares, or a check of the stack, did not hold on it: {}",
            shortfalls(&install.proofs, install.verified.as_ref()).join("; ")
        )
    });
    let plugin = &account.plugin;
    let on = match account
        .restored
        .as_ref()
        .map(|one| (one.placed, one.running))
    {
        Some((true, true)) => format!(
            "{plugin} {} is on again, with its data, so nothing was changed",
            account.from
        ),
        Some((true, false)) => format!(
            "{plugin} {} is in place again with its data, and its containers are not running",
            account.from
        ),
        _ => format!(
            "{plugin} {} could not be put back whole: {}. The next command tries again",
            account.from,
            unwhole(account)
        ),
    };
    let next = if is_lasting {
        past_the_kept(plugin)
    } else {
        "Read why it did not hold, fix that, then undo the update again".to_owned()
    };
    let held = format!("{} was put back on and did not hold. {on}.", account.to);
    let refused = |said: String| {
        let summary = format!("The update of {} was not undone", change.target);
        Problem::new(CANNOT_SUCCEED, summary, said, Remedy::new(next)).with_detail(why)
    };
    if unsaid.is_empty() {
        return refused(held);
    }
    let named: Vec<String> = unsaid.iter().map(|at| at.display().to_string()).collect();
    refused(format!(
        "{held} {plugin} does not say whose files lie in {}, so the undo left that as {} had it, \
         and {} may not be able to read it.",
        named.join(" and "),
        account.from,
        account.to
    ))
    .or_try(Remedy::new(format!(
        "Or update {plugin} to a version that says whose files lie there: an undo of the update \
         after that puts back what is the service's own"
    )))
}
