//! lemonfiber, the build under test, run as an operator runs it: its own configuration and
//! data directories, every answer read as JSON.

use std::ffi::OsStr;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use lemonfiber_core::model::kind;

/// What a withheld value is printed as.
pub const WITHHELD: &str = "<withheld>";

/// Where an answer of each kind holds a secret, as a JSON pointer into the answer.
pub const SECRETS: [(&str, &str); 4] = [
    (kind::MINTED_KEY.as_str(), "/data/secret"),
    (kind::CREDENTIALS.as_str(), "/data/revealed/value"),
    (kind::INVITATION.as_str(), "/data/decline"),
    (kind::INVITATION.as_str(), "/data/join"),
];

/// The keys an answer names the offer it is read with under.
const OFFERS: [&str; 2] = ["offer", "agreement"];

/// The key a reading names a value it lists for approval as itself under.
const APPROVAL: &str = "approval";

/// The key a start's reading lists each install it offers under.
const INSTALLING: &str = "installing";

/// What the container engine prints before the wait a registry that refused a pull for
/// its rate limit asks for.
const RATE_LIMITED: &str = "error from registry: retry-after:";

/// How long before each run again of a step a registry refused a pull for its rate limit,
/// where the registry asks for no longer.
const THROTTLED: [Duration; 3] = [
    Duration::from_secs(30),
    Duration::from_secs(60),
    Duration::from_secs(120),
];

/// Each unit the container engine writes a wait in, with how many seconds it is.
const UNITS: [(&str, f64); 7] = [
    ("ns", 1e-9),
    ("µs", 1e-6),
    ("us", 1e-6),
    ("ms", 1e-3),
    ("s", 1.0),
    ("m", 60.0),
    ("h", 3600.0),
];

/// One lemonfiber, kept beneath a directory of its own.
pub struct Core {
    /// Where its configuration is kept.
    config: PathBuf,
    /// Where its data is kept.
    data: PathBuf,
}

/// What one run of it said, debugged as it is printed.
pub struct Ran {
    /// Whether it exited zero.
    pub succeeded: bool,
    /// What it printed, read as JSON where it is: one document, or every document where
    /// it printed several.
    pub said: serde_json::Value,
    /// What it printed on standard output and on standard error, as written.
    pub printed: String,
}

impl std::fmt::Debug for Ran {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ran")
            .field("succeeded", &self.succeeded)
            .field("printed", &self.printed)
            .finish_non_exhaustive()
    }
}

impl Core {
    /// A lemonfiber keeping everything beneath `root`.
    #[must_use]
    pub fn beneath(root: &Path) -> Self {
        Self {
            config: root.join("config"),
            data: root.join("data"),
        }
    }

    /// Run it with `args` and `--json`, typing `typed` where it asks.
    #[must_use]
    pub fn run(&self, args: &[&str], typed: &str) -> Ran {
        self.withholding(args, typed, &[])
    }

    /// As [`Self::run`], with each of `withheld` written as `<withheld>` wherever what
    /// was run and what it said are printed, as is every secret [`SECRETS`] finds in
    /// what it said.
    #[must_use]
    pub fn withholding(&self, args: &[&str], typed: &str, withheld: &[&str]) -> Ran {
        let child = Command::new(env!("CARGO_BIN_EXE_lemonfiber"))
            .arg("--json")
            .args(self.dirs())
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let Ok(mut child) = child else {
            return Ran {
                succeeded: false,
                said: serde_json::Value::Null,
                printed: shown(format!("{args:?}: {child:?}"), withheld),
            };
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(typed.as_bytes());
        }
        let Ok(output) = child.wait_with_output() else {
            return Ran {
                succeeded: false,
                said: serde_json::Value::Null,
                printed: shown(format!("{args:?}: no output"), withheld),
            };
        };
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        let said = serde_json::from_str(stdout.trim()).unwrap_or_else(|_| documents(&stdout));
        let held = secrets_in(&said);
        let every: Vec<&str> = withheld
            .iter()
            .copied()
            .chain(held.iter().map(String::as_str))
            .collect();
        let ran = Ran {
            succeeded: output.status.success(),
            printed: shown(
                format!("$ lemonfiber {}\n{stdout}\n{stderr}", args.join(" ")),
                &every,
            ),
            said,
        };
        println!("{}", ran.printed);
        ran
    }

    /// The arguments that keep a run of it beneath its own directories.
    #[must_use]
    pub fn dirs(&self) -> [&OsStr; 4] {
        [
            OsStr::new("--config-dir"),
            self.config.as_os_str(),
            OsStr::new("--data-dir"),
            self.data.as_os_str(),
        ]
    }

