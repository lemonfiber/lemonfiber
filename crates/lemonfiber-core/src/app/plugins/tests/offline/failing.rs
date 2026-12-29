//! A start that installs a part and then fails: the install held, and what did not follow it
//! is named in what the start came to.

use super::*;

/// The proxy's service, which the install's routes are for.
const PROXY: &str = "proxy";

/// A machine offering [`PART`], whose proxy is installed, runs and could not be asked, and
/// whose forms do not come up.
fn unproxied(name: &str) -> Ctx {
    let serving = Arc::new(Serving::listing("", MANIFEST).refusing_the_forms("no such image"));
    let mut ctx = fresh(name, &serving);
    ctx.seams.engine =
        Arc::new(
            Reporting::holding(&[ADAPTER, PROXY], Lifecycle::Running, Health::Healthy)
                .publishing(&[(ADAPTER, "127.0.0.1", 8080)]),
        );
    let mut register = crate::plugin::Register::empty();
    let proxy = crate::test_support::contracted("routed", PROXY, "proxy.front");
    assert!(register.record(proxy).is_ok());
    let kept = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    let chosen =
        ctx.settings.env_file.as_deref().map(|env| {
            crate::config::store::set(env, crate::wiring::FILLS_KEY, "proxy.front=proxy")
        });
    assert!(chosen.is_some_and(|chosen| chosen.is_ok()));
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
    assert_eq!(counted(reading(&ctx).await), Some(2));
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
