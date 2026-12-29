use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::networked::Interfaced;
use lemonfiber_fixtures::proving::Proving;
use lemonfiber_manifest::container::{Own, ToldAt};
use serde_json::json;

use super::{proved, Given, Proved, MOST, WITHIN};
use crate::app::Ctx;
use crate::connecting::address::Address;
use crate::error::codes::connect;
use crate::error::Code;
use crate::ports::http::Method;
use crate::test_support::a_context;

const HERE: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20));
const ID: &str = "4815162342";
const SHA256: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

fn own() -> Own {
    Own {
        from: "10.11".to_owned(),
        majors: vec![10, 12],
        told_at: ToldAt {
            path: "/about".to_owned(),
            id: "/id".to_owned(),
            version: "/version".to_owned(),
            name: "/name".to_owned(),
        },
    }
}

fn about(id: &str, version: &str) -> String {
    json!({ "id": id, "version": version, "name": "Living room" }).to_string()
}

/// What a container says it found: `body` answered at [`HERE`].
fn found(body: &str) -> String {
    json!({
        "address": HERE, "certificate_sha256": null, "trusted": true,
        "status": 200, "location": null, "body": body,
    })
    .to_string()
}

fn given(address: &str) -> Given {
    Given {
        address: Address::read(address).unwrap_or_else(|why| unreachable!("{address}: {why:?}")),
        household: None,
        certificate: None,
    }
}

/// A machine holding [`HERE`], whose containers find `inside` and which itself finds what
/// `http` answers.
fn machine(inside: &str, http: &Arc<Fake>) -> Ctx {
    let mut ctx = a_context().build();
    ctx.seams.program = Proving::exiting(0, inside);
    ctx.seams.interfaces = Interfaced::holding(&[HERE]);
    ctx.seams.http = Arc::clone(http) as Arc<dyn crate::ports::http::Http>;
    ctx
}

fn answering(version: &str) -> Arc<Fake> {
    Fake::always(Answer::reply(200, about(ID, version)))
}

/// The code `given` is refused with, and everything said.
async fn refusal(ctx: &Ctx, given: &Given) -> Option<(Code, String)> {
    proved(ctx, &own(), given).await.err().map(|problem| {
        let detail = problem
            .remedies
            .iter()
            .filter_map(|remedy| remedy.detail.clone())
            .collect::<String>();
        let said = format!("{} {} {detail}", problem.summary, problem.meaning);
        (problem.code, said)
    })
}

const LAN: &str = "http://192.168.1.20:8096";

#[tokio::test]
async fn one_server_read_from_each_place_is_proved_and_known_to_be_on_this_machine() {
    let http = answering("10.11.11");
    let ctx = machine(&found(&about(ID, "10.11.11")), &http);
    let mut given = given(LAN);
    given.household = Address::read("https://films.example.org").ok();

    let proved = proved(&ctx, &own(), &given).await;

    assert_eq!(
        proved.as_ref().map(
            |Proved {
                 stated,
                 this_machine,
             }| (stated.id.as_str(), *this_machine)
        ),
        Ok((ID, Some(HERE)))
    );
    let asked: Vec<String> = http.requests().into_iter().map(|one| one.url).collect();
    assert_eq!(
        asked,
        [
            "http://192.168.1.20:8096/about",
            "https://films.example.org/about"
        ]
    );
}

#[tokio::test]
async fn a_read_carries_nothing_of_lemonfibers_and_is_held_to_a_time() {
    let http = answering("12.4");
    let ctx = machine(&found(&about(ID, "12.4")), &http);
    let mut given = given("https://192.168.1.20:8920/films");
    given.certificate = Some(SHA256.to_owned());

    assert!(proved(&ctx, &own(), &given).await.is_ok());

    let sent = http.request();
    assert_eq!(
        sent.map(|one| (one.method, one.url, one.headers, one.body, one.deadline)),
        Some((
            Method::Get,
            "https://192.168.1.20:8920/films/about".to_owned(),
            Vec::new(),
            None,
            Some(WITHIN)
        ))
    );
    assert_eq!(http.held_to(), [Some(SHA256.to_owned())]);
}

