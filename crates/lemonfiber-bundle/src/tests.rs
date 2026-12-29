use std::fmt::Write as _;
use std::path::PathBuf;

use super::{hex, Held, Refused, COPIES, FILE};

const COPY: &str = "[plugin]\nid = \"jellyfin\"\nversion = \"0.18.0\"\n";

const REVISION: &str = "0123456789abcdef0123456789abcdef01234567";

/// A catalogue checkout for one test, written fresh with `bundle` and `copies`.
fn catalogue(name: &str, bundle: &str, copies: &[(&str, &str)]) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("lemonfiber-bundle-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let written = std::fs::create_dir_all(root.join(COPIES))
        .and_then(|()| std::fs::write(root.join(FILE), bundle))
        .and_then(|()| {
            copies.iter().try_for_each(|(file, text)| {
                let at = root.join(COPIES).join(file);
                std::fs::create_dir_all(at.parent().unwrap_or(&root))
                    .and_then(|()| std::fs::write(&at, text))
            })
        });
    assert!(written.is_ok(), "{written:?}");
    root
}

/// A bundle pinning jellyfin with `manifest` and `fields` replacing the defaults.
fn pinning(manifest: &str, fields: &[(&str, &str)]) -> String {
    let mut pin = [
        ("id", "\"jellyfin\"".to_owned()),
        (
            "origin",
            "\"https://github.com/lemonfiber/plugin-jellyfin\"".to_owned(),
        ),
        ("release", "\"0.18.0\"".to_owned()),
        ("revision", format!("\"{REVISION}\"")),
        ("manifest", format!("\"sha256:{manifest}\"")),
        (
            "fills",
            "[\"media.serve@1\", \"identity.source@1\"]".to_owned(),
        ),
    ];
    for (key, value) in fields {
        if let Some(slot) = pin.iter_mut().find(|(at, _)| at == key) {
            slot.1 = (*value).to_owned();
        }
    }
    let mut body = String::new();
    for (key, value) in &pin {
        let _ = writeln!(body, "{key} = {value}");
    }
    format!("schema = 2\n\n[[plugin]]\n{body}")
}

/// What the catalogue at `root` holds, without the bundle's own tables.
fn read(root: &std::path::Path) -> Result<Vec<Held>, Refused> {
    super::read(root).map(|(_, held)| held)
}

fn broken(name: &str, bundle: &str, copies: &[(&str, &str)]) -> Vec<String> {
    let read = read(&catalogue(name, bundle, copies));
    assert!(matches!(read, Err(Refused::Rules(_))), "{read:?}");
    match read {
        Err(Refused::Rules(broken)) => broken,
        _ => Vec::new(),
    }
}

fn names(broken: &[String], parts: &[&str]) -> bool {
    broken
        .iter()
        .any(|line| parts.iter().all(|part| line.contains(part)))
}

#[test]
fn an_empty_bundle_pins_nothing() {
    let read = read(&catalogue("empty", "schema = 2\nplugin = []\n", &[]));
    assert!(matches!(read.as_deref(), Ok([])), "{read:?}");
}

#[test]
fn a_copy_that_is_not_the_pinned_manifest_is_refused() {
    let said = broken(
        "tampered",
        &pinning(&hex(COPY.as_bytes()), &[]),
        &[("jellyfin/plugin.toml", &format!("{COPY}# changed\n"))],
    );
    assert!(
        names(&said, &["jellyfin/plugin.toml", "does not match"]),
        "{said:?}"
    );
}

#[test]
fn a_pin_without_its_copy_is_refused() {
    let said = broken("uncopied", &pinning(&hex(COPY.as_bytes()), &[]), &[]);
    assert!(names(&said, &["jellyfin", "no copy"]), "{said:?}");
}

#[test]
fn a_copy_nothing_pins_is_refused() {
    let said = broken(
        "stray",
        "schema = 2\nplugin = []\n",
        &[("sonarr/plugin.toml", COPY), (".gitkeep", "")],
    );
    assert_eq!(said, ["sonarr is a copy the bundle pins no plugin for"]);
}

#[test]
fn a_copy_of_another_plugins_manifest_is_refused() {
    let other = COPY.replace("jellyfin", "emby");
    let said = broken(
        "other",
        &pinning(&hex(other.as_bytes()), &[]),
        &[("jellyfin/plugin.toml", &other)],
    );
    assert!(
        names(&said, &["is not the manifest of plugin jellyfin"]),
        "{said:?}"
    );
}

#[test]
fn every_malformed_field_is_named() {
    let said = broken(
        "malformed",
        &pinning(
            "nothex",
            &[
                ("id", "\"Jelly fin\""),
                ("origin", "\"http://example.org/x\""),
                ("release", "\"v0.18.0\""),
                ("revision", "\"abc\""),
                ("fills", "[\"media.serve@1\", \"media.serve@1\", \" \"]"),
            ],
        ),
        &[],
    );
    for part in [
        "is not an id",
        ".origin is not an https URL",
        ".release \"v0.18.0\" is not a version",
        ".revision is not a full commit",
        ".manifest is not written",
        ".fills names \"media.serve@1\"",
        ".fills names \" \"",
    ] {
        assert!(names(&said, &[part]), "{part}: {said:?}");
    }
}

#[test]
fn a_release_is_three_numbers_without_leading_zeros() {
    for release in ["0.18", "0.18.0.1", "0.18.0-pre.1", "0.018.0", "0..0"] {
        let said = broken(
            "release",
            &pinning(
                &hex(COPY.as_bytes()),
                &[("release", &format!("\"{release}\""))],
            ),
            &[("jellyfin/plugin.toml", COPY)],
        );
        assert!(
            names(&said, &[".release", "is not a version"]),
            "{release}: {said:?}"
        );
    }
}

