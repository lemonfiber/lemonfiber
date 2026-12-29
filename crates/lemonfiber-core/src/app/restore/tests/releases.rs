//! What a restore makes of a service's files that are of another release than the one that runs.

use std::path::Path;
use std::sync::Arc;

use super::super::refusals::newer_data;
use super::super::{inspect, run, Consent, Kept};
use super::{archive, stopped};
use crate::app::fixtures::{keeping_apart, FakeArchive, CURRENT};
use crate::app::Ctx;
use crate::backup::{Crossing, Release, Scope, SCHEMA};
use crate::error::codes::restore::NEWER_DATA;

/// An archive of sonarr alone, whose files are of the release `called`, which lemonfiber at
/// `version` ran.
fn of_sonarr(called: &str, version: &str) -> FakeArchive {
    let mut reader = FakeArchive::holding(CURRENT, SCHEMA);
    if let Ok(manifest) = &mut reader.manifest {
        manifest.scope = Scope::Service {
            name: "sonarr".to_owned(),
        };
        manifest.releases = vec![Release {
            service: "sonarr".to_owned(),
            called: called.to_owned(),
            digest: Some("sha256:another".to_owned()),
            plugin: None,
            version: Some(version.to_owned()),
        }];
    }
    reader
}

/// A stopped run over the stack this build carries, keeping its archives through `vault`.
fn carried(vault: &Arc<FakeArchive>) -> Ctx {
    let mut ctx = stopped();
    ctx.stack = crate::test_support::embedded();
    keeping_apart(ctx, vault)
}

#[tokio::test]
async fn files_of_a_later_release_than_the_one_that_runs_are_refused_with_nothing_unpacked() {
    let reader = Arc::new(of_sonarr("5.0", "999.0.0"));

    let ctx = carried(&reader);

    let kept = Kept::At(archive());
    let refused = run(&ctx, &kept, false, &Consent::Standing).await.err();

    assert_eq!(refused.as_ref().map(|why| why.code), Some(NEWER_DATA));
    assert!(
        refused.is_some_and(|why| why.summary.contains("sonarr 5.0")),
        "the refusal does not name the release"
    );
    assert!(reader.extractions().is_empty(), "it unpacked it anyway");
}

/// The listing names an earlier release and one nobody noted, and a yes for the one is none for
/// the other.
#[tokio::test]
async fn the_listing_says_which_release_the_files_are_of_or_that_nobody_knows() {
    let ctx = carried(&Arc::new(FakeArchive::roomy()));
    let running = crate::backup::releases::running(&ctx);
    let now = running
        .iter()
        .find(|one| one.service == "sonarr")
        .map(|one| one.called.clone());
    let listed = |reader: FakeArchive| {
        let running = running.clone();
        async move {
            let root = Path::new("/srv/media");
            let listed = inspect(&archive(), "0.3.0", SCHEMA, root, &running, &reader).await;
            listed.unwrap_or_else(|refused| unreachable!("{refused:?}"))
        }
    };

    let earlier = listed(of_sonarr("3.0", "0.0.1")).await;
    let mut unnoted = of_sonarr("3.0", "0.0.1");
    if let Ok(manifest) = &mut unnoted.manifest {
        manifest.releases.clear();
    }
    let unnoted = listed(unnoted).await;

    assert!(now.is_some());
    assert_eq!(
        earlier.crossing,
        Some(Crossing {
            was: Some("3.0".to_owned()),
            now: now.clone(),
            is_older: true,
        })
    );
    assert_eq!(
        unnoted.crossing,
        Some(Crossing {
            was: None,
            now,
            is_older: false,
        })
    );
    assert_ne!(earlier.agreement, unnoted.agreement);
}

/// Files of the very release that runs are listed with nothing to say of it.
#[tokio::test]
async fn files_of_the_release_that_runs_are_listed_without_a_word_of_it() {
    let ctx = carried(&Arc::new(FakeArchive::roomy()));
    let running = crate::backup::releases::running(&ctx);
    let mut reader = of_sonarr("3.0", "0.0.1");
    if let Ok(manifest) = &mut reader.manifest {
        manifest.releases.clone_from(&running);
    }

    let root = Path::new("/srv/media");
    let listed = inspect(&archive(), "0.3.0", SCHEMA, root, &running, &reader).await;

    assert!(running.iter().any(|one| one.service == "sonarr"));
    assert!(listed.is_ok_and(|listed| listed.crossing.is_none()));
}

/// What to update first is what brought the service: its plugin, by the command that does it,
/// or lemonfiber.
#[test]
fn the_refusal_names_what_brings_a_release_that_reads_the_files() {
    let of = |plugin: Option<&str>| Release {
        service: "jellyfin".to_owned(),
        called: "12.4".to_owned(),
        digest: None,
        plugin: plugin.map(str::to_owned),
        version: None,
    };
    for (plugin, command) in [
        (Some("jellyfin"), Some("lemonfiber plugin update jellyfin")),
        (None, None),
    ] {
        let refused = newer_data(&of(plugin), &of(plugin));
        let named = refused
            .remedies
            .first()
            .and_then(|one| one.detail.as_deref());
        assert_eq!(named, command);
    }
}

/// **A backup of one service whose data this version of it does not take is refused before
/// anything is unpacked**, whether it is listed or agreed to.
#[tokio::test]
async fn older_data_of_one_service_is_refused_before_the_yes_and_after_it() {
    let mut reader = of_sonarr("10.11.11", "0.0.1");
    if let Ok(manifest) = &mut reader.manifest {
        for release in &mut manifest.releases {
            release.plugin = Some("sonarr".to_owned());
        }
    }
    let reader = Arc::new(reader);
    let mut ctx = carried(&reader);
    ctx.settings.env_file = ctx.archives.as_ref().map(|one| one.paths.env_file());
    let made = ctx
        .archives
        .as_ref()
        .map(|one| std::fs::create_dir_all(one.paths.config_dir()));
    assert!(made.is_some_and(|made| made.is_ok()));
    let mut placed = crate::test_support::a_placed("sonarr", &[], None);
    placed.fields.data = Some(lemonfiber_manifest::container::Data {
        from: "12".to_owned(),
        asked: None,
    });
    let installed = crate::test_support::an_installed("sonarr", vec![placed]);
    crate::test_support::letting::recorded(&ctx, installed);

    for consent in [Consent::List, Consent::Standing] {
        let refused = run(&ctx, &Kept::At(archive()), false, &consent).await.err();

        assert_eq!(
            refused.as_ref().map(|why| why.code),
            Some(crate::error::codes::plugin::DATA_TOO_OLD),
            "{refused:?}"
        );
    }
    assert!(reader.extractions().is_empty(), "it unpacked it anyway");
}
