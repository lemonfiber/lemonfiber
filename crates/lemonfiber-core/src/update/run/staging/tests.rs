use std::sync::Arc;

use lemonfiber_fixtures::handing::Handing;
use lemonfiber_fixtures::support::{spoke, Recording, Reporting};
use lemonfiber_fixtures::volumed::Volumed;
use lemonfiber_ports::docker::{Health, Lifecycle};

use super::held_apart;
use crate::migration::version::Jump;
use crate::update::{Change, Ending};

/// A change moving `service` a minor step.
fn change(service: &str) -> Change {
    Change {
        service: service.to_owned(),
        current: "1.0.0".to_owned(),
        target: "1.1.0".to_owned(),
        jump: Jump::Minor,
        irreversible: false,
        refused: false,
        because: String::new(),
    }
}

#[test]
fn a_change_to_a_held_service_is_set_apart_and_every_other_kept_in_order() {
    let (held, taken) = held_apart(
        vec![change("sonarr"), change("gluetun"), change("radarr")],
        |service| service == "gluetun",
    );
    assert_eq!(held, vec!["gluetun".to_owned()]);
    let kept: Vec<String> = taken.into_iter().map(|one| one.service).collect();
    assert_eq!(kept, vec!["sonarr".to_owned(), "radarr".to_owned()]);
}

#[test]
fn every_change_held_leaves_no_step_and_never_an_empty_list_to_name() {
    let (held, taken) = held_apart(vec![change("gluetun")], |_| true);
    assert_eq!(held, vec!["gluetun".to_owned()]);
    assert!(taken.is_empty());
}

/// A service whose files cannot be copied out first is started as it was, and the run goes on.
#[tokio::test]
async fn a_service_that_keeps_its_container_halts_nothing_and_is_not_said_to_be_updated() {
    let env = crate::test_support::env_without_password("staging-left");
    let stack = env.with_file_name("data").join("stack");
    assert!(std::fs::create_dir_all(&stack).is_ok());
    let volume = Volumed::given(1);
    let volumes = Volumed::holding(&[(volume.as_str(), &[("Author/a.epub", "a book")])]);
    volumes.had("id-sonarr", &volume, "/library");
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = crate::test_support::a_context()
        .over(crate::test_support::unguarded_embedded())
        .runner(runner.clone())
        .engine(Arc::new(Reporting::holding(
            &["sonarr"],
            Lifecycle::Exited,
            Health::None,
        )))
        .engine_volumes(volumes)
        .settings(crate::config::Settings {
            env_file: Some(env.to_path_buf()),
            stack_dir: Some(stack),
            ..crate::config::Settings::default()
        })
        .holding(env)
        .build()
        .with_patience(std::time::Duration::ZERO);
    ctx.seams.trees = Handing::unpacking_nothing();
    let manifest = ctx.stack.manifest();
    assert!(manifest.is_ok(), "{manifest:?}");
    let changes = vec![change("sonarr"), change("radarr")];
    let steps = super::steps(&ctx, changes).await.unwrap_or_default();

    let mut applied = Vec::new();
    if let Ok(manifest) = manifest {
        applied = super::staged(&ctx, &manifest, &steps).await.0;
    }

    let endings: Vec<Ending> = applied.iter().map(|one| one.ending).collect();
    assert_eq!(
        endings,
        [Ending::LeftAsItWas, Ending::NotStarted],
        "{applied:?}"
    );
    let why = applied.first().and_then(|one| one.detail.clone());
    assert!(
        why.as_ref()
            .is_some_and(|why| why.starts_with("sonarr stays as it was")),
        "{why:?}"
    );
    let seen = runner.seen();
    assert!(
        !seen
            .iter()
            .any(|argv| argv.contains(&"rm".to_owned()) && argv.contains(&"sonarr".to_owned())),
        "{seen:?}"
    );
}
