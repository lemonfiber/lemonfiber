//! Starting and removing a plugin's service with the egress or the fence written beside it.

use lemonfiber_fixtures::support::Reporting;

use super::*;
use crate::ports::docker::{Health, Lifecycle};

/// An installed plugin's service declaring egress is started with the egress written beside
/// it, and taken back off the machine with it.
#[tokio::test]
async fn an_installed_service_declaring_egress_starts_and_leaves_with_its_egress() {
    use lemonfiber_manifest::container::egressed::{Egress, Host};
    let mut lookup = crate::test_support::a_placed("lookup", &[], Some(5055));
    lookup.fields.egress = Some(Egress {
        hosts: vec![Host {
            host: "api.themoviedb.org".to_owned(),
            read_from: vec!["server/index.ts:186".to_owned()],
        }],
        opens: Vec::new(),
        read_at: None,
    });
    let installed = crate::test_support::an_installed("looking", vec![lookup]);
    let runner = crate::test_support::egress::ran();
    let ctx = crate::test_support::egress::recorded(
        "proving-egressed",
        installed.clone(),
        "lookup",
        Fake::silent(),
        runner.clone(),
        false,
    );
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    let _ = std::fs::write(directory.join(crate::fence::HELD), "192.168.1.20\n");

    assert_eq!(
        super::super::proving::up(&ctx, &installed, &directory, &[]).await,
        None
    );
    assert!(super::super::proving::removed(&ctx, &installed, (&directory, &[])).await);

    let named = |verb: &str| {
        runner.seen().iter().any(|argv| {
            [verb, "lookup", "lookup-egress"]
                .iter()
                .all(|word| argv.iter().any(|said| said == word))
        })
    };
    assert!(named("up"), "{:?}", runner.seen());
    assert!(named("rm"), "{:?}", runner.seen());
}

/// An installed service running behind a fence, whether it declares one or is confined and
/// publishes a port, is started with that fence and taken back off the machine with it.
#[tokio::test]
async fn an_installed_service_behind_a_fence_starts_and_leaves_with_it() {
    use lemonfiber_manifest::container::{Network, Posture};
    let mut declared = crate::test_support::a_placed("lookup", &[], Some(5055));
    declared.fields.network = Some(Network {
        fenced: true,
        ..Network::default()
    });
    let mut confined = crate::test_support::a_placed("lookup", &[], Some(5055));
    confined.fields.posture = Posture::Confined;
    for (name, lookup) in [("declared", declared), ("confined", confined)] {
        let installed = crate::test_support::an_installed("looking", vec![lookup]);
        let runner = crate::test_support::egress::ran();
        let ctx = crate::test_support::egress::recorded(
            &format!("proving-fenced-{name}"),
            installed.clone(),
            "lookup",
            Fake::silent(),
            runner.clone(),
            false,
        );
        let directory = crate::app::project::directory(&ctx).unwrap_or_default();
        crate::test_support::fencing::kept(&ctx, &directory, &installed);

        assert_eq!(
            super::super::proving::up(&ctx, &installed, &directory, &[]).await,
            None,
            "{name}"
        );
        assert!(
            super::super::proving::removed(&ctx, &installed, (&directory, &[])).await,
            "{name}"
        );

        for verb in ["up", "rm"] {
            assert!(
                runner.seen().iter().any(|argv| {
                    [verb, "lookup", "lookup-fence"]
                        .iter()
                        .all(|word| argv.iter().any(|said| said == word))
                }),
                "{name}: {verb}: {:?}",
                runner.seen()
            );
        }
    }
}

