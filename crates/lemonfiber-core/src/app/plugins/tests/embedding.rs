//! Installing a plugin the bundle installs: read from the tree this build carries, with
//! nothing fetched, and recorded at the revision the bundle pins.

use super::fetching::{Serving, from_git, served};
use super::*;
use crate::ports::docker::{Health, Lifecycle};
use crate::test_support::Holds as _;
use crate::test_support::Reporting;
use crate::test_support::adapted::{Adapted, PORT};

/// The plugin the bundle installs.
const BUNDLED: &str = "jellyfin";

/// What the bundle pins for it.
fn pinned() -> Option<&'static lemonfiber_bundled::Pinned> {
    super::super::embedding::pinned(BUNDLED)
}

/// A context over the shipped stack with the bundled plugin's own service taken out.
fn moved(name: &str, serving: &Arc<Serving>) -> Ctx {
    let mut ctx = served(name, serving)
        .with_http(lemonfiber_fixtures::http::Fake::silent())
        .with_patience(std::time::Duration::ZERO);
    let fork = lemonfiber_fixtures::scratch::Scratch::unmade(&format!("{name}-fork"));
    lemonfiber_fixtures::stack::manifest_without(&fork, BUNDLED);
    ctx.stack = crate::stack::Source::External(fork.leaked());
    ctx.holding(fork)
}

#[tokio::test]
async fn a_plugin_the_bundle_installs_is_read_from_this_build_at_its_pin() {
    let serving = Arc::new(Serving::listing("", MANIFEST));
    let ctx = moved("embedded-installed", &serving);

    let would = report(from_git(&ctx, BUNDLED).await)
        .and_then(|one| one.install)
        .map(|install| install.would);

    assert_eq!(
        would
            .as_ref()
            .map(|one| (one.from.as_str(), one.revision.as_str(), one.tree.as_str())),
        pinned().map(|one| (one.origin, one.revision, one.first_party.tree))
    );
    assert!(serving.checkouts().is_empty(), "nothing was checked out");
    assert!(
        !serving
            .asked()
            .iter()
            .any(|one| one.contains(&"fetch".to_owned()))
    );
    let checkouts =
        crate::app::targets::layout(&ctx).map(|paths| paths.data_dir().join("checkouts"));
    assert!(
        checkouts.is_some_and(|at| !at.exists()),
        "the tree written out is removed again, with the directory made for it"
    );
}

/// What the bundled plugin's adapter says of itself: the contracts it speaks, as its manifest
/// declares them, and the upstream release it fronts.
fn about() -> String {
    let adapter = Adapted {
        plugin: BUNDLED,
        adapter: ADAPTER,
        port: PORT,
    };
    serde_json::json!({
        "speaks": adapter.speaks(),
        "upstream": "Jellyfin",
        "releases": [{
            "version": "10.11.11",
            "digest": "sha256:aefb67e6a7ff1debdd154a78a7bbb780fd0c873d8639210a7f6a2016ad2b35db",
        }],
    })
    .to_string()
}

/// The stack's own service `service` as having run beneath `stack`: its configuration
/// directory holding a file.
pub(super) fn ran(stack: &Path, service: &str) {
    let at = crate::plugin::configuration(stack, service);
    assert!(std::fs::create_dir_all(&at).is_ok());
    assert!(std::fs::write(at.join("system.xml"), "<x/>").is_ok());
}

/// A context over the shipped stack, which still runs every part the bundle installs as
/// its own service and has run each of them, with the bundled plugin's server and adapter
/// answering every proof it declares and published where the engine says.
pub(super) fn unmoved(name: &str, serving: &Arc<Serving>) -> Ctx {
    use lemonfiber_fixtures::http::Answer;
    let http = lemonfiber_fixtures::http::Fake::by_path(vec![
        super::speaking::declares(),
        (
            "/System/Info/Public",
            Answer::reply(
                200,
                r#"{"ProductName":"Jellyfin Server","Version":"10.11.11","StartupWizardCompleted":true}"#,
            ),
        ),
        ("/lemonfiber/adapter/v1/about", Answer::reply(200, about())),
        ("", Answer::reply(401, "")),
    ]);
    let mut ctx = served(name, serving)
        .with_http(http)
        .with_patience(std::time::Duration::ZERO);
    ctx.seams.engine = Arc::new(
        Reporting::holding(&[BUNDLED, ADAPTER], Lifecycle::Running, Health::Healthy)
            .publishing(&[(BUNDLED, "127.0.0.1", 8095), (ADAPTER, "127.0.0.1", 8080)]),
    );
    crate::test_support::every_part_has_run(&ctx);
    ctx.with_images(lemonfiber_fixtures::pulled::Pulled::holding(Vec::new()))
}

