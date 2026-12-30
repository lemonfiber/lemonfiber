//! Proving a plugin again a service of which a proof did not hold for: started for it where it is
//! held back, asked as it runs where it could not be stopped.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::ports::Chance;
use lemonfiber_fixtures::support::{spoke, Question, Recording};

use super::changing::{running, Machine};
use super::owing::{owing, SECRET};
use crate::app::plugins::{plugins, Asked, Consent};
use crate::error::codes::stack::SERVICE_WAITING;
use crate::error::Problem;
use crate::plugin::{Reproof, Stands};
use crate::settings::{Keeping, Source};
use crate::test_support::a_mark;

/// The service of the plugin, which goes by its name.
const SERVICE: &str = "answering";

/// A machine whose service holds its key where `is_keyed`, owes a proof that did not hold and
/// stands as `stands`, that proof being answered with `status` from now on.
fn marked(name: &str, stands: Stands, (is_keyed, status): (bool, u16)) -> Machine {
    let mut machine = owing(&format!("proving-{name}"), status);
    if is_keyed {
        let at = crate::settings::secrets_at(&machine.ctx).unwrap_or_default();
        let key = Keeping {
            name: SECRET,
            value: "a-key",
            from: Source::Operator,
            at: 1,
        };
        let kept = crate::settings::kept(&at, &[key], &Chance::cycling(), &|_| Ok(()));
        assert!(kept.is_ok());
    }
    let is_stopped = Arc::new(AtomicBool::new(stands == Stands::Stopped));
    let mut register = crate::app::plugins::read_or_empty(&machine.ctx);
    register.changing(SERVICE, |one| {
        one.mark(vec![crate::plugin::Mark {
            stands,
            ..a_mark(SERVICE)
        }]);
    });
    let at = crate::app::plugins::kept_at(&machine.ctx);
    assert!(crate::app::record::keep(at.as_deref(), &register).is_ok());
    let (up, down) = (Arc::clone(&is_stopped), Arc::clone(&is_stopped));
    let runner = Recording::answering(Ok(spoke("")))
        .on("up", move || up.store(false, Ordering::Relaxed))
        .on("stop", move || down.store(true, Ordering::Relaxed));
    machine.runner = Arc::new(runner);
    machine.ctx.seams.runner = machine.runner.clone();
    machine.ctx.seams.engine = Arc::new(running(&[SERVICE]).stopped_while(&is_stopped));
    machine
}

/// What proving the plugin again came to, `agreement` answering its offer, and that offer.
async fn proved(
    machine: &Machine,
    agreement: Option<String>,
) -> Result<(Reproof, Option<String>), Box<Problem>> {
    let asked = Asked::Prove {
        plugin: SERVICE.to_owned(),
        consent: Consent {
            agreement,
            ..Consent::default()
        },
    };
    let report = plugins(&machine.ctx, &asked).await?;
    let Some(proof) = report.proof else {
        unreachable!("it says what proving came to")
    };
    Ok((proof, report.agreement))
}

/// The same, read first and then agreed to; the reading asks and starts nothing.
async fn agreed(machine: &Machine) -> (Reproof, Reproof) {
    let Ok((read, offer)) = proved(machine, None).await else {
        unreachable!("it can be read")
    };
    assert!(!machine.runner.ran("up") && !machine.runner.ran("stop"));
    match proved(machine, offer).await {
        Ok((done, _)) => (read, done),
        Err(why) => unreachable!("the offer stands: {why:?}"),
    }
}

/// Whether the service still carries a mark and owes its proof.
fn is_owing(machine: &Machine) -> bool {
    let register = crate::app::plugins::read_or_empty(&machine.ctx);
    let mut installed = register.installed().iter();
    installed.any(|one| !one.marked.is_empty() && one.owed == ["answers"])
}

#[tokio::test]
async fn a_service_held_back_for_a_proof_is_started_asked_it_again_and_goes_on_where_it_holds() {
    let machine = marked("holds", Stands::Stopped, (true, 200));

    let (read, done) = agreed(&machine).await;

    assert_eq!((read.starts, read.runs), (vec![SERVICE.to_owned()], vec![]));
    assert_eq!(read.first.proved.len(), 1);
    assert!(read.first.proved.iter().all(|one| one.came_to.is_none()));
    assert!(done.cleared, "{done:?}");
    assert!(machine.runner.ran("up") && !machine.runner.ran("stop"));
    assert!(!is_owing(&machine));
}

#[tokio::test]
async fn a_proof_that_does_not_hold_again_stops_the_service_and_leaves_it_marked() {
    let machine = marked("fails", Stands::Stopped, (true, 503));

    let (_, done) = agreed(&machine).await;

    assert!(!done.cleared);
    assert_eq!(done.first.stopped, [SERVICE]);
    assert!(machine.runner.ran("stop"));
    assert!(is_owing(&machine));
}

/// One that still runs is neither started nor restarted: it is asked as it runs, and stopped where
/// the proof does not hold.
#[tokio::test]
async fn a_service_left_running_is_asked_as_it_runs() {
    for status in [200, 503] {
        let stands = Stands::Running { because: None };
        let machine = marked(&format!("runs-{status}"), stands, (true, status));

        let (read, done) = agreed(&machine).await;

        assert_eq!((read.starts, read.runs), (vec![], vec![SERVICE.to_owned()]));
        assert!(!machine.runner.ran("up") && !machine.runner.ran("restart"));
        assert_eq!(done.cleared, status == 200, "{done:?}");
        assert_eq!(machine.runner.ran("stop"), status != 200);
        assert_eq!(is_owing(&machine), status != 200);
    }
}

/// Where the engine does not say what runs, one that may run is not started.
#[tokio::test]
async fn nothing_is_started_where_the_engine_does_not_say_what_runs() {
    let stands = Stands::Running { because: None };
    let mut machine = marked("unlisted", stands, (true, 200));
    let engine = running(&[SERVICE]).refusing(&[Question::List]);
    machine.ctx.seams.engine = Arc::new(engine);

    assert!(proved(&machine, None).await.is_err());
    assert!(!machine.runner.ran("up") && is_owing(&machine));
}

/// Whatever else holds it back refuses it, and nothing starts.
#[tokio::test]
async fn a_service_that_waits_for_its_key_as_well_is_refused_for_it() {
    let machine = marked("unkeyed", Stands::Stopped, (false, 200));

    let refused = proved(&machine, None).await.err();

    assert_eq!(refused.as_ref().map(|why| why.code), Some(SERVICE_WAITING));
    let detail = refused.and_then(|why| why.detail).unwrap_or_default();
    assert!(detail.contains(SECRET), "{detail}");
    assert!(!machine.runner.ran("up"));
}

/// With nothing marked it starts nothing, as before.
#[tokio::test]
async fn a_plugin_nothing_is_marked_of_is_proved_with_nothing_started() {
    let machine = owing("proving-unmarked", 200);
    let http = Fake::always(Answer::reply(200, "{}"));
    let ctx = machine.ctx.clone().with_http(http);
    let machine = Machine { ctx, ..machine };

    let (read, done) = agreed(&machine).await;

    assert!(read.starts.is_empty() && read.runs.is_empty() && read.first.proved.is_empty());
    assert!(done.asked && done.first.proved.is_empty());
    assert!(!machine.runner.ran("up") && !machine.runner.ran("stop"));
}
