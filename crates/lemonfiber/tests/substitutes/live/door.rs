//! The household's address, asked as a household's own player asks it: at the address and
//! port the core names for watching, of the media server chosen, through the stack's guard
//! where the server publishes to this machine alone and at its own port where it lets the
//! household in itself.

use std::path::PathBuf;
use std::time::Duration;

use lemonfiber_contract::capabilities::stream::guard;

use super::core::{Core, Ran};
use super::{bridged, http, provider, services_in, waited_every, IDENTIFIES};
use crate::{root, strings, BUNDLED, SERVES};

/// How long the media server may take to answer there.
const ANSWERS_WITHIN: Duration = Duration::from_secs(3 * 60);

/// What the core calls the place the household watches at.
const WATCHING: &str = "watching";

/// How often a wait for it looks again.
const LOOKING: Duration = Duration::from_secs(5);

/// The APIs a household's player signs in to by a name and a password, each with the
/// header that API reads the player in and the scheme it is written under.
const SIGNED_IN_TO: [(&str, &str, &str); 2] = [
    ("jellyfin", "Authorization", "MediaBrowser"),
    ("emby", "X-Emby-Authorization", "Emby"),
];

/// Who the player says it is.
const PLAYER: &str =
    r#"Client="lemonfiber arm", Device="arm", DeviceId="lemonfiber-arm", Version="1.0""#;

/// One question a server answers anybody: its path, the status it answers and the fields
/// its answer holds.
#[derive(Debug)]
struct Asked {
    path: String,
    status: u16,
    fields: toml::Table,
}

/// The media server the guard stands in front of, and where the household asks for it.
#[derive(Debug)]
pub struct Behind {
    /// The service speaking `media.serve` that the guard's ask settled on.
    speaking: String,
    /// The service the household is answered by.
    server: toml::Value,
    /// What it answers anybody.
    answers: Vec<Asked>,
    /// The address and port the household asks at.
    at: (String, u16),
}

/// A member signed in there.
struct Session {
    /// The header the server reads them in.
    presenting: String,
    /// The account it holds for them.
    user: String,
}

/// The header a player signed in under `token`, or signing in where it is empty, is read in, by
/// the header's name and the scheme it is written under.
fn presenting((header, scheme): (&str, &str), token: &str) -> String {
    format!("{header}: {scheme} {PLAYER}, Token=\"{token}\"\r\n")
}