/// The bundled plugin's adapter.
const ADAPTER: &str = "jellyfin-adapter";

/// The plugin the bundle installs moves in place of the stack's own service of its id:
/// that service's name and ports hold nothing against it, and the plugin is recorded.
#[tokio::test]
async fn a_plugin_the_bundle_installs_moves_in_place_of_the_stack_service_it_replaces() {
    let serving = Arc::new(Serving::listing("", MANIFEST));
    let ctx = unmoved("embedded-held", &serving);

    let recorded = report(from_git(&ctx, BUNDLED).await)
        .and_then(|one| one.install)
        .map(|install| (install.would.plugin, install.recorded));

    assert_eq!(recorded, Some((BUNDLED.to_owned(), true)));
    assert_eq!(counted(reading(&ctx).await), Some(1));
}

/// A move in place whose install is put back starts the stack's own service again where
/// the rest of the stack is running, says so where Compose would not start it, and leaves
/// a stopped stack stopped.
#[tokio::test]
async fn a_move_put_back_starts_the_stack_service_again_where_the_stack_runs() {
    for (name, running, refusing) in [
        ("embedded-put-back", true, None),
        ("embedded-put-back-stopped", false, None),
        ("embedded-put-back-refused", true, Some("up")),
    ] {
        let watching = super::offline::refusing(refusing);
        let mut ctx =
            unmoved(name, &watching).with_http(lemonfiber_fixtures::http::Fake::by_path(vec![
                super::speaking::declares(),
                (
                    "/lemonfiber/adapter/v1/about",
                    lemonfiber_fixtures::http::Answer::reply(200, about()),
                ),
                ("", lemonfiber_fixtures::http::Answer::reply(500, "")),
            ]));
        let others: &[&str] = if running {
            &[BUNDLED, ADAPTER, "sonarr"]
        } else {
            &[BUNDLED, ADAPTER]
        };
        ctx.seams.runner = watching.clone();
        ctx.seams.engine = Arc::new(
            Reporting::holding(others, Lifecycle::Running, Health::Healthy)
                .publishing(&[(BUNDLED, "127.0.0.1", 8095), (ADAPTER, "127.0.0.1", 8080)]),
        );

        let install = report(from_git(&ctx, BUNDLED).await).and_then(|one| one.install);
        assert_eq!(
            install.as_ref().map(|one| one.recorded),
            Some(false),
            "{name}"
        );
        let left: Vec<String> = install
            .and_then(|one| one.reversed)
            .map(|reversed| reversed.left)
            .unwrap_or_default()
            .into_iter()
            .filter(|one| one.because.contains("could not be started again"))
            .map(|one| one.target)
            .collect();
        assert_eq!(left.is_empty(), refusing.is_none(), "{name}: {left:?}");

        let asked = watching.ran();
        let taken_off = asked
            .iter()
            .position(|argv| argv.iter().any(|word| word == "rm"));
        let started_again = asked.iter().rposition(|argv| {
            argv.iter().any(|word| word == "up") && argv.last().map(String::as_str) == Some(BUNDLED)
        });
        assert!(taken_off.is_some(), "{name}: {asked:?}");
        assert_eq!(
            started_again.is_some_and(|at| taken_off.is_some_and(|off| at > off)),
            running,
            "{name}: {asked:?}"
        );
    }
}

/// The secrets file the stack wrote for a service a part moves in place of holds what it held
/// once that move fails.
#[tokio::test]
async fn a_move_put_back_leaves_the_stack_services_secrets_file_as_it_was() {
    let serving = Arc::new(Serving::listing("", MANIFEST));
    let mut ctx =
        unmoved("embedded-secrets", &serving).with_http(lemonfiber_fixtures::http::Fake::silent());
    ctx.seams.engine = Arc::new(Reporting::holding(&[], Lifecycle::Running, Health::Healthy));
    let file = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name("env").join("prowlarr.env"))
        .unwrap_or_default();
    let theirs = "# the stack's\nPROWLARR__AUTH__APIKEY=\"the stack's\"\nTZ=UTC\n";
    assert!(crate::config::store::write(&file, theirs).is_ok());

    let install = report(from_git(&ctx, "prowlarr").await).and_then(|one| one.install);

    assert_eq!(install.map(|one| one.recorded), Some(false));
    assert_eq!(read(&file), theirs);
}

