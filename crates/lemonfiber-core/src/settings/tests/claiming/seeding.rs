//! A seed over a part whose adapter echoes the minted password in its refusal: the report
//! holds none of it, whatever the seed's claim came to. A settings change that seeds says
//! what its seed stopped, and refuses as a start that stopped it would.

use lemonfiber_fixtures::http::{Answer, Fake};

use lemonfiber_fixtures::support::Keyed;

use super::{
    CLAIM, OWNER, READY, answering, asked_at, claiming, claiming_from, entered, minted,
    stopped_the_part,
};
use crate::app::{Command, Outcome, dispatch};
use crate::error::codes::life::{UNCLAIMED_RUNNING, UNCLAIMED_STOPPED};
use crate::ports::process::Output;

#[tokio::test(start_paused = true)]
async fn a_seed_whose_adapter_echoes_the_minted_password_reports_none_of_it() {
    let echoed = format!(
        r#"{{"type":"refused","detail":"could not sign in as {}","own_words":true}}"#,
        minted()
    );
    let http = Fake::by_path_in_turn(vec![
        (READY, vec![Answer::reply(200, "true")]),
        (
            CLAIM,
            vec![Answer::served(500, "application/problem+json", echoed)],
        ),
        (OWNER, vec![Answer::reply(200, "\"open\"")]),
    ]);
    let machine = claiming("seeding-echoing", http.clone());
    let first = entered(&machine).await;
    assert!(first.is_err(), "the first start could not claim the part");
    let asked = asked_at(&http, CLAIM);

    let outcome = dispatch(Command::Seed, &machine.ctx).await;

    assert!(
        asked_at(&http, CLAIM) > asked,
        "the seed asked the claim again"
    );
    let Ok(Outcome::Seed(report)) = outcome else {
        unreachable!("the seed ran to a report")
    };
    let said = serde_json::to_string(&report).unwrap_or_default();
    assert!(
        !said.contains(&minted()),
        "the minted password reached the seed report"
    );
    assert!(
        said.contains("could not sign in as <withheld>"),
        "the refusal is said with the password withheld"
    );
    assert!(
        !report.outstanding().is_empty(),
        "the claim is left to be made"
    );
    let heard = std::sync::Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let mut later = machine.ctx.clone();
    later.narrator = heard.clone();
    crate::seed::run::unconnected::said(&later).await;
    assert!(
        heard
            .said()
            .iter()
            .any(|line| line.contains("still to be made")),
        "a later start says it: {:?}",
        heard.said()
    );
}

/// A runner every stop it is asked answers with `status`, and every other program as done.
fn stopping_with(status: i32) -> std::sync::Arc<Keyed> {
    let answered = |status| {
        Ok(Output {
            status: Some(status),
            stdout: String::new(),
            stderr: "it would not stop".to_owned(),
        })
    };
    Keyed::answering(vec![("stop", answered(status))], answered(0))
}

#[tokio::test(start_paused = true)]
async fn a_change_whose_seed_stops_a_part_it_could_not_claim_refuses_saying_so() {
    for (name, status, code) in [
        ("seeding-stopped", 0, UNCLAIMED_STOPPED),
        ("seeding-left", 1, UNCLAIMED_RUNNING),
    ] {
        let http = answering(&["open"], &["open"]);
        let mut machine = claiming_from(name, http.clone(), &super::unheld::needing_nothing());
        let runner = stopping_with(status);
        machine.ctx.seams.runner = runner.clone();

        let changed =
            super::super::changing::agreed(&machine.ctx, crate::plex_link::SETTING, Some("owner"))
                .await;

        let refused = changed.err();
        assert_eq!(
            refused.as_ref().map(|problem| problem.code),
            Some(code),
            "{name}: {refused:?}"
        );
        assert!(
            refused
                .and_then(|problem| problem.detail)
                .is_some_and(|detail| detail.starts_with("answering")),
            "{name}"
        );
        assert!(asked_at(&http, CLAIM) >= 1, "{name}");
        let seen = runner.seen();
        assert!(stopped_the_part(&seen), "{name}: {seen:?}");
        assert_eq!(
            crate::settings::recorded_value(&machine.ctx, crate::plex_link::SETTING).as_deref(),
            Some("owner"),
            "{name}"
        );
    }
}
