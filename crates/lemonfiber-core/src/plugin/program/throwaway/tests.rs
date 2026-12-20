use std::path::Path;

use lemonfiber_fixtures::scratch::Scratch;

use super::{digest, keep, swept, unlinked, Starting, Throwaway, MOST_BYTES, MOST_FILES};

const SERVICE: &str = "recyclarr";

fn put(root: &Path, relative: &str, text: &[u8]) {
    let at = root.join(relative);
    if let Some(parent) = at.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(at, text);
}

fn of(root: &Path) -> Option<Starting<'_>> {
    [Starting {
        root,
        service: SERVICE,
    }]
    .into_iter()
    .next()
}

#[test]
fn a_copy_holds_every_starting_file_and_goes_when_dropped() {
    let source = Scratch::new("throwaway-copied");
    put(&source, "config/recyclarr/recyclarr.yml", b"sonarr: {}\n");
    put(&source, "config/recyclarr/includes/a.yml", b"a\n");
    put(
        &source,
        "config/other/elsewhere.yml",
        b"not this service's\n",
    );
    let copy = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    let made = copy.as_ref().ok().map(|copy| copy.path().to_path_buf());
    let read = |relative: &str| {
        made.as_ref()
            .and_then(|at| std::fs::read(at.join(relative)).ok())
    };
    assert_eq!(read("recyclarr.yml"), Some(b"sonarr: {}\n".to_vec()));
    assert_eq!(read("includes/a.yml"), Some(b"a\n".to_vec()));
    assert_eq!(read("elsewhere.yml"), None);
    drop(copy);
    assert!(made.is_some_and(|at| !at.exists()));
}

#[cfg(unix)]
#[test]
fn a_copy_is_open_to_whoever_the_run_is_and_its_parent_to_nobody_else() {
    use std::os::unix::fs::PermissionsExt as _;
    let source = Scratch::new("throwaway-modes");
    put(&source, "config/recyclarr/recyclarr.yml", b"x");
    let copy = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    let mode = |at: &Path| {
        std::fs::metadata(at)
            .map(|meta| meta.permissions().mode() & 0o777)
            .unwrap_or_default()
    };
    let modes = copy.as_ref().ok().map(|copy| {
        (
            mode(copy.path()),
            mode(&copy.path().join("recyclarr.yml")),
            copy.path().parent().map(mode),
        )
    });
    assert_eq!(modes, Some((0o777, 0o666, Some(0o700))));
}

#[test]
fn a_service_shipping_nothing_is_run_with_an_empty_directory() {
    let source = Scratch::new("throwaway-none");
    let copy = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    let empty = copy
        .as_ref()
        .ok()
        .and_then(|copy| std::fs::read_dir(copy.path()).ok())
        .map(Iterator::count);
    assert_eq!(empty, Some(0));
    assert_eq!(digest(of(&source)), digest(None));
}

#[cfg(unix)]
#[test]
fn a_link_anywhere_from_the_source_down_is_refused_rather_than_followed() {
    use std::os::unix::fs::symlink;
    let elsewhere = Scratch::new("throwaway-elsewhere");
    put(&elsewhere, "recyclarr/secret.txt", b"host file\n");
    put(&elsewhere, "secret.txt", b"host file\n");

    let linked_start = Scratch::new("throwaway-linked-start");
    let _ = std::fs::create_dir_all(linked_start.join("config"));
    let _ = symlink(
        elsewhere.join("recyclarr"),
        linked_start.join("config/recyclarr"),
    );

    let linked_ancestor = Scratch::new("throwaway-linked-ancestor");
    let _ = symlink(elsewhere.path(), linked_ancestor.join("config"));

    let linked_file = Scratch::new("throwaway-linked-file");
    put(&linked_file, "config/recyclarr/recyclarr.yml", b"x");
    let _ = symlink(
        elsewhere.join("secret.txt"),
        linked_file.join("config/recyclarr/secret.txt"),
    );

    let linked_below = Scratch::new("throwaway-linked-below");
    put(&linked_below, "config/recyclarr/recyclarr.yml", b"x");
    let _ = symlink(
        elsewhere.path(),
        linked_below.join("config/recyclarr/below"),
    );

    for source in [&linked_start, &linked_ancestor, &linked_file, &linked_below] {
        let refused = Throwaway::of(of(source), &lemonfiber_fixtures::ports::Chance::cycling());
        assert!(
            refused
                .as_ref()
                .is_err_and(|why| why.contains("is a link or a device")),
            "{}: {refused:?}",
            source.display()
        );
        assert!(digest(of(source)).is_err(), "{}", source.display());
    }
}

