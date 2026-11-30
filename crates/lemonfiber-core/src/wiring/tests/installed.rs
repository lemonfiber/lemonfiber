//! The shipped stack's asks with every part the bundle installs moved into its plugin.

use super::stack;
use crate::wiring::{filled, settle, Chosen, Reaches, Settled};

/// The stack's asks settled with every part the bundle installs moved into its plugin.
fn moved() -> Vec<crate::wiring::Wired> {
    stack()
        .map(|manifest| {
            settle(
                &manifest,
                &crate::test_support::adapted::installed_parts(),
                &Chosen::default(),
            )
        })
        .unwrap_or_default()
}

/// An ask for all of them is not a contest. Four services curate a library here, three
/// of them answering in the Servarr API the subtitle finder asks in, and a reader that
/// could only answer "one or refused" would refuse every link in the stack that reaches
/// all of them.
#[test]
fn an_ask_for_every_filler_reaches_every_filler() {
    let curators = ["bindery", "lidarr", "radarr", "sonarr"];
    let servarr = ["lidarr", "radarr", "sonarr"];
    let reaches = moved()
        .into_iter()
        .filter(|one| one.by == "bazarr")
        .map(|one| one.reaches)
        .find(|reaches| {
            matches!(
                reaches,
                Reaches::Asked {
                    settled: Settled::Each,
                    ..
                }
            )
        });
    assert_eq!(
        reaches,
        Some(Reaches::Asked {
            native: Some(lemonfiber_manifest::container::Apis::one("servarr")),
            files: None,
            capability: "library.curate".to_owned(),
            services: servarr.map(str::to_owned).to_vec(),
            settled: Settled::Each,
            origins: curators
                .iter()
                .map(|one| {
                    (
                        format!("{one}-adapter"),
                        crate::origin::Origin::Plugin {
                            named: (*one).to_owned(),
                        },
                    )
                })
                .collect(),
            media_types: Vec::new(),
        })
    );
}

/// What fills each capability is one map rather than one answer per asker, naming each
/// filler once however many of the links asking for it reach it.
#[test]
fn what_fills_each_capability_names_each_filler_once_for_every_asker() {
    let held = filled(&moved(), &crate::test_support::adapted::installed_parts());
    assert_eq!(
        held.get("download.torrent").map(Vec::as_slice),
        Some(["qbittorrent-adapter".to_owned()].as_slice())
    );
    assert_eq!(
        held.get("identity.source").map(Vec::as_slice),
        Some(["jellyfin-adapter".to_owned()].as_slice())
    );
    assert_eq!(
        held.get("indexer.search").map(Vec::as_slice),
        Some(["prowlarr-adapter".to_owned()].as_slice())
    );
}
