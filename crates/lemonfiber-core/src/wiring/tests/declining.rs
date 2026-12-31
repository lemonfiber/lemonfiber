//! Which media server the service that takes invitations back is linked to.

use super::stack;
use crate::plugin::first_party::{FirstParty, TRUSTED};
use crate::plugin::Installed;
use crate::test_support::media;
use crate::test_support::{a_contracted_media_server, first_party, MEDIA_ADAPTER, MEDIA_UPSTREAM};
use crate::wiring::{settle_trusting, Chosen, Reaches};

/// Every service the decline service is linked to by name among `installed`, with `chosen`.
fn linked(installed: &[Installed], chosen: &Chosen, trusted: &[FirstParty]) -> Vec<String> {
    let Some(manifest) = stack() else {
        unreachable!("the embedded stack parses");
    };
    settle_trusting(&manifest, installed, chosen, trusted)
        .into_iter()
        .filter(|one| one.by == "decline")
        .filter_map(|one| match one.reaches {
            Reaches::ByName { service, .. } => Some(service),
            Reaches::Asked { .. } => None,
        })
        .collect()
}

/// The household's accounts at the other server, which `chosen` names.
fn moved_to_the_other() -> (Vec<Installed>, Chosen) {
    let installed = media::moved()
        .into_iter()
        .chain([a_contracted_media_server(None)])
        .collect();
    let chosen = Chosen::read(Some(&format!("identity.source={MEDIA_ADAPTER}")));
    (installed, chosen)
}

/// The bundled servers, and the other one first-party beside them.
fn trusting_the_other() -> Vec<FirstParty> {
    TRUSTED
        .iter()
        .copied()
        .chain(first_party("contracted"))
        .collect()
}

#[test]
fn it_is_linked_to_the_server_that_holds_the_accounts_and_to_no_other() {
    let (installed, chosen) = moved_to_the_other();
    let trusted = trusting_the_other();

    assert_eq!(linked(&installed, &chosen, &trusted), [MEDIA_UPSTREAM]);
    let back = Chosen::read(Some(&format!("identity.source={}", media::ADAPTER)));
    assert_eq!(linked(&installed, &back, &trusted), [media::PLUGIN]);
}

/// While nothing settles which server holds the accounts, the one the stack names stands.
#[test]
fn the_server_the_stack_names_stands_while_none_is_settled() {
    let (contested, _) = moved_to_the_other();
    let trusted = trusting_the_other();

    for installed in [Vec::new(), contested] {
        assert_eq!(
            linked(&installed, &Chosen::default(), &trusted),
            [media::PLUGIN]
        );
    }
}

/// A server whose accounts are held outside the stack has none for the service to act on, and a
/// stranger's is handed no way to it.
#[test]
fn it_is_linked_to_no_server_it_does_not_act_on() {
    let (mut installed, chosen) = moved_to_the_other();

    assert!(linked(&installed, &chosen, TRUSTED).is_empty());

    for placed in installed.iter_mut().flat_map(|one| &mut one.services) {
        if placed.service == MEDIA_ADAPTER {
            placed.fields.accounts_at = Some("accounts.example".to_owned());
        }
    }
    assert!(linked(&installed, &chosen, &trusting_the_other()).is_empty());
}
