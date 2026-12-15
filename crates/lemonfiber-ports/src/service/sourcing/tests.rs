use super::{IndexerAdded, TorznabApi, TorznabIndexer};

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
    };
    let written = format!("{indexer:?}");
    assert!(!written.contains("the-sources-own-key"), "{written}");
    assert!(written.contains("Trackarr"), "{written}");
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