#[cfg(unix)]
#[test]
fn a_file_is_read_through_no_link_at_its_name_and_only_from_beneath_its_directory() {
    let source = Scratch::new("throwaway-read");
    put(&source, "config/recyclarr/recyclarr.yml", b"x");
    let inside = source.join("config/recyclarr");
    let _ = std::os::unix::fs::symlink(inside.join("recyclarr.yml"), inside.join("named.yml"));
    let inside = std::fs::canonicalize(&inside).unwrap_or_default();
    assert_eq!(
        super::read(
            &inside.join("recyclarr.yml"),
            &inside,
            "recyclarr.yml",
            8,
            &super::STARTING
        ),
        Ok(b"x".to_vec())
    );
    assert!(super::read(
        &inside.join("named.yml"),
        &inside,
        "named.yml",
        8,
        &super::STARTING
    )
    .is_err());
    let elsewhere = Scratch::new("throwaway-read-elsewhere");
    let elsewhere = std::fs::canonicalize(elsewhere.path()).unwrap_or_default();
    assert!(super::read(
        &inside.join("recyclarr.yml"),
        &elsewhere,
        "recyclarr.yml",
        8,
        &super::STARTING
    )
    .is_err());
}

#[cfg(unix)]
#[test]
fn a_step_that_cannot_be_looked_at_is_refused_rather_than_taken_as_absent() {
    use std::os::unix::fs::PermissionsExt as _;
    let source = Scratch::new("throwaway-unlooked");
    put(&source, "config/recyclarr/recyclarr.yml", b"x");
    let config = source.join("config");
    let _ = std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o000));
    let looked = std::fs::symlink_metadata(config.join(SERVICE)).is_ok();
    let said = digest(of(&source));
    let _ = std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o755));
    if !looked {
        assert!(
            said.as_ref()
                .is_err_and(|why| why.contains("could not be read")),
            "{said:?}"
        );
    }
}

#[test]
fn starting_files_past_the_bounds_are_refused() {
    let many = Scratch::new("throwaway-many");
    for index in 0..=MOST_FILES {
        put(&many, &format!("config/recyclarr/{index}.yml"), b"x");
    }
    let refused = Throwaway::of(of(&many), &lemonfiber_fixtures::ports::Chance::cycling());
    assert!(refused
        .is_err_and(|why| why.contains("service recyclarr") && why.contains("pass 64 files")));

    let exactly = Scratch::new("throwaway-exactly");
    for index in 0..MOST_FILES {
        put(&exactly, &format!("config/recyclarr/{index}.yml"), b"x");
    }
    assert!(Throwaway::of(of(&exactly), &lemonfiber_fixtures::ports::Chance::cycling()).is_ok());

    let heavy = Scratch::new("throwaway-heavy");
    let half = usize::try_from(MOST_BYTES / 2).unwrap_or_default();
    put(&heavy, "config/recyclarr/a.bin", &vec![0; half]);
    put(&heavy, "config/recyclarr/b.bin", &vec![0; half + 1]);
    assert!(
        Throwaway::of(of(&heavy), &lemonfiber_fixtures::ports::Chance::cycling())
            .is_err_and(|why| why.contains("service recyclarr") && why.contains("bytes"))
    );

    let full = Scratch::new("throwaway-full");
    put(&full, "config/recyclarr/a.bin", &vec![0; half]);
    put(&full, "config/recyclarr/b.bin", &vec![0; half]);
    assert!(Throwaway::of(of(&full), &lemonfiber_fixtures::ports::Chance::cycling()).is_ok());
}

#[test]
fn the_digest_moves_with_any_starting_file_and_with_nothing_else() {
    let source = Scratch::new("throwaway-digest");
    put(&source, "config/recyclarr/recyclarr.yml", b"one\n");
    put(&source, "config/other/x.yml", b"x\n");
    let before = digest(of(&source));
    put(&source, "config/other/x.yml", b"y\n");
    assert_eq!(digest(of(&source)), before);
    put(&source, "config/recyclarr/recyclarr.yml", b"two\n");
    assert_ne!(digest(of(&source)), before);
    assert!(before.is_ok_and(|said| said.starts_with("sha256:") && said.len() == 71));
}

