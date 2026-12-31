use lemonfiber_fixtures::scratch::Scratch;

use super::{asked, reached_by, Came, NEEDED};
use crate::app::{Command, Shown, Viewing};
use crate::test_support::{a_placed, an_installed};
use crate::wiring::{Chosen, Fillers};

/// What the shipped stack reaches with its media server moved into an adapter speaking
/// `speaks`.
fn declaring(tag: &str, speaks: &[&str]) -> Vec<String> {
    let project = Scratch::new(&format!("needing-{tag}"));
    let mut placed = a_placed(
        "plex-adapter",
        &["identity.source", "media.serve"],
        Some(8080),
    );
    placed.speaks = speaks.iter().map(|one| (*one).to_owned()).collect();
    let installed = [an_installed("plex", vec![placed])];
    let chosen = Chosen::read(Some("identity.source=plex-adapter"));
    let fillers = crate::test_support::stack()
        .manifest()
        .map(|manifest| Fillers::of(&manifest, &installed, &chosen, Some(&project)))
        .unwrap_or_default();
    reached_by(&fillers)
}

#[test]
fn a_media_server_naming_no_minor_reaches_no_operation_gained_after_the_first() {
    assert_eq!(
        declaring("bare", &["identity.source@1", "media.serve@1"]),
        Vec::<String>::new()
    );
}

#[test]
fn a_media_server_declaring_the_minor_an_operation_arrived_at_reaches_it() {
    assert_eq!(
        declaring("reached", &["identity.source@1", "media.serve@1.9"]),
        ["media.serve@1/approve_code"]
    );
    assert_eq!(
        declaring("short", &["identity.source@1", "media.serve@1.8"]),
        Vec::<String>::new()
    );
}

#[test]
fn a_stack_nothing_fills_reaches_nothing() {
    assert_eq!(reached_by(&Fillers::default()), Vec::<String>::new());
}

#[test]
fn letting_a_device_in_asks_the_media_servers_approve_code_at_the_minor_it_arrived_at() {
    let approving = Command::Viewing(Viewing::ApproveDevice {
        member: "ada".to_owned(),
        code: Shown("482913".to_owned()),
    });

    let needed = approving.needed_operation();

    assert_eq!(
        needed.map(|one| (one.named(), one.from)),
        Some(("media.serve@1/approve_code".to_owned(), 9))
    );
    assert_eq!(Command::Seed.needed_operation(), None);
}

/// Every minor `node`, a schema, says the field `name`, or a form of it, was added at.
fn minors(node: &serde_json::Value, name: &str) -> Vec<u64> {
    let of = |described: &serde_json::Value| {
        let forms = described.get("anyOf").and_then(serde_json::Value::as_array);
        std::iter::once(described)
            .chain(forms.into_iter().flatten())
            .filter_map(|one| one.get(crate::ports::service::SINCE))
            .filter_map(serde_json::Value::as_u64)
            .collect::<Vec<_>>()
    };
    let own = node
        .get("properties")
        .and_then(|fields| fields.get(name))
        .map(of)
        .unwrap_or_default();
    let beneath: Vec<u64> = match node {
        serde_json::Value::Object(fields) => fields
            .values()
            .flat_map(|beneath| minors(beneath, name))
            .collect(),
        _ => Vec::new(),
    };
    own.into_iter().chain(beneath).collect()
}

#[test]
fn every_entry_came_to_its_contract_at_the_minor_it_names() {
    let published = lemonfiber_contract::capabilities::all();
    for needed in NEEDED {
        let operation = published
            .iter()
            .filter(|one| one.name == needed.capability && one.major == needed.major)
            .flat_map(|one| &one.operations)
            .find(|one| one.name == needed.operation);
        let came = operation.map(|one| match needed.came {
            Came::Whole => vec![u64::from(one.since)],
            Came::Field(name) | Came::Spare(name) => minors(one.asked.as_value(), name),
        });
        assert!(
            needed.from > 0 && came.is_some_and(|came| came.contains(&u64::from(needed.from))),
            "{} at minor {}",
            needed.named(),
            needed.from
        );
    }
}

/// The lowest minor asked of a service speaking `spoken`, stating it offers `offered` where it
/// states anything, and the operation of everything gone without.
fn least(spoken: &str, offered: Option<&[&str]>) -> (u32, Vec<&'static str>) {
    let offered = offered.map(|names| lemonfiber_contract::offering::Offered {
        operations: names.iter().map(|one| (*one).to_owned()).collect(),
        ..Default::default()
    });
    let Some(declared) = lemonfiber_contract::declared(spoken) else {
        unreachable!("{spoken} names a contract")
    };
    let (minor, without) = asked(declared, offered.as_ref());
    (minor, without.iter().map(|one| one.operation).collect())
}

/// A field an act is refused without asks for its minor, whatever the service declares.
#[test]
fn a_field_an_act_needs_asks_for_the_minor_it_came_at() {
    for spoken in ["identity.source@1", "identity.source@1.4"] {
        assert_eq!(least(spoken, None), (3, Vec::new()), "{spoken}");
    }
    assert_eq!(least("invite.decline@1.1", None), (2, Vec::new()));
    assert_eq!(least("subtitles.fetch@1", None), (3, Vec::new()));
    for spoken in ["identity.source@2", "made.up@1"] {
        assert_eq!(least(spoken, None), (0, Vec::new()), "{spoken}");
    }
}

/// A field left out where a service does not reach it asks for nothing, and is named.
#[test]
fn a_field_that_is_left_out_asks_for_no_minor() {
    let left_out = vec!["register_download_client"];
    assert_eq!(least("library.curate@1", None), (0, left_out));
    assert_eq!(least("library.curate@1.10", None), (0, Vec::new()));
}

/// An operation a service does not reach, or states it does not offer, is gone without, and
/// no field of it asks for a minor.
#[test]
fn an_operation_gone_without_asks_for_no_minor_and_neither_does_a_field_of_it() {
    let all = vec!["feeds", "add_indexer", "remove_indexer"];
    assert_eq!(least("indexer.search@1", None), (0, all));
    assert_eq!(
        least("indexer.search@1.3", None),
        (5, vec!["remove_indexer"])
    );
    assert_eq!(
        least("indexer.search@1.4", Some(&["feeds"])),
        (0, vec!["add_indexer", "remove_indexer"])
    );
    assert_eq!(
        least("media.serve@1.3", None),
        (0, vec!["approve_code", "sessions", "last_played"])
    );
}
