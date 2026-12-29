//! lemonfiber, the build under test or one released before it, run as an operator runs it:
//! its own configuration and data directories, every answer read as JSON.

use std::ffi::OsStr;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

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

/// The key an install a start offers lists every approval its reading asks for under.
const APPROVALS: &str = "approvals";

/// The key an install's reading lists each privileged shape it would take under.
const TAKING: &str = "taking";

/// The key an install's reading lists each credential it would grant the plugin under.
const GRANTING: &str = "granting";

/// The key an install's reading lists what would be let reach the core under.
const REACHING: &str = "reaching";

/// Where `plugin installed` lists every answer kept as given outside a contract.
const KEPT_OUTSIDE: &str = "/data/nonconforming";

/// One lemonfiber, kept beneath a directory of its own.
pub struct Core {
    /// The program run.
    program: PathBuf,
    /// Where its configuration is kept.
    config: PathBuf,
    /// Where its data is kept.
    data: PathBuf,
}

/// One run of it going on beside the rest, ended with this.
pub struct Running(Option<std::process::Child>);

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(child) = &mut self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// A run that panics says what the install kept against each adapter as it fails.
impl Drop for Core {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("{}", self.kept_outside());
        }
    }
}

/// What one run of it said, debugged as it is printed.
pub struct Ran {
    /// Whether it exited zero.
    pub succeeded: bool,
    /// The code it exited with, where it ran and ended by itself.
    pub code: Option<i32>,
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
    /// The build under test, keeping everything beneath `root`.
    #[must_use]
    pub fn beneath(root: &Path) -> Self {
        Self::of(Path::new(env!("CARGO_BIN_EXE_lemonfiber")), root)
    }

