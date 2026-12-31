//! A confirmed update with no service to move and a plugin to bring along: the stack is
//! stopped, captured and started again before the plugin is touched.

use std::sync::Arc;

use lemonfiber_fixtures::staged::{Coming, Machine};
use lemonfiber_fixtures::support::Reporting;

use super::*;
use crate::app::fixtures::FakeArchive;
use crate::plugin::Installed;
use crate::ports::docker::{Health, Lifecycle};
use crate::test_support::adapted::parts_recorded;
use crate::test_support::{a_context, a_password, aged, env_at, torrent};

/// The plugin that is behind.
const PART: &str = "seerr";

/// A machine with every part installed, [`PART`] at an earlier release's copy and as
/// `change` makes it, whose engine and runner are `machine` and whose backups `archive`
/// takes.
fn behind(
    name: &str,
    (machine, archive): (&Arc<Machine>, &Arc<FakeArchive>),
    change: impl Fn(&mut Installed),
) -> Ctx {
    let env_file = env_at(name, &a_password());
    let kept = env_file.with_file_name("kept");
    let stack = env_file.with_file_name("data").join("stack");
    let mut ctx = a_context()
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(stack),
            ..crate::config::Settings::default()
        })
        .holding(env_file)
        .build()
        .with_archives(crate::archive::Archiving {
            paths: crate::config::paths::Paths::rooted(&kept, &kept),
            vault: Arc::clone(archive) as Arc<dyn crate::archive::Vault>,
        })
        .with_images(lemonfiber_fixtures::pulled::Pulled::holding(Vec::new()))
        .with_patience(std::time::Duration::ZERO);
    ctx.seams.engine = Arc::clone(machine) as Arc<dyn crate::ports::docker::Engine>;
    ctx.seams.runner = Arc::clone(machine) as Arc<dyn crate::ports::process::Runner>;
    parts_recorded(&ctx);
    aged(&ctx, PART, change);
    ctx
}

/// A confirmed update of [`PART`] alone.
fn confirmed() -> Asked {
    Asked {
        service: Some(PART.to_owned()),
        confirm: true,
        ..asking()
    }
}

/// Whether one of the commands `machine` was asked for holds the word `word`.
fn ran(machine: &Machine, word: &str) -> bool {
    machine
        .asked()
        .iter()
        .any(|argv| argv.iter().any(|one| one == word))
}

/// Whether `machine` was asked to fetch an image before the stack was stopped, as an update
/// with a service to move asks it.
fn fetched_before_the_stop(machine: &Machine) -> bool {
    machine
        .asked()
        .iter()
        .take_while(|argv| argv.iter().all(|word| word != "stop"))
        .any(|argv| argv.iter().any(|word| word == "pull"))
}

#[tokio::test]
async fn a_plugin_is_brought_along_only_once_the_stack_is_backed_up() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Arc::new(FakeArchive::roomy());
    let ctx = behind("update-behind", (&machine, &archive), |_| ());

    let report = Box::pin(update(&ctx, confirmed())).await;

    assert_eq!(archive.writes().len(), 1, "{report:?}");
    assert!(ran(&machine, "stop"));
    assert!(!fetched_before_the_stop(&machine), "{:?}", machine.asked());
    let Ok(report) = report else {
        unreachable!("the update answers: {report:?}")
    };
    assert!(report.backup.is_some());
    assert!(report.changes.is_empty());
    assert_ne!(report.state, Standing::Current);
    assert_eq!(
        report
            .moved
            .iter()
            .map(|one| (one.plugin.as_str(), one.from.is_some()))
            .collect::<Vec<_>>(),
        vec![(PART, true)]
    );
}

