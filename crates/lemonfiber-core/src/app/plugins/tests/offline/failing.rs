//! A start that installs a part and then fails: the install held, and what did not follow it
//! is named in what the start came to.

use async_trait::async_trait;
use lemonfiber_ports::process::{Failure, Output, Runner};

use super::*;

/// The parts between the household and the stack, which the install's routes are for.
const PROXY: [&str; 2] = ["caddy", "caddy-adapter"];

/// Compose failing to bring the forms up, and starting an installed part's own services.
struct Failing(Arc<Serving>);

#[async_trait]
impl Runner for Failing {
    async fn run(&self, argv: &[String]) -> Result<Output, Failure> {
        let answered = self.0.run(argv).await?;
        let forms = argv.iter().any(|word| word == "up") && !argv.iter().any(|word| word == "--");
        Ok(if forms {
            lemonfiber_fixtures::support::refused("no such image")
        } else {
            answered
        })
    }
}

/// A machine offering [`PART`], whose proxy runs and answers nothing that reads, and whose
/// forms do not come up.
fn unproxied(name: &str) -> Ctx {
    let serving = watching();
    let mut ctx = fresh(name, &serving);
    let running = [&[ADAPTER], PROXY.as_slice()].concat();
    ctx.seams.engine = Arc::new(
        Reporting::holding(&running, Lifecycle::Running, Health::Healthy).publishing(&[(
            ADAPTER,
            "127.0.0.1",
            8080,
        )]),
    );
    ctx.seams.runner = Arc::new(Failing(serving));
    ctx
}

/// Whether `report` is of a start that failed, naming the proxy's routes as what did not
/// follow the install.
fn failed_naming_the_routes(report: &LifecycleReport) -> bool {
    report.status == Some(1)
        && report
            .unsettled
            .iter()
            .any(|one| one.step == "The proxy's routes")
}

#[tokio::test]
async fn a_start_that_failed_names_what_did_not_follow_the_install_before_it() {
    let ctx = unproxied("offline-failing");
    let offer = up(&ctx, None).await.ok().and_then(yes);
    assert!(offer.is_some());

    let report = up(&ctx, offer).await;

    assert!(
        report.as_ref().is_ok_and(failed_naming_the_routes),
        "{report:?}"
    );
    assert_eq!(counted(reading(&ctx).await), Some(1));
}

#[tokio::test]
async fn a_switch_that_failed_names_it_as_well() {
    let ctx = unproxied("offline-failing-switched");
    let offer = switch(&ctx, None).await.ok().and_then(yes);
    assert!(offer.is_some());

    let report = switch(&ctx, offer).await;

    assert!(
        report.as_ref().is_ok_and(failed_naming_the_routes),
        "{report:?}"
    );
}

#[tokio::test]
async fn a_streamed_start_that_failed_names_it_as_well() {
    let ctx = unproxied("offline-failing-streamed");
    let offer = up(&ctx, None).await.ok().and_then(yes);
    let opened = crate::app::start_progress(&ctx, &library(), &[], offer.as_ref()).await;
    let Ok((_progress, before)) = opened else {
        unreachable!("the start was refused: {:?}", opened.err())
    };

    let report = crate::app::started(&ctx, &library(), &[], (Some(1), &before)).await;

    assert!(
        report.as_ref().is_ok_and(failed_naming_the_routes),
        "{report:?}"
    );
}
