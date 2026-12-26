use std::collections::BTreeSet;

use super::super::Fillers;
use super::shipped;
use crate::origin::Origin;
use crate::test_support::guards::both_installed;
use crate::test_support::{a_placed, an_installed};
use crate::wiring::Chosen;

/// The id of what fills `capability` and of what asks for it, where one service fills it.
fn filled_by(fillers: &Fillers, capability: &str) -> Option<(String, Option<String>)> {
    fillers
        .filling(capability)
        .map(|(filler, asker)| (filler.id.clone(), asker.map(|one| one.id.clone())))
}

/// A capability the stack's guards ask for is filled by what the ask settled on, with the
/// service that asked; one the ask leaves contested is filled by nothing.
#[test]
fn a_capability_asked_for_is_filled_as_the_ask_settled() {
    let moved = both_installed();
    let fillers = shipped(&moved, &Chosen::default(), |_| ());
    assert_eq!(
        filled_by(&fillers, "identity.source"),
        Some(("jellyfin".to_owned(), Some("decline".to_owned())))
    );

    let rival = an_installed(
        "emby",
        vec![a_placed("emby", &["identity.source"], Some(8920))],
    );
    let contested = shipped(&[moved, vec![rival]].concat(), &Chosen::default(), |_| ());
    assert_eq!(filled_by(&contested, "identity.source"), None);
}

/// A capability nothing asks for is filled by the one service providing it, with
/// nobody asking; by nothing where none provides it, or two do and nothing settles
/// which.
#[test]
fn a_capability_nothing_asks_for_is_filled_by_its_one_provider() {
    let fillers = shipped(&[], &Chosen::default(), |_| ());
    assert_eq!(
        filled_by(&fillers, "request.intake"),
        Some(("seerr".to_owned(), None))
    );
    assert_eq!(filled_by(&fillers, "nothing.provides"), None);

    let second = an_installed(
        "intake",
        vec![a_placed("requests", &["request.intake"], Some(8080))],
    );
    let two = shipped(&[second], &Chosen::default(), |_| ());
    assert_eq!(filled_by(&two, "request.intake"), None);
}

/// A link by name reaches the stack's own service it names, where the stack runs it, and
/// nothing for a service that makes no such link or names one the stack does not run.
#[test]
fn a_link_by_name_reaches_the_stacks_own_service_it_names() {
    let fillers = shipped(&[], &Chosen::default(), |_| ());
    let gone = shipped(&[], &Chosen::default(), |manifest| {
        manifest.services.retain(|service| service.id != "jellyfin");
    });

    assert_eq!(
        fillers.named_by("decline").map(|one| one.id.as_str()),
        Some("jellyfin")
    );
    assert_eq!(
        fillers.named_by("decline").map(|one| one.origin.clone()),
        Some(Origin::Bundled)
    );
    assert_eq!(fillers.named_by("seerr"), None);
    assert_eq!(gone.named_by("decline"), None);
}

#[test]
fn an_ask_filled_by_a_service_left_to_the_operator_falls_to_no_other_service() {
    let rival = an_installed(
        "emby",
        vec![a_placed("emby", &["identity.source"], Some(8920))],
    );
    let installed = [both_installed(), vec![rival]].concat();
    let chosen = Chosen::read(Some("identity.source=jellyfin"));
    let managed = shipped(&installed, &chosen, |_| ());
    assert_eq!(
        filled_by(&managed, "identity.source").map(|(filler, _)| filler),
        Some("jellyfin".to_owned())
    );
    let kept_under = |fillers: &Fillers| {
        managed
            .service("jellyfin")
            .and_then(|server| fillers.setting(server, crate::config::ADMIN_PASSWORD_SUFFIX))
    };

    let left = managed
        .clone()
        .leaving(BTreeSet::from(["jellyfin".to_owned()]));

    assert_eq!(filled_by(&left, "identity.source"), None);
    assert_eq!(left.service("jellyfin"), None);
    assert!(left.unmanaged().map(|one| one.id.as_str()).eq(["jellyfin"]));
    assert!(kept_under(&managed).is_some());
    assert_eq!(kept_under(&left), kept_under(&managed));
}

#[test]
fn a_capability_nothing_asks_for_is_not_filled_by_a_service_left_to_the_operator() {
    let left =
        shipped(&[], &Chosen::default(), |_| ()).leaving(BTreeSet::from(["seerr".to_owned()]));

    assert_eq!(filled_by(&left, "request.intake"), None);
}