#[test]
fn plugins_out_of_order_or_named_twice_are_refused() {
    let one = pinning(&hex(COPY.as_bytes()), &[]);
    let pin = one.split_once("[[plugin]]").map_or("", |(_, pin)| pin);
    let said = broken(
        "twice",
        &format!("{one}\n[[plugin]]{pin}"),
        &[("jellyfin/plugin.toml", COPY)],
    );
    assert!(
        names(&said, &["plugin jellyfin comes after jellyfin"]),
        "{said:?}"
    );
}

#[test]
fn another_schema_is_refused() {
    for schema in [1, 3] {
        let said = broken("schema", &format!("schema = {schema}\nplugin = []\n"), &[]);
        assert_eq!(
            said,
            [format!(
                "schema {schema} is not 2, the one this build reads"
            )]
        );
    }
}

#[test]
fn an_unknown_field_is_a_syntax_refusal() {
    let read = read(&catalogue(
        "unknown",
        "schema = 2\nplugin = []\nextra = 1\n",
        &[],
    ));
    assert!(matches!(read, Err(Refused::Syntax(_))), "{read:?}");
}

#[test]
fn a_missing_bundle_is_unread() {
    let root = std::env::temp_dir().join(format!("lemonfiber-bundle-none-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let read = read(&root);
    assert!(
        matches!(&read, Err(Refused::Unread { path, .. }) if path.ends_with(FILE)),
        "{read:?}"
    );
}

#[test]
fn a_catalogue_without_a_copies_directory_holds_none() {
    let root = catalogue("bare", "schema = 2\nplugin = []\n", &[]);
    let removed = std::fs::remove_dir_all(root.join(COPIES));
    assert!(removed.is_ok(), "{removed:?}");
    let read = read(&root);
    assert!(matches!(read.as_deref(), Ok([])), "{read:?}");
}

#[test]
fn a_copies_path_that_is_not_a_directory_is_unread() {
    let root = catalogue("listless", "schema = 2\nplugin = []\n", &[]);
    let replaced = std::fs::remove_dir_all(root.join(COPIES))
        .and_then(|()| std::fs::write(root.join(COPIES), ""));
    assert!(replaced.is_ok(), "{replaced:?}");
    let read = read(&root);
    assert!(
        matches!(&read, Err(Refused::Unread { path, .. }) if path.ends_with(COPIES)),
        "{read:?}"
    );
}

#[test]
fn a_file_where_a_copy_belongs_holds_no_manifest() {
    let said = broken(
        "unfoldered",
        &pinning(&hex(COPY.as_bytes()), &[]),
        &[("jellyfin", COPY)],
    );
    assert!(
        names(&said, &["plugin jellyfin has no jellyfin/plugin.toml"]),
        "{said:?}"
    );
}

mod second;

/// A copy declaring the jellyfin service and its adapter.
const SERVED: &str = "[plugin]\nid = \"jellyfin\"\n\n[[service]]\nid = \"jellyfin\"\n\n[[service]]\nid = \"jellyfin-adapter\"\n";

/// The pin of [`SERVED`], naming `keys` after it.
fn keyed(keys: &str) -> String {
    format!("{}\n{keys}", pinning(&hex(SERVED.as_bytes()), &[]))
}

/// A keyless identity named for the adapter's image.
const ADAPTER_IDENTITY: &str = "[[plugin.key]]\nservice = \"jellyfin-adapter\"\nissuer = \"https://token.actions.githubusercontent.com\"\nsubject = \"https://github.com/lemonfiber/spec/.github/workflows/adapter-release.yml@0123456789abcdef0123456789abcdef01234567\"\nrepository = \"https://github.com/lemonfiber/plugin-jellyfin\"\n";

#[test]
fn a_key_for_a_service_the_copy_does_not_declare_is_refused() {
    let said = broken(
        "keyed-elsewhere",
        &keyed(&ADAPTER_IDENTITY.replace("jellyfin-adapter", "emby")),
        &[("jellyfin/plugin.toml", SERVED)],
    );
    assert!(
        names(&said, &["names a key for service emby", "does not declare"]),
        "{said:?}"
    );
}

#[test]
fn a_key_that_is_neither_shape_or_names_no_service_is_refused() {
    let cases = [
        ADAPTER_IDENTITY.replace("https://token", "http://token"),
        ADAPTER_IDENTITY.replace("subject = \"https", "pem = \"x\"\nsubject = \"https"),
        "[[plugin.key]]\nservice = \"jellyfin\"\npem = \"not a key\"\n".to_owned(),
        ADAPTER_IDENTITY.replace("service = \"jellyfin-adapter\"", "service = \"\""),
        ADAPTER_IDENTITY.replace(
            "repository = \"https://github.com/lemonfiber/plugin-jellyfin\"\n",
            "",
        ),
        ADAPTER_IDENTITY.replace("plugin-jellyfin\"", "plugin-jellyfin.git\""),
        ADAPTER_IDENTITY.replace("plugin-jellyfin\"", "plugin-jellyfin/\""),
        ADAPTER_IDENTITY.replace(
            "https://github.com/lemonfiber/plugin-jellyfin",
            "https://github.com",
        ),
        ADAPTER_IDENTITY.replace(
            "https://github.com/lemonfiber/plugin-jellyfin",
            "http://github.com/lemonfiber/plugin-jellyfin",
        ),
    ];
    for (at, key) in cases.iter().enumerate() {
        let said = broken(
            &format!("keyed-{at}"),
            &keyed(key),
            &[("jellyfin/plugin.toml", SERVED)],
        );
        assert!(names(&said, &["plugin jellyfin.key 1"]), "{key}: {said:?}");
    }
}
