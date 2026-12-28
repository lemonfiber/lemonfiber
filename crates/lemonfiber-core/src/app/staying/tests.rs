use std::sync::Arc;

use lemonfiber_fixtures::http::Fake;

use super::{Out, Staying};
use crate::config::Settings;
use crate::ports::service::Member;
use crate::test_support::{a_context, env_at, media};

/// Somebody known as `id`, with their account switched off where `disabled`.
fn somebody(id: &str, disabled: bool) -> Member {
    let mut member = media::member(id, id, true);
    member.access.disabled = disabled;
    member
}

/// Somebody known as `id` and called `name`, who administers the server.
fn administrator(id: &str, name: &str) -> Member {
    let mut member = media::member(id, name, true);
    member.access.administrator = true;
    member
}

#[test]
fn whoever_was_not_in_the_household_is_told_from_whoever_was() {
    let staying = Staying {
        now: Some(vec![somebody("in", false), somebody("off", true)]),
        removed: vec!["removed".to_owned(), "in".to_owned()],
    };

    for (member, out) in [
        (somebody("in", false), None),
        (somebody("off", false), Some(Out::Off)),
        (somebody("off", true), None),
        (somebody("removed", false), Some(Out::Removed)),
        (somebody("gone", false), Some(Out::Gone)),
        (somebody("gone", true), None),
        (administrator("other", "bob"), Some(Out::Gone)),
        (administrator("own", "Admin"), None),
    ] {
        assert_eq!(staying.out(&member), out, "{member:?}");
    }
    assert!(!staying.tells_nobody_apart());
}

#[test]
fn where_the_service_did_not_say_only_whoever_is_noted_is_told_apart() {
    let staying = Staying {
        now: None,
        removed: vec!["removed".to_owned()],
    };

    assert_eq!(staying.out(&somebody("removed", false)), Some(Out::Removed));
    assert_eq!(staying.out(&somebody("gone", false)), None);
    assert!(!staying.tells_nobody_apart());
    assert!(Staying::default().tells_nobody_apart());
}

/// Who a media server holding `members` says is in the household.
async fn said(name: &str, members: &[Member]) -> Option<Vec<Member>> {
    let env_file = env_at(name, "a-password");
    let invited = somebody("nobody", false);
    let ctx = a_context()
        .engine(Arc::new(media::running()))
        .settings(Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(env_file.with_file_name("data").join("stack")),
            ..Settings::default()
        })
        .holding(env_file)
        .build()
        .with_http(Fake::by_path_in_turn(media::household(
            members,
            &invited,
            &[],
        )));
    media::moved_in(&ctx);
    let manifest = ctx.stack.manifest().ok()?;
    let staying = Staying::asked(&ctx, &manifest, vec!["removed".to_owned()]).await;
    assert_eq!(staying.removed, vec!["removed"]);
    staying.now
}

#[tokio::test]
async fn an_answer_naming_no_administrator_is_none() {
    let members = [administrator("own", "admin"), somebody("in", false)];
    assert_eq!(
        said("staying-whole", &members).await,
        Some(members.to_vec())
    );
    assert_eq!(
        said("staying-partial", &[somebody("in", false)]).await,
        None
    );
}
