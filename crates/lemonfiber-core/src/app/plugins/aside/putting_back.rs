//! Putting back what an update kept of the version it replaced: what its services keep, and what
//! its plugin shipped.

use std::path::Path;

use super::{Aside, SHIPPED, Said, coming, copied, copy_of, gone, state, unwritten};
use crate::app::Ctx;
use crate::app::putting_back::{Left, Noted};
use crate::config::store::Failure;
use crate::error::Problem;
use crate::plugin::Installed;

/// Put back what `aside` kept of what its services keep: each that could not be, with why. What
/// lies in a directory no version says anything of is put aside first.
pub(super) async fn returned(ctx: &Ctx, aside: &Aside, stack: &Path) -> Vec<Left> {
    let kept = coming(ctx, &aside.was.plugin).unwrap_or_default();
    let mut missing = Vec::new();
    let said = Said::of([&aside.was, &aside.to], stack);
    for (service, held) in &aside.state {
        let copy = copy_of(&kept, service);
        let unsaid = state::Unsaid::Aside(state::aside_for(stack, service, aside.stamp));
        if let Err(why) = state::back(ctx, stack, (service, held), &copy, (&said, &unsaid)).await {
            missing.push(Left {
                target: service.clone(),
                because: format!("its data from before the update could not be put back: {why}"),
            });
        }
    }
    missing
}

/// The version `aside` kept, as it is put back on: with a mount for what was carried out of a
/// volume it had while the newer one ran, and on record as that.
///
/// # Errors
///
/// What is left where it would start without those files, or cannot be put on record so.
pub(super) fn seeing(ctx: &Ctx, aside: &Aside, stack: &Path) -> Result<Installed, Left> {
    let left = |why: Box<Problem>| Left {
        target: aside.was.plugin.clone(),
        because: format!("it is not put on: {}", why.summary),
    };
    let seeing = crate::app::plugins::bringing_along::with_what_came_along(ctx, &aside.was, stack);
    let seeing = seeing.map_err(left)?;
    if seeing != aside.was {
        let mut register = crate::app::plugins::read(ctx).map_err(left)?;
        register.replace(seeing.clone());
        crate::app::record::keep(crate::app::plugins::kept_at(ctx).as_deref(), &register)
            .map_err(left)?;
    }
    Ok(seeing)
}

/// What is said of each directory of `aside`'s services no version says anything of whose files
/// were put aside before the older ones came back.
pub(super) fn put_aside(aside: &Aside, stack: &Path) -> Vec<Noted> {
    let said = Said::of([&aside.was, &aside.to], stack);
    let mut noted = Vec::new();
    for service in aside.state.keys() {
        let own = crate::plugin::mount_tree(stack, service);
        let into = state::aside_for(stack, service, aside.stamp);
        for at in &said.unsaid {
            let Ok(one) = at.strip_prefix(&own) else {
                continue;
            };
            let here = state::beside(&into, at);
            let here = here.symlink_metadata().is_ok().then_some(here);
            let put = state::put_aside(&into, one);
            let put = put.map(|put| put.into_iter().chain(here).collect::<Vec<_>>());
            let to = match put {
                Ok(put) if put.is_empty() => continue,
                Ok(put) => {
                    let put: Vec<String> = put.iter().map(|to| to.display().to_string()).collect();
                    put.join(" and ")
                }
                Err(why) => format!(
                    "{}, which could not be read just now ({why})",
                    into.display()
                ),
            };
            noted.push(Noted {
                target: service.clone(),
                because: format!(
                    "{} does not say whose files lie in {}, so what was in it when the update \
                     was put back is not deleted: it is in {} now. Delete that once \
                     you miss nothing",
                    aside.was.plugin,
                    at.display(),
                    to
                )
                .into(),
            });
        }
    }
    noted
}

/// Put back what `aside` kept of what its plugin shipped: why it could not be, where it was not.
pub(super) fn reshipped(ctx: &Ctx, aside: &Aside) -> Option<Left> {
    let kept = coming(ctx, &aside.was.plugin).unwrap_or_default();
    let shipped = crate::app::plugins::kept::root(ctx, &aside.was.plugin).unwrap_or_default();
    let back = replaced(&kept.join(SHIPPED), &shipped);
    back.err().map(|why| Left {
        target: aside.was.plugin.clone(),
        because: format!("what it shipped could not be put back: {why}"),
    })
}

/// Copy everything beneath `from` into `into`, in place of what is there.
///
/// # Errors
///
/// Where what is there could not be taken away, or anything not be copied.
fn replaced(from: &Path, into: &Path) -> Result<(), Failure> {
    gone(into).map_err(|why| unwritten(into, &why))?;
    copied(from, into)
}
