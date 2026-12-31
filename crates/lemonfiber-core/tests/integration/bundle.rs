//! Gathering a support bundle, driven end to end against a stack that is not there.
//!
//! From here rather than from a `#[cfg(test)]` module for the reason the provider and
//! credential checks are: the collector drives `#[async_trait]` clients built on another,
//! which are compiled twice and whose coverage is counted from the wrong copy when they
//! are exercised in-crate.
//!
//! The machine these run against is deliberately a broken one — no engine, no
//! configuration, a stack that will not read — because that is when a bundle is wanted.
//! A collector that produced nothing without a complete picture would produce nothing
//! exactly when it is needed, so what these prove is that it collects what it can and
//! names what it could not.

use common::stack::project;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::common;
use async_trait::async_trait;
use lemonfiber_core::app::support::{run, Destination};
use lemonfiber_core::app::Ctx;
use lemonfiber_core::app::Gathering;
use lemonfiber_core::archive::{
    Archive, Archiving, Fault as ArchiveFault, Found, Reader, Space, Vault,
};
use lemonfiber_core::backup::{Existing, Item, Manifest as BackupManifest};
use lemonfiber_core::bundle::run::{collect, write, Wanted};
use lemonfiber_core::bundle::{Contents, Filenames, Piece, Taken, Terms, MANIFEST};
use lemonfiber_core::config::paths::Paths;
use lemonfiber_core::config::Settings;
use lemonfiber_core::error::codes::bundle::NOWHERE_TO_KEEP;
use lemonfiber_core::error::codes::bundle::{
    BUNDLE_LEAK, BUNDLE_NO_MARKS, BUNDLE_NO_ROOM, BUNDLE_UNCONFIRMED, BUNDLE_UNWRITTEN,
};
use lemonfiber_core::instant::Instant;
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::stack::Source;
use lemonfiber_fixtures::files::Files;
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::support::Reporting;

mod people;

/// The version this build calls itself, as the command would pass it in.
const LEMONFIBER: &str = "0.7.0-test";

/// A context over a stack that is there, an engine that is or is not, and a configuration
/// file that is or is not.
fn ctx(stack: Source, running: bool, configuration: Option<&'static str>) -> Ctx {
    ctx_at(
        stack,
        running,
        configuration,
        PathBuf::from("/tmp/lemonfiber-bundle-test/.env"),
    )
}

/// The same, keeping its settings file at `env`.
fn ctx_at(stack: Source, running: bool, configuration: Option<&'static str>, env: PathBuf) -> Ctx {
    let dir = env.parent().map(Path::to_path_buf).unwrap_or_default();
    lemonfiber_testing::a_context()
        .runner(Arc::new(lemonfiber_fixtures::ports::Idle))
        .engine(Arc::new(if running {
            // A line with a key riding in a query string, which is the shape the whole
            // free-text rule exists for and the one nobody spots by eye. Said by the
            // service the engine reports, because the collector asks for logs by the
            // services it found and a line from anywhere else is filtered out.
            Reporting::holding(&["sonarr"], Lifecycle::Running, Health::Healthy).saying(
                "sonarr",
                &format!(
                    "GET https://indexer.example.com/api?apikey={}&t=search",
                    key_shaped()
                ),
            )
        } else {
            Reporting::absent()
        }))
        .filesystem(configuration.map_or_else(Files::empty, Files::anywhere))
        .over(stack)
        .settings(Settings {
            env_file: Some(env),
            stack_dir: Some(dir),
            ..Settings::default()
        })
        .build()
        .with_http(Fake::silent())
        .with_random(Arc::new(lemonfiber_fixtures::ports::Chance::cycling()))
}