#[test]
fn a_copy_an_earlier_run_left_is_swept_and_nothing_else_is() {
    let temp = Scratch::new("throwaway-swept");
    for name in [
        "lemonfiber-proof-1-0",
        "lemonfiber-proof-2-0",
        "somebody-elses",
    ] {
        let _ = std::fs::create_dir_all(temp.join(name).join("configuration"));
    }
    let _ = std::fs::write(temp.join("lemonfiber-proof-file"), "x");
    let later = std::time::SystemTime::now()
        + crate::ports::program::LEFT_BEHIND
        + std::time::Duration::from_secs(1);
    swept(&temp, std::time::SystemTime::now());
    assert!(
        temp.join("lemonfiber-proof-1-0").exists(),
        "a copy a run may still be using stays"
    );
    swept(&temp, later);
    assert!(!temp.join("lemonfiber-proof-1-0").exists());
    assert!(!temp.join("lemonfiber-proof-2-0").exists());
    assert!(temp.join("somebody-elses").exists());
    assert!(temp.join("lemonfiber-proof-file").exists());
    swept(&temp.join("absent"), later);
}

#[test]
fn a_copy_that_cannot_be_made_where_it_goes_is_refused_naming_where() {
    let source = Scratch::new("throwaway-unmade");
    put(&source, "config/recyclarr/recyclarr.yml", b"x");
    let temp = Scratch::new("throwaway-unmade-temp");
    let _ = std::fs::write(temp.join("file"), "a file where a directory goes");
    let refused = Throwaway::beneath(
        &temp.join("file"),
        of(&source),
        &lemonfiber_fixtures::ports::Chance::cycling(),
    );
    assert!(
        refused
            .as_ref()
            .is_err_and(|why| why.contains("could not be made at")),
        "{refused:?}"
    );
    assert!(keep(
        Starting {
            root: &source,
            service: SERVICE,
        },
        &temp.join("file")
    )
    .is_err_and(|why| why.contains("could not be made at")));
}

#[cfg(unix)]
#[test]
fn starting_files_that_are_a_link_are_never_kept() {
    let elsewhere = Scratch::new("throwaway-keep-elsewhere");
    let source = Scratch::new("throwaway-keep-linked");
    let _ = std::fs::create_dir_all(source.join("config"));
    let _ = std::os::unix::fs::symlink(elsewhere.path(), source.join("config/recyclarr"));
    let into = Scratch::new("throwaway-keep-into");
    assert!(keep(
        Starting {
            root: &source,
            service: SERVICE,
        },
        &into
    )
    .is_err_and(|why| why.contains("is a link")));
}

#[cfg(unix)]
#[test]
fn a_directory_or_file_that_cannot_be_read_is_refused_rather_than_skipped() {
    use std::os::unix::fs::PermissionsExt as _;
    let closed = |at: &Path, mode: u32| {
        let _ = std::fs::set_permissions(at, std::fs::Permissions::from_mode(mode));
    };
    let unlistable = Scratch::new("throwaway-unlistable");
    put(&unlistable, "config/recyclarr/inner/a.yml", b"x");
    let inner = unlistable.join("config/recyclarr/inner");
    closed(&inner, 0o000);
    let listable = std::fs::read_dir(&inner).is_ok();
    let said = digest(of(&unlistable));
    closed(&inner, 0o755);
    if !listable {
        assert!(said.is_err_and(|why| why.contains("could not be read")));
    }

    let unreadable = Scratch::new("throwaway-unreadable");
    put(&unreadable, "config/recyclarr/a.yml", b"x");
    let file = unreadable.join("config/recyclarr/a.yml");
    closed(&file, 0o000);
    let readable = std::fs::read(&file).is_ok();
    let said = digest(of(&unreadable));
    closed(&file, 0o644);
    if !readable {
        assert!(said.is_err_and(|why| why.contains("could not be read")));
    }
}

