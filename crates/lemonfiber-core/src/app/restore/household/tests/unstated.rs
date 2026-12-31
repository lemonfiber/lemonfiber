//! A restore where the media server's plugin does not say that an account can be tried without a
//! password.

use lemonfiber_fixtures::http::Answer;

use super::agreeing::{is_open, started, NOBODY};
use super::{
    answered, bea, foretold, media, names, reading, rehearsed, removals, stands, Household,
    KeptOutHow, Machine,
};
use crate::backup::Scope;
use crate::error::codes::restore::NOT_NAMED;
use crate::instant::Instant;
use crate::model::{Choice, HouseholdRestored};
use crate::plugin::Installed;
use crate::ports::service::{Member, Signed};

/// A machine whose media server says of everybody that they have a password, and whose plugin
/// offers no try; Bea is taken away by lemonfiber.
fn machine(name: &str, now: &[Member], then: &[Member]) -> Machine {
    let told = vec![answered(now), answered(now), answered(then)];
    let machine = Machine::answering(name, told, false);
    match media::speaking(super::TRIED_FROM - 1) {
        Some(installed) => media::MOVED.moved_in_as(&machine.ctx, installed),
        None => unreachable!("the bundle pins it"),
    }
    assert_eq!(removals::leaving(&machine.ctx, &bea()), None);
    machine
}

/// A machine whose household, Dirk and lemonfiber's own account with it, is known on both sides, its
/// plugin offering no try.
pub(super) fn known(name: &str) -> Machine {
    let mut house = Household::new();
    let mut own = media::member("own", crate::config::MEDIA_SERVER_ADMIN_USER, true);
    own.access.administrator = true;
    house.now.push(own.clone());
    house.then.push(own);
    house.then.push(media::member("d1d1", "Dirk", true));
    machine(name, &house.now, &house.then)
}

/// Whoever left is kept out as ever. Of whoever stayed nobody can tell whether their account opens
/// without a password, so each is switched off and named, whatever the server reports of it, and
/// none is tried. Lemonfiber's own stays.
#[tokio::test(start_paused = true)]
async fn a_plugin_that_states_nothing_lets_nobody_in_and_keeps_out_who_left() {
    let machine = known("restored-unstated");

    let alone = Scope::Service {
        name: media::PLUGIN.to_owned(),
    };
    for (scope, updates) in [(Scope::WholeStack, false), (alone, true)] {
        let before = foretold(&machine.ctx, &scope, None, Instant::from_seconds(1));
        let before = before.and_then(|one| one.untried).unwrap_or_default();
        assert!(before.contains("every account that comes back is switched off"));
        assert!(before.contains("the answer of the restore names them"));
        assert!(before.contains("until you have said yes to that list"));
        assert!(before.contains("lemonfiber reissue"), "{before}");
        assert_eq!(before.contains("Update jellyfin first"), updates);
    }

    let done = machine.restored().await.household;

    assert!(asks(&done), "{done:?}");
    let mut kept = names(&done.kept_out);
    kept.sort_by_key(|(name, _)| *name);
    let off = KeptOutHow::SwitchedOff;
    assert_eq!(
        kept,
        [
            ("Ada", off),
            ("Bea", KeptOutHow::Removed),
            ("Cas", off),
            ("Dirk", off)
        ]
    );
    assert_eq!(machine.asked("withdraw"), ["b8e4"]);
    let mut suspended = machine.asked("suspend");
    suspended.sort();
    assert_eq!(suspended, ["a7f3", "c0c0", "d1d1"]);
    assert!(machine.asked("opens_without_password").is_empty());
    let mut noted = done.household_noted.iter();
    let dirk = noted.find(|one| one.target == "Dirk");
    assert!(
        dirk.is_some_and(
            |one| one.because.why().contains("the jellyfin plugin cannot try")
                && one.because.why().contains("lemonfiber reissue Dirk")
        ),
        "{:?}",
        done.household_noted
    );
}

