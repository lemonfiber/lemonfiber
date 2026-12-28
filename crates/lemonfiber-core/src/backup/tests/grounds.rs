//! Where a copy reads and a restore writes, of a stack this build carries and of one the
//! operator keeps in a directory of their own.

use std::path::{Path, PathBuf};

use super::paths;
use crate::backup::{destinations, plan, restored_areas, Grounds, Item, Scope};
use crate::config::paths::Paths;

const OWN: &str = "/srv/their-stack";

fn own() -> Grounds {
    Grounds::own(&paths(), Path::new(OWN))
}

fn of_sonarr() -> Scope {
    Scope::Service {
        name: "sonarr".to_owned(),
    }
}

/// Where each item of a copy of `scope` is read from and what it is stored as.
fn read(grounds: &Grounds, scope: &Scope) -> Vec<(PathBuf, String)> {
    plan(grounds, scope, &[])
        .items
        .into_iter()
        .map(|item| (item.source, item.archive_path))
        .collect()
}

#[test]
fn a_carried_stacks_services_are_copied_from_beneath_it_and_put_back_there() {
    let grounds = Grounds::carried(&paths());
    let services = PathBuf::from("/home/op/.local/share/lemonfiber/stack/config");

    assert_eq!(
        read(&grounds, &of_sonarr()),
        [(services.join("sonarr"), "services/sonarr".to_owned())]
    );
    assert_eq!(
        restored_areas(&grounds, &of_sonarr()),
        [("services/sonarr".to_owned(), services)]
    );
}

#[test]
fn an_operators_own_stack_is_copied_as_far_as_lemonfiber_writes_it_and_put_back_there() {
    let configuration = PathBuf::from("/home/op/.config/lemonfiber");
    let at = |part: &str| Path::new(OWN).join(part);

    assert_eq!(
        read(&own(), &Scope::WholeStack),
        [
            (configuration.clone(), "config".to_owned()),
            (at("config"), "services".to_owned()),
            (
                at("compose.generated.yml"),
                "stack/compose.generated.yml".to_owned()
            ),
            (at(".env"), "stack/.env".to_owned()),
            (at("mounts"), "stack/mounts".to_owned()),
        ]
    );
    assert_eq!(
        destinations(&own()),
        [
            ("services".to_owned(), at("config")),
            ("stack/compose.generated.yml".to_owned(), PathBuf::from(OWN)),
            ("stack/.env".to_owned(), PathBuf::from(OWN)),
            ("stack/mounts".to_owned(), PathBuf::from(OWN)),
            ("config".to_owned(), configuration),
        ]
    );
    assert_eq!(
        read(&own(), &of_sonarr()),
        [(at("config/sonarr"), "services/sonarr".to_owned())]
    );
}

#[test]
fn a_configuration_directory_holding_the_rest_is_copied_without_it() {
    let one = Paths::at(Path::new("/srv/lf"), Path::new("/srv/lf"));
    let left_out = |grounds: &Grounds| {
        plan(grounds, &Scope::WholeStack, &[])
            .items
            .first()
            .map(|item| item.left_out.clone())
            .unwrap_or_default()
    };

    let carried = left_out(&Grounds::carried(&one));
    for part in ["stack", "backups", "copying", "lifecycle.lock"] {
        assert!(carried.contains(&PathBuf::from(part)), "{part}");
    }
    let nested = Grounds::own(&one, Path::new("/srv/lf/mine"));
    assert!(left_out(&nested).contains(&PathBuf::from("mine")));
    let same = Grounds::own(&one, Path::new("/srv/lf"));
    assert!(!left_out(&same).contains(&PathBuf::new()));
}

/// A copy keeps what a scheduled service's runs left, and neither the lock of a run nor the
/// word of what holds it, which a restore would put back long after either ended.
#[test]
fn a_lock_a_run_holds_is_no_part_of_a_copy() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("backup-holds");
    let one = Paths::at(scratch.path(), &scratch.path().join("data"));
    let runs = one.config_dir().join("scheduled");
    let _ = std::fs::create_dir_all(&runs);
    for name in ["recyclarr.held", "recyclarr.json", "recyclarr.lock"] {
        let _ = std::fs::write(runs.join(name), "");
    }

    let whole = plan(&Grounds::carried(&one), &Scope::WholeStack, &[]);

    let left_out: Vec<PathBuf> = whole
        .items
        .iter()
        .flat_map(|item| &item.left_out)
        .filter(|path| path.starts_with("scheduled"))
        .cloned()
        .collect();
    assert_eq!(
        left_out,
        ["recyclarr.held", "recyclarr.lock"].map(|name| Path::new("scheduled").join(name))
    );
}

#[test]
fn what_is_missing_is_named_by_area_and_each_tree_of_a_setup_by_itself() {
    let kept = |grounds: &Grounds, scope: &Scope, held: &[&str]| {
        let whole = plan(grounds, scope, &[]);
        let items: Vec<Item> = whole
            .items
            .iter()
            .filter(|item| held.contains(&item.archive_path.as_str()))
            .cloned()
            .collect();
        let (left, missing) = whole.holding(items.clone(), &[]);
        assert_eq!(left.items, items);
        missing
    };

    assert_eq!(
        kept(
            &own(),
            &Scope::WholeStack,
            &["config", "stack/compose.generated.yml"]
        ),
        ["service configuration"]
    );
    assert_eq!(
        kept(&own(), &Scope::WholeStack, &["config", "services"]),
        [
            "materialised stack (compose.generated.yml)",
            "materialised stack (.env)",
            "materialised stack (mounts)"
        ]
    );
    let setup = Scope::existing("media", &["/srv/one".to_owned(), "/srv/two".to_owned()]);
    assert_eq!(kept(&own(), &setup, &["existing/0"]), ["/srv/two"]);
}
