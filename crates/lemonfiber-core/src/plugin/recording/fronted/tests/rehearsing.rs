use lemonfiber_fixtures::serving::Serves;

use super::{adapter, answering, failed_at, recorded, source, FRONTED};
use crate::ports::program::Unran;

/// The fronted manifest with its adapter sharing its upstream's configuration and
/// configuring a sibling on its upstream's image, held inside the stack, as its rehearsal.
fn rehearsing() -> String {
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
