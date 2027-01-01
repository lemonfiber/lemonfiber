use lemonfiber_fixtures::scratch::Scratch;

use super::super::tests::asking::SERVED;
use super::{library, mountable, settled};
use crate::plugin::program::tests::placed;
use crate::plugin::program::{Starting, Throwaway};

#[test]
fn a_library_a_service_takes_holds_the_folder_the_cases_file_into_open_to_the_service() {
    let Ok(copy) = Throwaway::of(None, &lemonfiber_fixtures::ports::Chance::cycling()) else {
        return;
    };
    let Some(sonarr) = placed(SERVED) else {
        return;
    };
    let data = library(&sonarr, &copy).ok().flatten().unwrap_or_default();
    let folder = data.join(
        std::path::Path::new(lemonfiber_contract::capabilities::FOLDER)
            .strip_prefix(super::LIBRARY)
            .unwrap_or(std::path::Path::new("")),
    );

    assert_ne!(folder, data);
    assert!(folder.is_dir(), "{}", folder.display());
    assert!(std::fs::read_dir(&folder).is_ok_and(|mut entries| entries.next().is_none()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(
            std::fs::metadata(&folder)
                .map(|kind| kind.permissions().mode() & 0o777)
                .ok(),
            Some(0o777)
        );
    }
    assert!(library(&sonarr, &copy).is_err(), "a library is made once");
    let Some(bare) = placed(&SERVED.replace("takes_data  = true\n", "")) else {
        return;
    };
    assert_eq!(library(&bare, &copy), Ok(None));
}

#[test]
fn a_service_is_served_as_lemonfiber_runs_it_with_throwaway_files_and_its_port() {
    let source = Scratch::new("served-settled");
    let Ok(copy) = Throwaway::of(
        Some(Starting {
            root: &source,
            service: "sonarr",
        }),
        &lemonfiber_fixtures::ports::Chance::cycling(),
    ) else {
        return;
    };
    let Some(sonarr) = placed(SERVED) else {
        return;
    };
    let data = library(&sonarr, &copy).ok().flatten();
    let serve = settled(&sonarr, &copy, data.as_deref());
    assert_eq!(
        serve.image,
        "lscr.io/linuxserver/sonarr@sha256:dffc730adcb8b4f4342792fbb27fcad9c62fb8660523f2aeb082416980d7fe0c"
    );
    assert_eq!(
        serve.env,
        vec![
            "TZ=Europe/Amsterdam".to_owned(),
            "PUID=1000".to_owned(),
            "PGID=1000".to_owned()
        ]
    );
    assert_eq!(serve.user, None);
    assert_eq!(serve.listens, Some(8989));
    assert!(!serve.read_only);
    assert_eq!(
        serve
            .binds
            .iter()
            .map(|bound| (bound.source.clone(), bound.target.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (copy.path().to_path_buf(), "/config"),
            (data.clone().unwrap_or_default(), "/data"),
        ]
    );
    let confined = SERVED
        .replace(
            "user_mode   = \"puid-env\"",
            "user_mode   = \"uid\"\nposture     = \"confined\"\ntmpfs       = [\"/tmp\"]\nargs        = [\"serve\", \"--quiet\"]",
        )
        .replace("takes_data  = true\n", "");
    let Some(confined) = placed(&confined) else {
        return;
    };
    let serve = settled(&confined, &copy, None);
    assert_eq!(serve.user.as_deref(), Some("1000:1000"));
    assert!(serve.read_only);
    assert_eq!(serve.cap_add, Vec::<String>::new());
    assert_eq!(serve.tmpfs, vec!["/tmp".to_owned()]);
    assert_eq!(serve.binds.len(), 1);
    assert_eq!(serve.command, ["serve", "--quiet"]);
    let published = SERVED
        .replace("port        = 8989", "port        = 7878")
        .replace("listens     = 8989\n", "");
    let Some(published) = placed(&published) else {
        return;
    };
    let published = settled(&published, &copy, None);
    assert_eq!(published.listens, Some(7878));
    assert!(published.command.is_empty(), "{:?}", published.command);
}

#[test]
fn each_further_mount_is_served_from_an_empty_directory_of_its_own_as_install_mounts_it() {
    let Ok(copy) = Throwaway::of(None, &lemonfiber_fixtures::ports::Chance::cycling()) else {
        return;
    };
    let mounting = SERVED.replace(
        "replaces    = \"sonarr\"\n",
        "replaces    = \"sonarr\"\nconfig_ro   = true\n\n[[service.mount]]\nfrom = \"state\"\nto   = \"/state\"\n\n[[service.mount]]\nfrom = \"seed\"\nto   = \"/seed\"\nro   = true\n",
    );
    let Some(mounted) = placed(&mounting) else {
        unreachable!("the manifest reads");
    };

    assert_eq!(mountable(&mounted, &copy), Ok(()));
    let serve = settled(&mounted, &copy, None);
    let bound: Vec<(&str, bool)> = serve
        .binds
        .iter()
        .map(|bound| (bound.target.as_str(), bound.read_only))
        .collect();
    assert_eq!(
        bound,
        vec![("/config", true), ("/state", false), ("/seed", true)]
    );
    let further: Vec<_> = serve.binds.iter().skip(1).collect();
    assert!(further.iter().all(|bound| bound.source.is_dir()
        && bound.source != copy.path()
        && std::fs::read_dir(&bound.source).is_ok_and(|mut entries| entries.next().is_none())));
    assert_ne!(
        further.first().map(|bound| &bound.source),
        further.get(1).map(|bound| &bound.source)
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert!(further.iter().all(|bound| {
            std::fs::metadata(&bound.source)
                .is_ok_and(|kind| kind.permissions().mode() & 0o777 == 0o777)
        }));
    }
    assert!(mountable(&mounted, &copy).is_err(), "each is made once");
    let Some(bare) = placed(SERVED) else {
        unreachable!("the manifest reads");
    };
    assert_eq!(mountable(&bare, &copy), Ok(()));
}
