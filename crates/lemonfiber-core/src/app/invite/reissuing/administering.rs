//! Giving another administrator of the media server a new password, shown to the operator once.
//!
//! A server that switches no administrator off has the right taken away while the password is
//! set. That the account is owed it is written down first, by its id, and taken off the record
//! only once it is known to have it: a reset cut off in between is finished by the same
//! command, which gives the right back.

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_manifest::Manifest;

use super::refusals::would_not_reset;
use super::{signed_out, would_sign_out, Password, Unfinished};
use crate::app::Ctx;
use crate::instant::Instant;
use crate::model::{AdministratorReset, OncePassword};
use crate::ports::service::Member;

/// One administrator's reset, everything about it read and nothing changed yet.
pub(super) struct Reset<'r> {
    /// The media server.
    pub(super) server: &'r dyn source::Fills,
    /// The stack.
    pub(super) manifest: &'r Manifest,
    /// Whose account.
    pub(super) member: Member,
    /// Since when a reset that was cut off owes the account its right.
    pub(super) owed: Option<Instant>,
    /// Whether a device of theirs is lost.
    pub(super) lost: bool,
}

impl Reset<'_> {
    /// Set a new random password and say it, or where `rehearsed` say what would come of it.
    ///
    /// # Errors
    ///
    /// Where the account's right cannot be written down as owed, and then nothing changed, and
    /// where the media server would not finish; each with what became of the password it had.
    pub(super) async fn run(
        self,
        ctx: &Ctx,
        rehearsed: bool,
    ) -> Result<AdministratorReset, Unfinished> {
        let Self {
            server,
            manifest,
            member,
            owed,
            lost,
        } = self;
        if rehearsed {
            return Ok(AdministratorReset {
                name: member.name,
                password: None,
                restored: false,
                signed_out: would_sign_out(ctx, manifest, (lost, true)),
                rehearsed,
            });
        }
        let before = |why| Password::Kept.after(why);
        let drawn = super::handing::drawn(ctx, false).map_err(before)?;
        let now = ctx.stamp();
        crate::accesses::noted(ctx, &member, &mut |access| {
            access.owed = access.owed.or(Some(now));
            access.reset = Some(now);
        })
        .map_err(before)?;
        crate::screening::leaving(ctx, manifest, &member.id).await;
        let fillers = crate::app::targets::fillers_here(ctx, manifest);
        let declining = super::declining::asked(ctx, &fillers).await;
        super::renewing::lifted(server, declining.as_deref(), &member).await;
        if server
            .reset(&member.id, drawn.password(), true)
            .await
            .is_err()
        {
            let kept = still_administers(server, &member).await;
            if kept {
                paid(ctx, &member);
            }
            let why = would_not_reset(&member.name, kept);
            return Err(Password::NotKnown.after(Box::new(why)));
        }
        paid(ctx, &member);
        crate::screening::grants::forgotten(ctx, &member.id);
        Ok(AdministratorReset {
            password: Some(OncePassword::shown(drawn.password())),
            restored: owed.is_some() && !member.access.administrator,
            signed_out: signed_out(ctx, manifest, &member.id, lost).await,
            name: member.name,
            rehearsed,
        })
    }
}

/// Take the right `member` is owed off the record, now that the account has it. One that could
/// not be written stays owed, which the next reset or the doctor's reading settles.
fn paid(ctx: &Ctx, member: &Member) {
    let _ = crate::accesses::noted(ctx, member, &mut |access| access.owed = None);
}

/// Whether the media server says that `member` is an administrator now.
async fn still_administers(server: &dyn source::Fills, member: &Member) -> bool {
    server.household().await.is_ok_and(|household| {
        household
            .iter()
            .any(|held| held.id == member.id && held.access.administrator)
    })
}
