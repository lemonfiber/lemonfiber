//! Which of what a capture is asked for holds a file to copy, and what one file, a linked
//! directory and what a stopped restore left come to.

use std::path::{Path, PathBuf};

use lemonfiber_core::archive::{Archive, Found};
use lemonfiber_core::backup::{self, Grounds, Item, Manifest, Scope};
use lemonfiber_fixtures::ports::STAMPED;

use super::{install, scratch, unmetered, write_file};
use crate::archive::Tar;

/// The item copying `source` as `name`, leaving out `left_out`.
fn item(source: PathBuf, name: &str, left_out: &[&str]) -> Item {
    Item {
        source,
        archive_path: name.to_owned(),
        label: name.to_owned(),
        left_out: left_out.iter().map(PathBuf::from).collect(),
        of_services: vec![PathBuf::new()],
    }
}

/// The name of every entry of the archive at `dest`.
pub(super) fn entries(dest: &Path) -> Vec<String> {
    let Ok(file) = std::fs::File::open(dest) else {
        unreachable!("the archive was written")
    };
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(file));
    archive
        .entries()
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.path().ok().map(|path| path.display().to_string()))
        .collect()
}

#[tokio::test]
async fn an_item_is_held_where_a_file_lies_in_it_that_it_does_not_leave_out() {
    let root = scratch("held-items");
    write_file(&root.join("deep/one/two/config.xml"), "<Config/>");
    write_file(&root.join("cached/cache/poster.jpg"), "12345");
    let staging = format!("staged/{}{}", crate::archive::STAGED, "0".repeat(32));
    write_file(&root.join(staging).join("config.xml"), "<Stopped/>");
    write_file(&root.join("prometheus.yml"), "scrape: []");
    assert!(std::fs::create_dir_all(root.join("empty/logs")).is_ok());
    let items = [
        item(root.join("deep"), "deep", &[]),
        item(root.join("cached"), "cached", &["cache"]),
        item(root.join("staged"), "staged", &[]),
        item(root.join("prometheus.yml"), "file", &[]),
        item(root.join("empty"), "empty", &[]),
        item(root.join("absent"), "absent", &[]),
    ];

    let found = Tar.found(&items).await;

    assert_eq!(
        found,
        Ok(vec![
            Found::Held,
            Found::Empty,
            Found::Empty,
            Found::Held,
            Found::Empty,
            Found::Absent,
        ])
    );
}

#[cfg(unix)]
#[tokio::test]
async fn an_item_that_cannot_be_looked_at_is_a_fault_naming_it() {
    let root = scratch("held-unread");
    write_file(&root.join("file"), "not a directory");
    let beneath = root.join("file/config");

    let held = Tar.found(&[item(beneath.clone(), "file", &[])]).await;

    let named = beneath.display().to_string();
    assert!(held.is_err_and(|fault| fault.message.contains(&named)));
}

#[tokio::test]
async fn a_single_file_is_packed_and_weighed_as_itself() {
    let root = scratch("held-file");
    let paths = install(&root);
    write_file(&root.join("prometheus.yml"), "scrape: []");
    let items = [item(root.join("prometheus.yml"), "existing/0", &[])];
    let scope = Scope::existing("media", &["/srv/prometheus.yml".to_owned()]);
    let plan = backup::plan(&Grounds::carried(&paths), &scope, &[]);
    let manifest = Manifest::describe(&plan, "0.3.0", STAMPED, "/srv/media");
    let dest = root.join("backups/file.tar.gz");

    let weighed = Tar.space(&root, &items).await.map(|space| space.needed);
    let written = Tar.write(&dest, &manifest, &items, unmetered()).await;

    assert_eq!(weighed, Ok(10));
    assert!(written.is_ok());
    assert_eq!(entries(&dest), ["manifest.json", "existing/0"]);
}

