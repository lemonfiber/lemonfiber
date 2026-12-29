//! What the diagnosis says of a service lemonfiber does not hold.

use super::*;

#[tokio::test]
async fn nothing_to_name_passes() {
    let said = UnownedCheck::new(Vec::new()).run().await;

    assert!(
        matches!(said.as_slice(), [one] if matches!(one.verdict, Verdict::Pass { .. })),
        "{said:?}"
    );
}

#[tokio::test]
async fn a_closed_service_and_one_nobody_owns_are_each_warned_of_with_what_to_do() {
    for (standing, code, command) in [
        (Ownerless::Closed, NOT_OPENED, Some("lemonfiber seed")),
        (Ownerless::Lost, OWNERLESS, Some("lemonfiber seed")),
        (Ownerless::Nobodys, OWNERLESS, None),
    ] {
        let said = UnownedCheck::new(vec![Unowned::of("seerr", "Seerr", standing)])
            .run()
            .await;

        assert!(
            matches!(said.as_slice(), [one] if matches!(&one.verdict, Verdict::Warn(problem)
                if problem.code == code
                    && problem.summary.contains("Seerr")
                    && problem.remedies.first().and_then(|one| one.detail.as_deref()) == command)),
            "{said:?}"
        );
    }
}
