//! What the diagnosis says of a service lemonfiber does not hold.

use super::*;

/// The services a test says lemonfiber does not hold.
struct Standing(Vec<Unowned>);

#[async_trait]
impl Stands for Standing {
    async fn unowned(&self) -> Vec<Unowned> {
        self.0.clone()
    }
}

/// What the check finds where `unowned` is.
async fn found(unowned: Vec<Unowned>) -> Vec<Finding> {
    let check = UnownedCheck::new(Arc::new(Standing(unowned)));
    assert_eq!(check.category(), Category::Config);
    check.run().await
}

#[tokio::test]
async fn nothing_to_name_passes() {
    let said = found(Vec::new()).await;

    assert!(
        matches!(said.as_slice(), [one] if matches!(one.verdict, Verdict::Pass { .. })),
        "{said:?}"
    );
}

#[tokio::test]
async fn a_closed_service_and_one_nobody_owns_are_each_warned_of_with_what_to_do() {
    for (standing, code, command) in [
        (Ownerless::Closed, NOT_OPENED, Some("lemonfiber seed")),
        (Ownerless::Reachable, OWNERLESS, Some("lemonfiber up")),
        (Ownerless::Lost, OWNERLESS, Some("lemonfiber seed")),
        (
            Ownerless::Elsewhere,
            PART_UNCLAIMED,
            Some("lemonfiber seed"),
        ),
        (
            Ownerless::SignedOut,
            PART_UNCLAIMED,
            Some("lemonfiber seed"),
        ),
        (Ownerless::Nobodys, OWNERLESS, None),
    ] {
        let said = found(vec![Unowned::of("seerr", "Seerr", standing)]).await;

        assert!(
            matches!(said.as_slice(), [one] if matches!(&one.verdict, Verdict::Warn(problem)
                if problem.code == code
                    && problem.summary.contains("Seerr")
                    && problem.remedies.first().and_then(|one| one.detail.as_deref()) == command)),
            "{said:?}"
        );
    }
}
