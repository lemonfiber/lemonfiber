use super::{IndexerAdded, IndexerProtocol, IndexerRemoved, TorznabApi, TorznabIndexer};

#[test]
fn an_api_written_for_a_reader_withholds_its_key() {
    let api = TorznabApi {
        url: "http://trackarr:3000/api/torznab".to_owned(),
        api_key: "the-sources-own-key".to_owned(),
        categories: vec![2000, 5000],
    };
    let written = format!("{api:?}");
    assert!(!written.contains("the-sources-own-key"), "{written}");
    assert!(
        written.contains("http://trackarr:3000/api/torznab"),
        "{written}"
    );
}

#[test]
fn an_indexer_written_for_a_reader_withholds_its_key() {
    let indexer = TorznabIndexer {
        dry_run: false,
        name: "Trackarr".to_owned(),
        url: "http://trackarr:3000/api/torznab".to_owned(),
        api_key: "the-sources-own-key".to_owned(),
        categories: vec![5000],
        tag: "lemonfiber-source".to_owned(),
        rekey: false,
        protocol: IndexerProtocol::Torrent,
    };
    let written = format!("{indexer:?}");
    assert!(!written.contains("the-sources-own-key"), "{written}");
    assert!(written.contains("Trackarr"), "{written}");
}

#[test]
fn an_indexer_is_written_with_rekey_only_where_it_is_asked() {
    let kept = TorznabIndexer {
        dry_run: false,
        name: "Trackarr".to_owned(),
        url: "http://trackarr:3000/api/torznab".to_owned(),
        api_key: "the-sources-own-key".to_owned(),
        categories: vec![5000],
        tag: "lemonfiber-source".to_owned(),
        rekey: false,
        protocol: IndexerProtocol::Torrent,
    };
    let rekeyed = TorznabIndexer {
        rekey: true,
        ..kept.clone()
    };
    let written = |indexer: &TorznabIndexer| serde_json::to_value(indexer).unwrap_or_default();
    assert_eq!(written(&kept).get("rekey"), None);
    assert_eq!(
        written(&rekeyed).get("rekey"),
        Some(&serde_json::Value::Bool(true))
    );
    let read: Result<TorznabIndexer, _> = serde_json::from_value(written(&kept));
    assert_eq!(read.ok(), Some(kept));
}

#[test]
fn what_adding_came_to_is_written_as_the_contract_names_it() {
    let written: Vec<String> = [
        IndexerAdded::Added,
        IndexerAdded::Changed,
        IndexerAdded::Unchanged,
        IndexerAdded::Untagged,
    ]
    .iter()
    .map(|added| serde_json::to_string(added).unwrap_or_default())
    .collect();
    assert_eq!(
        written,
        ["\"added\"", "\"changed\"", "\"unchanged\"", "\"untagged\""]
    );
}

#[test]
fn an_indexer_is_written_with_its_protocol_only_where_it_is_usenet() {
    let torrent = TorznabIndexer {
        dry_run: false,
        name: "lemonfiber: indexer.example".to_owned(),
        url: "https://indexer.example/api".to_owned(),
        api_key: "the-operators-key".to_owned(),
        categories: vec![2000],
        tag: "lemonfiber-source".to_owned(),
        rekey: false,
        protocol: IndexerProtocol::Torrent,
    };
    let usenet = TorznabIndexer {
        protocol: IndexerProtocol::Usenet,
        ..torrent.clone()
    };
    let written = |indexer: &TorznabIndexer| serde_json::to_value(indexer).unwrap_or_default();
    assert_eq!(written(&torrent).get("protocol"), None);
    assert_eq!(
        written(&usenet).get("protocol"),
        Some(&serde_json::Value::String("usenet".to_owned()))
    );
    let read: Result<TorznabIndexer, _> = serde_json::from_value(written(&usenet));
    assert_eq!(read.ok(), Some(usenet.clone()));
    assert!(format!("{usenet:?}").contains("Usenet"));
}

#[test]
fn a_protocol_is_named_as_it_is_written_letter_case_aside() {
    assert_eq!(
        IndexerProtocol::named(" Usenet "),
        Some(IndexerProtocol::Usenet)
    );
    assert_eq!(
        IndexerProtocol::named("torrent"),
        Some(IndexerProtocol::Torrent)
    );
    assert_eq!(IndexerProtocol::named("newznab"), None);
    assert_eq!(IndexerProtocol::default(), IndexerProtocol::Torrent);
}

#[test]
fn what_removing_came_to_is_written_as_the_contract_names_it() {
    let written: Vec<String> = [
        IndexerRemoved::Removed,
        IndexerRemoved::Absent,
        IndexerRemoved::Untagged,
    ]
    .iter()
    .map(|removed| serde_json::to_string(removed).unwrap_or_default())
    .collect();
    assert_eq!(written, ["\"removed\"", "\"absent\"", "\"untagged\""]);
}
