//! The plugins asked nothing over a contract, since they answered outside it.
//!
//! What a run could not do through such a plugin reads as skipped where it would have been
//! done. This says why, once for each plugin and capability, with what lets it answer again.

use super::Ctx;
use crate::seed::{State, Wiring};

/// Each answer outside a contract kept against a plugin, one this run drew included.
pub(super) fn kept(ctx: &Ctx) -> Vec<Wiring> {
    crate::app::plugins::nonconforming(ctx)
        .iter()
        .map(|one| {
            Wiring::settled(
                format!("{} over {}", one.plugin, one.capability),
                State::Failed { detail: one.said() },
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::kept;
    use crate::app::plugins::conformance::witness;
    use crate::seed::State;

    /// **A run says which plugin is asked nothing, why, since when and the command that lets
    /// it answer again**, and nothing where nothing is kept.
    #[test]
    fn each_plugin_asked_nothing_is_named_with_why_since_when_and_the_command() {
        let dir = lemonfiber_fixtures::scratch::Scratch::new("seed-outside");
        let env = dir.join(".env");
        let mut ctx = crate::test_support::a_context().holding(dir).build();
        ctx.settings.env_file = Some(env);
        assert!(kept(&ctx).is_empty());

        witness(&ctx, "plex", "media.serve").nonconforming("playing", "the answer did not read");

        let said = kept(&ctx);
        let [one] = said.as_slice() else {
            unreachable!("one plugin is kept: {said:?}")
        };
        assert_eq!(one.connection, "plex over media.serve");
        let State::Failed { detail } = &one.state else {
            unreachable!("it reads as failed: {one:?}")
        };
        for part in [
            "playing",
            "the answer did not read",
            "lemonfiber plugin prove plex",
            &ctx.stamp().said(),
        ] {
            assert!(detail.contains(part), "{part}: {detail}");
        }
    }
}
