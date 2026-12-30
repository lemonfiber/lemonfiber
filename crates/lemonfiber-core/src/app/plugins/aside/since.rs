//! What is stored while one version of a plugin is on in place of another that is kept: by the
//! version that came on, where it is taken off again, and by the stack's own service, where an
//! undo brings back a version that stands in its place.

use std::path::Path;

use crate::app::staying::holds_accounts;
use crate::app::Ctx;
use crate::config::store;
use crate::error::Problem;
use crate::plugin::{Installed, Placed};

use super::{coming, copy_of, left_for, state, Aside, Returning};

/// The mark of an act whose new version came on where the household reaches it.
const CAME_ON: &str = "came-on";

/// What becomes of what the version that came on stored, where the one before it is put back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app::plugins) enum Since {
    /// It goes: the act that brought the version on is the one that takes it off.
    Goes,
    /// It is kept where nothing puts it back: that act was cut off, and the household may have
    /// used that version since.
    Kept,
}

/// Mark that the version an act brings on in place of the one it keeps of `plugin` starts now
/// where the household reaches it.
///
/// # Errors
///
/// Where the mark could not be written.
pub(in crate::app::plugins) fn came_on(ctx: &Ctx, plugin: &str) -> Result<(), Box<Problem>> {
    let at = coming(ctx, plugin).ok_or_else(super::nowhere)?;
    Ok(store::write(&at.join(CAME_ON), "")?)
}

/// Each service `returning` puts the data of back which `now`, the version on, has none of and
/// the stack runs itself: the version that comes back stands in its place.
pub(in crate::app::plugins) fn taken_back(
    now: &Installed,
    returning: &Returning<'_>,
) -> Vec<String> {
    let aside = returning.aside;
    let in_place = |placed: &&Placed| {
        placed.replaces.as_ref() == Some(&placed.service)
            && aside.state.contains_key(&placed.service)
            && now.services.iter().all(|one| one.service != placed.service)
    };
    let services = aside.was.services.iter().filter(in_place);
    services.map(|placed| placed.service.clone()).collect()
}

/// Settle what the newer version of `aside`, whose containers are off, stored beneath `stack`
/// before its older data is put back: kept where `since` says so and that version had come on,
/// saying where, or that it could not be.
pub(super) async fn settled(ctx: &Ctx, aside: &Aside, (stack, since): (&Path, Since)) {
    let mark = coming(ctx, &aside.was.plugin).map(|at| at.join(CAME_ON));
    let Some(mark) = mark.filter(|at| at.is_file()) else {
        return;
    };
    if since == Since::Kept {
        if let Some(said) = kept(ctx, aside, stack).await {
            ctx.narrator.say(&said).await;
        }
    }
    let _ = std::fs::remove_file(mark);
}

/// Keep what each service whose older data comes back holds beneath `stack` now, where nothing
/// puts it back: what is said of it, or nothing where none of them holds anything.
async fn kept(ctx: &Ctx, aside: &Aside, stack: &Path) -> Option<String> {
    let into = left_for(ctx, &aside.was.plugin)?;
    let copied = copied(ctx, aside, stack, &into).await;
    if !matches!(copied, Ok(true)) {
        let _ = std::fs::remove_dir_all(&into);
    }
    let becomes = match copied {
        Ok(false) => return None,
        Ok(true) => format!(
            "is kept in {}, under state, where nothing puts it back: delete that directory once \
             you need nothing in it",
            into.display()
        ),
        Err(why) => format!("could not be kept and is gone: {}", why.meaning),
    };
    let accounts = if holds_accounts(&aside.was) {
        ". Accounts, passwords and limits are as they were before too, so somebody taken out of \
         the household in it since is in it again: look at who is"
    } else {
        ""
    };
    Some(format!(
        "what {} stored since {} came on {becomes}{accounts}",
        aside.was.plugin, aside.to.version
    ))
}

/// Copy what each service whose older data `aside` holds keeps beneath `stack` into `into`:
/// whether any of them held a file.
///
/// # Errors
///
/// Where any of it could not be read or written.
async fn copied(ctx: &Ctx, aside: &Aside, stack: &Path, into: &Path) -> Result<bool, Box<Problem>> {
    lemonfiber_platform::fs::private_directory(into, true)
        .map_err(|why| super::unwritten(into, &why))?;
    let every = aside.to.services.iter().chain(&aside.was.services);
    let named = |service: &String| every.clone().find(|one| one.service == *service);
    let mut held = false;
    for placed in aside.state.keys().filter_map(named) {
        let copy = copy_of(into, &placed.service);
        held |= !state::out(ctx, stack, placed, (&copy, ctx.stamp()))
            .await?
            .is_empty();
    }
    Ok(held)
}
