use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use std::sync::Arc;

use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::support::{Keyed, Recording, Reporting, refused as engine_refused, spoke};

use super::{Asked, plugins};
use crate::app::Ctx;
use crate::app::fixtures::{FakeArchive, archiving};
use crate::config::paths::PLUGINS;
use crate::journal::Change;
use crate::plugin::Installs;
use crate::plugin::Verdict;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::http::Http;
use crate::test_support::unguarded_stack;
use crate::test_support::{a_context, a_password, env_at};

/// A plugin's source, as one lands on an operator's disk.
const MANIFEST: &str = r#"
schema_version = 1

[plugin]
id          = "kiosk"
name        = "Kiosk"
version     = "1.2.0"
description = "Reads your comics on any browser"
without_it  = "Files on disk, no way to read them"
upstream    = "https://example.invalid"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "kiosk"
name        = "Kiosk"
image       = "example.invalid/kiosk"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.11.0"
port        = 25690
bind        = "lan"
criticality = "important"
takes_data  = true
config_path = "/app/data"
"#;

/// The same manifest, declaring one proof of its one service.
///
/// A proof rather than a claim's probe, because a proof is the thing that gates an
/// install: a claim says what the service can do and a proof says what has to hold
/// for installing it to be worth doing at all.
const PROVING: &str = r#"
schema_version = 1

[plugin]
id          = "kiosk"
name        = "Kiosk"
version     = "1.2.0"
description = "Reads your comics on any browser"
without_it  = "Files on disk, no way to read them"
upstream    = "https://example.invalid"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "kiosk"
name        = "Kiosk"
image       = "example.invalid/kiosk"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.11.0"
port        = 25690
bind        = "lan"
criticality = "important"
takes_data  = true
config_path = "/app/data"

[[proof]]
id      = "answers"
title   = "the library API answers"
why     = "a plugin whose service does not answer is not installed"
request = { method = "GET", path = "/api/v1/libraries" }
expect  = { status = 200, json_array_min = 0 }
"#;

/// The same manifest again, this time also contributing a row to the doctor's own
/// register — one whose service will not answer it.
const CONTRIBUTING: &str = r#"
schema_version = 1

[plugin]
id          = "kiosk"
name        = "Kiosk"
version     = "1.2.0"
description = "Reads your comics on any browser"
without_it  = "Files on disk, no way to read them"
upstream    = "https://example.invalid"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "kiosk"
name        = "Kiosk"
image       = "example.invalid/kiosk"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.11.0"
port        = 25690
bind        = "lan"
criticality = "important"
takes_data  = true
config_path = "/app/data"

[requires]
capabilities = ["doctor.contribute"]

[[proof]]
id      = "answers"
title   = "the library API answers"
why     = "a plugin whose service does not answer is not installed"
request = { method = "GET", path = "/api/v1/libraries" }
expect  = { status = 200, json_array_min = 0 }

[[contribution]]
at        = "doctor.check"
id        = "kiosk:claimed"
title     = "Kiosk has an administrator"
category  = "credentials"
request   = { method = "GET", path = "/api/v1/claim" }
expect    = { status = 200 }
fixture   = "fixtures/claim.json"
why       = "An unclaimed Kiosk hands administrator to whoever asks first."

[[contribution]]
at     = "doctor.remedy"
id     = "kiosk:claim-it"
for    = "kiosk:claimed"
action = "Open Kiosk and create the administrator account"
why    = "Until somebody does, the first caller on the household network becomes it."
"#;

/// An engine that answers, and runs no container.
fn holding_nothing() -> Arc<Reporting> {
    Arc::new(Reporting::holding(&[], Lifecycle::Exited, Health::None))
}

/// A context whose settings point at a scratch configuration directory, with a
/// stack directory beside it for the install to write its wiring into, over a stack no
/// guard moves in.
///
/// Both under one scratch root, so the layout a run resolves — the journal in the
/// configuration directory, the stack under the data one — is the layout an
/// installed machine has rather than an arrangement invented for the test.
pub(super) fn ctx(name: &str) -> Ctx {
    let env_file = env_at(name, &a_password());
    let stack = env_file.with_file_name("data").join("stack");
    a_context()
        .engine(holding_nothing())
        .over(unguarded_stack())
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(stack),
            ..crate::config::Settings::default()
        })
        .holding(env_file)
        .build()
        .with_archives(archiving(&Arc::new(FakeArchive::carrying())))
}