#[test]
fn a_file_made_readable_is_open_to_the_service_and_one_not_there_is_refused() {
    let Ok(copy) = Throwaway::of(None, &lemonfiber_fixtures::ports::Chance::cycling()) else {
        return;
    };
    assert!(copy.hold("held.pem", "text").is_ok());

    assert_eq!(copy.readable("held.pem"), Ok(()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(
            std::fs::metadata(copy.path().join("held.pem"))
                .map(|file| file.permissions().mode() & 0o777)
                .ok(),
            Some(0o644)
        );
    }
    assert!(copy
        .readable("absent.pem")
        .is_err_and(|why| why.contains("absent.pem")));
}

#[test]
fn a_further_directory_beside_the_copy_is_open_to_the_service_and_goes_with_it() {
    let source = Scratch::new("throwaway-emptied");
    let Ok(copy) = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling())
    else {
        return;
    };
    let data = copy.emptied(Path::new("data"));
    let Ok(data) = data else {
        return;
    };
    assert!(data.is_dir());
    assert!(std::fs::read_dir(&data).is_ok_and(|mut entries| entries.next().is_none()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(
            std::fs::metadata(&data)
                .map(|kind| kind.permissions().mode() & 0o777)
                .ok(),
            Some(0o777)
        );
    }
    assert!(
        copy.emptied(Path::new("data")).is_err(),
        "a name is made once"
    );
    drop(copy);
    assert!(!data.exists());
}

#[test]
fn what_ran_with_the_copy_left_in_it_is_read_back_from_a_file_beneath_it_alone() {
    let source = Scratch::new("throwaway-wrote");
    let Ok(copy) = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling())
    else {
        return;
    };
    let _ = std::fs::create_dir_all(copy.path().join("deep"));
    let _ = std::fs::write(copy.path().join("deep/config.xml"), "<ApiKey>k</ApiKey>");
    assert_eq!(
        copy.wrote(Path::new("deep/config.xml")),
        Ok(Some(b"<ApiKey>k</ApiKey>".to_vec()))
    );
    assert_eq!(copy.wrote(Path::new("absent.xml")), Ok(None));
    assert_eq!(copy.wrote(Path::new("missing/absent.xml")), Ok(None));
    for outside in ["../escape", "/etc/passwd", "", "deep/../../x"] {
        assert!(copy.wrote(Path::new(outside)).is_err(), "{outside}");
    }
    let _ = std::fs::write(
        copy.path().join("big"),
        vec![b'x'; usize::try_from(MOST_BYTES).unwrap_or(0) + 1],
    );
    assert!(copy.wrote(Path::new("big")).is_err());
    let unnameable = "n".repeat(300);
    assert!(copy
        .wrote(Path::new(&unnameable))
        .is_err_and(|why| why.contains("could not be read")));
    let _ = std::fs::create_dir_all(copy.path().join("adir"));
    assert!(copy
        .wrote(Path::new("adir"))
        .is_err_and(|why| why.contains("is a link or a device")));
}

#[cfg(unix)]
#[test]
fn what_ran_with_the_copy_is_never_read_back_through_a_link_it_made() {
    use std::os::unix::fs::symlink;
    let elsewhere = Scratch::new("throwaway-wrote-elsewhere");
    put(&elsewhere, "host.xml", b"host secret");
    let source = Scratch::new("throwaway-wrote-linked");
    let Ok(copy) = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling())
    else {
        return;
    };
    let _ = symlink(elsewhere.join("host.xml"), copy.path().join("named.xml"));
    let _ = symlink(elsewhere.path(), copy.path().join("dir"));
    assert!(copy
        .wrote(Path::new("named.xml"))
        .is_err_and(|why| why.contains("is a link or a device")));
    assert!(copy
        .wrote(Path::new("dir/host.xml"))
        .is_err_and(|why| why.contains("is a link or a device")));
}

