//! The keys lemonfiber makes at the media server for services of its own, each tried by
//! somebody who took it: straight at the server it opens, and through the household's
//! address, where the stream guard refuses it wherever in a request it stands.
//!
//! They are tried once the stack is seeded, once each key is replaced, once the guard is
//! started again, once a backup from before the replacement is restored, whose media server
//! takes the older key again, and once the media server is chosen anew and that choice is
//! undone. A key the server it was made at refuses opens nothing anywhere, so it is not held
//! to being refused by the guard too.
//!
//! A guard below the minor it is told of keys from refuses none, which a run says.

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use lemonfiber_contract::capabilities::stream::guard;

use super::core::{strings_under, Core};
use super::door::{declaring, id, settled, Behind};
use super::{container, services_in, step, waited_every};
use crate::strings;

/// The minor of `stream.guard` a guard is told of keys from.
const TOLD_FROM: u32 = 1;

/// Each key lemonfiber makes at the media server, as `credentials` names it.
const MADE: [&str; 2] = [
    "decline/jellyfin.key",
    "request-gate/upstreams.json#jellyfin",
];

/// What both APIs answer an administrator's key alone.
const GUARDED: &str = "/System/Info";

/// What both APIs answer anybody.
const OPEN: &str = "/System/Info/Public";

/// The address a service on this machine alone answers at.
const LOOPBACK: &str = "127.0.0.1";

/// What a server answers a key it takes, one it does not, and what the guard answers one it
/// keeps out.
const TAKEN: u16 = 200;
const UNKNOWN: u16 = 401;
const REFUSED: u16 = 403;

/// How long a server or the guard started again may take to answer.
const ANSWERS_WITHIN: Duration = Duration::from_secs(5 * 60);

/// How often a wait for either looks again.
const LOOKING: Duration = Duration::from_millis(200);

/// Why the arm chooses the server before, as the choice records it.
const BECAUSE: &str = "the arm tries the keys once this choice is undone";

/// What the history calls a choice of what fills a capability.
const CHOICE: &str = "wiring";

/// One key lemonfiber made, with the server it was made at.
#[derive(Clone)]
struct Made {
    setting: &'static str,
    server: String,
    api: String,
    port: u16,
    value: String,
}

impl Made {
    /// The header the server's own API takes the key in.
    fn header(&self) -> String {
        if self.api == "emby" {
            format!("X-Emby-Token: {}\r\n", self.value)
        } else {
            format!("Authorization: MediaBrowser Token=\"{}\"\r\n", self.value)
        }
    }

    /// What the server itself answers the key, nothing where it does not answer.
    fn straight(&self) -> Option<u16> {
        let at = (LOOPBACK, self.port);
        super::http::call_at(at, ("GET", GUARDED), &self.header(), "")
            .ok()
            .map(|answered| answered.status)
    }

    /// Hold the key to opening the server it was made at.
    ///
    /// # Panics
    ///
    /// Where the server does not come to take it, with what it answered last.
    fn opens(&self, when: &str) {
        let mut last = None;
        let taken = waited_every(ANSWERS_WITHIN, LOOKING, || {
            last = self.straight();
            last == Some(TAKEN)
        });
        assert!(taken, "{when}: {} is answered {last:?}", self.named());
    }

    /// Each place of a request somebody could carry the key in, named, as a path and headers.
    fn carried(&self) -> [(&'static str, String, String); 6] {
        let value = &self.value;
        let escaped: String = value.bytes().map(|byte| format!("%{byte:02X}")).collect();
        let bare = String::new;
        [
            ("its own header", GUARDED.to_owned(), self.header()),
            ("api_key", format!("{GUARDED}?api_key={value}"), bare()),
            ("ApiKey", format!("{GUARDED}?ApiKey={value}"), bare()),
            ("an open path's query", format!("{OPEN}?x={value}"), bare()),
            ("percent-encoded", format!("{OPEN}?x={escaped}"), bare()),
            (
                "a header nothing reads",
                OPEN.to_owned(),
                format!("X-Arm: {value}\r\n"),
            ),
        ]
    }

    /// The key as a failure names it, without its value.
    fn named(&self) -> String {
        format!("{} at {}", self.setting, self.server)
    }
}

/// Every key made so far for the stack `core` runs.
pub(super) struct Keys<'a> {
    core: &'a Core,
    forms: &'a [&'a str],
    trees: Vec<PathBuf>,
    made: Vec<Made>,
}

