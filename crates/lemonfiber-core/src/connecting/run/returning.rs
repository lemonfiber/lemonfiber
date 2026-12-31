//! The server lemonfiber runs taking its place again.
//!
//! Its administrator's password is not with the filler while the line to somebody's own server
//! may still stand, wherever this is cut off: the filler holds nothing from before the line goes
//! until that server itself answers. Nothing else in the stack reaches either of the two until
//! what the services beside it hold for the one that is left is gone. Until then the record says
//! that it is returning, which the next time the stack is wired finishes.

use super::{
    beside, changed, recorded, started, starting_over, Candidate, Connected, Reach, DOING,
};
use crate::app::credentials::pending::pending;
use crate::app::targets::connected::still;
use crate::app::targets::forget_secret;
use crate::app::{record, targets, Ctx};
use crate::config::paths::CONNECTED;
use crate::connecting::refusing;
use crate::error::{Diagnose as _, Problem};
use crate::patience::RESTART;
use crate::ports::service::Connecting as _;

/// Start the server lemonfiber runs in the place of the connected one, start the request
/// service over where that was agreed to, and forget the connection, the password of the
/// account lemonfiber had there and the path that server knew the media folder under.
///
/// # Errors
///
/// Why it could not, which leaves the rest for the next run.
pub(super) async fn left(ctx: &Ctx, candidate: &Candidate) -> Result<(), Box<Problem>> {
    let theirs = returning(ctx, candidate, None)?;
    back(ctx, candidate, theirs).await
}

/// [`left`], where no other run was let in or asked for an account there since the record was
/// `seen`; the connection goes on standing otherwise.
///
/// # Errors
///
/// As [`left`].
pub(super) async fn left_as_seen(
    ctx: &Ctx,
    candidate: &Candidate,
    seen: &Connected,
) -> Result<(), Box<Problem>> {
    let theirs = returning(ctx, candidate, Some(seen))?;
    back(ctx, candidate, theirs).await
}

/// Finish leaving the server with the id `theirs`, where one is left.
async fn back(
    ctx: &Ctx,
    candidate: &Candidate,
    theirs: Option<String>,
) -> Result<(), Box<Problem>> {
    let Some(theirs) = theirs else {
        return Ok(());
    };
    started(ctx, candidate).await?;
    answers_again(ctx, candidate, &theirs).await?;
    Box::pin(beside::let_go(ctx, candidate)).await?;
    Box::pin(starting_over::gone_back(ctx)).await?;
    let there = crate::config::CONNECTED_SERVER_PASSWORD_KEY;
    for setting in [there.to_owned(), pending(there)] {
        forget_secret(ctx, &setting, DOING).map_err(|why| Box::new(why.problem()))?;
    }
    crate::settings::noted(ctx, crate::settings::own::MEDIA_FOLDER_THERE, None)?;
    changed(ctx, &mut |connected| connected.reach = Reach::Opening)?;
    started(ctx, candidate).await?;
    record::changed::<Option<Connected>>(ctx, CONNECTED, &mut |kept| *kept = None)?;
    handed_back(ctx)
}

/// Whether a connection was ended on this machine: a record of one is kept, and it names none.
pub(crate) fn ended(ctx: &Ctx) -> bool {
    targets::beside_env(ctx, CONNECTED).is_some_and(|at| at.is_file())
        && matches!(recorded(ctx), Ok(None))
}

/// Have the connection a backup put back, which was ended on this machine since, stand as one
/// that is left: nothing is handed over or asked for it, and the next time the stack is wired
/// the server lemonfiber runs takes its place again.
///
/// # Errors
///
/// Why that could not be written down.
pub(crate) fn not_brought_back(ctx: &Ctx) -> Result<(), Box<Problem>> {
    record::changed::<Option<Connected>>(ctx, CONNECTED, &mut |kept| {
        if let Some(connected) = kept {
            (connected.returning, connected.reach) = (true, Reach::Apart);
            connected.code = None;
        }
    })
}

/// Take from the filler whatever it signs in with, and write down that the server lemonfiber
/// runs takes its place again; the id of the one that is left, nothing where none is. Where the
/// record was `seen` before, one that says by now that another account was asked for or made
/// there is not left.
fn returning(
    ctx: &Ctx,
    candidate: &Candidate,
    seen: Option<&Connected>,
) -> Result<Option<String>, Box<Problem>> {
    let unwritten = |why: String| candidate.unwritten(&why);
    let _still = still(ctx).map_err(unwritten)?;
    let as_seen = |one: &Connected| {
        seen.is_none_or(|seen| one.account == seen.account && one.letting_in == seen.letting_in)
    };
    let Some(connected) = recorded(ctx)?.filter(as_seen) else {
        return Ok(None);
    };
    let theirs = connected.server.id.clone();
    candidate
        .server
        .withhold_upstream(ctx, &theirs)
        .map_err(unwritten)?;
    record::keep(
        targets::beside_env(ctx, CONNECTED).as_deref(),
        &Some(Connected {
            returning: true,
            reach: Reach::Apart,
            code: None,
            ..connected
        }),
    )?;
    Ok(Some(theirs))
}

/// Wait until another server than `theirs` answers the filler, within the time a service
/// starting again is given.
async fn answers_again(ctx: &Ctx, candidate: &Candidate, theirs: &str) -> Result<(), Box<Problem>> {
    let another = RESTART
        .until(
            || async {
                match candidate.asked(ctx).await {
                    Ok(adapter) => adapter.who().await.is_ok_and(|one| one.id != theirs),
                    Err(_) => false,
                }
            },
            |another| *another,
        )
        .await;
    if another {
        Ok(())
    } else {
        Err(Box::new(refusing::not_back(candidate.server.name())))
    }
}

/// Hand the filler the password of the server lemonfiber runs, where it holds one and no other
/// server is connected.
pub(super) fn handed_back(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let ours = Candidate::here(ctx)?;
    ours.server
        .recorded_password(ctx)
        .map_or(Ok(()), |password| ours.server.hand_upstream(ctx, &password))
        .map_err(|why| ours.unwritten(&why))
}

#[cfg(test)]
mod tests;