/// What a bundle from a working-enough machine holds: its own first page, the diagnosis,
/// what the engine is running, what the machine is, and the configuration — with every
/// value not named safe replaced on the way in.
#[tokio::test]
async fn a_bundle_holds_what_could_be_read_and_says_where_it_came_from() {
    let context = ctx(
        Source::External(project()),
        true,
        Some("PUID=1000\nINDEXER_APIKEY=something-nobody-should-see"),
    );
    let contents = collect(&context, LEMONFIBER, &Wanted::default())
        .await
        .unwrap_or_default();
    assert_eq!(
        contents.terms.unreplaced,
        lemonfiber_core::bundle::UNREPLACED
    );

    let names: Vec<&str> = contents
        .pieces
        .iter()
        .map(|piece| piece.name.as_str())
        .collect();
    assert!(names.contains(&"diagnosis.txt"));
    assert!(names.contains(&"services.txt"));
    assert!(names.contains(&"platform.txt"));
    assert!(names.contains(&"configuration.env"));
    // What the engine is running is read too, not merely asked for.
    assert!(contents
        .pieces
        .iter()
        .any(|piece| piece.name == "services.txt" && piece.body.contains("sonarr")));

    // Provenance, so a bundle read next week is not mistaken for this week's. The
    // moment is the clock's own — `Stopped::today()` — rather than any value the
    // bundle invented, which is what makes it provenance rather than decoration.
    assert_eq!(contents.taken.lemonfiber, LEMONFIBER);
    assert_eq!(contents.taken.at, lemonfiber_fixtures::ports::moment(0));
    assert_ne!(contents.taken.stack, "unknown");

    // Redacted on the way in, not on the way out.
    let files = contents.files();
    let configuration = files
        .iter()
        .find(|(name, _)| name == "configuration.env")
        .map(|(_, body)| body.clone())
        .unwrap_or_default();
    assert!(configuration.contains("PUID=1000"));
    assert!(configuration.contains("INDEXER_APIKEY=<redacted:"));
    assert!(!configuration.contains("something-nobody-should-see"));

    // The bundle's own first page comes first, and names what it holds.
    assert_eq!(files.first().map(|(name, _)| name.as_str()), Some(MANIFEST));
    assert!(files
        .first()
        .is_some_and(|(_, body)| body.contains("configuration.env") && body.contains(LEMONFIBER)));
}

/// A settings file for the named case, with `register` kept beside it as the record of
/// what is installed.
fn beside(name: &str, register: &str) -> lemonfiber_fixtures::scratch::Scratch {
    let dir = lemonfiber_fixtures::scratch::Scratch::new(&format!("bundle-{name}"));
    assert!(std::fs::write(dir.join("plugins.json"), register).is_ok());
    dir.within(".env")
}

/// A register holding one plugin of `service`, filling `provides`.
fn filling(service: &str, provides: &str) -> String {
    serde_json::json!({ "installed": [{
        "plugin": service, "version": "1.0.0", "provides": [provides],
        "services": [{
            "service": service, "image": "docker.io/example/image",
            "digest": "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945",
            "tag": "1.0.0", "config_path": "/config", "takes_data": false,
        }],
    }] })
    .to_string()
}

#[tokio::test]
async fn a_bundle_names_each_installed_plugin_and_withholds_its_own_configuration() {
    let register = r#"{"installed": [{
        "plugin": "komga",
        "version": "1.2.0",
        "from": "https://github.com/example/plugin-komga",
        "services": [{
            "service": "komga",
            "image": "docker.io/gotson/komga",
            "digest": "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945",
            "tag": "1.11.0",
            "config_path": "/config",
            "takes_data": true
        }]
    }]}"#;
    let env = beside("plugins", register);
    let context = ctx_at(
        Source::External(project()),
        true,
        Some("PUID=1000\nPLUGIN_KOMGA_KOMGA_API_KEY=held-by-the-plugin"),
        env.to_path_buf(),
    );

    let files = collect(&context, LEMONFIBER, &Wanted::default())
        .await
        .unwrap_or_default()
        .files();
    let body = |named: &str| {
        files
            .iter()
            .find(|(name, _)| name == named)
            .map(|(_, body)| body.clone())
            .unwrap_or_default()
    };

    let plugins = body("plugins.txt");
    assert!(
        plugins.contains("komga 1.2.0, from https://github.com/example/plugin-komga, not reviewed"),
        "{plugins}"
    );
    assert!(
        plugins.contains("its own configuration was not collected"),
        "{plugins}"
    );
    let configuration = body("configuration.env");
    assert!(configuration.contains("PUID=1000"), "{configuration}");
    assert!(!configuration.contains("PLUGIN_KOMGA"), "{configuration}");
}