/// Whether `came` waits for a yes to a list that names Dirk as switched off since the plugin cannot
/// try him, with the way back in, and lemonfiber's own account alone as coming back.
fn asks(came: &HouseholdRestored) -> bool {
    let shut = came.household_shut.as_ref();
    let is_said = shut.is_some_and(|shut| {
        shut.why
            .contains("The jellyfin plugin cannot tell whether an account has a password")
            && shut.remedy.contains("lemonfiber household agree")
    });
    let dirk = came.kept_out.iter().find(|one| one.name == "Dirk");
    let is_named = dirk.is_some_and(|one| {
        let why = one.why.as_deref().unwrap_or_default();
        why.contains("the jellyfin plugin cannot try")
            && one.again.as_deref() == Some("lemonfiber reissue Dirk")
    });
    let back: Vec<&str> = came.household_back.iter().map(|one| &*one.name).collect();
    is_said && is_named && back == [crate::config::MEDIA_SERVER_ADMIN_USER]
}

/// Though the media server says who is in the household, it opens to nobody before the yes to who
/// comes back switched off, at a start that is asked for as little as at a login: also where the
/// restore was cut off and a later start is the first to name them.
#[tokio::test(start_paused = true)]
async fn a_yes_is_asked_where_the_household_is_known_and_nobody_can_be_tried() {
    for (is_cut_off, is_login) in [(false, false), (true, false), (true, true)] {
        let machine = known("restored-unstated-yes");
        if is_cut_off {
            machine.cut_off().await;
            let early = machine.choosing(Choice::Agree, NOBODY, None).await;
            assert_eq!(early.err(), Some(NOT_NAMED), "nobody could read them yet");
        } else {
            assert!(asks(&machine.restored().await.household));
        }

        started(&machine, is_login).await;

        assert!(!is_open(&machine), "{:?}", machine.starts());
        assert!(stands(&machine.ctx));
        let waiting = machine.next_start().await.unwrap_or_default();
        assert!(asks(&waiting), "cut off {is_cut_off}: {waiting:?}");
        assert!(asks(&rehearsed(&machine.ctx).unwrap_or_default()));
        let read = reading(&machine.ctx, None);
        assert!(read.is_some_and(|one| one.kept_out.len() == 4 && one.back.len() == 1));

        let agreed = machine.chose(Choice::Agree, NOBODY).await;
        assert!(agreed.is_ok_and(|one| one.done && one.said.contains("kept out")));
        assert!(!is_open(&machine), "the yes starts nothing itself");
        started(&machine, is_login).await;

        assert!(is_open(&machine), "{:?}", machine.starts());
        assert!(!stands(&machine.ctx));
    }
}

/// A run that was cut off after it switched somebody off, and before it wrote down that a yes is
/// waited for, leaves them off in the data: the next one asks all the same.
#[tokio::test(start_paused = true)]
async fn a_yes_is_asked_too_of_who_was_switched_off_before_a_cut_off() {
    let mut own = media::member("own", crate::config::MEDIA_SERVER_ADMIN_USER, true);
    own.access.administrator = true;
    let dirk = media::member("d1d1", "Dirk", true);
    let mut off = dirk.clone();
    off.access.disabled = true;
    let machine = machine("restored-unstated-off", &[own.clone(), dirk], &[own, off]);
    machine.cut_off().await;

    started(&machine, false).await;

    assert!(!is_open(&machine), "{:?}", machine.starts());
    let waiting = machine.next_start().await.unwrap_or_default();
    assert_eq!(
        names(&waiting.kept_out),
        [("Dirk", KeptOutHow::SwitchedOff)]
    );
    assert!(waiting.household_shut.is_some());
    assert!(machine.chose(Choice::Agree, NOBODY).await.is_ok());
}

/// The last who administers the media server is not switched off, so while nobody can tell whether
/// their account opens without a password, only this machine reaches it.
#[tokio::test(start_paused = true)]
async fn a_plugin_that_states_nothing_leaves_it_shut_over_the_last_administrator() {
    let house = Household::new();
    let machine = machine("restored-unstated-last", &house.now, &house.then);

    let done = machine.restored().await.household;

    let shut = done.household_shut.map(|one| one.why).unwrap_or_default();
    assert!(shut.contains("Ada administers"), "{shut}");
    assert!(machine.asked("opens_without_password").is_empty());
}

/// The media server's plugin, its adapter claimed against an account of its own and saying nothing
/// of where the accounts are held.
fn claimed() -> Installed {
    let installed = crate::test_support::plexing::plexed();
    installed.unwrap_or_else(|| unreachable!("the bundle pins it"))
}