#[cfg(unix)]
#[test]
fn a_file_held_beside_the_starting_files_is_its_owners_alone_and_replaces_a_link() {
    use std::os::unix::fs::PermissionsExt as _;
    let source = Scratch::new("throwaway-held");
    let Ok(copy) = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling())
    else {
        return;
    };
    let mode = |at: &Path| {
        std::fs::symlink_metadata(at)
            .map(|kind| kind.permissions().mode() & 0o777)
            .ok()
    };
    let elsewhere = Scratch::new("throwaway-held-elsewhere");
    let target = elsewhere.join("target");
    let _ = std::fs::write(&target, "untouched");
    let _ = std::os::unix::fs::symlink(&target, copy.path().join("lemonfiber.key"));
    assert_eq!(copy.hold("lemonfiber.key", "k3y"), Ok(()));
    assert_eq!(copy.hold("lemonfiber.key", "k3y-again"), Ok(()));
    let held = copy.path().join("lemonfiber.key");
    assert_eq!(
        std::fs::read_to_string(&held).ok().as_deref(),
        Some("k3y-again")
    );
    assert_eq!(mode(&held), Some(0o600));
    assert_eq!(
        std::fs::read_to_string(&target).ok().as_deref(),
        Some("untouched")
    );
    assert_eq!(copy.path().parent().and_then(mode), Some(0o700));
    let owner = std::fs::metadata(copy.path()).ok().map(|made| {
        use std::os::unix::fs::MetadataExt as _;
        (made.uid(), made.gid())
    });
    assert_eq!(copy.owner(), owner);
    assert!(copy
        .hold("absent/lemonfiber.key", "k3y")
        .is_err_and(|why| why.contains("could not be made at")));
}

#[test]
fn a_secret_named_in_two_starting_files_is_minted_once_for_the_copy() {
    let source = Scratch::new("throwaway-minted-once");
    put(
        &source,
        lemonfiber_bundle::MANIFEST,
        crate::plugin::program::tests::declaring_a_key().as_bytes(),
    );
    put(
        &source,
        "config/recyclarr/a.yml",
        b"key: {{secret:api-key}}\n",
    );
    put(
        &source,
        "config/recyclarr/b.yml",
        b"key: {{secret:api-key}}\n",
    );
    let copy = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    let minted = copy
        .as_ref()
        .ok()
        .and_then(|copy| {
            copy.written()
                .find(|(secret, _)| *secret == "api-key")
                .map(|(_, value)| value)
        })
        .map(str::to_owned)
        .unwrap_or_default();
    let read = |relative: &str| {
        copy.as_ref()
            .ok()
            .and_then(|copy| std::fs::read_to_string(copy.path().join(relative)).ok())
    };
    assert_eq!(minted.len(), 32, "{minted:?}");
    assert_eq!(read("a.yml"), Some(format!("key: {minted}\n")));
    assert_eq!(read("b.yml"), Some(format!("key: {minted}\n")));
}

#[test]
fn a_secret_declared_a_password_is_minted_as_one_for_the_copy() {
    let source = Scratch::new("throwaway-minted-password");
    put(
        &source,
        lemonfiber_bundle::MANIFEST,
        crate::plugin::program::tests::declaring_a_password().as_bytes(),
    );
    put(
        &source,
        "config/recyclarr/a.yml",
        b"key: {{secret:admin-password}}\n",
    );
    let copy = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    let made = copy
        .as_ref()
        .ok()
        .and_then(|copy| std::fs::read_to_string(copy.path().join("a.yml")).ok())
        .unwrap_or_default();
    let made = made.trim_start_matches("key: ").trim_end();
    assert_eq!(made.len(), 32);
    assert!(made.bytes().any(|one| one.is_ascii_uppercase()));
    assert!(made.bytes().any(|one| b"-_.~".contains(&one)));
}

#[test]
fn a_copy_naming_a_secret_is_refused_where_the_machine_supplies_no_random_bytes() {
    let source = Scratch::new("throwaway-unminted");
    put(
        &source,
        lemonfiber_bundle::MANIFEST,
        crate::plugin::program::tests::declaring_a_key().as_bytes(),
    );
    put(
        &source,
        "config/recyclarr/a.yml",
        b"key: {{secret:api-key}}\n",
    );
    let refused = Throwaway::of(
        of(&source),
        &lemonfiber_fixtures::ports::Chance::exactly(None),
    );
    assert!(refused
        .as_ref()
        .is_err_and(|why| why.contains("whose secret nothing holds")));
}

