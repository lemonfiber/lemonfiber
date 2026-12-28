//! Every command the command line accepts, asked to rehearse, against a real disk.
//!
//! `--dry-run` is declared global, so every subcommand takes it. What that used to
//! mean is that every subcommand *accepted* it, and sixteen of them then went ahead —
//! wired the stack, rotated the credential, wrote the archive — and reported it as a
//! rehearsal. A flag that is accepted and ignored is worse than one that is absent,
//! because the absent one errors and the operator finds out immediately.
//!
//! The decision now lives in one place, `app::rehearsal`, in a match the compiler
//! checks. This is the other half: the claim that a command makes when it says it
//! reports rather than acts is a claim about the world, and only the world can
//! settle it.
//!
//! **What it asserts, and against what.** Each command is dispatched against a
//! context whose configuration home, stack directory and data root are real
//! directories on a real disk, holding the settings a run reads. The tree is hashed
//! before and after, file by file, and a rehearsal that added, removed or changed a
//! byte of it fails here naming the path. That is deliberately not a fake: the writes
//! that hid the longest were the ones that never went through a port at all — the
//! stack being materialised on every lifecycle command, the record of what was
//! materialised, the setup progress file, the quality selection — and a filesystem
//! fake cannot see any of them.
//!
//! The seams that reach *off* this machine are fakes, and that is not a weakening.
//! A real host adapter would install a launch agent into the home directory of
//! whoever ran this, and a real eraser would be handed the paths a `forget` names.
//! Those are recorders: the assertion is that they were asked for nothing, which is
//! the same assertion, made where letting the real thing answer would be damage
//! rather than evidence. The archive vault is a recorder for a second reason as well
//! as that one: two commands need somewhere to keep an archive before they reach
//! anything worth watching, and without one they are refused at the door — which is a
//! pass that says nothing about what they would have done.
//!
//! **Completeness.** The list below is held against clap's own subcommands, so a new
//! command that nobody decided a rehearsal for fails here as well as failing to
//! compile in `app::rehearsal`. Three subcommands are named as not going through the
//! dispatcher at all, which is a fact about them rather than an exemption: streaming
//! logs, the terminal and the pass service are not values that arrive once. `help` is
//! clap's, not lemonfiber's, and answers nothing.

use samples::{beyond_the_command_line, samples, NOT_DISPATCHED};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use clap::CommandFactory as _;

use lemonfiber::carried::STACK;
use lemonfiber::cli::Cli;
use lemonfiber_core::app::rehearsal::{keeps_its_own_record, Rehearsal};
use lemonfiber_core::app::{dispatch, Command, Ctx};
use lemonfiber_core::archive::{Archive, Archiving, Fault, Found, Reader, Space, Vault};
use lemonfiber_core::backup::{Existing, Item, Manifest};
use lemonfiber_core::config::paths::Paths;
use lemonfiber_core::config::{Protocols, Settings};
use lemonfiber_core::platform::Environment;
use lemonfiber_core::ports::hosting::Manager;
use lemonfiber_core::stack::Source;
use lemonfiber_fixtures::erasing::Erasing;
use lemonfiber_fixtures::hosting::Hosting;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::ports::Stopped;
use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::support::{spoke, Recording, Reporting};
use lemonfiber_fixtures::walking::Walking;

/// Every subcommand clap accepts, so a new one cannot be added without a sample.
fn subcommands() -> BTreeSet<String> {
    Cli::command()
        .get_subcommands()
        .map(|command| command.get_name().to_owned())
        .filter(|name| !NOT_DISPATCHED.contains(&name.as_str()))
        .collect()
}