/// The same, with the runner and the transport a run that proves needs.
///
/// The runner answers for the container engine and the transport answers for the
/// service: an install that proves reaches both, and a context that faked neither
/// would be a test about a real machine's Docker and a real machine's ports.
pub(super) fn proving(
    name: &str,
    runner: Arc<dyn crate::ports::Runner>,
    http: Arc<dyn Http>,
) -> Ctx {
    let env_file = env_at(name, &a_password());
    let stack = env_file.with_file_name("data").join("stack");
    a_context()
        .runner(runner)
        .engine(holding_nothing())
        .over(unguarded_stack())
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(stack),
            ..crate::config::Settings::default()
        })
        .holding(env_file)
        .build()
        .with_archives(archiving(&Arc::new(FakeArchive::carrying())))
        .with_http(http)
        .with_program(crate::test_support::fencing::alone())
        .with_patience(std::time::Duration::ZERO)
}

/// A transport that answers the one path the proof above asks at.
pub(super) fn answering(status: u16) -> Arc<dyn Http> {
    Fake::by_path(vec![(
        "/api/v1/libraries",
        lemonfiber_fixtures::http::Answer::reply(status, "[]"),
    )])
}

/// What one verdict is, in one word: the outcome it is published under, or `unasked`.
///
/// A word rather than a pattern at each case, because a pattern's other half is a
/// branch nothing ever takes — and a case that cannot say which of the outcomes it
/// got is a case that would pass on any of them.
fn came_to(verdict: Option<&Verdict>) -> String {
    verdict
        .and_then(|verdict| serde_json::to_value(verdict).ok())
        .and_then(|said| {
            said.get("outcome")
                .and_then(|word| word.as_str().map(str::to_owned))
        })
        .unwrap_or_else(|| "unasked".to_owned())
}

/// What a verdict that established nothing says stopped it.
///
/// Empty for every other verdict, so a case asserting on it is asserting on the
/// one that carries a reason rather than on whichever it happened to get.
fn why(verdict: Option<&Verdict>) -> String {
    match verdict {
        Some(Verdict::Unproven { why }) => why.clone(),
        None
        | Some(
            Verdict::Passed
            | Verdict::Failed { .. }
            | Verdict::FailingAsDeclared { .. }
            | Verdict::Open { .. },
        ) => String::new(),
    }
}

/// The project directory a context runs, which is what the install puts wiring under.
pub(super) fn stack_of(ctx: &Ctx) -> PathBuf {
    crate::app::project::directory(ctx).unwrap_or_default()
}

/// The same, rehearsing rather than writing.
fn rehearsing(name: &str) -> Ctx {
    let mut ctx = ctx(name);
    ctx.dry_run = true;
    ctx
}

/// Where a context keeps the record.
pub(super) fn record_of(ctx: &Ctx) -> PathBuf {
    ctx.settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name(PLUGINS))
        .unwrap_or_default()
}

/// Whether `password` is recorded for the administrator of `ctx`'s media server and handed to
/// its adapter.
pub(in crate::app) fn recorded(ctx: &Ctx, password: &str) -> bool {
    use crate::app::targets::{hosted, record_secret};
    let manifest = ctx.stack.manifest().ok();
    let server = manifest.and_then(|manifest| hosted(ctx, &manifest));
    server.is_some_and(|server| {
        record_secret(ctx, &server.setting, password, crate::seed::OPERATION).is_ok()
            && server.hand_upstream(ctx, password).is_ok()
    })
}

/// Make a record impossible to rewrite while it stays readable, answering whether
/// that held.
///
/// A record is written under a staging name beside it and moved into place, so a
/// directory holding something under that name is what no write gets past — on every
/// platform, and without changing whether the record itself can be read.
pub(super) fn unrewritable(record: &Path) -> bool {
    std::fs::create_dir_all(staging_of(record).join("held")).is_ok()
}