    /// The lemonfiber at `program`, keeping everything beneath `root`.
    #[must_use]
    pub fn of(program: &Path, root: &Path) -> Self {
        Self {
            program: program.to_owned(),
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
        self.heard(args, (typed, withheld), &mut |_| ())
    }

    /// As [`Self::withholding`], handing `hearing` each line it prints on standard output as
    /// it prints it.
    #[must_use]
    pub fn heard(
        &self,
        args: &[&str],
        (typed, withheld): (&str, &[&str]),
        hearing: &mut dyn FnMut(&str),
    ) -> Ran {
        let child = Command::new(&self.program)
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
                code: None,
                said: serde_json::Value::Null,
                printed: shown(format!("{args:?}: {child:?}"), withheld),
            };
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(typed.as_bytes());
        }
        let complaining = child.stderr.take().map(|mut stderr| {
            std::thread::spawn(move || {
                let mut said = Vec::new();
                let _ = stderr.read_to_end(&mut said);
                String::from_utf8_lossy(&said).into_owned()
            })
        });
        let mut stdout = String::new();
        for line in child
            .stdout
            .take()
            .into_iter()
            .flat_map(|stdout| BufReader::new(stdout).split(b'\n'))
            .map_while(Result::ok)
        {
            let line = String::from_utf8_lossy(&line);
            hearing(&line);
            stdout.push_str(&line);
            stdout.push('\n');
        }
        let stderr = complaining
            .and_then(|complaining| complaining.join().ok())
            .unwrap_or_default();
        let Ok(status) = child.wait() else {
            return Ran {
                succeeded: false,
                code: None,
                said: serde_json::Value::Null,
                printed: shown(format!("{args:?}: no output"), withheld),
            };
        };
        let said = serde_json::from_str(stdout.trim()).unwrap_or_else(|_| documents(&stdout));
        let held = secrets_in(&said);
        let every: Vec<&str> = withheld
            .iter()
            .copied()
            .chain(held.iter().map(String::as_str))
            .collect();
        let ran = Ran {
            succeeded: status.success(),
            code: status.code(),
            printed: shown(
                format!("$ lemonfiber {}\n{stdout}\n{stderr}", args.join(" ")),
                &every,
            ),
            said,
        };
        println!("{}", ran.printed);
        ran
    }

    /// Start it with `args` and leave it running for as long as what is answered is held.
    ///
    /// # Panics
    ///
    /// Where it cannot be started.
    #[must_use]
    pub fn running(&self, args: &[&str]) -> Running {
        let child = Command::new(&self.program)
            .args(self.dirs())
            .args(args)
            .stdin(Stdio::null())
            .spawn();
        assert!(child.is_ok(), "{args:?}: {child:?}");
        Running(child.ok())
    }

    /// Every answer an installed plugin's adapter gave outside its contract that the
    /// install keeps, as `plugin installed` lists it, one line each naming the plugin, the
    /// capability, the operation, why, and when; or, where the list could not be read,
    /// how the read ended.
    #[must_use]
    pub fn kept_outside(&self) -> String {
        let read = Command::new(env!("CARGO_BIN_EXE_lemonfiber"))
            .arg("--json")
            .args(self.dirs())
            .args(["plugin", "installed"])
            .output();
        let listed = read
            .as_ref()
            .ok()
            .filter(|output| output.status.success())
            .and_then(|output| serde_json::from_slice::<serde_json::Value>(&output.stdout).ok());
        let Some(kept) = listed
            .as_ref()
            .and_then(|said| said.pointer(KEPT_OUTSIDE))
            .and_then(serde_json::Value::as_array)
        else {
            return format!(
                "what was kept as answered outside a contract could not be read: {}",
                read.map_or_else(
                    |why| why.kind().to_string(),
                    |output| output.status.to_string()
                )
            );
        };
        let lines: Vec<String> = kept
            .iter()
            .map(|one| {
                format!(
                    "{} as {}, asked {}: {} (at {})",
                    text_of(one, "plugin"),
                    text_of(one, "capability"),
                    text_of(one, "operation"),
                    text_of(one, "why"),
                    one.get("at").map_or_else(String::new, ToString::to_string)
                )
            })
            .collect();
        format!(
            "kept as answered outside a contract ({}):\n{}",
            lines.len(),
            lines.join("\n")
        )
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

    /// What `args` prints to somebody reading it, or why it could not be run.
    #[must_use]
    pub fn shown(&self, args: &[&str]) -> String {
        Command::new(&self.program)
            .args(self.dirs())
            .args(args)
            .stdin(Stdio::null())
            .output()
            .map_or_else(
                |why| format!("{args:?}: {why}"),
                |output| String::from_utf8_lossy(&output.stdout).into_owned(),
            )
    }

    /// It running `args` for as long as what is answered is held.
    ///
    /// # Errors
    ///
    /// Why it could not be started.
    pub fn kept_running(&self, args: &[&str]) -> Result<Running, String> {
        Command::new(&self.program)
            .args(self.dirs())
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .map(|child| Running(Some(child)))
            .map_err(|why| format!("{args:?}: {why}"))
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

    /// Run `args`, and where it names an offer, run it again answering that offer and
    /// approving as itself every approval each install it offers lists, as an operator
    /// answering a start does.
    #[must_use]
    pub fn approved_installs(&self, args: &[&str]) -> Ran {
        self.answered(args, asked_in)
    }

    /// [`Self::answering`], every plugin an offer it answered named to install held to being
    /// installed.
    fn answered(
        &self,
        args: &[&str],
        approving: impl Fn(&serde_json::Value) -> Vec<String>,
    ) -> Ran {
        let mut named = Vec::new();
        let ran = self.answering(args, &approving, &mut named);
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
            code: ran.code,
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

/// Every item a reading `said` lists under `key`, wherever it lists them.
fn listed_under<'a>(said: &'a serde_json::Value, key: &str) -> Vec<&'a serde_json::Value> {
    match said {
        serde_json::Value::Object(fields) => fields
            .iter()
            .flat_map(|(name, value)| match value {
                serde_json::Value::Array(listed) if name == key => listed.iter().collect(),
                other => listed_under(other, key),
            })
            .collect(),
        serde_json::Value::Array(items) => items
            .iter()
            .flat_map(|item| listed_under(item, key))
            .collect(),
        _ => Vec::new(),
    }
}

/// Every install a start's reading `said` offers, wherever it lists them.
fn offered_in(said: &serde_json::Value) -> Vec<&serde_json::Value> {
    listed_under(said, INSTALLING)
}

/// Every plugin a start's reading `said` offers to install, wherever it lists them.
fn installs_in(said: &serde_json::Value) -> Vec<String> {
    offered_in(said)
        .into_iter()
        .filter_map(|one| one.get("plugin").and_then(serde_json::Value::as_str))
        .map(str::to_owned)
        .collect()
}

/// Every approval the installs a reading `said` offers list, and each shape an install's
/// reading would take, each credential it would grant and what it would let reach the core
/// name, once each.
fn asked_in(said: &serde_json::Value) -> Vec<String> {
    let offered = offered_in(said)
        .into_iter()
        .filter_map(|one| one.get(APPROVALS).and_then(serde_json::Value::as_array))
        .flatten();
    let taken = [TAKING, GRANTING, REACHING]
        .into_iter()
        .flat_map(|key| listed_under(said, key))
        .filter_map(|one| one.get(APPROVAL));
    let mut asked: Vec<String> = offered
        .chain(taken)
        .filter_map(serde_json::Value::as_str)
        .map(str::to_owned)
        .collect();
    asked.sort();
    asked.dedup();
    asked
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

/// The text `one` holds under `name`, or `?` where it holds none.
fn text_of<'a>(one: &'a serde_json::Value, name: &str) -> &'a str {
    one.get(name)
        .and_then(serde_json::Value::as_str)
        .unwrap_or("?")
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

#[test]
fn every_approval_an_offered_install_lists_is_approved_once() {
    let offered = serde_json::json!([{"kind": "lifecycle", "data": {"offer": "e90647cb", "installing": [
        {"plugin": "jellyfin", "offer": "a", "approvals": ["render@jellyfin", "token@sonarr"]},
        {"plugin": "radarr", "offer": "b", "approvals": ["token@sonarr"]},
        {"plugin": "prowlarr", "offer": "c"}
    ], "approval": "not@listed"}}]);
    assert_eq!(asked_in(&offered), ["render@jellyfin", "token@sonarr"]);
    assert!(asked_in(&serde_json::json!({"data": {"approvals": ["x@y"]}})).is_empty());
}

#[test]
fn every_credential_an_install_would_grant_is_approved_once() {
    let reading = serde_json::json!({"kind": "install", "data": {"install": {"granting": [
        {"credential": "radarr:upstream-key", "of": "radarr", "for": "library.curate", "asks": "ombi", "approval": "radarr:upstream-key@ombi"},
        {"credential": "sonarr:upstream-key", "of": "sonarr", "for": "library.curate", "asks": "ombi", "approval": "sonarr:upstream-key@ombi"}
    ], "taking": [{"service": "ombi", "shape": "render", "approval": "render@ombi"}]}}});
    assert_eq!(
        asked_in(&reading),
        [
            "radarr:upstream-key@ombi",
            "render@ombi",
            "sonarr:upstream-key@ombi"
        ]
    );
}

#[test]
fn every_shape_an_install_would_take_is_approved_once() {
    let reading = serde_json::json!({"kind": "install", "data": {"install": {"taking": [
        {"service": "emby", "shape": "render", "approval": "render@emby"},
        {"service": "emby-transcoder", "shape": "render", "approval": "render@emby"}
    ], "would": {"services": [{"shape": "render"}]}}}});
    assert_eq!(asked_in(&reading), ["render@emby"]);
}

#[test]
fn what_an_install_would_let_reach_the_core_is_approved_once() {
    let reading = serde_json::json!({"kind": "install", "data": {"install": {"reaching": [
        {"plugin": "songs", "approval": "core@songs", "services": [
            {"service": "songs-adapter", "needs": "media.serve"}
        ]}
    ]}}});
    assert_eq!(asked_in(&reading), ["core@songs"]);
}
