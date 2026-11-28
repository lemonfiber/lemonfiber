//! A curator the operator chooses stands in for every other curator filing only media it
//! files, and is refused where another files one of its media and one it does not.

use super::{service, written};
use crate::plugin::Installed;
use crate::test_support::{a_curator as curator, asking_every};
use crate::wiring::{
    parted, replaced, settle, substitute, Chosen, Reaches, Refused, Settled, Substitution,
};

const CURATE: &str = lemonfiber_contract::capabilities::library::curate::CAPABILITY;

/// The curators the bundle ships, Medusa beside them, and something asking for each.
fn household() -> Vec<Installed> {
    vec![
        curator("sonarr", &["tv"]),
        curator("radarr", &["movies"]),
        curator("lidarr", &["music"]),
        curator("bindery", &["books"]),
        curator("medusa", &["tv"]),
        asking_every("finder", CURATE),
    ]
}

/// A stack asking one curator, so a choice among them is read.
fn stack() -> Option<lemonfiber_manifest::Manifest> {
    written(&format!(
        "{}\n[[wiring]]\nby = \"asker\"\nasks = \"{CURATE}\"\n",
        service("asker", "")
    ))
}

fn names(all: &[&str]) -> Vec<String> {
    all.iter().map(|one| (*one).to_owned()).collect()
}

/// What `finder`, asking for every curator, reaches with `chosen` recorded.
fn reached(installed: &[Installed], chosen: &str) -> Option<(Vec<String>, Settled)> {
    stack().and_then(|manifest| {
        settle(&manifest, installed, &Chosen::read(Some(chosen)))
            .into_iter()
            .find(|one| one.by == "finder")
            .and_then(|one| match one.reaches {
                Reaches::Asked {
                    services, settled, ..
                } => Some((services, settled)),
                Reaches::ByName { .. } => None,
            })
    })
}

fn chose(installed: &[Installed], recorded: &str, service: &str) -> Option<Substitution> {
    stack().and_then(|manifest| {
        substitute(
            &manifest,
            installed,
            &Chosen::read(Some(recorded)),
            CURATE,
            service,
        )
        .ok()
    })
}

#[test]
fn choosing_a_second_series_curator_takes_the_first_out_and_leaves_every_other_curator() {
    let installed = household();
    let reach = reached(&installed, "library.curate=medusa-adapter");
    assert_eq!(
        reach.as_ref().map(|(services, _)| services.clone()),
        Some(names(&[
            "radarr-adapter",
            "lidarr-adapter",
            "bindery-adapter",
            "medusa-adapter"
        ]))
    );
    assert!(matches!(
        reach.map(|(_, settled)| settled),
        Some(Settled::Chosen { over, .. }) if over == names(&["sonarr-adapter"])
    ));
    assert_eq!(
        stack().map(|manifest| replaced(
            &manifest,
            &installed,
            &Chosen::read(Some("library.curate=medusa-adapter"))
        )),
        Some(names(&["sonarr-adapter", "sonarr"]))
    );

    let substitution = chose(&installed, "", "medusa-adapter");
    assert_eq!(
        substitution.as_ref().map(|one| one.stops.clone()),
        Some(names(&["sonarr-adapter", "sonarr"]))
    );
    assert_eq!(
        substitution.as_ref().map(|one| one.starts.clone()),
        Some(Vec::new())
    );
    assert_eq!(
        substitution.map(|one| one
            .leaves_behind
            .into_iter()
            .map(|held| held.kind)
            .collect::<Vec<_>>()),
        Some(names(&["quality-profiles", "download-history"]))
    );
}

#[test]
fn with_nothing_chosen_every_curator_is_reached_and_none_is_taken_out() {
    let installed = household();
    assert_eq!(
        reached(&installed, ""),
        Some((
            names(&[
                "sonarr-adapter",
                "radarr-adapter",
                "lidarr-adapter",
                "bindery-adapter",
                "medusa-adapter"
            ]),
            Settled::Each
        ))
    );
    assert_eq!(
        reached(&installed, "library.curate=radarr-adapter").map(|(services, _)| services),
        Some(names(&[
            "sonarr-adapter",
            "radarr-adapter",
            "lidarr-adapter",
            "bindery-adapter",
            "medusa-adapter"
        ]))
    );
}

