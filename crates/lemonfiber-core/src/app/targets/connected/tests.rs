use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_contract::capabilities::server::connect;
use lemonfiber_contract::client::Call;
use lemonfiber_fixtures::scratch::Scratch;

use super::{permit, Act, COMING_AND_GOING, NOT_RUN, ON_KEYS, READING, THEIR_OWN, UNREAD};
use crate::app::Ctx;
use crate::config::paths::CONNECTED;
use crate::test_support::a_context;

const SERVER: &str = "media-upstream";

/// The record of a connection in the place of [`SERVER`].
const RECORD: &str = r#"{"service":"media-upstream","mark":"a1b2c3",
    "server":{"id":"4815162342","name":"Living room","version":"12.4"},
    "address":"http://192.168.1.20:8096",
    "line":{"address":"http://host.docker.internal:8096","port":8096,"tls_port":8920}}"#;

/// What a sign-in carrying a password posts.
const SIGNING_IN: &str = r#"{"name":"alice","password":"hers","device":"a-phone"}"#;

/// Every act a contract a media server's adapter speaks declares.
fn declared() -> Vec<Act> {
    [
        source::capability(),
        serve::capability(),
        claim::capability(),
        connect::capability(),
    ]
    .into_iter()
    .flat_map(|contract| {
        contract
            .operations
            .into_iter()
            .map(move |operation| (contract.name, operation.name))
    })
    .collect()
}

/// Every act on a list.
fn listed() -> Vec<Act> {
    READING
        .into_iter()
        .chain(THEIR_OWN)
        .chain(ON_KEYS)
        .chain(COMING_AND_GOING)
        .collect()
}

/// A machine whose record of the connection holds `written`, where it holds any.
fn recording(tag: &str, written: Option<&str>) -> (Scratch, Ctx) {
    let kept = Scratch::new(&format!("connected-{tag}"));
    if let Some(written) = written {
        let _ = std::fs::write(kept.join(CONNECTED), written);
    }
    let mut ctx = a_context().build();
    ctx.settings.env_file = Some(kept.join(".env"));
    (kept, ctx)
}

/// Why `act`, posting `asked`, is not sent to the adapter answering for `service` on the
/// machine `ctx`; nothing where it is.
fn withheld(
    ctx: &Ctx,
    (service, media): (&str, bool),
    (capability, operation): Act,
    asked: &str,
) -> Option<String> {
    permit(ctx, service, media)?
        .asking(Call {
            capability,
            operation,
            asked,
        })
        .err()
}

const MEDIA: (&str, bool) = (SERVER, true);
const RESTART: Act = (serve::CAPABILITY, "restart");

#[test]
fn an_act_no_list_names_is_withheld_whatever_contract_it_is_of() {
    let (_kept, ctx) = recording("unlisted", Some(RECORD));
    for act in [
        (serve::CAPABILITY, "an_act_nobody_listed"),
        ("a.contract.nobody.listed", "household"),
        (source::CAPABILITY, "rescan"),
    ] {
        assert_eq!(
            withheld(&ctx, MEDIA, act, SIGNING_IN).as_deref(),
            Some(NOT_RUN),
            "{act:?}"
        );
    }
}

#[test]
fn every_act_that_writes_is_withheld_by_name() {
    let (_kept, ctx) = recording("writing", Some(RECORD));
    let kept_back: Vec<Act> = declared()
        .into_iter()
        .filter(|act| !ON_KEYS.contains(act))
        .filter(|act| withheld(&ctx, MEDIA, *act, SIGNING_IN).is_some())
        .collect();
    let left = [
        (source::CAPABILITY, "create_admin"),
        (source::CAPABILITY, "replace_admin_password"),
        (source::CAPABILITY, "invite"),
        (source::CAPABILITY, "claim"),
        (source::CAPABILITY, "unclaim"),
        (source::CAPABILITY, "allow"),
        (source::CAPABILITY, "claimable"),
        (source::CAPABILITY, "suspend"),
        (source::CAPABILITY, "withdraw"),
        (serve::CAPABILITY, "rescan"),
        (serve::CAPABILITY, "refresh"),
        (serve::CAPABILITY, "trust_only"),
        (serve::CAPABILITY, "allow_only"),
        (serve::CAPABILITY, "restart"),
        (serve::CAPABILITY, "allow_origins"),
        (serve::CAPABILITY, "furnish"),
        (serve::CAPABILITY, "serve_tls"),
        (serve::CAPABILITY, "events"),
        (claim::CAPABILITY, "claim"),
        (claim::CAPABILITY, "opt_out"),
    ];

    assert_eq!(kept_back, left);
}

#[test]
fn every_listed_act_is_one_a_contract_declares_and_is_listed_once() {
    let declared = declared();
    let listed = listed();
    for (at, act) in listed.iter().enumerate() {
        assert!(declared.contains(act), "{act:?} is declared by no contract");
        assert!(
            listed.iter().skip(at + 1).all(|other| other != act),
            "{act:?} is listed twice"
        );
    }
}

#[test]
fn no_account_is_tried_without_a_password() {
    let (_kept, ctx) = recording("open", Some(RECORD));
    let tried = |asked: &str| withheld(&ctx, MEDIA, (source::CAPABILITY, "whoever"), asked);

    assert_eq!(tried(SIGNING_IN), None);
    for open in [
        r#"{"name":"alice","password":"","device":"a-phone"}"#,
        "not what a sign-in posts",
    ] {
        assert_eq!(tried(open).as_deref(), Some(NOT_RUN), "{open}");
    }
}

#[test]
fn a_server_no_record_names_is_lemonfibers_own() {
    let another = RECORD.replace(SERVER, "another-server");
    for (tag, written) in [
        ("absent", None),
        ("empty", Some("null")),
        ("another", Some(another.as_str())),
    ] {
        let (_kept, ctx) = recording(tag, written);
        assert!(permit(&ctx, SERVER, true).is_none(), "{tag}");
    }
}

#[test]
fn a_record_that_cannot_be_read_holds_every_media_server_and_nothing_else() {
    for (tag, written) in [
        ("damaged", "not a record"),
        ("unmarked", r#"{"service":"media-upstream"}"#),
    ] {
        let (_kept, ctx) = recording(tag, Some(written));
        let tried = |act| withheld(&ctx, MEDIA, act, SIGNING_IN);

        assert_eq!(tried(RESTART).as_deref(), Some(UNREAD), "{tag}");
        for act in ON_KEYS {
            assert_eq!(tried(act).as_deref(), Some(UNREAD), "{tag}: {act:?}");
        }
        assert_eq!(tried((source::CAPABILITY, "household")), None, "{tag}");
        assert!(permit(&ctx, "a-curator", false).is_none(), "{tag}");
    }
}