#[tokio::test]
async fn a_plugin_that_would_not_be_updated_stops_and_backs_up_nothing() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Arc::new(FakeArchive::roomy());
    let ctx = behind("update-behind-refused", (&machine, &archive), |one| {
        for placed in &mut one.services {
            "999.0.0".clone_into(&mut placed.tag);
        }
    });

    let report = Box::pin(update(&ctx, confirmed())).await;

    assert!(archive.writes().is_empty());
    assert!(!ran(&machine, "stop"));
    assert!(
        report.as_ref().is_ok_and(
            |report| matches!(report.moved.as_slice(), [one] if !one.taken && one.why.is_some())
                && report.state == Standing::Failed
                && report.moves.iter().any(|one| one.plugin == PART)
        ),
        "{report:?}"
    );
}

/// A stack whose services all stand on their pins is not current while a plugin has an
/// update on offer, and what the update's backup would interrupt is named beside it; a run
/// that is not told to wait for that is refused before anything stops.
#[tokio::test]
async fn a_plugin_that_is_behind_is_an_update_available_and_names_what_it_would_interrupt() {
    let machine = Machine::coming(Coming::Answering).beside(Arc::new(torrent::running()));
    let archive = Arc::new(FakeArchive::roomy());
    let mut ctx = behind("update-behind-offered", (&machine, &archive), |_| ());
    ctx.settings.protocols = crate::config::Protocols::both();
    let (at, coming) = torrent::transfers(&[torrent::carrying()]);
    let ctx = ctx.with_http(lemonfiber_fixtures::http::Fake::by_path_in_turn(vec![(
        at,
        vec![coming],
    )]));
    torrent::moved_in(&ctx);

    let read = Box::pin(update(&ctx, asking())).await;
    let refused = Box::pin(update(&ctx, confirmed())).await.err();

    assert!(
        read.as_ref().is_ok_and(|report| {
            report.state == Standing::UpdatesAvailable
                && report.changes.is_empty()
                && report.moves.iter().any(|one| one.plugin == PART)
                && report
                    .in_flight
                    .iter()
                    .any(|one| one.contains(torrent::CARRIED))
        }),
        "{read:?}"
    );
    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(crate::error::codes::update::STILL_TRANSFERRING),
        "{refused:?}"
    );
    assert!(archive.writes().is_empty());
}

/// A download client that runs and does not answer counts as one still downloading: the
/// reading names it, an update told nothing is refused and names it, and one told to
/// interrupt names it in its report.
#[tokio::test]
async fn a_client_that_does_not_answer_is_named_and_refuses_the_update() {
    let client = [torrent::PLUGIN];
    let machine = Machine::coming(Coming::Answering).beside(running(&client));
    let archive = Arc::new(FakeArchive::roomy());
    let mut ctx = behind("update-behind-silent", (&machine, &archive), |_| ());
    ctx.settings.protocols = crate::config::Protocols::both();
    let ctx = ctx.with_http(lemonfiber_fixtures::http::Fake::silent());
    torrent::moved_in(&ctx);
    let named = |unread: &[crate::app::Unread]| {
        unread
            .iter()
            .map(|one| one.service.clone())
            .collect::<Vec<_>>()
    };

    let read = Box::pin(update(&ctx, asking())).await;
    let refused = Box::pin(update(&ctx, confirmed())).await.err();

    assert_eq!(
        read.map(|report| (report.in_flight.len(), named(&report.in_flight_unread))),
        Ok((0, vec![torrent::PLUGIN.to_owned()]))
    );
    assert_eq!(
        refused.map(|why| (why.code, why.summary.contains(torrent::PLUGIN))),
        Some((crate::error::codes::update::STILL_TRANSFERRING, true))
    );
    assert!(archive.writes().is_empty());

    let interrupting = Asked {
        underway: Underway::Interrupted,
        ..confirmed()
    };
    let ran = Box::pin(update(&ctx, interrupting)).await;
    assert_eq!(
        ran.map(|report| (
            report.in_flight_unread.len(),
            named(&report.interrupted_unread)
        )),
        Ok((0, vec![torrent::PLUGIN.to_owned()]))
    );
}

