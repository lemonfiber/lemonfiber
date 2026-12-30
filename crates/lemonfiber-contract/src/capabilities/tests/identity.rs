//! `identity.source` across its contract: one script run against an identity source in
//! process and through the contract, which must answer alike and be told alike.

use lemonfiber_fixtures::passwords::{a_password, another_password};
use lemonfiber_ports::service::{Allowed, HoldAside, Household, MediaServer, Signed, Unrated};

use super::{crosses_alike, source};

/// Every operation of the capability, once, each answer written down.
async fn script<I: MediaServer + Household>(source: &I) -> Vec<String> {
    let allowed = Allowed {
        libraries: Some(vec!["films".to_owned()]),
        age_limit: Some(12),
        unrated: Some(Unrated::HeldBack),
    };
    let (right, chosen) = (a_password(), another_password());
    let signed = Signed {
        id: "ana".to_owned(),
        token: "token".to_owned(),
    };
    let aside = HoldAside {
        provider: "own".to_owned(),
        allowed: 5,
    };
    vec![
        format!("{:?}", source.startup_completed().await),
        format!("{:?}", source.create_admin("admin", &chosen).await),
        format!("{:?}", source.household().await),
        format!("{:?}", source.whoever("ana", &right, "phone").await),
        format!("{:?}", source.whoever("ana", &chosen, "phone").await),
        format!("{:?}", source.standing(&signed).await),
        format!("{:?}", source.invite("Sam", None).await),
        format!("{:?}", source.invite("Sam", Some(&chosen)).await),
        format!("{:?}", source.reset("b8e4", &chosen, true).await),
        format!("{:?}", source.unhold("b8e4", &aside).await),
        format!("{:?}", source.claim("Sam", &chosen, "phone").await),
        format!("{:?}", source.claim("Ana", &chosen, "phone").await),
        format!("{:?}", source.unclaim("b8e4").await),
        format!("{:?}", source.withdraw("b8e4").await),
        format!(
            "{:?}",
            source
                .when_invited(lemonfiber_ports::Instant::from_seconds(1_790_812_800))
                .await
        ),
        format!(
            "{:?}",
            source
                .passwords_changed(lemonfiber_ports::Instant::from_seconds(1_790_812_800))
                .await
        ),
        format!("{:?}", source.libraries().await),
        format!("{:?}", source.ratings().await),
        format!("{:?}", source.country().await),
        format!("{:?}", source.allow("a7f3", &allowed).await),
        format!("{:?}", source.claimable("b8e4", &Allowed::default()).await),
        format!("{:?}", source.suspend("admin").await),
        format!("{:?}", source.sessions("a7f3").await),
        format!("{:?}", source.signs_devices_in().await),
        format!("{:?}", source.sign_in_by_code("phone").await),
        format!("{:?}", source.signed_by_code("code-for-phone").await),
        format!("{:?}", source.signed_by_code("code-for-tablet").await),
        format!("{:?}", source.opens_without_password("a7f3").await),
        format!("{:?}", source.opens_without_password("b8e4").await),
        format!("{:?}", source.opens_without_password("off").await),
        format!("{:?}", source.opens_without_password("directory").await),
        format!("{:?}", source.lock_after("a7f3", 5).await),
    ]
}

#[tokio::test]
async fn an_identity_source_answers_and_is_told_through_its_contract_as_it_is_in_process() {
    crosses_alike!(
        script,
        source::Adapter,
        [
            "admin",
            "invite",
            "invite",
            "reset",
            "unhold",
            "claim",
            "claim",
            "unclaim",
            "withdraw",
            "allow",
            "claimable",
            "suspend",
            "lock"
        ]
    );
}