/// A plugin's source, written where a rehearsal can read one.
///
/// Outside every scratch home on purpose: what this file compares is what a run left
/// in lemonfiber's own directories, and somebody else's working copy is neither. A
/// source that sat inside one would show up in the comparison as a change the run
/// did not make.
///
/// Whole rather than minimal, because a manifest the reader refuses is turned back
/// before it reaches the write — which would be a pass saying nothing about the
/// thing this drives it for.
fn a_plugin_source() -> &'static Path {
    static WRITTEN: std::sync::LazyLock<lemonfiber_fixtures::scratch::Scratch> =
        std::sync::LazyLock::new(|| {
            let at = lemonfiber_fixtures::scratch::Scratch::new("rehearsed-plugin");
            let _ = std::fs::write(
                at.join("plugin.toml"),
                r#"
schema_version = 1

[plugin]
id          = "komga"
name        = "Komga"
version     = "1.2.0"
description = "Reads your comics on any browser"
without_it  = "Files on disk, no way to read them"
upstream    = "https://example.invalid"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "komga"
name        = "Komga"
image       = "example.invalid/komga"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.11.0"
port        = 25600
bind        = "lan"
criticality = "important"
takes_data  = true
config_path = "/config"
"#,
            );
            at
        });
    WRITTEN.path()
}

/// Every file under `root`, with its bytes, so two readings can be compared.
///
/// Read rather than watched, because what matters is whether anything is different
/// afterwards rather than how it got that way, and a directory that was created and
/// removed again left nothing behind — which is what a probe does and is not a
/// change to report.
fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut held = BTreeMap::new();
    let mut looking = vec![root.to_path_buf()];
    while let Some(here) = looking.pop() {
        let Ok(entries) = std::fs::read_dir(&here) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                looking.push(path);
            } else if let Ok(bytes) = std::fs::read(&path) {
                held.insert(path, bytes);
            }
        }
    }
    held
}

/// A scratch home for one command, holding the settings a run reads.
///
/// Its own directory per command so a failure names the command that caused it, and
/// so one command's writes cannot be another's starting point.
///
/// `configured` is what most commands need and one refuses: setup will not run on a
/// machine that already holds configuration, so against a scratch with settings in it
/// every setup sample is turned back before it reaches the writes this file exists to
/// catch — the resumable progress file among them. Given the choice rather than
/// special-cased inside, so the two shapes of machine are named where a sample is
/// driven rather than inferred somewhere further down.
fn scratch(named: &str, configured: bool) -> lemonfiber_fixtures::scratch::Scratch {
    let dir = lemonfiber_fixtures::scratch::Scratch::unmade(named);
    let _ = std::fs::create_dir_all(dir.join("data"));
    if configured {
        let _ = std::fs::write(
            dir.join(".env"),
            format!(
                "DATA_ROOT={}\nLF_PROJECT=lemonfiber\n",
                dir.join("data").display()
            ),
        );
    }
    dir
}

/// Whether this command needs a machine nothing has configured yet.
///
/// Only setup, and only because it refuses one that is. Everything else reads a data
/// root out of the settings and would have nothing to work from without them.
fn before_configuration(command: &Command) -> bool {
    matches!(command, Command::Setup(_))
}

/// An archive that answers every read and records every write without making one.
///
/// A recorder rather than the real packer, for the reason the host adapter is one: a
/// real vault handed a capture would write a tar into the scratch home, which is a
/// thing the tree comparison would catch — but it would also be the one seam here
/// allowed to be slow, and what is being asserted is that it was asked for nothing.
/// Without it the two commands that need somewhere to keep an archive are refused
/// before they reach anything worth watching, which is a pass that says nothing.
#[derive(Default)]
struct Vaulting {
    /// Every destination it was asked to write, which must be none.
    wrote: Mutex<Vec<PathBuf>>,
    /// Every archive it was asked to prune, which must be none.
    removed: Mutex<Vec<String>>,
}

impl Vaulting {
    /// What it was asked to write or take away, as one list of findings.
    fn asked(&self) -> Vec<String> {
        let wrote = self
            .wrote
            .lock()
            .map(|held| held.clone())
            .unwrap_or_default();
        let removed = self
            .removed
            .lock()
            .map(|held| held.clone())
            .unwrap_or_default();
        wrote
            .into_iter()
            .map(|dest| format!("wrote the archive {}", dest.display()))
            .chain(
                removed
                    .into_iter()
                    .map(|name| format!("pruned the archive {name}")),
            )
            .collect()
    }

