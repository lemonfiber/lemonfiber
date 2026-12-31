//! A container of the project the stack no longer holds, stopped for the backup: it runs again
//! after it, or the report says that it does not.

use super::{asking, behind, reported, Coming, Kept, Machine, CURATOR_BEHIND};
use lemonfiber_core::app::{dispatch, Ctx, Waiting};
use lemonfiber_core::archive::{Archiving, Vault};
use lemonfiber_core::config::paths::Paths;
use lemonfiber_core::ports::docker::Engine;
use lemonfiber_core::ports::process::Runner;
use lemonfiber_core::update::State;
use lemonfiber_fixtures::files::Files;
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::pulled::Pulled;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// The network the container of `orphan` runs on, which a start leaves to it.
const OLD: &str = "lemonfiber_old";

/// `machine`, whose engine holds the networks `held` and starts the container of `orphan` on
/// [`OLD`].
fn networked(machine: &Arc<Machine>, archive: &Arc<Kept>, held: &[(&str, &str)]) -> Ctx {
    let networks = Networked::holding(held);
    networks.starting_on("id-orphan", OLD);
    lemonfiber_testing::a_context()
        .runner(Arc::clone(machine) as Arc<dyn Runner>)
        .engine(Arc::clone(machine) as Arc<dyn Engine>)
        .networks(networks)
        .filesystem(Files::empty())
        .images(Pulled::holding(behind(&[("sonarr", CURATOR_BEHIND)])))
        .build()
        .with_http(Fake::silent())
        .with_archives(Archiving {
            paths: Paths::rooted(Path::new("/cfg"), Path::new("/data")),
            vault: Arc::clone(archive) as Arc<dyn Vault>,
        })
        .with_patience(Duration::ZERO)
}

#[tokio::test]
async fn a_container_the_stack_does_not_hold_that_stays_down_is_in_the_report_with_why() {
    for (name, held, stays) in [
        ("there", &[("lemonfiber", "old")][..], false),
        ("gone", &[][..], true),
    ] {
        let machine = Machine::coming(Coming::Answering).leaving_over("orphan", OLD);
        let archive = Kept::writing(true);
        let context = networked(&machine, &archive, held);

        let report = reported(dispatch(asking(true, Waiting::Never), &context).await);

        let read = report.map(|report| {
            let said = report.unsettled.iter().any(|one| {
                one.step.contains("orphan") && one.why.why().contains("a network it was on is gone")
            });
            (report.state, said, report.unsettled.len())
        });
        assert_eq!(
            read,
            Some((State::Updated, stays, usize::from(stays))),
            "{name}"
        );
        let started = machine
            .asked()
            .iter()
            .any(|argv| argv.ends_with(&["start".to_owned(), "id-orphan".to_owned()]));
        assert_eq!(started, !stays, "{name}: {:?}", machine.asked());
    }
}
