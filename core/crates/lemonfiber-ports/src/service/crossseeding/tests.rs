use super::TorznabFeed;

#[test]
fn a_feed_written_for_a_reader_withholds_its_key() {
    let feed = TorznabFeed {
        name: "a source".to_owned(),
        url: "http://indexer:9696/1/api".to_owned(),
        api_key: "the-indexers-own-key".to_owned(),
    };
    let written = format!("{feed:?}");
    assert!(!written.contains("the-indexers-own-key"), "{written}");
    assert!(written.contains("http://indexer:9696/1/api"), "{written}");
}
