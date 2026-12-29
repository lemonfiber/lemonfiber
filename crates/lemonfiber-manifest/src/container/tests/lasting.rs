use std::collections::BTreeMap;

use super::{plain, wrong, NONE};
use crate::container::{Container, Mount, Rehearsal, Shape, Value};

/// An environment holding nothing.
static EMPTY: BTreeMap<String, Value> = BTreeMap::new();

/// A guard whose image reads its last rules at `path`.
fn reading(path: &str) -> Container<'_> {
    Container {
        takes_data: false,
        shape: Some(Shape::EgressGuard),
        last_rules: Some(path),
        ..plain(&EMPTY)
    }
}

#[test]
fn an_egress_guard_names_the_file_it_reads_its_last_rules_from() {
    assert!(wrong(&reading("/iptables/post-rules.txt")).is_empty());
}

#[test]
fn no_other_service_names_one() {
    for shape in [None, Some(Shape::Render)] {
        let said = wrong(&Container {
            shape,
            ..reading("/iptables/post-rules.txt")
        });
        assert_eq!(
            said,
            ["service jellyfin.last_rules: is only for a service whose shape is egress-guard"]
        );
    }
}

#[test]
fn it_is_one_plain_absolute_path_nothing_is_mounted_over_or_beneath() {
    let mounts = [Mount {
        from: "extra".to_owned(),
        to: "/etc/extra".to_owned(),
        ro: true,
    }];
    let scratch = ["/run/scratch".to_owned()];
    for path in [
        "rules.txt",
        "/",
        "/iptables/../rules",
        "/data/rules",
        "/data",
        "/config",
        "/config/rules",
        "/lemonfiber",
        "/lemonfiber/fence",
        "/etc/extra",
        "/etc/extra/rules",
        "/etc",
        "/run/scratch/rules",
        "/run",
    ] {
        let said = wrong(&Container {
            mounts: &mounts,
            tmpfs: &scratch,
            ..reading(path)
        });
        assert!(
            matches!(said.as_slice(), [one] if one.starts_with("service jellyfin.last_rules: ")),
            "{path}: {said:?}"
        );
    }
}

#[test]
fn it_is_apart_from_where_a_rehearsals_configuration_lands() {
    let rehearsal = Rehearsal {
        service: "jellyfin-rehearsal".to_owned(),
        at: "/rehearsal".to_owned(),
    };
    let said = wrong(&Container {
        rehearsal: Some(&rehearsal),
        ..reading("/rehearsal/rules")
    });

    assert!(
        said.contains(
            &"service jellyfin.last_rules: /rehearsal/rules shares a path with /rehearsal, which \
              lemonfiber mounts there"
                .to_owned()
        ),
        "{said:?}"
    );
}

#[test]
fn nothing_lands_where_the_program_that_waits_is_mounted() {
    let mounts = [Mount {
        from: "own".to_owned(),
        to: "/lemonfiber/fence".to_owned(),
        ro: true,
    }];
    for unplain in ["//lemonfiber", "/./lemonfiber/fence", "/lemonfiber/", "/"] {
        let scratch = [unplain.to_owned()];
        let said = wrong(&Container {
            tmpfs: &scratch,
            ..plain(&NONE)
        });
        assert!(
            matches!(said.as_slice(), [one] if one.contains("is not one plain absolute path")),
            "{unplain}: {said:?}"
        );
    }
    let scratch = ["/lemonfiber".to_owned()];
    let said = wrong(&Container {
        mounts: &mounts,
        tmpfs: &scratch,
        config_path: Some("/lemonfiber/own"),
        ..plain(&NONE)
    });

    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said
        .iter()
        .all(|one| one.ends_with("is where lemonfiber mounts its own program")));
}