#[test]
fn a_secret_declared_neither_minted_nor_stood_in_is_written_empty_and_a_stand_in_as_itself() {
    let source = Scratch::new("throwaway-unsourced");
    put(
        &source,
        lemonfiber_bundle::MANIFEST,
        (crate::plugin::program::tests::RUNNING.to_owned()
            + "\n[[secret]]\nid  = \"account\"\nof  = \"qualitysync\"\nwhy = \"Its account\"\n\
               \n[[secret]]\nid            = \"region\"\nof            = \"qualitysync\"\n\
               why           = \"Its region\"\nrecorded_with = \"192.0.2.1\"\n\
               \n[[secret]]\nid            = \"token\"\nof            = \"qualitysync\"\n\
               why           = \"Its token\"\nrecorded_with = \"minted\"\n")
            .as_bytes(),
    );
    put(
        &source,
        "config/recyclarr/a.yml",
        b"account: {{secret:account}}\nregion: {{secret:region}}\ntoken: {{secret:token}}\n",
    );
    let copy = Throwaway::of(
        of(&source),
        &lemonfiber_fixtures::ports::Chance::exactly(Some(vec![7; 32])),
    );
    let read = copy
        .as_ref()
        .ok()
        .and_then(|copy| std::fs::read_to_string(copy.path().join("a.yml")).ok());
    let token = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [7_u8; 32]);
    assert_eq!(
        read,
        Some(format!("account: \nregion: 192.0.2.1\ntoken: {token}\n"))
    );
    let made: Vec<String> = copy
        .as_ref()
        .map(|copy| copy.made().map(str::to_owned).collect())
        .unwrap_or_default();
    assert_eq!(made, vec![token]);
}

#[test]
fn a_directory_a_container_is_handed_is_reached_through_no_link() {
    let scratch = Scratch::new("handed");
    let plain = scratch.path().join("plain");
    let _ = std::fs::create_dir_all(&plain);
    let file = plain.join("authority.pem");
    let _ = std::fs::write(&file, "held");
    assert_eq!(
        unlinked([
            plain.as_path(),
            file.as_path(),
            &scratch.path().join("absent"),
            &scratch.path().join("absent").join("beneath"),
        ]),
        Ok(())
    );

    let outside = unlinked([Path::new("/")]).err().unwrap_or_default();
    assert!(outside.contains("does not lie where"), "{outside}");

    let long = scratch.path().join("x".repeat(300));
    for unread in [long.clone(), long.join("authority.pem")] {
        let unlooked = unlinked([unread.as_path()]).err().unwrap_or_default();
        assert!(unlooked.contains("could not be looked at"), "{unlooked}");
    }
}

#[cfg(unix)]
#[test]
fn a_link_on_the_way_to_a_directory_a_container_is_handed_starts_nothing() {
    let scratch = Scratch::new("handed-linked");
    let aside = scratch.path().join("aside");
    let _ = std::fs::create_dir_all(aside.join("inside"));
    let _ = std::os::unix::fs::symlink(&aside, scratch.path().join("linked"));
    let said = unlinked([scratch.path().join("linked").join("inside").as_path()])
        .err()
        .unwrap_or_default();
    assert!(
        said.contains("is a link or a device, so no container"),
        "{said}"
    );
    let _ = std::os::unix::fs::symlink(aside.join("inside"), scratch.path().join("last"));
    let last = unlinked([scratch.path().join("last").as_path()])
        .err()
        .unwrap_or_default();
    assert!(
        last.contains("is a link or a device, so no container"),
        "{last}"
    );
}

#[test]
fn files_laid_over_a_copy_replace_a_starting_file_and_never_a_directory() {
    let source = Scratch::new("throwaway-laid");
    put(&source, "config/recyclarr/recyclarr.yml", b"shipped\n");
    put(&source, "config/recyclarr/includes/a.yml", b"a\n");
    let made = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    let Ok(copy) = made else {
        unreachable!("the copy is made: {made:?}");
    };

    let laid = copy.laid(&[
        ("recyclarr.yml".to_owned(), b"as a run leaves it\n".to_vec()),
        ("repos/guide.json".to_owned(), b"{}".to_vec()),
    ]);
    let over_a_directory = copy.laid(&[("includes".to_owned(), b"a file\n".to_vec())]);
    let beneath_a_file = copy.laid(&[("recyclarr.yml/beneath".to_owned(), b"a file\n".to_vec())]);

    assert_eq!(laid, Ok(()));
    assert!(
        beneath_a_file.is_err_and(|why| why.contains("recyclarr.yml/beneath")),
        "a file laid beneath a starting file is refused naming it"
    );
    let read = |relative: &str| std::fs::read(copy.path().join(relative)).ok();
    assert_eq!(
        read("recyclarr.yml"),
        Some(b"as a run leaves it\n".to_vec())
    );
    assert_eq!(read("repos/guide.json"), Some(b"{}".to_vec()));
    assert_eq!(read("includes/a.yml"), Some(b"a\n".to_vec()));
    assert!(
        over_a_directory
            .is_err_and(|why| why.contains("includes is not a file among the starting files")),
        "a directory standing where a file is laid is refused"
    );
}

