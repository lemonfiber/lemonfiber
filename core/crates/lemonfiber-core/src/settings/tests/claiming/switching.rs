//! A switch whose start the engine refused part of the way: what it started first is
//! claimed or stopped again, as any start's is.

use lemonfiber_fixtures::support::Keyed;
use lemonfiber_ports::process::Output;

use super::{answering, asked_at, claiming, entered, ADAPTER, CLAIM};

#[tokio::test(start_paused = true)]
async fn a_switch_whose_start_fails_still_claims_or_stops_what_it_first_started() {
    let http = answering(&["open", "open"], &["open", "open"]);
    let mut machine = claiming("switch-failing", http.clone());
    assert!(entered(&machine).await.is_err());
    assert_eq!(asked_at(&http, CLAIM), 1);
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
        .chain(["answering", ADAPTER])
        .collect();
    machine.ctx.seams.engine =
        std::sync::Arc::new(crate::test_support::contracted_engine(&running));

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
