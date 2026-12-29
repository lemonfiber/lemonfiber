use super::offered::{offered, refusing};
use super::{broken, files, names, PART};
use crate::{hex, tree_digest};

/// [`PART`] with `declared` beneath its service's `asks_for`.
fn declaring(declared: &str) -> String {
    let after = "asks_for = \"The articles each download is made of\"";
    PART.replace(after, &format!("{after}\n{declared}"))
}

/// What a bundle installing `manifest` itself refuses of its reaching the core.
fn installing(name: &str, manifest: &str) -> Vec<String> {
    broken(name, manifest, &files(), &[], super::TABLES)
        .into_iter()
        .filter(|line| line.contains("core@sabnzbd"))
        .collect()
}

#[test]
fn a_part_the_stack_installs_itself_may_not_reach_the_core_from_behind_a_fence() {
    for (name, declared, capability) in [
        (
            "fenced-curator",
            "network = { fenced = true }\nspeaks = [\"library.curate@1\"]",
            "library.curate",
        ),
        (
            "internal-server",
            "network = { internal = true }\nspeaks = [\"media.serve@1.4\"]",
            "media.serve",
        ),
        (
            "switched-renderer",
            "network = { internal = \"kept-inside\" }\nspeaks = [\"metrics.render@1\"]",
            "metrics.render",
        ),
        (
            "confined-publisher",
            "posture = \"confined\"\nspeaks = [\"metrics.render@1\"]",
            "metrics.render",
        ),
    ] {
        let said = installing(name, &declaring(declared));
        assert!(
            said.iter().any(|line| names(
                std::slice::from_ref(line),
                &["service sabnzbd", capability, "refuses this machine"]
            )),
            "{name}: {said:?}"
        );
    }
}

#[test]
fn a_part_no_fence_holds_or_that_reaches_the_core_for_nothing_is_read() {
    for (name, declared) in [
        ("unfenced", "speaks = [\"library.curate@1\"]"),
        (
            "beside-a-filler",
            "posture = \"confined\"\nnetwork = { via = \"egress.guard\" }\nspeaks = [\"library.curate@1\"]",
        ),
        (
            "telling-nothing",
            "network = { internal = true }\nspeaks = [\"indexer.search@1\"]",
        ),
        (
            "another-major",
            "network = { internal = true }\nspeaks = [\"media.serve@2\"]",
        ),
        (
            "not-held",
            "network = { fenced = false }\nspeaks = [\"media.serve@1\"]",
        ),
    ] {
        let said = installing(name, &declaring(declared));
        assert!(said.is_empty(), "{name}: {said:?}");
    }
}

#[test]
fn an_offered_renderer_and_what_it_fronts_may_ask_the_operator() {
    let manifest = declaring("network = { internal = true }").replace(
        "[[ask]]",
        "[[service]]\nid = \"sabnzbd-adapter\"\nreaches = \"\"\nasks_for = \"Nothing\"\nposture = \
         \"confined\"\nfronts = \"sabnzbd\"\nspeaks = [\"metrics.render@1\"]\n\n[[ask]]",
    );
    let refused = installing("installed-renderer", &manifest);
    for service in ["service sabnzbd reaches", "service sabnzbd-adapter reaches"] {
        assert!(
            refused.iter().any(|line| line.contains(service)),
            "{service}: {refused:?}"
        );
    }

    let pinned = offered(
        &[
            (
                "manifest",
                &format!("\"sha256:{}\"", hex(manifest.as_bytes())),
            ),
            ("tree", &format!("\"{}\"", tree_digest(&manifest, &files()))),
        ],
        &[],
    );
    let said = refusing("offered-renderer", &pinned, &manifest);
    assert!(
        !said.iter().any(|line| line.contains("core@sabnzbd")),
        "{said:?}"
    );
}