#[tokio::test]
async fn a_bundle_whose_plugin_record_will_not_read_says_so() {
    let env = beside("plugins-unread", "{ not json");
    let context = ctx_at(Source::External(project()), true, None, env.to_path_buf());

    let contents = collect(&context, LEMONFIBER, &Wanted::default())
        .await
        .unwrap_or_default();

    assert!(contents
        .pieces
        .iter()
        .all(|piece| piece.name != "plugins.txt"));
    assert!(
        contents
            .missing
            .iter()
            .any(|gap| gap.contains("the record of installed plugins could not be read")),
        "{:?}",
        contents.missing
    );
}

/// The logs go in bounded and stated, and a key riding in one of them does not.
///
/// A log line is where the credential nobody spotted actually lives — inside a query
/// string, in text with no field name in front of it for an allow-list to recognise — so
/// this is the piece the free-text rule exists for.
#[tokio::test]
async fn a_bundle_holds_the_recent_logs_with_the_keys_in_them_replaced() {
    let env = beside("curating", &filling("sonarr", "library.curate@1"));
    let context = ctx_at(Source::External(project()), true, None, env.to_path_buf());
    let wanted = Wanted {
        lines: 5,
        ..Wanted::default()
    };
    let contents = collect(&context, LEMONFIBER, &wanted)
        .await
        .unwrap_or_default();

    let logs = contents
        .pieces
        .iter()
        .find(|piece| piece.name == "logs.txt")
        .map(|piece| piece.body.clone())
        .unwrap_or_default();
    assert!(
        logs.contains("https://indexer.example.com/api?"),
        "the address went with the key riding in its query"
    );
    assert!(
        !logs.contains(&key_shaped()),
        "the key rode out in the bundle"
    );

    // Stated, because an extract that does not say what it is an extract of reads as the
    // whole story — and the window is the operator's, not a fixed one.
    assert!(contents
        .manifest()
        .contains("the last 5 lines of each service"));
}

/// A window past the ceiling is held to it, and the bundle says the window it holds.
///
/// A bundle keeps every line it reads until it is written, so the number a caller
/// writes is that much memory; asking for four billion lines is asking for the most
/// any reader here keeps.
#[tokio::test]
async fn a_window_past_the_ceiling_is_held_to_it_and_says_so() {
    let context = ctx(Source::External(project()), true, None);
    let wanted = Wanted {
        lines: u32::MAX,
        ..Wanted::default()
    };
    let contents = collect(&context, LEMONFIBER, &wanted)
        .await
        .unwrap_or_default();
    let said = format!(
        "the last {} lines of each service",
        lemonfiber_core::ports::docker::LogQuery::AT_MOST
    );
    assert!(
        contents.manifest().contains(&said),
        "{}",
        contents.manifest()
    );
}

/// A value shaped the way a generated key is, built from character ranges rather than
/// written for the reason every credential-shaped fixture here is built.
fn key_shaped() -> String {
    ('a'..='j').chain('0'..='9').cycle().take(32).collect()
}

/// The case a bundle exists for: a machine where nothing answers. What can be read is
/// collected, and what cannot is named — because a gap nobody mentions reads as an
/// absence of trouble.
#[tokio::test]
async fn a_bundle_from_a_broken_machine_names_what_it_could_not_read() {
    let context = ctx(Source::External(Path::new("/no/such/stack")), false, None);
    let contents = collect(&context, LEMONFIBER, &Wanted::default())
        .await
        .unwrap_or_default();

    assert!(contents
        .missing
        .iter()
        .any(|gap| gap.contains("stack description")));
    assert!(contents
        .missing
        .iter()
        .any(|gap| gap.contains("container engine")));
    assert!(contents
        .missing
        .iter()
        .any(|gap| gap.contains("configuration")));
    assert_eq!(contents.taken.stack, "unknown");

    // Still a bundle: what is local knowledge is still known.
    assert!(contents
        .pieces
        .iter()
        .any(|piece| piece.name == "platform.txt"));
    // And its first page says what is not in it.
    let manifest = contents.manifest();
    assert!(manifest.contains("Could not be read:"));
}

/// A stand-in anyone could reproduce is a way back to the value it stands for, and a
/// bundle is a thing people post in public — so a machine that cannot provide the
/// randomness gets no bundle rather than a guessable one.
#[tokio::test]
async fn no_randomness_means_no_bundle_at_all() {
    let context = ctx(Source::External(project()), true, None)
        .with_random(Arc::new(lemonfiber_fixtures::ports::Chance::exactly(None)));
    assert!(collect(&context, LEMONFIBER, &Wanted::default())
        .await
        .is_none());
}