/// What `copy` holds at `relative`.
fn held_at(copy: &Throwaway, relative: &str) -> Option<Vec<u8>> {
    std::fs::read(copy.path().join(relative)).ok()
}

/// `files`, each a path the copy is laid at to a file beneath the source.
fn recording(files: &[(&str, &str)]) -> std::collections::BTreeMap<String, String> {
    files
        .iter()
        .map(|(path, file)| ((*path).to_owned(), (*file).to_owned()))
        .collect()
}

#[test]
fn a_recorded_file_is_laid_beside_the_starting_files_as_it_is() {
    let source = Scratch::new("throwaway-recorded");
    put(&source, "config/recyclarr/recyclarr.yml", b"sonarr: {}\n");
    put(
        &source,
        "recording/Preferences.xml",
        b"<Preferences GdmEnabled=\"0\"/>\n",
    );
    let copy = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    assert!(copy.is_ok());
    let Ok(copy) = copy else { return };

    let laid = copy.recorded(
        &source,
        &recording(&[("Library/Plex/Preferences.xml", "recording/Preferences.xml")]),
    );

    assert_eq!(laid, Ok(()));
    assert_eq!(
        held_at(&copy, "Library/Plex/Preferences.xml"),
        Some(b"<Preferences GdmEnabled=\"0\"/>\n".to_vec())
    );
    assert_eq!(
        held_at(&copy, "recyclarr.yml"),
        Some(b"sonarr: {}\n".to_vec())
    );
}

#[test]
fn a_recorded_file_is_laid_over_no_starting_file() {
    let source = Scratch::new("throwaway-recorded-over");
    put(&source, "config/recyclarr/recyclarr.yml", b"sonarr: {}\n");
    put(&source, "config/recyclarr/includes/a.yml", b"a\n");
    put(&source, "recording/recyclarr.yml", b"radarr: {}\n");
    let copy = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    assert!(copy.is_ok());
    let Ok(copy) = copy else { return };
    for path in ["recyclarr.yml", "./recyclarr.yml", "includes"] {
        let laid = copy.recorded(&source, &recording(&[(path, "recording/recyclarr.yml")]));
        assert!(
            laid.as_ref()
                .is_err_and(|why| why.contains(path) && why.contains("is a starting file already")),
            "{path}: {laid:?}"
        );
    }
    assert_eq!(
        held_at(&copy, "recyclarr.yml"),
        Some(b"sonarr: {}\n".to_vec())
    );
}

#[test]
fn a_recorded_file_that_is_not_there_is_refused() {
    let source = Scratch::new("throwaway-recorded-absent");
    put(&source, "recording/here.xml", b"x");
    let copy = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    assert!(copy.is_ok());
    let Ok(copy) = copy else { return };
    for file in ["recording/absent.xml", "nowhere/absent.xml"] {
        let laid = copy.recorded(&source, &recording(&[("prefs.xml", file)]));
        assert!(
            laid.as_ref()
                .is_err_and(|why| why.contains(file) && why.contains("is not there")),
            "{file}: {laid:?}"
        );
    }
    assert_eq!(held_at(&copy, "prefs.xml"), None);
}

#[test]
fn a_recorded_file_from_outside_the_source_or_laid_outside_the_copy_is_refused() {
    let source = Scratch::new("throwaway-recorded-outside-paths");
    put(&source, "recording/prefs.xml", b"x");
    let copy = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    assert!(copy.is_ok());
    let Ok(copy) = copy else { return };
    for (path, file) in [
        ("../prefs.xml", "recording/prefs.xml"),
        ("/prefs.xml", "recording/prefs.xml"),
        ("prefs.xml", "../recording/prefs.xml"),
        ("", "recording/prefs.xml"),
    ] {
        let laid = copy.recorded(&source, &recording(&[(path, file)]));
        assert!(
            laid.as_ref()
                .is_err_and(|why| why.contains("is not a file beneath the plugin's source")),
            "{path} {file}: {laid:?}"
        );
    }
    assert_eq!(held_at(&copy, "prefs.xml"), None);
}

