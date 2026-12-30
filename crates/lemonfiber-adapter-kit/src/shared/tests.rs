use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::{symlink, PermissionsExt as _};
use std::path::PathBuf;

use super::{listed, Listing, Shared, SharedName, Unshared, LARGEST};

/// A directory of its own, and one beside it the upstream would like written, both
/// removed when dropped.
struct Directories {
    shared: PathBuf,
    outside: PathBuf,
}

impl Directories {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("kit-shared-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let shared = root.join("shared");
        let outside = root.join("outside");
        let _ = std::fs::create_dir_all(&shared);
        let _ = std::fs::create_dir_all(&outside);
        Self { shared, outside }
    }

    fn outside(&self) -> String {
        std::fs::read_to_string(self.outside.join("target")).unwrap_or_default()
    }
}

impl Drop for Directories {
    fn drop(&mut self) {
        if let Some(root) = self.shared.parent() {
            let _ = std::fs::remove_dir_all(root);
        }
    }
}

fn named(name: &str) -> SharedName {
    SharedName::new(name).unwrap_or_else(|_| unreachable!("{name:?} is one file name"))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_is_written_whole_with_its_mode_and_read_back() {
    let directories = Directories::new("written");
    let shared = Shared::at(&directories.shared);

    assert_eq!(
        shared
            .write(&named("caddy.json"), b"{}".to_vec(), 0o600)
            .await,
        Ok(())
    );

    assert_eq!(
        shared.read(&named("caddy.json")).await,
        Ok(Some(b"{}".to_vec()))
    );
    let mode = std::fs::metadata(directories.shared.join("caddy.json"))
        .map(|held| held.permissions().mode() & 0o777)
        .unwrap_or_default();
    assert_eq!(mode, 0o600);
    assert_eq!(shared.read(&named("absent.json")).await, Ok(None));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mode_keeps_only_the_owners_write_and_everyones_read() {
    let directories = Directories::new("mode");
    let shared = Shared::at(&directories.shared);

    assert_eq!(
        shared.write(&named("open"), b"x".to_vec(), 0o777).await,
        Ok(())
    );

    let mode = std::fs::metadata(directories.shared.join("open"))
        .map(|held| held.permissions().mode() & 0o777)
        .unwrap_or_default();
    assert_eq!(mode, 0o644);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_planted_at_the_staging_name_is_removed_and_never_written_through() {
    let directories = Directories::new("staging");
    let _ = std::fs::write(directories.outside.join("target"), "theirs");
    let _ = symlink(
        directories.outside.join("target"),
        directories.shared.join(".caddy.json.writing"),
    );

    assert_eq!(
        Shared::at(&directories.shared)
            .write(&named("caddy.json"), b"ours".to_vec(), 0o600)
            .await,
        Ok(())
    );

    assert_eq!(directories.outside(), "theirs");
    assert_eq!(
        std::fs::read_to_string(directories.shared.join("caddy.json")).unwrap_or_default(),
        "ours"
    );
    assert!(std::fs::symlink_metadata(directories.shared.join(".caddy.json.writing")).is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_planted_at_the_target_is_replaced_and_never_written_through() {
    let directories = Directories::new("target");
    let _ = std::fs::write(directories.outside.join("target"), "theirs");
    let _ = symlink(
        directories.outside.join("target"),
        directories.shared.join("caddy.json"),
    );
    let shared = Shared::at(&directories.shared);

    assert_eq!(
        shared.read(&named("caddy.json")).await,
        Err(Unshared::Linked("caddy.json".to_owned()))
    );
    assert_eq!(
        shared
            .write(&named("caddy.json"), b"ours".to_vec(), 0o600)
            .await,
        Ok(())
    );

    assert_eq!(directories.outside(), "theirs");
    let held = std::fs::symlink_metadata(directories.shared.join("caddy.json"));
    assert!(held.is_ok_and(|held| held.file_type().is_file()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_in_place_of_the_directory_is_refused() {
    let directories = Directories::new("directory");
    let linked = directories.shared.with_file_name("linked");
    let _ = symlink(&directories.outside, &linked);
    let shared = Shared::at(&linked);

    assert!(matches!(
        shared
            .write(&named("caddy.json"), b"ours".to_vec(), 0o600)
            .await,
        Err(Unshared::Linked(_))
    ));
    assert!(matches!(
        shared.read(&named("caddy.json")).await,
        Err(Unshared::Linked(_))
    ));
    assert!(std::fs::read_dir(&directories.outside).is_ok_and(|mut held| held.next().is_none()));
}

#[test]
fn a_name_that_is_not_one_path_component_is_never_built() {
    for name in [
        "",
        ".",
        "..",
        "../x",
        "../outside/target",
        "a/b",
        "/etc/passwd",
        "a\0b",
        ".caddy.json.writing",
    ] {
        assert_eq!(SharedName::new(name), Err(Unshared::Named(name.to_owned())));
    }
    assert_eq!(named("caddy.json").as_str(), "caddy.json");
    assert!(SharedName::new(&"a".repeat(255)).is_ok());
    let long = "a".repeat(256);
    assert_eq!(SharedName::new(&long), Err(Unshared::Named(long.clone())));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_hardlinked_in_from_elsewhere_is_never_read_and_a_write_replaces_its_name() {
    let directories = Directories::new("hardlinked");
    let _ = std::fs::write(directories.outside.join("target"), "theirs");
    let _ = std::fs::hard_link(
        directories.outside.join("target"),
        directories.shared.join("caddy.json"),
    );
    let shared = Shared::at(&directories.shared);

    assert_eq!(
        shared.read(&named("caddy.json")).await,
        Err(Unshared::Linked("caddy.json".to_owned()))
    );
    assert_eq!(
        shared
            .write(&named("caddy.json"), b"ours".to_vec(), 0o600)
            .await,
        Ok(())
    );

    assert_eq!(directories.outside(), "theirs");
    assert_eq!(
        shared.read(&named("caddy.json")).await,
        Ok(Some(b"ours".to_vec()))
    );
    let names = std::fs::metadata(directories.outside.join("target"))
        .map(|held| std::os::unix::fs::MetadataExt::nlink(&held))
        .unwrap_or_default();
    assert_eq!(names, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pipe_at_the_name_is_refused_without_blocking() {
    let directories = Directories::new("pipe");
    let at = directories.shared.join("caddy.json");
    let made =
        tokio::task::spawn_blocking(move || std::process::Command::new("mkfifo").arg(at).status())
            .await;
    assert!(made.is_ok_and(|made| made.is_ok_and(|status| status.success())));

    assert_eq!(
        Shared::at(&directories.shared)
            .read(&named("caddy.json"))
            .await,
        Err(Unshared::Linked("caddy.json".to_owned()))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_directory_at_the_staging_name_or_the_target_is_refused() {
    let directories = Directories::new("directories");
    let _ = std::fs::create_dir_all(directories.shared.join(".a.writing"));
    let _ = std::fs::create_dir_all(directories.shared.join("b"));
    let shared = Shared::at(&directories.shared);

    assert!(matches!(
        shared.write(&named("a"), b"x".to_vec(), 0o600).await,
        Err(Unshared::Linked(_))
    ));
    assert!(matches!(
        shared.write(&named("b"), b"x".to_vec(), 0o600).await,
        Err(Unshared::Failed(..))
    ));
    assert!(matches!(
        shared.read(&named("b")).await,
        Err(Unshared::Linked(_))
    ));
    assert!(std::fs::symlink_metadata(directories.shared.join(".b.writing")).is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_larger_than_the_largest_is_refused() {
    let directories = Directories::new("large");
    let large = vec![b'a'; usize::try_from(LARGEST + 1).unwrap_or_default()];
    let _ = std::fs::write(directories.shared.join("large"), large);

    assert_eq!(
        Shared::at(&directories.shared).read(&named("large")).await,
        Err(Unshared::Large("large".to_owned()))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_directory_that_is_not_there_fails_naming_it() {
    let shared = Shared::at(std::path::Path::new("/nonexistent/kit-shared"));

    assert!(matches!(
        shared.write(&named("a"), b"x".to_vec(), 0o600).await,
        Err(Unshared::Failed(..))
    ));
}

#[test]
fn every_refusal_says_what_it_refused() {
    for (refused, said) in [
        (
            Unshared::Named("a/b".to_owned()),
            "\"a/b\" is not one plain file name",
        ),
        (
            Unshared::Linked("a".to_owned()),
            "a is a link or not a plain file",
        ),
        (
            Unshared::Large("a".to_owned()),
            "a is larger than 4194304 bytes",
        ),
        (
            Unshared::Failed("a".to_owned(), "denied".to_owned()),
            "a could not be reached: denied",
        ),
    ] {
        assert_eq!(refused.to_string(), said);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_directory_the_adapter_may_not_write_fails_naming_the_file() {
    let directories = Directories::new("unwritable");
    let _ = std::fs::write(directories.shared.join(".kept.writing"), "stale");
    let _ = std::fs::write(directories.shared.join("unread"), "x");
    let _ = std::fs::set_permissions(
        directories.shared.join("unread"),
        std::fs::Permissions::from_mode(0o000),
    );
    let _ = std::fs::set_permissions(&directories.shared, std::fs::Permissions::from_mode(0o555));
    let shared = Shared::at(&directories.shared);

    let stale = shared.write(&named("kept"), b"x".to_vec(), 0o600).await;
    let fresh = shared.write(&named("fresh"), b"x".to_vec(), 0o600).await;
    let unread = shared.read(&named("unread")).await;
    let _ = std::fs::set_permissions(&directories.shared, std::fs::Permissions::from_mode(0o755));

    assert!(matches!(stale, Err(Unshared::Failed(name, _)) if name == "kept"));
    assert!(matches!(fresh, Err(Unshared::Failed(name, _)) if name == "fresh"));
    assert!(matches!(unread, Err(Unshared::Failed(name, _)) if name == "unread"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_directory_the_adapter_may_not_search_fails_naming_the_file() {
    let directories = Directories::new("unsearchable");
    let _ = std::fs::set_permissions(&directories.shared, std::fs::Permissions::from_mode(0o600));

    let unseen = Shared::at(&directories.shared)
        .read(&named("caddy.json"))
        .await;
    let _ = std::fs::set_permissions(&directories.shared, std::fs::Permissions::from_mode(0o755));

    assert!(matches!(unseen, Err(Unshared::Failed(name, _)) if name == "caddy.json"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_in_a_directory_beneath_is_written_and_read_there() {
    let directories = Directories::new("beneath");
    let _ = std::fs::create_dir_all(directories.shared.join("Library/Plex Media Server"));
    let deeper = Shared::at(&directories.shared)
        .beneath(named("Library"))
        .beneath(named("Plex Media Server"));

    assert_eq!(
        deeper
            .write(&named("Preferences.xml"), b"<P/>".to_vec(), 0o600)
            .await,
        Ok(())
    );

    assert_eq!(
        std::fs::read(
            directories
                .shared
                .join("Library/Plex Media Server/Preferences.xml")
        )
        .unwrap_or_default(),
        b"<P/>"
    );
    assert_eq!(
        deeper.read(&named("Preferences.xml")).await,
        Ok(Some(b"<P/>".to_vec()))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_directory_beneath_that_is_not_there_holds_nothing_and_takes_no_write() {
    let directories = Directories::new("unmade");
    let deeper = Shared::at(&directories.shared).beneath(named("Library"));

    assert_eq!(deeper.read(&named("Preferences.xml")).await, Ok(None));
    assert!(matches!(
        deeper.write(&named("Preferences.xml"), b"x".to_vec(), 0o600).await,
        Err(Unshared::Failed(name, _)) if name == "Preferences.xml"
    ));
    assert!(!directories.shared.join("Library").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_or_a_file_in_place_of_a_directory_beneath_is_refused_naming_it() {
    let directories = Directories::new("linked-beneath");
    let _ = std::fs::create_dir_all(directories.shared.join("Library"));
    let _ = symlink(
        &directories.outside,
        directories.shared.join("Library/Plex Media Server"),
    );
    let _ = std::fs::write(directories.shared.join("Cache"), "a file");
    let _ = std::fs::write(directories.outside.join("target"), "theirs");
    let shared = Shared::at(&directories.shared);

    for (deeper, refused) in [
        (
            shared
                .beneath(named("Library"))
                .beneath(named("Plex Media Server")),
            "Plex Media Server",
        ),
        (shared.beneath(named("Cache")), "Cache"),
    ] {
        assert_eq!(
            deeper
                .write(&named("target"), b"ours".to_vec(), 0o600)
                .await,
            Err(Unshared::Linked(refused.to_owned()))
        );
        assert_eq!(
            deeper.read(&named("target")).await,
            Err(Unshared::Linked(refused.to_owned()))
        );
    }
    assert_eq!(directories.outside(), "theirs");
}

fn shown(names: &[SharedName]) -> Vec<&str> {
    names.iter().map(SharedName::as_str).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_directory_lists_each_plain_file_in_order_passing_over_links_and_directories() {
    let directories = Directories::new("listed");
    let within = directories.shared.join("cf");
    let _ = std::fs::create_dir_all(within.join("nested"));
    let _ = std::fs::write(within.join("x265.json"), "{}");
    let _ = std::fs::write(within.join("av1.json"), "{}");
    let _ = std::fs::write(directories.outside.join("target"), "theirs");
    let _ = symlink(
        directories.outside.join("target"),
        within.join("planted.json"),
    );
    let _ = std::fs::hard_link(within.join("av1.json"), directories.outside.join("again"));
    let _ = std::fs::write(within.join(".cf.writing"), "{}");
    let _ = std::fs::write(within.join(std::ffi::OsStr::from_bytes(b"\xff.json")), "{}");
    let shared = Shared::at(&directories.shared).beneath(named("cf"));

    let names = shared.names().await;

    assert_eq!(names.as_deref().map(shown), Ok(vec!["x265.json"]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_directory_lists_each_directory_in_it_in_order_passing_over_links_and_files() {
    let directories = Directories::new("listed-directories");
    let within = directories.shared.join("cf");
    let _ = std::fs::create_dir_all(within.join("streaming"));
    let _ = std::fs::create_dir_all(within.join("anime"));
    let _ = std::fs::write(within.join("x265.json"), "{}");
    let _ = symlink(&directories.outside, within.join("planted"));
    let _ = std::fs::create_dir_all(within.join(".cf.writing"));
    let shared = Shared::at(&directories.shared).beneath(named("cf"));

    assert_eq!(
        shared.directories().await.as_deref().map(shown),
        Ok(vec!["anime", "streaming"])
    );
    assert_eq!(
        shared.beneath(named("absent")).directories().await,
        Ok(Vec::new())
    );
    assert_eq!(
        listed(&within, &[], 1, Listing::Directories),
        Err(Unshared::Failed(
            within.display().to_string(),
            "it holds more than 1 names".to_owned()
        ))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_directory_that_is_not_there_lists_nothing_and_a_link_in_its_place_is_refused() {
    let directories = Directories::new("unlisted");
    let _ = symlink(&directories.outside, directories.shared.join("linked"));
    let shared = Shared::at(&directories.shared);

    assert_eq!(
        shared.beneath(named("absent")).names().await,
        Ok(Vec::new())
    );
    assert_eq!(
        shared.beneath(named("linked")).names().await,
        Err(Unshared::Linked("linked".to_owned()))
    );
}

#[test]
fn a_directory_holding_more_names_than_the_most_is_refused_naming_it() {
    let directories = Directories::new("crowded");
    for name in ["one", "two", "three"] {
        let _ = std::fs::write(directories.shared.join(name), "");
    }

    assert_eq!(
        listed(&directories.shared, &[], 3, Listing::Files)
            .as_deref()
            .map(shown),
        Ok(vec!["one", "three", "two"])
    );
    assert_eq!(
        listed(&directories.shared, &[], 2, Listing::Files),
        Err(Unshared::Failed(
            directories.shared.display().to_string(),
            "it holds more than 2 names".to_owned()
        ))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn when_a_plain_file_was_last_written_is_read_and_a_link_is_refused() {
    let directories = Directories::new("modified");
    let within = directories.shared.join("state");
    let _ = std::fs::create_dir_all(&within);
    let _ = std::fs::write(within.join("mappings.json"), "{}");
    let _ = std::fs::write(directories.outside.join("target"), "theirs");
    let _ = symlink(
        directories.outside.join("target"),
        within.join("planted.json"),
    );
    let written = std::fs::metadata(within.join("mappings.json"))
        .and_then(|held| held.modified())
        .ok()
        .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|since| i64::try_from(since.as_secs()).ok());
    let shared = Shared::at(&directories.shared);
    let state = shared.beneath(named("state"));

    assert!(written.is_some());
    assert_eq!(state.modified(&named("mappings.json")).await, Ok(written));
    assert_eq!(state.modified(&named("absent.json")).await, Ok(None));
    assert_eq!(
        shared
            .beneath(named("absent"))
            .modified(&named("mappings.json"))
            .await,
        Ok(None)
    );
    assert_eq!(
        state.modified(&named("planted.json")).await,
        Err(Unshared::Linked("planted.json".to_owned()))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_is_removed_a_link_without_what_it_leads_to_and_a_directory_is_refused() {
    let directories = Directories::new("removed");
    let shared = Shared::at(&directories.shared);
    let target = directories.outside.join("target");
    assert!(std::fs::write(&target, "theirs").is_ok());
    assert!(symlink(&target, directories.shared.join("linked")).is_ok());
    assert!(std::fs::create_dir(directories.shared.join("within")).is_ok());
    let within = shared.beneath(named("within"));
    assert_eq!(
        within.write(&named("one.json"), b"1".to_vec(), 0o600).await,
        Ok(())
    );

    assert_eq!(within.remove(&named("one.json")).await, Ok(()));
    assert_eq!(within.names().await, Ok(Vec::new()));
    assert_eq!(within.remove(&named("one.json")).await, Ok(()));
    assert_eq!(shared.remove(&named("linked")).await, Ok(()));
    assert!(!directories.shared.join("linked").is_symlink());
    assert_eq!(directories.outside(), "theirs");
    assert_eq!(
        shared.remove(&named("within")).await,
        Err(Unshared::Linked("within".to_owned()))
    );
    assert_eq!(
        shared
            .beneath(named("nowhere"))
            .remove(&named("one.json"))
            .await,
        Ok(())
    );
}