/// An archive that records what it was asked to write, and can be told to have no room or
/// to fail outright.
struct Recorder {
    available: u64,
    fails: bool,
    /// Whether the room can be read at all. A machine that will not say how much is free
    /// is not a machine to refuse a bundle over — the bundle is the thing that explains it.
    measurable: bool,
    written: Mutex<Vec<Wrote>>,
}

/// One call to the writer, kept so a test can say what was asked for.
type Wrote = (PathBuf, Vec<(String, String)>);

impl Recorder {
    fn new(available: u64, fails: bool) -> Self {
        Self {
            available,
            fails,
            measurable: true,
            written: Mutex::new(Vec::new()),
        }
    }

    /// A recorder that cannot say how much room there is.
    fn unmeasurable() -> Self {
        Self {
            measurable: false,
            ..Self::new(0, false)
        }
    }

    fn wrote(&self) -> usize {
        self.written.lock().map_or(0, |written| written.len())
    }
}

#[async_trait]
impl Archive for Recorder {
    async fn space(&self, _dir: &Path, _items: &[Item]) -> Result<Space, ArchiveFault> {
        if self.measurable {
            return Ok(Space {
                needed: 0,
                available: self.available,
            });
        }
        Err(ArchiveFault::new("the volume would not say"))
    }
    async fn found(&self, _items: &[Item]) -> Result<Vec<Found>, ArchiveFault> {
        Err(ArchiveFault::new("a bundle copies no directory"))
    }
    async fn write(
        &self,
        _dest: &Path,
        _manifest: &BackupManifest,
        _items: &[Item],
        _meter: std::sync::Arc<dyn lemonfiber_core::copying::Meter>,
    ) -> Result<(), ArchiveFault> {
        Err(ArchiveFault::new("unused"))
    }
    async fn write_files(
        &self,
        dest: &Path,
        files: &[(String, String)],
    ) -> Result<(), ArchiveFault> {
        if self.fails {
            return Err(ArchiveFault::new("the disk said no"));
        }
        if let Ok(mut written) = self.written.lock() {
            written.push((dest.to_path_buf(), files.to_vec()));
        }
        Ok(())
    }
    async fn existing(&self, _dir: &Path) -> Result<Vec<Existing>, ArchiveFault> {
        Ok(Vec::new())
    }
    async fn remove(&self, _dir: &Path, _name: &str) -> Result<(), ArchiveFault> {
        Ok(())
    }
}

/// The other half of the port, so one fake is the one adapter a run holds.
///
/// A bundle never reads an archive back. Both halves are here because a run is given
/// one thing that does both, and a second fake for the half a bundle does not use
/// would be a second stand-in that could answer differently from this one.
#[async_trait]
impl Reader for Recorder {
    async fn read_manifest(&self, _src: &Path) -> Result<BackupManifest, ArchiveFault> {
        Err(ArchiveFault::new("a bundle never reads an archive back"))
    }
    async fn extract(
        &self,
        _src: &Path,
        _targets: &[(String, PathBuf)],
        _meter: std::sync::Arc<dyn lemonfiber_core::copying::Meter>,
    ) -> Result<(), ArchiveFault> {
        Err(ArchiveFault::new("a bundle never reads an archive back"))
    }
}

/// Contents holding exactly what they are given.
fn holding(name: &str, body: String) -> Contents {
    Contents {
        pieces: vec![Piece {
            name: name.to_owned(),
            body,
        }],
        missing: Vec::new(),
        taken: Taken {
            lemonfiber: LEMONFIBER.to_owned(),
            stack: "1.0.0".to_owned(),
            at: Instant::from_seconds(1_786_968_000),
        },
        terms: Terms::default(),
    }
}

/// Somewhere to write that nothing will actually be written to — the archive is a fake,
/// and what is being proved is what it was asked for.
fn dest() -> PathBuf {
    PathBuf::from("/tmp/lemonfiber-bundle-test/support.tar.gz")
}

