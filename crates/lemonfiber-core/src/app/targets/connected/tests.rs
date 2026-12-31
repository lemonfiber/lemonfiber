use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_contract::capabilities::server::connect;
use lemonfiber_contract::client::Judged;
use lemonfiber_fixtures::scratch::Scratch;

use super::holding::{
    Act, AS_THEM, COMING_AND_GOING, NOT_RUN, ON_KEYS, ON_PEOPLE, READING, THEIR_OWN,
};
use super::{permit, whose_locks, UNREAD};
use crate::app::Ctx;
use crate::config::paths::CONNECTED;
use crate::ports::service::LocksOf;
use crate::test_support::a_context;

const SERVER: &str = "media-upstream";

/// The record of a connection in the place of [`SERVER`].
const RECORD: &str = r#"{"service":"media-upstream","mark":"a1b2c3",
    "account":{"name":"lemonfiber-a1b2c3","id":"ours"},"reach":"open",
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
        .chain(AS_THEM)
        .chain(ON_KEYS)
        .chain(ON_PEOPLE)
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
        .asking(Judged {
            capability,
            operation,
            asked,
        })
        .err()
}

const MEDIA: (&str, bool) = (SERVER, true);
const RESTART: Act = (serve::CAPABILITY, "restart");
const LEAVE: Act = (connect::CAPABILITY, "leave");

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
        .filter(|act| !ON_KEYS.contains(act) && !ON_PEOPLE.contains(act))
        .filter(|act| !AS_THEM.contains(act) && *act != LEAVE)
        .filter(|act| withheld(&ctx, MEDIA, *act, SIGNING_IN).is_some())
        .collect();
    let left = [
        (source::CAPABILITY, "create_admin"),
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
        for act in declared() {
            let withheld = withheld(&ctx, MEDIA, act, SIGNING_IN);
            assert_eq!(withheld, None, "{tag}: {act:?}");
        }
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
        for act in declared() {
            let expected = (!READING.contains(&act)).then_some(UNREAD);
            assert_eq!(tried(act).as_deref(), expected, "{tag}: {act:?}");
        }
        assert!(permit(&ctx, "a-curator", false).is_none(), "{tag}");
    }
}

