use lemonfiber_fixtures::support::a_password;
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
        (somebody("off", true), Some(Out::Off)),
        (somebody("in", true), Some(Out::Shut)),
        (somebody("removed", false), Some(Out::Removed)),
        (somebody("gone", false), Some(Out::Gone)),
        (somebody("gone", true), Some(Out::Gone)),
        (administrator("other", "bob"), Some(Out::Gone)),
        (administrator("own", "Admin"), None),
    ] {
        assert_eq!(staying.out(&member), out, "{member:?}");
    }
}

#[test]
fn where_the_service_did_not_say_only_whoever_is_noted_is_told_apart() {
    let staying = Staying {
        now: None,
        removed: vec!["removed".to_owned()],
    };

    assert_eq!(staying.out(&somebody("removed", false)), Some(Out::Removed));
    assert_eq!(staying.out(&somebody("gone", false)), None);
    assert_eq!(staying.out(&somebody("off", true)), Some(Out::Off));
}

/// Somebody known as `id` who has set no password.
fn invited(id: &str) -> Member {
    media::member(id, id, false)
}

/// An account without a password in the older data opens to anybody who knows its name, so it
/// comes back open only where it still has none now.
#[test]
fn an_account_that_had_no_password_yet_comes_back_open_only_where_it_still_has_none() {
    let mut shut = invited("shut");
    shut.access.disabled = true;
    let older = [
        invited("claimed"),
        invited("waiting"),
        shut,
        invited("off"),
        invited("removed"),
        invited("gone"),
    ];
    let now = vec![
        somebody("claimed", false),
        invited("waiting"),
        somebody("shut", false),
        somebody("off", true),
    ];
    let (open, removed) = (Some(Out::Open), Some(Out::Removed));
    let (off, gone) = (Some(Out::Off), Some(Out::Gone));
    for (now, told) in [
        (Some(now), [open, None, Some(Out::Shut), off, removed, gone]),
        (None, [open, open, off, open, removed, open]),
    ] {
        let staying = Staying {
            now,
            removed: vec!["removed".to_owned()],
        };
        assert_eq!(older.each_ref().map(|one| staying.out(one)), told);
    }
    let said = super::came_open(&invited("ada"), "jellyfin", "the backup was restored")
        .because
        .why();
    assert!(
        said.contains("came back without a password") && said.contains("lemonfiber reissue ada"),
        "{said}"
    );
}

/// A password taken off an account since the older data was copied opens it no more, and where
/// nobody says who has one now, an account that has one stays as it is.
#[test]
fn a_password_taken_off_since_does_not_come_back() {
    let taken = |now: Option<Vec<Member>>| {
        let staying = Staying {
            now,
            removed: Vec::new(),
        };
        staying.out(&somebody("ada", false))
    };
    assert_eq!(taken(Some(vec![invited("ada")])), Some(Out::Reset));
    assert_eq!(taken(None), None);
    let said = super::came_back_reset(&somebody("ada", false), "jellyfin", "it came")
        .because
        .why();
    assert!(said.contains("that password opens nothing"), "{said}");
}

