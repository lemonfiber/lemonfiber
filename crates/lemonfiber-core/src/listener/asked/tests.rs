//! What the listener answers, asked from this machine and from inside a service's network.

use lemonfiber_fixtures::proving::Proving;

use super::super::HOSTED;
use super::super::acting::served;
use super::super::drawing::{Drawing, prepared};
use super::super::tests::{desktop, keep, kept};
use super::{Inside, answers, pinned, reached, reached_inside, reaching};
use crate::fence::asking::Engine;
use crate::ports::program::Joined;

const IMAGE: &str = "ghcr.io/lemonfiber/fence@sha256:9e1d";

#[tokio::test]
async fn it_answers_while_a_run_serves_it_and_names_the_command_where_none_does() {
    let (ctx, _ports) = desktop("answers");
    assert!(answers(&ctx).await.is_err_and(|why| why.contains(HOSTED)));
    assert!(reached(&ctx).is_err_and(|why| why.contains(HOSTED)));

    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));
    let act = served(&ctx).await;
    let port = kept(&ctx).port.unwrap_or_default();
    assert_eq!(answers(&ctx).await, Ok(port));
    assert_eq!(reached(&ctx), pinned(&ctx).map(|pin| (port, pin)));

    drop(act);
    assert!(answers(&ctx).await.is_err_and(|why| why.contains(HOSTED)));
    assert!(
        reached(&ctx).is_ok(),
        "a service keeps its address while it is stopped"
    );

    keep(&ctx, &mut |kept| {
        kept.refused = Some("the reason".to_owned());
    });
    assert!(
        answers(&ctx)
            .await
            .is_err_and(|why| why.contains("the reason"))
    );
}

#[tokio::test]
async fn with_nowhere_to_keep_a_certificate_there_is_none_to_pin() {
    let ctx = crate::test_support::a_context().build();
    assert!(pinned(&ctx).is_err_and(|why| why.contains("configuration directory")));
    assert!(
        answers(&ctx)
            .await
            .is_err_and(|why| why.contains("configuration directory"))
    );
}

/// Half a certificate is said to be unreadable, and never made again over what is there.
#[tokio::test]
async fn a_certificate_that_cannot_be_read_is_said_to_be_unreadable() {
    let (ctx, _ports) = desktop("half-certified");
    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));
    let directory = ctx.settings.companion.clone().unwrap_or_default();
    let certificate = directory.join(crate::certificate::own().certificate);
    let _ = std::fs::create_dir_all(certificate.parent().unwrap_or(&directory));
    assert!(std::fs::write(&certificate, "half").is_ok());

    assert!(
        answers(&ctx)
            .await
            .is_err_and(|why| why.contains("cannot be read"))
    );
    assert!(pinned(&ctx).is_err_and(|why| why.contains("cannot be read")));
    assert_eq!(
        std::fs::read_to_string(&certificate).ok().as_deref(),
        Some("half")
    );
}

/// Only what serves the listener makes a certificate: asking, telling a service where it is
/// and a rehearsal write none.
#[tokio::test]
async fn asking_and_rehearsing_make_no_certificate() {
    let (ctx, _ports) = desktop("uncertified");
    assert_eq!(prepared(&ctx, Drawing::Afresh).await, Ok(true));
    let port = kept(&ctx).port.unwrap_or_default();
    keep(&ctx, &mut |kept| {
        kept.served = Some((std::net::Ipv4Addr::LOCALHOST, port).into());
    });
    let unmade = "no certificate has been made";

    assert!(answers(&ctx).await.is_err_and(|why| why.contains(unmade)));
    assert!(reached(&ctx).is_err_and(|why| why.contains(unmade)));
    let rehearsed = pinned(&ctx.clone().rehearsing());
    assert!(rehearsed.is_ok_and(|pin| pin.len() == 64));
    let directory = ctx.settings.companion.clone().unwrap_or_default();
    assert!(
        !directory
            .join(crate::certificate::own().certificate)
            .exists()
    );

    assert!(pinned(&ctx).is_ok());
    assert_eq!(pinned(&ctx.clone().rehearsing()), pinned(&ctx));
}

#[test]
fn each_service_given_the_address_is_asked_and_no_other() {
    let installed = [
        crate::test_support::contracted("drawing", "drawer", "metrics.render"),
        crate::test_support::contracted("asking", "asker", "requests.serve"),
        crate::test_support::contracted("curating", "curator", "library.curate"),
    ];
    assert_eq!(reaching(&installed), ["drawer", "curator"]);
}

#[tokio::test]
async fn a_service_is_asked_from_inside_its_own_network_with_nothing_granted() {
    let program = Proving::exiting(0, "reached\n");
    let engine = Engine {
        program: program.as_ref(),
        fetching: None,
    };
    let inside = reached_inside(engine, Some(IMAGE), "id-1", 20_001).await;
    assert_eq!(inside, Inside::Reached);
    let runs = program.asked();
    let run = runs.first();
    assert_eq!(
        run.map(|run| run.args.clone()),
        Some(vec!["reach".to_owned(), "20001".to_owned()])
    );
    assert_eq!(
        run.map(|run| run.network.clone()),
        Some(Joined::Namespace("id-1".to_owned()))
    );
    assert_eq!(run.map(|run| run.cap_add.is_empty()), Some(true));
}

#[tokio::test]
async fn a_service_that_does_not_reach_it_is_told_from_one_that_was_not_asked() {
    let asked = |program: std::sync::Arc<Proving>, image: Option<&'static str>| async move {
        let engine = Engine {
            program: program.as_ref(),
            fetching: None,
        };
        reached_inside(engine, image, "id-1", 20_001).await
    };
    assert_eq!(
        asked(Proving::exiting(1, "unreached why\n"), Some(IMAGE)).await,
        Inside::Unreached("unreached why".to_owned())
    );
    for (program, image) in [
        (Proving::exiting(2, ""), Some(IMAGE)),
        (Proving::overrunning(""), Some(IMAGE)),
        (Proving::unreachable(), Some(IMAGE)),
        (Proving::exiting(0, "reached\n"), None),
    ] {
        assert!(matches!(asked(program, image).await, Inside::Unasked(_)));
    }
}
