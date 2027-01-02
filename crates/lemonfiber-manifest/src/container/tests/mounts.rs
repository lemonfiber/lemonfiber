use super::super::{Mount, Rehearsal};
use super::{NONE, plain, wrong};

#[test]
fn a_mount_comes_from_inside_its_own_directory_and_lands_outside_the_data() {
    let none = NONE;
    let mounts = [
        Mount {
            from: "cache".to_owned(),
            to: "/cache".to_owned(),
            ro: false,
            spared: false,
        },
        Mount {
            from: "../etc".to_owned(),
            to: "/etc/x".to_owned(),
            ro: true,
            spared: false,
        },
        Mount {
            from: "/etc".to_owned(),
            to: "/data/x".to_owned(),
            ro: false,
            spared: false,
        },
        Mount {
            from: "again".to_owned(),
            to: "/cache".to_owned(),
            ro: false,
            spared: false,
        },
    ];
    let mut mounting = plain(&none);
    mounting.mounts = &mounts;
    let said = wrong(&mounting);
    assert_eq!(said.len(), 4, "{said:#?}");
    assert!(
        said.iter()
            .any(|line| line.contains("../etc is not a relative path"))
    );
    assert!(
        said.iter()
            .any(|line| line.contains("/data/x is inside the data mount"))
    );
    assert!(
        said.iter()
            .any(|line| line.contains("/cache is the target of another mount"))
    );
}

#[test]
fn no_mount_source_lies_inside_another() {
    let none = NONE;
    let mounts = [
        Mount {
            from: "cache".to_owned(),
            to: "/cache".to_owned(),
            ro: false,
            spared: false,
        },
        Mount {
            from: "cache/deep".to_owned(),
            to: "/deep".to_owned(),
            ro: false,
            spared: false,
        },
        Mount {
            from: "cachet".to_owned(),
            to: "/cachet".to_owned(),
            ro: false,
            spared: false,
        },
    ];
    let mut nested = plain(&none);
    nested.mounts = &mounts;
    let said = wrong(&nested);
    assert_eq!(
        said,
        ["service jellyfin.mount /deep: cache/deep lies inside cache, another of its sources"]
    );
}

#[test]
fn two_mounts_from_one_source_are_each_refused_naming_the_mount() {
    let none = NONE;
    let mounts = [
        Mount {
            from: "cache".to_owned(),
            to: "/cache".to_owned(),
            ro: false,
            spared: false,
        },
        Mount {
            from: "cache".to_owned(),
            to: "/again".to_owned(),
            ro: true,
            spared: false,
        },
        Mount {
            from: "logs".to_owned(),
            to: "/logs".to_owned(),
            ro: false,
            spared: false,
        },
    ];
    let mut doubled = plain(&none);
    doubled.mounts = &mounts;
    assert_eq!(
        wrong(&doubled),
        [
            "service jellyfin.mount /cache: cache is the source of another of its mounts",
            "service jellyfin.mount /again: cache is the source of another of its mounts",
        ]
    );
}

#[test]
fn the_data_mount_is_read_only_only_where_it_is_taken() {
    let none = NONE;
    let mut reading = plain(&none);
    reading.data_ro = true;
    assert_eq!(wrong(&reading), Vec::<String>::new());
    reading.takes_data = false;
    assert_eq!(
        wrong(&reading),
        ["service jellyfin.data_ro: takes the data mount read-only, and takes no data mount"]
    );
}

#[test]
fn a_rehearsal_lands_beside_the_configuration_an_adapter_shares() {
    let none = NONE;
    let rehearsing = |at: &str| Rehearsal {
        service: "jellyfin-rehearsal".to_owned(),
        at: at.to_owned(),
    };
    let beside = rehearsing("/rehearsal");
    let mut adapter = plain(&none);
    adapter.fronts = Some("jellyfin-upstream");
    adapter.rehearsal = Some(&beside);
    assert_eq!(
        wrong(&adapter),
        [
            "service jellyfin.rehearsal: configures a rehearsal beside the configuration it \
             shares, and shares none"
        ]
    );
    adapter.shares_config = Some("/upstream");
    assert_eq!(wrong(&adapter), Vec::<String>::new());
    for (to, said) in [
        ("/upstream", "/upstream is the target of another mount"),
        ("/config", "/config is the target of another mount"),
        ("/data/x", "/data/x is inside the data mount"),
    ] {
        let landing = rehearsing(to);
        let mut landed = adapter;
        landed.rehearsal = Some(&landing);
        assert_eq!(
            wrong(&landed),
            [format!("service jellyfin.rehearsal: {said}")]
        );
    }
}

#[test]
fn a_dashboards_pictures_land_apart_and_nothing_else_comes_from_where_they_are_kept() {
    let none = NONE;
    let mounts = ["pictures", "pictures/own", "pictures-owed", "picturesque"].map(|from| Mount {
        from: from.to_owned(),
        to: format!("/{from}"),
        ro: false,
        spared: false,
    });
    let kept = "is where lemonfiber keeps its pictures";
    let mut mounting = plain(&none);
    mounting.mounts = mounts.get(2..).unwrap_or_default();
    assert_eq!(wrong(&mounting), Vec::<String>::new());

    mounting.pictures = Some("/icons");
    let said = wrong(&mounting);
    assert!(
        matches!(said.as_slice(), [one] if one.contains("pictures-owed") && one.ends_with(kept)),
        "{said:#?}"
    );
    mounting.mounts = &mounts;
    assert_eq!(
        wrong(&mounting)
            .iter()
            .filter(|one| one.ends_with(kept))
            .count(),
        3
    );

    mounting.mounts = &[];
    mounting.pictures = Some("/config");
    assert_eq!(
        wrong(&mounting),
        ["service jellyfin.pictures: /config is the target of another mount"]
    );
}