/// Who always stays and came back without the password they have keeps the server shut, and one
/// who has none now either is only named.
#[test]
fn an_administrator_who_came_back_without_a_password_keeps_the_server_shut() {
    let bare = |id: &str, name: &str| {
        let mut one = administrator(id, name);
        one.claimed = false;
        one
    };
    let named = |now: Option<Vec<Member>>, older: &[Member]| {
        let staying = Staying {
            now,
            removed: Vec::new(),
        };
        let among = staying.among(older);
        assert!(among.out.is_empty(), "{among:?}");
        let ids = |all: &[&Member]| all.iter().map(|one| one.id.clone()).collect::<Vec<_>>();
        (ids(&among.bare), ids(&among.unlocked))
    };
    let some = |id: &str| vec![id.to_owned()];

    for (id, name) in [("own", "admin"), ("carl", "Carl")] {
        let older = [bare(id, name)];
        let with_one = vec![administrator(id, name)];
        assert_eq!(named(Some(with_one), &older), (Vec::new(), some(id)));
        assert_eq!(named(None, &older), (Vec::new(), some(id)));
        let without = vec![bare(id, name)];
        assert_eq!(named(Some(without), &older), (some(id), Vec::new()));
    }
    let carl = bare("carl", "Carl");
    let said = super::left_bare(&carl, "jellyfin").because.why();
    assert!(said.contains("set one on it in jellyfin"), "{said}");
    let why = super::unlocked(&[&carl], "jellyfin");
    assert!(
        why.contains("Carl administers jellyfin and came back without"),
        "{why}"
    );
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
        administrator("own", "admin"),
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

/// One who administers the older data stays where nobody else who does is left, somebody
/// lemonfiber removed only where there is no other, and an account switched off counts as none.
#[test]
fn the_last_who_administers_the_server_stays() {
    let carl = administrator("carl", "Carl");
    let dora = administrator("dora", "Dora");
    let mut off = administrator("evan", "Evan");
    let is_in = somebody("in", false);
    let last = |now: &[&Member], removed: &[&str], older: &[&Member]| {
        let owned = |all: &[&Member]| all.iter().map(|one| (*one).clone()).collect::<Vec<_>>();
        let staying = Staying {
            now: Some(owned(now)),
            removed: removed.iter().map(|id| (*id).to_owned()).collect(),
        };
        let older = owned(older);
        let stays = staying.among(&older).last.map(|one| one.id.clone());
        (stays, told(&staying, &older))
    };
    let out = |id: &str, why| (id.to_owned(), why);

    let (stays, gone) = last(&[&is_in], &[], &[&carl, &is_in]);
    assert_eq!((stays.as_deref(), gone), (Some("carl"), Vec::new()));

    let (stays, gone) = last(&[&is_in], &["carl"], &[&carl, &dora, &is_in]);
    assert_eq!(stays.as_deref(), Some("dora"));
    assert_eq!(gone, [out("carl", Out::Removed)]);

    let (stays, gone) = last(&[&is_in, &dora], &[], &[&carl, &dora, &is_in]);
    assert_eq!((stays, gone), (None, vec![out("carl", Out::Gone)]));

    off.access.disabled = true;
    let (stays, _) = last(&[&is_in], &[], &[&carl, &off, &is_in]);
    assert_eq!(stays.as_deref(), Some("carl"));

    let mut shut = carl.clone();
    shut.access.disabled = true;
    let (stays, gone) = last(&[&is_in, &shut], &[], &[&dora, &carl, &is_in]);
    assert_eq!(stays.as_deref(), Some("carl"));
    assert_eq!(gone, [out("dora", Out::Gone)]);
}

/// Whoever is switched off is told the step that switches them on again, and one who
/// administered the media server that they come back without that.
#[test]
fn whoever_is_switched_off_is_told_how_they_come_back() {
    let bob = administrator("bob", "Bob");
    let mut ada = bob.clone();
    ada.access.administrator = false;

    let of_bob = super::switched_off(&bob, "jellyfin", "the backup was restored")
        .because
        .why();
    let of_ada = super::switched_off(&ada, "jellyfin", "the backup was restored")
        .because
        .why();

    for said in [&of_bob, &of_ada] {
        assert!(said.contains("when the backup was restored"), "{said}");
        assert!(said.contains("run lemonfiber reissue Bob"), "{said}");
    }
    let role = "make them administrator again in jellyfin";
    let by_hand = "Switching it on in jellyfin itself lets";
    assert!(of_bob.contains(by_hand) && of_ada.contains(by_hand));
    for said in [super::came_open, super::came_shut, super::came_back_reset] {
        let of = |who| {
            said(who, "jellyfin", "the backup was restored")
                .because
                .why()
        };
        assert!(of(&bob).contains(by_hand) && of(&ada).contains(by_hand));
        assert!(of(&bob).contains(role) && !of(&ada).contains(role));
    }
    assert!(of_bob.contains(role) && !of_ada.contains(role), "{of_bob}");
    assert!(super::role_taken(&ada, "jellyfin").is_none());
    let kept_off = super::role_taken(&bob, "jellyfin").map(|one| (one.target, one.because.why()));
    assert!(kept_off.is_some_and(|(who, why)| who == "Bob" && why.contains("lost that role")));
}

/// Who a media server holding `members` says is in the household.
async fn said(name: &str, members: &[Member]) -> Option<Vec<Member>> {
    let env_file = env_at(name, &a_password());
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

/// Whose accounts a host outside the stack holds has none in its own data.
#[test]
fn accounts_held_outside_the_stack_are_not_in_the_data() {
    let mut adapter = crate::test_support::a_placed("plex-adapter", &["identity.source"], None);
    let of = |placed| crate::test_support::an_installed("plex", vec![placed]);
    let own = of(adapter.clone());
    adapter.fields.accounts_at = Some("plex.tv".to_owned());
    let outside = of(adapter);
    let neither = of(crate::test_support::a_placed("plex", &[], None));

    assert!(super::holds_accounts(&own) && !super::holds_accounts(&outside));
    assert!(!super::holds_accounts(&neither));
    let told = [&own, &outside, &neither].map(super::held_elsewhere);
    assert_eq!(told, [None, Some("plex.tv"), None]);
    let said = super::elsewhere("plex", "plex.tv").because.why();
    assert!(said.contains("revoked at plex.tv"), "{said}");
}

/// One who administers the service in the older data alone does not come back with that role:
/// they are told apart, named without being told to give it back, and stay only as the last.
#[test]
fn a_role_taken_from_somebody_since_does_not_come_back() {
    let bob = administrator("bob", "Bob");
    let mut member = bob.clone();
    member.access.administrator = false;
    let own = administrator("own", "admin");
    let staying = Staying {
        now: Some(vec![own.clone(), member.clone()]),
        removed: Vec::new(),
    };

    assert_eq!(staying.out(&bob), Some(Out::Demoted));
    assert_eq!(staying.out(&member), None);
    let mut open = bob.clone();
    open.claimed = false;
    assert_eq!(staying.out(&open), Some(Out::Open));
    assert_eq!(
        told(&staying, &[own, bob.clone()]),
        [("bob".to_owned(), Out::Demoted)]
    );
    let alone = [bob.clone()];
    let among = staying.among(&alone);
    assert_eq!(among.last.map(|one| one.id.as_str()), Some("bob"));

    let ada = administrator("ada", "Ada");
    let mut reset = ada.clone();
    reset.claimed = false;
    let staying = Staying {
        now: Some(vec![reset, member]),
        removed: Vec::new(),
    };
    let both = [bob, ada];
    let among = staying.among(&both);
    assert_eq!(
        among.last.map(|one| one.id.as_str()),
        Some("ada"),
        "who administers it now stays before who has stopped"
    );
    assert_eq!(told(&staying, &both), [("bob".to_owned(), Out::Demoted)]);
}

/// Taking the role from somebody in the data of now never keeps them from being switched off in
/// the older data, which holds it still.
#[test]
fn taking_a_role_now_keeps_nobody_from_being_switched_off() {
    let bob = administrator("bob", "Bob");
    let mut unlocked = bob.clone();
    unlocked.claimed = false;
    let mut shut = bob.clone();
    shut.access.disabled = true;
    for (now, before, after) in [
        (bob.clone(), None, Out::Demoted),
        (unlocked, Some(Out::Reset), Out::Reset),
        (shut, Some(Out::Off), Out::Off),
    ] {
        let out = |now: Member| {
            let staying = Staying {
                now: Some(vec![administrator("own", "admin"), now]),
                removed: Vec::new(),
            };
            staying.out(&bob)
        };
        let mut member = now.clone();
        member.access.administrator = false;
        assert_eq!(out(now), before);
        assert_eq!(out(member), Some(after));
    }
}