    /// Note a destination it was asked to write, and refuse: a rehearsal that got as
    /// far as asking has already failed, and answering yes would leave the report
    /// claiming a file exists.
    fn refuse(&self, dest: &Path) -> Result<(), Fault> {
        if let Ok(mut wrote) = self.wrote.lock() {
            wrote.push(dest.to_path_buf());
        }
        Err(Fault::new("a rehearsal asked for an archive to be written"))
    }
}

#[async_trait]
impl Archive for Vaulting {
    async fn space(&self, _dir: &Path, _items: &[Item]) -> Result<Space, Fault> {
        Ok(Space {
            needed: 1_024,
            available: u64::MAX,
        })
    }

    async fn found(&self, items: &[Item]) -> Result<Vec<Found>, Fault> {
        Ok(vec![Found::Held; items.len()])
    }
    async fn write(
        &self,
        dest: &Path,
        _manifest: &Manifest,
        _contents: lemonfiber_core::archive::Contents,
        _meter: std::sync::Arc<dyn lemonfiber_core::copying::Meter>,
    ) -> Result<(), Fault> {
        self.refuse(dest)
    }

    async fn write_files(&self, dest: &Path, _files: &[(String, String)]) -> Result<(), Fault> {
        self.refuse(dest)
    }

    async fn existing(&self, _dir: &Path) -> Result<Vec<Existing>, Fault> {
        Ok(Vec::new())
    }

    async fn remove(&self, _dir: &Path, name: &str) -> Result<(), Fault> {
        if let Ok(mut removed) = self.removed.lock() {
            removed.push(name.to_owned());
        }
        Err(Fault::new("a rehearsal asked for an archive to be pruned"))
    }
}

#[async_trait]
impl Reader for Vaulting {
    async fn read_manifest(&self, _src: &Path) -> Result<Manifest, Fault> {
        Err(Fault::new("no archive here holds a manifest"))
    }

    async fn staged(
        &self,
        _src: &std::path::Path,
        _areas: &[lemonfiber_core::backup::Area],
        _time: u64,
        _meter: std::sync::Arc<dyn lemonfiber_core::copying::Meter>,
    ) -> Result<lemonfiber_core::archive::Beside, lemonfiber_core::archive::Fault> {
        Err(Fault::new(
            "a rehearsal asked for an archive to be unpacked",
        ))
    }

    fn opening(&self, _src: &std::path::Path) -> lemonfiber_core::held::Opening {
        std::sync::Arc::new(|| Err(std::io::Error::other("nothing reads this archive")))
    }
}

/// What a rehearsal was handed, and what it was asked of afterwards.
struct Watched {
    runner: Arc<Recording>,
    http: Arc<Fake>,
    eraser: Arc<Erasing>,
    hosting: Arc<Hosting>,
    archives: Arc<Vaulting>,
}

/// A context that rehearses, over a real disk and recording seams.
fn rehearsing(dir: &Path) -> (Ctx, Watched) {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let http = Fake::always(Answer::reply(200, "{}"));
    let eraser = Erasing::willing();
    let hosting = Hosting::with(Manager::Launchd);
    let archives = Arc::new(Vaulting::default());

    let ctx = Ctx::new(
        lemonfiber_core::ports::seams::Seams {
            runner: Arc::clone(&runner) as Arc<dyn lemonfiber_core::ports::Runner>,
            engine: Arc::new(Reporting::absent()),
            clock: Stopped::today(),
            filesystem: Arc::new(lemonfiber_adapters::Disk),
            http: Arc::clone(&http) as Arc<dyn lemonfiber_core::ports::Http>,
            images: Pulled::holding(Vec::new()),
            networks: lemonfiber_fixtures::networked::Networked::none(),
            eraser: Arc::clone(&eraser) as Arc<dyn lemonfiber_core::ports::filesystem::Eraser>,
            occupancy: Walking::holding(Vec::new()),
            hosting: Arc::clone(&hosting) as Arc<dyn lemonfiber_core::ports::Host>,
            program: lemonfiber_fixtures::proving::Proving::unreachable(),
            serving: lemonfiber_fixtures::serving::Serves::unreachable(),
            registry: lemonfiber_fixtures::registered::Registered::unpublished(),
            ..lemonfiber_adapters::live()
        },
        Source::Embedded(&STACK),
        Settings {
            env_file: Some(dir.join(".env")),
            stack_dir: Some(dir.join("stack")),
            data_root: Some(dir.join("data")),
            companion: Some(dir.join("companion")),
            protocols: Protocols::both(),
            ..Settings::default()
        },
        Environment::LinuxNative,
    )
    .with_archives(Archiving {
        paths: Paths::at(dir, dir),
        vault: Arc::clone(&archives) as Arc<dyn Vault>,
    })
    .rehearsing();

    (
        ctx,
        Watched {
            runner,
            http,
            eraser,
            hosting,
            archives,
        },
    )
}

