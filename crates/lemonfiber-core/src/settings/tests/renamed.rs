//! A service told the addresses it answers at, on a machine renamed since: said in the diagnosis
//! and beside a link, and told again by the next act that changes the stack.

use std::sync::Arc;

use lemonfiber_fixtures::ports::Renamed;
use lemonfiber_fixtures::support::{Recording, Reporting};

use super::answering::PLUGIN;
use super::changing::{agreed, holding, running, upped, Machine};
use crate::app::project::{misnamed, named_again, untold};
use crate::app::Ctx;
use crate::doctor::Verdict;
use crate::platform::Environment;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::process::Output;
use crate::seed::State;

/// The address the service refuses once the machine is called `den`.
const REFUSED: &str = "den.local:25600";

/// What is said beside a link the service refuses.
const SAID: &str =
    "This machine has a new name. Run `lemonfiber up` once, or this link is refused.";

/// The plugins installed on the machine of `ctx`.
fn installed(ctx: &Ctx) -> Vec<crate::plugin::Installed> {
    crate::app::plugins::read_or_empty(ctx).installed().to_vec()
}

/// Write the project of `ctx` as it stands now.
fn written(ctx: &Ctx) {
    let text = ctx
        .stack
        .checked_manifest(ctx.today())
        .ok()
        .map(|manifest| crate::app::project::current(ctx, &manifest, &installed(ctx)).text)
        .unwrap_or_default();
    assert!(crate::app::project::kept(ctx, &text).is_ok());
}

/// The service running from the entry the project of `machine` holds for it now.
fn runs(machine: &mut Machine) {
    let entry = crate::app::project::digests(&machine.ctx).remove("komga");
    assert!(entry.is_some());
    machine.ctx.seams.engine = Arc::new(
        Reporting::holding(&["komga"], Lifecycle::Running, Health::Healthy).labelled(
            "komga",
            entry.as_deref(),
            &[],
        ),
    );
}

/// A Mac called `my-mac` when its service was made, and `now` since.
async fn renamed(name: &str, now: Option<&str>) -> Machine {
    let mut machine = holding(&format!("renamed-{name}"), running(&["komga"]), PLUGIN);
    machine.ctx.environment = Environment::MacOs;
    machine.ctx = machine
        .ctx
        .clone()
        .with_site(Renamed::called(Some("my-mac")));
    named_again(&machine.ctx, &[], &installed(&machine.ctx)).await;
    written(&machine.ctx);
    runs(&mut machine);
    machine.ctx = machine.ctx.clone().with_site(Renamed::called(now));
    machine
}

/// Each service of `machine` that refuses its name, with the address.
async fn refusing(machine: &Machine) -> Vec<(String, String)> {
    let found = misnamed(&machine.ctx).await;
    found
        .into_iter()
        .map(|one| (one.service, one.refused))
        .collect()
}

/// The one service, with the address it refuses.
fn refused() -> Vec<(String, String)> {
    vec![("komga".to_owned(), REFUSED.to_owned())]
}

#[tokio::test]
async fn a_service_refuses_the_name_only_once_the_machine_has_another() {
    assert_eq!(refusing(&renamed("same", Some("my-mac")).await).await, []);
    assert_eq!(refusing(&renamed("cased", Some("My-Mac")).await).await, []);
    assert_eq!(refusing(&renamed("unsaid", None).await).await, []);
    assert_eq!(refusing(&renamed("empty", Some(" ")).await).await, []);
    assert_eq!(
        refusing(&renamed("other", Some("den")).await).await,
        refused()
    );
}

#[tokio::test]
async fn a_machine_that_answers_to_no_name_is_not_asked_it() {
    let mut machine = renamed("linux", Some("den")).await;
    let site = Renamed::called(Some("den"));
    machine.ctx = machine.ctx.clone().with_site(site.clone());
    machine.ctx.environment = Environment::LinuxNative;

    assert_eq!(refusing(&machine).await, []);
    assert_eq!(site.times(), 0);
}

#[tokio::test]
async fn it_still_refuses_where_the_project_holds_the_name_and_its_container_is_the_old_one() {
    let mut machine = renamed("behind", Some("den")).await;
    named_again(&machine.ctx, &[], &installed(&machine.ctx)).await;
    written(&machine.ctx);

    assert_eq!(refusing(&machine).await, refused());

    runs(&mut machine);
    assert_eq!(refusing(&machine).await, [], "made again since");
}

#[tokio::test]
async fn a_machine_given_its_old_name_back_is_refused_by_no_container_made_under_it() {
    let mut machine = renamed("back", Some("den")).await;
    named_again(&machine.ctx, &[], &installed(&machine.ctx)).await;
    written(&machine.ctx);
    machine.ctx = machine
        .ctx
        .clone()
        .with_site(Renamed::called(Some("my-mac")));
    named_again(&machine.ctx, &[], &installed(&machine.ctx)).await;

    assert_eq!(refusing(&machine).await, []);
}