/// The keys of the stack `core` runs with `forms`, each substitute to come checked out at
/// one of `trees`: nothing where its guard is told of no key.
pub(super) fn keys<'a>(
    core: &'a Core,
    forms: &'a [&'a str],
    trees: Vec<PathBuf>,
) -> Option<Keys<'a>> {
    let guarding = settled(&core.run(&["wiring"], ""), None, guard::CAPABILITY)?;
    let speaks: Vec<String> = services_in(&declaring(&trees, &guarding)?)
        .iter()
        .find(|service| id(service) == Some(guarding.as_str()))
        .map(|service| strings(service, "speaks"))
        .unwrap_or_default()
        .into_iter()
        .map(str::to_owned)
        .collect();
    let told = lemonfiber_contract::declared_minor(&speaks, guard::CAPABILITY, guard::MAJOR)
        .is_some_and(|minor| minor >= TOLD_FROM);
    if !told {
        println!("::notice title=No key is tried::{guarding} speaks {speaks:?}, below the minor a guard keeps lemonfiber's keys out from.");
        return None;
    }
    Some(Keys {
        core,
        forms,
        trees,
        made: Vec::new(),
    })
}

impl Keys<'_> {
    /// The media server behind the guard now.
    fn behind(&self) -> Behind {
        Behind::of(self.core, self.forms, &self.trees)
            .unwrap_or_else(|| unreachable!("no guard stands before the media server"))
    }

    /// The value of the key `setting` names, as lemonfiber reveals it.
    fn revealed(&self, setting: &str) -> String {
        let revealed = self
            .core
            .run(&["credentials", "--reveal", setting, "--confirm"], "");
        step(&revealed, setting);
        strings_under(&revealed.said, "value")
            .into_iter()
            .next()
            .unwrap_or_else(|| unreachable!("no {setting} revealed"))
    }

    /// The keys in use now, each known from here on.
    fn in_use(&mut self, behind: &Behind) -> Vec<Made> {
        let (server, api, port) = behind.itself();
        MADE.into_iter()
            .map(|setting| {
                let one = Made {
                    setting,
                    server: server.clone(),
                    api: api.clone(),
                    port,
                    value: self.revealed(setting),
                };
                if self.made.iter().all(|known| known.value != one.value) {
                    self.made.push(one.clone());
                }
                one
            })
            .collect()
    }

    /// Hold every key in use to opening the server it was made at, and every key made so
    /// far that a server may still take to being refused at the household's address, where
    /// anybody is still answered what is open to them.
    ///
    /// # Panics
    ///
    /// At the first that is not so, naming the key, the place and `when`.
    pub(super) fn tried(&mut self, when: &str) {
        let behind = self.behind();
        behind.answers();
        for one in self.in_use(&behind) {
            one.opens(when);
        }
        let open = behind.asked(("GET", OPEN), "", "").map(|got| got.status);
        assert_eq!(open, Ok(TAKEN), "{when}: {OPEN} with no key");
        for one in &self.made {
            let straight = one.straight();
            if straight == Some(UNKNOWN) {
                println!("{when}: {} opens nothing any more", one.named());
                continue;
            }
            for (place, path, headers) in one.carried() {
                let got = behind.asked(("GET", &path), &headers, "");
                let got = got.map(|got| got.status);
                assert_eq!(got, Ok(REFUSED), "{when}: {} in {place}", one.named());
            }
            println!(
                "{when}: {} is answered {straight:?} straight and refused at the household's address",
                one.named()
            );
        }
    }

    /// Hold every key made so far to opening nothing at the household's address from the
    /// first answer it gives after `when` until it answers what is open to anybody.
    ///
    /// # Panics
    ///
    /// Where one opens something, or the address does not come to answer.
    fn never_let_in(&self, behind: &Behind, when: &str) {
        let answers = waited_every(ANSWERS_WITHIN, LOOKING, || {
            for one in &self.made {
                let got = behind.asked(("GET", GUARDED), &one.header(), "");
                let status = got.map_or(REFUSED, |got| got.status);
                assert_ne!(status / 100, 2, "{when}: {} was let in", one.named());
            }
            behind
                .asked(("GET", OPEN), "", "")
                .is_ok_and(|got| got.status == TAKEN)
        });
        assert!(
            answers,
            "{when}: the household's address did not come to answer"
        );
    }

    /// The keys in use tried, each replaced with the older one refused where it was made,
    /// the guard started again, and a backup from before the replacement restored, tried
    /// after each.
    ///
    /// # Panics
    ///
    /// At the first step that does not come to what it should, naming it.
    pub(super) fn through_every_change(&mut self) {
        self.tried("once seeded");
        let (behind, core) = (self.behind(), self.core);
        step(&core.run(&["down", "--yes"], ""), "down before the backup");
        let backed_up = core.run(&["backup"], "");
        step(&backed_up, "backup");
        let archive = strings_under(&backed_up.said, "path")
            .into_iter()
            .find(|path| path.ends_with(".tar.gz"))
            .unwrap_or_else(|| unreachable!("the backup names no archive"));
        self.up();

        let before = self.in_use(&behind);
        for older in &before {
            let setting = older.setting;
            step(
                &core.run(&["credentials", "--rotate", setting], ""),
                setting,
            );
            assert_ne!(older.value, self.revealed(setting), "{setting} is replaced");
            assert_eq!(
                older.straight(),
                Some(UNKNOWN),
                "{} after it was replaced",
                older.named()
            );
        }
        self.tried("once replaced");

        let guarding = settled(&core.run(&["wiring"], ""), None, guard::CAPABILITY)
            .unwrap_or_else(|| unreachable!("nothing guards the household's streams"));
        let again = Command::new("docker")
            .args(["restart", &container(&guarding)])
            .status();
        assert!(again.is_ok_and(|ended| ended.success()), "{guarding}");
        self.never_let_in(&behind, "while the guard starts again");
        self.tried("once the guard started again");

        step(&core.run(&["down", "--yes"], ""), "down before the restore");
        step(&core.run(&["restore", &archive], ""), "restore");
        self.up();
        self.never_let_in(&behind, "while the restored stack starts");
        for older in &before {
            older.opens("once the backup that holds it is restored");
        }
        self.tried("once restored");
        step(&core.run(&["seed"], ""), "seed after the restore");
        self.tried("once the restored stack is seeded");
    }

    /// The media server that `serving` speaks for chosen in the place of the one in use, and
    /// that choice undone, the keys of both tried after each.
    ///
    /// # Panics
    ///
    /// At the first step that does not come to what it should, naming it.
    pub(super) fn through_a_choice_undone(&mut self, capability: &str, serving: &str) {
        let core = self.core;
        step(
            &core.agreed(&["wiring", "fill", capability, serving, "--reason", BECAUSE]),
            serving,
        );
        self.never_let_in(&self.behind(), "once another media server is chosen");
        let history = core.run(&["history"], "");
        step(&history, "history");
        let made = history
            .said
            .pointer("/data/changes")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .find(|one| one.get("operation").and_then(serde_json::Value::as_str) == Some(CHOICE))
            .and_then(|one| one.get("at")?.as_u64())
            .unwrap_or_else(|| unreachable!("the history names no choice:\n{}", history.printed));
        step(&core.agreed(&["undo", &made.to_string()]), "undo");
        self.never_let_in(&self.behind(), "once the choice is undone");
        self.tried("once the choice is undone");
        step(&core.run(&["seed"], ""), "seed after the undo");
        self.tried("once seeded after the undo");
    }

    /// The stack started again with its forms.
    fn up(&self) {
        let mut up = vec!["up"];
        up.extend(self.forms);
        step(&self.core.approved_installs(&up), "up again");
    }
}

#[test]
fn a_key_is_tried_where_a_thief_could_carry_it_and_named_without_its_value() {
    let one = Made {
        setting: "decline/jellyfin.key",
        server: "emby".to_owned(),
        api: "emby".to_owned(),
        port: 8097,
        value: "a1b2".to_owned(),
    };
    let places = one.carried();
    let holding = places
        .iter()
        .filter(|(_, path, headers)| path.contains("a1b2") || headers.contains("a1b2"));
    assert_eq!(holding.count(), places.len() - 1);
    assert!(places
        .iter()
        .any(|(_, path, _)| path.ends_with("?x=%61%31%62%32")));
    assert_eq!(one.named(), "decline/jellyfin.key at emby");
}
