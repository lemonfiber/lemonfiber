//! A door, and a service beside it, that stays closed until lemonfiber holds it.

use super::*;

#[tokio::test]
async fn a_running_request_service_nobody_holds_yet_is_no_way_in() {
    let report = front_door(
        &unheld("door-unheld", &["seerr", "jellyfin", PROXY]),
        crate::app::Doorway::default(),
    )
    .await
    .ok();

    assert_eq!(
        report.as_ref().map(|one| one.standing),
        Some(Standing::Unopened)
    );
    assert!(report.is_some_and(|one| one.address.is_none()));
}

#[test]
fn a_door_lemonfiber_does_not_hold_yet_is_not_ready_and_has_no_address() {
    let declared = [
        watching(),
        service("shelf", Some(lemonfiber_manifest::Bind::Lan)),
    ];
    let place = Place {
        named: None,
        recorded: Some("192.168.1.5"),
        domain: None,
        environment: Environment::LinuxNative,
    };
    let candidates = crate::door::closing(
        crate::door::candidates(&declared, &[], &crate::wiring::Fillers::default()),
        &std::collections::BTreeSet::from(["door".to_owned()]),
    );
    let report = assembled(
        &candidates,
        super::super::Running {
            surveyed: &[up("door", crate::docker::State::Healthy)],
            undeclared: &[],
        },
        &place,
        None,
        Whence::Home,
    );

    assert_eq!(report.standing, Standing::Unopened);
    assert_eq!(report.address, None);
    assert_eq!(report.unaddressed.as_deref(), Some(super::super::UNOPENED));
    assert!(report.meaning.contains("not ready yet"), "{report:?}");
    let told = super::super::household::told(report);
    assert_eq!(told.standing, Standing::Unopened);
    assert_eq!(told.address, None);
    assert!(told.meaning.contains("isn't ready yet"), "{told:?}");
    assert!(
        told.unaddressed
            .as_deref()
            .is_some_and(|said| said.contains("ready yet") && !said.contains("lemonfiber")),
        "{told:?}"
    );
}

#[test]
fn a_service_beside_the_door_that_is_closed_says_it_is_not_ready() {
    let shut = crate::door::Candidate {
        closed: true,
        id: "library",
        name: "Library",
        facing: Some(Facing::Watching),
        reached: crate::door::Reached::Port(Some(8096)),
    };

    assert_eq!(
        super::super::unreached(&shut, Facing::Watching),
        super::super::UNOPENED
    );
    assert_eq!(
        super::super::unreached(&shut, Facing::Operators),
        super::super::NOT_HANDED_OVER
    );
}