#[tokio::test]
async fn a_link_the_service_refuses_says_so_and_every_other_does_not() {
    let machine = renamed("link", Some("den")).await;

    let link = crate::app::invite::household_address(&machine.ctx, 25600).await;
    let other = crate::app::invite::household_address(&machine.ctx, 8096).await;

    assert_eq!(untold(&machine.ctx, Some("den")).await, [REFUSED]);
    assert_eq!(
        link.map(|link| (link.url, link.caution)),
        Some((format!("http://{REFUSED}"), Some(SAID.to_owned())))
    );
    assert_eq!(other.map(|link| link.caution), Some(None));
}

#[tokio::test]
async fn the_way_in_says_so_beside_the_service_there() {
    let machine = renamed("way-in", Some("den")).await;

    let report = crate::door::run::front_door(&machine.ctx, crate::app::Doorway::default())
        .await
        .ok();

    let cautioned: Vec<String> = report
        .into_iter()
        .flat_map(|report| {
            let beside = report.beside.into_iter().map(|one| one.address);
            std::iter::once(report.address).chain(beside).flatten()
        })
        .filter(|address| address.caution.as_deref() == Some(SAID))
        .map(|address| address.url)
        .collect();
    assert_eq!(cautioned, [format!("http://{REFUSED}")]);
}

#[tokio::test]
async fn a_diagnosis_names_it_with_the_command() {
    let machine = renamed("doctor", Some("den")).await;

    let narrowing = crate::doctor::Narrowing::parse("services.machine-name");
    let report = Box::pin(crate::app::engine::diagnose(
        &machine.ctx,
        &narrowing.unwrap_or_else(|| unreachable!("a check is named by its identifier")),
        false,
    ))
    .await;

    let found = report
        .ok()
        .map(|report| report.findings)
        .unwrap_or_default();
    assert!(
        matches!(found.as_slice(), [one] if matches!(&one.verdict, Verdict::Warn(problem)
            if problem.code.as_str() == "SETTING-17" && problem.meaning.contains(REFUSED))),
        "{found:?}"
    );
}

#[tokio::test]
async fn a_change_of_any_setting_tells_it_the_name() {
    let machine = renamed("setting", Some("den")).await;

    assert!(agreed(&machine.ctx, "domain", Some("home.arpa"))
        .await
        .is_ok());

    let text = std::fs::read_to_string(&machine.document).unwrap_or_default();
    assert!(text.contains(REFUSED), "{text}");
    assert!(!text.contains("my-mac.local"), "{text}");
}

#[tokio::test]
async fn a_seed_makes_it_again_under_the_name_and_a_rehearsal_says_it_would() {
    let mut machine = renamed("seed", Some("den")).await;
    let rehearsed = crate::seed::run::seed_names(&machine.ctx.clone().rehearsing()).await;
    assert!(
        matches!(
            rehearsed.map(|one| one.state),
            Some(State::WouldWire { .. })
        ),
        "a rehearsal says it"
    );
    assert_eq!(upped(&machine.runner).len(), 0);

    let seeded = crate::seed::run::seed_names(&machine.ctx).await;

    let text = std::fs::read_to_string(&machine.document).unwrap_or_default();
    assert!(text.contains(REFUSED), "{text}");
    assert_eq!(upped(&machine.runner).len(), 1);
    assert!(
        matches!(seeded.map(|one| one.state),
            Some(State::Restarted { service, left: None }) if service == "komga"),
        "it was started again"
    );
    runs(&mut machine);
    assert!(crate::seed::run::seed_names(&machine.ctx).await.is_none());
}

#[tokio::test]
async fn a_service_that_does_not_run_is_left_to_its_start() {
    let mut machine = renamed("stopped", Some("den")).await;
    machine.ctx.seams.engine = Arc::new(Reporting::absent());

    assert!(crate::seed::run::seed_names(&machine.ctx).await.is_none());
    assert!(crate::seed::run::retold(&machine.ctx).await.is_none());
    assert_eq!(upped(&machine.runner).len(), 0);
}

#[tokio::test]
async fn an_engine_that_will_not_make_it_again_is_said_with_the_command() {
    let mut machine = renamed("refused", Some("den")).await;
    machine.ctx.seams.runner = Arc::new(Recording::answering(Ok(Output {
        status: Some(1),
        stdout: String::new(),
        stderr: "the engine is busy".to_owned(),
    })));

    let left = crate::seed::run::retold(&machine.ctx).await;
    let seeded = crate::seed::run::seed_names(&machine.ctx).await;

    assert!(
        left.as_ref()
            .is_some_and(|one| !one.kept && one.remedy.detail.as_deref() == Some("lemonfiber up")),
        "{left:?}"
    );
    assert!(
        matches!(seeded.map(|one| one.state), Some(State::Failed { .. })),
        "the seed says it too"
    );
}
