//! Services the operator declared lemonfiber leaves alone.

use super::super::withholding::LeftAlone;
use super::*;
use crate::test_support::adapted::Adapted;
use crate::test_support::curators::{FILM, MUSIC, TELEVISION};
use crate::test_support::{a_curator, a_placed, an_installed, media, torrent};

/// The stack's own services.
fn stack_services() -> Vec<lemonfiber_manifest::Service> {
    crate::test_support::stack()
        .manifest()
        .map(|manifest| manifest.services)
        .unwrap_or_default()
}

/// Each of `areas` declared unmanaged, for the one reason.
fn declaring(areas: &[&str]) -> Vec<(String, String)> {
    areas
        .iter()
        .map(|area| ((*area).to_owned(), "mine to run".to_owned()))
        .collect()
}

/// The ids `alone` holds, in order.
fn ids(alone: &LeftAlone) -> Vec<&str> {
    alone.ids.iter().map(String::as_str).collect()
}

/// What each line of `alone` names.
fn named(alone: &LeftAlone) -> Vec<&str> {
    alone
        .observed
        .iter()
        .map(|wiring| wiring.connection.as_str())
        .collect()
}

/// Nothing declared takes nothing out and says nothing, which is every machine
/// where nobody has written anything down.
#[test]
fn nothing_declared_leaves_every_service_in_the_pass() {
    let mut services = stack_services();
    let counted = services.len();
    assert!(counted > 0, "the embedded stack declares services");

    let alone = LeftAlone::among(&services, &[], &[]);
    alone.out_of(&mut services, &mut []);

    assert!(alone.ids.is_empty() && alone.observed.is_empty());
    assert_eq!(services.len(), counted);
}

/// A service the operator declared unmanaged never reaches anything that writes,
/// because it never reaches the list those things are built from.
#[test]
fn a_service_declared_unmanaged_is_taken_out_of_the_pass_and_reported() {
    let mut services = stack_services();
    let counted = services.len();
    let declared = vec![(
        "sonarr".to_owned(),
        "I tune this one by hand every season".to_owned(),
    )];

    let alone = LeftAlone::among(&services, &[], &declared);
    alone.out_of(&mut services, &mut []);

    assert_eq!(
        services.len() + 1,
        counted,
        "the service is gone from the pass"
    );
    assert!(
        !services.iter().any(|service| service.id == "sonarr"),
        "and it is the one that was declared"
    );
    let observed = &alone.observed;
    assert_eq!(observed.len(), 1, "{observed:?}");
    assert!(
        observed.first().is_some_and(|wiring| matches!(
            &wiring.state,
            crate::seed::State::Observed { reason } if reason.contains("by hand")
        ) && wiring.state.is_settled()
            && !wiring.severity.is_warning()),
        "{observed:?}"
    );
}

/// A plugin's service the operator declared unmanaged is taken out of its plugin's
/// record for the pass and said, and its neighbour is left in.
#[test]
fn a_plugins_service_declared_unmanaged_is_taken_out_of_the_pass_and_reported() {
    let mut installed = [an_installed(
        "pair",
        vec![
            a_placed("kept", &[], None),
            a_placed("left-alone", &[], None),
        ],
    )];

    let alone = LeftAlone::among(&[], &installed, &declaring(&["left-alone"]));
    alone.out_of(&mut Vec::new(), &mut installed);

    let left: Vec<&str> = installed
        .iter()
        .flat_map(|one| one.services.iter().map(|placed| placed.service.as_str()))
        .collect();
    assert_eq!(left, vec!["kept"]);
    assert_eq!(
        alone.observed,
        vec![crate::seed::Wiring::settled(
            "left-alone the stand-in".to_owned(),
            crate::seed::State::Observed {
                reason: "mine to run".to_owned()
            },
        )]
    );
}

#[test]
fn an_adapter_goes_with_the_service_it_fronts_and_only_that_service_is_said() {
    let installed = [
        a_curator("series", &["tv"]),
        a_curator("films", &["movies"]),
    ];

    let alone = LeftAlone::among(&[], &installed, &declaring(&["series"]));

    assert_eq!(ids(&alone), ["series", "series-adapter"]);
    assert_eq!(named(&alone), ["series the stand-in"]);
}

#[test]
fn a_service_a_part_moved_in_place_of_is_said_once() {
    let services = [manifest_service("series", None)];
    let installed = [a_curator("series", &["tv"])];

    let alone = LeftAlone::among(&services, &installed, &declaring(&["series"]));

    assert_eq!(ids(&alone), ["series", "series-adapter"]);
    assert_eq!(alone.observed.len(), 1, "{:?}", alone.observed);
}