/// A project on disk that holds no fence for it, as an earlier release writes one, has the
/// service taken off without naming the fence, which the engine would refuse.
#[tokio::test]
async fn a_service_whose_fence_the_project_on_disk_does_not_hold_leaves_without_it() {
    let mut lookup = crate::test_support::a_placed("lookup", &[], Some(5055));
    lookup.fields.posture = lemonfiber_manifest::container::Posture::Confined;
    let installed = crate::test_support::an_installed("looking", vec![lookup]);
    let runner = crate::test_support::egress::ran();
    let ctx = crate::test_support::egress::recorded(
        "proving-unfenced-on-disk",
        installed.clone(),
        "lookup",
        Fake::silent(),
        runner.clone(),
        false,
    );
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    crate::test_support::fencing::kept(&ctx, &directory, &installed);
    let removed = |project: &str| {
        let _ = std::fs::write(directory.join(crate::project::FILE), project);
        let (ctx, installed, directory) = (&ctx, &installed, &directory);
        async move { super::super::proving::removed(ctx, installed, (directory, &[])).await }
    };

    assert!(removed("services:\n  lookup: { profiles: [looking] }\n").await);
    assert!(removed("services:\n  lookup: {}\n  lookup-fence: {}\n").await);
    assert!(removed("services:\n  another: {}\n").await);

    let named: Vec<Vec<String>> = runner
        .seen()
        .into_iter()
        .map(|argv| argv.into_iter().skip_while(|word| word != "--").collect())
        .collect();
    let of = |services: &[&str]| -> Vec<String> {
        std::iter::once("--")
            .chain(services.iter().copied())
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(
        named,
        vec![
            of(&["lookup"]),
            of(&["lookup", "lookup-fence"]),
            of(&["lookup"])
        ]
    );
}

/// What runs in the network of a plugin's service starts with it, on an install and on an
/// update: the start takes its container away with the one whose network it is in.
#[tokio::test]
async fn an_installed_or_updated_guard_brings_what_runs_in_its_network() {
    const PROJECT: &str = "\
services:
  guard:
    image: guard:2
    profiles: [guarding]
  client:
    image: client:1
    profiles: [torrent]
    network_mode: service:guard
";
    let guard = crate::test_support::a_placed("guard", &[], Some(5055));
    let installed = crate::test_support::an_installed("guarding", vec![guard]);
    for (name, updated) in [("installed", false), ("updated", true)] {
        let runner = crate::test_support::egress::ran();
        let mut ctx = crate::test_support::egress::recorded(
            &format!("proving-insiders-{name}"),
            installed.clone(),
            "guard",
            Fake::silent(),
            runner.clone(),
            false,
        );
        ctx.seams.engine = Arc::new(
            Reporting::holding(&["client"], Lifecycle::Running, Health::Healthy)
                .within("client", "id-guard"),
        );
        let directory = crate::app::project::directory(&ctx).unwrap_or_default();
        let _ = std::fs::write(directory.join(crate::project::FILE), PROJECT);

        if updated {
            assert_eq!(
                super::super::proving::up(&ctx, &installed, &directory, &[]).await,
                None
            );
        } else {
            let stamp = (ctx.stamp(), &[][..]);
            let started =
                super::super::proving::started(&ctx, &installed, &directory, stamp, &[]).await;
            assert!(started.is_ok(), "{started:?}");
        }

        assert!(
            runner.seen().iter().any(|argv| {
                ["up", "guard", "client"]
                    .iter()
                    .all(|word| argv.iter().any(|said| said == word))
            }),
            "{name}: {:?}",
            runner.seen()
        );
    }
}

/// A start inside an install that would create a guard again leaves it, and what runs in its
/// network, where the files of that one cannot be copied out first: the install holds.
#[tokio::test]
async fn an_install_starts_beside_a_guard_that_stays_for_files_that_cannot_come_along() {
    const PROJECT: &str = "\
services:
  guard:
    image: guard:1
    cap_add: [NET_ADMIN]
    networks: [a, b]
  client:
    image: client:1
    network_mode: service:guard
    volumes:
      - ./mounts/client/library:/library
  shelf:
    image: shelf:1
    networks: [b]
networks:
  a:
    name: lemonfiber_a
    external: true
  b:
    name: lemonfiber_b
    external: true
";
    let shelf = crate::test_support::a_placed("shelf", &[], Some(5055));
    let installed = crate::test_support::an_installed("shelves", vec![shelf]);
    let runner = crate::test_support::egress::ran();
    let mut ctx = crate::test_support::egress::recorded(
        "proving-beside-a-guard",
        installed.clone(),
        "shelf",
        Fake::silent(),
        runner.clone(),
        false,
    );
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["guard", "client"], Lifecycle::Running, Health::Healthy)
            .labelled("guard", None, &["lemonfiber_a"])
            .within("client", "id-guard"),
    );
    ctx.seams.networks = lemonfiber_fixtures::networked::Networked::holding(&[
        ("lemonfiber", "a"),
        ("lemonfiber", "b"),
    ]);
    let volume = lemonfiber_fixtures::volumed::Volumed::given(1);
    let volumes = lemonfiber_fixtures::volumed::Volumed::holding(&[(
        volume.as_str(),
        &[("Author/a.epub", "a book")],
    )]);
    volumes.had("id-client", &volume, "/library");
    ctx.seams.engine_volumes = volumes;
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    assert!(std::fs::write(directory.join(crate::project::FILE), PROJECT).is_ok());

    let stamp = (ctx.stamp(), &[][..]);
    let started = super::super::proving::started(&ctx, &installed, &directory, stamp, &[]).await;

    assert!(started.is_ok(), "{started:?}");
    let seen = runner.seen();
    assert!(
        !seen.iter().any(|argv| argv.contains(&"rm".to_owned())),
        "nothing is taken away, and the install is not put back: {seen:?}"
    );
    let left: Vec<(String, bool)> = ctx
        .carrying
        .taken()
        .left_out
        .into_iter()
        .map(|one| (one.service, one.runs_on))
        .collect();
    let named = ["client", "guard"].map(|one| (one.to_owned(), true));
    assert_eq!(left, named);
}
