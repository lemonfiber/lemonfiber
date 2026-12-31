use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::service::{Failure, SINCE};

use serde_json::Value;

use super::{
    answers, cases, declared_at, live, posted_at, Expect, Placeholder, REFUSES_WITHOUT_THE_KEY,
};
use crate::Contracted;

#[test]
fn a_capability_opens_with_an_unkeyed_case_and_has_one_per_operation() {
    let serve = crate::capabilities::media::serve::capability();
    let listed = cases(&serve);

    assert_eq!(listed.len(), serve.operations.len() + 1);
    assert!(listed
        .first()
        .is_some_and(|first| first.case == "refuses-without-the-key"
            && !first.keyed
            && first.live
            && first.expect == Expect::Status(&[401])));
    assert!(listed.iter().skip(1).all(|case| case.keyed
        && !case.live
        && case.expect == Expect::Conforms
        && case.case == format!("{}-answers", case.operation.name)));
}

/// An operation whose case asks what it must refuse is held to the refusal, under its key,
/// beside every other operation's answer.
#[test]
fn a_case_asking_what_an_operation_must_refuse_is_held_to_the_refusal() {
    let proxy = crate::capabilities::indexer::proxy::capability();
    let listed = cases(&proxy);

    assert!(listed.iter().any(|case| case.case == "solve-refuses"
        && case.keyed
        && !case.live
        && case.expect == Expect::Status(&[400])));
    assert!(listed
        .iter()
        .any(|case| case.case == "answers-answers" && case.expect == Expect::Conforms));
}

#[test]
fn a_case_held_to_statuses_names_them_and_one_held_to_its_contract_none() {
    assert_eq!(Expect::Status(&[401]).statuses(), [401]);
    assert!(Expect::Conforms.statuses().is_empty());
}

/// Install asks the running adapter only what it can ask without the key.
#[test]
fn install_asks_a_running_adapter_its_unkeyed_case_alone() {
    for capability in crate::capabilities::all() {
        assert_eq!(
            live(&capability)
                .iter()
                .map(|case| (case.case.as_str(), case.keyed))
                .collect::<Vec<_>>(),
            [(REFUSES_WITHOUT_THE_KEY, false)],
            "{}",
            capability.name
        );
    }
}

#[tokio::test]
async fn every_operation_reads_an_answer_as_the_client_does() {
    for capability in crate::capabilities::all() {
        for operation in &capability.operations {
            let refusing = Contracted::new(
                Fake::always(Answer::reply(418, "")),
                "http://adapter",
                "an-adapter",
                "k3y",
                std::sync::Arc::new(crate::Unwithheld("a test reads what its adapter answers")),
            );
            assert!(
                matches!(
                    operation.judged(&refusing).await,
                    Err(Failure::Refused { .. })
                ),
                "{}.{}",
                capability.name,
                operation.name
            );
        }
    }
    let serve = crate::capabilities::media::serve::capability();
    let signing_out = serve
        .operations
        .iter()
        .find(|operation| operation.name == "sign_out");
    let answering = Contracted::new(
        Fake::always(Answer::reply(204, "")),
        "http://adapter",
        "an-adapter",
        "k3y",
        std::sync::Arc::new(crate::Unwithheld("a test reads what its adapter answers")),
    );
    match signing_out {
        Some(operation) => assert!(operation.judged(&answering).await.is_ok()),
        None => unreachable!("media.serve signs a device out"),
    }
}

#[test]
fn a_placeholder_is_written_as_it_is_read_back() {
    for placeholder in [
        Placeholder::Minted,
        Placeholder::Certificate,
        Placeholder::Pinned,
        Placeholder::Upstream("password".to_owned()),
        Placeholder::MintedUpstream("password".to_owned()),
        Placeholder::answer("identity.source", 1, "invite", "/id"),
        Placeholder::answer("media.serve", 1, "mint", ""),
    ] {
        assert_eq!(
            Placeholder::read(&placeholder.written()),
            Some(placeholder.clone())
        );
        assert_eq!(String::from(placeholder.clone()), placeholder.written());
    }
    assert_eq!(Placeholder::Minted.written(), "{minted}");
    assert_eq!(Placeholder::Certificate.written(), "{certificate}");
    assert_eq!(Placeholder::Pinned.written(), "{certificate:sha256}");
    assert_eq!(
        Placeholder::answer("identity.source", 1, "invite", "/id").written(),
        "{identity.source@1/invite-answers#/id}"
    );
}