/// What a restore came to over [`claimed`], where asking it for a sign-in by password answers
/// `signs`, and the machine.
async fn restored_claimed(name: &str, signs: Answer) -> (Machine, HouseholdRestored) {
    let house = Household::new();
    let mut machine = machine(name, &house.now, &house.then);
    let installed = claimed();
    media::MOVED.moved_in_as(&machine.ctx, installed);
    let since = Instant::from_seconds(1);
    let before = foretold(&machine.ctx, &Scope::WholeStack, None, since);
    let said = before.and_then(|one| one.untried).unwrap_or_default();
    assert!(said.contains("does not say where the household's accounts are held"));
    let mut routes = media::household(&house.then, &bea(), &[]);
    routes.push((media::identity("whoever"), vec![signs]));
    machine.http = media::remembering(routes);
    machine.ctx = machine.ctx.with_http(machine.http.clone());
    let done = machine.restored().await.household;
    (machine, done)
}

/// A plugin that does not say its accounts are held outside the stack yet, and signs nobody in by a
/// password, has nobody switched off or taken out: that would change accounts at that host.
#[tokio::test(start_paused = true)]
async fn an_older_plugin_whose_accounts_are_held_outside_has_nobody_kept_out() {
    let unsupported = media::refused(lemonfiber_contract::wire::Kind::Unsupported);
    let (machine, done) = restored_claimed("restored-claimed", unsupported).await;

    let signed = media::asked(&machine.http.requests(), "whoever");
    let device = |one: &serde_json::Value| one.get("device")?.as_str().map(str::to_owned);
    assert!(!signed.is_empty());
    assert!(signed
        .iter()
        .all(|one| device(one).as_deref() == Some(crate::config::PROVING_DEVICE)));
    assert!(machine.asked("suspend").is_empty() && machine.asked("withdraw").is_empty());
    assert!(done.kept_out.is_empty() && done.household_shut.is_none());
    let mut noted = done.household_noted.iter();
    assert!(noted.any(|one| one
        .because
        .why()
        .contains("lemonfiber plugin update jellyfin jellyfin")));
}

/// Where it does not say, nobody is switched off either, and it stays stopped.
#[tokio::test(start_paused = true)]
async fn a_claimed_media_server_that_does_not_say_stays_stopped_with_nobody_switched_off() {
    let (machine, done) = restored_claimed("restored-unsaid", media::unavailable()).await;

    assert!(machine.asked("suspend").is_empty() && machine.asked("withdraw").is_empty());
    let shut = done.household_shut.map(|one| one.why).unwrap_or_default();
    assert!(shut.contains("did not say whether its accounts are held outside"));
}

/// One that answers a sign-in by a password holds the accounts itself, so nobody can tell of any
/// whether it has one, the last who administers it among them.
#[tokio::test(start_paused = true)]
async fn a_claimed_media_server_with_accounts_of_its_own_is_kept_as_any_other() {
    let nobody = media::answered(&None::<Signed>);
    let (_, done) = restored_claimed("restored-own-accounts", nobody).await;
    let shut = done.household_shut.map(|one| one.why).unwrap_or_default();
    assert!(shut.contains("Ada administers"), "{shut}");
}

/// Accounts a host outside the stack holds are not in the data, so nobody is tried or kept out,
/// though the plugin offers no try, and the restore says where they are.
#[tokio::test(start_paused = true)]
async fn nobody_whose_account_is_held_at_an_outside_host_is_kept_out() {
    let house = Household::new();
    let machine = machine("restored-outside", &house.now, &house.then);
    let mut register = crate::app::plugins::read_or_empty(&machine.ctx);
    let held = register.holds(media::PLUGIN).cloned();
    let mut held = held.unwrap_or_else(|| unreachable!("the media server is installed"));
    for service in &mut held.services {
        if service.service == media::ADAPTER {
            service.fields.accounts_at = Some("plex.tv".to_owned());
        }
    }
    register.forget(media::PLUGIN);
    assert!(register.record(held).is_ok());
    let kept = crate::app::plugins::kept_at(&machine.ctx);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    let since = Instant::from_seconds(1);
    assert_eq!(
        foretold(&machine.ctx, &Scope::WholeStack, None, since),
        None
    );

    let done = machine.restored().await.household;

    assert!(done.kept_out.is_empty() && done.household_shut.is_none());
    for operation in ["household", "opens_without_password", "suspend", "withdraw"] {
        assert!(machine.asked(operation).is_empty(), "{operation}");
    }
    let mut noted = done.household_noted.iter();
    assert!(noted.any(|one| one.because.why().contains("held at plex.tv")));
}