#[test]
fn choosing_the_first_curator_back_brings_it_back_and_takes_the_second_out() {
    let substitution = chose(
        &household(),
        "library.curate=medusa-adapter",
        "sonarr-adapter",
    );
    assert_eq!(
        substitution.as_ref().map(|one| one.starts.clone()),
        Some(names(&["sonarr-adapter", "sonarr"]))
    );
    assert_eq!(
        substitution.map(|one| one.stops),
        Some(names(&["medusa-adapter", "medusa"]))
    );
}

#[test]
fn a_curator_taken_out_is_only_stopped_and_nothing_it_holds_is_removed() {
    let at = crate::instant::Instant::from_seconds(1_789_776_000);
    let kinds: Option<Vec<crate::journal::Kind>> =
        chose(&household(), "", "medusa-adapter").map(|substitution| {
            parted(&substitution, at)
                .into_iter()
                .map(|change| change.kind)
                .collect()
        });
    assert_eq!(
        kinds,
        Some(vec![
            crate::journal::Kind::Ran {
                service: "sonarr-adapter".to_owned(),
                running: false,
            },
            crate::journal::Kind::Ran {
                service: "sonarr".to_owned(),
                running: false,
            },
        ])
    );
}

#[test]
fn a_curator_filing_every_media_type_of_another_takes_that_one_out() {
    let installed = [
        curator("sonarr", &["tv"]),
        curator("radarr", &["movies"]),
        curator("both", &["tv", "movies"]),
        asking_every("finder", CURATE),
    ];
    let substitution = chose(&installed, "", "both-adapter");
    assert_eq!(
        substitution.as_ref().map(|one| one
            .leaves_behind
            .iter()
            .map(|held| held.kind.as_str())
            .collect::<Vec<_>>()),
        Some(vec!["quality-profiles", "download-history"])
    );
    assert_eq!(
        substitution.map(|one| one.stops),
        Some(names(&[
            "sonarr-adapter",
            "sonarr",
            "radarr-adapter",
            "radarr"
        ]))
    );
}

#[test]
fn a_curator_another_files_some_of_its_media_beside_is_refused_naming_both_sets() {
    let installed = [
        curator("both", &["tv", "movies"]),
        curator("series", &["tv"]),
        asking_every("finder", CURATE),
    ];
    let refused = stack().map(|manifest| {
        substitute(
            &manifest,
            &installed,
            &Chosen::default(),
            CURATE,
            "series-adapter",
        )
    });
    assert_eq!(
        refused.clone(),
        Some(Err(Refused::SharesMedia {
            service: "series-adapter".to_owned(),
            other: "both-adapter".to_owned(),
            both: names(&["tv"]),
            only: names(&["movies"]),
        }))
    );
    assert_eq!(
        refused.and_then(Result::err).map(|one| one.to_string()),
        Some("both-adapter files tv as series-adapter does, and movies besides".to_owned())
    );
}

#[test]
fn a_choice_of_any_other_capability_passes_over_no_one_by_media() {
    let mut installed = household();
    for one in &mut installed {
        for placed in &mut one.services {
            if placed.provides.iter().any(|named| named == CURATE) {
                placed.provides = vec!["media.serve".to_owned()];
            }
            for ask in &mut placed.asks {
                "media.serve".clone_into(&mut ask.capability);
            }
        }
    }
    let every = stack().and_then(|manifest| {
        settle(
            &manifest,
            &installed,
            &Chosen::read(Some("media.serve=medusa-adapter")),
        )
        .into_iter()
        .find(|one| one.by == "finder")
        .map(|one| one.reaches)
    });
    assert!(matches!(
        every,
        Some(Reaches::Asked { services, settled: Settled::Each, .. }) if services.len() == 5
    ));
}