/// The name a record is written under before it is moved into place.
fn staging_of(record: &Path) -> PathBuf {
    let mut name = record.file_name().unwrap_or_default().to_os_string();
    name.push(".writing");
    record.with_file_name(name)
}

/// A plugin source written to a scratch directory, with every recording its adapters owe
/// answered inside their contracts.
fn source(named: &str, manifest: &str) -> lemonfiber_fixtures::scratch::Scratch {
    let at = lemonfiber_fixtures::scratch::Scratch::new(&format!("installing-{named}"));
    let _ = std::fs::write(at.join("plugin.toml"), manifest);
    crate::test_support::recordings_owed(&at);
    at
}

/// What asking this came to once its reading is answered with the offer it named and
/// every pair it lists approved: the reading first, then the same request carrying the
/// yes, which is how an operator gets from one to the other.
pub(super) async fn answered(
    ctx: &Ctx,
    asked: Asked,
) -> Result<Installs, Box<crate::error::Problem>> {
    let reading = plugins(ctx, &asked).await?;
    let approved: Vec<String> = reading
        .install
        .as_ref()
        .map(|install| &install.would)
        .or_else(|| reading.update.as_ref().map(|update| &update.install.would))
        .map(|would| would.asked(&crate::plugin::taking(would)))
        .or_else(|| {
            reading.demand.as_ref().map(|demand| {
                crate::plugin::Recipe::approvals(std::slice::from_ref(&demand.recipe))
                    .into_iter()
                    .map(str::to_owned)
                    .collect()
            })
        })
        .unwrap_or_default();
    let consent = super::Consent {
        agreement: reading.agreement,
        approved,
        declined: Vec::new(),
        inputs: crate::app::plugins::Inputs::default(),
    };
    let yes = match asked {
        Asked::Install {
            source, signers, ..
        } => Asked::Install {
            signers,
            source,
            consent,
        },
        Asked::Remove {
            plugin,
            leaves_volumes,
            ..
        } => Asked::Remove {
            plugin,
            consent,
            leaves_volumes,
        },
        Asked::Update {
            plugin,
            source,
            signers,
            ..
        } => Asked::Update {
            signers,
            plugin,
            source,
            consent,
        },
        Asked::Prove { plugin, .. } => Asked::Prove { plugin, consent },
        Asked::Run { plugin, recipe, .. } => Asked::Run {
            plugin,
            recipe,
            consent,
        },
        listing @ (Asked::Installed | Asked::Recorded) => listing,
    };
    plugins(ctx, &yes).await
}

/// A yes given for a reading that is not the one standing now: an offer of six parts,
/// none of which any reading names.
fn stale() -> super::Consent {
    super::Consent {
        agreement: Some(crate::agreement::parted(&[
            &[""],
            &[""],
            &[""],
            &[""],
            &[""],
            &[""],
        ])),
        approved: Vec::new(),
        declined: Vec::new(),
        inputs: crate::app::plugins::Inputs::default(),
    }
}

/// Installing a source with no signers named.
fn install(source: crate::plugin::Source, consent: super::Consent) -> Asked {
    Asked::Install {
        signers: Vec::new(),
        source,
        consent,
    }
}

/// What installing that source came to.
async fn installing(ctx: &Ctx, at: &Path) -> Result<Installs, Box<crate::error::Problem>> {
    answered(
        ctx,
        install(
            crate::plugin::Source::Path(at.to_path_buf()),
            super::Consent::default(),
        ),
    )
    .await
}

/// Put a settings change on the record under one operation's name, the way a
/// recipe would once recipes are applied.
///
/// Written directly rather than through a verb that makes one, because what is
/// under test is the rollback layer's judgement of such a change and no verb makes
/// one yet. The entry is the same shape an apply writes.
fn journal_a_set(ctx: &Ctx, operation: &str, key: &str, wrote: &str) {
    journal(
        ctx,
        Change {
            at: ctx.stamp(),
            operation: operation.to_owned(),
            target: ".env".to_owned(),
            kind: crate::journal::Kind::Set {
                key: key.to_owned(),
                previous: None,
                current: wrote.to_owned(),
            },
        },
    );
}

