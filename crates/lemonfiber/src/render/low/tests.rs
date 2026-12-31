use lemonfiber_core::space::{Freshness, Level, Role, Volume};

#[test]
fn a_low_disk_is_said_with_what_is_left_where_and_what_filling_it_costs() {
    let volume = Volume {
        role: Role::Services,
        at: "/srv/stack".to_owned(),
        point: "/".to_owned(),
        free: Some(3 * 1024 * 1024 * 1024),
        limit: None,
        committed: 0,
        projected: None,
        level: Level::Warning,
        reading: Freshness::Live,
    };

    let said = super::low(std::slice::from_ref(&volume)).text();

    assert!(said.starts_with("low on space: "), "{said}");
    for part in [
        "3",
        "the services' own files",
        "/srv/stack",
        Role::Services.costs(),
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert_eq!(super::low(&[]).text(), "");

    let unread = Volume {
        free: None,
        ..volume
    };
    let said = super::low(&[unread]).text();
    assert!(said.contains("an unread amount left"), "{said}");
}
