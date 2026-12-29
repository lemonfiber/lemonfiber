use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_manifest::container::{Asked, Data};

use super::held;
use crate::migration::tests::{container, image};
use crate::migration::{surveyed, Ours};
use crate::model::{CarryingReport, MigrationReport};
use crate::plugin::Installed;
use crate::ports::docker::{Container, Image, Lifecycle, Mounted};
use crate::test_support::{a_context, a_placed, an_installed};

/// The image of the service that says which data it takes.
const IMAGE: &str = "example.invalid/komga";

/// A plugin whose service takes data from version 12 on and says its own at `/version`.
fn asking() -> Installed {
    let mut placed = a_placed("komga", &[], Some(25600));
    IMAGE.clone_into(&mut placed.image);
    "12.4".clone_into(&mut placed.tag);
    placed.listens = Some(25600);
    placed.fields.data = Some(Data {
        from: "12".to_owned(),
        asked: Some(Asked {
            path: "/version".to_owned(),
            field: "Version".to_owned(),
        }),
    });
    an_installed("comics", vec![placed])
}

/// What lemonfiber runs, as the stack declares it.
fn ours() -> Vec<Ours> {
    vec![crate::migration::tests::ours(
        "komga",
        IMAGE,
        "12.4",
        Some(25600),
    )]
}

/// The survey of a machine holding `seen` on `images`, whose service answers `says`.
async fn found(seen: &[Container], images: &[Image], says: Answer) -> MigrationReport {
    let http: Arc<Fake> = Fake::always(says);
    let ctx = a_context().build().with_http(http);
    let mut survey = surveyed("lemonfiber", seen, images, &ours(), &[]);
    held(&ctx, (seen, images), &[asking()], &mut survey).await;
    survey
}

/// What taking over the one service found comes to.
fn one(survey: &MigrationReport) -> Option<&CarryingReport> {
    match survey.carrying.as_slice() {
        [one] => Some(one),
        _ => None,
    }
}

/// **The one that runs is asked, and older data is not taken over**, whatever its image is
/// called, with both ways on.
#[tokio::test]
async fn a_running_one_says_its_version_and_older_data_is_not_taken_over() {
    let mut running = container("media", "komga", &[25600]);
    running.mounts = vec![Mounted {
        source: "/srv/comics".into(),
        destination: asking()
            .services
            .iter()
            .map(|placed| placed.config_path.clone())
            .collect::<String>()
            .into(),
    }];
    let seen = [running];
    for tag in ["latest", "12.4"] {
        let images = [image(&[&format!("{IMAGE}:{tag}")], &["media"])];
        let survey = found(
            &seen,
            &images,
            Answer::reply(200, r#"{"Version":"10.11.11"}"#),
        )
        .await;

        let one = one(&survey);
        assert!(one.is_some_and(|one| one.refused), "{survey:?}");
        assert_eq!(one.map(|one| one.existing.as_str()), Some("10.11.11"));
        assert!(
            one.is_some_and(|one| [
                "its data in /srv/comics is of version 10.11.11",
                "leave it running, or update it to 12 first",
                "what was watched in it are lost",
                "deletes none of the old data",
            ]
            .iter()
            .all(|said| one.because.contains(said))),
            "{survey:?}"
        );
    }
}

/// One that says a version whose data is taken is left to what its image comes to.
#[tokio::test]
async fn data_that_is_taken_is_left_to_what_its_image_comes_to() {
    let seen = [container("media", "komga", &[25600])];
    let images = [image(&[&format!("{IMAGE}:12.4")], &["media"])];
    let survey = found(&seen, &images, Answer::reply(200, r#"{"Version":"12.4"}"#)).await;

    let one = one(&survey);
    assert!(one.is_some_and(|one| !one.refused), "{survey:?}");
    assert_eq!(one.map(|one| one.verdict.as_str()), Some("same"));
}

/// One that does not run is judged by its image, and refused where that names no version.
#[tokio::test]
async fn one_that_does_not_run_is_judged_by_its_image_or_not_taken_over() {
    let mut off = container("media", "komga", &[25600]);
    off.lifecycle = Lifecycle::Exited;
    for (tag, verdict, existing) in [
        (":10.11.11", "too old", "10.11.11"),
        (":latest", "cannot tell", "latest"),
        ("", "cannot tell", "unknown"),
    ] {
        let images = [image(&[&format!("{IMAGE}{tag}")], &["media"])];
        let survey = found(
            std::slice::from_ref(&off),
            &images,
            Answer::reply(200, r#"{"Version":"12.4"}"#),
        )
        .await;

        let one = one(&survey);
        assert!(one.is_some_and(|one| one.refused), "{survey:?}");
        assert_eq!(one.map(|one| one.verdict.as_str()), Some(verdict));
        assert_eq!(one.map(|one| one.existing.as_str()), Some(existing));
    }
}

/// A setup that holds nothing of the service is not refused over it.
#[tokio::test]
async fn a_setup_without_the_service_is_not_refused_over_it() {
    let seen = [container("media", "sonarr", &[8989])];
    let survey = found(&seen, &[], Answer::reply(200, "{}")).await;

    assert!(survey.carrying.is_empty(), "{survey:?}");
}
