//! Whatever starts a stopped service whose network went creates its container again first,
//! its volumes kept, and a rehearsal names it and does nothing.

use std::sync::Arc;

use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::{spoke, Recording, Reporting};

use super::sweeping::{machine_running, running};
use crate::app::{Command, Ctx, Outcome, Restarting};
use crate::ports::docker::{Endpoint, Health, Lifecycle};

/// The service that is started, and the network it has with its adapter alone.
const SERVICE: &str = "prowlarr";
const OWN: &str = "own__prowlarr";

/// What runs beside it.
const BESIDE: [&str; 4] = ["flaresolverr", "nzbhydra2", "trackarr", "caddy"];

/// A machine holding the networks `held`, whose container of [`SERVICE`] does `lifecycle` and
/// was put on the network [`OWN`] of the id `tied`; with every command it runs.
fn machine(
    name: &str,
    held: &[(&str, &str)],
    (lifecycle, tied): (Lifecycle, &str),
) -> (Scratch, Ctx, Arc<Recording>) {
    let network = format!("lemonfiber_{OWN}");
    let networks = Networked::holding(held);
    networks.standing(
        &format!("id-{SERVICE}"),
        Endpoint {
            network: network.clone(),
            id: tied.to_owned(),
            address: None,
            aliases: vec![SERVICE.to_owned()],
        },
    );
    let own = Reporting::holding(&[SERVICE], lifecycle, Health::None).labelled(
        SERVICE,
        None,
        &[network.as_str()],
    );
    let engine = running(&BESIDE).alongside(own);
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (dir, ctx) = machine_running(
        &format!("severed-{name}"),
        &networks,
        runner.clone(),
        engine,
    );
    (dir, ctx, runner)
}

/// Each way the operator starts [`SERVICE`], with the word its command carries.
fn starts() -> [(&'static str, Command, &'static str); 4] {
    let forms = || vec!["search".to_owned()];
    let services = || vec![SERVICE.to_owned()];
    [
        (
            "whole",
            Command::Up {
                forms: forms(),
                offer: None,
            },
            "up",
        ),
        (
            "named",
            Command::Start {
                forms: forms(),
                services: services(),
            },
            "up",
        ),
        (
            "restarted",
            Command::Restart(Restarting {
                forms: forms(),
                services: services(),
                offer: None,
            }),
            "restart",
        ),
        (
            "switched",
            Command::Switch {
                forms: forms(),
                offer: None,
            },
            "up",
        ),
    ]
}

/// Where among `ran` the first command carrying `word` stands, of those aimed at [`SERVICE`]
/// where `aimed`.
fn at(ran: &[Vec<String>], word: &str, aimed: bool) -> Option<usize> {
    ran.iter().position(|argv| {
        argv.iter().any(|one| one == word) && (!aimed || argv.iter().any(|one| one == SERVICE))
    })
}

#[tokio::test]
async fn each_way_of_starting_it_creates_it_again_first_and_takes_no_volume() {
    for (name, start, word) in starts() {
        let (_dir, ctx, runner) = machine(name, &[], (Lifecycle::Exited, "an-earlier-one"));

        let said = crate::app::dispatch(start, &ctx).await;

        let ran = runner.seen();
        let (gone, begun) = (at(&ran, "rm", true), at(&ran, word, false));
        assert!(
            gone.is_some() && gone < begun,
            "{name}: {ran:?} {:?}",
            said.err()
        );
        assert!(
            !ran.iter()
                .flatten()
                .any(|word| word == "-v" || word == "--volumes" || word == "volume"),
            "{name}: {ran:?}"
        );
        if word == "restart" {
            let made = at(&ran, "create", true);
            assert!(gone < made && made < begun, "{name}: {ran:?}");
        }
    }
}

#[tokio::test]
async fn a_rehearsal_of_each_names_it_and_runs_nothing() {
    for (name, start, _) in starts() {
        let (_dir, ctx, runner) = machine(name, &[], (Lifecycle::Exited, "an-earlier-one"));

        let said = crate::app::dispatch(start, &ctx.rehearsing()).await;

        let Ok(Outcome::Lifecycle(report)) = said else {
            unreachable!("{name} is rehearsed: {said:?}")
        };
        let named = crate::model::CreatedAgain {
            service: SERVICE.to_owned(),
            running: false,
        };
        assert_eq!(report.created_again, [named], "{name}");
        assert!(runner.seen().is_empty(), "{name}: {:?}", runner.seen());
    }
}

#[tokio::test]
async fn a_restart_leaves_one_that_runs_and_one_whose_network_is_there_as_they_are() {
    let whole = format!("lemonfiber_{OWN}-0");
    for (name, held, was) in [
        ("up", &[][..], (Lifecycle::Running, "an-earlier-one")),
        (
            "there",
            &[("lemonfiber", OWN)][..],
            (Lifecycle::Exited, whole.as_str()),
        ),
    ] {
        let (_dir, ctx, runner) = machine(&format!("left-{name}"), held, was);
        let restart = Command::Restart(Restarting {
            forms: vec!["search".to_owned()],
            services: vec![SERVICE.to_owned()],
            offer: None,
        });

        let _ = crate::app::dispatch(restart, &ctx).await;

        let ran = runner.seen();
        assert!(at(&ran, "restart", true).is_some(), "{name}: {ran:?}");
        assert!(
            at(&ran, "rm", false).is_none() && at(&ran, "create", false).is_none(),
            "{name}: {ran:?}"
        );
    }
}

#[tokio::test]
async fn a_rehearsal_says_where_the_engine_does_not_answer_for_a_stopped_one() {
    for (name, start, _) in starts() {
        let was = (Lifecycle::Exited, "an-earlier-one");
        let (_dir, mut ctx, _) = machine(&format!("unsaid-{name}"), &[], was);
        ctx.seams.networks = Networked::unstanding(&[]);

        let said = crate::app::dispatch(start, &ctx.rehearsing()).await;

        let Ok(Outcome::Lifecycle(report)) = said else {
            unreachable!("{name} is rehearsed: {said:?}")
        };
        assert!(report.created_again.is_empty(), "{name}");
        assert!(
            report
                .created_again_unread
                .as_ref()
                .is_some_and(|why| why.contains(SERVICE)),
            "{name}: {:?}",
            report.created_again_unread
        );
    }
}
