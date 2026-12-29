use super::held_apart;
use crate::migration::version::Jump;
use crate::update::Change;

/// A change moving `service` a minor step.
fn change(service: &str) -> Change {
    Change {
        service: service.to_owned(),
        current: "1.0.0".to_owned(),
        target: "1.1.0".to_owned(),
        jump: Jump::Minor,
        irreversible: false,
        refused: false,
        because: String::new(),
    }
}

#[test]
fn a_change_to_a_held_service_is_set_apart_and_every_other_kept_in_order() {
    let (held, taken) = held_apart(
        vec![change("sonarr"), change("gluetun"), change("radarr")],
        |service| service == "gluetun",
    );
    assert_eq!(held, vec!["gluetun".to_owned()]);
    let kept: Vec<String> = taken.into_iter().map(|one| one.service).collect();
    assert_eq!(kept, vec!["sonarr".to_owned(), "radarr".to_owned()]);
}

#[test]
fn every_change_held_leaves_no_step_and_never_an_empty_list_to_name() {
    let (held, taken) = held_apart(vec![change("gluetun")], |_| true);
    assert_eq!(held, vec!["gluetun".to_owned()]);
    assert!(taken.is_empty());
}