    /// Where it keeps everything, laid out as it lays it out.
    #[must_use]
    pub fn paths(&self) -> lemonfiber_core::config::paths::Paths {
        lemonfiber_core::config::paths::Paths::rooted(&self.config, &self.data)
    }

    /// Run `args`, and where it names an offer, run it again answering that offer.
    #[must_use]
    pub fn agreed(&self, args: &[&str]) -> Ran {
        self.answered(args, |_| Vec::new())
    }

    /// Run `args`, and where it names an offer, run it again answering that offer and
    /// approving as itself each value the reading lists for approval.
    #[must_use]
    pub fn approved(&self, args: &[&str]) -> Ran {
        self.answered(args, |said| {
            let mut listed = strings_under(said, APPROVAL);
            listed.sort();
            listed.dedup();
            listed
        })
    }

    /// [`Self::answering`], run again after each of [`THROTTLED`], or the longer wait the
    /// registry asks for, while a registry refuses a pull it makes for its rate limit.
    /// Every plugin an offer it answered named to install is held to being installed.
    fn answered(
        &self,
        args: &[&str],
        approving: impl Fn(&serde_json::Value) -> Vec<String>,
    ) -> Ran {
        let mut named = Vec::new();
        let mut ran = self.answering(args, &approving, &mut named);
        for step in THROTTLED {
            if ran.succeeded {
                break;
            }
            let Some(asked) = throttled(&ran.printed) else {
                break;
            };
            std::thread::sleep(step.max(asked));
            ran = self.answering(args, &approving, &mut named);
        }
        self.holding(&named, ran)
    }

    /// `ran`, failed with a sentence naming each of `named` that is not installed after it,
    /// where it succeeded.
    fn holding(&self, named: &[String], ran: Ran) -> Ran {
        if !ran.succeeded || named.is_empty() {
            return ran;
        }
        let listed = self.run(&["plugin", "installed"], "");
        let missing = uninstalled(named, &listed.said);
        if missing.is_empty() {
            return ran;
        }
        Ran {
            succeeded: false,
            printed: format!(
                "an offer answered named {} to install, and after it this is not installed: {}\n{}\n{}",
                named.join(", "),
                missing.join(", "),
                ran.printed,
                listed.printed
            ),
            said: ran.said,
        }
    }

    /// Run `args`, and where it names an offer, run it again answering that offer with
    /// each value `approving` reads from the reading approved, adding to `named` every
    /// plugin the offer names to install.
    fn answering(
        &self,
        args: &[&str],
        approving: &impl Fn(&serde_json::Value) -> Vec<String>,
        named: &mut Vec<String>,
    ) -> Ran {
        let read = self.run(args, "");
        let Some(offer) = offer_in(&read.said) else {
            return read;
        };
        for plugin in installs_in(&read.said) {
            if !named.contains(&plugin) {
                named.push(plugin);
            }
        }
        let approvals = approving(&read.said);
        let mut answered: Vec<&str> = args.to_vec();
        answered.extend(["--offer", offer.as_str()]);
        answered.extend(
            approvals
                .iter()
                .flat_map(|approval| ["--approve", approval.as_str()]),
        );
        self.run(&answered, "")
    }
}

/// The wait a registry that refused a pull for its rate limit in `printed` asked for,
/// nothing where none refused one, and no wait where it named one in no unit of [`UNITS`].
fn throttled(printed: &str) -> Option<Duration> {
    let (_, after) = printed.split_once(RATE_LIMITED)?;
    Some(wait(after.trim_start()).unwrap_or(Duration::ZERO))
}

/// The wait `said` starts with, written as the container engine writes one.
fn wait(said: &str) -> Option<Duration> {
    let said = said.split([',', ' ', '"', '\\']).next()?;
    let (amount, unit) = said.split_at(said.find(|c: char| !(c.is_ascii_digit() || c == '.'))?);
    let seconds = UNITS.iter().find(|(named, _)| *named == unit)?.1;
    Duration::try_from_secs_f64(amount.parse::<f64>().ok()? * seconds).ok()
}

/// `printed`, with each of `withheld` written as [`WITHHELD`], as it is and as JSON
/// writes it inside a string.
#[must_use]
pub fn shown(printed: String, withheld: &[&str]) -> String {
    withheld
        .iter()
        .filter(|secret| !secret.is_empty())
        .flat_map(|secret| [(*secret).to_owned(), escaped(secret)])
        .fold(printed, |printed, secret| {
            printed.replace(&secret, WITHHELD)
        })
}

/// `secret` as JSON writes it inside a string.
fn escaped(secret: &str) -> String {
    let quoted = serde_json::Value::from(secret).to_string();
    quoted
        .strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .unwrap_or(&quoted)
        .to_owned()
}

