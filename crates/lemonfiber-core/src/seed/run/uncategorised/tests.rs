use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::located::Located;
use lemonfiber_fixtures::support::Reporting;

use super::{landings, noted, Landing};
use crate::app::targets::fillers_here;
use crate::app::Ctx;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::service::Filed;
use crate::seed::State;
use crate::test_support::{a_context, env_without_password, torrent};
use crate::wiring::Fillers;

/// The folder the client's image puts a download without a category in.
pub(crate) const IMAGES_OWN: &str = "/downloads";

/// The client's container, by the id the engine gives it.
const CONTAINER: &str = "id-qbittorrent";

/// A context whose torrent client answers `filed`, its container on `machine`.
pub(crate) fn answering(name: &str, filed: Answer, machine: Arc<Located>) -> Ctx {
    let env = env_without_password(name);
    let http = Fake::by_path(vec![
        (torrent::operation("filed"), filed),
        ("", Answer::reply(500, "")),
    ]);
    let mut ctx = torrent::reaching(
        a_context()
            .settings(crate::config::Settings {
                env_file: Some(env.to_path_buf()),
                ..crate::config::Settings::default()
            })
            .holding(env)
            .build()
            .with_http(http),
    );
    let adapters = Arc::clone(&ctx.seams.engine);
    ctx.seams.engine = Arc::new(
        Reporting::holding(&[torrent::PLUGIN], Lifecycle::Running, Health::Healthy).over(adapters),
    );
    ctx.with_locations(machine)
}

/// An answer of a client that holds television alone and puts a download without a category
/// in `folder`, where it says so.
pub(crate) fn naming(folder: Option<&str>) -> Answer {
    torrent::answered(&vec![Filed {
        uncategorised: folder.map(str::to_owned),
        ..Filed::landing("tv", "/data/downloads/complete/tv")
    }])
}

/// The client's container with the stack's data mounted, and what `more` adds.
pub(crate) fn mounting(more: &[(&str, &str)]) -> Arc<Located> {
    let mounts: Vec<(&str, &str)> = [("/srv/data", "/data")]
        .into_iter()
        .chain(more.iter().copied())
        .collect();
    Located::running(CONTAINER, &mounts)
}

/// Every filler of the stack `ctx` runs.
fn fillers(ctx: &Ctx) -> Fillers {
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        unreachable!("the stack of the fixture reads")
    };
    fillers_here(ctx, &manifest)
}

/// What is said of the client answering `folder` on `machine`.
async fn note(name: &str, folder: &str, machine: Arc<Located>) -> String {
    let ctx = answering(name, naming(Some(folder)), machine);
    let landings = landings(&ctx, &fillers(&ctx)).await;
    let [landing] = landings.as_slice() else {
        unreachable!("one client says where: {landings:?}")
    };
    assert_eq!(landing.service, torrent::PLUGIN);
    landing.note.clone().unwrap_or_default()
}

/// **A folder outside the data location is said by client and folder, that nothing there is
/// filed, that it fails or is lost there, and how to change it, to which folder and in which
/// order.**
#[tokio::test]
async fn a_folder_outside_the_data_is_said_with_what_becomes_of_it_and_how_to_change_it() {
    let said = note("uncategorised-outside", IMAGES_OWN, mounting(&[])).await;

    let steps = [
        "qBittorrent puts a download without a category in /downloads",
        "not beneath /data",
        "lemonfiber does not file such a download",
        "Nothing is mounted there",
        "fails, or is lost when the container is made again",
        "qBittorrent's own settings",
        "turn off that what is downloaded moves along",
        "change the folder to /data/downloads/complete",
        "turn moving along on again if you want it",
    ];
    let places: Vec<Option<usize>> = steps.iter().map(|step| said.find(step)).collect();
    assert!(places.iter().all(Option::is_some), "{said}");
    assert!(places.is_sorted(), "{said}");
}

