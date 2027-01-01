use super::{INDEXER_KEY, USENET_LOGIN, Withheld};
use crate::plugin::{Grant, Owner};
use crate::test_support::usenet;

/// A grant of `credential`, whose owner is `owner`, to the Usenet client's plugin.
fn a_grant(credential: &str, owner: Owner) -> Grant {
    Grant {
        credential: credential.to_owned(),
        owner,
        serves: USENET_LOGIN.capability.to_owned(),
        asks: Some(usenet::PLUGIN.to_owned()),
        at: Some(crate::instant::Instant::from_seconds(1)),
    }
}

/// The shipped stack with the Usenet client's plugin holding `granted`, trusting `trusted`
/// as first-party, and what the Usenet login is withheld by at its adapter.
fn withheld(
    granted: Vec<Grant>,
    trusted: &[crate::plugin::first_party::FirstParty],
) -> Option<Withheld> {
    let (Ok(stack), Some(mut client)) = (
        lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK),
        usenet::moved(),
    ) else {
        unreachable!("the shipped stack and the Usenet client's plugin read")
    };
    client.granted = granted;
    let fillers = crate::test_support::stack_fillers(stack.services, &[client], None, trusted);
    let adapter = fillers.service(usenet::ADAPTER)?;
    assert!(
        USENET_LOGIN
            .fillers(&fillers)
            .any(|one| one.id == adapter.id)
    );
    fillers.withholds(USENET_LOGIN, adapter)
}

/// **The stack's own and a first-party plugin's client are handed the login.**
#[test]
fn a_first_party_client_is_handed_the_login() {
    assert_eq!(
        withheld(Vec::new(), crate::plugin::first_party::EMBEDDED),
        None
    );
}

/// **A third-party client is not handed the login without a grant, and the cure is named.**
#[test]
fn a_third_party_client_without_a_grant_is_withheld_the_login_naming_the_cure() {
    let withheld = withheld(Vec::new(), &[]);
    assert!(withheld.is_some());
    let Some(withheld) = withheld else {
        return;
    };

    assert_eq!(withheld.plugin, usenet::PLUGIN);
    assert_eq!(withheld.setting, "USENET_PASS");
    assert_eq!(
        withheld.cure(),
        "lemonfiber credentials grant sabnzbd USENET_PASS"
    );
    let said = withheld.reason("SABnzbd");
    assert!(said.contains("third-party plugin"));
    assert!(said.contains("lemonfiber credentials grant sabnzbd USENET_PASS"));
}

/// **Only the operator's grant of the login lets it through.** The same setting granted as
/// a service's, and the operator's grant of the indexer key, let nothing cross.
#[test]
fn only_the_operators_grant_of_the_login_lets_it_through() {
    assert_eq!(
        withheld(vec![a_grant("USENET_PASS", Owner::Operator)], &[]),
        None
    );
    assert!(
        withheld(
            vec![a_grant("USENET_PASS", Owner::Service("sabnzbd".to_owned()))],
            &[]
        )
        .is_some()
    );
    assert!(withheld(vec![a_grant(INDEXER_KEY.setting, Owner::Operator)], &[]).is_some());
}

/// **Ending the grant withholds the login again.** A record the grant is written out of,
/// as a revoke, a lapse or an undo writes it, holds nothing that lets it through.
#[test]
fn ending_the_grant_withholds_the_login_again() {
    let granted = a_grant("USENET_PASS", Owner::Operator);
    let Some(mut client) = usenet::moved() else {
        unreachable!("the Usenet client's plugin reads")
    };
    client.granted = vec![granted.clone()];
    let mut register = crate::plugin::Register::default();
    assert!(register.record(client).is_ok());

    assert!(register.regrant(usenet::PLUGIN, &granted, false));

    let left = register
        .holds(usenet::PLUGIN)
        .map(|one| one.granted.clone())
        .unwrap_or_default();
    assert!(left.is_empty(), "{left:?}");
    assert!(withheld(left, &[]).is_some());
}
