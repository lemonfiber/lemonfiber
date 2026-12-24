//! A seed over a part whose adapter echoes the minted password in its refusal: the report
//! holds none of it, whatever the seed's claim came to.

use lemonfiber_fixtures::http::{Answer, Fake};

use super::{asked_at, claiming, entered, minted, CLAIM, OWNER, READY};
use crate::app::{dispatch, Command, Outcome};

#[tokio::test(start_paused = true)]
async fn a_seed_whose_adapter_echoes_the_minted_password_reports_none_of_it() {
    let echoed = format!(
        r#"{{"type":"refused","detail":"could not sign in as {}"}}"#,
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
}
