use crate::refusing::tests::{names, said, speaking};

/// The contract a request service's adapter speaks.
const INTAKE: &str = r#"["request.intake@1"]"#;

/// The contract of an adapter that serves media.
const SERVES: &str = r#"["media.serve@1"]"#;

/// A proof of the fronted service sending a header.
const HEADED: &str = r#"
[[proof]]
id      = "komga.headed"
service = "komga-server"
title   = "It answers with a header"
request = { method = "GET", path = "/", headers = { "Target-URL" = "https://example.invalid" } }
expect  = { status = 200 }
fixture = "fixtures/headed.json"
why     = "It is asked so"
"#;

/// A recipe calling the fronted service, run `on` what it says.
fn calling(on: &str) -> String {
    format!(
        r#"
[[recipe]]
id    = "prepare"
title = "Prepare it"
why   = "To have it ready"
{on}
[[recipe.step]]
id     = "first"
call   = {{ method = "GET", to = "komga-server", path = "/" }}
expect = {{ status = 200 }}
"#
    )
}

/// What the fixture whose adapter speaks `speaks` is refused for about its fronted service's
/// port, with `added`.
fn unreached(speaks: &str, added: &str) -> Vec<String> {
    said(&(speaking(speaks, "listens     = 8080\n") + added))
        .into_iter()
        .filter(|one| one.contains("publishes no port until its owner exists"))
        .collect()
}

#[test]
fn a_proof_of_a_request_service_that_sends_a_header_is_refused_naming_it() {
    let refused = unreached(INTAKE, HEADED);
    assert!(
        names(
            &refused,
            &["proof komga.headed", "komga-server", "sends no header"]
        ),
        "{refused:?}"
    );
    assert!(unreached(SERVES, HEADED).is_empty());
}

#[test]
fn an_install_recipe_that_calls_a_request_service_is_refused_naming_it() {
    let refused = unreached(INTAKE, &calling(""));
    assert!(
        names(&refused, &["recipe prepare.step first", "komga-server"]),
        "{refused:?}"
    );
    assert!(unreached(INTAKE, &calling("on = \"demand\"")).is_empty());
    assert!(unreached(SERVES, &calling("")).is_empty());
}