/// The service each ask of `capability` settled on in what `wiring` said, of those `by`
/// makes where it names one.
pub(super) fn settled(wiring: &Ran, by: Option<&str>, capability: &str) -> Option<String> {
    let text = |one: &serde_json::Value, at: &str| {
        one.pointer(at)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    wiring
        .said
        .pointer("/data/wired")
        .and_then(serde_json::Value::as_array)?
        .iter()
        .filter(|one| by.is_none_or(|by| text(one, "/by").as_deref() == Some(by)))
        .filter(|one| text(one, "/reaches/capability").as_deref() == Some(capability))
        .find_map(|one| text(one, "/reaches/services/0"))
}

/// The id a service of a manifest declares.
fn id(service: &toml::Value) -> Option<&str> {
    service.get("id").and_then(toml::Value::as_str)
}

/// The plugin's directory declaring the service `named`, among `trees` and every plugin the
/// bundle holds a copy of.
fn declaring(trees: &[PathBuf], named: &str) -> Option<PathBuf> {
    let bundle = std::fs::read_dir(root().join(BUNDLED)).ok()?;
    trees
        .iter()
        .cloned()
        .chain(bundle.filter_map(Result::ok).map(|entry| entry.path()))
        .find(|tree| {
            services_in(tree)
                .iter()
                .any(|service| id(service) == Some(named))
        })
}

/// What `server` of the plugin at `tree` answers anybody: the path its health is
/// read at, and each proof of it that asks presenting nothing.
fn answered_anybody(tree: &std::path::Path, server: &toml::Value) -> Vec<Asked> {
    let manifest = crate::read::<toml::Value>(&tree.join("plugin.toml")).ok();
    let health = server
        .get("health")
        .and_then(|health| health.get("path"))
        .and_then(toml::Value::as_str)
        .map(|path| Asked {
            path: path.to_owned(),
            status: 200,
            fields: toml::Table::new(),
        });
    let proved = manifest
        .as_ref()
        .and_then(|manifest| manifest.get("proof")?.as_array())
        .into_iter()
        .flatten()
        .filter(|proof| {
            proof
                .get("service")
                .is_some_and(|service| service.as_str() == id(server))
        })
        .filter_map(|proof| {
            let request = proof.get("request")?.as_table()?;
            let expect = proof.get("expect")?;
            let bare = request.keys().all(|key| key == "method" || key == "path")
                && request.get("method")?.as_str() == Some("GET");
            bare.then_some(())?;
            Some(Asked {
                path: request.get("path")?.as_str()?.to_owned(),
                status: u16::try_from(expect.get("status")?.as_integer()?).ok()?,
                fields: expect
                    .get("json")
                    .and_then(toml::Value::as_table)
                    .cloned()
                    .unwrap_or_default(),
            })
        });
    health.into_iter().chain(proved).collect()
}

impl Asked {
    /// Whether `answered` is that answer.
    fn is(&self, answered: &http::Answered) -> bool {
        let said: serde_json::Value = serde_json::from_str(&answered.body).unwrap_or_default();
        answered.status == self.status
            && self
                .fields
                .iter()
                .all(|(field, value)| said.get(field) == serde_json::to_value(value).ok().as_ref())
    }
}

/// Hold `core` to naming `at` as where the household watches, and as nowhere else.
///
/// # Panics
///
/// Where it names another address, or none.
fn named(core: &Core, at: &str) {
    let door = core.run(&["front-door"], "");
    let data = door.said.get("data").cloned().unwrap_or_default();
    let beside = data
        .get("beside")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    let watching: Vec<String> = std::iter::once(data)
        .chain(beside)
        .filter(|one| one.get("facing").and_then(serde_json::Value::as_str) == Some(WATCHING))
        .filter_map(|one| Some(one.pointer("/address/url")?.as_str()?.to_owned()))
        .collect();
    assert_eq!(
        watching,
        [at],
        "where the household watches:\n{}",
        door.printed
    );
}

impl Behind {
    /// The media server behind the guard of the stack `core` runs with `forms`, each
    /// substitute put in place checked out at one of `trees` or held by the bundle; nothing
    /// where none of `forms` runs the guard.
    ///
    /// # Panics
    ///
    /// Where a form runs the guard and what stands behind it cannot be read.
    pub fn of(core: &Core, forms: &[&str], trees: &[PathBuf]) -> Option<Self> {
        let wiring = core.run(&["wiring"], "");
        let guarding = settled(&wiring, None, guard::CAPABILITY);
        let guards = guarding
            .as_deref()
            .and_then(|guarding| Some((guarding, declaring(trees, guarding)?)));
        let Some((guarding, guards)) = guards else {
            assert!(
                !forms.contains(&"library"),
                "nothing guards the household's streams:\n{}",
                wiring.printed
            );
            return None;
        };
        let manifest = crate::read::<toml::Value>(&guards.join("plugin.toml")).ok();
        let runs = manifest
            .as_ref()
            .and_then(|manifest| manifest.get("plugin"))
            .is_some_and(|plugin| {
                strings(plugin, "forms")
                    .iter()
                    .any(|form| forms.contains(form))
            });
        if !runs {
            return None;
        }

        let port = services_in(&guards)
            .iter()
            .find(|service| id(service) == Some(guarding))
            .and_then(|service| service.get("port")?.as_integer())
            .and_then(|port| u16::try_from(port).ok());
        let speaking = settled(&wiring, Some(guarding), SERVES);
        let tree = speaking
            .as_deref()
            .and_then(|speaking| declaring(trees, speaking));
        let services = tree.as_deref().map(services_in).unwrap_or_default();
        let served = |named: &str| {
            services
                .iter()
                .find(|service| id(service) == Some(named))
                .cloned()
        };
        let behind = speaking.as_deref().and_then(|speaking| {
            let speaker = served(speaking)?;
            let fronted = speaker.get("fronts").and_then(toml::Value::as_str);
            fronted.map_or(Some(speaker.clone()), served)
        });
        let found = (bridged(), port, speaking, tree, behind);
        assert!(
            matches!(&found, (Some(_), Some(_), Some(_), Some(_), Some(_))),
            "what the guard stands in front of cannot be read: {found:?}\n{}",
            wiring.printed
        );
        let (Some(address), Some(port), Some(speaking), Some(tree), Some(behind)) = found else {
            return None;
        };
        let lets_in = behind.get("bind").and_then(toml::Value::as_str) == Some("lan");
        let own = behind
            .get("port")
            .and_then(toml::Value::as_integer)
            .and_then(|port| u16::try_from(port).ok());
        let port = own.filter(|_| lets_in).unwrap_or(port);
        named(core, &format!("http://{address}:{port}"));
        let answers = answered_anybody(&tree, &behind);
        assert!(!answers.is_empty(), "{behind:?} says nothing to anybody");
        Some(Self {
            speaking,
            server: behind,
            answers,
            at: (address, port),
        })
    }

    /// Hold the household's address to being answered by that very server: every question it
    /// answers anybody, asked through the guard, gets that answer.
    ///
    /// # Panics
    ///
    /// At the first question that does not, with what was answered last.
    pub fn answers(&self) {
        for asked in &self.answers {
            let mut last = String::new();
            let answered = waited_every(ANSWERS_WITHIN, LOOKING, || {
                let got = self.asked(("GET", &asked.path), "", "");
                last = format!("{got:?}");
                got.is_ok_and(|got| asked.is(&got))
            });
            assert!(
                answered,
                "{:?} is not answered by {:?} at {}: {last}",
                asked,
                id(&self.server),
                asked.path
            );
            println!("the household's address answers {}: {last}", asked.path);
        }
    }

    /// The header the server reads `member` in and the scheme it is written under. Nothing where
    /// the household's members are not held by that server, or it is signed in to another way.
    fn presented(&self, core: &Core, member: &str) -> Option<(&'static str, &'static str)> {
        let holding = settled(&core.run(&["wiring"], ""), None, IDENTIFIES);
        let native = self.server.get("native").and_then(toml::Value::as_str);
        let api = SIGNED_IN_TO.iter().find(|(api, _, _)| Some(*api) == native);
        let held = holding.as_deref() == Some(self.speaking.as_str());
        let presented = api
            .filter(|_| held)
            .map(|(_, header, scheme)| (*header, *scheme));
        if presented.is_none() {
            println!("{member} is not held by {:?}", id(&self.server));
        }
        presented
    }

    /// What it answers `member` signing in with `word`, read as `presented` says.
    fn signed(
        &self,
        presented: (&str, &str),
        (member, word): (&str, &str),
    ) -> Result<http::Answered, String> {
        self.asked(
            ("POST", "/Users/AuthenticateByName"),
            &presenting(presented, ""),
            &serde_json::json!({ "Username": member, "Pw": word }).to_string(),
        )
    }

    /// `member` signed in there with `word` and answered as themselves. Nothing where they are
    /// not [`Self::presented`].
    ///
    /// # Panics
    ///
    /// At the first of those that is not so, with what was answered.
    fn session(&self, core: &Core, member: &str, word: &str) -> Option<Session> {
        let presented = self.presented(core, member)?;
        let said = document(&self.signed(presented, (member, word)), "signing in");
        let text = |at: &str| said.pointer(at).and_then(serde_json::Value::as_str);
        assert_eq!(text("/User/Name"), Some(member), "who signed in");
        let (Some(token), Some(user)) = (text("/AccessToken"), text("/User/Id")) else {
            unreachable!("signing in named no session");
        };
        let session = Session {
            presenting: presenting(presented, token),
            user: user.to_owned(),
        };
        let read = self.read(&session, "");
        let name = read.get("Name").and_then(serde_json::Value::as_str);
        assert_eq!(name, Some(member));
        Some(session)
    }

    /// What `path` beneath the account of `session` answers it.
    ///
    /// # Panics
    ///
    /// Where it answers anything but a success.
    fn read(&self, session: &Session, path: &str) -> serde_json::Value {
        let path = format!("/Users/{}{path}", session.user);
        document(&self.asked(("GET", &path), &session.presenting, ""), &path)
    }

    /// Hold `member`, whose password is `word`, to signing in there.
    ///
    /// # Panics
    ///
    /// Where that server does not hold them, or does not let them in.
    pub fn lets_in(&self, core: &Core, member: &str, word: &str) {
        let session = self.session(core, member, word);
        assert!(session.is_some(), "{member} cannot sign in");
    }

    /// Hold `member` to not signing in there with `word`.
    ///
    /// # Panics
    ///
    /// Where that server is signed in to another way, or answers anything but a refusal.
    pub fn refuses(&self, member: &str, word: &str) {
        let native = self.server.get("native").and_then(toml::Value::as_str);
        let api = SIGNED_IN_TO.iter().find(|(api, _, _)| Some(*api) == native);
        let Some((_, header, scheme)) = api else {
            unreachable!("{:?} is signed in to by a name", id(&self.server));
        };
        let signed = self.asked(
            ("POST", "/Users/AuthenticateByName"),
            &format!("{header}: {scheme} {PLAYER}, Token=\"\"\r\n"),
            &serde_json::json!({ "Username": member, "Pw": word }).to_string(),
        );
        let status = signed.map(|answered| answered.status);
        assert!(matches!(status, Ok(401 | 403)), "{member}: {status:?}");
    }

    /// Have the account that administers that server, whose password is `own`, make `member`
    /// administer it too or no more, made with `word` where nobody is called so.
    ///
    /// # Panics
    ///
    /// Where that server does not take it.
    pub fn rules(&self, core: &Core, own: &str, (member, word): (&str, &str), rules: bool) {
        let session = self.session(core, "admin", own);
        let Some(session) = session else {
            unreachable!("nobody administers that server");
        };
        let ask = |method: &str, path: &str, body: &str| {
            self.asked((method, path), &session.presenting, body)
        };
        let all = document(&ask("GET", "/Users", ""), "who is in it");
        let called = |one: &&serde_json::Value| {
            one.get("Name").and_then(serde_json::Value::as_str) == Some(member)
        };
        let held = all.as_array().into_iter().flatten().find(called).cloned();
        let held = held.unwrap_or_else(|| {
            let new = serde_json::json!({ "Name": member, "Password": word }).to_string();
            document(&ask("POST", "/Users/New", &new), "a new account")
        });
        let id = held.get("Id").and_then(serde_json::Value::as_str);
        let id = id.unwrap_or_default();
        let mut policy = held.get("Policy").cloned().unwrap_or_default();
        if let Some(policy) = policy.as_object_mut() {
            policy.insert("IsAdministrator".to_owned(), rules.into());
        }
        let written = ask("POST", &format!("/Users/{id}/Policy"), &policy.to_string());
        let status = written.map(|answered| answered.status);
        assert!(matches!(status, Ok(200..=299)), "the role: {status:?}");
        assert_eq!(self.is_ruled_by(core, member, word), rules);
    }

    /// Whether `member`, signed in there with `word`, administers that server.
    ///
    /// # Panics
    ///
    /// Where they are not let in.
    pub fn is_ruled_by(&self, core: &Core, member: &str, word: &str) -> bool {
        let Some(session) = self.session(core, member, word) else {
            unreachable!("{member} is not held there");
        };
        let account = self.read(&session, "");
        let rules = account.pointer("/Policy/IsAdministrator");
        rules.and_then(serde_json::Value::as_bool) == Some(true)
    }

    /// Hold the household's address to answering nothing.
    ///
    /// # Panics
    ///
    /// Where something answers there.
    pub fn is_shut(&self) {
        let answered = self.asked(("GET", "/System/Info/Public"), "", "");
        assert!(answered.is_err(), "{answered:?}");
    }

    /// The password `member`, whom `link` invites, chooses on its page, the server held to
    /// refusing them without one before that and after. Nothing where they are not
    /// [`Self::presented`].
    ///
    /// # Panics
    ///
    /// Where the server lets them in without one, or the page sets none.
    pub fn chooses(&self, core: &Core, (member, link): (&str, &str)) -> Option<String> {
        let presented = self.presented(core, member)?;
        let refused = |when: &str| {
            let signed = self.signed(presented, (member, ""));
            let status = signed.map(|answered| answered.status);
            assert_eq!(status, Ok(401), "{member} without a password, {when}");
        };
        refused("before choosing one");
        let chosen = super::invited::chosen(link, member);
        refused("having chosen one");
        Some(chosen)
    }

    /// Hold `member`, whom `link` invites, to choosing a password on its page, signing in there
    /// with it and being answered as themselves, and, where `title` names one, to reading its
    /// page; and hold the server to refusing them without a password, before they chose one and
    /// after. Nothing where the household's members are not held by that server, or it is
    /// signed in to another way.
    ///
    /// # Panics
    ///
    /// At the first of those that is not so, with what was answered.
    pub fn signs_in(&self, core: &Core, (member, link): (&str, &str), title: Option<&str>) {
        let session = self
            .chooses(core, (member, link))
            .and_then(|chosen| self.session(core, member, &chosen));
        let Some((session, title)) = session.zip(title) else {
            return;
        };
        let held = self.read(&session, "/Items?Recursive=true");
        let named = |one: &&serde_json::Value| {
            one.get("Name").and_then(serde_json::Value::as_str) == Some(title)
        };
        let item = held
            .get("Items")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .filter(named)
            .find_map(|one| one.get("Id")?.as_str());
        assert!(item.is_some(), "{member} is shown no {title}");
        let page = self.read(&session, &format!("/Items/{}", item.unwrap_or_default()));
        assert!(named(&&page), "{title} has no page for {member}");
    }

    /// `method` on `path` of the household's address, presenting `headers`, each ending its
    /// line, and sending `body` as JSON.
    fn asked(
        &self,
        (method, path): (&str, &str),
        headers: &str,
        body: &str,
    ) -> Result<http::Answered, String> {
        let (address, port) = &self.at;
        http::call_at((address, *port), (method, path), headers, body)
    }
}

/// What `answered` holds as JSON, held to being a success for `what`, printing no body
/// where it is not, since one may hold a session.
fn document(answered: &Result<http::Answered, String>, what: &str) -> serde_json::Value {
    let status = answered.as_ref().map(|answered| answered.status);
    assert!(matches!(status, Ok(200)), "{what}: {status:?}");
    answered
        .as_ref()
        .ok()
        .and_then(|answered| serde_json::from_str(&answered.body).ok())
        .unwrap_or_default()
}

#[test]
fn every_media_server_the_bundle_holds_answers_anybody_something() {
    let bundle = std::fs::read_dir(root().join(BUNDLED));
    let servers: Vec<(PathBuf, toml::Value)> = bundle
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let services = services_in(&entry.path());
            let speaking = provider(&services, SERVES)?;
            let speaker = services
                .iter()
                .find(|one| id(one) == Some(speaking.as_str()))?;
            let fronted = speaker.get("fronts").and_then(toml::Value::as_str);
            let server = fronted.unwrap_or(speaking.as_str());
            let server = services.iter().find(|one| id(one) == Some(server))?;
            Some((entry.path(), server.clone()))
        })
        .collect();
    assert!(!servers.is_empty(), "the bundle holds no media server");
    for (tree, server) in servers {
        assert!(
            answered_anybody(&tree, &server)
                .iter()
                .any(|asked| asked.status == 200),
            "{}",
            tree.display()
        );
    }
}
