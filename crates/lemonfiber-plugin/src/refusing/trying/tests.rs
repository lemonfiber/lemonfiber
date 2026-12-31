use crate::refusing::tests::{names, said, speaking, with};

/// The hosts the fixture's service says it reaches.
const REACHES: &str =
    "reaches     = \"Its account at api.example.org, and nothing else.\"\nasks_for    = \"Signs in\"\n";

/// The request the fixture's key is tried by, its PIN beside it.
const REQUEST: &str = r#"{ url = "https://api.example.org/v4/login", headers = { Authorization = { secret = "key", within = "Bearer {secret}" } }, json = { app = "stack", pin = { secret = "pin" } }, taken = [200], refused = [401] }"#;

/// The environment that reads both secrets.
const READS: &str = "[service.env]\nKEY = { secret = \"key\" }\nPIN = { secret = \"pin\" }\n";

/// The egress that carries the fixture's service to the host asked.
const EGRESS: &str =
    "egress      = { hosts = [{ host = \"api.example.org\", read_from = [\"src/a.rs:1\"] }] }\n";

/// The two secrets, the key declaring `key` and the PIN `pin`.
fn secrets(key: &str, pin: &str) -> String {
    format!(
        "\n[[secret]]\nid    = \"key\"\nof    = \"komga\"\nwhy   = \"Sign in\"\n{key}\n\
         \n[[secret]]\nid    = \"pin\"\nof    = \"komga\"\nwhy   = \"Sign in\"\n{pin}\n"
    )
}

/// The fixture's service declaring `service`, its environment `env`, and then `secrets`.
fn declaring(service: &str, env: &str, secrets: &str) -> String {
    with(service).replace(
        "[[claim]]\ncapability",
        &format!("{env}\n[[claim]]\ncapability"),
    ) + secrets
}

/// What is said where the key is tried by `request` and the PIN with it.
fn trying(request: &str) -> Vec<String> {
    said(&declaring(
        REACHES,
        READS,
        &secrets(&format!("tried = {request}"), "tried = { with = \"key\" }"),
    ))
}

/// What is said where the key's request has `before` written as `after`.
fn trying_with(before: &str, after: &str) -> Vec<String> {
    assert!(REQUEST.contains(before), "the request still says {before}");
    trying(&REQUEST.replace(before, after))
}

/// `said` held to refusing the key's `tried` for `why`.
fn refused(said: &[String], why: &str) {
    assert!(names(said, &["secret key.tried", why]), "{why}: {said:?}");
}

#[test]
fn a_request_that_presents_the_secrets_of_its_service_is_refused_nothing() {
    assert_eq!(trying(REQUEST), Vec::<String>::new());
    let bare = "https://api.example.org";
    assert_eq!(
        trying_with("https://api.example.org/v4/login", bare),
        Vec::<String>::new()
    );
    let elsewhere = trying_with("api.example.org/v4", "api.example.org:8443/v4");
    assert_eq!(elsewhere, Vec::<String>::new());
}

#[test]
fn an_adapter_handed_the_secret_in_its_upstream_reads_it() {
    let said = said(
        &(speaking(
            r#"["media.serve@1"]"#,
            &format!(
                "listens     = 8080\nupstream    = {{ key = {{ secret = \"key\" }}, pin = {{ secret = \"pin\" }} }}\n{REACHES}"
            ),
        ) + &secrets(&format!("tried = {REQUEST}"), "")),
    );
    assert!(!names(&said, &["tried"]), "{said:?}");
}

#[test]
fn a_secret_nobody_enters_for_the_service_is_not_tried() {
    let tried = format!("tried = {REQUEST}");
    let key = |added: &str| {
        said(&declaring(
            REACHES,
            READS,
            &secrets(&format!("{tried}\n{added}"), ""),
        ))
    };
    refused(&key("minted = true"), "lemonfiber mints");
    refused(
        &key("lapses_s = 240\nrecorded_with = \"code\""),
        "a code that lapses",
    );
    refused(&key("for = \"media.serve\""), "crosses from komga");
    let crossing = secrets(&tried, "").replacen("\"komga\"", "\"sonarr\"", 1);
    refused(
        &said(&declaring(REACHES, READS, &crossing)),
        "crosses from sonarr",
    );
    refused(
        &said(&declaring(
            REACHES,
            "[service.env]\nPIN = { secret = \"pin\" }\n",
            &secrets(&tried, ""),
        )),
        "komga does not read",
    );
}

#[test]
fn a_request_is_asked_over_https_at_a_name_and_holds_nothing_in_its_url() {
    for (url, why) in [
        ("api.example.org/v4", "is no address"),
        ("http://api.example.org/v4", "is not https"),
        ("https://key@api.example.org/v4", "holds a user"),
        ("https://:key@api.example.org/v4", "holds a user"),
        ("https://api.example.org/v4?key=a", "holds a query"),
        ("https://api.example.org/v4?", "holds a query"),
        ("https://api.example.org/v4#a", "holds a fragment"),
        ("https://192.0.2.1/v4", "is not at a DNS name"),
        ("https://[2001:db8::1]/v4", "is not at a DNS name"),
        ("https://komga/v4", "is not at a DNS name"),
        ("https://api.example.org/{secret}", "write it so"),
    ] {
        refused(&trying_with("https://api.example.org/v4/login", url), why);
    }
}

