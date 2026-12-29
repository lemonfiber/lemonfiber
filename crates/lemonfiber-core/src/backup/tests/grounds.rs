//! Where a copy reads and a restore writes, of a stack this build carries and of one the
//! operator keeps in a directory of their own.

use std::path::{Path, PathBuf};

use super::{paths, placed};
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
    let made = plan(grounds, scope, &[]);
    let services = made.services.into_iter().flat_map(|one| one.directories);
    made.items
        .into_iter()
        .chain(services)
        .map(|item| (item.source, item.archive_path))
        .collect()
}

#[test]
fn a_carried_stacks_services_are_copied_from_beneath_it_and_put_back_there() {
    let grounds = Grounds::carried(&paths());
    let stack = PathBuf::from("/home/op/.local/share/lemonfiber/stack");
    let (services, mounts) = (stack.join("config"), stack.join("mounts"));

    assert_eq!(
        read(&grounds, &of_sonarr()),
        [
            (services.join("sonarr"), "services/sonarr".to_owned()),
            (mounts.join("sonarr"), "mounts/sonarr".to_owned()),
        ]
    );
    assert_eq!(
        placed(restored_areas(&grounds, &of_sonarr())),
        [
            ("services/sonarr".to_owned(), services),
            ("mounts/sonarr".to_owned(), mounts),
        ]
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
            (at("mounts"), "mounts".to_owned()),
            (
                at("compose.generated.yml"),
                "stack/compose.generated.yml".to_owned()
            ),
            (at(".env"), "stack/.env".to_owned()),
        ]
    );
    assert_eq!(
        placed(destinations(&own())),
        [
            ("services".to_owned(), at("config")),
            ("mounts".to_owned(), at("mounts")),
            ("stack/compose.generated.yml".to_owned(), PathBuf::from(OWN)),
            ("stack/.env".to_owned(), PathBuf::from(OWN)),
            ("config".to_owned(), configuration),
        ]
    );
    assert_eq!(
        read(&own(), &of_sonarr()),
        [
            (at("config/sonarr"), "services/sonarr".to_owned()),
            (at("mounts/sonarr"), "mounts/sonarr".to_owned()),
        ]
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
    for part in ["stack", "backups", "copying", "lifecycle.lock", "run-locks"] {
        assert!(carried.contains(&PathBuf::from(part)), "{part}");
    }
    let nested = Grounds::own(&one, Path::new("/srv/lf/mine"));
    assert!(left_out(&nested).contains(&PathBuf::from("mine")));
    let same = Grounds::own(&one, Path::new("/srv/lf"));
    assert!(!left_out(&same).contains(&PathBuf::new()));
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
        let (left, missing) = whole.holding(items.clone(), Vec::new(), &[]);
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
            "materialised stack (.env)"
        ]
    );
    let setup = Scope::existing("media", &["/srv/one".to_owned(), "/srv/two".to_owned()]);
    assert_eq!(kept(&own(), &setup, &["existing/0"]), ["/srv/two"]);
}

#[test]
fn a_file_a_hold_is_taken_on_is_left_out_of_a_copy() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("grounds-held");
    let paths = Paths::rooted(&dir, &dir.join("data"));
    assert!(std::fs::create_dir_all(paths.config_dir()).is_ok());
    for file in ["keys.json", "keys.json.lock"] {
        assert!(std::fs::write(paths.config_dir().join(file), "").is_ok());
    }
    let left_out: Vec<PathBuf> = plan(&Grounds::carried(&paths), &Scope::WholeStack, &[])
        .items
        .into_iter()
        .filter(|item| item.source == paths.config_dir())
        .flat_map(|item| item.left_out)
        .collect();

    assert!(left_out.contains(&PathBuf::from("keys.json.lock")));
    assert!(!left_out.contains(&PathBuf::from("keys.json")));
}
