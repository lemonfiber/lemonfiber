use lemonfiber_fixtures::serving::Serves;

use super::{FRONTED, adapter, answering, failed_at, recorded, source};
use crate::ports::program::Unran;

/// The fronted manifest with its adapter sharing its upstream's configuration and
/// configuring a sibling on its upstream's image, held inside the stack, as its rehearsal.
pub(super) fn rehearsing() -> String {
    FRONTED
        .replace(
            "fronts      = \"jellyfin\"\n",
            "fronts      = \"jellyfin\"\nshares_config = \"/upstream\"\n\
             rehearsal   = { service = \"jellyfin-rehearsal\", at = \"/rehearsal\" }\n",
        )
        .replace(
            "\n[[proof]]",
            r#"
[[service]]
id          = "jellyfin-rehearsal"
name        = "Jellyfin rehearsal"
image       = "docker.io/jellyfin/jellyfin"
digest      = "sha256:aefb67e6a7ff1debdd154a78a7bbb780fd0c873d8639210a7f6a2016ad2b35db"
tag         = "10.11.11"
health      = { kind = "http", path = "/health", timeout_s = 2 }
criticality = "optional"
reaches     = ""
asks_for    = "Nothing beyond this machine."
takes_data  = true
config_path = "/config"
listens     = 8096
user_mode   = "uid"
network     = { internal = true }

[[proof]]"#,
        )
}

/// Where the bind at `target` of the container asked `at`th comes from.
fn bound(serving: &Serves, at: usize, target: &str) -> Option<std::path::PathBuf> {
    serving
        .asked()
        .get(at)
        .and_then(|one| one.binds.iter().find(|bound| bound.target == target))
        .map(|bound| bound.source.clone())
}

#[tokio::test]
async fn a_rehearsal_sibling_is_served_beside_its_upstream_from_a_copy_the_adapter_sees() {
    let at = source("fronted-rehearsing", &rehearsing());
    let serving = Serves::on(49153).besides(Ok(adapter(Some(49154))));

    let read = recorded(&at, &serving, &answering(), Some(7)).await;

    assert_eq!(failed_at(&read), Vec::new());
    let asked = serving.asked().len();
    assert_eq!(asked, 3);
    let sibling = bound(&serving, 1, "/config");
    assert!(sibling.is_some());
    assert_ne!(sibling, bound(&serving, 0, "/config"));
    assert_eq!(bound(&serving, 2, "/rehearsal"), sibling);
    assert_eq!(serving.removed().len(), 3);
}

#[tokio::test]
async fn a_rehearsal_sibling_that_cannot_be_started_fails_at_its_container() {
    let at = source("fronted-unrehearsed", &rehearsing());
    let serving = Serves::on(49153).besides(Err(Unran::Unreachable {
        reason: "no engine".to_owned(),
    }));

    let read = recorded(&at, &serving, &answering(), Some(7)).await;

    let steps: Vec<String> = failed_at(&read).into_iter().map(|(step, _)| step).collect();
    assert_eq!(steps, vec!["rehearsal's container".to_owned()]);
    assert_eq!(serving.removed().len(), 1);
}

#[tokio::test]
async fn a_rehearsal_sibling_is_served_over_the_file_that_replaces_its_starting_file() {
    let at = source(
        "fronted-rehearsal-replaced",
        &rehearsing().replace(
            "network     = { internal = true }\n",
            "network     = { internal = true }\n\
             recorded_replacements = { \"system.xml\" = \"recording/system.xml\" }\n",
        ),
    );
    for (path, text) in [
        ("config/jellyfin-rehearsal/system.xml", "shipped"),
        ("recording/system.xml", "recorded"),
    ] {
        let file = at.join(path);
        let _ = file.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(file, text);
    }
    let serving = Serves::on(49153).besides(Ok(adapter(Some(49154))));

    let read = recorded(&at, &serving, &answering(), Some(7)).await;

    assert_eq!(failed_at(&read), Vec::new());
    let laid: Vec<Vec<u8>> = serving
        .mounted()
        .into_iter()
        .filter(|(path, _)| path.ends_with("/system.xml"))
        .map(|(_, bytes)| bytes)
        .collect();
    assert!(!laid.is_empty(), "{:?}", serving.mounted());
    assert!(laid.iter().all(|bytes| bytes == b"recorded"), "{laid:?}");
}

#[tokio::test]
async fn a_rehearsal_sibling_naming_its_upstreams_key_is_served_holding_the_key_the_adapter_presents()
 {
    let manifest = rehearsing().replace(
        "fronts      = \"jellyfin\"\n",
        "fronts      = \"jellyfin\"\nupstream    = { api_key = { secret = \"upstream-key\" } }\n",
    ) + "\n[[secret]]\nid     = \"upstream-key\"\nof     = \"jellyfin\"\nminted = true\nwhy    = \
         \"The key the adapter signs in to Jellyfin with\"\n";
    let at = source("fronted-rehearsal-keyed", &manifest);
    for service in ["jellyfin", "jellyfin-rehearsal"] {
        let directory = at.join("config").join(service);
        let _ = std::fs::create_dir_all(&directory);
        let _ = std::fs::write(directory.join("app.conf"), "key={{secret:upstream-key}}");
    }
    let serving = Serves::on(49153).besides(Ok(adapter(Some(49154))));

    let read = recorded(&at, &serving, &answering(), Some(7)).await;

    assert_eq!(failed_at(&read), Vec::new());
    let mounted = serving.mounted();
    let holding = |ends: &str| -> Vec<String> {
        mounted
            .iter()
            .filter(|(path, _)| path.ends_with(ends))
            .map(|(_, bytes)| String::from_utf8_lossy(bytes).into_owned())
            .collect()
    };
    let handed: serde_json::Value = holding("/upstream.json")
        .first()
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default();
    let key = handed
        .pointer("/api_key")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    assert!(!key.is_empty(), "{handed}");
    let held = holding("/app.conf");
    assert!(held.len() > 1, "{held:?}");
    assert!(
        held.iter().all(|text| *text == format!("key={key}")),
        "{held:?}"
    );
}