/// A failed install beside a plugin already installed takes away the directory its own
/// container filled and leaves the installed plugin's.
#[tokio::test]
async fn a_failed_install_beside_an_installed_plugin_takes_only_its_own_directory() {
    let serving = Arc::new(Serving::listing("", MANIFEST));
    let mut ctx = unmoved("embedded-beside", &serving);
    let first = report(from_git(&ctx, BUNDLED).await).and_then(|one| one.install);
    assert_eq!(first.map(|one| one.recorded), Some(true));
    let other = "navidrome";
    let theirs = crate::plugin::configuration(&stack_of(&ctx), other);
    let _ = std::fs::remove_dir_all(&theirs);
    ctx.seams.runner = Arc::new(Serving::listing("", MANIFEST).filling(theirs.clone()));
    let ctx = ctx.with_http(lemonfiber_fixtures::http::Fake::silent());

    let second = report(from_git(&ctx, other).await).and_then(|one| one.install);

    assert_eq!(second.map(|one| one.recorded), Some(false));
    assert!(!theirs.exists(), "{theirs:?}");
    assert!(crate::plugin::configuration(&stack_of(&ctx), BUNDLED).exists());
}

/// Every approval installing the plugin the bundle installs lists, as a start asks for them.
async fn approvals(ctx: &Ctx) -> Vec<String> {
    crate::app::plugins::read_after(ctx, BUNDLED, &[])
        .await
        .ok()
        .and_then(|read| read.install)
        .map(|install| install.would.asked(&crate::plugin::taking(&install.would)))
        .unwrap_or_default()
}

/// An update of `service`, or of every service where absent, confirmed or only shown,
/// with `approved` given apart from the offer.
fn updating(
    service: Option<&str>,
    confirm: bool,
    approved: Vec<String>,
) -> crate::update::run::Asked {
    crate::update::run::Asked {
        approved,
        service: service.map(str::to_owned),
        confirm,
        underway: crate::update::run::Underway::Unsaid,
        offer: None,
    }
}

/// A rehearsal of an update names every move the bundle offers, the media server's, each
/// download client's, the subtitle finder's, the listening server's, every curator's, both
/// indexer aggregators', the indexer proxy's, the indexer source's and the request
/// service's, and takes none.
#[tokio::test]
async fn a_rehearsal_of_an_update_names_every_move_on_offer() {
    let serving = Arc::new(Serving::listing("", MANIFEST));
    let ctx = unmoved("embedded-rehearsed", &serving);

    let read = crate::update::run::update(&ctx, updating(None, false, Vec::new()))
        .await
        .ok();

    let mut offered: Vec<String> = read
        .iter()
        .flat_map(|report| report.moves.iter().map(|one| one.plugin.clone()))
        .collect();
    offered.sort();
    assert_eq!(
        offered,
        vec![
            "audiobookshelf".to_owned(),
            "bazarr".to_owned(),
            "bindery".to_owned(),
            "caddy".to_owned(),
            "calibre-web-automated".to_owned(),
            "door".to_owned(),
            "flaresolverr".to_owned(),
            "gluetun".to_owned(),
            "homepage".to_owned(),
            BUNDLED.to_owned(),
            "lidarr".to_owned(),
            "navidrome".to_owned(),
            "nzbhydra2".to_owned(),
            "prowlarr".to_owned(),
            "qbittorrent".to_owned(),
            "radarr".to_owned(),
            "recyclarr".to_owned(),
            "sabnzbd".to_owned(),
            "seerr".to_owned(),
            "sonarr".to_owned(),
            "trackarr".to_owned(),
            "unpackerr".to_owned()
        ]
    );
    assert_eq!(counted(reading(&ctx).await), Some(0));
}

