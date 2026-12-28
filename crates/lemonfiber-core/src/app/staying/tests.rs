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

/// Each of `older` whom `staying` tells apart, by identity, with why.
fn told(staying: &Staying, older: &[Member]) -> Vec<(String, Out)> {
    let among = staying.among(older);
    among
        .out
        .into_iter()
        .map(|(one, out)| (one.id.clone(), out))
        .collect()
}

/// A media server set up anew since holds none of the older accounts, whatever they are
/// called, so what it says tells nothing of them, and whoever is noted is still told apart.
#[test]
fn a_server_set_up_anew_tells_nobody_apart() {
    let named = |id: &str, name: &str| media::member(id, name, true);
    let older = [
        administrator("own", "admin"),
        named("ada", "Ada"),
        named("bea", "Bea"),
    ];
    let staying = Staying {
        now: Some(vec![
            administrator("new-own", "admin"),
            named("new-ada", "Ada"),
        ]),
        removed: vec!["bea".to_owned()],
    };

    assert!(!staying.among(&older).is_told);
    assert_eq!(told(&staying, &older), [("bea".to_owned(), Out::Removed)]);
}

/// The same server under another administrator still tells who left it.
#[test]
fn a_server_with_another_administrator_still_tells_who_left() {
    let older = [
        administrator("old-admin", "Carl"),
        somebody("in", false),
        somebody("gone", false),
    ];
    let staying = Staying {
        now: Some(vec![
            administrator("new-admin", "Dora"),
            somebody("in", false),
        ]),
        removed: Vec::new(),
    };

    assert!(staying.among(&older).is_told);
    let gone = ["old-admin", "gone"].map(|id| (id.to_owned(), Out::Gone));
    assert_eq!(told(&staying, &older), gone);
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
