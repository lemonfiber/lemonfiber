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

    witness(&ctx, "plex", "media.serve", None).nonconforming("playing", "the answer did not read");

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
