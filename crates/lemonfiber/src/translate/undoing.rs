use lemonfiber_core::app::Command;
use lemonfiber_core::app::putting_back::Agreed;
use lemonfiber_core::instant::Instant;

/// Putting back the run stamped `at`, its files agreed to where the command line said `yes`.
pub(crate) const fn undoing(at: Instant, yes: bool) -> Command {
    Command::Undo {
        run: Some(at),
        agreed: if yes {
            Agreed::Standing
        } else {
            Agreed::Unasked
        },
    }
}

#[cfg(test)]
mod tests;