/// The Compose and Docker words that change something when they are run.
///
/// A closed list rather than "anything at all": a rehearsal reads with the runner —
/// `docker compose version`, `hostname` — and refusing those would be refusing it the
/// facts it reports from.
const CHANGES: [&str; 9] = [
    "up", "down", "start", "stop", "restart", "kill", "rm", "create", "pull",
];

/// Drive one command as a rehearsal and say nothing changed, or why that is wrong.
async fn unchanged(named: &str, command: Command) -> Result<(), String> {
    let dir = scratch(named, !before_configuration(&command));
    let kept = keeps_its_own_record(&command);
    let own = |path: &PathBuf| kept.is_some_and(|kept| path.file_name() == Some(kept.as_ref()));
    let mut before = tree(&dir);
    before.retain(|path, _| !own(path));
    let (ctx, watched) = rehearsing(&dir);

    // The answer is not asserted on. A rehearsal of `restore` against an archive that
    // is not there fails, and so it should — what is being asked here is what it left
    // behind on its way to failing.
    let _ = dispatch(command, &ctx).await;

    let mut after = tree(&dir);
    after.retain(|path, _| !own(path));
    let mut wrong = Vec::new();
    for (path, bytes) in &after {
        match before.get(path) {
            None => wrong.push(format!("wrote {}", path.display())),
            Some(was) if was != bytes => wrong.push(format!("changed {}", path.display())),
            Some(_) => {}
        }
    }
    for path in before.keys() {
        if !after.contains_key(path) {
            wrong.push(format!("removed {}", path.display()));
        }
    }

    for argv in watched.runner.seen() {
        if argv.iter().any(|word| CHANGES.contains(&word.as_str())) {
            wrong.push(format!("ran `{}`", argv.join(" ")));
        }
    }
    for request in watched.http.requests() {
        if request.method != lemonfiber_core::ports::http::Method::Get {
            wrong.push(format!("sent {:?} {}", request.method, request.url));
        }
    }
    for path in watched.eraser.asked() {
        wrong.push(format!("asked to erase {}", path.display()));
    }
    for placed in watched.hosting.placed() {
        wrong.push(format!("installed the service `{}`", placed.name));
    }
    for name in watched.hosting.withdrawn() {
        wrong.push(format!("removed the service `{name}`"));
    }
    wrong.extend(watched.archives.asked());

    let _ = std::fs::remove_dir_all(&dir);
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!("`{named}` --dry-run {}", first_few(&wrong)))
    }
}

/// How many of a command's findings are worth printing.
///
/// A rehearsed lifecycle command wrote the entire embedded stack, which is some
/// hundreds of files on one line — a failure nobody reads is a failure that gets
/// rerun rather than fixed. Enough to see the shape, and the count for the scale.
const FEW: usize = 4;

/// The first few findings and how many there were, as one phrase.
fn first_few(wrong: &[String]) -> String {
    let shown = wrong
        .iter()
        .take(FEW)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    match wrong.len().checked_sub(FEW) {
        None | Some(0) => shown,
        Some(rest) => format!("{shown}, and {rest} more"),
    }
}