/// An update told to wait for a client that never answers is refused naming it and both ways
/// out, with nothing stopped and nothing backed up.
#[tokio::test(start_paused = true)]
async fn an_update_whose_wait_ends_on_a_silent_client_stops_nothing() {
    let machine = Machine::coming(Coming::Answering).beside(running(&[torrent::PLUGIN]));
    let archive = Arc::new(FakeArchive::roomy());
    let mut ctx = behind("update-behind-waited", (&machine, &archive), |_| ());
    ctx.settings.protocols = crate::config::Protocols::both();
    let ctx = ctx.with_http(lemonfiber_fixtures::http::Fake::silent());
    torrent::moved_in(&ctx);

    let waiting = Asked {
        underway: Underway::Finishes,
        ..confirmed()
    };
    let refused = Box::pin(update(&ctx, waiting)).await.err();

    assert_eq!(
        refused.as_ref().map(|why| why.code),
        Some(crate::error::codes::life::CLIENT_SILENT),
        "{refused:?}"
    );
    let ways: Vec<String> = refused
        .map(|why| why.remedies)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|one| one.detail)
        .collect();
    assert!(ways.iter().any(|one| one.contains("--wait")), "{ways:?}");
    assert!(
        ways.iter().any(|one| one.contains("--interrupt")),
        "{ways:?}"
    );
    assert!(!ran(&machine, "stop"), "{:?}", machine.asked());
    assert!(archive.writes().is_empty());
}

/// Each of `services` running.
fn running(services: &[&str]) -> Arc<Reporting> {
    Arc::new(Reporting::holding(
        services,
        Lifecycle::Running,
        Health::Healthy,
    ))
}

/// A confirmed update of [`PART`] alone, answering `offer`.
fn answering(offer: String) -> Asked {
    Asked {
        offer: Some(offer),
        ..confirmed()
    }
}

/// The reading before the yes names what the run then stops: everything that runs, the proxy
/// among it, and each service of the plugin once more.
#[tokio::test]
async fn what_an_update_says_it_stops_is_what_it_stops() {
    let stopped = ["caddy", PART, "sonarr"];
    let machine = Machine::coming(Coming::Answering).beside(running(&stopped));
    let archive = Arc::new(FakeArchive::roomy());
    let ctx = behind("update-behind-stops", (&machine, &archive), |_| ());
    let own: Vec<String> = crate::app::plugins::read_or_empty(&ctx)
        .installed()
        .iter()
        .filter(|one| one.plugin == PART)
        .flat_map(|one| &one.services)
        .map(|placed| placed.service.clone())
        .collect();

    let read = Box::pin(update(
        &ctx,
        Asked {
            confirm: false,
            ..confirmed()
        },
    ))
    .await;
    let Ok(read) = read else {
        unreachable!("the update is read: {read:?}")
    };
    assert!(!ran(&machine, "stop"));
    let run = Box::pin(update(&ctx, answering(read.offer.clone()))).await;

    assert!(read.backs_up);
    assert_eq!(read.interrupts, stopped);
    assert_eq!(read.proxy.as_deref(), Some("caddy"));
    assert!(
        read.moves
            .iter()
            .any(|one| one.plugin == PART && one.interrupts == own),
        "{:?}",
        read.moves
    );
    assert!(ran(&machine, "stop"));
    assert!(
        run.as_ref()
            .is_ok_and(|run| run.backs_up
                && (&run.interrupts, &run.proxy) == (&read.interrupts, &read.proxy)),
        "{run:?}"
    );
}