/// Every secret [`SECRETS`] finds in `said`, in each document where it holds several.
#[must_use]
pub fn secrets_in(said: &serde_json::Value) -> Vec<String> {
    match said {
        serde_json::Value::Array(documents) => documents.iter().flat_map(secrets_in).collect(),
        one => SECRETS
            .iter()
            .filter(|(of, _)| one.get("kind").and_then(serde_json::Value::as_str) == Some(*of))
            .filter_map(|(_, at)| one.pointer(at).and_then(serde_json::Value::as_str))
            .map(str::to_owned)
            .collect(),
    }
}

/// Every JSON document of `printed`, one per line, where a run streams them.
fn documents(printed: &str) -> serde_json::Value {
    serde_json::Value::Array(
        printed
            .lines()
            .filter_map(|line| serde_json::from_str(line.trim()).ok())
            .collect(),
    )
}

/// The offer an answer names, wherever in it it is named.
#[must_use]
pub fn offer_in(said: &serde_json::Value) -> Option<String> {
    match said {
        serde_json::Value::Object(fields) => OFFERS
            .iter()
            .find_map(|key| fields.get(*key).and_then(serde_json::Value::as_str))
            .map(str::to_owned)
            .or_else(|| fields.values().find_map(offer_in)),
        serde_json::Value::Array(items) => items.iter().find_map(offer_in),
        _ => None,
    }
}

/// Every plugin a start's reading `said` offers to install, wherever it lists them.
fn installs_in(said: &serde_json::Value) -> Vec<String> {
    match said {
        serde_json::Value::Object(fields) => fields
            .iter()
            .flat_map(|(name, value)| match value {
                serde_json::Value::Array(offered) if name == INSTALLING => offered
                    .iter()
                    .filter_map(|one| one.get("plugin").and_then(serde_json::Value::as_str))
                    .map(str::to_owned)
                    .collect(),
                other => installs_in(other),
            })
            .collect(),
        serde_json::Value::Array(items) => items.iter().flat_map(installs_in).collect(),
        _ => Vec::new(),
    }
}

/// Each of `named` that the listing of what is installed, `listed`, does not hold.
fn uninstalled(named: &[String], listed: &serde_json::Value) -> Vec<String> {
    let installed: Vec<&str> = listed
        .pointer("/data/installed")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|one| one.get("plugin").and_then(serde_json::Value::as_str))
        .collect();
    named
        .iter()
        .filter(|plugin| !installed.contains(&plugin.as_str()))
        .cloned()
        .collect()
}

/// Every string in `said` under a key named `key`, wherever it is.
#[must_use]
pub fn strings_under(said: &serde_json::Value, key: &str) -> Vec<String> {
    match said {
        serde_json::Value::Object(fields) => fields
            .iter()
            .flat_map(|(name, value)| {
                let here = (name == key)
                    .then(|| value.as_str().map(str::to_owned))
                    .flatten();
                here.into_iter().chain(strings_under(value, key))
            })
            .collect(),
        serde_json::Value::Array(items) => items
            .iter()
            .flat_map(|one| strings_under(one, key))
            .collect(),
        _ => Vec::new(),
    }
}

#[test]
fn a_pull_a_registry_refused_for_its_rate_limit_is_waited_for_as_long_as_it_asks() {
    let printed = r#"{"detail":"Image x Pulled \nerror from registry: retry-after: 871.419µs, allowed: 44000/minute","cause":null}"#;
    let asked = throttled(printed);
    assert!(
        asked.is_some_and(
            |asked| asked > Duration::from_micros(871) && asked < Duration::from_micros(872)
        ),
        "{asked:?}"
    );
    assert_eq!(
        throttled("error from registry: retry-after: 2s, allowed: 44000/minute"),
        Some(Duration::from_secs(2))
    );
    assert_eq!(
        throttled("error from registry: retry-after: 1m30s, allowed: 44000/minute"),
        Some(Duration::ZERO)
    );
    assert_eq!(throttled("error from registry: manifest unknown"), None);
}

#[test]
fn a_plugin_an_answered_offer_named_that_is_not_installed_is_named() {
    let offered = serde_json::json!({"kind": "lifecycle", "data": {"offer": "e90647cb", "installing": [
        {"plugin": "prowlarr", "offer": "a"},
        {"plugin": "radarr", "offer": "b"}
    ]}});
    let named = installs_in(&offered);
    assert_eq!(named, ["prowlarr", "radarr"]);
    let listed = serde_json::json!({"kind": "plugins", "data": {"installed": [
        {"plugin": "prowlarr"},
        {"plugin": "seerr"}
    ]}});
    assert_eq!(uninstalled(&named, &listed), ["radarr"]);
    assert!(uninstalled(&["prowlarr".to_owned()], &listed).is_empty());
    assert!(installs_in(&serde_json::json!({"data": {"install": {"plugin": "x"}}})).is_empty());
}
