use super::{read, Answer, MOST};

const STOOD: &str = r#"{
  "port": 443,
  "tls": true,
  "headers": { "content-type": "application/json" },
  "answers": [
    { "method": "GET", "path": "/v1/search", "query": "term=dune", "status": 200, "body": [] },
    { "method": "GET", "path": "/ping", "status": 204 }
  ]
}"#;

#[test]
fn a_stand_in_reads_as_its_port_tls_headers_and_answers() {
    let stood = read(STOOD.as_bytes());
    assert!(stood.is_ok(), "{stood:?}");
    let Ok(stood) = stood else {
        return;
    };
    assert_eq!(stood.port, 443);
    assert!(stood.tls);
    assert_eq!(
        stood.headers.get("content-type").map(String::as_str),
        Some("application/json")
    );
    assert_eq!(
        stood.answers.first().and_then(Answer::asked_with),
        Some(("term", "dune"))
    );
    assert_eq!(
        stood
            .answers
            .get(1)
            .map(|one| (one.query.clone(), one.body.clone())),
        Some((None, None))
    );
}

#[test]
fn a_stand_in_is_refused_for_its_size_shape_path_status_or_query() {
    let padded = format!("{STOOD}{}", " ".repeat(MOST));
    for (bytes, said) in [
        (padded.as_str(), "past the 65536"),
        (
            r#"{"port": 443, "tls": false, "headers": {}}"#,
            "is not a stand-in",
        ),
        (
            r#"{"port": 443, "tls": false, "headers": {}, "answers": [], "more": 1}"#,
            "is not a stand-in",
        ),
        (
            r#"{"port": 80, "tls": false, "headers": {}, "answers": [{"method": "GET", "path": "ping", "status": 200}]}"#,
            "a path not beginning with /",
        ),
        (
            r#"{"port": 80, "tls": false, "headers": {}, "answers": [{"method": "GET", "path": "/", "status": 99}]}"#,
            "with 99, which is no HTTP status",
        ),
        (
            r#"{"port": 80, "tls": false, "headers": {}, "answers": [{"method": "GET", "path": "/", "query": "term", "status": 200}]}"#,
            "names no parameter",
        ),
        (
            r#"{"port": 80, "tls": false, "headers": {}, "answers": [{"method": "GET", "path": "/", "query": "=dune", "status": 200}]}"#,
            "names no parameter",
        ),
        (
            r#"{"port": 80, "tls": false, "headers": {"Content-Type": "text/xml"}, "answers": [{"method": "GET", "path": "/", "status": 200, "body": [], "text": "<a/>"}]}"#,
            "with both a body and text",
        ),
        (
            r#"{"port": 80, "tls": false, "headers": {}, "answers": [{"method": "GET", "path": "/", "status": 200, "text": "<a/>"}]}"#,
            "name no Content-Type for it",
        ),
    ] {
        let refused = read(bytes.as_bytes());
        assert!(
            refused.as_ref().is_err_and(|why| why.contains(said)),
            "{said}: {refused:?}"
        );
    }
}

#[test]
fn an_answer_may_hold_text_where_its_headers_name_what_the_text_is() {
    let read = read(
        br#"{"port": 80, "tls": false, "headers": {"content-type": "application/xml"}, "answers": [{"method": "GET", "path": "/sru", "status": 200, "text": "<records/>"}]}"#,
    );

    assert_eq!(
        read.ok()
            .and_then(|stood| stood.answers.first().and_then(|answer| answer.text.clone())),
        Some("<records/>".to_owned())
    );
}
