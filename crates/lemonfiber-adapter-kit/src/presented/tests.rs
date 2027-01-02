use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::Request;
use lemonfiber_contract::adapter::{MINTED_DOMAIN, MINTED_HEX, UPSTREAM_FILE, minted_email};
use lemonfiber_contract::carrying::carries_a_secret;
use lemonfiber_contract::wire::UNREPEATED;
use lemonfiber_contract::{Refusal, Served};
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::passwords::{a_password, another_password};
use lemonfiber_ports::http::{Method, Request as Sent};
use tower::ServiceExt as _;

use super::{MOST, PRESENTED, is_repeated, presented, repeats};
use crate::Kit;
use crate::endpoint::{Endpoint, form_encoded};
use crate::tests::{KEY, statement};

const CAPABILITY: &str = "download.usenet";
const OPERATION: &str = "transfers";

/// A secret holding what each way of writing escapes.
fn a_secret() -> String {
    format!("{}&\"/é+<{}", a_password(), another_password())
}

/// A request presenting `headers` to `url`.
fn sent(url: &str, headers: &[(&str, &str)]) -> Sent {
    Sent {
        method: Method::Get,
        url: url.to_owned(),
        headers: headers
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        body: None,
        pinned: None,
        deadline: None,
    }
}

/// What the kit answers an operation no secret crosses in, where the adapter sends `request` and
/// its upstream refuses it with `words`.
async fn answered(request: Sent, words: &str) -> String {
    assert!(!carries_a_secret(CAPABILITY, OPERATION));
    let http = Fake::always(Answer::reply(500, words));
    let endpoint = Arc::new(Endpoint::new(http, "http://upstream", "upstream"));
    let request = Arc::new(request);
    let served = Served::new(CAPABILITY, 1, move |_, _| {
        let (endpoint, request) = (Arc::clone(&endpoint), Arc::clone(&request));
        Box::pin(async move {
            let failure = match endpoint.send(&request).await {
                Ok(response) => endpoint.refusal(&response),
                Err(failure) => failure,
            };
            Err(Refusal::from(&failure))
        })
    });
    let asking = Request::builder()
        .method("POST")
        .uri(format!("/lemonfiber/{CAPABILITY}/v1/{OPERATION}"))
        .header("authorization", format!("Bearer {KEY}"))
        .body(Body::from("{}"))
        .unwrap_or_default();
    let Ok(response) = Kit::new(KEY, statement())
        .serving(served)
        .router()
        .oneshot(asking)
        .await;
    to_bytes(response.into_body(), usize::MAX)
        .await
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default()
}

fn base64(held: &[u8]) -> String {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bits = held
        .iter()
        .fold(String::new(), |bits, byte| format!("{bits}{byte:08b}"));
    bits.as_bytes()
        .chunks(6)
        .map(|six| {
            let six = format!("{:0<6}", String::from_utf8_lossy(six));
            let at = usize::from_str_radix(&six, 2).unwrap_or_default();
            LETTERS.get(at).copied().map_or('?', char::from)
        })
        .collect()
}

fn each_byte(held: &str, written: fn(u8) -> String) -> String {
    held.bytes().map(written).collect::<Vec<_>>().concat()
}

fn each_character(held: &str, written: fn(u32) -> String) -> String {
    held.chars()
        .map(|one| written(u32::from(one)))
        .collect::<Vec<_>>()
        .concat()
}

/// Each way an upstream may write `secret`.
fn written(secret: &str) -> Vec<String> {
    let encoded = base64(secret.as_bytes());
    let percent = form_encoded(&[("name", secret)]);
    vec![
        secret.to_owned(),
        secret.to_uppercase(),
        secret.chars().take(8).collect(),
        secret.chars().skip(9).collect(),
        form_encoded(&[("name", &percent)]),
        percent,
        each_byte(secret, |byte| format!("%{byte:02x}")),
        each_byte(secret, |byte| format!("{byte:02X}")),
        each_byte(secret, |byte| format!("\\x{byte:02x}")),
        serde_json::json!({ "given": secret }).to_string(),
        each_character(secret, |one| format!("\\u{one:04x}")),
        each_character(secret, |one| format!("&#{one};")),
        each_character(secret, |one| format!("&#x{one:x};")),
        secret
            .replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;"),
        encoded.chars().skip(3).collect(),
        form_encoded(&[("name", &encoded)]),
        encoded,
        base64(format!("lemonfiber:{secret}").as_bytes()),
    ]
}

/// Whether `words` are taken to repeat `held`, once an adapter presented it.
async fn is_told(held: &str, words: &str) -> bool {
    PRESENTED
        .scope(Arc::default(), async {
            presented(held);
            is_repeated(words)
        })
        .await
}

