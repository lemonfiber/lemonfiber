use lemonfiber_core::ports::http::{Method, Request};

use lemonfiber_core::config::Settings;
use lemonfiber_core::ports::filesystem::Beneath;
use lemonfiber_fixtures::scratch::Scratch;

use lemonfiber_core::ports::http::Http as _;
use lemonfiber_core::ports::service::Member;
use lemonfiber_fixtures::http::Answer;

use super::super::context::a_context;
use super::{
    answered, asked, asked_about, identity, key_at, keyed_in, member, moved, remembering, served,
    speaking, tried_in, ADAPTER, KEY, PLUGIN,
};

fn sent(url: &str, body: Option<&str>) -> Request {
    Request {
        method: Method::Post,
        url: format!("http://127.0.0.1:8080{url}"),
        headers: Vec::new(),
        body: body.map(str::to_owned),
        pinned: None,
        deadline: None,
    }
}

#[test]
fn what_was_asked_is_read_per_operation_in_order() {
    let invited = super::identity("invite");
    let withdrawn = super::identity("withdraw");
    let refreshed = super::serve("refresh");
    let requests = [
        sent(invited, Some(r#"{"id":"1","name":"ana"}"#)),
        sent(withdrawn, Some(r#"{"id":"2"}"#)),
        sent(invited, None),
        sent(invited, Some("not json")),
        sent(withdrawn, Some(r#"{"name":"nobody"}"#)),
        sent(withdrawn, Some(r#"{"id":"3"}"#)),
        sent(refreshed, Some(r#"{"id":"4"}"#)),
    ];

    assert_eq!(
        asked(&requests, "invite"),
        vec![serde_json::json!({"id": "1", "name": "ana"})]
    );
    assert_eq!(asked_about(&requests, "withdraw"), vec!["2", "3"]);
    assert_eq!(
        served(&requests, "refresh"),
        vec![serde_json::json!({"id": "4"})]
    );
    assert!(asked(&requests, "refresh").is_empty());
}

#[test]
fn the_media_server_moved_in_is_jellyfins_plugin_keyed_wherever_its_stack_is() {
    let directory = Scratch::new("media-keyed-in-moved");
    let mut ctx = a_context()
        .settings(Settings {
            stack_dir: Some(directory.to_path_buf()),
            ..Settings::default()
        })
        .build();
    ctx.settings.env_file = Some(directory.join(".env"));

    let ctx = keyed_in(ctx);

    assert_eq!(
        moved().map(|installed| installed.plugin),
        Some(PLUGIN.to_owned())
    );
    let key = key_at(&ctx).unwrap_or_default();
    assert_eq!(std::fs::read_to_string(&key).unwrap_or_default(), KEY);
    assert_eq!(
        ctx.seams.confined.read(
            &lemonfiber_core::plugin::key_file(&Scratch::new("media-elsewhere"), ADAPTER),
            &directory
        ),
        Beneath::Read(KEY.to_owned())
    );
}

/// Who the server at `http` says it holds, each with whether they are switched off and administer
/// it, or nothing where what it says does not read.
async fn held(http: &lemonfiber_fixtures::http::Fake) -> Option<Vec<(String, bool, bool)>> {
    let answer = http.send(&sent(identity("household"), None)).await.ok()?;
    let held: Vec<Member> = serde_json::from_str(&answer.body).ok()?;
    let said = held.into_iter();
    Some(
        said.map(|one| (one.id, one.access.disabled, one.access.administrator))
            .collect(),
    )
}

#[tokio::test]
async fn a_server_remembers_whom_it_changed_until_it_comes_with_other_accounts() {
    let mut ada = member("a", "Ada", true);
    ada.access.administrator = true;
    let (bea, cas) = (member("b", "Bea", true), member("c", "Cas", false));
    let first = answered(&vec![ada.clone(), bea.clone(), cas]);
    let taken = || vec![Answer::reply(200, "null")];
    let http = remembering(vec![
        (
            identity("household"),
            vec![
                first.clone(),
                first.clone(),
                first,
                answered(&vec![ada, bea]),
                Answer::reply(200, "not a household"),
            ],
        ),
        (identity("withdraw"), taken()),
        (
            identity("suspend"),
            vec![Answer::reply(500, "{}"), Answer::reply(200, "null")],
        ),
        (identity("claimable"), taken()),
    ]);
    let of = |id: &str, is_off, is_ruling| (id.to_owned(), is_off, is_ruling);
    let everybody = vec![
        of("a", false, true),
        of("b", false, false),
        of("c", false, false),
    ];
    assert_eq!(held(&http).await.as_ref(), Some(&everybody));

    let change = |operation: &str, id: &str| {
        let body = serde_json::json!({ "id": id }).to_string();
        sent(identity(operation), Some(&body))
    };
    for asked in [
        change("suspend", "b"),
        change("suspend", "a"),
        change("withdraw", "c"),
    ] {
        assert!(http.send(&asked).await.is_ok());
    }
    let after = vec![of("a", true, false), of("b", false, false)];
    assert_eq!(held(&http).await, Some(after), "a refused change is none");

    assert!(http.send(&change("claimable", "a")).await.is_ok());
    let again = vec![of("a", false, false), of("b", false, false)];
    assert_eq!(held(&http).await, Some(again));

    let other = vec![of("a", false, true), of("b", false, false)];
    assert_eq!(held(&http).await, Some(other), "older data came back");
    assert_eq!(held(&http).await, None);
}

#[test]
fn the_media_server_tried_in_offers_trying_an_account_without_a_password() {
    let directory = Scratch::new("media-tried-in");
    let mut ctx = a_context()
        .settings(Settings {
            stack_dir: Some(directory.join("stack")),
            ..Settings::default()
        })
        .build();
    ctx.settings.env_file = Some(directory.join(".env"));

    tried_in(&ctx);

    let speaks = |installed: Option<lemonfiber_core::plugin::Installed>| {
        installed.map(|one| {
            let services = one.services.into_iter();
            services.flat_map(|one| one.speaks).collect::<Vec<_>>()
        })
    };
    let offered = lemonfiber_contract::spoken_at("identity.source", 1, 2);
    assert!(speaks(speaking(2)).is_some_and(|spoken| spoken.contains(&offered)));
    let record = directory.join(lemonfiber_core::config::paths::PLUGINS);
    let record = std::fs::read_to_string(record).unwrap_or_default();
    assert!(record.contains(&offered), "{record}");
}

/// A machine that can invite is keyed for both services, whether its engine is made for that or
/// stays the machine's own.
#[test]
fn a_machine_that_invites_is_keyed_for_both_services() {
    for (tag, inviting) in [
        (
            "media-inviting",
            super::inviting as fn(lemonfiber_core::app::Ctx) -> lemonfiber_core::app::Ctx,
        ),
        ("media-inviting-in", super::inviting_in),
    ] {
        let directory = Scratch::new(tag);
        let mut ctx = a_context().build();
        ctx.stack = lemonfiber_core::stack::Source::External(Box::leak(
            directory.to_path_buf().into_boxed_path(),
        ));
        ctx.settings.env_file = Some(directory.join(".env"));

        let ctx = inviting(ctx);

        for keyed in [super::MOVED, super::super::guards::DECLINE] {
            let key = keyed.key_at(&ctx).unwrap_or_default();
            assert_eq!(
                std::fs::read_to_string(&key).unwrap_or_default(),
                KEY,
                "{tag}"
            );
        }
    }
}