#[test]
fn a_request_goes_only_where_its_service_says_it_does() {
    for elsewhere in ["other.example.org", "example.org", "pi.example.org"] {
        refused(
            &trying_with("api.example.org", elsewhere),
            &format!("asks {elsewhere}, which the reaches of komga does not name"),
        );
    }
    let within_another = REACHES.replace("api.example.org", "my-api.example.org");
    let both = secrets(&format!("tried = {REQUEST}"), "");
    let unnamed = "the reaches of komga does not name";
    refused(&said(&declaring(&within_another, READS, &both)), unnamed);
    refused(&said(&declaring("", READS, &both)), unnamed);
}

#[test]
fn a_request_goes_only_where_its_services_egress_carries_it() {
    let both = secrets(&format!("tried = {REQUEST}"), "");
    let carried = "the egress of komga does not carry it to";
    let own = said(&declaring(&format!("{REACHES}{EGRESS}"), READS, &both));
    assert!(!names(&own, &["tried"]), "{own:?}");
    let other = EGRESS.replace("api.example.org", "other.example.org");
    refused(
        &said(&declaring(&format!("{REACHES}{other}"), READS, &both)),
        carried,
    );
}

#[test]
fn a_secret_a_service_with_an_egress_needs_to_start_is_not_tried() {
    let needed = secrets(
        &format!("recorded_with = \"stand-in\"\ntried = {REQUEST}"),
        "recorded_with = \"stand-in\"\ntried = { with = \"key\" }",
    );
    let why = "needs to start through its egress";
    let behind = said(&declaring(&format!("{REACHES}{EGRESS}"), READS, &needed));
    refused(&behind, why);
    assert!(names(&behind, &["secret pin.tried", why]), "{behind:?}");
    let without = said(&declaring(REACHES, READS, &needed));
    assert!(!names(&without, &["tried"]), "{without:?}");
}

#[test]
fn a_request_presents_its_own_secret_and_no_other_services() {
    refused(
        &trying_with(
            "{ secret = \"key\", within = \"Bearer {secret}\" }",
            "\"none\"",
        ),
        "presents the secret itself nowhere",
    );
    refused(
        &trying_with("{ secret = \"pin\" }", "{ secret = \"gone\" }"),
        "names the secret gone, which no [[secret]] of this manifest declares",
    );
    let foreign = secrets(&format!("tried = {REQUEST}"), "").replace(
        "id    = \"pin\"\nof    = \"komga\"",
        "id    = \"pin\"\nof    = \"sonarr\"",
    );
    refused(
        &said(&declaring(REACHES, READS, &foreign)),
        "names the secret pin, which is sonarr's and not komga's",
    );
}

#[test]
fn a_value_is_written_as_a_header_or_an_object_takes_it() {
    refused(
        &trying_with("Bearer {secret}", "Bearer"),
        "does not hold {secret} once",
    );
    refused(
        &trying_with("Bearer {secret}", "{secret} {secret}"),
        "does not hold {secret} once",
    );
    refused(
        &trying_with("app = \"stack\"", "app = \"a\\r\\nb\""),
        "holds a control character",
    );
    refused(
        &trying_with("Authorization =", "\"Author ization\" ="),
        "is no header name",
    );
    refused(
        &trying_with("Authorization =", "\"\" ="),
        "is no header name",
    );
}

#[test]
fn each_status_says_one_thing_and_is_an_answer() {
    refused(
        &trying_with("refused = [401]", "refused = [401, 200]"),
        "lists 200 both as taken and as refused",
    );
    for (status, why) in [
        (199, "outside 200 to 599"),
        (600, "outside 200 to 599"),
        (300, "a redirect"),
        (399, "a redirect"),
    ] {
        for list in ["taken = [200]", "refused = [401]"] {
            let name = list.split(' ').next().unwrap_or_default();
            let said = trying_with(list, &format!("{name} = [{status}]"));
            refused(&said, &format!("lists {status} as {name}, {why}"));
        }
    }
    refused(
        &trying_with("taken = [200]", "taken = []"),
        "lists no status as taken",
    );
    refused(
        &trying_with("refused = [401]", "refused = []"),
        "lists no status as refused",
    );
}

#[test]
fn a_secret_is_tried_with_another_of_its_service_whose_request_presents_it() {
    let asked = format!("tried = {REQUEST}");
    let pin = |key: &str, pin: &str| said(&declaring(REACHES, READS, &secrets(key, pin)));
    let refused = |said: Vec<String>, why: &str| {
        assert!(names(&said, &["secret pin.tried", why]), "{why}: {said:?}");
    };
    refused(pin(&asked, "tried = { with = \"pin\" }"), "with itself");
    refused(
        pin(&asked, "tried = { with = \"gone\" }"),
        "no [[secret]] of this manifest declares",
    );
    refused(pin("", "tried = { with = \"key\" }"), "declares no request");
    refused(
        pin("tried = { with = \"pin\" }", "tried = { with = \"key\" }"),
        "declares no request",
    );
    let alone = asked.replace(", pin = { secret = \"pin\" }", "");
    refused(
        pin(&alone, "tried = { with = \"key\" }"),
        "does not present pin",
    );
    let foreign =
        secrets(&asked, "tried = { with = \"key\" }").replacen("\"komga\"", "\"sonarr\"", 1);
    refused(
        said(&declaring(REACHES, READS, &foreign)),
        "names the secret key, which is sonarr's and not komga's",
    );
}