#[tokio::test]
async fn what_an_adapter_signs_in_with_is_never_repeated_where_no_secret_is_asked_or_answered() {
    let secret = a_password();
    let account = base64(format!("lemonfiber:{secret}").as_bytes());
    let named = format!(r#"MediaBrowser Client="lemonfiber", Token="{secret}""#);
    let presenting = [
        sent("http://upstream/", &[("X-Api-Key", &secret)]),
        sent(
            "http://upstream/",
            &[("Authorization", &format!("Bearer {secret}"))],
        ),
        sent(
            "http://upstream/",
            &[("Authorization", &format!("Basic {account}"))],
        ),
        sent(
            "http://upstream/",
            &[("Cookie", &format!("lang=en; SID={secret}"))],
        ),
        sent("http://upstream/", &[("X-Emby-Authorization", &named)]),
        sent(
            &format!("http://upstream/api?mode=queue&apikey={secret}"),
            &[],
        ),
        sent(&format!("http://lemonfiber:{secret}@upstream/"), &[]),
        sent(&format!("http://{secret}@upstream/"), &[]),
        sent(
            &format!("http://upstream/hook?u=lemonfiber&p={secret}"),
            &[],
        ),
        sent(&format!("http://upstream/hook?t={secret}&s=abcd"), &[]),
        sent(&format!("http://upstream/hook?pwd={secret}"), &[]),
        sent(&format!("http://upstream/hook?code={secret}"), &[]),
        sent(&format!("http://upstream/api/key/{secret}/feed"), &[]),
    ];
    for request in presenting {
        for said in [secret.clone(), base64(secret.as_bytes())] {
            let answer = answered(request.clone(), &format!("no entry for {said} here")).await;
            assert!(
                answer.contains(UNREPEATED) && !answer.contains(&said),
                "{request:?}: {answer}"
            );
        }
    }
}

#[tokio::test]
async fn a_request_that_presents_nothing_secret_costs_no_reason() {
    let words = "page 2 of the queue is lemonfiber's and may not be read: true";
    let secret = a_password();
    let named = format!(r#"MediaBrowser Client="lemonfiber", Token="{secret}""#);
    for request in [
        sent("http://upstream/queue?page=2&mode=queue&sort=page", &[]),
        sent("http://upstream/queue?detailed=true&n=2", &[]),
        sent(&format!("http://lemonfiber:{secret}@upstream/queue"), &[]),
        sent("http://upstream/queue", &[("X-Emby-Authorization", &named)]),
        sent("http://upstream/queue", &[("Accept", "queue/page")]),
        sent("no address", &[]),
    ] {
        let answer = answered(request.clone(), words).await;
        assert!(answer.contains(words), "{request:?}: {answer}");
    }
}

#[tokio::test]
async fn a_password_of_signs_beside_each_other_is_told_as_it_is_and_as_an_address_writes_it() {
    let secret: String = ["p@s", "s%w#", "/o:&", "r?d"].concat();
    let form = form_encoded(&[("p", &secret)]);
    let written = form.trim_start_matches("p=");
    for request in [
        sent(&format!("http://lemonfiber:{written}@upstream/"), &[]),
        sent(&format!("http://{written}@upstream/"), &[]),
        sent(&format!("http://upstream/?{form}"), &[]),
        sent("http://upstream/", &[("Cookie", &format!("SID={written}"))]),
    ] {
        for said in [secret.as_str(), written] {
            let answer = answered(request.clone(), &format!("no entry for {said} here")).await;
            assert!(answer.contains(UNREPEATED), "{request:?}: {answer}");
        }
    }
}

#[tokio::test]
async fn a_key_that_reads_as_one_is_told_wherever_it_stands_in_a_path() {
    let key: String = ('a'..='j').chain('0'..='9').chain('k'..='p').collect();
    let request = sent(&format!("http://upstream/hooks/{key}/arrived"), &[]);
    let answer = answered(request, &format!("no hook {key}")).await;
    assert!(answer.contains(UNREPEATED), "{answer}");
}

#[tokio::test]
async fn each_way_an_upstream_may_write_a_secret_is_read() {
    let secret = a_secret();
    for said in written(&secret) {
        assert!(
            is_told(&secret, &format!("could not read '{said}' here")).await,
            "{said}"
        );
    }
    let harmless = "could not read the queue: 100% \\ & full, \\u12, 0x12, &#; %zz &none;";
    assert!(!is_told(&secret, harmless).await);
}

#[tokio::test]
async fn a_secret_read_from_what_lemonfiber_wrote_is_kept_and_the_account_s_name_is_not() {
    let directory =
        std::env::temp_dir().join(format!("adapter-kit-presented-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&directory);
    let _ = std::fs::write(
        directory.join(UPSTREAM_FILE),
        serde_json::json!({ "username": "lemonfiber", "password": a_password() }).to_string(),
    );
    let (is_kept, is_named) = PRESENTED
        .scope(Arc::default(), async {
            let _ = crate::upstream_in(&directory);
            (is_repeated(&a_password()), is_repeated("lemonfiber"))
        })
        .await;
    let _ = std::fs::remove_dir_all(&directory);
    assert!(is_kept && !is_named);
}

#[tokio::test]
async fn a_short_secret_is_found_where_it_stands_by_itself() {
    let short: String = a_password().chars().take(5).collect();
    assert!(is_told(&short, &format!("no account '{short}'")).await);
    assert!(!is_told(&short, &format!("no account '{short}xyz'")).await);
    let shorter: String = short.chars().take(3).collect();
    assert!(!is_told(&shorter, &shorter).await);
    assert!(repeats(b"abcdef", b"abcdef") && !repeats(b"abcde", b"abcdef"));
}

#[tokio::test]
async fn an_address_lemonfiber_minted_is_told_by_its_key_alone() {
    let key: String = ('a'..='f').cycle().take(MINTED_HEX).collect();
    let domain = format!("upstream{MINTED_DOMAIN}");
    let minted = format!("{key}@{domain}");
    assert!(minted_email(&minted));
    assert!(is_told(&minted, &key).await);
    assert!(!is_told(&minted, &domain).await);
}

#[tokio::test]
async fn words_too_long_to_read_are_left_out_where_anything_was_presented() {
    let long = "x ".repeat(MOST);
    assert!(is_told(&a_password(), &long).await);
    assert!(!is_told("", &long).await);
}

#[test]
fn nothing_is_kept_outside_an_operation() {
    presented(&a_password());
    assert!(!is_repeated(&a_password()));
}