#[tokio::test]
async fn a_household_address_is_held_to_no_certificate_agreed_to_for_the_other() {
    let http = answering("12.4");
    let ctx = machine(&found(&about(ID, "12.4")), &http);
    let mut given = given("https://192.168.1.20:8920");
    given.certificate = Some(SHA256.to_owned());
    given.household = Address::read("https://films.example.org").ok();

    assert!(proved(&ctx, &own(), &given).await.is_ok());
    assert_eq!(http.held_to(), [Some(SHA256.to_owned()), None]);
}

#[tokio::test]
async fn a_redirect_is_refused_naming_where_it_points_and_never_followed() {
    let inside = json!({
        "address": HERE, "certificate_sha256": null, "trusted": true, "status": 302,
        "location": "http://elsewhere.example/\u{1b}[2J", "body": "",
    });
    let http = answering("12.4");
    let ctx = machine(&inside.to_string(), &http);

    let refused = refusal(&ctx, &given(LAN)).await;

    let (code, said) = refused.unwrap_or((connect::UNREACHED, String::new()));
    assert_eq!(code, connect::NOT_SUCH_A_SERVER);
    assert!(
        said.contains("from inside the stack") && said.contains("http://elsewhere.example/"),
        "{said}"
    );
    assert!(!said.contains('\u{1b}'), "{said}");
    assert!(http.requests().is_empty(), "nothing further is asked");

    let silent = Fake::always(Answer::reply(301, ""));
    let ctx = machine(&found(&about(ID, "12.4")), &silent);
    let said = refusal(&ctx, &given(LAN)).await.map(|(_, said)| said);
    assert!(said.is_some_and(|said| said.contains("does not say where")));
    assert_eq!(silent.requests().len(), 1);
}

