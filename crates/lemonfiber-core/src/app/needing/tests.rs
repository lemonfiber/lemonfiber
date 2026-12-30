use lemonfiber_fixtures::scratch::Scratch;

use super::{reached_by, NEEDED};
use crate::app::{Command, Shown, Viewing};
use crate::test_support::{a_placed, an_installed};
use crate::wiring::{Chosen, Fillers};

/// What the shipped stack reaches with its media server moved into an adapter speaking
/// `speaks`.
fn declaring(tag: &str, speaks: &[&str]) -> Vec<String> {
    let project = Scratch::new(&format!("needing-{tag}"));
    let mut placed = a_placed(
        "plex-adapter",
        &["identity.source", "media.serve"],
        Some(8080),
    );
    crate::test_support::adapted::restated(
        &mut placed,
        speaks.iter().map(|one| (*one).to_owned()).collect(),
    );
    let installed = [an_installed("plex", vec![placed])];
    let chosen = Chosen::read(Some("identity.source=plex-adapter"));
    let fillers = crate::test_support::stack()
        .manifest()
        .map(|manifest| Fillers::of(&manifest, &installed, &chosen, Some(&project)))
        .unwrap_or_default();
    reached_by(&fillers)
}

#[test]
fn a_media_server_naming_no_minor_reaches_no_operation_gained_after_the_first() {
    assert_eq!(
        declaring("bare", &["identity.source@1", "media.serve@1"]),
        Vec::<String>::new()
    );
}

#[test]
fn a_media_server_declaring_the_minor_an_operation_arrived_at_reaches_it() {
    assert_eq!(
        declaring("reached", &["identity.source@1", "media.serve@1.9"]),
        ["media.serve@1/approve_code"]
    );
    assert_eq!(
        declaring("short", &["identity.source@1", "media.serve@1.8"]),
        Vec::<String>::new()
    );
}

#[test]
fn a_stack_nothing_fills_reaches_nothing() {
    assert_eq!(reached_by(&Fillers::default()), Vec::<String>::new());
}

#[test]
fn letting_a_device_in_asks_the_media_servers_approve_code_at_the_minor_it_arrived_at() {
    let approving = Command::Viewing(Viewing::ApproveDevice {
        member: "ada".to_owned(),
        code: Shown("482913".to_owned()),
    });

    let needed = approving.needed_operation();

    assert_eq!(
        needed.map(|one| (one.to_string(), one.since)),
        Some(("media.serve@1/approve_code".to_owned(), 9))
    );
    assert_eq!(Command::Seed.needed_operation(), None);
}

#[test]
fn every_operation_named_is_one_its_contract_gained_after_its_first_minor() {
    for needed in NEEDED {
        assert!(needed.since > 0, "{needed}");
    }
}

#[test]
fn a_media_server_that_states_nothing_reaches_nothing_whatever_minor_it_declares() {
    let project = Scratch::new("needing-unstated");
    let mut placed = a_placed(
        "plex-adapter",
        &["identity.source", "media.serve"],
        Some(8080),
    );
    placed.speaks = vec!["identity.source@1".to_owned(), "media.serve@1.9".to_owned()];
    let installed = [an_installed("plex", vec![placed])];
    let chosen = Chosen::read(Some("identity.source=plex-adapter"));
    let fillers = crate::test_support::stack()
        .manifest()
        .map(|manifest| Fillers::of(&manifest, &installed, &chosen, Some(&project)))
        .unwrap_or_default();

    assert!(fillers.filling("identity.source").is_some());
    assert_eq!(reached_by(&fillers), Vec::<String>::new());
}
