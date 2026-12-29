use std::sync::{Arc, Mutex, PoisonError};

use emby_adapter::emby::Emby;
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_ports::http::{Method, Request, Response};
use lemonfiber_ports::service::{Failure, HoldAside, Household as _};

use super::{administrator, reader, ADMIN, BASE, MEMBER};

const OWN: &str = "Emby.Server.Implementations.Library.DefaultAuthenticationProvider";

const BEA: &str = "c1d2c1d2c1d2c1d2c1d2c1d2c1d2c1d2";

const OLD: &str = "the older one";

const NEW: &str = "the one set by the reset";

const LOCKED_AT: i64 = 1_800_000_000_000;

/// One account at an Emby.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Account {
    id: String,
    name: String,
    password: String,
    provider: String,
    administers: bool,
    off: bool,
    hidden: bool,
    wrong: i64,
    locked_at: i64,
    outside_its_hours: bool,
    used: bool,
    sessions: Vec<String>,
}

impl Account {
    fn named(id: &str, name: &str, password: &str) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            password: password.to_owned(),
            provider: OWN.to_owned(),
            administers: false,
            off: false,
            hidden: false,
            wrong: 0,
            locked_at: 0,
            outside_its_hours: false,
            used: false,
            sessions: Vec::new(),
        }
    }

    fn is_shut(&self) -> bool {
        self.off || self.locked_at != 0 || self.outside_its_hours
    }

    fn opens(&self, password: &str) -> bool {
        !self.is_shut() && self.password == password
    }

    fn written(&self) -> serde_json::Value {
        let mut held = serde_json::json!({
            "Id": self.id, "Name": self.name, "HasPassword": !self.password.is_empty(),
            "Policy": {
                "IsAdministrator": self.administers, "IsDisabled": self.off,
                "IsHidden": self.hidden, "AuthenticationProviderId": self.provider,
                "InvalidLoginAttemptCount": self.wrong, "LockedOutDate": self.locked_at,
                "EnableRemoteAccess": false,
            },
        });
        if let Some(held) = held.as_object_mut().filter(|_| self.used) {
            held.insert("LastActivityDate".to_owned(), "2026-12-01T00:00:00Z".into());
        }
        held
    }
}

/// An Emby keeping its accounts as the pinned one does, which stops answering once it was
/// asked for a number of changes.
struct House {
    accounts: Vec<Account>,
    changes: usize,
    cut_after: Option<usize>,
    opened: usize,
}

type Shared = Arc<Mutex<House>>;

fn house(bo: Account) -> Shared {
    let mut owner = Account::named(ADMIN, "admin", &administrator().password);
    owner.administers = true;
    Arc::new(Mutex::new(House {
        accounts: vec![owner, bo],
        changes: 0,
        cut_after: None,
        opened: 0,
    }))
}

fn seen<T>(house: &Shared, look: impl FnOnce(&mut House) -> T) -> T {
    let mut house = house.lock().unwrap_or_else(PoisonError::into_inner);
    look(&mut house)
}

fn held(house: &Shared, id: &str) -> Option<Account> {
    seen(house, |house| {
        house.accounts.iter().find(|one| one.id == id).cloned()
    })
}

fn bo(house: &Shared) -> Account {
    held(house, MEMBER).unwrap_or_else(|| Account::named("", "", ""))
}

fn reply(status: u16, body: impl Into<String>) -> Response {
    Response {
        status,
        headers: Vec::new(),
        body: body.into(),
    }
}

