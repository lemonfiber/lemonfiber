use super::{open, said, served};
use crate::baseline::Baseline;
use crate::instant::Instant;
use crate::ports::service::Route;

fn route(name: &str, host: &str, lan: Option<u16>) -> Route {
    Route {
        name: name.to_owned(),
        host: host.to_owned(),
        port: 80,
        lan,
    }
}

/// An address is open where it was served and is not wanted, or leads somewhere else now, and
/// one never served is not.
#[test]
fn an_address_served_before_and_not_wanted_as_it_was_is_open() {
    let at = Instant::from_seconds(1);
    let (gone, kept) = (route("gone", "a", Some(5055)), route("kept", "b", None));
    let moved = route("moved", "open", None);
    let mut baseline = Baseline::new();
    assert_eq!(open(&baseline, "proxy", &[]), None);
    served(
        &mut baseline,
        "proxy",
        &[gone.clone(), kept.clone(), moved.clone()],
        at,
    );

    let wanted = [kept, route("moved", "guard", None), route("new", "c", None)];
    let left = open(&baseline, "proxy", &wanted).unwrap_or_default();

    assert_eq!(left, [gone, moved]);
    let said = said(&left).unwrap_or_default();
    assert!(
        said.ends_with("gone and port 5055 of this machine, moved"),
        "{said}"
    );
}

#[test]
fn nothing_is_said_where_no_address_is_open() {
    assert_eq!(said(&[]), None);
}
