//! A proxy whose configuration somebody changed by hand.

use super::super::super::following::still_open;
use super::super::super::fronting::found_changed;
use super::*;
use crate::model::{failing, Unsettled};

/// What the proxy says of the changed file.
const SAID: &str = "routes.json was changed. Set it aside, then run `lemonfiber seed`.";

/// A proxy that serves the comics where it is first asked, where `held`, and whose file
/// somebody changed after that.
fn changed(held: bool) -> Arc<Fake> {
    let problem = format!(r#"{{"type":"disallowed","detail":"{SAID}"}}"#);
    let theirs = Answer::served(400, lemonfiber_contract::wire::PROBLEM, problem);
    let ours = Answer::reply(200, table(vec![comics_route()]));
    let answers = held.then_some(ours).into_iter().chain([theirs]).collect();
    proxying(answers, Answer::reply(204, ""))
}

/// `installed` as what is installed on the machine of `ctx` now.
fn now(ctx: &Ctx, installed: Vec<crate::plugin::Installed>) {
    let kept = crate::app::targets::beside_env(ctx, crate::config::paths::PLUGINS);
    let mut register = crate::plugin::Register::empty();
    for one in installed {
        assert!(register.record(one).is_ok());
    }
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
}

/// The one step an act that did `did` to the addresses leaves.
async fn left(ctx: &Ctx, did: Addresses) -> Unsettled {
    let mut left = reinstalled(ctx, did).await.unsettled;
    assert_eq!(left.len(), 1, "{left:?}");
    left.remove(0)
}

/// The file is left alone, and both a seed and an act that brings something say so, what to
/// do and where, and fail nothing for it.
#[tokio::test]
async fn a_changed_file_is_left_alone_and_said_and_fails_nothing() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-changed");
    let http = changed(false);
    let ctx = proxied_beside(&project, http.clone(), installed(true));
    let at = crate::app::project::directory(&ctx).unwrap_or_default();
    let reason = format!("{SAID} The stack directory is {}.", at.display());

    let state = seeded(&ctx, &project, true).await;
    assert_eq!(
        state,
        Some(State::LeftOff {
            reason: reason.clone()
        })
    );
    assert!(state.is_some_and(|state| state.is_settled()));

    let left = left(&ctx, Addresses::Brought).await;
    assert_eq!(left.why.why(), reason);
    assert_eq!(left.remedy.detail.as_deref(), Some("lemonfiber seed"));
    assert!(!failing(&[left]));
    assert!(found_changed(&ctx).await.is_some_and(|one| !one.open));
    assert_eq!(still_open(&ctx).await, None);
    assert!(applied(&http).is_empty(), "nothing was handed over");
}

/// The file changed by hand and the comics then taken off the machine: the act that did it is
/// not done while their address may answer, a later act and a start go on and name it still,
/// and so does the doctor. With the comics back no address is one that ought to be closed.
#[tokio::test]
async fn an_act_that_closes_an_address_the_changed_file_may_serve_is_not_done() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-changed-closed");
    let ctx = proxied_beside(&project, changed(true), installed(true));
    assert_eq!(
        refront(&ctx).await,
        Some(Fronted::Held(State::AlreadyWired))
    );
    assert!(found_changed(&ctx).await.is_some_and(|one| !one.open));

    now(&ctx, vec![the_proxy(true)]);
    for (did, fails) in [(Addresses::Closed, true), (Addresses::Brought, false)] {
        let left = left(&ctx, did).await;
        assert!(left.why.why().contains("comics.home.local"), "{left:?}");
        assert!(left.why.why().starts_with(SAID), "{left:?}");
        assert_eq!(failing(&[left]), fails, "{did:?}");
    }
    let started = still_open(&ctx).await;
    assert!(started
        .as_ref()
        .is_some_and(|one| one.kept && one.why.why().contains("comics.home.local")));
    let found = found_changed(&ctx).await;
    assert!(found.is_some_and(|one| one.open && one.said.contains("comics.home.local")));

    now(&ctx, installed(true));
    assert!(!failing(&[left(&ctx, Addresses::Closed).await]));
}

/// An act that closes an address where none is on record cannot tell, and says so; from then
/// on what ought to be served is on record.
#[tokio::test]
async fn an_act_that_closes_an_address_nothing_is_on_record_of_says_it_cannot_tell() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-changed-unknown");
    let ctx = proxied_beside(&project, changed(false), installed(true));

    let first = left(&ctx, Addresses::Closed).await;
    assert!(first.why.why().contains("on no record"), "{first:?}");
    assert!(failing(&[first]));

    let second = left(&ctx, Addresses::Closed).await;
    assert!(!failing(&[second]));
}

