//! Whoever has stopped administering the media server since a backup does not do so again once it is
//! put back.

use lemonfiber_fixtures::http::Answer;

use super::agreeing::is_open;
use super::{
    answered, media, names, reading, stands, telling, unchanged, Household, KeptOutHow, Machine,
    TRIED_FROM,
};
use crate::model::{HouseholdRestored, RoleEnded};
use crate::ports::service::Member;

/// Eve as she is now, a member.
fn eve() -> Member {
    media::member("e5e5", "Eve", true)
}

/// Eve as the backup holds her, administering the media server.
fn ruling() -> Member {
    let mut eve = eve();
    eve.access.administrator = true;
    eve
}

/// Ada, who administers it throughout.
fn ada() -> Member {
    let ada = Household::new().now.into_iter().next();
    ada.unwrap_or_else(|| unreachable!("she is of the household"))
}

/// A machine whose household is Ada and Eve, the media server saying `after` of Eve once it was
/// asked to switch her off and refusing that where it `refuses`, its plugin being the copy this
/// build carries or an older one where it `is_behind`.
fn machine(name: &str, after: Option<Member>, (refuses, is_behind): (bool, bool)) -> Machine {
    let mut told = vec![
        answered(&[ada(), eve()]),
        answered(&[ada(), eve()]),
        answered(&[ada(), ruling()]),
    ];
    told.extend(after.map(|after| answered(&[ada(), after])));
    let machine = Machine::answering(name, told, refuses);
    if is_behind {
        installed(&machine, "another-tree");
    }
    machine
}

/// Record the media server's plugin of `machine` as installed from `tree`, or, where that is empty,
/// from the one this build carries.
fn installed(machine: &Machine, tree: &str) {
    let Some(mut plugin) = media::speaking(TRIED_FROM) else {
        unreachable!("the bundle pins it")
    };
    if !tree.is_empty() {
        tree.clone_into(&mut plugin.tree);
    }
    media::MOVED.moved_in_as(&machine.ctx, plugin);
}

/// Eve, named as without the role, kept out as well where `kept_out`.
fn ended(kept_out: bool) -> Vec<RoleEnded> {
    vec![RoleEnded {
        name: "Eve".to_owned(),
        kept_out,
    }]
}

/// Whether `came` says `words` of Eve.
fn says(came: &HouseholdRestored, words: &str) -> bool {
    let mut noted = came.household_noted.iter();
    noted.any(|one| one.target == "Eve" && one.because.contains(words))
}

/// She loses the role and nothing else, where only this machine reaches the media server, and is
/// named; nobody is asked for a yes for it.
#[tokio::test(start_paused = true)]
async fn whoever_stopped_administering_comes_back_as_a_member() {
    let machine = machine("restored-role", None, (false, false));

    let done = machine.restored().await.household;

    assert_eq!(done.household_shut, None);
    assert_eq!(done.role_ended, ended(false));
    assert!(done.kept_out.is_empty());
    assert!(says(&done, "they sign in as a member"), "{done:?}");
    assert!(says(&done, "how many wrong passwords"), "{done:?}");
    assert_eq!(machine.asked("suspend"), ["e5e5"]);
    assert_eq!(machine.asked("claimable"), ["e5e5"]);
    assert!(!is_open(&machine) && !stands(&machine.ctx));
}

/// Where the role is gone though switching her off did not come through, there is nothing left to
/// take: she is a member who is switched on, and nothing else is changed of her.
#[tokio::test(start_paused = true)]
async fn a_role_that_is_gone_while_the_account_stays_on_is_taken() {
    let machine = machine("restored-role-halfway", Some(eve()), (true, false));

    let done = machine.restored().await.household;

    assert_eq!(done.household_shut, None);
    assert_eq!(done.role_ended, ended(false));
    assert!(says(&done, "they sign in as a member"), "{done:?}");
    assert!(machine.asked("claimable").is_empty());
}

/// Where the role is still on an account that is off, she stays off, is named with why, and the way
/// in that is given takes the role away first.
#[tokio::test(start_paused = true)]
async fn a_role_that_stays_on_an_account_that_is_off_keeps_her_out() {
    let mut off = ruling();
    off.access.disabled = true;
    let machine = machine("restored-role-off", Some(off), (false, false));

    let done = machine.restored().await.household;

    assert_eq!(done.household_shut, None);
    assert_eq!(done.role_ended, ended(true));
    assert_eq!(names(&done.kept_out), [("Eve", KeptOutHow::SwitchedOff)]);
    let why = done.kept_out.iter().find_map(|one| one.why.as_deref());
    assert!(
        why.is_some_and(|why| why.contains("a member's")),
        "{done:?}"
    );
    assert!(says(&done, "Take the role from them on"), "{done:?}");
    assert!(machine.asked("claimable").is_empty());
    let read = reading(&machine.ctx, None).map(|one| one.role_ended);
    assert_eq!(read, Some(ended(true)));
}

/// An answer that she is switched off is not believed: where that cannot be read back, nothing
/// opens.
#[tokio::test(start_paused = true)]
async fn an_account_not_read_back_as_off_keeps_the_media_server_stopped() {
    let mut machine = machine("restored-role-unread", None, (false, false));
    let told = vec![
        answered(&[ada(), eve()]),
        answered(&[ada(), eve()]),
        answered(&[ada(), ruling()]),
        Answer::reply(500, "{}"),
    ];
    machine.http = media::remembering(telling(told, unchanged()));
    machine.ctx = machine.ctx.with_http(machine.http.clone());

    let done = machine.restored().await.household;

    let why = done.household_shut.map(|one| one.why).unwrap_or_default();
    assert!(why.contains("could not be read"), "{why}");
    assert!(machine.is_stopped() && stands(&machine.ctx));
}
