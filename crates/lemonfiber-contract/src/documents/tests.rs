use std::path::Path;

use super::{conformance, files, path_item, DIRECTORY};

/// The committed documents are exactly what the types generate: run `just capability-contracts`
/// after changing a capability.
#[test]
fn the_committed_documents_are_what_the_types_generate() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(DIRECTORY);
    let generated = files();
    for (path, text) in &generated {
        let committed = std::fs::read_to_string(root.join(path)).unwrap_or_default();
        assert_eq!(
            &committed, text,
            "{path} is stale: run just capability-contracts"
        );
    }
    let mut committed: Vec<String> = Vec::new();
    collect(&root, &root, &mut committed);
    committed.retain(|path| path != crate::released::RELEASED);
    committed.sort();
    let mut expected: Vec<String> = generated.into_iter().map(|(path, _)| path).collect();
    expected.sort();
    assert_eq!(
        committed, expected,
        "a committed document no capability generates"
    );
}

/// Every file under `dir`, as a path relative to `root`.
fn collect(root: &Path, dir: &Path, into: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(root, &path, into);
        } else if let Ok(relative) = path.strip_prefix(root) {
            into.push(relative.to_string_lossy().into_owned());
        }
    }
}

#[test]
fn every_operation_is_a_keyed_post_with_its_refusals() {
    for capability in crate::capabilities::all() {
        let document = super::openapi(&capability);
        for operation in &capability.operations {
            let escaped = operation.path().replace('~', "~0").replace('/', "~1");
            assert_eq!(
                document.pointer(&format!("/paths/{escaped}/$ref")),
                Some(&serde_json::json!(format!(
                    "operations/{}.json",
                    operation.name
                )))
            );
            let item = super::path_item(operation);
            let at = |inner: &str| item.pointer(&format!("/post{inner}")).cloned();
            assert_eq!(at("/operationId"), Some(operation.name.into()));
            assert_eq!(at("/security/0/key"), Some(serde_json::json!([])));
            for status in ["200", "204", "400", "401", "404", "500", "502", "503"] {
                assert!(
                    at(&format!("/responses/{status}")).is_some_and(|answer| answer.is_object()),
                    "{status}"
                );
            }
        }
    }
}

#[test]
fn every_operation_has_a_case_and_every_adapter_refuses_a_call_without_its_key() {
    for capability in crate::capabilities::all() {
        let listed = super::conformance(&capability);
        let cases = listed
            .get("cases")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default();
        let asked: usize = capability
            .operations
            .iter()
            .map(|operation| operation.filed.len() + usize::from(operation.asks_its_own_case()))
            .sum();
        assert_eq!(cases.len(), asked + capability.steps.len() + 1);
        assert!(cases
            .iter()
            .filter(|case| case.get("media_type").is_some())
            .all(|case| case
                .pointer("/case")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|named| named.contains("-answers-"))));
        assert!(cases.iter().any(|case| {
            case.pointer("/keyed") == Some(&serde_json::Value::Bool(false))
                && case.pointer("/expect/status/0") == Some(&serde_json::json!(401))
        }));
    }
}

/// No generated file grows past the line cap, however many operations a capability carries.
#[test]
fn no_document_is_longer_than_the_line_cap() {
    for (path, text) in files() {
        assert!(
            text.lines().count() <= 1000,
            "{path} is {} lines",
            text.lines().count()
        );
    }
}

#[test]
fn the_index_holds_each_capabilitys_index_by_its_digest_and_that_every_file_of_it() {
    let generated: std::collections::BTreeMap<String, String> = files().into_iter().collect();
    let read = |path: &str| {
        generated
            .get(path)
            .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok())
            .unwrap_or_default()
    };
    let listed = read("index.json");
    let entries = listed
        .get("capabilities")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    assert_eq!(entries.len(), crate::capabilities::all().len());
    let mut held = vec!["index.json".to_owned()];
    for entry in &entries {
        let own = entry
            .get("index")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        assert_eq!(
            entry.get("sha256").and_then(serde_json::Value::as_str),
            generated
                .get(own)
                .map(|text| super::digest(text))
                .as_deref()
        );
        held.push(own.to_owned());
        for file in read(own)
            .get("files")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
        {
            let path = file
                .get("path")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            assert_eq!(
                file.get("sha256").and_then(serde_json::Value::as_str),
                generated
                    .get(path)
                    .map(|text| super::digest(text))
                    .as_deref()
            );
            held.push(path.to_owned());
        }
    }
    held.sort();
    assert_eq!(held, generated.keys().cloned().collect::<Vec<_>>());
}