/// A confirmed update of the moved service takes its move, answering the move's own
/// install offer, and leaves the other moves on offer; a rehearsal of it takes nothing.
#[tokio::test]
async fn a_confirmed_update_takes_the_move_and_a_rehearsal_only_names_it() {
    let serving = Arc::new(Serving::listing("", MANIFEST));
    let ctx = unmoved("embedded-update", &serving);

    let read = crate::update::run::update(&ctx, updating(Some(BUNDLED), false, Vec::new()))
        .await
        .ok();
    assert_eq!(
        read.as_ref()
            .map(|report| (report.moves.len(), report.moved.len())),
        Some((22, 0))
    );
    assert_eq!(counted(reading(&ctx).await), Some(0));

    let confirmed =
        crate::update::run::update(&ctx, updating(Some(BUNDLED), true, approvals(&ctx).await))
            .await;

    let report = confirmed.as_ref().ok();
    assert_eq!(
        report.map(|report| report.moved.clone()),
        Some(vec![crate::update::run::Moved {
            plugin: BUNDLED.to_owned(),
            service: BUNDLED.to_owned(),
            from: None,
            taken: true,
            why: None,
            unsettled: Vec::new(),
            watched: None,
        }]),
        "{confirmed:?}"
    );
    assert_eq!(
        report.map(|report| report.moves.iter().map(|one| one.plugin.as_str()).collect()),
        Some(vec![
            "audiobookshelf",
            "bazarr",
            "bindery",
            "caddy",
            "calibre-web-automated",
            "door",
            "flaresolverr",
            "gluetun",
            "homepage",
            "lidarr",
            "navidrome",
            "nzbhydra2",
            "prowlarr",
            "qbittorrent",
            "radarr",
            "recyclarr",
            "sabnzbd",
            "seerr",
            "sonarr",
            "trackarr",
            "unpackerr"
        ])
    );
    assert_eq!(counted(reading(&ctx).await), Some(1));
}

/// A confirmed update narrowed to a part already moved takes no move: its own is no longer
/// on offer, every other move stays on offer and nothing more is installed.
#[tokio::test]
async fn an_update_narrowed_to_a_part_already_moved_takes_no_move_and_leaves_the_rest_on_offer() {
    let serving = Arc::new(Serving::listing("", MANIFEST));
    let ctx = unmoved("embedded-narrowed", &serving);
    let moved =
        crate::update::run::update(&ctx, updating(Some(BUNDLED), true, approvals(&ctx).await))
            .await;
    assert_eq!(counted(reading(&ctx).await), Some(1), "{moved:?}");

    let confirmed =
        crate::update::run::update(&ctx, updating(Some(BUNDLED), true, approvals(&ctx).await))
            .await;

    assert_eq!(
        confirmed
            .as_ref()
            .ok()
            .map(|report| (report.moves.len(), report.moved.len())),
        Some((21, 0)),
        "{confirmed:?}"
    );
    assert!(
        confirmed
            .as_ref()
            .is_ok_and(|report| report.moves.iter().all(|one| one.plugin != BUNDLED)),
        "{confirmed:?}"
    );
    assert_eq!(counted(reading(&ctx).await), Some(1));
}

#[tokio::test]
async fn a_machine_not_set_up_has_nowhere_to_write_the_tree() {
    let ctx = a_context().build();

    assert_eq!(refusal(from_git(&ctx, BUNDLED).await), "CONFIG-3");
}

#[tokio::test]
async fn a_tree_that_cannot_be_written_out_installs_nothing() {
    let serving = Arc::new(Serving::listing("", MANIFEST));
    let ctx = moved("embedded-unwritten", &serving);
    let data = crate::app::targets::layout(&ctx).map(|paths| paths.data_dir().to_path_buf());
    let _ = data.map(|data| {
        let _ = std::fs::create_dir_all(&data);
        std::fs::write(data.join("checkouts"), "in the way")
    });

    assert_eq!(refusal(from_git(&ctx, BUNDLED).await), "PLUGIN-16");
    assert_eq!(counted(reading(&ctx).await), Some(0));
}

/// Every setting, secret and credential name the stack held for a part, each with its
/// value, as the secret store, the settings store and the environment file hold them.
fn names_held(ctx: &Ctx) -> Vec<(String, Option<String>)> {
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let secrets = crate::settings::secrets_at(ctx)
        .and_then(|at| crate::settings::Secrets::at(&at).ok())
        .unwrap_or_default();
    let file = crate::config::store::read(&env).unwrap_or_default();
    let mut held: Vec<(String, Option<String>)> = secrets
        .names()
        .map(|name| (name.to_owned(), secrets.value(name).map(str::to_owned)))
        .chain(
            file.keys()
                .into_iter()
                .map(|key| (key.to_owned(), file.get(key).map(str::to_owned))),
        )
        .collect();
    held.sort();
    held
}