/// **What becomes of the download is claimed only where nothing is known to be mounted**: not
/// where the operator's own mount is there or above it, and not where the mounts cannot be
/// read.
#[tokio::test]
async fn a_download_is_said_to_be_lost_only_where_nothing_is_known_to_be_mounted() {
    for (name, folder, machine, lost) in [
        (
            "uncategorised-at",
            IMAGES_OWN,
            mounting(&[("/srv/mine", IMAGES_OWN)]),
            false,
        ),
        (
            "uncategorised-above",
            "/mine/new",
            mounting(&[("/srv/mine", "/mine")]),
            false,
        ),
        (
            "uncategorised-beside",
            "/mine-new",
            mounting(&[("/srv/mine", "/mine")]),
            true,
        ),
        (
            "uncategorised-beneath",
            IMAGES_OWN,
            mounting(&[("/srv/mine", "/downloads/tv")]),
            true,
        ),
        (
            "uncategorised-unread",
            IMAGES_OWN,
            Located::unreachable("no"),
            false,
        ),
        (
            "uncategorised-unknown",
            IMAGES_OWN,
            Located::running("another", &[]),
            false,
        ),
    ] {
        let said = note(name, folder, machine).await;

        assert_eq!(
            said.contains("Nothing is mounted there"),
            lost,
            "{name}: {said}"
        );
        assert!(
            said.contains("does not file such a download"),
            "{name}: {said}"
        );
        assert!(said.contains(&format!("in {folder},")), "{name}: {said}");
    }
}

/// The container is not known where the engine lists none for the client, so nothing is
/// claimed of what is mounted in it.
#[tokio::test]
async fn a_client_the_engine_does_not_list_is_not_said_to_lose_the_download() {
    let mut ctx = answering(
        "uncategorised-unlisted",
        naming(Some(IMAGES_OWN)),
        mounting(&[]),
    );
    ctx.seams.engine = Arc::new(torrent::running());

    let landings = landings(&ctx, &fillers(&ctx)).await;

    let said: Vec<&str> = landings
        .iter()
        .filter_map(|one| one.note.as_deref())
        .collect();
    assert!(
        matches!(said.as_slice(), [one] if one.contains(IMAGES_OWN)
            && !one.contains("Nothing is mounted")),
        "{said:?}"
    );
}

/// The seed says it as a note that leaves nothing to wire, and says nothing of a folder
/// beneath the data location, wherever beneath it a person chose.
#[tokio::test]
async fn the_seed_notes_a_folder_outside_the_data_and_none_beneath_it() {
    let outside = answering(
        "uncategorised-noted",
        naming(Some(IMAGES_OWN)),
        mounting(&[]),
    );
    let wirings = noted(&outside, &fillers(&outside)).await;
    assert!(
        matches!(wirings.as_slice(), [one]
            if one.connection == "qBittorrent downloads without a category"
                && matches!(&one.state, State::Noted { note } if note.contains(IMAGES_OWN))
                && one.state.is_settled()),
        "{wirings:?}"
    );

    for (name, folder) in [
        ("uncategorised-new", "/data/downloads/complete"),
        ("uncategorised-chosen", "/data/mine"),
    ] {
        let ctx = answering(name, naming(Some(folder)), mounting(&[]));
        let fillers = fillers(&ctx);
        assert_eq!(
            landings(&ctx, &fillers).await,
            [Landing {
                service: torrent::PLUGIN.to_owned(),
                name: "qBittorrent".to_owned(),
                note: None,
            }]
        );
        assert!(noted(&ctx, &fillers).await.is_empty(), "{folder}");
    }
}

/// **Nothing is said of a folder a client does not tell**: none on its entries, no entry at
/// all, two folders, or no answer.
#[tokio::test]
async fn nothing_is_said_of_a_client_that_does_not_tell_its_folder() {
    let two = vec![
        Filed {
            uncategorised: Some(IMAGES_OWN.to_owned()),
            ..Filed::landing("tv", "/data/downloads/complete/tv")
        },
        Filed {
            uncategorised: Some("/elsewhere".to_owned()),
            ..Filed::landing("movies", "/data/downloads/complete/movies")
        },
    ];
    for (name, answer) in [
        ("uncategorised-unsaid", naming(None)),
        (
            "uncategorised-empty",
            torrent::answered(&Vec::<Filed>::new()),
        ),
        ("uncategorised-two", torrent::answered(&two)),
        ("uncategorised-silent", torrent::unavailable()),
    ] {
        let ctx = answering(name, answer, mounting(&[]));

        assert!(landings(&ctx, &fillers(&ctx)).await.is_empty(), "{name}");
    }
}
