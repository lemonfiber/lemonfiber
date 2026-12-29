use lemonfiber_fixtures::http::Answer;

use super::{answered, bea, is_alone, reading, rehearsed, stands, Household, Machine};
use crate::app::engine;
use crate::error::codes::restore::{CHOICE_MOVED, CHOICE_REFUSED, NOT_NAMED};
use crate::model::{Choice, HouseholdRestored};
use crate::test_support::media;

/// A yes to everybody names nobody.
const NOBODY: &str = "";

/// A machine that cannot know who left since the backup, as a new one.
fn elsewhere(name: &str) -> Machine {
    let told = vec![Answer::reply(500, "{}"), answered(&Household::new().then)];
    Machine::answering(name, told, false)
}

/// The names `came` says come back, with whether each can be kept out.
fn named(came: &HouseholdRestored) -> Vec<(&str, bool)> {
    let back = came.household_back.iter();
    back.map(|one| (one.name.as_str(), one.may_keep_out))
        .collect()
}

/// Everybody of the backup, where Ada alone administers the media server.
const EVERYBODY: [(&str, bool); 3] = [("Ada", false), ("Bea", true), ("Cas", true)];

/// Start the stack of `machine`, as somebody asks for it or as a login does.
async fn started(machine: &Machine, is_login: bool) {
    let forms = ["library".to_owned()];
    let up = crate::stack::compose::Action::Up;
    let _ = if is_login {
        engine::booted(&machine.ctx, &forms, &up).await
    } else {
        engine::lifecycle(&machine.ctx, &forms, &up).await
    };
}

/// Whether `machine` started its media server where anybody reaches it.
fn is_open(machine: &Machine) -> bool {
    let starts = machine.starts().into_iter();
    starts
        .filter(|argv| !is_alone(argv))
        .any(|argv| argv.iter().any(|word| word == media::ADAPTER))
}

/// The restore names everybody who comes back, and no start lets the household in before the
/// operator said yes to exactly those names, a login's as little as one asked for.
#[tokio::test(start_paused = true)]
async fn nothing_is_opened_before_the_yes_to_who_comes_back() {
    let machine = elsewhere("restored-asking");

    let done = machine.restored().await.household;

    assert_eq!(named(&done), EVERYBODY);
    let shut = done.household_shut.as_ref();
    assert!(
        shut.is_some_and(|shut| shut.why.contains("doesn't know who was removed")
            && shut.remedy.contains("lemonfiber household agree")),
        "{shut:?}"
    );
    for is_login in [true, false] {
        started(&machine, is_login).await;
        assert!(!is_open(&machine), "{:?}", machine.starts());
        assert!(stands(&machine.ctx));
    }
    let said = rehearsed(&machine.ctx).unwrap_or_default();
    assert_eq!(named(&said), EVERYBODY, "a rehearsal names them too");
    let read = reading(&machine.ctx, None).map(|one| one.back.len());
    assert_eq!(read, Some(EVERYBODY.len()));

    let agreed = machine.chose(Choice::Agree, NOBODY).await;

    assert!(agreed.is_ok_and(|one| one.done && one.names.len() == EVERYBODY.len()));
    assert!(!is_open(&machine), "the yes starts nothing itself");
    assert!(!stands(&machine.ctx));
    started(&machine, false).await;
    assert!(is_open(&machine), "{:?}", machine.starts());
    let again = machine.choosing(Choice::Agree, NOBODY, None).await;
    assert_eq!(again.err(), Some(NOT_NAMED), "nothing waits for a yes");
}

/// Whoever is kept out by name is no part of what is said yes to, and is out before anybody else
/// gets in. A yes to names that changed since is none.
#[tokio::test(start_paused = true)]
async fn somebody_kept_out_by_name_is_out_before_the_others_come_back() {
    let machine = elsewhere("restored-agreed");
    machine.cut_off().await;
    let early = machine.choosing(Choice::Agree, NOBODY, None).await;
    assert_eq!(early.err(), Some(NOT_NAMED), "nobody could read them yet");
    let came = machine.next_start().await.unwrap_or_default();
    assert_eq!(named(&came), EVERYBODY);
    assert!(machine.asked("suspend").is_empty());
    let Ok(read) = machine.choosing(Choice::Agree, NOBODY, None).await else {
        unreachable!("it waits for a yes")
    };

    let last = machine.chose(Choice::KeepOut, "Ada").await;
    assert_eq!(last.err(), Some(CHOICE_REFUSED), "she alone administers it");
    let nobody = machine.chose(Choice::KeepOut, "Eve").await;
    assert_eq!(nobody.err(), Some(NOT_NAMED));
    assert!(machine.chose(Choice::KeepOut, "Cas").await.is_ok());

    let stale = Some(read.offer.as_str());
    let moved = machine.choosing(Choice::Agree, NOBODY, stale).await;
    assert_eq!(moved.err(), Some(CHOICE_MOVED));
    let waiting = machine.next_start().await.unwrap_or_default();
    assert_eq!(named(&waiting), EVERYBODY[..2]);
    assert!(waiting.household_shut.is_some());
    assert!(machine.asked("suspend").is_empty());

    assert!(machine.chose(Choice::Agree, NOBODY).await.is_ok());
    assert!(stands(&machine.ctx), "he is not out yet");
    let came = machine.next_start().await.unwrap_or_default();

    assert_eq!(machine.asked("suspend"), ["c0c0"]);
    assert_eq!((came.household_shut, came.kept_out.len()), (None, 1));
    assert!(!stands(&machine.ctx));
}

/// Where a backup holds nobody but the account lemonfiber signs in with, there is nobody to say
/// yes to.
#[tokio::test(start_paused = true)]
async fn a_backup_with_nobody_else_in_it_asks_for_no_yes() {
    let mut own = bea();
    own.name = crate::config::MEDIA_SERVER_ADMIN_USER.to_owned();
    own.access.administrator = true;
    let told = vec![Answer::reply(500, "{}"), answered(&[own])];
    let machine = Machine::answering("restored-nobody", told, false);

    let done = machine.restored().await.household;

    assert_eq!(done.household_shut, None);
    assert!(done.household_back.is_empty() && !stands(&machine.ctx));
}