/// Moving a part in place renames and migrates nothing: every name the stack held for it
/// is held after the move under the same name with the same value, and the move journals
/// no value moved from one name to another.
#[tokio::test]
async fn moving_a_part_in_place_renames_and_migrates_nothing() {
    let serving = Arc::new(Serving::listing("", MANIFEST));
    let ctx = unmoved("embedded-names", &serving);
    assert!(
        crate::app::targets::record_secret(
            &ctx,
            crate::config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY,
            "the-admins-password",
            crate::seed::OPERATION,
        )
        .is_ok()
    );
    let credential = |ctx: &Ctx| {
        crate::app::targets::recorded_credential(ctx, BUNDLED, crate::config::ADMIN_PASSWORD_SUFFIX)
    };
    let before = names_held(&ctx);
    let journalled_before = journalled(&ctx).len();
    assert_eq!(credential(&ctx).as_deref(), Some("the-admins-password"));

    let confirmed =
        crate::update::run::update(&ctx, updating(Some(BUNDLED), true, approvals(&ctx).await))
            .await;

    assert!(
        confirmed
            .as_ref()
            .is_ok_and(|report| report.moved.iter().all(|one| one.taken)),
        "{confirmed:?}"
    );
    let after = names_held(&ctx);
    assert!(
        before.iter().all(|one| after.contains(one)),
        "every name is held as it was"
    );
    assert_eq!(credential(&ctx).as_deref(), Some("the-admins-password"));
    let migrated: Vec<crate::journal::Kind> = journalled(&ctx)
        .into_iter()
        .skip(journalled_before)
        .map(|change| change.kind)
        .filter(|kind| {
            matches!(
                kind,
                crate::journal::Kind::Renamed { .. }
                    | crate::journal::Kind::Moved { .. }
                    | crate::journal::Kind::Setting { filed: Some(_), .. }
                    | crate::journal::Kind::Secret { filed: Some(_), .. }
            )
        })
        .collect();
    assert!(migrated.is_empty(), "{migrated:?}");
}

/// A part the bundle installs after another reads as it does once that one is recorded,
/// which is not how it reads with nothing beside it: so a start installing them in turn
/// meets at each the reading it offered.
#[tokio::test]
async fn a_part_read_after_another_reads_as_it_does_once_that_one_is_recorded() {
    let serving = Arc::new(Serving::listing("", MANIFEST));
    let ctx = served("embedded-read-after", &serving)
        .with_http(lemonfiber_fixtures::http::Fake::silent())
        .with_patience(std::time::Duration::ZERO);
    let agreement = |read: Result<Installs, Box<crate::error::Problem>>| {
        read.ok().and_then(|one| one.agreement)
    };
    let first = super::super::read_after(&ctx, "audiobookshelf", &[])
        .await
        .ok()
        .and_then(|one| one.install)
        .map(|install| install.would);

    let alone = agreement(super::super::read_after(&ctx, "door", &[]).await);
    let beside = agreement(super::super::read_after(&ctx, "door", first.as_slice()).await);
    let mut held = crate::plugin::Register::empty();
    assert!(first.is_some_and(|one| held.record(one).is_ok()));
    assert!(crate::app::record::keep(super::super::kept_at(&ctx).as_deref(), &held).is_ok());
    let consent = super::super::Consent::default();
    let claim = crate::app::engine::claimed(&ctx, "test").await;
    let Ok(claim) = claim else {
        unreachable!("nothing else holds the stack");
    };
    let recorded = agreement(super::super::from_this_build(&ctx, &claim, "door", consent).await);

    assert!(beside.is_some());
    assert_eq!(beside, recorded);
    assert_ne!(alone, recorded);
}

/// A plugin this build carries no tree of is refused by name.
#[tokio::test]
async fn a_plugin_this_build_does_not_carry_is_not_installed_from_it() {
    let ctx = crate::test_support::a_context().build();

    let refused = super::super::read_from_this_build(&ctx, "unheard-of", false)
        .await
        .err();

    assert!(refused.is_some_and(|why| why.summary.contains("unheard-of")));
}
