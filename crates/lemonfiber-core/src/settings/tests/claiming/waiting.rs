//! A first start waits, within install's patience, for the adapter in front of the part to
//! say its upstream answers before it asks the claim.

use lemonfiber_fixtures::http::{Answer, Fake};

use super::{asked_at, claimed, claiming, CLAIM, OWNER, READY};
use crate::seed::State;

#[tokio::test(start_paused = true)]
async fn a_first_start_asks_the_claim_only_once_the_adapter_says_its_upstream_answers() {
    let http = Fake::by_path_in_turn(vec![
        (
            READY,
            vec![
                Answer::reply(200, "false"),
                Answer::reply(200, "false"),
                Answer::reply(200, "true"),
            ],
        ),
        (CLAIM, vec![Answer::reply(200, "\"ours\"")]),
        (
            OWNER,
            vec![
                Answer::reply(200, "\"open\""),
                Answer::reply(200, "\"ours\""),
            ],
        ),
    ]);
    let machine = claiming("slow-boot", http.clone());

    let states = claimed(&machine).await;

    assert_eq!(states, Some(vec![State::Wired]));
    assert_eq!(asked_at(&http, CLAIM), 1);
    let order: Vec<String> = http
        .requests()
        .iter()
        .map(|one| one.url.clone())
        .filter(|url| url.ends_with(READY) || url.ends_with(CLAIM))
        .collect();
    let first_claim = order.iter().position(|url| url.ends_with(CLAIM));
    assert!(first_claim.is_some_and(|at| at >= 3), "{order:?}");
    assert!(
        order.iter().take(3).all(|url| url.ends_with(READY)),
        "{order:?}"
    );
}
