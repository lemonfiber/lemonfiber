//! `identity.source` across its contract: one script run against an identity source in
//! process and through the contract, which must answer alike and be told alike.

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::passwords::{a_password, another_password};
use lemonfiber_ports::service::{
    Allowed, Entered, HoldAside, Household, MediaServer, Member, Signed, Unrated,
};

use super::{contracted, crosses_alike, source};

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
            "withdraw",
            "allow",
            "claimable",
            "suspend",
            "lock"
        ]
    );
}

/// What is asked of the invited account is asked while it is there and switched on: an account
/// that is off or gone has nothing to tell of how it opens or when it locks.
#[test]
fn the_invited_account_is_asked_about_before_it_is_switched_off_or_gone() {
    let source = source::capability();
    let at = |name: &str| source.operations.iter().position(|one| one.name == name);

    for asked in ["opens_without_password", "lock_after"] {
        for over in ["suspend", "withdraw"] {
            assert!(
                at("claimable") < at(asked) && at(asked) < at(over),
                "{asked} is asked after {over}"
            );
        }
    }
}

/// Whether somebody was in a new account before its password stood is one of two words. An answer
/// without it leaves it not known, and any other word is no answer of the contract.
#[tokio::test]
async fn whether_somebody_was_in_a_new_account_is_one_of_two_words_or_not_known() {
    let capability = source::capability();
    let invite = capability
        .operations
        .iter()
        .find(|one| one.name == "invite");
    let Some(invite) = invite else {
        unreachable!("an identity source is asked to invite")
    };
    let member = serde_json::to_value(Member::default()).unwrap_or_default();
    for (word, read) in [
        (None, Some(None)),
        (Some("nobody"), Some(Some(Entered::Nobody))),
        (Some("put-out"), Some(Some(Entered::PutOut))),
        (Some("not-known"), None),
        (Some("somebody"), None),
    ] {
        let mut answer = member.clone();
        if let (Some(fields), Some(word)) = (answer.as_object_mut(), word) {
            fields.insert("entered".to_owned(), word.into());
        }
        let client = contracted(Fake::always(Answer::reply(200, answer.to_string())));

        assert_eq!(
            invite.judged(&client).await.is_ok(),
            read.is_some(),
            "{word:?}"
        );
        let made = source::Adapter(client).invite("Sam", None).await;
        assert_eq!(made.ok().map(|made| made.entered), read, "{word:?}");
    }
}