/// The requirement in one sentence, over every command the command line has.
#[tokio::test]
async fn no_command_changes_anything_when_it_is_rehearsing() {
    let mut failed = Vec::new();
    for (named, command) in samples().into_iter().chain(beyond_the_command_line()) {
        if let Err(why) = unchanged(named, command).await {
            failed.push(why);
        }
    }
    assert!(
        failed.is_empty(),
        "a rehearsal changed this machine:\n  {}",
        failed.join("\n  ")
    );
}

/// A subcommand nobody decided a rehearsal for fails here, not in production.
///
/// The compiler already refuses a new `Command` with no verdict. This is the other
/// direction: a verdict decided and never driven is a verdict nothing has checked.
#[test]
fn every_subcommand_the_command_line_accepts_is_driven_here() {
    let sampled: BTreeSet<String> = samples()
        .into_iter()
        .map(|(named, _)| named.to_owned())
        .collect();
    let missing: Vec<String> = subcommands().difference(&sampled).cloned().collect();
    assert!(
        missing.is_empty(),
        "these subcommands take `--dry-run` and nothing here asks what that does: {}",
        missing.join(", ")
    );
}

/// And the other way, so a sample for a subcommand that no longer exists is noticed
/// rather than quietly driving something the operator cannot ask for.
#[test]
fn nothing_is_driven_here_that_the_command_line_does_not_accept() {
    let offered = subcommands();
    let stray: Vec<&str> = samples()
        .iter()
        .map(|(named, _)| *named)
        .filter(|named| !offered.contains(*named))
        .collect();
    assert!(
        stray.is_empty(),
        "these are driven as subcommands and are not ones: {}",
        stray.join(", ")
    );
}

/// Whether the command line accepts this, read the way a refusal writes it.
///
/// A word is a subcommand and a `--word` is a flag on whatever subcommand came before
/// it, which is the grammar the names in `app::rehearsal` are written in.
fn typed(named: &str) -> bool {
    let mut here = Cli::command();
    here.build();
    for word in named.split_whitespace() {
        if let Some(flag) = word.strip_prefix("--") {
            if !here.get_arguments().any(|arg| arg.get_long() == Some(flag)) {
                return false;
            }
            continue;
        }
        let Some(next) = here.find_subcommand(word).cloned() else {
            return false;
        };
        here = next;
    }
    true
}

/// Every name a refusal publishes is a command line that can actually be typed.
///
/// A refusal ends with `Run lemonfiber <named> without --dry-run when you mean it`,
/// and `<named>` comes from `app::rehearsal`, which is in another crate and had
/// never been read against clap. Three of them named nothing: `household remove` for a
/// subcommand that is top-level, `self-update` for what is spelled `update self`, and
/// `repair` for a thing the command line does not offer at all — it arrives from the
/// terminal and the web interface, where the command line's word for it is `doctor
/// --fix`. Each sent an operator who had just been told no to a second error.
///
/// Only the names that can reach a refusal. The verdicts that permit a rehearsal never
/// publish theirs, and several of those are how an operator *says* a command rather
/// than how they type it — `allow` for `household allow`, `archives` for a `restore`
/// with nothing named. Widening this to those would be asking prose to be a command
/// line. If something starts printing them, this is where to widen it.
#[test]
fn every_name_a_refusal_publishes_can_be_typed() {
    let refusing: BTreeSet<String> = samples()
        .into_iter()
        .chain(beyond_the_command_line())
        .map(|(_, command)| command.asked())
        .filter(|asked| !matches!(asked.rehearsal, Rehearsal::Reads | Rehearsal::Reports))
        .map(|asked| asked.named.to_owned())
        .collect();

    assert!(
        !refusing.is_empty(),
        "no command here refuses the flag, so this test is reading nothing"
    );

    let wrong: Vec<&String> = refusing.iter().filter(|named| !typed(named)).collect();

    assert!(
        wrong.is_empty(),
        "a refusal tells the operator to run these, and the command line has no such \
         thing: {wrong:?}"
    );
}

mod samples;