/// A session is opened on the account of somebody who was there before lemonfiber, or something
/// written on it, only where they ask on a session of their own: not for the operator either.
#[test]
fn an_account_that_was_there_before_is_used_by_that_person_alone() {
    let with_bo = RECORD.replacen('{', r#"{"people":[{"name":"bo","id":"7"}],"#, 1);
    let (_kept, ctx) = recording("as-them", Some(&with_bo));
    let as_member = |ctx: &Ctx, member: &str| -> Vec<Option<String>> {
        let asked = format!(r#"{{"member":"{member}","device":"a-phone"}}"#);
        AS_THEM.map(|act| withheld(ctx, MEDIA, act, &asked)).into()
    };

    assert!(as_member(&ctx, "7").iter().all(Option::is_none));
    for speaking in [None, Some("7".to_owned())] {
        let ctx = ctx.clone().spoken_by(speaking);
        assert!(as_member(&ctx, "9").iter().all(Option::is_some));
    }
    let carol = ctx.spoken_by(Some("9".to_owned()));
    assert!(as_member(&carol, "9").iter().all(Option::is_none));
}

#[test]
fn only_lemonfibers_own_account_there_is_asked_to_leave() {
    let (_kept, ctx) = recording("leave", Some(RECORD));

    assert_eq!(withheld(&ctx, MEDIA, LEAVE, r#"{"id":"ours"}"#), None);
    for other in [r#"{"id":"7"}"#, "{}"] {
        assert!(withheld(&ctx, MEDIA, LEAVE, other).is_some(), "{other}");
    }
}

/// A version that takes the place of one standing for the operator's own server has to be made for
/// that and fill what a media server fills.
#[test]
fn a_version_that_could_stand_for_their_server_no_longer_is_refused() {
    let (_kept, ctx) = recording("updated", None);
    let own = serde_json::from_value(serde_json::json!({
        "from": "1.2",
        "majors": [1],
        "told_at": { "path": "/about", "id": "/id", "version": "/version", "name": "/name" }
    }));
    let mut was = crate::test_support::a_media_server_of(&["movies"]);
    assert!(own.is_ok(), "{own:?}");
    for placed in was.services.iter_mut().filter(|one| one.service == SERVER) {
        placed.fields.own = own.as_ref().ok().cloned();
    }
    crate::test_support::connected_as(&ctx, SERVER);
    let changed = |change: fn(&mut crate::plugin::Placed)| {
        let mut would = was.clone();
        would.services.iter_mut().for_each(change);
        super::kept_by(&ctx, &was, &would).map_err(|problem| problem.code)
    };
    let refused = Err(crate::error::codes::connect::ALREADY_CONNECTED);

    assert_eq!(changed(|_| {}), Ok(()));
    assert_eq!(changed(|one| one.fields.own = None), refused);
    assert_eq!(changed(|one| one.service.push_str("-next")), refused);
    for gone in [serve::CAPABILITY, source::CAPABILITY] {
        let mut would = was.clone();
        for placed in &mut would.services {
            placed.provides.retain(|provided| provided != gone);
        }
        let kept = super::kept_by(&ctx, &was, &would).map_err(|problem| problem.code);
        assert_eq!(kept, refused, "{gone}");
    }
}

/// What else runs on this machine is neither taken over nor replaced while the operator's own
/// server on it is connected.
#[tokio::test]
async fn nothing_here_is_taken_over_or_replaced_while_their_server_on_it_is_connected() {
    use crate::app::command::MigrateAction;
    use crate::migration::mode::Mode;
    let (_kept, ctx) = recording("migrating", None);
    let acts = || {
        [
            MigrateAction::Act {
                mode: Mode::Adopt,
                confirmed: true,
            },
            MigrateAction::Act {
                mode: Mode::Replace,
                confirmed: true,
            },
            MigrateAction::Replace { offer: None },
        ]
    };
    for act in acts() {
        let free = crate::migration::run::migrate(&ctx, act).await;
        assert!(free.is_ok(), "{free:?}");
    }
    crate::test_support::connected_as(&ctx, SERVER);
    for act in acts() {
        let held = crate::migration::run::migrate(&ctx, act).await;
        assert_eq!(
            held.err().map(|problem| problem.code),
            Some(crate::error::codes::connect::ALREADY_CONNECTED)
        );
    }
}

/// While the server is being left nothing is made there, and until lemonfiber was let in and
/// while its own takes its place again nobody signs in through it.
#[test]
fn nothing_is_made_while_leaving_and_nobody_signs_in_before_it_is_open() {
    let told = |tag: &str, written: String| {
        let (kept, ctx) = recording(tag, Some(&written));
        move |act: Act, asked: &str| {
            assert!(kept.join(CONNECTED).exists());
            withheld(&ctx, (SERVER, true), act, asked)
        }
    };
    let with = |change: &str| RECORD.replacen('{', &format!("{{{change}"), 1);
    let own = r#""account":{"name":"lemonfiber-a1b2c3","id":"ours"},"reach":"open","#;
    let leaving = told("closed-leaving", with(r#""leaving":[],"#));
    let returning = told("closed-back", with(r#""returning":true,"#));
    let waiting = told("closed-waiting", RECORD.replacen(own, "", 1));
    let open = told("closed-open", RECORD.to_owned());
    let mint = (serve::CAPABILITY, "mint");
    let invite = (source::CAPABILITY, "invite");
    let whoever = (source::CAPABILITY, "whoever");

    for (act, asked) in [(mint, r#"{"app":"gate"}"#), (invite, r#"{"name":"dee"}"#)] {
        let said = Some(super::holding::BEING_LEFT.to_owned());
        assert_eq!(leaving(act, asked), said, "{act:?}");
        assert_eq!(returning(act, asked), said, "{act:?}");
    }
    let shut = Some(super::holding::NOT_IN_YET.to_owned());
    assert_eq!(waiting(whoever, SIGNING_IN), shut);
    assert_eq!(returning(whoever, SIGNING_IN), shut);
    assert_eq!(open(whoever, SIGNING_IN), None);
}

/// At a connected server the locks of the accounts lemonfiber made may be taken over and nobody
/// else's, and nobody's where the record cannot be read.
#[test]
fn only_the_locks_of_accounts_lemonfiber_made_are_taken_over_there() {
    let named = |accounts: &[&str]| LocksOf::Named {
        accounts: accounts.iter().map(|one| (*one).to_owned()).collect(),
    };
    let people = RECORD.replace(
        r#""line":"#,
        r#""people":[{"name":"ana","id":"9"}],"line":"#,
    );
    for (tag, written, service, whose) in [
        ("whose-none", None, SERVER, LocksOf::Everybody),
        ("whose-another", Some(RECORD), "another", LocksOf::Everybody),
        ("whose-nobody", Some(RECORD), SERVER, named(&[])),
        ("whose-made", Some(people.as_str()), SERVER, named(&["9"])),
        ("whose-unread", Some("not a record"), SERVER, named(&[])),
    ] {
        let (_kept, ctx) = recording(tag, written);
        assert_eq!(whose_locks(&ctx, service), whose, "{tag}");
    }
}