#[tokio::test]
async fn an_answer_too_large_or_not_of_such_a_server_is_refused_and_none_of_it_shown() {
    let large = format!("{}{}", about(ID, "12.4"), " ".repeat(MOST));
    for (status, body, why) in [
        (200, large.as_str(), "more than the 65536 bytes"),
        (200, "<html>private page</html>", "not JSON"),
        (200, r#"{"private":"page"}"#, "which server it is"),
        (
            200,
            r#"{"id":"1","private":"page"}"#,
            "which version it runs",
        ),
        (
            200,
            r#"{"id":"1","version":"12.4","private":"page"}"#,
            "what it is called",
        ),
        (404, "private page", "answered 404"),
        (503, "private page", "answered 503"),
    ] {
        let http = Fake::always(Answer::reply(status, body));
        let ctx = machine(&found(&about(ID, "12.4")), &http);

        let (code, said) = refusal(&ctx, &given(LAN))
            .await
            .unwrap_or((connect::UNREACHED, String::new()));

        assert_eq!(code, connect::NOT_SUCH_A_SERVER, "{why}");
        assert!(
            said.contains(why) && said.contains("from the computer lemonfiber runs on"),
            "{said}"
        );
        assert!(!said.contains("private"), "{said}");
    }
}

#[tokio::test]
async fn a_place_it_cannot_be_read_from_is_refused_by_name_and_never_passed_over() {
    let silent = Fake::silent();
    let answered = found(&about(ID, "12.4"));
    let ctx = machine(&answered, &silent);
    let here = refusal(&ctx, &given(LAN)).await;
    assert!(
        matches!(&here, Some((connect::UNREACHED, said)) if said.contains("from the computer lemonfiber runs on")),
        "{here:?}"
    );

    let mut ctx = machine(&answered, &answering("12.4"));
    ctx.seams.program = Proving::exiting(1, "connection refused");
    let inside = refusal(&ctx, &given(LAN)).await;
    assert!(
        matches!(&inside, Some((connect::UNREACHED, said))
            if said.contains("from inside the stack") && said.contains("connection refused")),
        "{inside:?}"
    );

    let http = Fake::by_path(vec![(
        "192.168.1.20",
        Answer::reply(200, about(ID, "12.4")),
    )]);
    let ctx = machine(&answered, &http);
    let mut opened = given(LAN);
    opened.household = Address::read("https://films.example.org").ok();
    let household = refusal(&ctx, &opened).await;
    assert!(
        matches!(&household, Some((connect::UNREACHED, said))
            if said.contains("at the address your household opens")
                && said.contains("https://films.example.org")),
        "{household:?}"
    );
}

#[tokio::test]
async fn another_server_in_any_place_is_refused() {
    let ours = Answer::reply(200, about(ID, "12.4"));
    let another = Answer::reply(200, about("another", "12.4"));
    let ctx = machine(&found(&about(ID, "12.4")), &Fake::always(another.clone()));
    let here = refusal(&ctx, &given(LAN)).await.map(|(code, _)| code);
    assert_eq!(here, Some(connect::NOT_ONE_SERVER));

    let http = Fake::by_path(vec![("192.168.1.20", ours), ("films", another)]);
    let ctx = machine(&found(&about(ID, "12.4")), &http);
    let mut opened = given(LAN);
    opened.household = Address::read("https://films.example.org").ok();
    let household = refusal(&ctx, &opened).await.map(|(code, _)| code);
    assert_eq!(household, Some(connect::NOT_ONE_SERVER));
}

#[tokio::test]
async fn a_certificate_nobody_agreed_to_is_refused_with_its_digest_and_nothing_is_asked() {
    let inside = json!({
        "address": HERE, "certificate_sha256": SHA256, "trusted": false,
        "status": null, "location": null, "body": null,
    });
    let http = answering("12.4");
    let ctx = machine(&inside.to_string(), &http);

    let refused = refusal(&ctx, &given("https://192.168.1.20:8920")).await;

    assert!(
        matches!(&refused, Some((connect::CERTIFICATE_UNKNOWN, said)) if said.contains(SHA256)),
        "{refused:?}"
    );
    let detail = proved(&ctx, &own(), &given("https://192.168.1.20:8920"))
        .await
        .err()
        .and_then(|why| why.detail);
    assert_eq!(detail.as_deref(), Some(SHA256));
    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn a_release_it_is_not_connected_at_is_refused_naming_it_and_the_oldest() {
    for (version, code) in [
        ("10.10.7", connect::RELEASE_TOO_OLD),
        ("9.0", connect::RELEASE_TOO_OLD),
        ("11.0", connect::RELEASE_UNPROVEN),
        ("13.1", connect::RELEASE_UNPROVEN),
    ] {
        let ctx = machine(&found(&about(ID, version)), &answering(version));

        let (refused, said) = refusal(&ctx, &given(LAN))
            .await
            .unwrap_or((connect::UNREACHED, String::new()));

        assert_eq!(refused, code, "{version}");
        assert!(said.contains(version) && said.contains("10.11"), "{said}");
    }
}

#[tokio::test]
async fn a_server_on_another_machine_is_refused_where_nothing_would_be_encrypted() {
    let answered = found(&about(ID, "12.4"));
    let mut elsewhere = machine(&answered, &answering("12.4"));
    elsewhere.seams.interfaces = Interfaced::holding(&[IpAddr::V4(Ipv4Addr::LOCALHOST)]);
    let refused = refusal(&elsewhere, &given(LAN)).await.map(|(code, _)| code);
    assert_eq!(refused, Some(connect::UNENCRYPTED));

    let encrypted = proved(&elsewhere, &own(), &given("https://192.168.1.20:8920")).await;
    assert_eq!(encrypted.map(|one| one.this_machine), Ok(None));
}

#[tokio::test]
async fn an_address_of_this_machine_is_another_to_an_engine_that_runs_elsewhere() {
    let mut ctx = machine(&found(&about(ID, "12.4")), &answering("12.4"));
    ctx.settings.docker = crate::ports::docker::Target::at(
        "tcp://nas.local:2376",
        crate::ports::docker::Origin::Variable,
    );
    let refused = refusal(&ctx, &given(LAN)).await.map(|(code, _)| code);
    assert_eq!(refused, Some(connect::UNENCRYPTED));
}

#[tokio::test]
async fn an_engine_that_refuses_what_the_line_needs_is_said_before_anything_is_offered() {
    let http = answering("12.4");
    let mut ctx = machine("", &http);
    ctx.seams.program = Proving::answering(Err(crate::ports::program::Unran::Refused {
        reason: r#"sysctl "net.ipv4.tcp_rmem" not allowed in host network namespace"#.to_owned(),
    }));

    let refused = refusal(&ctx, &given(LAN)).await;

    assert!(
        matches!(&refused, Some((connect::ENGINE_REFUSES, said)) if said.contains("tcp_rmem")),
        "{refused:?}"
    );
    assert!(http.requests().is_empty());
}
