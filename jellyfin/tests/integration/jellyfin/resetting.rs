use std::sync::{Arc, Mutex, PoisonError};

use jellyfin_adapter::jellyfin::Jellyfin;
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_ports::http::{Method, Request, Response};
use lemonfiber_ports::service::{Failure, HoldAside, Household as _};

use super::{administrator, reader};

const ANA: &str = "a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3";

const OWNER: &str = "b8e4b8e4b8e4b8e4b8e4b8e4b8e4b8e4";

const OWN: &str = "Jellyfin.Server.Implementations.Users.DefaultAuthenticationProvider";

const REFUSING: &str = "Jellyfin.Server.Implementations.Users.InvalidAuthProvider";

const OLD: &str = "the older one";

const NEW: &str = "the one set by the reset";

/// One account at a Jellyfin.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Account {
    id: String,
    name: String,
    password: String,
    provider: String,
    administers: bool,
    off: bool,
    wrong: i64,
    allowed: i64,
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
            wrong: 0,
            allowed: 5,
            outside_its_hours: false,
            used: false,
            sessions: Vec::new(),
        }
    }

    fn opens(&self, password: &str) -> bool {
        !self.off && !self.outside_its_hours && self.provider == OWN && self.password == password
    }

    fn written(&self) -> serde_json::Value {
        let mut held = serde_json::json!({
            "Id": self.id, "Name": self.name, "HasPassword": true,
            "Policy": {
                "IsAdministrator": self.administers, "IsDisabled": self.off,
                "AuthenticationProviderId": self.provider,
                "InvalidLoginAttemptCount": self.wrong,
                "LoginAttemptsBeforeLockout": self.allowed, "EnableRemoteAccess": false,
            },
        });
        if let Some(held) = held.as_object_mut().filter(|_| self.used) {
            held.insert("LastActivityDate".to_owned(), "2026-12-01T00:00:00Z".into());
        }
        held
    }
}

/// A Jellyfin keeping its accounts as the pinned one does, which stops answering once it was
/// asked for a number of changes.
struct House {
    accounts: Vec<Account>,
    changes: usize,
    cut_after: Option<usize>,
    opened: usize,
    keeps_the_right: bool,
}

type Shared = Arc<Mutex<House>>;

fn house(ana: Account) -> Shared {
    let mut owner = Account::named(OWNER, "admin", &administrator().password);
    owner.administers = true;
    Arc::new(Mutex::new(House {
        accounts: vec![owner, ana],
        changes: 0,
        cut_after: None,
        opened: 0,
        keeps_the_right: false,
    }))
}

fn seen<T>(house: &Shared, look: impl FnOnce(&mut House) -> T) -> T {
    let mut house = house.lock().unwrap_or_else(PoisonError::into_inner);
    look(&mut house)
}

fn ana(house: &Shared) -> Account {
    seen(house, |house| {
        house
            .accounts
            .iter()
            .find(|one| one.id == ANA)
            .cloned()
            .unwrap_or_else(|| Account::named("", "", ""))
    })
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
        let path = request.url.trim_start_matches("http://127.0.0.1:8096");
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
                let said = |key: &str| body[key].as_str().unwrap_or_default().to_owned();
                let id = "c1d2".repeat(8);
                self.accounts
                    .push(Account::named(&id, &said("Name"), &said("Password")));
                self.read(&id)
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
        let token = format!("token{}", self.opened);
        let Some(account) = self.accounts.iter_mut().find(|one| one.name == name) else {
            return reply(401, "");
        };
        if account.off || account.outside_its_hours {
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
        let keeps = self.keeps_the_right;
        let Some(account) = self.accounts.iter_mut().find(|one| one.id == id) else {
            return reply(404, "");
        };
        let is = |key: &str| policy[key].as_bool().unwrap_or_default();
        if account.administers && (is("IsDisabled") || (keeps && !is("IsAdministrator"))) {
            return reply(403, "");
        }
        assert_eq!(
            policy["EnableRemoteAccess"], false,
            "what nobody asked to change was changed"
        );
        account.administers = is("IsAdministrator");
        account.off = is("IsDisabled");
        account.provider = policy["AuthenticationProviderId"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        account.wrong = policy["InvalidLoginAttemptCount"]
            .as_i64()
            .unwrap_or_default();
        account.allowed = policy["LoginAttemptsBeforeLockout"]
            .as_i64()
            .unwrap_or_default();
        if account.off {
            account.sessions.clear();
        }
        reply(204, "")
    }

    fn worded(&mut self, id: &str, password: &str) -> Response {
        if let Some(account) = self.accounts.iter_mut().find(|one| one.id == id) {
            if account.provider == OWN {
                password.clone_into(&mut account.password);
                account.sessions.clear();
            }
        }
        reply(204, "")
    }
}

fn asking(house: &Shared) -> Jellyfin {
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
        let mut ana = Account::named(ANA, "ana", OLD);
        ana.sessions.push("television".to_owned());
        ana
    };
    let with = |change: fn(&mut Account)| {
        let mut ana = plain();
        change(&mut ana);
        ana
    };
    vec![
        ("plain", plain(), false),
        ("off", with(|ana| ana.off = true), false),
        (
            "held",
            with(|ana| {
                ana.provider = REFUSING.to_owned();
                ana.wrong = 9;
            }),
            false,
        ),
        (
            "without a password",
            with(|ana| ana.password.clear()),
            false,
        ),
        ("an administrator", with(|ana| ana.administers = true), true),
        (
            "a held administrator",
            with(|ana| {
                ana.administers = true;
                ana.provider = REFUSING.to_owned();
            }),
            true,
        ),
        ("one that lost the right half-way", plain(), true),
    ]
}