#[cfg(unix)]
#[test]
fn a_recorded_file_reached_through_a_link_or_not_a_file_is_refused() {
    let source = Scratch::new("throwaway-recorded-linked");
    let outside = Scratch::new("throwaway-recorded-outside");
    put(&outside, "secret.xml", b"not the plugin's");
    put(&outside, "dir/secret.xml", b"not the plugin's");
    let _ = std::fs::create_dir_all(source.join("recording"));
    let _ = std::os::unix::fs::symlink(
        outside.join("secret.xml"),
        source.join("recording/named.xml"),
    );
    let _ = std::os::unix::fs::symlink(outside.join("dir"), source.join("linked"));
    let _ = std::fs::create_dir_all(source.join("recording/a-directory"));
    let copy = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    assert!(copy.is_ok());
    let Ok(copy) = copy else { return };
    for file in [
        "recording/named.xml",
        "linked/secret.xml",
        "recording/a-directory",
    ] {
        let laid = copy.recorded(&source, &recording(&[("prefs.xml", file)]));
        assert!(
            laid.as_ref()
                .is_err_and(|why| why.contains("no recorded file may be either")),
            "{file}: {laid:?}"
        );
    }
    assert_eq!(held_at(&copy, "prefs.xml"), None);
}

#[test]
fn recorded_files_and_starting_files_together_stay_within_the_bounds() {
    let many = Scratch::new("throwaway-recorded-many");
    for index in 0..MOST_FILES {
        put(&many, &format!("config/recyclarr/{index}.yml"), b"x");
    }
    put(&many, "recording/one.xml", b"x");
    let copy = Throwaway::of(of(&many), &lemonfiber_fixtures::ports::Chance::cycling());
    assert!(copy.is_ok());
    let Ok(copy) = copy else { return };
    let laid = copy.recorded(&many, &recording(&[("one.xml", "recording/one.xml")]));
    assert!(
        laid.as_ref()
            .is_err_and(|why| why.contains("pass 64 files")),
        "{laid:?}"
    );

    let heavy = Scratch::new("throwaway-recorded-heavy");
    let half = usize::try_from(MOST_BYTES / 2).unwrap_or_default();
    put(&heavy, "config/recyclarr/a.bin", &vec![0; half]);
    put(&heavy, "recording/b.bin", &vec![0; half + 1]);
    put(&heavy, "recording/c.bin", &vec![0; half]);
    let copy = Throwaway::of(of(&heavy), &lemonfiber_fixtures::ports::Chance::cycling());
    assert!(copy.is_ok());
    let Ok(copy) = copy else { return };
    let laid = copy.recorded(&heavy, &recording(&[("b.bin", "recording/b.bin")]));
    assert!(
        laid.as_ref().is_err_and(|why| why.contains("bytes")),
        "{laid:?}"
    );
    assert_eq!(
        copy.recorded(&heavy, &recording(&[("c.bin", "recording/c.bin")])),
        Ok(())
    );
}

#[cfg(unix)]
#[test]
fn a_recorded_file_that_cannot_be_looked_at_is_refused_rather_than_taken_as_absent() {
    use std::os::unix::fs::PermissionsExt as _;
    let source = Scratch::new("throwaway-recorded-unlooked");
    put(&source, "recording/prefs.xml", b"x");
    let copy = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    assert!(copy.is_ok());
    let Ok(copy) = copy else { return };
    let recording_at = source.join("recording");
    let _ = std::fs::set_permissions(&recording_at, std::fs::Permissions::from_mode(0o000));
    let looked = std::fs::symlink_metadata(recording_at.join("prefs.xml")).is_ok();
    let laid = copy.recorded(&source, &recording(&[("prefs.xml", "recording/prefs.xml")]));
    let _ = std::fs::set_permissions(&recording_at, std::fs::Permissions::from_mode(0o755));
    if !looked {
        assert!(
            laid.as_ref()
                .is_err_and(|why| why.contains("the recorded file could not be read")),
            "{laid:?}"
        );
    }
}
