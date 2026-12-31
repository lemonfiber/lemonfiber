use std::collections::BTreeMap;

use crate::topology::{Placed, Topology};

fn placed(places: &[(&str, &[&str])]) -> Topology {
    Topology {
        networks: BTreeMap::new(),
        placed: places
            .iter()
            .map(|(id, on)| {
                let on = on.iter().map(|name| ((*name).to_owned(), None)).collect();
                ((*id).to_owned(), Placed::On(on))
            })
            .collect(),
    }
}

/// A network anybody else is on goes, one of their own stays, and a service left on none is on
/// none rather than on the engine's own.
#[test]
fn a_pair_keeps_only_the_networks_nobody_else_is_on() {
    let topology = placed(&[
        ("server", &["front", "own", "asked"]),
        ("adapter", &["front", "asked-too"]),
        ("asker", &["asked", "asked-too"]),
        ("alone", &["asked"]),
    ])
    .apart(&["server", "adapter", "missing"]);

    let names = |id: &str| {
        topology
            .placed
            .get(id)
            .and_then(Placed::on)
            .map(|on| on.keys().cloned().collect::<Vec<_>>())
    };
    assert_eq!(
        names("server"),
        Some(vec!["front".to_owned(), "own".to_owned()])
    );
    assert_eq!(names("adapter"), Some(vec!["front".to_owned()]));
    assert_eq!(names("asker").map(|on| on.len()), Some(2));

    let shut = placed(&[("server", &["asked"]), ("asker", &["asked"])]).apart(&["server"]);
    assert_eq!(shut.placed.get("server"), Some(&Placed::Nowhere));
}
