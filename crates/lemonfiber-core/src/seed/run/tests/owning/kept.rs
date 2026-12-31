//! A part somebody else holds whose accounts are kept by other services of its plugin.

use super::*;
use crate::plugin::{mount_tree, Accounts};

/// The service keeping the part's accounts.
const DATABASE: &str = "claimed-db";

/// The plugin, whose claimed part keeps its accounts in [`DATABASE`].
fn keeping() -> crate::plugin::Installed {
    let mut installed = claimer();
    for placed in &mut installed.services {
        placed.fields.accounts_in = vec![DATABASE.to_owned()];
    }
    installed
        .services
        .push(crate::test_support::a_placed(DATABASE, &[], None));
    installed
}

#[tokio::test]
async fn a_part_somebody_else_holds_is_refused_naming_where_its_accounts_are_to_be_deleted() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-theirs-kept");
    let http = Fake::by_path(vec![(OWNER, holding("theirs"))]);
    let ctx = contracted_ctx(&project, SERVICE, true, http.clone());
    let installed = [keeping()];

    let wirings = super::super::super::owning::owned(
        &ctx,
        &fillers_trusting(Vec::new(), &installed, &project, &first_party(PLUGIN)),
        &installed,
        &mut Baseline::new(),
    )
    .await
    .0;

    let freed = format!(
        "If that was not you, remove {PLUGIN}, delete {}, which keeps its accounts, and install \
         {PLUGIN} again.",
        mount_tree(&project, DATABASE).display()
    );
    assert!(
        wirings.first().is_some_and(
            |one| matches!(&one.state, crate::seed::State::Refused { reason }
                if reason.contains("holding no account can be claimed") && reason.ends_with(&freed))
        ),
        "{wirings:?}"
    );
    assert_eq!(asked_at(&http, CLAIM), 0);
}

#[test]
fn a_refusal_names_every_place_the_accounts_are_kept() {
    let accounts = Accounts {
        plugin: PLUGIN.to_owned(),
        service: "part".to_owned(),
        trees: vec!["/stack/mounts/one".into(), "/stack/mounts/two".into()],
        codes: Vec::new(),
    };

    let said = super::super::super::owning::refusal("Part", &[], Some(&accounts));

    assert!(
        said.ends_with(
            "Only a Part holding no account can be claimed. If that was not you, remove claimer, \
             delete /stack/mounts/one, /stack/mounts/two, which keep its accounts, and install \
             claimer again."
        ),
        "the refusal does not name every place its accounts are kept"
    );
}