#[cfg(unix)]
#[tokio::test]
async fn a_source_that_is_itself_a_link_is_held_weighed_and_packed() {
    let root = scratch("held-linked");
    let paths = install(&root);
    write_file(&root.join("elsewhere/sonarr/config.xml"), "<Config/>");
    let linked = |to: &str, from: &str, name: &str| {
        assert!(std::os::unix::fs::symlink(root.join(to), root.join(from)).is_ok());
        item(root.join(from), name, &[])
    };
    let directory = linked("elsewhere", "linked", "services");
    let file = linked("elsewhere/sonarr/config.xml", "linked-file", "existing/0");
    let plan = backup::plan(&Grounds::carried(&paths), &Scope::WholeStack, &[]);
    let manifest = Manifest::describe(&plan, "0.3.0", STAMPED, "/srv/media");
    let dest = root.join("backups/linked.tar.gz");
    let items = [directory, file];

    let held = Tar.found(&items).await;
    let weighed = Tar.space(&root, &items).await.map(|space| space.needed);
    let written = Tar.write(&dest, &manifest, &items, unmetered()).await;

    assert_eq!(held, Ok(vec![Found::Held; 2]));
    assert_eq!(weighed, Ok(18));
    assert!(written.is_ok());
    let packed = entries(&dest);
    for entry in ["services/sonarr/config.xml", "existing/0"] {
        assert!(packed.contains(&entry.to_owned()), "{entry}: {packed:?}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_source_whose_place_cannot_be_settled_is_a_fault_rather_than_nothing_to_copy() {
    use std::os::unix::fs::{symlink, PermissionsExt as _};
    let root = scratch("held-unsettled");
    assert!(std::fs::create_dir_all(root.join("links")).is_ok());
    assert!(symlink(root.join("unmounted"), root.join("dangling")).is_ok());
    assert!(symlink(root.join("elsewhere"), root.join("links/sonarr")).is_ok());
    write_file(&root.join("shut/config.xml"), "<Config/>");
    let shut = root.join("shut");
    assert!(std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o000)).is_ok());

    let said = Tar.found(&[item(shut.clone(), "at", &[])]).await;
    assert!(
        said.is_err_and(
            |fault| fault.message.contains("owned by user") && fault.message.contains("mode 0")
        ),
        "whose it is goes unsaid"
    );

    let mut settled = Vec::new();
    for place in ["dangling", "dangling/config/sonarr", "links", "shut"] {
        if Tar
            .found(&[item(root.join(place), "at", &[])])
            .await
            .is_ok()
        {
            settled.push(place);
        }
    }

    let _ = std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o700));
    assert_eq!(settled, Vec::<&str>::new());
}

#[cfg(unix)]
#[tokio::test]
async fn what_is_neither_a_file_nor_a_directory_holds_nothing() {
    let root = scratch("held-neither");
    let paths = install(&root);
    let pipe = root.join("piped/pipe");
    assert!(std::fs::create_dir_all(root.join("piped")).is_ok());
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.is_ok_and(|status| status.success()));
    let device = item(PathBuf::from("/dev/null"), "device", &[]);
    let piped = item(root.join("piped"), "piped", &[]);
    let plan = backup::plan(&Grounds::carried(&paths), &Scope::WholeStack, &[]);
    let manifest = Manifest::describe(&plan, "0.3.0", STAMPED, "/srv/media");
    let dest = root.join("backups/device.tar.gz");

    let found = Tar.found(&[device.clone(), piped]).await;
    let written = Tar.write(&dest, &manifest, &[device], unmetered()).await;

    assert_eq!(found, Ok(vec![Found::Empty; 2]));
    let said = written.err().map(|fault| fault.message);
    let said = said.unwrap_or_default();
    assert!(said.contains("/dev/null is neither"), "{said}");
    assert!(!dest.exists());
}

#[cfg(unix)]
#[tokio::test]
async fn a_directory_beneath_a_source_that_will_not_open_is_named_with_whose_it_is() {
    use std::os::unix::fs::PermissionsExt as _;
    let root = scratch("held-shut-beneath");
    let shut = root.join("services/sonarr");
    write_file(&shut.join("config.xml"), "<Config/>");
    let to = |mode: u32| std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(mode));
    assert!(to(0o000).is_ok());

    let said = Tar.found(&[item(root.join("services"), "at", &[])]).await;

    assert!(to(0o700).is_ok());
    let said = said.err().map(|fault| fault.message).unwrap_or_default();
    let named = format!("{}, owned by user", shut.display());
    assert!(said.contains(&named), "{said}");
}
