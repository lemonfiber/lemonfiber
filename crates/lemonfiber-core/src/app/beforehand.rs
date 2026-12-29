//! What every command that reaches a stack settles before it is routed.

use crate::error::Problem;

use super::rehearsal::Rehearsal;
use super::{boot, credentials, plugins, Command, Ctx};

/// Say what a failed restart left, take away the files a removal left in the place of a
/// service's directories, put back an update of a plugin that was cut off, and settle which of two credentials a service takes, before `command`.
///
/// # Errors
///
/// Where an update that was cut off could not be put back and `command` starts or writes
/// something of the stack. A backup goes ahead, saying what stands half-way in it.
pub(super) async fn settled(command: &Command, ctx: &Ctx) -> Result<(), Box<Problem>> {
    // What a failed restart left, said before the answer to whatever was actually
    // asked for — and once, however many commands follow it. A boot that failed at
    // four in the morning has nobody to tell, so the only moment it can reach the
    // operator is the next one they are present at, and that is any command at all
    // rather than a particular one. The run a login starts is excluded: it is the
    // thing being reported on, not somebody arriving to be told.
    if !matches!(command, Command::AtBoot) {
        boot::reported(ctx).await;
    }
    if !(ctx.dry_run || is_looking(command)) {
        crate::uninstall::in_place::settled(ctx).await;
    }
    if is_acting(command) {
        plugins::aside::mended(ctx).await?;
    }
    if matches!(command, Command::Backup { .. }) {
        plugins::aside::halfway(ctx).await;
    }
    // Before anything signs in with a credential lemonfiber minted: a rotation that
    // stopped part-way left its replacement beside it, and which of the two the
    // service takes is settled here so every command after it signs in with that one.
    credentials::pending::settled(ctx).await;
    Ok(())
}

/// Whether `command` changes nothing: a read, and a removal nobody has agreed to yet.
fn is_looking(command: &Command) -> bool {
    match command {
        Command::Uninstall(asked) => !asked.goes_ahead(),
        Command::Forget { confirm, unseen } => !confirm && unseen.is_none(),
        other => other.asked().rehearsal == Rehearsal::Reads,
    }
}

/// Whether `command` starts or writes something of the stack: every command but a read, but
/// one that only takes something away, which is how a plugin that cannot be put back is
/// left, but a backup, which holds what is there, but a restore, which settles it itself where
/// it is not of everything, and but the start of a boot, which puts an update that was cut off
/// back itself once the engine it waits for answers.
fn is_acting(command: &Command) -> bool {
    let settles_none = matches!(
        command,
        Command::Down(_)
            | Command::Halt(_)
            | Command::Uninstall(_)
            | Command::Forget { .. }
            | Command::Backup { .. }
            | Command::Restore(_)
            | Command::AtBoot
            | Command::Plugins(plugins::Asked::Remove { .. })
    );
    !settles_none && command.asked().rehearsal != Rehearsal::Reads
}
