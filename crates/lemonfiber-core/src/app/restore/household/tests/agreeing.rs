use lemonfiber_fixtures::http::Answer;

use super::{
    answered, bea, is_alone, names, reading, rehearsed, stands, Household, KeptOutHow, Machine,
    TRIED_FROM,
};
use crate::app::engine;
use crate::error::codes::restore::{CHOICE_MOVED, CHOICE_REFUSED, NOT_NAMED};
use crate::model::{Choice, HouseholdRestored, KeptOut};
use crate::test_support::media;

/// A yes to everybody names nobody.
pub(super) const NOBODY: &str = "";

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
pub(super) async fn started(machine: &Machine, is_login: bool) {
    let forms = ["library".to_owned()];
    let up = crate::stack::compose::Action::Up;
    let _ = if is_login {
        engine::booted(&machine.ctx, &forms, &up).await
    } else {
        engine::lifecycle(&machine.ctx, &forms, &up).await
    };
}

/// The profile the project a start wrote last holds the media server's adapter under.
fn profile(machine: &Machine) -> Option<String> {
    let at = crate::app::project::path(&machine.ctx)?;
    let text = std::fs::read_to_string(at).ok()?;
    let project = serde_norway::from_str::<serde_norway::Value>(&text).ok()?;
    let adapter = project.get("services")?.get(media::ADAPTER)?;
    adapter.get("profiles")?.get(0)?.as_str().map(str::to_owned)
}

/// Whether `machine` started its media server where anybody reaches it.
pub(super) fn is_open(machine: &Machine) -> bool {
    let is_started = machine.starts().iter().any(|argv| !is_alone(argv));
    is_started && profile(machine).is_some_and(|one| one != crate::project::WAITING)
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

/// Whether `out` marks everybody of the household but lemonfiber's own as switched off since the
/// plugin cannot try them, each with the way back in.
fn is_marked(out: &[KeptOut]) -> bool {
    let off = |name| (name, KeptOutHow::SwitchedOff);
    let mut all = names(out);
    all.sort_by_key(|(name, _)| *name);
    all == [off("Ada"), off("Bea"), off("Cas")]
        && out.iter().all(|one| {
            let why = one.why.as_deref().unwrap_or_default();
            why.contains("the jellyfin plugin cannot try")
                && one.again == Some(format!("lemonfiber reissue {}", one.name))
        })
}

/// Whoever comes back switched off because the plugin cannot try them is marked by name, with why
/// and the way back in, on every list that is read before the media server starts, and it starts on
/// none of them before the yes, though lemonfiber's own account alone comes back.
#[tokio::test(start_paused = true)]
async fn who_could_not_be_tried_is_marked_on_the_list_before_the_media_server_starts() {
    let mut own = bea();
    own.id = "own".to_owned();
    own.name = crate::config::MEDIA_SERVER_ADMIN_USER.to_owned();
    own.access.administrator = true;
    let mut then = Household::new().then;
    then.push(own);
    let told = vec![Answer::reply(500, "{}"), answered(&then)];
    let machine = Machine::answering("restored-marked", told, false);
    match media::speaking(TRIED_FROM - 1) {
        Some(installed) => media::MOVED.moved_in_as(&machine.ctx, installed),
        None => unreachable!("the bundle pins it"),
    }

    let done = machine.restored().await.household;

    assert_eq!(named(&done), [("admin", false)]);
    assert!(is_marked(&done.kept_out), "{:?}", done.kept_out);
    assert!(done.household_shut.is_some());
    let said = rehearsed(&machine.ctx).unwrap_or_default();
    assert!(is_marked(&said.kept_out), "{:?}", said.kept_out);
    started(&machine, false).await;
    let waiting = machine.next_start().await.unwrap_or_default();
    assert!(is_marked(&waiting.kept_out), "{:?}", waiting.kept_out);
    let read = reading(&machine.ctx, None).map(|one| one.kept_out);
    assert!(read.is_some_and(|out| is_marked(&out)));
    let asked = machine.choosing(Choice::Agree, NOBODY, None).await;
    assert!(asked.is_ok_and(|one| !one.done && is_marked(&one.kept_out)));
    assert!(!is_open(&machine), "{:?}", machine.starts());

    assert!(machine.chose(Choice::Agree, NOBODY).await.is_ok());
    started(&machine, false).await;

    assert!(is_open(&machine), "{:?}", machine.starts());
}