/// The domain changed after the file was: the change holds and is said to be made, and it is
/// not done while the addresses under the old one may answer.
#[tokio::test]
async fn a_change_of_the_domain_names_the_addresses_the_changed_file_may_serve_still() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-changed-domain");
    let mut ctx = proxied_beside(&project, changed(true), installed(true));
    assert!(refront(&ctx).await.is_some());
    ctx.settings.stack_dir = Some(project.join("data").join("stack"));
    let at = crate::app::project::directory(&ctx).unwrap_or_default();
    let key = crate::plugin::key_file(&at, "proxy");
    assert!(std::fs::create_dir_all(key.parent().unwrap_or(&key)).is_ok());
    assert!(std::fs::write(&key, crate::test_support::CONTRACTED_KEY).is_ok());
    let settled = |agreement: Option<String>| {
        Command::Settings(crate::app::Settling::Set {
            values: [("domain".to_owned(), "home.example.org".to_owned())].into(),
            agreement,
        })
    };
    let reading = dispatch(settled(None), &ctx).await;
    let Ok(Outcome::Settings(reading)) = reading else {
        unreachable!("the change was not read: {reading:?}")
    };

    let agreement = reading.change.map(|change| change.agreement);
    let made = dispatch(settled(agreement), &ctx).await;
    let Ok(Outcome::Settings(made)) = made else {
        unreachable!("the change was refused: {made:?}")
    };

    assert!(made.change.is_some_and(|change| change.applied));
    let routes: Vec<&Unsettled> = made
        .unsettled
        .iter()
        .filter(|one| one.step == "The proxy's routes")
        .collect();
    assert!(
        matches!(routes.as_slice(), [one] if one.why.why().contains("comics.home.local")),
        "{:?}",
        made.unsettled
    );
    assert!(failing(&made.unsettled));
}

/// With nothing on record, taking a plugin off the machine that the household never reached
/// fails nothing, and taking one that it did cannot tell whether its address is closed.
#[tokio::test]
async fn only_the_removal_of_a_plugin_that_had_an_address_is_not_done() {
    let quiet = || {
        let placed = crate::test_support::a_placed("quiet", &[], Some(8080));
        crate::test_support::an_installed("quiet", vec![placed])
    };
    for (plugin, fails) in [("quiet", false), ("comics", true)] {
        let project =
            lemonfiber_fixtures::scratch::Scratch::new(&format!("front-changed-gone-{plugin}"));
        let everything = installed(true).into_iter().chain([quiet()]).collect();
        let mut ctx = proxied_beside(&project, changed(false), everything);
        ctx.settings.stack_dir = Some(project.join("data").join("stack"));
        let at = crate::app::project::directory(&ctx).unwrap_or_default();
        let key = crate::plugin::key_file(&at, "proxy");
        assert!(std::fs::create_dir_all(key.parent().unwrap_or(&key)).is_ok());
        assert!(std::fs::write(&key, crate::test_support::CONTRACTED_KEY).is_ok());
        let removing = |agreement: Option<String>| crate::app::plugins::Asked::Remove {
            plugin: plugin.to_owned(),
            consent: crate::app::plugins::Consent {
                agreement,
                ..crate::app::plugins::Consent::default()
            },
        };
        let read = crate::app::plugins::plugins(&ctx, &removing(None)).await;
        let read = read.unwrap_or_else(|why| unreachable!("the removal was not read: {why:?}"));

        let gone = crate::app::plugins::plugins(&ctx, &removing(read.agreement)).await;

        let gone = gone.unwrap_or_else(|why| unreachable!("the removal was refused: {why:?}"));
        assert!(gone.removal.is_some_and(|one| one.removed), "{plugin}");
        let routes = |one: &&Unsettled| one.step == "The proxy's routes";
        let said: Vec<Unsettled> = gone.unsettled.iter().filter(routes).cloned().collect();
        assert_eq!(said.len(), 1, "{plugin}: {:?}", gone.unsettled);
        assert_eq!(failing(&said), fails, "{plugin}: {said:?}");
    }
}

/// A whole start goes on where an address may be open that ought not to be, and names it.
#[tokio::test(start_paused = true)]
async fn a_start_names_the_address_the_changed_file_may_serve_still() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-changed-start");
    let ctx = proxied_beside(&project, changed(true), installed(true));
    assert!(refront(&ctx).await.is_some());
    now(&ctx, vec![the_proxy(true)]);
    let manifest = ctx.stack.checked_manifest(ctx.today());
    let manifest = manifest.unwrap_or_else(|why| unreachable!("the stack reads: {why:?}"));
    let up = crate::stack::compose::Action::Up;
    let report = crate::app::engine::lifecycle(&ctx.clone().rehearsing(), &[], &up).await;
    let mut report = report.unwrap_or_else(|why| unreachable!("a start is rehearsed: {why:?}"));
    report.unsettled.clear();

    let before = crate::app::engine::Containers::default();
    let start = (&up, &[][..], &before);
    let settled = crate::app::engine::settled_into(&ctx, &manifest, &mut report, start).await;

    assert!(settled.is_ok(), "{settled:?}");
    let routes = |one: &&Unsettled| one.step == "The proxy's routes";
    let said: Vec<Unsettled> = report.unsettled.iter().filter(routes).cloned().collect();
    assert!(
        matches!(said.as_slice(), [one] if one.why.why().contains("comics.home.local")),
        "{:?}",
        report.unsettled
    );
    assert!(!failing(&said), "a start goes on");
}
