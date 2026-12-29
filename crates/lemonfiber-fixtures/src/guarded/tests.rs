use super::*;

/// A guard enforces nothing it is asked about and presents an empty certificate.
#[tokio::test]
async fn a_guard_holds_nothing_and_presents_an_empty_certificate() {
    let kept = Kept::default();

    assert!(kept.guarding().await.is_ok_and(|held| held.is_none()));
    assert!(kept
        .certificate()
        .await
        .is_ok_and(|presented| presented.fingerprint.is_empty()));
    assert!(Guarding::tried(&kept)
        .await
        .is_ok_and(|tries| tries.is_empty()));
    assert!(kept.handed().is_empty());
}

/// A guard set to enforce an envelope answers it until it takes another, and one refusing
/// goes on answering it.
#[tokio::test]
async fn a_guard_set_to_enforce_answers_the_last_envelope_it_took() {
    let (held, next) = (
        crate::upstream::stream::guarded(),
        Guarded {
            kept_out: vec!["a".to_owned()],
            ..crate::upstream::stream::guarded()
        },
    );
    for (guard, after) in [(Kept::default(), &next), (Kept::refusing(), &held)] {
        let guard = guard.enforcing(held.clone());
        assert!(guard
            .guarding()
            .await
            .is_ok_and(|it| it.as_ref() == Some(&held)));
        let _ = guard.guard(&next).await;
        assert!(guard
            .guarding()
            .await
            .is_ok_and(|it| it.as_ref() == Some(after)));
    }
}

/// A guard set to answer neither question answers neither, and one set to answer who tried
/// a key does.
#[tokio::test]
async fn a_guard_answers_who_tried_and_nothing_it_is_set_to_keep_quiet_about() {
    let tries = vec![Tried {
        key: "a".to_owned(),
        from: "192.168.1.7".to_owned(),
        first: 1,
        last: 2,
        times: 3,
    }];
    let answering = Kept::default().tried(tries.clone());
    assert!(Guarding::tried(&answering)
        .await
        .is_ok_and(|it| it == tries));
    let quiet = Kept::default().untold().unlisted();
    assert!(quiet.guarding().await.is_err());
    assert!(Guarding::tried(&quiet).await.is_err());
}
