//! What is stored while one version of a plugin is on in place of another that is kept: by the
//! version that came on, where it is taken off again, and by the stack's own service, where an
//! undo brings back a version that stands in its place.

use std::path::{Path, PathBuf};

use crate::app::Ctx;
use crate::app::putting_back::Left;
use crate::app::staying::holds_accounts;
use crate::config::store;
use crate::error::Problem;
use crate::plugin::{Installed, Placed};

use super::{Aside, Returning, Said, coming, copy_of, left_for, state};

/// The mark of an act whose new version came on where the household reaches it. It names each
/// service whose data since stands still, or none where that is every one.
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

/// Each service `returning` puts the data of back, where this undoes an update: none otherwise.
pub(in crate::app::plugins) fn returned_to(returning: Option<&Returning<'_>>) -> Vec<String> {
    let kept = returning.map(|returning| returning.aside.state.keys());
    kept.into_iter().flatten().cloned().collect()
}

/// What the version that came on stored that could not be kept, before the older data is put
/// over it.
pub(super) struct Unsaved {
    /// The mark of the act, which stays while any of it stands.
    mark: PathBuf,
    /// Each service that holds some of it.
    services: Vec<String>,
    /// Why it could not be.
    why: String,
}

/// Settle what the newer version of `aside`, whose containers are off, stored beneath `stack`
/// before its older data is put back: kept where `since` says so and that version had come on or
/// that cannot be told, saying where. What could not be kept is answered, for
/// [`Unsaved::settled`]. What lies in a directory no version says anything of is not looked at
/// here: it is put aside whatever is answered.
pub(super) async fn settled(
    ctx: &Ctx,
    aside: &Aside,
    (stack, since): (&Path, Since),
) -> Option<Unsaved> {
    let mark = coming(ctx, &aside.was.plugin)?.join(CAME_ON);
    if since == Since::Goes {
        let _ = tokio::fs::remove_file(mark).await;
        return None;
    }
    let marked = match tokio::fs::read_to_string(&mark).await {
        Ok(marked) => marked,
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return None,
        Err(why) => {
            ctx.narrator.say(&unread(aside, &mark, &why)).await;
            String::new()
        }
    };
    let mut services: Vec<String> = marked.lines().map(str::to_owned).collect();
    if services.is_empty() {
        services = aside.state.keys().cloned().collect();
    }
    match kept(ctx, aside, (stack, &services)).await {
        Ok(said) => {
            if let Some(said) = said {
                ctx.narrator.say(&said).await;
            }
            let _ = tokio::fs::remove_file(mark).await;
            None
        }
        Err(why) => Some(Unsaved {
            mark,
            services,
            why: why.meaning,
        }),
    }
}

/// What is said where whether the newer version of `aside` had come on cannot be read off `mark`
/// for `why`: it is taken to have.
fn unread(aside: &Aside, mark: &Path, why: &std::io::Error) -> String {
    format!(
        "whether {} {} had started where the household reaches it cannot be read from {}: {why}. \
         So everything its services store now is kept, as though it had",
        aside.to.plugin,
        aside.versions().1,
        mark.display()
    )
}

impl Unsaved {
    /// Say what became of it, `unreturned` being what of the older data of `aside` could not be
    /// put back: what that data went over is gone, and the rest stays marked for the next act
    /// to keep.
    pub(super) async fn settled(self, ctx: &Ctx, aside: &Aside, unreturned: &[Left]) {
        let stands = |service: &String| unreturned.iter().any(|one| one.target == *service);
        let (standing, gone): (Vec<_>, Vec<_>) = self.services.into_iter().partition(stands);
        let (why, since) = (self.why, format!("{} came on", aside.versions().1));
        if !gone.is_empty() {
            ctx.narrator
                .say(&format!(
                    "what {} stored since {since} could not be kept and is gone: {why}{}",
                    gone.join(", "),
                    accounts(aside)
                ))
                .await;
        }
        if standing.is_empty() {
            let _ = tokio::fs::remove_file(self.mark).await;
            return;
        }
        let _ = store::write(&self.mark, &standing.join("\n"));
        ctx.narrator
            .say(&format!(
                "what {} stored since {since} could not be kept yet: {why}. The data from before \
                 could not be put back over it either, so the next act on the stack tries both \
                 again",
                standing.join(", ")
            ))
            .await;
    }
}

/// Keep what each of `services` holds beneath `stack` now, where nothing puts it back: what is
/// said of it, or nothing where none of them holds anything.
///
/// # Errors
///
/// Where any of it could not be read or written, with nothing kept.
async fn kept(
    ctx: &Ctx,
    aside: &Aside,
    (stack, services): (&Path, &[String]),
) -> Result<Option<String>, Box<Problem>> {
    let into = left_for(ctx, &aside.was.plugin).ok_or_else(super::nowhere)?;
    let copied = copied(ctx, aside, (stack, services), &into).await;
    if !matches!(copied, Ok(true)) {
        let _ = tokio::fs::remove_dir_all(&into).await;
    }
    Ok(copied?.then(|| {
        format!(
            "what {} stored since {} came on is kept in {}, under state, where nothing puts it \
             back: delete that directory once you need nothing in it{}",
            aside.was.plugin,
            aside.versions().1,
            into.display(),
            accounts(aside)
        )
    }))
}

/// What is said of the household the older data of `aside` brings back, where it holds accounts.
fn accounts(aside: &Aside) -> &'static str {
    if holds_accounts(&aside.was) {
        ". Accounts, passwords and limits are as they were before too, so somebody taken out of \
         the household in it since is in it again: look at who is"
    } else {
        ""
    }
}

/// Copy what each of `services` keeps beneath `stack` into `into`, but what lies in a directory
/// no version says anything of, which is put aside whole: whether any of them held a file.
///
/// # Errors
///
/// Where any of it could not be read or written.
async fn copied(
    ctx: &Ctx,
    aside: &Aside,
    (stack, services): (&Path, &[String]),
    into: &Path,
) -> Result<bool, Box<Problem>> {
    super::made(into)?;
    let every = aside.to.services.iter().chain(&aside.was.services);
    let named = |service: &String| every.clone().find(|one| one.service == *service);
    let said = Said::of([&aside.was, &aside.to], stack).without_the_unsaid();
    let mut held = false;
    for placed in services.iter().filter_map(named) {
        let copy = copy_of(into, &placed.service);
        held |= !state::out(ctx, stack, (placed, &said), (&copy, ctx.stamp()))
            .await?
            .trees
            .is_empty();
    }
    Ok(held)
}