/// A bundle that holds nothing alarming is written, and what comes back is what the
/// operator needs before they attach it to anything: where it is, how big, and what is in
/// it — in that order, because the last is the one they should read first.
#[tokio::test]
async fn a_clean_bundle_is_written_and_says_what_it_holds() {
    let archive = Recorder::new(u64::MAX / 2, false);
    let contents = holding("configuration.env", "PUID=1000".to_owned());
    let written = write(&archive, &contents, &dest()).await;

    assert!(written.is_ok());
    assert_eq!(archive.wrote(), 1);
    let holds = written.map(|written| written.holds).unwrap_or_default();
    assert_eq!(holds.first().map(String::as_str), Some(MANIFEST));
    assert!(holds.iter().any(|name| name == "configuration.env"));
}

/// The one failure this whole feature exists to prevent. Nothing is written, and the file
/// that produced it is named, because an operator cannot fix what nobody points at.
#[tokio::test]
async fn a_bundle_that_would_leak_is_not_written_at_all() {
    let archive = Recorder::new(u64::MAX / 2, false);
    let contents = holding(
        "sonarr/config.xml",
        format!("<ApiKey>{}</ApiKey>", key_shaped()),
    );
    let refused = write(&archive, &contents, &dest()).await;

    assert_eq!(archive.wrote(), 0, "nothing may be written after a hit");
    assert!(refused.is_err_and(|problem| problem.code == BUNDLE_LEAK
        && problem
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("sonarr/config.xml"))));
}

/// A machine an operator is already asking for help about is not helped by having its disk
/// filled, so the room is read before anything is written rather than partway through.
#[tokio::test]
async fn a_bundle_with_nowhere_to_fit_is_refused_before_it_is_written() {
    let archive = Recorder::new(1024, false);
    let contents = holding("configuration.env", "PUID=1000".to_owned());
    let refused = write(&archive, &contents, &dest()).await;

    assert_eq!(archive.wrote(), 0);
    assert!(refused.is_err_and(|problem| problem.code == BUNDLE_NO_ROOM));
}

/// A bundle is written whole or not at all, so a write that fails leaves nothing to
/// mistake for one — and says where it was trying to write.
#[tokio::test]
async fn a_bundle_that_cannot_be_written_says_so_and_says_where() {
    let archive = Recorder::new(u64::MAX / 2, true);
    let contents = holding("configuration.env", "PUID=1000".to_owned());
    let refused = write(&archive, &contents, &dest()).await;

    assert!(
        refused.is_err_and(|problem| problem.code == BUNDLE_UNWRITTEN
            && problem
                .detail
                .as_deref()
                .is_some_and(|detail| detail.contains("support.tar.gz")))
    );
}

/// A machine that will not say how much room it has is not one to refuse a bundle over.
/// The bundle is the thing that would explain why it will not say.
#[tokio::test]
async fn a_bundle_is_still_written_where_the_room_cannot_be_read() {
    let archive = Recorder::unmeasurable();
    let contents = holding("configuration.env", "PUID=1000".to_owned());

    assert!(write(&archive, &contents, &dest()).await.is_ok());
    assert_eq!(archive.wrote(), 1);
}

// ── What a support request comes to ───────────────────────────────────────────

/// Where a run that keeps its own files keeps them.
const KEPT_UNDER: &str = "/tmp/lemonfiber-support-test";

/// A machine with nothing working, which is when a bundle is wanted, keeping its own
/// files where a test can name them.
fn asking(vault: &Arc<Recorder>) -> Ctx {
    ctx(Source::External(project()), false, None).with_archives(Archiving {
        paths: Paths::at(Path::new(KEPT_UNDER), Path::new(KEPT_UNDER)),
        vault: Arc::clone(vault) as Arc<dyn Vault>,
    })
}

/// What a caller who asked for nothing in particular gets.
fn plainly() -> Wanted {
    Wanted::default()
}

#[tokio::test]
async fn a_bare_run_says_what_a_bundle_would_hold_and_writes_nothing() {
    // The decision to make a file worth attaching to a public thread is taken after
    // seeing what goes in it, so a run that has not been told to write does not.
    let vault = Arc::new(Recorder::new(1 << 30, false));
    let said = run(&asking(&vault), &plainly(), false, &Destination::Kept).await;
    let holds = said.map(|bundle| (bundle.path, bundle.bytes > 0, bundle.contents.pieces.len()));
    assert!(
        matches!(&holds, Ok((None, true, pieces)) if *pieces > 0),
        "{holds:?}"
    );
    assert_eq!(vault.wrote(), 0, "nothing was written");
}

