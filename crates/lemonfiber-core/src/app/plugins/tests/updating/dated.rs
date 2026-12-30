//! Data of a version older than a service takes, met by an update and an installation: it is
//! refused with nothing touched, and the version is found where it is said.

use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::support::Reporting;

use super::super::{
    answering, counted, installing, next, on, refused, removing, source, stack_of, updating,
    PROVING,
};
use super::keeping::{held, kept, machine, EARLIER, NEWER};
use crate::app::dating::noting::{noted, returned, Started};
use crate::app::Ctx;
use crate::ports::docker::{Health, Lifecycle};

/// The path the service says its version at.
const ABOUT: &str = "/api/v1/about";

/// `manifest` whose service takes data from `from` on, and says its version at [`ABOUT`].
fn taking(manifest: &str, from: &str) -> String {
    manifest.replace(
        "takes_data  = true\n",
        &format!(
            "takes_data  = true\ndata        = {{ from = {from:?}, asked = {{ path = {ABOUT:?}, \
             field = \"version\" }} }}\n"
        ),
    )
}

/// `ctx` on which a container of the service, in `lifecycle` and on the image tagged `tag`,
/// stands on the directory the service keeps its data in, saying `version` where it is asked.
fn standing(ctx: Ctx, lifecycle: Lifecycle, tag: &str, version: Option<&str>) -> Ctx {
    let at = crate::plugin::configuration(&stack_of(&ctx), "komga");
    let at = at.canonicalize().unwrap_or(at).display().to_string();
    let answer = version.map_or_else(
        || Answer::reply(503, ""),
        |version| Answer::reply(200, format!(r#"{{"version":"{version}"}}"#)),
    );
    let project = ctx.settings.project.clone();
    let mut ctx = ctx
        .with_http(Fake::by_path(vec![
            (ABOUT, answer),
            ("/api/v1/libraries", Answer::reply(200, "[]")),
        ]))
        .with_images(Pulled::holding(vec![Pulled::image(
            &format!("example.invalid/komga:{tag}"),
            0,
            &[project.as_str()],
        )]));
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["komga"], lifecycle, Health::Healthy)
            .belonging_to(&project)
            .publishing(&[("komga", "127.0.0.1", 25600)])
            .mounting(&[(at.as_str(), "/config")]),
    );
    ctx
}

/// What updating to the next version, which takes data from `from` on, is refused with.
async fn refused_from(ctx: &Ctx, name: &str, from: &str) -> (String, String) {
    refused(
        updating(
            ctx,
            &source(&format!("{name}-next"), &taking(&next(), from)),
        )
        .await,
    )
}

/// Whether nothing of the machine was touched: its data, its version, and no copy made.
async fn untouched(ctx: &Ctx) -> bool {
    held(ctx).as_deref() == Some(EARLIER)
        && on(ctx).await.as_deref() == Some("1.2.0")
        && kept(ctx).is_empty()
}

/// **Older data is refused with nothing touched**, and data of a version it takes is not.
#[tokio::test]
async fn an_update_that_would_start_on_older_data_is_refused_with_nothing_touched() {
    let ctx = machine("dated-older").await;

    let (code, meaning) = refused_from(&ctx, "dated-older", "1.12").await;

    assert_eq!(code, "PLUGIN-61", "{meaning}");
    assert!(meaning.contains("Nothing was changed"), "{meaning}");
    assert!(untouched(&ctx).await);

    let taken = source("dated-taken-next", &taking(&next(), "1.11"));
    assert_eq!(counted(updating(&ctx, &taken).await), Some(1));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
}

/// **The server running on the data has the last word**, over what was written down and over
/// its image, since one that runs has converted its data already.
#[tokio::test]
async fn the_server_that_runs_on_the_data_says_its_version_before_anything_else() {
    let later = standing(
        machine("dated-running-later").await,
        Lifecycle::Running,
        "1.11.0",
        Some("1.12.3"),
    );
    let earlier = standing(
        machine("dated-running-earlier").await,
        Lifecycle::Running,
        "1.12.0",
        Some("1.10.0"),
    );
    let next_later = source("dated-running-later-next", &taking(&next(), "1.12"));

    assert_eq!(counted(updating(&later, &next_later).await), Some(1));
    let (code, _) = refused_from(&earlier, "dated-running-earlier", "1.11").await;
    assert_eq!(code, "PLUGIN-61");
    assert!(untouched(&earlier).await);
}

