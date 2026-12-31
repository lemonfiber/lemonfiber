//! A part claimed through an outside account by a plugin from before that account could be
//! opted out.

use super::*;

/// What claiming the part comes to with the account held outside at `accounts_at`, its adapter
/// speaking a minor that declares no opt-out.
async fn claimed(name: &str, accounts_at: Option<&str>) -> Option<crate::seed::Severity> {
    let project = lemonfiber_fixtures::scratch::Scratch::new(name);
    let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("ours"))]);
    let ctx = contracted_ctx(&project, SERVICE, true, http);
    let mut installed = claimer_at(1);
    for placed in &mut installed.services {
        placed.fields.accounts_at = accounts_at.map(str::to_owned);
    }
    let fillers = fillers_trusting(
        Vec::new(),
        std::slice::from_ref(&installed),
        &project,
        &first_party(PLUGIN),
    );
    let installed = std::slice::from_ref(&installed);
    super::super::super::owning::owned(&ctx, &fillers, installed, &mut Baseline::new())
        .await
        .0
        .into_iter()
        .next()
        .map(|one| one.severity)
}

#[tokio::test]
async fn an_outside_account_that_could_not_be_opted_out_is_warned_of() {
    let warned = claimed("owning-unopted", Some("accounts.example")).await;

    assert!(
        matches!(&warned, Some(crate::seed::Severity::Warning { breakage, remediation })
            if breakage.contains("owner.claim below minor 2")
                && remediation.contains("lemonfiber plugin update ")),
        "{warned:?}"
    );
    assert_eq!(
        claimed("owning-unopted-house", None).await,
        Some(crate::seed::Severity::Informational)
    );
}
