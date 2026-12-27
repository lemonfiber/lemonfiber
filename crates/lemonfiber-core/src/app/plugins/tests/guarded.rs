//! Starting and removing a plugin's service with the egress or the fence written beside it.

use super::*;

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
    assert!(super::super::proving::removed(&ctx, &installed, &directory).await);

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
