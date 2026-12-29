//! What a start leaves out of the record of the forms this machine runs, where it names
//! fewer than the start before it.

use std::collections::BTreeSet;

use crate::app::Ctx;
use crate::model::LifecycleReport;
use crate::stack::compose::Action;

/// What a start of `forms` stops lemonfiber looking after, with the start that keeps it, read
/// before that start is written down. Nothing where the start was not carried out, where none
/// came before it or the stack was stopped since, or where `forms` hold all the one before
/// held.
pub(crate) fn narrowed(
    ctx: &Ctx,
    action: &Action,
    forms: &[String],
    report: &LifecycleReport,
) -> Option<String> {
    let returning = super::load(ctx);
    if !super::carried(ctx, report) || action != &Action::Up || returning.halted() {
        return None;
    }
    let earlier = returning.last_started()?;
    let (was, now) = (profiles(ctx, earlier)?, profiles(ctx, forms)?);
    (!was.is_subset(&now)).then(|| {
        let keeping = keeping(earlier, forms, now.is_subset(&was));
        said(forms, &keeping, &unscheduled(ctx, &was, &now))
    })
}

/// Every profile `forms` hold, those of the plugins joining them among them.
fn profiles(ctx: &Ctx, forms: &[String]) -> Option<BTreeSet<String>> {
    let (_, plan) = crate::app::engine::resolved(ctx, forms).ok()?;
    Some(plan.profiles.into_iter().collect())
}

/// The forms that hold what `earlier` and `forms` hold: `earlier` alone where it `covers`
/// them, and none, which is every form, where it names none.
fn keeping(earlier: &[String], forms: &[String], covers: bool) -> Vec<String> {
    let mut keeping = earlier.to_vec();
    if !covers {
        keeping.extend(forms.iter().filter(|form| !earlier.contains(form)).cloned());
    }
    keeping
}

/// The name of each service run at set times in a profile of `was` that is not in `now`.
fn unscheduled(ctx: &Ctx, was: &BTreeSet<String>, now: &BTreeSet<String>) -> Vec<String> {
    let installed = crate::app::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default();
    crate::scheduled::of(ctx, &installed)
        .into_iter()
        .filter(|one| was.contains(&one.profile) && !now.contains(&one.profile))
        .map(|one| one.name)
        .collect()
}

/// That lemonfiber goes by `forms` alone, that each of `unscheduled` is not run any more, and
/// the start of `keeping` that has it go by all of them.
fn said(forms: &[String], keeping: &[String], unscheduled: &[String]) -> String {
    let runs = if unscheduled.is_empty() {
        String::new()
    } else {
        format!(" It no longer runs {}.", unscheduled.join(", "))
    };
    let command = ["lemonfiber", "up"]
        .into_iter()
        .chain(keeping.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "What ran before keeps running, but lemonfiber now only looks after {}: that's what it \
         starts after a reboot and what it runs at set times.{runs} To have it look after what \
         ran before as well, run {command}.",
        forms.join(", ")
    )
}

#[cfg(test)]
mod tests;
