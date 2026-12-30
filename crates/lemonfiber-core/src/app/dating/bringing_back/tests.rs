use std::path::Path;

use lemonfiber_manifest::container::Data;

use super::super::noting;
use super::{noting_it, taken};
use crate::app::Ctx;
use crate::backup::{releases, Manifest, Release, Scope, SCHEMA};
use crate::config::paths::DATA_VERSIONS;
use crate::config::Settings;
use crate::error::codes::plugin::{DATA_TOO_OLD, DATA_UNDATED, UNRECORDED};
use crate::plugin::Installed;
use crate::test_support::{a_context, a_placed, an_installed, env_without_password, letting};

/// The archive every one of these is read from.
const ARCHIVE: &str = "/backups/komga.tar.gz";

/// A plugin at `tag`, whose service takes data from version 12 on.
fn comics(tag: &str) -> Installed {
    let mut placed = a_placed("komga", &[], Some(25600));
    tag.clone_into(&mut placed.tag);
    placed.fields.data = Some(Data {
        from: "12".to_owned(),
        asked: None,
    });
    an_installed("comics", vec![placed, a_placed("plain", &[], None)])
}

/// A machine of its own under `name`, which [`comics`] at 12.4 is installed on.
fn machine(name: &str) -> Ctx {
    let env = env_without_password(name);
    let ctx = a_context()
        .settings(Settings {
            env_file: Some(env.to_path_buf()),
            ..Settings::default()
        })
        .holding(env)
        .build();
    letting::recorded(&ctx, comics("12.4"));
    ctx
}

/// The release a backup notes of `service` as `called`.
fn release(service: &str, called: &str) -> Release {
    Release {
        service: service.to_owned(),
        called: called.to_owned(),
        digest: Some(format!("sha256:{called}")),
        plugin: Some("comics".to_owned()),
        version: Some("0.1.0".to_owned()),
    }
}

/// What a backup of `scope` that notes `releases` says of itself.
fn of(scope: Scope, releases: Vec<Release>) -> Manifest {
    Manifest {
        releases,
        schema: SCHEMA,
        product_version: "0.20.0".to_owned(),
        created_at: crate::instant::Instant::from_seconds(1_785_369_600),
        data_root: "/srv/media".to_owned(),
        scope,
        sensitive: false,
        members: Vec::new(),
    }
}

/// A backup of one service.
fn one(service: &str) -> Scope {
    Scope::Service {
        name: service.to_owned(),
    }
}