/// A server on every address of the machine is asked at its own, and one whose mount Docker
/// Desktop names by the path inside its virtual machine is found on the data all the same.
#[tokio::test]
async fn a_server_is_found_and_asked_however_the_engine_names_its_mount_and_address() {
    let ctx = machine("dated-desktop").await;
    let at = crate::plugin::configuration(&stack_of(&ctx), "komga");
    let at = at.canonicalize().unwrap_or(at);
    let shown = format!("/host_mnt{}", at.display());
    let mut ctx = standing(ctx, Lifecycle::Running, "1.12.0", Some("1.10.0"));
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["komga"], Lifecycle::Running, Health::Healthy)
            .belonging_to(&ctx.settings.project)
            .publishing(&[("komga", "0.0.0.0", 25600)])
            .mounting(&[(shown.as_str(), "/config")]),
    );

    let (code, meaning) = refused_from(&ctx, "dated-desktop", "1.11").await;

    assert_eq!(code, "PLUGIN-61", "{meaning}");
    assert!(untouched(&ctx).await);
}

/// **Two sources that say two versions are not chosen between** while nothing runs to say
/// which, and a server that runs and does not say is none.
#[tokio::test]
async fn two_versions_that_contradict_each_other_are_refused() {
    for (name, lifecycle) in [
        ("dated-contradicted", Lifecycle::Exited),
        ("dated-silent", Lifecycle::Running),
    ] {
        let ctx = standing(machine(name).await, lifecycle, "1.12.0", None);

        let (code, meaning) = refused_from(&ctx, name, "1.11").await;

        assert_eq!(code, "PLUGIN-62", "{name}: {meaning}");
        assert!(meaning.contains("start Komga"), "{meaning}");
        assert!(untouched(&ctx).await);
    }
}

/// **A removal keeps what was written down**, so the same version goes on again over its data
/// without a question; a directory nothing says the version of is refused, and so is one whose
/// image is tagged `latest`.
#[tokio::test]
async fn an_installation_over_data_left_behind_goes_by_what_is_known_of_it() {
    let ctx = machine("dated-left").await;
    assert_eq!(counted(removing(&ctx, "komga").await), Some(0));
    let left = crate::plugin::configuration(&stack_of(&ctx), "komga");
    assert!(std::fs::create_dir_all(&left).is_ok());
    assert!(std::fs::write(left.join("database.sqlite"), EARLIER).is_ok());
    let earlier = written(&ctx);
    assert_eq!(
        earlier.as_ref().map(|one| one.called.as_str()),
        Some("1.11.0")
    );

    let older = source("dated-left-older", &taking(&next(), "1.12"));
    assert_eq!(refused(installing(&ctx, &older).await).0, "PLUGIN-61");

    assert!(returned(&ctx, "komga", None).is_ok());
    let unsaid = standing(ctx.clone(), Lifecycle::Exited, "latest", None);
    let again = source("dated-left-again", &taking(PROVING, "1.11"));
    for ctx in [&ctx, &unsaid] {
        let (code, meaning) = refused(installing(ctx, &again).await);
        assert_eq!(code, "PLUGIN-63", "{meaning}");
    }
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));

    assert!(returned(&ctx, "komga", earlier.as_ref()).is_ok());
    assert_eq!(counted(installing(&ctx, &again).await), Some(1));
}

/// What is written down of the service.
fn written(ctx: &Ctx) -> Option<Started> {
    noted(ctx).ok()?.remove("komga")
}

/// **What is written down follows the data**: the new release as an update starts it, and the
/// earlier one where the update is turned back.
#[tokio::test]
async fn what_is_written_down_goes_back_with_the_data() {
    let called = |ctx: &Ctx| written(ctx).map(|one| (one.called, one.version));
    let (before, after) = (
        Some(("1.11.0".to_owned(), "1.2.0".to_owned())),
        Some(("1.12.0".to_owned(), "1.3.0".to_owned())),
    );
    let holding = machine("dated-noted").await;
    assert_eq!(called(&holding), before);
    let next_one = source("dated-noted-next", &next());
    assert_eq!(counted(updating(&holding, &next_one).await), Some(1));
    assert_eq!(called(&holding), after);

    let failing = machine("dated-noted-back").await.with_http(answering(503));
    let _ = updating(&failing, &source("dated-noted-back-next", &next())).await;
    assert_eq!(called(&failing), before);
    assert!(untouched(&failing).await);
}

/// **A service whose release cannot be written down is not started**, and one whose release
/// cannot be read is not taken for one nothing is known of.
#[tokio::test]
async fn a_start_whose_release_cannot_be_written_down_does_not_go_ahead() {
    let ctx = machine("dated-unwritten").await;
    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::DATA_VERSIONS)
        .unwrap_or_default();
    assert!(std::fs::write(&at, "{ not a record").is_ok());

    let done = updating(&ctx, &source("dated-unwritten-next", &next())).await;
    assert!(done.map_or(true, |one| one
        .update
        .is_some_and(|one| !one.install.recorded)));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));

    let (code, _) = refused_from(&ctx, "dated-unread", "1.11").await;
    assert_eq!(code, "PLUGIN-63");
}
