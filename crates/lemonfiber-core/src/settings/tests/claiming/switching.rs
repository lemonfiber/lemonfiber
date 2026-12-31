//! A switch whose start the engine refused part of the way: what it started first is
//! claimed or stopped again, as any start's is.

use lemonfiber_fixtures::support::Keyed;
use lemonfiber_ports::process::Output;

use super::{answering, asked_at, claiming, entered, Machine, ADAPTER, CLAIM};

/// `machine` with an engine that refuses every start, the library and each of `beside`
/// running on it.
fn failing(machine: &mut Machine, beside: &[&'static str]) -> std::sync::Arc<Keyed> {
    let runner = Keyed::answering(
        vec![(
            "up",
            Ok(Output {
                status: Some(1),
                stdout: String::new(),
                stderr: "a port was taken".to_owned(),
            }),
        )],
        Ok(Output {
            status: Some(0),
            stdout: String::new(),
            stderr: String::new(),
        }),
    );
    machine.ctx.seams.runner = runner.clone();
    let running: Vec<&str> = lemonfiber_fixtures::stack::LIBRARY
        .iter()
        .copied()
        .chain(beside.iter().copied())
        .collect();
    machine.ctx.seams.engine =
        std::sync::Arc::new(crate::test_support::contracted_engine(&running));
    runner
}

#[tokio::test(start_paused = true)]
async fn a_switch_whose_start_fails_still_claims_or_stops_what_it_first_started() {
    let http = answering(&["open", "open"], &["open", "open"]);
    let mut machine = claiming("switch-failing", http.clone());
    assert!(entered(&machine).await.is_err());
    assert_eq!(asked_at(&http, CLAIM), 1);
    let runner = failing(&mut machine, &["answering", ADAPTER]);

    let switched = crate::app::engine::switch(&machine.ctx, &["library".to_owned()], None).await;

    let report = switched.ok();
    assert_eq!(report.as_ref().and_then(|one| one.status), Some(1));
    let unclaimed: Vec<String> = report
        .map(|one| one.first.unclaimed)
        .unwrap_or_default()
        .into_iter()
        .map(|one| one.service)
        .collect();
    assert_eq!(unclaimed, vec!["answering".to_owned()]);
    assert_eq!(asked_at(&http, CLAIM), 2);
    let stops: Vec<Vec<String>> = runner
        .seen()
        .into_iter()
        .filter(|argv| argv.iter().any(|word| word == "stop"))
        .collect();
    assert!(
        stops
            .iter()
            .any(|argv| argv.iter().any(|word| word == "answering")),
        "{stops:?}"
    );
}

/// A start that fails part of the way may have started the stream guard, which a restore left
/// holding nothing: that it was not handed what it enforces is said.
#[tokio::test(start_paused = true)]
async fn a_switch_whose_start_fails_after_a_restore_says_the_guard_holds_nothing() {
    use crate::test_support::{a_stream_guard, media, STREAM_GUARD};
    let http = answering(&["ours", "ours"], &["ours", "ours"]);
    let mut machine = claiming("switch-failing-restored", http);
    let mut register = crate::app::plugins::read(&machine.ctx).unwrap_or_default();
    for one in media::moved().into_iter().chain([a_stream_guard(1)]) {
        assert!(register.record(one).is_ok());
    }
    let kept = crate::app::plugins::kept_at(&machine.ctx);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    let env = machine.ctx.settings.env_file.clone().unwrap_or_default();
    let chosen = format!("stream.guard={STREAM_GUARD}");
    assert!(crate::config::store::set(&env, crate::wiring::FILLS_KEY, &chosen).is_ok());
    let config = env.parent().unwrap_or(&env);
    let nothing = crate::app::keeping_out::made::Record::default();
    let owed = crate::app::keeping_out::made::after_a_restore(config, nothing, true);
    assert!(owed.is_ok(), "{owed:?}");
    failing(&mut machine, &[STREAM_GUARD]);

    let switched = crate::app::engine::switch(&machine.ctx, &["library".to_owned()], None).await;

    let Ok(report) = switched else {
        unreachable!("a refused start is reported: {switched:?}");
    };
    assert_eq!(report.status, Some(1));
    assert!(
        report
            .unsettled
            .iter()
            .any(|one| one.step == "The stream guard's envelope"),
        "{:?}",
        report.unsettled
    );
}