/// **Data older than the service takes is not put back alone**, said with both versions, where
/// it stays and what brings it back whole.
#[test]
fn data_older_than_the_service_takes_is_not_put_back_alone() {
    let ctx = machine("bringing-older");
    let backup = of(one("komga"), vec![release("komga", "10.11.11")]);

    let refused = taken(&ctx, Path::new(ARCHIVE), &backup).err();

    assert_eq!(refused.as_ref().map(|why| why.code), Some(DATA_TOO_OLD));
    let said = format!("{refused:?}");
    for part in [
        "10.11.11",
        "from 12 on",
        "Nothing was changed",
        "what was watched",
        "household's own files",
        ARCHIVE,
        "whole stack",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
}

/// **A backup that does not tell the version is not guessed at**, and says that the whole
/// stack can be restored.
#[test]
fn a_backup_that_does_not_tell_the_version_is_refused_for_that_service_alone() {
    let ctx = machine("bringing-undated");
    for noted in [Vec::new(), vec![release("komga", "latest")]] {
        let backup = of(one("komga"), noted);

        let refused = taken(&ctx, Path::new(ARCHIVE), &backup).err();

        assert_eq!(refused.as_ref().map(|why| why.code), Some(DATA_UNDATED));
        let said = format!("{refused:?}");
        assert!(said.contains("does not tell which version"), "{said}");
        assert!(said.contains("whole stack"), "{said}");
    }
}

/// Data the service takes goes back, and so does everything with what wrote it, and a service
/// that says nothing of its data.
#[test]
fn data_the_service_takes_and_a_whole_stack_go_back() {
    let ctx = machine("bringing-taken");
    for backup in [
        of(one("komga"), vec![release("komga", "12.4")]),
        of(one("komga"), vec![release("komga", "12")]),
        of(one("plain"), Vec::new()),
        of(one("absent"), Vec::new()),
        of(Scope::WholeStack, vec![release("komga", "10.11.11")]),
    ] {
        let came = taken(&ctx, Path::new(ARCHIVE), &backup);

        assert!(came.is_ok(), "{backup:?}: {came:?}");
    }
}

/// **The release the backup notes is written down as the data comes back**, and what was
/// written down is again once that is undone.
#[test]
fn the_release_of_what_comes_back_is_written_down_and_can_be_undone() {
    let ctx = machine("bringing-noted");
    let services = ["komga".to_owned()];
    assert!(noting::starting(&ctx, &[comics("12.4")], &services).is_ok());
    let called = || {
        noting::noted(&ctx)
            .ok()
            .and_then(|mut noted| noted.remove("komga"))
            .map(|one| one.called)
    };

    for (noted, comes_to) in [
        (vec![release("komga", "12.1")], Some("12.1".to_owned())),
        (Vec::new(), None),
    ] {
        let wrote = noting_it(&ctx, &of(one("komga"), noted));

        assert_eq!(called(), comes_to);
        let Ok(Some(wrote)) = wrote else {
            unreachable!("it wrote over what was there: {wrote:?}");
        };
        assert!(wrote.undone().is_ok());
        assert_eq!(called().as_deref(), Some("12.4"));
    }
    let whole = noting_it(&ctx, &of(Scope::WholeStack, Vec::new()));
    assert!(matches!(whole, Ok(None)), "{whole:?}");
}

/// **A backup notes the release that was last started on the data**, not the one installed
/// since, and none at all where that cannot be read.
#[test]
fn a_backup_notes_the_release_last_started_on_the_data() {
    let ctx = machine("bringing-held");
    let services = ["komga".to_owned()];
    assert!(noting::starting(&ctx, &[comics("12.1")], &services).is_ok());
    let called = |service: &str| {
        releases::held(&ctx)
            .into_iter()
            .find(|one| one.service == service)
            .map(|one| one.called)
    };

    assert_eq!(called("komga").as_deref(), Some("12.1"));
    assert!(called("plain").is_some());

    let at = crate::app::targets::beside_env(&ctx, DATA_VERSIONS);
    assert!(at.is_some_and(|at| std::fs::write(at, "not a record").is_ok()));
    assert!(releases::held(&ctx).is_empty());
}

/// **A record of plugins that cannot be read stops the restore of one service**, unless the
/// backup notes that the stack brought it.
#[test]
fn a_record_that_cannot_be_read_stops_all_but_what_the_stack_brought() {
    let ctx = machine("bringing-unread");
    let at = crate::app::plugins::kept_at(&ctx).unwrap_or_default();
    assert!(std::fs::write(at, "[[not a register").is_ok());
    let stacked = Release {
        plugin: None,
        version: None,
        ..release("komga", "12.4")
    };

    let refused = |releases| {
        taken(&ctx, Path::new(ARCHIVE), &of(one("komga"), releases))
            .err()
            .map(|problem| problem.code)
    };

    assert_eq!(refused(vec![release("komga", "12.4")]), Some(UNRECORDED));
    assert_eq!(refused(vec![stacked]), None);
    assert_eq!(refused(Vec::new()), Some(UNRECORDED));
}

/// Where nothing says where the environment is kept, nothing is written down and nothing fails.
#[test]
fn a_machine_that_keeps_nothing_writes_no_release_down() {
    let ctx = a_context().build();
    let wrote = noting_it(&ctx, &of(one("komga"), vec![release("komga", "12.1")]));
    assert!(matches!(wrote, Ok(None)), "{wrote:?}");
}
