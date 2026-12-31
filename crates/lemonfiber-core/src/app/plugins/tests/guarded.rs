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
    let owed = |ctx: &_| -> std::collections::BTreeSet<String> {
        crate::app::record::beside(ctx, crate::config::paths::OWED_RESTARTS)
    };
    let both = ["another", "lookup"].map(str::to_owned).into();
    crate::app::record::keep_beside::<std::collections::BTreeSet<String>>(
        &ctx,
        crate::config::paths::OWED_RESTARTS,
        &both,
    );
    assert_eq!(owed(&ctx), both);
    assert!(super::super::proving::removed(&ctx, &installed, &directory).await);
    assert_eq!(
        owed(&ctx).into_iter().collect::<Vec<_>>(),
        ["another"],
        "a service taken off the machine owes no restart"
    );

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
            super::super::proving::removed(&ctx, &installed, &directory).await,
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
        async move { super::super::proving::removed(ctx, installed, directory).await }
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
