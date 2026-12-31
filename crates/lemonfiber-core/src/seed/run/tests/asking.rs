use super::super::clients::Held;
use super::super::connecting::{pairings, Connection, Unmade};
use super::super::curating::{curators, wanted_clients};
use super::super::filing::Kept;
use super::stack_root;
use crate::plugin::first_party::FirstParty;
use crate::plugin::{Asking, Installed, Placed};
use crate::ports::media::Kind;
use crate::ports::service::Credential;
use crate::test_support::{a_placed, an_installed};
use crate::wiring::{Chosen, Fillers};

const PLUGIN: &str = "helpers";

const MANIFEST: &str = "ab12";

const FETCHER: &str = "fetcher";

const SUBBER: &str = "subber";

/// A plugin service on `listens`, asking for each of `asks`.
fn asker(service: &str, listens: u16, asks: &[(&str, bool)]) -> Placed {
    let mut placed = a_placed(service, &[], Some(listens));
    placed.media_types = vec!["tv".to_owned()];
    placed.asks = asks
        .iter()
        .map(|(capability, each)| Asking {
            native: None,
            capability: (*capability).to_owned(),
            each: *each,
            files: None,
            media_types: Vec::new(),
        })
        .collect();
    placed
}

/// The plugin: a curator speaking `library.curate` and asking for both download clients,
/// and a subtitle finder speaking `subtitles.fetch` and asking for every curator. Neither shares an id with anything the
/// stack ships.
fn helpers() -> Installed {
    helpers_speaking("library.curate@1")
}

/// The plugin, its curator speaking `curate` as its manifest writes it.
fn helpers_speaking(curate: &str) -> Installed {
    let mut fetcher = asker(
        FETCHER,
        8990,
        &[("download.usenet", false), ("download.torrent", false)],
    );
    fetcher.speaks = vec![curate.to_owned()];
    let mut subber = asker(SUBBER, 6768, &[("library.curate", true)]);
    subber.speaks = vec!["subtitles.fetch@1".to_owned()];
    let mut installed = an_installed(PLUGIN, vec![fetcher, subber]);
    installed.manifest = MANIFEST.to_owned();
    installed.tree = crate::test_support::A_TREE.to_owned();
    installed
}

/// The shipped stack with every part it installs moved into its plugin and the plugin
/// installed beside them, first-party where `trusted` says.
fn fillers(trusted: &[FirstParty]) -> Fillers {
    fillers_with(trusted, helpers())
}

/// The shipped stack moved into its plugins, with `plugin` installed beside them.
fn fillers_with(trusted: &[FirstParty], plugin: Installed) -> Fillers {
    let installed: Vec<Installed> = crate::test_support::adapted::installed_parts()
        .into_iter()
        .chain([plugin])
        .collect();
    let trusting: Vec<FirstParty> = trusted
        .iter()
        .chain(crate::plugin::first_party::EMBEDDED)
        .copied()
        .collect();
    crate::test_support::stack()
        .manifest()
        .map(|manifest| {
            Fillers::trusting(
                &manifest,
                &installed,
                &Chosen::default(),
                Some(stack_root()),
                &trusting,
            )
        })
        .unwrap_or_default()
}

/// The plugin as this build's first-party set would hold it.
const FIRST_PARTY: [FirstParty; 1] = [FirstParty {
    plugin: PLUGIN,
    manifest: MANIFEST,
    tree: crate::test_support::A_TREE,
}];

/// What each pairing `by` asks for comes to, by the filler and the capability.
fn made(fillers: &Fillers, by: &str) -> Vec<(String, String, Result<Connection, Unmade>)> {
    pairings(fillers)
        .into_iter()
        .filter(|pairing| pairing.asker.id == by)
        .map(|pairing| {
            (
                pairing.filler.id.clone(),
                pairing.ask.capability.clone(),
                pairing.made.map(|(connection, _, _)| connection),
            )
        })
        .collect()
}

/// Both download clients' credentials, each client moved into its plugin.
fn held() -> Held {
    Held {
        keys: std::collections::BTreeMap::from([
            (
                super::holder(Some(crate::test_support::usenet::PLUGIN), "sabnzbd"),
                Credential::ApiKey("k".to_owned()),
            ),
            (
                super::holder(Some(crate::test_support::torrent::PLUGIN), "qbittorrent"),
                Credential::UserPass {
                    username: "admin".to_owned(),
                    password: "p".to_owned(),
                },
            ),
        ]),
    }
}

