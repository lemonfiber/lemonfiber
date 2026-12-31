//! Whoever has stopped administering the media server since a backup does not do so again once it is
//! put back.

use lemonfiber_fixtures::http::Answer;

use super::agreeing::{is_open, started};
use super::{
    accepting, answered, engine, media, names, reading, shut, stands, telling, unchanged,
    Household, KeptOutHow, Machine, TRIED_FROM,
};
use crate::model::{HouseholdRestored, RoleEnded};
use crate::ports::service::Member;
use crate::test_support::{a_placed, an_installed};

/// What leads the household to the media server, and what takes its requests.
const DOOR: &str = "door";
const REQUESTS: &str = "requests";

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
    noted.any(|one| one.target == "Eve" && one.because.why().contains(words))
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

/// An older plugin that cannot take the role leaves the media server stopped, with the update that
/// goes on; once that is done the next start takes the role first, and only then opens.
#[tokio::test(start_paused = true)]
async fn an_older_plugin_that_cannot_take_the_role_names_its_update_and_the_next_start_goes_on() {
    let mut machine = machine("restored-role-older", None, (true, true));

    let done = machine.restored().await.household;

    let Some(why) = done.household_shut else {
        unreachable!("it stays stopped")
    };
    assert_eq!(
        why.why,
        "Eve administers the media server in this backup and must not come back that way. The \
         jellyfin plugin installed here cannot take that from an account, so the media server and \
         what leads there stay stopped"
    );
    assert_eq!(
        why.remedy,
        "Run lemonfiber plugin update jellyfin jellyfin, then lemonfiber up"
    );
    assert!(machine.is_stopped());
    started(&machine, false).await;
    assert!(!is_open(&machine), "{:?}", machine.starts());
    assert!(stands(&machine.ctx));

    installed(&machine, "");
    machine.http = accepting(&[ada(), ruling()]);
    machine.ctx = machine.ctx.with_http(machine.http.clone());
    let came = machine.next_start().await.unwrap_or_default();

    assert_eq!(came.household_shut, None);
    assert_eq!(came.role_ended, ended(false));
    assert!(!is_open(&machine) && !stands(&machine.ctx));
    started(&machine, false).await;
    assert!(is_open(&machine), "{:?}", machine.starts());
}

/// Where the plugin cannot try accounts either, whoever administers the media server now as then is
/// said to be not told of, and never that they must not.
#[tokio::test(start_paused = true)]
async fn whoever_still_administers_it_is_not_said_to_have_stopped() {
    let mut own = media::member("own", crate::config::MEDIA_SERVER_ADMIN_USER, true);
    own.access.administrator = true;
    let now = answered(&[own.clone(), ada(), eve()]);
    let told = vec![now.clone(), now, answered(&[own, ada(), ruling()])];
    let machine = Machine::answering("restored-role-untold", told, true);
    let Some(mut plugin) = media::speaking(TRIED_FROM - 1) else {
        unreachable!("the bundle pins it")
    };
    "another-tree".clone_into(&mut plugin.tree);
    media::MOVED.moved_in_as(&machine.ctx, plugin);

    let done = machine.restored().await.household;

    let why = done.household_shut.map(|one| one.why).unwrap_or_default();
    for part in [
        "Eve administers the media server in this backup and must not come back that way.",
        "Ada administers the media server in this backup, and lemonfiber could not tell whether \
         that account has a password.",
        "The jellyfin plugin installed here can neither tell that nor take that role from an \
         account",
    ] {
        assert!(why.contains(part), "{part}: {why}");
    }
}

/// Where this build carries no other copy of the plugin, the media server runs where only this
/// machine reaches it and what to change there is said. Nothing that leads the household to it or
/// takes its requests starts, and nobody signs in to lemonfiber on those accounts, until a start
/// reads back that the role is gone.
#[tokio::test(start_paused = true)]
async fn without_another_copy_the_role_is_taken_on_the_server_while_nobody_else_reaches_it() {
    let mut machine = machine("restored-role-by-hand", None, (true, false));
    let mut register = crate::app::plugins::read_or_empty(&machine.ctx);
    for (plugin, fills) in [(DOOR, "stream.guard"), (REQUESTS, "request.intake")] {
        let placed = a_placed(plugin, &[fills], Some(8096));
        assert!(register.record(an_installed(plugin, vec![placed])).is_ok());
    }
    let at = crate::app::plugins::kept_at(&machine.ctx);
    assert!(crate::app::record::keep(at.as_deref(), &register).is_ok());

    let done = machine.restored().await.household;

    let Some(why) = done.household_shut else {
        unreachable!("the household does not reach it")
    };
    assert!(
        why.why.starts_with("Eve administers the media server"),
        "{why:?}"
    );
    for part in [
        "where only this computer reaches it: open http://127.0.0.1:",
        "sign in as admin, take the administrator's role from Eve, then run lemonfiber up",
    ] {
        assert!(why.remedy.contains(part), "{part}: {}", why.remedy);
    }
    assert!(!machine.is_stopped());
    assert!(!is_open(&machine), "{:?}", machine.starts());
    let Ok(manifest) = machine.ctx.stack.manifest() else {
        unreachable!("the carried stack reads")
    };
    let held = shut(&machine.ctx, &manifest, register.installed());
    for service in [DOOR, REQUESTS, media::PLUGIN, media::ADAPTER] {
        assert!(held.contains(&service.to_owned()), "{service}: {held:?}");
        let start = crate::stack::compose::Action::Start(vec![service.to_owned()]);
        let refused = engine::invocation(&machine.ctx, &[], &start).await;
        assert_eq!(
            refused.err().map(|why| why.code),
            Some(crate::error::codes::stack::SERVICE_SHUT),
            "{service}"
        );
    }
    assert!(stands(&machine.ctx), "nobody signs in on those accounts");

    machine.http = accepting(&[ada(), eve()]);
    machine.ctx = machine.ctx.with_http(machine.http.clone());
    let came = machine.next_start().await.unwrap_or_default();

    assert_eq!(came.household_shut, None);
    assert!(machine.asked("suspend").is_empty());
    assert!(!stands(&machine.ctx));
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
