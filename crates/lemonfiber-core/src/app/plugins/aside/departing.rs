//! What an act on a plugin that was cut off kept, where the plugin leaves the machine: it may
//! be the only copy of what its services stored, so it is moved out of the way and not deleted.

use std::path::{Path, PathBuf};

use crate::app::putting_back::Noted;
use crate::app::staying::holds_accounts;
use crate::app::{record, Ctx};

use super::{coming, left_for, root, unlaid, Aside, ABOUT};

/// Take away the version kept of `plugin`, which is removed, and move what an act on it that
/// was cut off kept out of the way: what is said of that, where one was.
pub(in crate::app::plugins) fn forgotten(ctx: &Ctx, plugin: &str) -> Option<Noted> {
    if let Some(root) = root(ctx) {
        let _ = std::fs::remove_dir_all(root.join(plugin));
    }
    gone(ctx, plugin)
}

/// What removing `plugin` does with what an act on it that was cut off kept, before it does.
pub(in crate::app::plugins) fn leaving(ctx: &Ctx, plugin: &str) -> Option<Noted> {
    let kept = holding(ctx, plugin)?;
    let becomes = format!(
        "is moved from {} to another name beside it, out of the way, and is not deleted",
        kept.display()
    );
    Some(said(plugin, &kept, &becomes))
}

/// Move what an act on `plugin` that was cut off kept out of the way of every later act, or
/// take its directory away where that act had kept nothing yet: what is said of it.
pub(super) fn gone(ctx: &Ctx, plugin: &str) -> Option<Noted> {
    unlaid(ctx);
    let Some(kept) = holding(ctx, plugin) else {
        let _ = coming(ctx, plugin).map(std::fs::remove_dir_all);
        return None;
    };
    let into = left_for(ctx, plugin).unwrap_or_default();
    let moved = std::fs::rename(&kept, &into);
    let (at, becomes) = match moved {
        Ok(()) => (
            &into,
            format!("was moved to {} and is not deleted", into.display()),
        ),
        Err(why) => (
            &kept,
            format!(
                "is still in {}, since it could not be moved out of the way ({why}): move it \
                 somewhere else before anything else",
                kept.display()
            ),
        ),
    };
    Some(said(plugin, at, &becomes))
}

/// Where an act on `plugin` that was cut off keeps a version, where it had kept one.
fn holding(ctx: &Ctx, plugin: &str) -> Option<PathBuf> {
    coming(ctx, plugin).filter(|at| at.join(ABOUT).exists())
}

/// What is said of what an act on `plugin` that was cut off kept, which is at `at` and
/// `becomes`.
fn said(plugin: &str, at: &Path, becomes: &str) -> Noted {
    let aside = record::kept::<Option<Aside>>(Some(&at.join(ABOUT)));
    let version = aside
        .as_ref()
        .map_or_else(|| "one version".to_owned(), |one| one.was.version.clone());
    let accounts = if aside.is_some_and(|one| holds_accounts(&one.was)) {
        " and hold people who have left the household since"
    } else {
        ""
    };
    Noted {
        target: plugin.to_owned(),
        because: format!(
            "an update of it, or the undo of one, was cut off. What that kept, {version} with its \
             data, {becomes}. It may be the only copy of what {plugin} stored last. What is in \
             {plugin}'s own directory stays there: it may be older{accounts}, and installing \
             {plugin} again starts on it"
        ),
    }
}