/// An operation's answer bound is published with it, and a picture's is larger than the
/// default because it carries the picture's bytes.
#[test]
fn an_operation_publishes_the_bound_its_answer_is_held_to() {
    let largest = |name: &str| {
        crate::capabilities::media::serve::capability()
            .operations
            .iter()
            .find(|operation| operation.name == name)
            .and_then(|operation| {
                path_item(operation)
                    .get("post")
                    .and_then(|post| post.get("x-lemonfiber-largest"))
                    .cloned()
            })
    };
    assert_eq!(largest("title"), Some(crate::client::LARGEST.into()));
    assert!(largest("picture")
        .and_then(|bound| bound.as_u64())
        .is_some_and(|bound| bound > 2 * 1024 * 1024 * 4 / 3));
}

#[test]
fn an_operation_publishes_how_long_its_answer_is_awaited() {
    let deadline = |capability: crate::Capability, name: &str| {
        capability
            .operations
            .iter()
            .find(|operation| operation.name == name)
            .and_then(|operation| {
                path_item(operation)
                    .get("post")
                    .and_then(|post| post.get("x-lemonfiber-deadline"))
                    .and_then(serde_json::Value::as_u64)
            })
    };
    let solver = crate::capabilities::indexer::proxy::capability;
    assert_eq!(
        deadline(solver(), "answers"),
        Some(crate::client::DEADLINE.as_secs())
    );
    assert!(deadline(solver(), "solve")
        .is_some_and(|seconds| seconds > crate::client::DEADLINE.as_secs()));
}

/// Where an answer holds a credential the upstream issues is published with its operation,
/// and an operation whose answer holds none publishes nothing about it.
#[test]
fn an_operation_publishes_where_its_answer_holds_a_credential() {
    let mut secret = Vec::new();
    for capability in crate::capabilities::all() {
        for operation in &capability.operations {
            if let Some(pointers) = path_item(operation)
                .get("post")
                .and_then(|post| post.get("x-lemonfiber-secret"))
            {
                secret.push((
                    crate::spoken(capability.name, capability.major),
                    operation.name,
                    pointers.clone(),
                ));
            }
        }
    }
    assert_eq!(
        secret,
        vec![
            (
                "indexer.source@1".to_owned(),
                "torznab",
                serde_json::json!(["/api_key"])
            ),
            (
                "identity.source@1".to_owned(),
                "whoever",
                serde_json::json!(["/token"])
            ),
            (
                "identity.source@1".to_owned(),
                "signed_by_code",
                serde_json::json!(["/token"])
            ),
            (
                "media.serve@1".to_owned(),
                "signed_in",
                serde_json::json!([""])
            ),
            ("media.serve@1".to_owned(), "mint", serde_json::json!([""])),
        ]
    );
}

/// Only an operation answering when what it applied is in force publishes that it may
/// answer that it is in force once the upstream restarts.
#[test]
fn only_an_operation_saying_when_it_is_in_force_publishes_a_reset() {
    let mut resetting = Vec::new();
    for capability in crate::capabilities::all() {
        for operation in &capability.operations {
            if path_item(operation)
                .pointer(&format!("/post/responses/{}", crate::wire::RESET))
                .is_some()
            {
                resetting.push((
                    crate::spoken(capability.name, capability.major),
                    operation.name,
                ));
            }
        }
    }
    let spoken = |capability: &str| crate::spoken(capability, 1);
    assert_eq!(
        resetting,
        vec![
            (spoken("network.egress-guard"), "secure"),
            (spoken("media.serve"), "serve_tls"),
            (spoken("proxy.front"), "apply"),
            (spoken("proxy.front"), "reload"),
            (spoken("quality.sync"), "apply"),
            (spoken("archive.extract"), "watch"),
            (spoken("owner.claim"), "claim"),
        ]
    );
}

/// Each conformance case of `capability` publishes the latest minor of those its operation,
/// the media type it files and the step it is were added at.
fn every_case_publishes_its_minor(capability: &crate::Capability) {
    let listed = conformance(capability);
    let cases = listed
        .get("cases")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    assert!(!cases.is_empty(), "{}", capability.name);
    for case in cases {
        let operation = case.get("operation").and_then(serde_json::Value::as_str);
        let media_type = case.get("media_type").and_then(serde_json::Value::as_str);
        let named = case.get("case").and_then(serde_json::Value::as_str);
        let since = capability
            .operations
            .iter()
            .find(|one| Some(one.name) == operation)
            .map(|one| {
                let filed = one
                    .filed
                    .iter()
                    .find(|filed| Some(filed.media_type) == media_type)
                    .map_or(0, |filed| filed.since);
                let step = capability
                    .steps
                    .iter()
                    .find(|step| Some(step.case) == named)
                    .map_or(0, |step| step.since);
                u64::from(one.since.max(filed).max(step))
            });
        assert_eq!(case.get("since").and_then(serde_json::Value::as_u64), since);
    }
}