/// The download clients the plugin's curator is told about, where the seed takes it as
/// a curator at all.
fn told(fillers: &Fillers) -> Option<Vec<String>> {
    curators(fillers)
        .into_iter()
        .find(|curator| curator.id() == FETCHER)
        .map(|curator| {
            wanted_clients(curator, fillers, &held(), &Kept::default())
                .into_iter()
                .map(|client| client.name)
                .collect()
        })
}

#[test]
fn a_third_party_askers_every_pairing_is_withheld_and_it_is_told_of_no_client() {
    let fillers = fillers(&[]);
    for by in [FETCHER, SUBBER] {
        let made = made(&fillers, by);
        assert!(!made.is_empty(), "{by} is paired with what fills its asks");
        assert!(
            made.iter().all(|(_, _, made)| *made == Err(Unmade::Asked)),
            "{by}: {made:?}"
        );
    }
    assert_eq!(told(&fillers), Some(Vec::new()));
}

#[test]
fn a_first_party_curator_asking_for_downloads_is_told_of_each_client() {
    let fillers = fillers(&FIRST_PARTY);
    let made = made(&fillers, FETCHER);
    assert!(
        made.iter()
            .any(|(filler, capability, made)| filler == "sabnzbd"
                && capability == "download.usenet"
                && matches!(made, Ok(Connection::DownloadClient(_)))),
        "{made:?}"
    );
    assert!(
        made.iter()
            .any(|(filler, capability, made)| filler == "qbittorrent"
                && capability == "download.torrent"
                && matches!(made, Ok(Connection::DownloadClient(_)))),
        "{made:?}"
    );
    assert_eq!(
        told(&fillers).map(|told| told.len()),
        Some(2),
        "{:?}",
        told(&fillers)
    );
}

#[test]
fn a_first_party_subtitle_finder_is_paired_with_every_curator_by_its_own_id() {
    let fillers = fillers(&FIRST_PARTY);
    let made = made(&fillers, SUBBER);
    assert!(fillers
        .services()
        .filter(|one| one.id == SUBBER)
        .all(|one| one.brought_by() == Some(PLUGIN)));
    assert!(
        made.iter()
            .any(|(filler, capability, made)| filler == "sonarr"
                && capability == "library.curate"
                && *made == Ok(Connection::Subtitles(Kind::Tv))),
        "{made:?}"
    );
    assert!(
        made.iter().any(|(filler, _, made)| filler == "radarr"
            && *made == Ok(Connection::Subtitles(Kind::Movies))),
        "{made:?}"
    );
}

/// A curator is handed the folder a download lands in on each client: the operator's where a
/// client keeps everything in it, and the category's own on the other.
#[test]
fn a_curator_is_handed_the_folder_a_client_keeps_everything_in() {
    let fillers = fillers_with(&FIRST_PARTY, helpers_speaking("library.curate@1.10"));
    let handed = |kept: &Kept| -> std::collections::BTreeMap<String, Option<String>> {
        curators(&fillers)
            .into_iter()
            .filter(|curator| curator.id() == FETCHER)
            .flat_map(|curator| wanted_clients(curator, &fillers, &held(), kept))
            .map(|client| (client.name, client.completed))
            .collect()
    };
    let plain = handed(&Kept::default());
    let category = plain
        .values()
        .flatten()
        .next()
        .and_then(|folder| folder.rsplit('/').next())
        .unwrap_or_default();
    let mine = format!("/data/mine/{category}");
    let kept = Kept(std::collections::BTreeMap::from([(
        (
            crate::test_support::torrent::ADAPTER.to_owned(),
            category.to_owned(),
        ),
        mine.clone(),
    )]));

    let mut wanted = plain.clone();
    let before = wanted.insert("qBittorrent".to_owned(), Some(mine));

    assert_eq!(before, Some(Some(super::super::completed(category))));
    assert_eq!(handed(&kept), wanted);
}

#[test]
fn only_a_curator_declaring_the_minor_that_takes_it_is_handed_its_completed_folder() {
    for (curate, handed) in [
        ("library.curate@1", false),
        ("library.curate@1.9", false),
        ("library.curate@1.10", true),
    ] {
        let fillers = fillers_with(&FIRST_PARTY, helpers_speaking(curate));
        let told: Vec<_> = curators(&fillers)
            .into_iter()
            .filter(|curator| curator.id() == FETCHER)
            .flat_map(|curator| wanted_clients(curator, &fillers, &held(), &Kept::default()))
            .collect();
        assert_eq!(told.len(), 2, "{curate}: {told:?}");
        for client in told {
            let folder = handed.then(|| super::super::completed(&client.category.value));
            assert_eq!(client.completed, folder, "{curate}");
        }
    }
}