/// A yes given to stopping some services is no yes to stopping another.
#[tokio::test]
async fn a_yes_given_before_another_service_ran_is_refused() {
    let machine = Machine::coming(Coming::Answering).beside(running(&[PART]));
    let archive = Arc::new(FakeArchive::roomy());
    let ctx = behind("update-behind-other", (&machine, &archive), |_| ());
    let read = Box::pin(update(
        &ctx,
        Asked {
            confirm: false,
            ..confirmed()
        },
    ))
    .await;
    let offer = read.map(|report| report.offer).unwrap_or_default();

    let machine = machine.beside(running(&[PART, "sonarr"]));
    let refused = Box::pin(update(&ctx, answering(offer))).await.err();

    assert!(
        refused.as_ref().is_some_and(|problem| {
            problem.code == crate::error::codes::update::UPDATE_MOVED
                && problem.meaning.contains("sonarr was started")
        }),
        "{refused:?}"
    );
    assert!(!ran(&machine, "stop"));
}

/// A run of a service on its schedule that is going while the update is read is neither named
/// nor counted, as the update does not stop it, so the yes given then stands once it ended.
#[tokio::test]
async fn a_run_that_is_going_leaves_the_offer_as_it_is_without_it() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Arc::new(FakeArchive::roomy());
    let ctx = behind("update-behind-once", (&machine, &archive), |_| ());
    let once = Reporting::holding(&["recyclarr"], Lifecycle::Running, Health::None).running_once();
    let kept = || Reporting::holding(&[PART], Lifecycle::Running, Health::Healthy);
    let mut read = Vec::new();
    for engine in [kept().alongside(once), kept()] {
        let _ = Arc::clone(&machine).beside(Arc::new(engine));
        let report = Box::pin(update(&ctx, asking())).await;
        read.push(report.map(|report| (report.offer, report.interrupts)).ok());
    }

    let named: Vec<&[String]> = read
        .iter()
        .flatten()
        .map(|(_, interrupts)| interrupts.as_slice())
        .collect();
    assert_eq!(named, [[PART.to_owned()], [PART.to_owned()]]);
    assert_eq!(read.first(), read.last());
}

/// A run of a service on its schedule that does not end refuses the update before anything
/// stops, since the backup copies what that run may be writing.
#[tokio::test(start_paused = true)]
async fn an_update_a_run_stands_in_the_way_of_stops_nothing() {
    let once = Reporting::holding(&["recyclarr"], Lifecycle::Running, Health::None).running_once();
    let kept = Reporting::holding(&[PART], Lifecycle::Running, Health::Healthy);
    let machine = Machine::coming(Coming::Answering).beside(Arc::new(kept.alongside(once)));
    let archive = Arc::new(FakeArchive::roomy());
    let ctx = behind("update-behind-a-run", (&machine, &archive), |_| ());

    let refused = Box::pin(update(&ctx, confirmed())).await.err();

    assert!(
        refused.as_ref().is_some_and(|problem| {
            problem.code == crate::error::codes::life::RUN_STILL_GOING
                && problem.summary.contains("recyclarr")
        }),
        "{refused:?}"
    );
    assert!(!ran(&machine, "stop"));
}

/// A service that keeps falling over and coming back is the same service on every reading, so
/// the yes given to one reading stands for the next.
#[tokio::test]
async fn a_service_that_keeps_coming_back_leaves_the_offer_as_it_was() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Arc::new(FakeArchive::roomy());
    let ctx = behind("update-behind-flapping", (&machine, &archive), |_| ());
    let mut offers = Vec::new();
    for lifecycle in [Lifecycle::Running, Lifecycle::Restarting, Lifecycle::Paused] {
        let engine = Reporting::holding(&[PART, "sonarr"], lifecycle, Health::Healthy);
        let _ = Arc::clone(&machine).beside(Arc::new(engine));
        let read = Box::pin(update(&ctx, asking())).await;
        offers.push(read.map(|report| (report.offer, report.interrupts)).ok());
    }

    assert!(
        offers.first().is_some_and(|first| {
            first
                .as_ref()
                .is_some_and(|(_, interrupts)| interrupts.contains(&"sonarr".to_owned()))
                && offers.iter().all(|one| one == first)
        }),
        "{offers:?}"
    );
}
