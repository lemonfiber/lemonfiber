use std::path::{Path, PathBuf};

use super::{NOTHING_SPOKEN, unpassed, unsaid};
use crate::Manifest;
use lemonfiber_contract::adapter::About;
use lemonfiber_contract::{Offered, Offers};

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

/// A copy of [`SPEAKER`]'s source whose adapter's manifest says it speaks `speaks`.
fn speaking(tag: &str, speaks: &str) -> PathBuf {
    let at = source(tag);
    let manifest = at.join(lemonfiber_bundle::MANIFEST);
    let text = std::fs::read_to_string(&manifest).unwrap_or_default();
    assert_eq!(
        text.lines()
            .filter(|line| line.starts_with("speaks "))
            .count(),
        1
    );
    let respoken: Vec<String> = text
        .lines()
        .map(|line| {
            if line.starts_with("speaks ") {
                format!("speaks = {speaks}")
            } else {
                line.to_owned()
            }
        })
        .collect();
    let _ = std::fs::write(&manifest, respoken.join("\n") + "\n");
    at
}

/// What [`SPEAKER`]'s adapter says it is, speaking `speaks` and offering nothing.
fn said(speaks: &[&str]) -> About {
    About {
        speaks: speaks.iter().map(ToString::to_string).collect(),
        offers: Offers::new(),
        upstream: String::new(),
        releases: Vec::new(),
    }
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

#[test]
fn a_contract_spoken_of_which_no_recording_was_read_is_named_after_its_cases() {
    let at = source("unread");
    let _ = std::fs::remove_dir_all(at.join("conformance"));

    let unpassed = unpassed(&at);

    assert!(unpassed.len() > 1, "{unpassed:?}");
    assert_eq!(
        unpassed.last().map(String::as_str),
        Some(
            "archive.extract@1 — spoken by unpackerr-adapter, and no recording of it was read \
             and passed"
        )
    );
    assert!(
        unpassed
            .iter()
            .rev()
            .skip(1)
            .all(|case| case.ends_with(" — no recording answers it")),
        "{unpassed:?}"
    );
}

#[test]
fn a_name_spoken_that_no_published_contract_is_named_is_named() {
    let at = speaking(
        "unpublished",
        r#"["archive.extract@1", "nothing.such@1", "archive.extract"]"#,
    );

    assert_eq!(
        unpassed(&at),
        [
            "nothing.such@1 — spoken by unpackerr-adapter, and no published contract is named so",
            "archive.extract — spoken by unpackerr-adapter, and no published contract is named so",
        ]
    );
}

#[test]
fn a_manifest_in_which_no_service_speaks_a_contract_says_nothing_was_judged() {
    let at = speaking("silent", "[]");
    let _ = std::fs::remove_dir_all(at.join("conformance"));

    assert_eq!(unpassed(&at), [NOTHING_SPOKEN]);
}

#[test]
fn an_adapter_saying_it_speaks_what_its_service_declares_departs_in_nothing() {
    assert_eq!(
        unsaid(
            &source("said"),
            "unpackerr-adapter",
            &said(&["archive.extract@1"])
        ),
        Vec::<String>::new()
    );
}

#[test]
fn an_adapter_saying_it_speaks_otherwise_than_its_service_declares_is_named_with_both() {
    for speaks in [
        &["archive.extract@1.1"][..],
        &[][..],
        &["archive.extract@1", "nothing.such@1"][..],
    ] {
        let unsaid = unsaid(&source("unsaid"), "unpackerr-adapter", &said(speaks));
        let quoted: Vec<String> = speaks.iter().map(|one| format!("{one:?}")).collect();
        assert_eq!(
            unsaid,
            [format!(
                "it says it speaks {{{}}}, and its manifest says {{\"archive.extract@1\"}}",
                quoted.join(", ")
            )],
            "{speaks:?}"
        );
    }
}

#[test]
fn a_service_the_manifest_does_not_declare_or_that_speaks_nothing_is_named() {
    let at = source("unsaid-service");

    assert_eq!(
        unsaid(&at, "nothing", &said(&["archive.extract@1"])),
        ["plugin.toml declares no service nothing"]
    );
    assert_eq!(
        unsaid(&at, "unpackerr", &said(&[])),
        ["service unpackerr speaks no contract"]
    );
}

#[test]
fn an_adapter_whose_manifest_cannot_be_read_is_named_with_why() {
    let at = source("unsaid-absent");
    let _ = std::fs::remove_file(at.join(lemonfiber_bundle::MANIFEST));

    let unsaid = unsaid(&at, "unpackerr-adapter", &said(&["archive.extract@1"]));

    assert!(
        matches!(&unsaid[..], [why] if why.contains("plugin.toml could not be read: ")),
        "{unsaid:?}"
    );
}

/// What the adapter says it offers has to be what its manifest holds, and where it is not the
/// text the manifest has to hold follows; put there, nothing departs.
#[test]
fn an_adapter_offering_otherwise_than_its_manifest_says_is_named_with_what_it_has_to_say() {
    let at = source("offers");
    let offers = Offers::from([(
        "archive.extract@1".to_owned(),
        Offered {
            operations: ["watch", "working"].map(str::to_owned).into(),
            unshown: [("watch".to_owned(), "it needs \"a\" licence".to_owned())].into(),
        },
    )]);
    let about = About {
        offers,
        ..said(&["archive.extract@1"])
    };

    let unsaid_first = unsaid(&at, "unpackerr-adapter", &about);

    assert_eq!(
        unsaid_first.first().map(String::as_str),
        Some(
            "it does not say of \"archive.extract@1\" what its manifest does: it alone offers \
             [\"watch\", \"working\"], and its manifest alone []"
        )
    );
    assert_eq!(unsaid_first.len(), 2, "{unsaid_first:?}");

    let manifest = at.join(lemonfiber_bundle::MANIFEST);
    let text = std::fs::read_to_string(&manifest).unwrap_or_default();
    let table = unsaid_first.last().cloned().unwrap_or_default();
    let (before, after) = beneath_the_speaker(&text);
    let _ = std::fs::write(&manifest, format!("{before}\n{table}\n{after}"));
    assert_eq!(
        unsaid(&at, "unpackerr-adapter", &about),
        Vec::<String>::new()
    );

    let otherwise = said(&["archive.extract@1"]);
    assert_eq!(
        unsaid(&at, "unpackerr-adapter", &otherwise)
            .first()
            .map(String::as_str),
        Some(
            "it does not say of \"archive.extract@1\" what its manifest does: it alone offers [], and \
             its manifest alone [\"watch\", \"working\"]"
        )
    );
}

/// `text` parted at the end of the table of the service that speaks.
fn beneath_the_speaker(text: &str) -> (&str, &str) {
    let speaks = text.find("\nspeaks ").unwrap_or_default();
    let ends = text
        .get(speaks..)
        .and_then(|rest| rest.find("\n["))
        .map_or(text.len(), |at| speaks + at);
    text.split_at(ends)
}