/// Put a directory on the record as made under one operation's name, making it.
fn journal_a_made(ctx: &Ctx, operation: &str, path: &Path) {
    assert!(std::fs::create_dir_all(path).is_ok());
    let path = path.display().to_string();
    journal(
        ctx,
        Change {
            at: ctx.stamp(),
            operation: operation.to_owned(),
            target: path.clone(),
            kind: crate::journal::Kind::Made { path },
        },
    );
}

/// Put one change on the record.
fn journal(ctx: &Ctx, change: Change) {
    let recorded = crate::app::targets::layout(ctx)
        .map(|paths| crate::app::recover::journalled(&paths.journal(), &[change]));
    assert!(
        recorded.is_some_and(|written| written.is_ok()),
        "the journal was written"
    );
}

/// What removing that plugin came to.
async fn removing(ctx: &Ctx, plugin: &str) -> Result<Installs, Box<crate::error::Problem>> {
    answered(
        ctx,
        Asked::Remove {
            plugin: plugin.to_owned(),
            consent: super::Consent::default(),
            leaves_volumes: false,
        },
    )
    .await
}

/// What a run's removal said, where it made one.
fn removal(
    outcome: Result<Installs, Box<crate::error::Problem>>,
) -> Option<crate::plugin::Removal> {
    report(outcome).and_then(|one| one.removal).map(|one| *one)
}

/// What the reading came to.
async fn reading(ctx: &Ctx) -> Result<Installs, Box<crate::error::Problem>> {
    plugins(ctx, &Asked::Installed).await
}

/// The report an answer carries, or nothing where it was not one.
fn report(outcome: Result<Installs, Box<crate::error::Problem>>) -> Option<Installs> {
    outcome.ok()
}

/// How many plugins the record holds, as the answer says.
fn counted(outcome: Result<Installs, Box<crate::error::Problem>>) -> Option<usize> {
    report(outcome).map(|one| one.installed.len())
}

/// The code a refusal carries, or nothing where the answer was not one.
fn refusal(outcome: Result<Installs, Box<crate::error::Problem>>) -> String {
    outcome
        .err()
        .map(|problem| problem.code.to_string())
        .unwrap_or_default()
}

/// A refusal's code and what it told the operator it left them with, read off the
/// one problem rather than by asking twice.
fn refused(outcome: Result<Installs, Box<crate::error::Problem>>) -> (String, String) {
    outcome
        .err()
        .map(|problem| (problem.code.to_string(), problem.meaning))
        .unwrap_or_default()
}

/// Every change the record holds, oldest first, as a later run reads them back.
fn journalled(ctx: &Ctx) -> Vec<Change> {
    let at = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name(crate::config::paths::JOURNAL))
        .unwrap_or_default();
    super::super::recover::journal_at(&at)
        .unwrap_or_default()
        .changes()
        .to_vec()
}

/// The paths a run journalled as made, in the order it recorded them.
fn made_paths(ctx: &Ctx) -> Vec<String> {
    journalled(ctx)
        .into_iter()
        .filter(|change| matches!(change.kind, crate::journal::Kind::Made { .. }))
        .map(|change| change.target)
        .collect()
}

/// A runner that stops answering one reading the moment the plugin's container is up:
/// a call carrying `version` and `once_up` is a program that is not there once anything
/// was brought up, `compose` singling out the Compose reading and `version` itself taking
/// the engine's own with it.
///
/// The one lever a test has on the stack's own checks, tied to the install's own call.
fn losing(once_up: &str) -> Arc<Keyed> {
    let failing = format!("version {once_up}");
    Keyed::once(
        "up",
        vec![(
            failing.as_str(),
            Err(lemonfiber_ports::process::Failure::NotFound {
                program: "docker".to_owned(),
            }),
        )],
        Ok(spoke("25.0.5|1.44|1.44")),
    )
}