#[test]
fn a_string_that_is_not_exactly_one_placeholder_is_posted_as_written() {
    for text in [
        "minted",
        "{minted",
        "minted}",
        "{{minted}}",
        "{upstream:}",
        "{upstream:a:b}",
        "{minted:upstream:}",
        "{minted:other}",
        "{identity.source@1/invite-answers}",
        "{identity.source@x/invite-answers#/id}",
        "{@1/invite-answers#/id}",
        "{identity.source@1/#/id}",
        "{identity.source/invite-answers#/id}",
        "{identity.source@1invite-answers#/id}",
        "{identity.source@1/invite-answers#id}",
        "conformance-member",
    ] {
        assert_eq!(Placeholder::read(text), None, "{text}");
    }
}

/// Every string anywhere in `value`.
fn strings(value: &Value) -> Vec<&str> {
    match value {
        Value::String(text) => vec![text.as_str()],
        Value::Array(items) => items.iter().flat_map(strings).collect(),
        Value::Object(members) => members.values().flat_map(strings).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn every_case_asks_a_body_and_names_only_cases_asked_before_it() {
    let mut asked_before: Vec<String> = Vec::new();
    for capability in crate::capabilities::all() {
        for case in cases(&capability) {
            assert!(case.asks.is_object(), "{}/{}", capability.name, case.case);
            if case.case == REFUSES_WITHOUT_THE_KEY {
                assert_eq!(case.asks, Value::Object(serde_json::Map::new()));
            }
            for text in strings(&case.asks) {
                if let Some(Placeholder::Answered { case: named, .. }) = Placeholder::read(text) {
                    assert!(
                        asked_before.contains(&named),
                        "{}/{} names {named}, which is not asked before it",
                        capability.name,
                        case.case
                    );
                }
            }
            asked_before.push(format!(
                "{}@{}/{}",
                capability.name, capability.major, case.case
            ));
        }
    }
    assert!(asked_before.contains(&format!("media.serve@1/{}", answers("mint"))));
}

#[test]
fn a_curator_is_asked_the_cases_of_each_kind_it_files_and_no_other() {
    let curate = crate::capabilities::library::capability();
    let named = |files: &[&str]| -> Vec<String> {
        let files: Vec<String> = files.iter().map(|one| (*one).to_owned()).collect();
        super::filed(&curate, &files)
            .into_iter()
            .map(|case| case.case)
            .collect()
    };
    let films = named(&["movies"]);
    assert!(
        films.contains(&"lookup-answers-movies".to_owned()),
        "{films:?}"
    );
    assert!(films.contains(&"records-answers-movies".to_owned()));
    assert!(films.contains(&"register_root_folder-answers-movies".to_owned()));
    assert!(films.contains(&"download_clients-answers".to_owned()));
    assert!(!films
        .iter()
        .any(|case| case.ends_with("-tv") || case.ends_with("-music")));

    let music = named(&["music"]);
    assert!(
        music.contains(&"records-answers-music".to_owned()),
        "{music:?}"
    );
    assert!(!music.iter().any(|case| case.starts_with("lookup-answers")));

    let books = named(&["books"]);
    assert!(
        books.contains(&"register_root_folder-answers-books".to_owned()),
        "{books:?}"
    );
    assert!(books.contains(&"records-answers-books".to_owned()));
    assert!(!books.iter().any(|case| case.starts_with("lookup-answers")));

    let every = cases(&curate).len();
    assert_eq!(named(&["tv", "movies", "music", "books"]).len(), every);
}

#[test]
fn a_kind_bound_case_posts_its_own_kind() {
    let curate = crate::capabilities::library::capability();
    let asks = |case: &str| {
        cases(&curate)
            .into_iter()
            .find(|one| one.case == case)
            .map(|one| one.asks)
            .unwrap_or_default()
    };
    assert_eq!(
        asks("lookup-answers-movies").pointer("/kind"),
        Some(&Value::from("movies"))
    );
    assert_eq!(
        asks("lookup-answers-tv").pointer("/kind"),
        Some(&Value::from("tv"))
    );
    assert_eq!(
        asks("carry-answers-music").pointer("/sort"),
        Some(&Value::from("artist"))
    );
    assert_eq!(
        asks("register_root_folder-answers-music").pointer("/folder/media_type"),
        Some(&Value::from("music"))
    );
    assert_eq!(
        asks("carry-answers-books").pointer("/sort"),
        Some(&Value::from("author"))
    );
    assert_eq!(
        asks("register_root_folder-answers-books").pointer("/folder/media_type"),
        Some(&Value::from("books"))
    );
    assert_eq!(
        asks("register_download_client-answers").pointer("/client/protocol"),
        Some(&Value::from("sabnzbd"))
    );
}

#[test]
fn a_curator_of_music_or_books_is_asked_the_pipeline_reads_and_the_queue_at_the_minor_that_widened_them(
) {
    let curate = crate::capabilities::library::capability();
    let since = |case: &str| {
        cases(&curate)
            .into_iter()
            .find(|one| one.case == case)
            .map(|one| (one.since, one.asks.pointer("/kind").cloned()))
    };
    for operation in [
        "library",
        "find_items",
        "item_history",
        "item_queue",
        "item_parts",
        "stuck_items",
        "titles",
        "search",
        "probe_releases",
        "downloading",
        "unqueue",
        "grab",
    ] {
        let added = curate
            .operations
            .iter()
            .find(|one| one.name == operation)
            .map_or(0, |one| one.since);
        assert_eq!(
            since(&format!("{operation}-answers-music")),
            Some((3, Some(Value::from("music")))),
            "{operation}"
        );
        assert_eq!(
            since(&format!("{operation}-answers-books")),
            Some((3, Some(Value::from("books")))),
            "{operation}"
        );
        assert_eq!(
            since(&format!("{operation}-answers-tv")),
            Some((added, Some(Value::from("tv")))),
            "{operation}"
        );
    }
    for operation in ["lookup", "request", "add", "catalogued"] {
        assert_eq!(
            since(&format!("{operation}-answers-music")),
            None,
            "{operation}"
        );
    }
}

#[test]
fn a_curator_is_asked_to_upgrade_and_what_it_holds_below_its_cutoff_for_music_at_minor_four_and_never_for_books(
) {
    let curate = crate::capabilities::library::capability();
    let since = |case: &str| {
        cases(&curate)
            .into_iter()
            .find(|one| one.case == case)
            .map(|one| (one.since, one.asks.pointer("/kind").cloned()))
    };
    assert_eq!(
        since("search_upgrades-answers-tv"),
        Some((0, Some(Value::from("tv"))))
    );
    assert_eq!(
        since("search_upgrades-answers-music"),
        Some((4, Some(Value::from("music"))))
    );
    for kind in ["tv", "movies", "music"] {
        assert_eq!(
            since(&format!("cutoff_unmet-answers-{kind}")),
            Some((4, Some(Value::from(kind)))),
            "{kind}"
        );
    }
    for operation in ["search_upgrades", "cutoff_unmet"] {
        assert_eq!(
            since(&format!("{operation}-answers-books")),
            None,
            "{operation}"
        );
    }
}

#[test]
fn a_curator_is_asked_to_forget_a_download_client_it_does_not_hold_at_minor_five() {
    let curate = crate::capabilities::library::capability();
    let case = cases(&curate)
        .into_iter()
        .find(|one| one.case == "forget_download_client-answers")
        .map(|one| (one.since, one.asks));
    assert_eq!(case, Some((5, serde_json::json!({ "id": "0" }))));
}

#[test]
fn a_media_server_keeps_its_own_case_and_is_asked_each_other_kind_at_six_and_comics_at_seven() {
    let serve = crate::capabilities::media::capability();
    let listed = cases(&serve);
    let case = |name: &str| {
        listed.iter().find(|one| one.case == name).map(|one| {
            (
                one.since,
                one.media_type,
                one.asks.pointer("/kind").cloned(),
            )
        })
    };
    assert_eq!(
        case("has_item-answers"),
        Some((0, None, Some(Value::from("movies"))))
    );
    for kind in ["tv", "music", "books", "audiobooks", "podcasts"] {
        assert_eq!(
            case(&format!("has_item-answers-{kind}")),
            Some((6, Some(kind), Some(Value::from(kind)))),
            "{kind}"
        );
    }
    assert_eq!(
        case("has_item-answers-comics"),
        Some((7, Some("comics"), Some(Value::from("comics"))))
    );
    assert_eq!(case("has_item-answers-movies"), None);
}

#[test]
fn a_comic_server_is_asked_whether_it_holds_comics_and_books_and_no_other_kind() {
    let serve = crate::capabilities::media::capability();
    let asked: Vec<String> = super::filed(&serve, &["comics".to_owned(), "books".to_owned()])
        .into_iter()
        .filter(|one| one.operation.name == "has_item")
        .map(|one| one.case)
        .collect();
    assert_eq!(
        asked,
        [
            "has_item-answers",
            "has_item-answers-books",
            "has_item-answers-comics"
        ]
    );
}

#[test]
fn a_listening_server_is_asked_whether_it_holds_audiobooks_and_podcasts_and_no_other_kind() {
    let serve = crate::capabilities::media::capability();
    let asked: Vec<String> =
        super::filed(&serve, &["audiobooks".to_owned(), "podcasts".to_owned()])
            .into_iter()
            .filter(|one| one.operation.name == "has_item")
            .map(|one| one.case)
            .collect();
    assert_eq!(
        asked,
        [
            "has_item-answers",
            "has_item-answers-audiobooks",
            "has_item-answers-podcasts"
        ]
    );
}

#[test]
fn a_curator_is_asked_no_case_for_comics_audiobooks_or_podcasts() {
    let curate = crate::capabilities::library::capability();
    assert!(cases(&curate)
        .iter()
        .all(|one| !matches!(one.media_type, Some("comics" | "audiobooks" | "podcasts"))));
}

#[test]
fn a_curator_is_asked_its_files_and_to_delete_none_of_a_title_it_does_not_hold_for_each_kind_of_video_at_minor_nine(
) {
    let curate = crate::capabilities::library::capability();
    let asked: Vec<_> = cases(&curate)
        .into_iter()
        .filter(|one| one.case.starts_with("files-") || one.case.starts_with("delete_files-"))
        .map(|one| (one.case, one.since, one.asks))
        .collect();
    assert_eq!(
        asked,
        [
            (
                "files-answers-tv".to_owned(),
                9,
                serde_json::json!({ "kind": "tv", "id": "0" })
            ),
            (
                "files-answers-movies".to_owned(),
                9,
                serde_json::json!({ "kind": "movies", "id": "0" })
            ),
            (
                "delete_files-answers-tv".to_owned(),
                9,
                serde_json::json!({ "kind": "tv", "id": "0", "files": [] })
            ),
            (
                "delete_files-answers-movies".to_owned(),
                9,
                serde_json::json!({ "kind": "movies", "id": "0", "files": [] })
            ),
        ]
    );
}

/// What each case of the curator contract asking `operation` posts to an adapter declaring
/// `minor`.
fn posted_to(minor: u32, operation: &str) -> Vec<Value> {
    asked_of(
        &crate::capabilities::library::capability(),
        minor,
        operation,
    )
}

/// What each case of `capability` asking `operation` posts to an adapter declaring `minor`.
fn asked_of(capability: &crate::Capability, minor: u32, operation: &str) -> Vec<Value> {
    declared_at(capability, minor)
        .operations
        .into_iter()
        .filter(|one| one.name == operation)
        .flat_map(|one| {
            std::iter::once(one.asks).chain(one.filed.into_iter().map(|filed| filed.asks))
        })
        .collect()
}

#[test]
fn a_curator_below_minor_ten_is_posted_no_completed_folder_and_one_at_ten_is() {
    for operation in ["register_download_client", "update_download_client"] {
        let below = posted_to(9, operation);
        let at = posted_to(10, operation);

        assert!(
            !below.is_empty()
                && below
                    .iter()
                    .all(|asks| asks.pointer("/client/category").is_some()
                        && asks.pointer("/client/completed").is_none()),
            "{operation}: {below:?}"
        );
        assert!(
            !at.is_empty()
                && at.iter().all(|asks| asks
                    .pointer("/client/completed")
                    .is_some_and(Value::is_string)),
            "{operation}: {at:?}"
        );
    }
}

/// A decline service below minor `2` is posted how a claimed account is told, and one at it is
/// posted the invitations without.
#[test]
fn a_field_that_may_be_left_out_from_a_minor_is_posted_below_it_and_left_out_at_it() {
    let decline = crate::capabilities::invite::decline::capability();
    for (minor, posted) in [(0, true), (1, true), (2, false)] {
        let asks = asked_of(&decline, minor, "apply_invitations");
        assert!(!asks.is_empty());
        for one in asks {
            assert!(one.pointer("/invitations/invitations/0").is_some(), "{one}");
            let told = one.pointer("/invitations/claimed").is_some();
            assert_eq!(told, posted, "{minor}: {one}");
        }
    }
}

#[test]
fn a_case_keeps_every_field_its_schema_does_not_date_after_the_minor() {
    let schema = serde_json::json!({
        "$defs": {
            "Item": { "properties": { "old": {}, "new": { SINCE: 3 } } }
        },
        "properties": {
            "items": { "items": { "$ref": "#/$defs/Item" } },
            "plain": { "type": "array" },
            "either": { "anyOf": [{ "type": "null" }, { "$ref": "#/$defs/Item" }] },
            "name": { "type": "string" }
        }
    });
    let asks = serde_json::json!({
        "items": [{ "old": 1, "new": 2 }],
        "plain": [{ "new": 2 }],
        "either": { "old": 1, "new": 2 },
        "name": "named",
        "unknown": { "new": 2 }
    });

    assert_eq!(
        posted_at(&asks, &schema, &schema, 2),
        serde_json::json!({
            "items": [{ "old": 1 }],
            "plain": [{ "new": 2 }],
            "either": { "old": 1 },
            "name": "named",
            "unknown": { "new": 2 }
        })
    );
    assert_eq!(posted_at(&asks, &schema, &schema, 3), asks);
}

#[test]
fn a_curator_below_minor_eleven_is_posted_its_ids_as_integers_and_one_at_eleven_as_text() {
    for operation in [
        "item_history",
        "item_queue",
        "item_parts",
        "held_title",
        "search",
        "remove",
        "unqueue",
        "grab",
        "files",
        "delete_files",
    ] {
        let ids = |minor: u32| -> Vec<Option<Value>> {
            posted_to(minor, operation)
                .iter()
                .map(|asks| asks.get("id").cloned())
                .collect()
        };
        let below = ids(10);
        let at = ids(11);
        assert!(
            !below.is_empty() && below.iter().all(|id| *id == Some(serde_json::json!(0))),
            "{operation}: {below:?}"
        );
        assert!(
            !at.is_empty() && at.iter().all(|id| *id == Some(serde_json::json!("0"))),
            "{operation}: {at:?}"
        );
    }
}

#[test]
fn a_finder_below_minor_three_is_posted_its_items_ids_as_integers_and_one_at_three_as_text() {
    let finder = crate::capabilities::subtitles::fetch::capability();
    for (operation, at) in [
        ("fetch", "/item/id"),
        ("placed", "/item/id"),
        ("forget", "/item/id"),
        ("flag", "/flag/item/id"),
    ] {
        let ids = |minor: u32| -> Vec<Option<Value>> {
            asked_of(&finder, minor, operation)
                .iter()
                .map(|asks| asks.pointer(at).cloned())
                .collect()
        };
        let below = ids(2);
        let at_three = ids(3);
        assert!(
            !below.is_empty() && below.iter().all(|id| *id == Some(serde_json::json!(0))),
            "{operation}: {below:?}"
        );
        assert!(
            !at_three.is_empty()
                && at_three
                    .iter()
                    .all(|id| *id == Some(serde_json::json!("0"))),
            "{operation}: {at_three:?}"
        );
    }
}

#[test]
fn a_value_is_posted_as_text_only_where_its_schema_took_text_by_the_minor() {
    let schema = serde_json::json!({
        "$defs": {
            "Widened": { "anyOf": [{ "type": "string", SINCE: 3 }, { "type": "integer" }] },
            "Text": { "anyOf": [{ "type": "string" }, { "type": "integer" }] },
            "Late": { "anyOf": [{ "type": "string", SINCE: 3 }, { "type": "integer", SINCE: 3 }] }
        },
        "properties": {
            "widened": { "$ref": "#/$defs/Widened" },
            "named": { "$ref": "#/$defs/Widened" },
            "text": { "$ref": "#/$defs/Text" },
            "late": { "$ref": "#/$defs/Late" },
            "plain": { "type": "string" },
            "each": { "items": { "$ref": "#/$defs/Widened" } }
        }
    });
    let asks = serde_json::json!({
        "widened": "7",
        "named": "an-album",
        "text": "7",
        "late": "7",
        "plain": "7",
        "each": ["8", "9"]
    });

    assert_eq!(
        posted_at(&asks, &schema, &schema, 2),
        serde_json::json!({
            "widened": 7,
            "named": "an-album",
            "text": "7",
            "late": "7",
            "plain": "7",
            "each": [8, 9]
        })
    );
    assert_eq!(posted_at(&asks, &schema, &schema, 3), asks);
}

/// A step posts what its operation's own case does: no field its adapter's minor lacks.
#[test]
fn a_step_posts_no_field_added_after_the_declared_minor() {
    let mut curate = crate::capabilities::library::capability();
    let registering = "register_download_client";
    let asks = curate
        .operations
        .iter()
        .find(|one| one.name == registering)
        .map(|one| one.asks.clone())
        .unwrap_or_default();
    for (case, operation) in [("registers", registering), ("asks", "wanting")] {
        curate.steps.push(crate::Step {
            case,
            operation,
            asks: asks.clone(),
            since: 0,
            shows: None,
        });
    }
    let posted = |minor| {
        declared_at(&curate, minor)
            .steps
            .into_iter()
            .find(|step| step.case == "registers")
            .map(|step| step.asks)
    };

    assert!(
        posted(9).is_some_and(|asks| asks.pointer("/client/completed").is_none()
            && asks.pointer("/client/category").is_some())
    );
    assert_eq!(posted(10), Some(asks));
}
