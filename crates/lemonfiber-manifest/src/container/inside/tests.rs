use std::collections::BTreeMap;

use super::super::tests::{plain, wrong, NONE};
use super::{shared, Internal};
use crate::container::egressed::{Egress, Opens};
use crate::container::{Constant, Container, Network, Setting, Value};
use crate::schedule::Schedule;

/// The setting deciding whether the service is held.
const STAY: &str = "jellyfin:stay-inside";

/// A `network` whose `internal` is the table `internal` writes.
fn deciding(internal: &str) -> Network {
    let written = format!("internal = {{ {internal} }}");
    toml::from_str(&written).unwrap_or_else(|why| unreachable!("{written}: {why}"))
}

/// The table naming `setting`, saying what each key is for.
fn naming(setting: &str) -> String {
    format!(
        r#"setting = "{setting}", description = "Whether it stays.", on = "It stays.", off = "It goes.""#
    )
}

/// What is wrong with a service whose `network` is `network`.
fn said(network: &Network) -> Vec<String> {
    let none = NONE;
    let mut held = plain(&none);
    held.network = Some(network);
    wrong(&held)
}

#[test]
fn a_setting_may_decide_whether_a_service_is_held_inside() {
    let network = deciding(&naming(STAY));

    assert_eq!(said(&network), Vec::<String>::new());
    assert!(!network.internal.never() && !network.internal.always());
    let decided = network.internal.decided();
    assert_eq!(decided.map(|one| one.setting.as_str()), Some(STAY));
    assert_eq!(decided.map(|one| one.on.as_str()), Some("It stays."));
    assert_eq!(decided.map(|one| one.off.as_str()), Some("It goes."));
    let written = serde_json::to_value(&network).unwrap_or_default();
    assert_eq!(serde_json::from_value(written).ok(), Some(network));
}

#[test]
fn declaring_it_outright_names_no_setting() {
    for (declared, network) in [
        (true, "internal = true"),
        (false, "internal = false\nfenced = true"),
    ] {
        let network: Network = toml::from_str(network).unwrap_or_default();
        assert_eq!(network.internal, Internal::Declared(declared));
        assert_eq!(network.internal.always(), declared);
        assert_eq!(network.internal.never(), !declared);
        assert_eq!(network.internal.decided(), None);
        assert_eq!(said(&network), Vec::<String>::new());
    }
    assert_eq!(
        serde_json::to_value(Network::default()).ok(),
        Some(serde_json::json!({}))
    );
}

#[test]
fn a_key_missing_unknown_or_holding_no_text_is_refused_naming_it() {
    let whole = naming(STAY);
    for (table, what) in [
        (
            whole.replace(r#", off = "It goes.""#, ""),
            "internal names no off,",
        ),
        (
            format!(r#"{whole}, default = "on""#),
            "internal names default,",
        ),
        (
            whole.replace(r#"on = "It stays.""#, "on = true"),
            "internal.on is not text",
        ),
    ] {
        let said = said(&deciding(&table));
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said.iter()
                .all(|one| one.starts_with(&format!("service jellyfin.network: {what}"))),
            "{said:?}"
        );
    }
}

#[test]
fn a_setting_elsewhere_and_a_text_no_surface_shows_are_refused_naming_the_key() {
    for (from, to, what) in [
        (
            STAY,
            "seerr:stay-inside",
            "internal.setting names seerr:stay-inside, which is not written jellyfin:<name> in \
             its own namespace",
        ),
        ("Whether it stays.", "", "internal.description says nothing"),
        ("It stays.", "It\\nstays.", "internal.on holds U+000A"),
        ("It goes.", "It\\tgoes.", "internal.off holds U+0009"),
    ] {
        let said = said(&deciding(&naming(STAY).replace(from, to)));
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said.iter().all(|one| one.contains(what)), "{said:?}");
    }
}

#[test]
fn what_is_refused_beside_it_is_refused_whichever_value_the_setting_holds() {
    let mut network = deciding(&naming(STAY));
    network.fenced = true;

    assert!(said(&network)
        .iter()
        .any(|one| one.contains("says both internal and fenced")));
}

#[test]
fn a_setting_deciding_it_is_read_nowhere_else_in_the_manifest() {
    let env = BTreeMap::from([(
        "STAY".to_owned(),
        Value::Setting(Setting {
            setting: STAY.to_owned(),
            default: Constant::Text("off".to_owned()),
            description: None,
            one_of: None,
            needs: BTreeMap::new(),
            recorded_with: None,
            was: None,
        }),
    )]);
    let schedule = Schedule {
        setting: STAY.to_owned(),
        default: "@daily".to_owned(),
    };
    let egress = Egress {
        hosts: Vec::new(),
        opens: vec![Opens {
            name: "Screenshots".to_owned(),
            hosts: Vec::new(),
            settings: vec![STAY.to_owned()],
            plex_link: None,
        }],
        read_at: None,
    };
    let network = deciding(&naming(STAY));
    let refused = [format!(
        "service jellyfin.network: internal.setting names {STAY}, which service other reads \
         too, and a setting deciding this decides nothing else"
    )];
    let none = NONE;
    let mut other = plain(&none);
    other.id = "other";
    for (what, reads) in [
        ("a variable", Container { env: &env, ..other }),
        (
            "a schedule",
            Container {
                schedule: Some(&schedule),
                ..other
            },
        ),
        (
            "an egress",
            Container {
                egress: Some(&egress),
                ..other
            },
        ),
    ] {
        let mut held = plain(&none);
        held.network = Some(&network);
        let said: Vec<String> = shared(&[held, reads])
            .into_iter()
            .map(|(at, what)| format!("{at}: {what}"))
            .collect();
        assert_eq!(said, refused, "{what}");
    }
    let mut held = plain(&none);
    held.network = Some(&network);
    assert_eq!(shared(&[held, other]), Vec::new());
    other.network = Some(&network);
    assert_eq!(shared(&[held, other]).len(), 2);
}