impl House {
    fn answer(&mut self, request: &Request) -> Response {
        let path = request.url.trim_start_matches(BASE);
        let body: serde_json::Value =
            serde_json::from_str(request.body.as_deref().unwrap_or("null")).unwrap_or_default();
        if self.cut_after.is_some_and(|most| self.changes >= most) {
            return reply(503, "");
        }
        let id = path.split('/').nth(2).unwrap_or_default().to_owned();
        match (request.method, path) {
            (Method::Post, "/Users/AuthenticateByName") => self.signed_in(&body),
            (Method::Post, "/Sessions/Logout") => {
                let carried: String = request
                    .headers
                    .iter()
                    .map(|(_, value)| value.as_str())
                    .collect();
                for account in &mut self.accounts {
                    account
                        .sessions
                        .retain(|token| !carried.contains(token.as_str()));
                }
                reply(204, "")
            }
            (Method::Get, "/Auth/Providers") => {
                reply(200, format!(r#"[{{"Name":"Default","Id":"{OWN}"}}]"#))
            }
            (Method::Get, "/Users") => {
                let held: Vec<_> = self.accounts.iter().map(Account::written).collect();
                reply(200, serde_json::Value::from(held).to_string())
            }
            (Method::Post, "/Users/New") => {
                self.changes += 1;
                let name = body["Name"].as_str().unwrap_or_default();
                assert_eq!(body.as_object().map(serde_json::Map::len), Some(1));
                self.accounts.push(Account::named(BEA, name, ""));
                self.read(BEA)
            }
            (Method::Get, _) => self.read(&id),
            (Method::Delete, _) => {
                self.accounts.retain(|one| one.id != id);
                reply(204, "")
            }
            (Method::Post, path) if path.ends_with("/Policy") => {
                self.changes += 1;
                self.policy(&id, &body)
            }
            _ => {
                self.changes += 1;
                self.worded(&id, body["NewPw"].as_str().unwrap_or_default())
            }
        }
    }

    fn signed_in(&mut self, body: &serde_json::Value) -> Response {
        let (name, password) = (
            body["Username"].as_str().unwrap_or_default(),
            body["Pw"].as_str().unwrap_or_default(),
        );
        self.opened += 1;
        let token = format!("{:032x}", self.opened);
        let Some(account) = self.accounts.iter_mut().find(|one| one.name == name) else {
            return reply(401, "");
        };
        if account.is_shut() {
            return reply(403, "");
        }
        if !account.opens(password) {
            account.wrong += 1;
            return reply(401, "");
        }
        account.sessions.push(token.clone());
        reply(
            200,
            serde_json::json!({ "AccessToken": token, "User": { "Id": account.id } }).to_string(),
        )
    }

    fn read(&self, id: &str) -> Response {
        self.accounts.iter().find(|one| one.id == id).map_or_else(
            || reply(404, ""),
            |one| reply(200, one.written().to_string()),
        )
    }

    fn policy(&mut self, id: &str, policy: &serde_json::Value) -> Response {
        let Some(account) = self.accounts.iter_mut().find(|one| one.id == id) else {
            return reply(404, "");
        };
        assert_eq!(
            policy["EnableRemoteAccess"], false,
            "what nobody asked to change was changed"
        );
        let is = |key: &str| policy[key].as_bool().unwrap_or_default();
        let number = |key: &str| policy[key].as_i64().unwrap_or_default();
        account.administers = is("IsAdministrator");
        account.off = is("IsDisabled");
        account.hidden = is("IsHidden");
        account.wrong = number("InvalidLoginAttemptCount");
        account.locked_at = number("LockedOutDate");
        if account.off {
            account.sessions.clear();
        }
        reply(204, "")
    }

    fn worded(&mut self, id: &str, password: &str) -> Response {
        if let Some(account) = self.accounts.iter_mut().find(|one| one.id == id) {
            password.clone_into(&mut account.password);
            account.sessions.clear();
        }
        reply(204, "")
    }
}

fn asking(house: &Shared) -> Emby {
    let house = Arc::clone(house);
    let fake = Fake::handing(move |request| {
        let answered = seen(&house, |house| house.answer(&request));
        Box::pin(async move { Ok(answered) })
    });
    reader(&fake)
}

fn detail(outcome: Result<(), Failure>) -> String {
    match outcome {
        Err(Failure::Refused { detail, .. }) => detail,
        other => format!("not refused: {other:?}"),
    }
}

/// An account in each state a reset may meet, and whether it is owed the right.
fn met() -> Vec<(&'static str, Account, bool)> {
    let plain = || {
        let mut bo = Account::named(MEMBER, "bo", OLD);
        bo.sessions.push("television".to_owned());
        bo
    };
    let with = |change: fn(&mut Account)| {
        let mut bo = plain();
        change(&mut bo);
        bo
    };
    vec![
        ("plain", plain(), false),
        ("off", with(|bo| bo.off = true), false),
        (
            "locked",
            with(|bo| {
                bo.locked_at = LOCKED_AT;
                bo.wrong = 10;
            }),
            false,
        ),
        ("without a password", with(|bo| bo.password.clear()), false),
        ("an administrator", with(|bo| bo.administers = true), true),
        (
            "a locked administrator",
            with(|bo| {
                bo.administers = true;
                bo.locked_at = LOCKED_AT;
            }),
            true,
        ),
        ("one that lost the right half-way", plain(), true),
    ]
}

#[tokio::test]
async fn a_reset_leaves_the_new_password_alone_and_ends_every_session() {
    for (what, before, owed) in met() {
        let house = house(before);
        assert!(
            asking(&house).reset(MEMBER, NEW, owed).await.is_ok(),
            "{what}"
        );
        let after = bo(&house);
        assert!(
            after.opens(NEW) && !after.opens(OLD) && !after.opens(""),
            "{what}"
        );
        assert_eq!(after.sessions, Vec::<String>::new(), "{what}");
        assert_eq!((after.administers, after.wrong), (owed, 0), "{what}");
    }
}

#[tokio::test]
async fn a_reset_cut_off_at_any_change_opens_to_no_empty_password_and_is_finished_by_the_same() {
    for (what, before, owed) in met() {
        for cut in 0..4 {
            let house = house(before.clone());
            seen(&house, |house| house.cut_after = Some(cut));
            let _ = asking(&house).reset(MEMBER, NEW, owed).await;
            let left = bo(&house);
            assert!(
                left == before || !left.opens(""),
                "{what}, cut off after {cut}: {left:?}"
            );

            seen(&house, |house| house.cut_after = None);
            let again = asking(&house).reset(MEMBER, NEW, owed).await;
            let after = bo(&house);
            assert!(again.is_ok(), "{what}, cut off after {cut}: {again:?}");
            assert!(
                after.opens(NEW) && !after.opens(OLD) && !after.opens(""),
                "{what}, cut off after {cut}: {after:?}"
            );
            assert_eq!(after.administers, owed, "{what}, cut off after {cut}");
        }
    }
}

#[tokio::test]
async fn what_a_reset_may_not_touch_is_refused_and_left_as_it_was() {
    let mut administrator = Account::named(MEMBER, "bo", OLD);
    administrator.administers = true;
    let of_one = house(administrator.clone());
    let told = detail(asking(&of_one).reset(MEMBER, NEW, false).await);
    assert!(told.contains("nothing was changed"), "{told}");
    assert_eq!(bo(&of_one), administrator);

    let mut elsewhere = Account::named(MEMBER, "bo", OLD);
    elsewhere.provider = "A.Plugin.Of.Its.Own".to_owned();
    let outside = house(elsewhere.clone());
    assert!(matches!(
        asking(&outside).reset(MEMBER, NEW, false).await,
        Err(Failure::Unsupported { detail, .. }) if detail.contains("not kept at Emby")
    ));
    assert_eq!(bo(&outside), elsewhere);

    let plain = house(Account::named(MEMBER, "bo", OLD));
    let told = detail(asking(&plain).reset(ADMIN, NEW, true).await);
    assert!(told.contains("lemonfiber itself"), "{told}");
    assert!(detail(asking(&plain).reset(MEMBER, "", false).await).contains("no password"));
    assert!(detail(asking(&plain).reset("../bo", NEW, false).await).contains("an account"));
    assert_eq!(seen(&plain, |house| house.changes), 0);
}

#[tokio::test]
async fn an_account_whose_new_password_is_refused_is_switched_off_again_save_an_administrator() {
    for administers in [false, true] {
        let mut before = Account::named(MEMBER, "bo", OLD);
        before.outside_its_hours = true;
        before.administers = administers;
        let house = house(before);

        let told = detail(asking(&house).reset(MEMBER, NEW, administers).await);

        let expected = if administers {
            "was not switched off"
        } else {
            "is switched off"
        };
        assert!(told.contains(expected) && !told.contains(NEW), "{told}");
        assert_eq!(bo(&house).off, !administers);
        assert_eq!(bo(&house).administers, administers);
    }
}

fn aside(provider: &str) -> HoldAside {
    HoldAside {
        provider: provider.to_owned(),
        allowed: 7,
    }
}

#[tokio::test]
async fn lifting_a_hold_ends_the_lock_and_switches_nothing_on() {
    for off in [false, true] {
        let mut before = Account::named(MEMBER, "bo", OLD);
        before.locked_at = LOCKED_AT;
        before.wrong = 10;
        before.off = off;
        let house = house(before.clone());

        assert!(asking(&house).unhold(MEMBER, &aside(OWN)).await.is_ok());

        before.locked_at = 0;
        before.wrong = 0;
        assert_eq!(bo(&house), before);
    }
}

#[tokio::test]
async fn an_account_not_locked_is_left_alone_and_no_provider_emby_does_not_name_is_taken() {
    let mut plain = Account::named(MEMBER, "bo", OLD);
    plain.wrong = 3;
    let house = house(plain.clone());
    let client = asking(&house);

    assert!(client.unhold(MEMBER, &aside(OWN)).await.is_ok());
    for provider in ["own", ""] {
        let told = detail(client.unhold(MEMBER, &aside(provider)).await);
        assert!(told.contains("signs accounts in by a password"), "{told}");
    }
    assert!(detail(client.unhold("../bo", &aside(OWN)).await).contains("an account"));

    assert_eq!(bo(&house), plain);
    assert_eq!(seen(&house, |house| house.changes), 0);
}

#[tokio::test]
async fn an_account_made_with_a_password_holds_it_from_the_next_call_and_is_hidden() {
    let dir = Scratch::new("emby-invited");
    let house = house(Account::named(MEMBER, "bo", OLD));
    let client = asking(&house).inviting_beneath(dir.path());

    let made = client.invite("bea", Some(NEW)).await.ok();

    assert!(made.is_some_and(|made| made.name == "bea" && made.claimed));
    assert!(held(&house, BEA).is_some_and(|bea| bea.opens(NEW) && !bea.opens("") && bea.hidden));

    let told = client.invite("BO", Some(NEW)).await.err();
    assert!(told.is_some_and(|why| why.to_string().contains("already")));
}

#[tokio::test]
async fn an_account_is_given_no_empty_password_and_none_is_made_that_cannot_be_noted() {
    let house = house(Account::named(MEMBER, "bo", OLD));
    let client = asking(&house);
    assert!(client.invite("bea", Some("")).await.is_err());
    assert!(client.invite("bea", Some(NEW)).await.is_err());
    assert_eq!(seen(&house, |house| house.changes), 0);
}

#[tokio::test(start_paused = true)]
async fn an_account_cut_off_before_its_password_is_put_right_while_the_adapter_runs() {
    for used in [false, true] {
        let dir = Scratch::new("emby-put-right");
        let house = house(Account::named(MEMBER, "bo", OLD));
        let client = Arc::new(asking(&house).inviting_beneath(dir.path()));
        seen(&house, |house| house.cut_after = Some(1));
        assert!(client.invite("bea", Some(NEW)).await.is_err());
        assert!(held(&house, BEA).is_some_and(|bea| bea.opens("")));
        seen(&house, |house| {
            house.cut_after = None;
            for account in house.accounts.iter_mut().filter(|one| one.id == BEA) {
                account.used = used;
            }
        });
        let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());

        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(60),
            client.putting_right(heard.clone()),
        )
        .await;

        if used {
            assert!(held(&house, BEA).is_some_and(|bea| bea.off));
            assert_eq!(heard.said().len(), 1);
        } else {
            assert_eq!(held(&house, BEA), None);
            assert!(heard.said().is_empty());
        }
    }
    let nowhere = Arc::new(asking(&house(Account::named(MEMBER, "bo", OLD))));
    nowhere
        .putting_right(Arc::new(lemonfiber_fixtures::heard::Heard::default()))
        .await;
}
