use lemonfiber_ports::service::{Claiming, Claims, CodeUsed, Declining, LockedOuts};

use super::Decline;

#[tokio::test]
async fn a_decline_service_answers_the_claims_and_locks_a_test_gives_it() {
    let claims = Claims {
        claims: Vec::new(),
        codes: vec![CodeUsed {
            account: "a7f3".to_owned(),
            at: 7,
        }],
    };
    let locks = LockedOuts {
        locks: Vec::new(),
        unlooked_since: Some(9),
        unread: Vec::new(),
    };
    let service = Decline::default()
        .claiming(Claiming::Claimed, claims.clone())
        .locking(locks.clone());

    let claimed = service
        .claim("secret", &crate::passwords::a_password())
        .await;
    assert!(claimed.is_ok_and(|came| came == Claiming::Claimed));
    assert!(service.claims().await.is_ok_and(|held| held == claims));
    assert!(service.locks().await.is_ok_and(|held| held == locks));
}

#[tokio::test]
async fn a_decline_service_refuses_what_a_test_has_it_refuse_and_opens_nothing_unasked() {
    let refusing = Decline::default().refusing(&["claim", "claims", "locks"]);
    assert!(
        refusing
            .claim("secret", &crate::passwords::a_password())
            .await
            .is_err()
    );
    assert!(refusing.claims().await.is_err());
    assert!(refusing.locks().await.is_err());

    let unasked = Decline::default()
        .claim("secret", &crate::passwords::a_password())
        .await;
    assert!(unasked.is_ok_and(|came| came == Claiming::NotOpen));
}
