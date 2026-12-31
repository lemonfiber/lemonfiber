//! `invite.decline` across its contract: one script run against a decline service in
//! process and through the contract, which must answer alike and be told alike.

use lemonfiber_fixtures::passwords::{a_password, another_password};
use lemonfiber_ports::service::{ActedOn, Claimed, Declinable, Declining, Invitations, LocksOf};

use super::{crosses_alike, decline};

/// Every operation of the capability, each answer written down.
async fn script<D: Declining>(decline: &D) -> Vec<String> {
    let invitations = Invitations {
        claimed: Some(Claimed::OwnWrites),
        invitations: vec![
            Declinable {
                token: "ab".repeat(32),
                account: "a7f3".to_owned(),
                name: "Ana".to_owned(),
                issued: 1_799_000_000,
                lapses: 1_800_000_000,
                sealed: "c2VhbGVk".to_owned(),
                code: true,
                keep: false,
            },
            Declinable {
                token: "cd".repeat(32),
                account: "b8e4".to_owned(),
                name: "Bo".to_owned(),
                issued: 1_799_086_400,
                lapses: 1_800_086_400,
                sealed: "b3RoZXI=".to_owned(),
                code: false,
                keep: true,
            },
        ],
        least: Some(8),
    };
    let server = ActedOn {
        native: "jellyfin".to_owned(),
        address: "https://media:8920".to_owned(),
        locks: Some(LocksOf::Named {
            accounts: vec!["a7f3".to_owned()],
        }),
    };
    let pins = ["ab".repeat(32)];
    let (key, chosen) = (a_password(), another_password());
    let short: String = chosen.chars().take(5).collect();
    vec![
        format!("{:?}", decline.hold(&key, &pins, None).await),
        format!("{:?}", decline.hold(&key, &pins, Some(server)).await),
        format!("{:?}", decline.held().await),
        format!("{:?}", decline.apply_invitations(&invitations).await),
        format!("{:?}", decline.refusals().await),
        format!("{:?}", decline.lapses().await),
        format!("{:?}", decline.claim("used", &chosen).await),
        format!("{:?}", decline.claim("closed", &chosen).await),
        format!("{:?}", decline.claim("unanswered", &chosen).await),
        format!("{:?}", decline.claim("beside", &chosen).await),
        format!("{:?}", decline.claim("doubted", &chosen).await),
        format!("{:?}", decline.claim("before", &chosen).await),
        format!("{:?}", decline.claim("open", &short).await),
        format!("{:?}", decline.claim("open", &chosen).await),
        format!("{:?}", decline.claims().await),
        format!("{:?}", decline.locks().await),
        format!("{:?}", decline.page().await),
        format!("{:?}", decline.reaches().await),
    ]
}

#[tokio::test]
async fn a_decline_service_answers_and_is_told_through_its_contract_as_it_is_in_process() {
    crosses_alike!(
        script,
        decline::Adapter,
        [
            "hold",
            "hold",
            "held",
            "apply_invitations",
            "refusals",
            "lapses",
            "claim",
            "claim",
            "claim",
            "claim",
            "claim",
            "claim",
            "claim",
            "claim",
            "claims",
            "locks",
            "page",
            "reaches"
        ]
    );
}
