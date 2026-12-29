use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_contract::client::Permit;
use lemonfiber_fixtures::scratch::Scratch;

use super::{permit, Act, Listed, LOOKING, NOT_RUN, READING, THEIR_OWN, UNREAD};
use crate::app::Ctx;
use crate::config::paths::CONNECTED;
use crate::test_support::a_context;

const SERVER: &str = "media-upstream";

/// Every act a contract a media server's adapter speaks declares.
fn declared() -> Vec<Act> {
    [
        source::capability(),
        serve::capability(),
        claim::capability(),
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
        .chain([LOOKING])
        .collect()
}

fn judged((capability, operation): Act) -> Option<String> {
    let asked = r#"{"name":"alice","password":"hers","device":"a-phone"}"#;
    Listed { why: NOT_RUN }.withheld(capability, operation, asked)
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

fn why(ctx: &Ctx, service: &str, media: bool) -> Option<String> {
    permit(ctx, service, media)?.withheld(serve::CAPABILITY, "restart", "{}")
}

#[test]
fn an_act_no_list_names_is_withheld_whatever_contract_it_is_of() {
    for act in [
        (serve::CAPABILITY, "an_act_nobody_listed"),
        ("a.contract.nobody.listed", "household"),
        (source::CAPABILITY, "rescan"),
    ] {
        assert_eq!(judged(act).as_deref(), Some(NOT_RUN), "{act:?}");
    }
}

#[test]
fn every_act_that_writes_is_withheld_by_name() {
    let withheld: Vec<Act> = declared()
        .into_iter()
        .filter(|act| judged(*act).is_some())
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
        (serve::CAPABILITY, "refresh"),
        (serve::CAPABILITY, "mint"),
        (serve::CAPABILITY, "revoke"),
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

    assert_eq!(withheld, left);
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
    let list = Listed { why: NOT_RUN };
    let tried = |asked: &str| list.withheld(source::CAPABILITY, "whoever", asked);

    assert_eq!(
        tried(r#"{"name":"alice","password":"hers","device":"a-phone"}"#),
        None
    );
    for open in [
        r#"{"name":"alice","password":"","device":"a-phone"}"#,
        "not what a sign-in posts",
    ] {
        assert_eq!(tried(open).as_deref(), Some(NOT_RUN), "{open}");
    }
}

#[test]
fn a_server_no_record_names_is_lemonfibers_own() {
    for (tag, written) in [
        ("absent", None),
        ("empty", Some("null")),
        ("another", Some(r#"{"service":"another-server"}"#)),
    ] {
        let (_kept, ctx) = recording(tag, written);
        assert_eq!(why(&ctx, SERVER, true), None, "{tag}");
    }
}

#[test]
fn the_server_the_record_names_is_held_to_the_lists() {
    let (_kept, ctx) = recording("named", Some(r#"{"service":"media-upstream"}"#));

    assert_eq!(why(&ctx, SERVER, true).as_deref(), Some(NOT_RUN));
}

#[test]
fn a_record_that_cannot_be_read_holds_every_media_server_and_nothing_else() {
    let (_kept, ctx) = recording("damaged", Some("not a record"));

    assert_eq!(why(&ctx, SERVER, true).as_deref(), Some(UNREAD));
    assert_eq!(why(&ctx, "a-curator", false), None);
}