#[tokio::test]
async fn a_bundle_asked_for_without_a_path_goes_where_lemonfiber_keeps_its_own_files() {
    // The one web-specific question a bundle has, answered by the server rather than
    // by whoever asked: a browser has no path on this host it could name.
    let vault = Arc::new(Recorder::new(1 << 30, false));
    let said = run(&asking(&vault), &plainly(), true, &Destination::Kept).await;
    let at = said.ok().and_then(|bundle| bundle.path).unwrap_or_default();
    assert!(at.starts_with(format!("{KEPT_UNDER}/support")), "{at:?}");
    assert!(
        at.to_string_lossy().ends_with(".tar.gz"),
        "named for the moment it was taken: {at:?}"
    );
    assert_eq!(vault.wrote(), 1);
}

#[tokio::test]
async fn a_bundle_asked_for_at_a_path_goes_to_that_path() {
    let vault = Arc::new(Recorder::new(1 << 30, false));
    let named = PathBuf::from("/tmp/lemonfiber-support-test/asked-for.tar.gz");
    let said = run(
        &asking(&vault),
        &plainly(),
        true,
        &Destination::At(named.clone()),
    )
    .await;
    assert_eq!(said.ok().and_then(|bundle| bundle.path), Some(named));
}

#[tokio::test]
async fn a_bundle_asked_for_beside_the_operator_is_named_for_the_moment_it_was_taken() {
    let vault = Arc::new(Recorder::new(1 << 30, false));
    let said = run(&asking(&vault), &plainly(), true, &Destination::Beside).await;
    let at = said.ok().and_then(|bundle| bundle.path).unwrap_or_default();
    let name = at.to_string_lossy().into_owned();
    assert_eq!(at.parent(), Some(Path::new("")), "beside them: {at:?}");
    assert!(name.starts_with("lemonfiber-support-"), "{name}");
}

#[tokio::test]
async fn a_run_that_cannot_write_an_archive_at_all_refuses_before_it_gathers_a_file() {
    let ctx = ctx(Source::External(project()), false, None);
    let refusal = run(&ctx, &plainly(), true, &Destination::Beside)
        .await
        .err()
        .map(|problem| problem.code);
    assert_eq!(refusal, Some(NOWHERE_TO_KEEP));
}

#[tokio::test]
async fn a_setting_named_to_be_shown_as_it_is_takes_saying_twice() {
    // A flag that publishes a credential is not one to honour because it turned up
    // in a request somebody copied.
    let vault = Arc::new(Recorder::new(1 << 30, false));
    let asked = Wanted::asked(
        10,
        Filenames::Replaced,
        vec!["INDEXER_KEY".to_owned()],
        false,
    );
    let refusal = run(&asking(&vault), &asked, true, &Destination::Kept)
        .await
        .err()
        .map(|problem| problem.code);
    assert_eq!(refusal, Some(BUNDLE_UNCONFIRMED));
    assert_eq!(vault.wrote(), 0, "nothing was written");
}

#[tokio::test]
async fn a_machine_that_will_not_supply_randomness_gets_no_bundle_at_all() {
    // Every replaced value carries a stand-in derived from randomness, and one
    // anybody can reproduce is a way back to the value it stands for.
    let vault = Arc::new(Recorder::new(1 << 30, false));
    let ctx =
        asking(&vault).with_random(Arc::new(lemonfiber_fixtures::ports::Chance::exactly(None)));
    let refusal = run(&ctx, &plainly(), false, &Destination::Kept)
        .await
        .err()
        .map(|problem| problem.code);
    assert_eq!(refusal, Some(BUNDLE_NO_MARKS));
}

#[tokio::test]
async fn a_dispatched_support_request_serialises_under_its_own_kind() {
    let vault = Arc::new(Recorder::new(1 << 30, false));
    let json = lemonfiber_core::app::dispatch(
        lemonfiber_core::app::Command::Support(Gathering {
            write: false,
            wanted: plainly(),
            dest: Destination::Kept,
        }),
        &asking(&vault),
    )
    .await
    .ok()
    .map(|outcome| outcome.envelope().to_json().unwrap_or_default())
    .unwrap_or_default();
    assert!(json.contains(r#""kind":"bundle""#), "{json}");
    assert!(
        json.contains(r#""path":null"#),
        "nothing was written: {json}"
    );
}