#[tokio::test]
async fn a_reset_leaves_the_new_password_alone_and_ends_every_session() {
    for (what, ana_before, owed) in met() {
        let house = house(ana_before);
        assert!(asking(&house).reset(ANA, NEW, owed).await.is_ok(), "{what}");
        let after = ana(&house);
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
        for cut in 0..5 {
            let house = house(before.clone());
            seen(&house, |house| house.cut_after = Some(cut));
            let _ = asking(&house).reset(ANA, NEW, owed).await;
            let left = ana(&house);
            let is_untouched = left.password == before.password
                && left.off == before.off
                && left.provider == before.provider;
            assert!(
                is_untouched || !left.opens(""),
                "{what}, cut off after {cut}: {left:?}"
            );

            seen(&house, |house| house.cut_after = None);
            let again = asking(&house).reset(ANA, NEW, owed).await;
            let after = ana(&house);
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
    let mut administrator = Account::named(ANA, "ana", OLD);
    administrator.administers = true;
    let house_of_one = house(administrator.clone());
    let told = detail(asking(&house_of_one).reset(ANA, NEW, false).await);
    assert!(told.contains("nothing was changed"), "{told}");
    assert_eq!(ana(&house_of_one), administrator);

    seen(&house_of_one, |house| house.keeps_the_right = true);
    let told = detail(asking(&house_of_one).reset(ANA, NEW, true).await);
    assert!(told.contains("nothing was changed"), "{told}");
    assert_eq!(ana(&house_of_one), administrator);

    let mut elsewhere = Account::named(ANA, "ana", OLD);
    elsewhere.provider = "A.Plugin.Of.Its.Own".to_owned();
    let outside = house(elsewhere.clone());
    assert!(matches!(
        asking(&outside).reset(ANA, NEW, false).await,
        Err(Failure::Unsupported { detail, .. }) if detail.contains("not kept at Jellyfin")
    ));
    assert_eq!(ana(&outside), elsewhere);

    let plain = house(Account::named(ANA, "ana", OLD));
    let told = detail(asking(&plain).reset(OWNER, NEW, true).await);
    assert!(told.contains("lemonfiber itself"), "{told}");
    assert!(detail(asking(&plain).reset(ANA, "", false).await).contains("no password"));
    assert!(detail(asking(&plain).reset("../ana", NEW, false).await).contains("an account"));
    assert_eq!(seen(&plain, |house| house.changes), 0);
}

#[tokio::test]
async fn a_right_that_could_not_be_asked_for_is_told_as_no_answer() {
    let mut administrator = Account::named(ANA, "ana", OLD);
    administrator.administers = true;
    let house = house(administrator);
    let shared = Arc::clone(&house);
    let fake = Fake::handing(move |request| {
        let is_policy = request.url.ends_with("/Policy");
        let answered = seen(&shared, |house| house.answer(&request));
        Box::pin(async move {
            if is_policy {
                Err(lemonfiber_ports::http::Unreachable {
                    url: request.url,
                    reason: "gone".to_owned(),
                    attempts: 1,
                    connected: true,
                })
            } else {
                Ok(answered)
            }
        })
    });
    assert!(matches!(
        reader(&fake).reset(ANA, NEW, true).await,
        Err(Failure::Unavailable { .. })
    ));
}

#[tokio::test]
async fn an_account_whose_new_password_is_refused_is_switched_off_again() {
    let mut ana_before = Account::named(ANA, "ana", OLD);
    ana_before.outside_its_hours = true;
    let shut = house(ana_before);

    let told = detail(asking(&shut).reset(ANA, NEW, false).await);

    assert!(
        told.contains("switched off") && !told.contains(NEW),
        "{told}"
    );
    assert!(ana(&shut).off);

    let mut ana_before = Account::named(ANA, "ana", OLD);
    ana_before.outside_its_hours = true;
    let stuck = house(ana_before);
    let shared = Arc::clone(&stuck);
    let fake = Fake::handing(move |request| {
        let is_late = request.url.ends_with("/Policy") && seen(&shared, |house| house.changes) >= 3;
        let answered = if is_late {
            reply(500, "")
        } else {
            seen(&shared, |house| house.answer(&request))
        };
        Box::pin(async move { Ok(answered) })
    });
    let told = detail(reader(&fake).reset(ANA, NEW, false).await);
    assert!(told.contains("could not be switched off"), "{told}");
}

fn aside(provider: &str) -> HoldAside {
    HoldAside {
        provider: provider.to_owned(),
        allowed: 7,
    }
}

#[tokio::test]
async fn lifting_a_hold_puts_back_what_was_set_aside_and_switches_nothing_on() {
    for off in [false, true] {
        let mut held = Account::named(ANA, "ana", OLD);
        held.provider = REFUSING.to_owned();
        held.wrong = 9;
        held.allowed = -1;
        held.off = off;
        let house = house(held.clone());

        assert!(asking(&house).unhold(ANA, &aside(OWN)).await.is_ok());

        held.provider = OWN.to_owned();
        held.wrong = 0;
        held.allowed = 7;
        assert_eq!(ana(&house), held);
    }
}

#[tokio::test]
async fn an_account_not_held_is_left_alone_and_no_provider_is_put_back_that_takes_no_password() {
    let mut plain = Account::named(ANA, "ana", OLD);
    plain.wrong = 3;
    let house = house(plain.clone());
    let client = asking(&house);

    assert!(client.unhold(ANA, &aside(OWN)).await.is_ok());
    for provider in [REFUSING, "own", ""] {
        let told = detail(client.unhold(ANA, &aside(provider)).await);
        assert!(told.contains("signs accounts in by a password"), "{told}");
    }
    assert!(detail(client.unhold("../ana", &aside(OWN)).await).contains("an account"));

    assert_eq!(ana(&house), plain);
    assert_eq!(seen(&house, |house| house.changes), 0);
}

#[tokio::test]
async fn an_account_made_with_a_password_holds_it_from_the_call_that_makes_it() {
    let dir = Scratch::new("jellyfin-invited");
    let house = house(Account::named(ANA, "ana", OLD));
    let client = asking(&house).inviting_beneath(dir.path());

    let made = client.invite("bea", Some(NEW)).await.ok();

    assert!(made.is_some_and(|made| made.name == "bea" && made.claimed));
    assert_eq!(seen(&house, |house| house.changes), 1);
    assert!(seen(&house, |house| house.accounts.iter().any(|one| one
        .name
        == "bea"
        && one.opens(NEW)
        && !one.opens(""))));

    let told = client.invite("ANA", Some(NEW)).await.err();
    assert!(told.is_some_and(|why| why.to_string().contains("already")));
}

#[tokio::test]
async fn an_account_is_given_no_empty_password_and_none_is_made_that_cannot_be_noted() {
    let house = house(Account::named(ANA, "ana", OLD));
    let client = asking(&house);
    assert!(client.invite("bea", Some("")).await.is_err());
    assert!(client.invite("bea", Some(NEW)).await.is_err());
    assert_eq!(seen(&house, |house| house.changes), 0);
}

#[tokio::test(start_paused = true)]
async fn an_account_whose_making_was_cut_off_is_put_right_while_the_adapter_runs() {
    let noted = |id: &str| {
        serde_json::json!({ "name": "bea", "before": [OWNER, ANA], "id": id, "left": null })
            .to_string()
    };
    for used in [false, true] {
        let dir = Scratch::new("jellyfin-put-right");
        let house = house(Account::named(ANA, "ana", OLD));
        let bea = "c1d2".repeat(8);
        seen(&house, |house| {
            let mut made = Account::named(&bea, "bea", "");
            made.used = used;
            house.accounts.push(made);
        });
        assert!(std::fs::write(dir.path().join("inviting.json"), noted(&bea)).is_ok());
        let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
        let client = Arc::new(asking(&house).inviting_beneath(dir.path()));

        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(60),
            client.putting_right(heard.clone()),
        )
        .await;

        let left = seen(&house, |house| {
            house.accounts.iter().find(|one| one.id == bea).cloned()
        });
        if used {
            assert!(left.is_some_and(|left| left.off));
            assert_eq!(heard.said().len(), 1);
        } else {
            assert_eq!(left, None);
            assert!(heard.said().is_empty());
        }
    }
    let nowhere = Arc::new(asking(&house(Account::named(ANA, "ana", OLD))));
    nowhere
        .putting_right(Arc::new(lemonfiber_fixtures::heard::Heard::default()))
        .await;
}