#[test]
fn an_adapter_declared_alone_leaves_the_service_behind_it_in_the_pass() {
    let installed = [a_curator("series", &["tv"])];

    let alone = LeftAlone::among(&[], &installed, &declaring(&["series-adapter"]));

    assert_eq!(ids(&alone), ["series-adapter"]);
    assert_eq!(named(&alone), ["series-adapter the stand-in"]);
}

#[test]
fn an_adapter_goes_with_the_rehearsal_it_configures() {
    let mut adapter = a_placed("crossing-adapter", &["torrent.crossseed"], Some(8080));
    adapter.fronts = Some("crossing".to_owned());
    adapter.fields.rehearsal = Some(lemonfiber_manifest::container::Rehearsal {
        service: "crossing-rehearsal".to_owned(),
        at: "/rehearsal".to_owned(),
    });
    let installed = [an_installed(
        "crossing",
        vec![
            a_placed("crossing", &[], None),
            a_placed("crossing-rehearsal", &[], None),
            adapter,
        ],
    )];

    let alone = LeftAlone::among(&[], &installed, &declaring(&["crossing-rehearsal"]));

    assert_eq!(ids(&alone), ["crossing-adapter", "crossing-rehearsal"]);
    assert_eq!(named(&alone), ["crossing-rehearsal the stand-in"]);
}

/// The stack with its curators, its indexer and its media server each in its plugin and
/// running, `areas` declared unmanaged, and what every call it makes was sent to.
fn running(name: &str, areas: &[&str]) -> (Ctx, Arc<Fake>) {
    let env = crate::test_support::env_without_password(name);
    let http = seeding_curated(Vec::new());
    let mut ctx = minting_curators(seed_ctx(
        true,
        Some(vec![0x11; 24]),
        Some(env.to_path_buf()),
    ))
    .with_http(http.clone());
    INDEXER.moved_in(&ctx);
    media::moved_in(&ctx);
    ctx.seams.engine = Arc::new(
        crate::test_support::adapted::running(&[TELEVISION, FILM, MUSIC, INDEXER])
            .alongside(media::running()),
    );
    ctx.settings.unmanaged = declaring(areas);
    (ctx.holding(env), http)
}

/// Whether anything was sent to `part`'s adapter.
fn reached(http: &Fake, part: Adapted) -> bool {
    http.asked_for(&format!("127.0.0.1:{}/", part.port))
}

#[tokio::test(start_paused = true)]
async fn a_pass_sends_nothing_to_an_unmanaged_service_through_the_adapter_in_front_of_it() {
    for part in [media::MOVED, TELEVISION, INDEXER] {
        let (managed, asked) = running(&format!("unmanaged-none-{}", part.plugin), &[]);
        let _ = dispatch(Command::Seed, &managed).await;
        assert!(reached(&asked, part), "{} is asked", part.adapter);

        let (ctx, http) = running(&format!("unmanaged-{}", part.plugin), &[part.plugin]);
        let report = seeded(dispatch(Command::Seed, &ctx).await).unwrap_or_default();

        assert!(!reached(&http, part), "{:?}", http.requests());
        let observed: Vec<&str> = report
            .wirings
            .iter()
            .filter(|wiring| matches!(wiring.state, State::Observed { .. }))
            .map(|wiring| wiring.connection.as_str())
            .collect();
        assert!(
            matches!(observed.as_slice(), [one] if !one.contains("adapter")),
            "{observed:?}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_download_client_declared_unmanaged_is_not_taken_back_out_of_a_curator() {
    for areas in [&[][..], &[torrent::PLUGIN][..]] {
        let env = config_scratch(&format!("unmanaged-client-{}", areas.len()));
        let made = serde_json::json!({ "name": "qBittorrent", "host": "gluetun", "port": 8081 });
        let baseline = serde_json::json!({ "services": { "Sonarr": {
            "made-downloadclient:2": { "value": made.to_string(), "at": "1" },
        } } });
        let _ = crate::config::store::write(
            &env.with_file_name("baseline.json"),
            &baseline.to_string(),
        );
        let http = seeding_curated(Vec::new());
        let ctx =
            seed_ctx(true, Some(vec![0x11; 24]), Some(env.to_path_buf())).with_http(http.clone());
        let mut ctx = curating(minting_torrent(minting_usenet(ctx)), true);
        ctx.settings.unmanaged = declaring(areas);

        let _ = dispatch(Command::Seed, &ctx).await;

        assert!(http.asked_for(curated("download_clients")));
        assert!(
            !http.asked_for(curated("forget_download_client")),
            "{areas:?}"
        );
    }
}