fn read(at: &Path) -> String {
    std::fs::read_to_string(at).unwrap_or_default()
}

/// The digest [`PROVING`]'s image is pinned to, which is what the stack's document
/// names — a tag is recorded beside it and never resolved.
const PINNED: &str = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945";

/// The digest the next version's image is pinned to.
const REPINNED: &str = "sha256:5f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945";

/// The next version of the plugin [`PROVING`] declares: a new content version, a
/// new image, and the same proof.
fn next() -> String {
    PROVING
        .replace(r#"version     = "1.2.0""#, r#"version     = "1.3.0""#)
        .replace(r#"tag         = "1.11.0""#, r#"tag         = "1.12.0""#)
        .replace(PINNED, REPINNED)
}

/// What updating to that source came to.
async fn updating(ctx: &Ctx, at: &Path) -> Result<Installs, Box<crate::error::Problem>> {
    let plugin = std::fs::read_to_string(at.join("plugin.toml"))
        .ok()
        .and_then(|text| lemonfiber_plugin::Manifest::from_toml(&text).ok())
        .map(|manifest| manifest.plugin.id)
        .unwrap_or_default();
    answered(
        ctx,
        Asked::Update {
            signers: Vec::new(),
            plugin,
            source: crate::plugin::Source::Path(at.to_path_buf()),
            consent: super::Consent::default(),
        },
    )
    .await
}

/// A run's update account, where it made one.
fn update(outcome: Result<Installs, Box<crate::error::Problem>>) -> Option<crate::plugin::Update> {
    report(outcome).and_then(|one| one.update.map(|boxed| *boxed))
}

/// The version the record names for the one plugin it holds.
async fn on(ctx: &Ctx) -> Option<String> {
    report(reading(ctx).await).and_then(|one| one.installed.first().map(|one| one.version.clone()))
}

/// Where the project is kept.
fn project_of(ctx: &Ctx) -> PathBuf {
    stack_of(ctx).join(crate::project::FILE)
}

/// The plugin's entry in the project as it stands, or nothing where it holds none.
fn document(ctx: &Ctx) -> String {
    entry_in(&std::fs::read_to_string(project_of(ctx)).unwrap_or_default())
}

/// The plugin's entry in the project `text`, under the project's own heading.
fn entry_in(text: &str) -> String {
    let sliced = crate::project::document::sliced(text, &["kiosk"]);
    let held = sliced.contains("\n  kiosk:\n");
    if held { sliced } else { String::new() }
}

/// Put back the run stamped `run`, as somebody who was asked nothing of the files it deletes.
async fn undo(
    ctx: &Ctx,
    run: Option<crate::instant::Instant>,
) -> Result<crate::app::putting_back::Reversal, Box<crate::error::Problem>> {
    let unasked = crate::app::putting_back::Agreed::Unasked;
    crate::app::putting_back::undo(ctx, run, &unasked).await
}

mod awaiting;
mod behind;
mod bringing;
mod browsing;
mod building;
mod cataloguing;
mod claiming;
mod crediting;
mod demanding;
mod embedding;
mod fencing;
mod fetching;
mod following;
mod fronting;
mod gating;
mod guarded;
mod healthy;
mod installing;
mod offline;
mod proving;
mod pulling;
mod reaching;
mod recording_only;
mod regenerating;
mod removing;
mod reproving;
mod running;
mod seeding;
mod signing;
mod speaking;
mod standing;
mod staying;
mod updating;
mod writing;

/// A name the catalogue or the bundle vouches for is read with none of the signers the
/// operator named, and an errand keeps the plugin it updates.
#[test]
fn a_named_plugin_is_read_without_the_operators_signers() {
    let named = [crate::plugin::Signer::Pem { pem: String::new() }];
    let install = super::Errand::Install { signers: &named };
    let update = super::Errand::Update {
        plugin: "kiosk",
        signers: &named,
    };

    assert_eq!(
        (install.signers().len(), install.unsigned().signers().len()),
        (1, 0)
    );
    assert!(matches!(
        update.unsigned(),
        super::Errand::Update {
            plugin: "kiosk",
            signers: []
        }
    ));
}
