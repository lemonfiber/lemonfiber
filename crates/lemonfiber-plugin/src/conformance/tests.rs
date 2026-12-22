use std::path::{Path, PathBuf};

use super::unpassed;
use crate::Manifest;

/// Where the bundle keeps each plugin's copy, recordings and all.
const COPIES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/plugins/bundle/plugins"
);

/// A plugin whose adapter speaks one contract.
const SPEAKER: &str = "unpackerr";

/// `from`, file for file, at `to`.
fn copied(from: &Path, to: &Path) {
    let _ = std::fs::create_dir_all(to);
    for entry in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            copied(&path, &to.join(entry.file_name()));
        } else {
            let _ = std::fs::copy(&path, to.join(entry.file_name()));
        }
    }
}

/// A copy of [`SPEAKER`]'s source of this test's own.
fn source(tag: &str) -> PathBuf {
    let at = std::env::temp_dir()
        .join("lemonfiber-plugin-tests")
        .join(format!("conformance-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&at);
    copied(&Path::new(COPIES).join(SPEAKER), &at);
    at
}

#[test]
fn a_plugin_whose_recordings_answer_every_case_leaves_nothing_unpassed() {
    assert_eq!(unpassed(&source("passing")), Vec::<String>::new());
}

#[test]
fn each_case_its_recordings_do_not_pass_and_each_file_answering_none_is_named() {
    let at = source("unpassed");
    let cases = at.join("conformance").join("archive.extract@1");
    let _ = std::fs::remove_file(cases.join("watch-answers.json"));
    let _ = std::fs::write(cases.join("retired-answers.json"), "{}");

    let unpassed = unpassed(&at);

    assert_eq!(
        unpassed,
        [
            "archive.extract@1/watch-answers — no recording answers it",
            "archive.extract@1/retired-answers — unproven: answers no case an adapter of the \
             plugin is asked",
        ]
    );
}

#[test]
fn a_plugin_whose_manifest_cannot_be_read_is_named_with_why() {
    let absent = source("absent");
    let _ = std::fs::remove_file(absent.join(lemonfiber_bundle::MANIFEST));
    let unreadable = source("unreadable");
    let _ = std::fs::write(
        unreadable.join(lemonfiber_bundle::MANIFEST),
        "not = [a manifest",
    );

    for at in [absent, unreadable] {
        let unpassed = unpassed(&at);
        assert!(
            matches!(&unpassed[..], [why] if why.contains("plugin.toml could not be read: ")),
            "{unpassed:?}"
        );
    }
}

#[test]
fn each_service_speaking_a_contract_is_held_to_the_pin_and_files_of_what_it_fronts() {
    let text = std::fs::read_to_string(
        Path::new(COPIES)
            .join(SPEAKER)
            .join(lemonfiber_bundle::MANIFEST),
    )
    .unwrap_or_default();
    let manifest = Manifest::from_toml(&text);
    assert!(manifest.is_ok(), "{manifest:?}");
    let Ok(manifest) = manifest else {
        return;
    };
    let speaking: Vec<_> = manifest
        .services
        .iter()
        .filter(|service| !service.speaks.is_empty())
        .collect();

    let speakers = manifest.speakers();

    assert_eq!(speakers.len(), speaking.len());
    assert!(speakers.len() < manifest.services.len());
    for (speaker, service) in speakers.iter().zip(speaking) {
        let upstream = manifest.upstream_of(service);
        assert_eq!(speaker.service, service.id);
        assert_eq!(speaker.speaks, service.speaks);
        assert_eq!(
            speaker.pinned,
            upstream.map(|one| format!("{}@{}", one.image, one.digest))
        );
        assert_eq!(
            speaker.files,
            upstream
                .map(|one| one.media_types.clone())
                .unwrap_or_default()
        );
    }
}