/// Every operation added after its contract's major was published.
const ADDED: [(&str, &str); 81] = [
    ("download.usenet@1", "set_provider"),
    ("library.curate@1", "forget_download_client"),
    ("library.curate@1", "cutoff_unmet"),
    ("library.curate@1", "custom_formats"),
    ("library.curate@1", "remove_custom_format"),
    ("library.curate@1", "matched"),
    ("library.curate@1", "files"),
    ("library.curate@1", "delete_files"),
    ("library.curate@1", "catalogued"),
    ("library.curate@1", "titles"),
    ("library.curate@1", "held_title"),
    ("library.curate@1", "request"),
    ("library.curate@1", "search"),
    ("library.curate@1", "remove"),
    ("library.curate@1", "downloading"),
    ("library.curate@1", "unqueue"),
    ("library.curate@1", "grab"),
    ("library.curate@1", "events"),
    ("indexer.search@1", "proxies"),
    ("indexer.search@1", "add_proxy"),
    ("indexer.search@1", "feeds"),
    ("indexer.search@1", "add_indexer"),
    ("indexer.search@1", "remove_indexer"),
    ("indexer.pull@1", "pull"),
    ("subtitles.fetch@1", "languages"),
    ("subtitles.fetch@1", "held_languages"),
    ("subtitles.fetch@1", "providers"),
    ("subtitles.fetch@1", "use_providers"),
    ("subtitles.fetch@1", "fetch"),
    ("subtitles.fetch@1", "missing"),
    ("subtitles.fetch@1", "placed"),
    ("subtitles.fetch@1", "flag"),
    ("subtitles.fetch@1", "forget"),
    ("request.intake@1", "owner_due"),
    ("request.intake@1", "fulfilment_target_filing"),
    ("request.intake@1", "refile_fulfilment_target"),
    ("request.intake@1", "minted_as"),
    ("request.intake@1", "owned"),
    ("request.intake@1", "end_sessions"),
    ("request.intake@1", "follow_arrivals"),
    ("request.intake@1", "may_ask"),
    ("request.intake@1", "route_out"),
    ("request.intake@1", "set_route_out"),
    ("identity.source@1", "reset"),
    ("identity.source@1", "unhold"),
    ("identity.source@1", "passwords_changed"),
    ("identity.source@1", "opens_without_password"),
    ("identity.source@1", "lock_after"),
    ("identity.source@1", "sign_in_by_code"),
    ("identity.source@1", "signed_by_code"),
    ("media.serve@1", "approve_code"),
    ("media.serve@1", "astray"),
    ("media.serve@1", "account"),
    ("media.serve@1", "listed_as"),
    ("media.serve@1", "allow_origins"),
    ("media.serve@1", "events"),
    ("media.serve@1", "sessions"),
    ("media.serve@1", "played"),
    ("media.serve@1", "last_played"),
    ("media.serve@1", "channels"),
    ("media.serve@1", "guide"),
    ("media.serve@1", "tune"),
    ("media.serve@1", "untune"),
    ("quality.sync@1", "intended"),
    ("stream.guard@1", "tried"),
    ("invite.decline@1", "claim"),
    ("invite.decline@1", "claims"),
    ("invite.decline@1", "locks"),
    ("status.watch@1", "provision_all"),
    ("torrent.crossseed@1", "test_match"),
    ("torrent.crossseed@1", "test_file"),
    ("release.announce@1", "test_line"),
    ("release.announce@1", "choices"),
    ("release.announce@1", "use_filters"),
    ("release.announce@1", "switch_original"),
    ("music.curate@1", "remove"),
    ("music.curate@1", "files"),
    ("books.curate@1", "remove"),
    ("books.curate@1", "files"),
    ("owner.claim@1", "claimed_by"),
    ("owner.claim@1", "opt_out"),
];

/// Every operation publishes the minor it was added at, each of its cases the later of that
/// and the minor its media type was added at, and the operations added after their major
/// are exactly these.
#[test]
fn every_operation_publishes_the_minor_it_was_added_at() {
    let mut added = Vec::new();
    for capability in crate::capabilities::all() {
        for operation in &capability.operations {
            let published = path_item(operation)
                .pointer("/post/x-lemonfiber-since")
                .and_then(serde_json::Value::as_u64);
            assert_eq!(
                published,
                Some(u64::from(operation.since)),
                "{}",
                operation.name
            );
            if operation.since > 0 {
                added.push((
                    crate::spoken(capability.name, capability.major),
                    operation.name,
                ));
            }
        }
        every_case_publishes_its_minor(&capability);
    }
    assert_eq!(
        added,
        ADDED.map(|(contract, operation)| (contract.to_owned(), operation))
    );
}
