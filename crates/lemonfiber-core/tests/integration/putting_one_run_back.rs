//! Putting back one run of changes an operator picked out of the history.
//!
//! `doctor --undo` reverses the last repair and nothing else, and `rewind` unwinds the
//! whole journal. Between them sat the thing an operator actually asks for: *that* seed,
//! *that* reconfigure, the one they can see in `lemonfiber history` and now regret. This
//! drives naming a run by the stamp the history shows and getting exactly it back.
//!
//! From here rather than a `#[cfg(test)]` module for the reason the other app-layer paths
//! are: the crate is compiled twice, and a path exercised only in-crate has its coverage
//! counted from the copy that never ran.

use common::stack::project;
use std::path::Path;
use std::sync::Arc;

use crate::common;
use lemonfiber_core::app::{dispatch, Command, Ctx, Outcome};
use lemonfiber_core::config::paths::Paths;
use lemonfiber_core::config::Settings;
use lemonfiber_core::instant::Instant;
use lemonfiber_core::journal::{Change, Kind};
use lemonfiber_core::repair::run::{Left, Reversal};
use lemonfiber_fixtures::files::Files;
use lemonfiber_fixtures::http::Fake;
use lemonfiber_testing::curators::{curating, taken, TELEVISION};

/// The operation a first-run wizard records its work under.
const SEED: &str = "seed";

fn scratch(name: &str) -> lemonfiber_fixtures::scratch::Scratch {
    lemonfiber_fixtures::scratch::Scratch::unmade(name)
}

fn paths(root: &Path) -> Paths {
    Paths::rooted(&root.join("config"), &root.join("data"))
}

/// The curator taking a field of one of its download clients written back.
fn answering() -> Arc<Fake> {
    Fake::by_path(vec![(curating(TELEVISION, "set_client_field"), taken())])
}

/// A context whose curator, moved into its plugin, is asked through the adapter in front
/// of it and answers, so a change inside it can go back.
fn reaching(root: &Path) -> Ctx {
    let ctx = TELEVISION.asking(
        lemonfiber_testing::a_live_context()
            .filesystem(Files::empty())
            .settings(Settings {
                env_file: Some(paths(root).env_file()),
                stack_dir: Some(project().to_path_buf()),
                ..Settings::default()
            })
            .build()
            .with_http(answering()),
    );
    TELEVISION.recorded(&ctx);
    ctx
}

fn ctx(root: &Path) -> Ctx {
    lemonfiber_testing::a_live_context()
        .filesystem(Files::empty())
        .settings(Settings {
            env_file: Some(paths(root).env_file()),
            stack_dir: Some(project().to_path_buf()),
            ..Settings::default()
        })
        .build()
        .with_http(Fake::silent())
}

/// A setting one run of an operation wrote into lemonfiber's own environment file.
fn set(at: Instant, operation: &str, key: &str, previous: Option<&str>, current: &str) -> Change {
    Change {
        at,
        operation: operation.to_owned(),
        target: ".env".to_owned(),
        kind: Kind::Set {
            key: key.to_owned(),
            previous: previous.map(str::to_owned),
            current: current.to_owned(),
        },
    }
}

fn journalled(root: &Path, changes: &[Change]) {
    let path = paths(root).journal();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let lines: Vec<String> = changes
        .iter()
        .map(|change| serde_json::to_string(change).unwrap_or_default())
        .collect();
    let _ = std::fs::write(path, lines.join("\n"));
}

fn env_holds(root: &Path, lines: &str) {
    let path = paths(root).env_file();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, lines);
}

fn reading(root: &Path) -> String {
    std::fs::read_to_string(paths(root).env_file()).unwrap_or_default()
}

/// Ask for a run back, answering with what the reversal came to.
async fn put_back(root: &Path, at: Instant) -> Reversal {
    dispatch(Command::Undo { run: Some(at) }, &ctx(root))
        .await
        .ok()
        .and_then(|outcome| match outcome {
            Outcome::Undo(reversal) => Some(reversal),
            _ => None,
        })
        .unwrap_or_default()
}

/// Ask for a run back that cannot be, answering with the refusal as it reads.
async fn refusal(root: &Path, at: Instant) -> String {
    dispatch(Command::Undo { run: Some(at) }, &ctx(root))
        .await
        .err()
        .map(|problem| format!("{problem:?}"))
        .unwrap_or_default()
}

/// The whole of one run goes back, and a run stamped differently is left alone.
#[tokio::test]
async fn one_run_goes_back_as_a_unit_and_the_others_stand() {
    let root = scratch("as-a-unit");
    env_holds(&root, "ONE=new\nTWO=new\nLATER=kept\n");
    journalled(
        &root,
        &[
            set(Instant::from_seconds(1000), SEED, "ONE", Some("old"), "new"),
            set(Instant::from_seconds(1000), SEED, "TWO", None, "new"),
            set(
                Instant::from_seconds(2000),
                "reconfigure",
                "LATER",
                Some("was"),
                "kept",
            ),
        ],
    );

    let reversal = put_back(&root, Instant::from_seconds(1000)).await;
    assert_eq!(reversal.reversed.len(), 2, "{reversal:?}");
    assert!(reversal.left.is_empty(), "{reversal:?}");

    let env = reading(&root);
    assert!(env.contains("ONE=old"), "the value went back: {env}");
    assert!(
        !env.contains("TWO="),
        "a setting with nothing before is removed: {env}"
    );
    assert!(
        env.contains("LATER=kept"),
        "another run is untouched: {env}"
    );
}

/// A credential an earlier release journalled as a setting is not written back into the
/// environment file: the journal holds its fingerprints alone, so the reversal leaves it
/// and names it as one to replace at the terminal, never its value.
#[tokio::test]
async fn a_reversal_names_a_credential_to_replace_without_reporting_its_value() {
    let root = scratch("withheld");
    env_holds(&root, "DOWNLOAD_TORRENT_PASSWORD=after\n");
    journalled(
        &root,
        &[set(
            Instant::from_seconds(1000),
            SEED,
            "DOWNLOAD_TORRENT_PASSWORD",
            Some("before"),
            "after",
        )],
    );

    let reversal = put_back(&root, Instant::from_seconds(1000)).await;
    let said = format!("{reversal:?}");
    let env = reading(&root);

    assert!(
        !env.contains("before"),
        "the earlier value is not written back"
    );
    assert!(
        said.contains("DOWNLOAD_TORRENT_PASSWORD") && said.contains("replaced at the terminal"),
        "the credential is named as one to replace: {said}"
    );
    assert!(
        !said.contains("before") && !said.contains("after"),
        "a value the reversal handled is on the report: {said}"
    );
}

/// A rehearsal names the run it would put back, and the file it would have rewritten is
/// the file it was.
#[tokio::test]
async fn a_rehearsed_reversal_names_what_would_go_back_and_touches_nothing() {
    let root = scratch("rehearsed-run");
    env_holds(&root, "ONE=new\n");
    journalled(
        &root,
        &[set(
            Instant::from_seconds(1000),
            SEED,
            "ONE",
            Some("old"),
            "new",
        )],
    );
    let recorded = std::fs::read_to_string(paths(&root).journal()).unwrap_or_default();

    let reversal = dispatch(
        Command::Undo {
            run: Some(Instant::from_seconds(1000)),
        },
        &ctx(&root).rehearsing(),
    )
    .await
    .ok()
    .and_then(|outcome| match outcome {
        Outcome::Undo(reversal) => Some(reversal),
        _ => None,
    })
    .unwrap_or_default();

    assert!(reversal.rehearsed, "{reversal:?}");
    assert_eq!(
        reversal.reversed.len(),
        1,
        "a rehearsal that named nothing said nothing: {reversal:?}"
    );
    assert!(
        reading(&root).contains("ONE=new"),
        "a rehearsal put the value back: {}",
        reading(&root)
    );
    assert_eq!(
        std::fs::read_to_string(paths(&root).journal()).unwrap_or_default(),
        recorded,
        "a rehearsal recorded a reversal it did not make"
    );
}

/// A stamp naming no run is refused, and says so rather than reporting nothing done.
#[tokio::test]
async fn a_stamp_naming_no_run_is_refused_explicitly() {
    let root = scratch("no-run");
    env_holds(&root, "ONE=new\n");
    journalled(
        &root,
        &[set(
            Instant::from_seconds(1000),
            SEED,
            "ONE",
            Some("old"),
            "new",
        )],
    );

    let said = refusal(&root, Instant::from_seconds(9999)).await;
    assert!(
        said.contains("9999"),
        "the refusal names the target: {said}"
    );
}

/// Putting a run back is itself journalled, so it can be put back in turn.
#[tokio::test]
async fn a_reversal_is_journalled_and_can_itself_be_put_back() {
    let root = scratch("rollable");
    env_holds(&root, "ONE=new\n");
    journalled(
        &root,
        &[set(
            Instant::from_seconds(1000),
            SEED,
            "ONE",
            Some("old"),
            "new",
        )],
    );

    let reversal = put_back(&root, Instant::from_seconds(1000)).await;
    assert_eq!(reversal.reversed.len(), 1, "{reversal:?}");
    assert!(reading(&root).contains("ONE=old"));

    let journal = std::fs::read_to_string(paths(&root).journal()).unwrap_or_default();
    assert!(
        journal.contains("\"operation\":\"undo\""),
        "the reversal records itself: {journal}"
    );
}

/// A change somebody has edited since takes the whole run out of reach, and says why.
///
/// The judgement runs over every change before anything is touched: a reversal that
/// carried out three of five and then met one it could not is a machine in a state
/// nobody has been told about.
#[tokio::test]
async fn a_run_holding_an_edited_setting_is_not_offered() {
    let root = scratch("drifted");
    env_holds(&root, "ONE=new\nTWO=mine\n");
    journalled(
        &root,
        &[
            set(Instant::from_seconds(1000), SEED, "ONE", Some("old"), "new"),
            set(Instant::from_seconds(1000), SEED, "TWO", Some("was"), "new"),
        ],
    );

    let said = refusal(&root, Instant::from_seconds(1000)).await;
    assert!(said.contains("TWO"), "the refusal names the change: {said}");
    assert!(
        said.contains("discard"),
        "and says the edit would be discarded: {said}"
    );
    assert!(
        reading(&root).contains("ONE=new"),
        "and nothing was put back"
    );
}

/// A stamp two runs share is refused rather than guessed at.
#[tokio::test]
async fn a_stamp_naming_two_runs_is_refused() {
    let root = scratch("ambiguous");
    env_holds(&root, "ONE=new\nTWO=new\n");
    journalled(
        &root,
        &[
            set(Instant::from_seconds(1000), SEED, "ONE", Some("old"), "new"),
            set(
                Instant::from_seconds(1000),
                "reconfigure",
                "TWO",
                Some("old"),
                "new",
            ),
        ],
    );

    let said = refusal(&root, Instant::from_seconds(1000)).await;
    assert!(said.contains("reconfigure"), "{said}");
    assert!(said.contains("seed"), "{said}");
    assert!(reading(&root).contains("ONE=new"), "nothing was put back");
}

/// A change only a service can undo, where that service will not answer, is reported —
/// alongside everything that did go back, rather than instead of it.
#[tokio::test]
async fn what_a_reversal_could_not_reach_is_reported_beside_what_it_did() {
    let root = scratch("partial");
    env_holds(&root, "ONE=new\n");
    journalled(
        &root,
        &[
            set(Instant::from_seconds(1000), SEED, "ONE", Some("old"), "new"),
            Change {
                at: Instant::from_seconds(1000),
                operation: SEED.to_owned(),
                target: "sonarr".to_owned(),
                kind: Kind::Configured {
                    resource: "downloadclient".to_owned(),
                    id: "7".to_owned(),
                    field: "tvCategory".to_owned(),
                    previous: Some("mine".to_owned()),
                    current: "tv-sonarr".to_owned(),
                },
            },
        ],
    );

    let reversal = put_back(&root, Instant::from_seconds(1000)).await;
    assert_eq!(
        reversal.reversed.len(),
        1,
        "the setting went back: {reversal:?}"
    );
    assert_eq!(
        reversal.left.len(),
        1,
        "the service change did not: {reversal:?}"
    );
    // Compared whole rather than probed field by field: what the report says is the
    // sentence an operator reads, and "contains the word answer" would pass on a
    // report that had lost the target it is about.
    assert_eq!(
        reversal.left,
        vec![Left {
            target: "downloadclient in sonarr".to_owned(),
            because: "the service that made it did not answer".to_owned(),
        }]
    );
    assert!(
        reading(&root).contains("ONE=old"),
        "and the host half is done"
    );
}

/// A run that cannot say where lemonfiber keeps its record is refused, not guessed at.
#[tokio::test]
async fn a_machine_that_cannot_say_where_its_record_is_refuses() {
    let nowhere = lemonfiber_testing::a_live_context()
        .filesystem(Files::empty())
        .build()
        .with_http(Fake::silent());

    let said = dispatch(
        Command::Undo {
            run: Some(Instant::from_seconds(1000)),
        },
        &nowhere,
    )
    .await
    .err()
    .map(|problem| format!("{problem:?}"))
    .unwrap_or_default();

    assert!(said.contains("nowhere"), "{said}");
    assert!(
        said.contains("Nothing was put back"),
        "and says so plainly: {said}"
    );
}

/// A field inside a service goes back through that service, and the record of the
/// reversal says so — which is what lets the reversal itself be put back in turn.
#[tokio::test]
async fn a_field_inside_a_service_goes_back_and_the_record_says_so() {
    let root = scratch("reaching");
    env_holds(&root, "ONE=new\n");
    journalled(
        &root,
        &[
            set(Instant::from_seconds(1000), SEED, "ONE", Some("old"), "new"),
            Change {
                at: Instant::from_seconds(1000),
                operation: SEED.to_owned(),
                target: "sonarr".to_owned(),
                kind: Kind::Configured {
                    resource: "downloadclient".to_owned(),
                    id: "7".to_owned(),
                    field: "tvCategory".to_owned(),
                    previous: Some("mine".to_owned()),
                    current: "tv-sonarr".to_owned(),
                },
            },
        ],
    );

    let reversal = dispatch(
        Command::Undo {
            run: Some(Instant::from_seconds(1000)),
        },
        &reaching(&root),
    )
    .await
    .ok()
    .and_then(|outcome| match outcome {
        Outcome::Undo(reversal) => Some(reversal),
        _ => None,
    })
    .unwrap_or_default();

    assert_eq!(reversal.reversed.len(), 2, "both went back: {reversal:?}");
    assert!(reversal.left.is_empty(), "{reversal:?}");

    let journal = std::fs::read_to_string(paths(&root).journal()).unwrap_or_default();
    assert!(
        journal.contains("\"action\":\"configured\"") && journal.contains("\"operation\":\"undo\""),
        "the service-side reversal is recorded with its values the other way round: {journal}"
    );
}

/// A directory the run made comes off with it, and the record of the reversal does not
/// claim the directory was made again.
///
/// The journal can spell the inverse of a setting and of a field inside a service, and
/// of nothing else. A path that was removed has no inverse — writing one would put a
/// line in the record that replaying would not reproduce — so the reversal records the
/// settings it put back and stays silent about the directory it took away.
#[tokio::test]
async fn a_path_the_run_made_comes_off_and_is_not_recorded_as_made_again() {
    let root = scratch("made");
    env_holds(&root, "ONE=new\n");
    let made = paths(&root).data_dir().join("made-by-the-run");
    let _ = std::fs::create_dir_all(&made);

    journalled(
        &root,
        &[
            set(Instant::from_seconds(1000), SEED, "ONE", Some("old"), "new"),
            Change {
                at: Instant::from_seconds(1000),
                operation: SEED.to_owned(),
                target: made.to_string_lossy().into_owned(),
                kind: Kind::Made {
                    path: made.to_string_lossy().into_owned(),
                },
            },
        ],
    );

    let reversal = put_back(&root, Instant::from_seconds(1000)).await;

    assert_eq!(reversal.reversed.len(), 2, "both went back: {reversal:?}");
    assert!(!made.exists(), "the directory came off");

    // The original entries stay as they are; what is read here is only what the
    // reversal wrote about itself.
    let journal = std::fs::read_to_string(paths(&root).journal()).unwrap_or_default();
    let wrote: Vec<&str> = journal
        .lines()
        .filter(|line| line.contains("\"operation\":\"undo\""))
        .collect();

    assert_eq!(wrote.len(), 1, "one entry, for the setting: {journal}");
    assert!(
        wrote
            .first()
            .is_some_and(|line| line.contains("\"action\":\"set\"")),
        "and it is the setting rather than the directory: {wrote:?}"
    );
}

/// A machine whose stack cannot be read refuses, rather than putting back the half of a
/// run that needs no stack.
///
/// Which services exist is what says where a change that lives inside one goes back
/// through, so a reversal that could not read the stack does not know whether the run it
/// was handed needs a service at all. It stops before touching anything, which is the
/// same rule the judgement above it keeps.
#[tokio::test]
async fn a_stack_that_cannot_be_read_stops_the_reversal() {
    let root = scratch("no-stack");
    env_holds(&root, "ONE=new\n");
    journalled(
        &root,
        &[set(
            Instant::from_seconds(1000),
            SEED,
            "ONE",
            Some("old"),
            "new",
        )],
    );

    let nowhere = lemonfiber_testing::a_live_context()
        .filesystem(Files::empty())
        .over(lemonfiber_testing::nowhere())
        .settings(Settings {
            env_file: Some(paths(&root).env_file()),
            stack_dir: Some(project().to_path_buf()),
            ..Settings::default()
        })
        .build()
        .with_http(Fake::silent());

    let refused = dispatch(
        Command::Undo {
            run: Some(Instant::from_seconds(1000)),
        },
        &nowhere,
    )
    .await
    .err()
    .is_some();

    assert!(refused, "a stack that cannot be read did not stop it");
    assert!(
        reading(&root).contains("ONE=new"),
        "and nothing was put back"
    );
}

/// One field of a service's own record, as a run of changes left it.
///
/// The other kind of change entirely: a setting lives in a file anything can write, and
/// this lives inside the service, where nothing on the host can reach it.
fn configured(at: Instant, operation: &str, target: &str) -> Change {
    Change {
        at,
        operation: operation.to_owned(),
        target: target.to_owned(),
        kind: Kind::Configured {
            resource: "downloadclient".to_owned(),
            id: "7".to_owned(),
            field: "tvCategory".to_owned(),
            previous: Some("tv-sonarr".to_owned()),
            current: "tv".to_owned(),
        },
    }
}

/// A rehearsal tells the two kinds of change apart and says which half it cannot
/// promise.
///
/// The split is read off each change rather than found out by trying it. Finding out
/// the other way would mean a rehearsal opening a client and setting a field in order
/// to discover that it could — the write, made to describe itself. So what the operator
/// is handed is a judgement with a caveat on exactly the part that has one: the setting
/// goes back from here whatever the stack is doing, and the field inside the service
/// goes back only where that service is answering when they run it for real. A
/// rehearsal that promised both would be promising something it had not asked anybody
/// about.
#[tokio::test]
async fn a_rehearsed_reversal_separates_what_needs_the_service_from_what_does_not() {
    let root = scratch("rehearsed-split");
    env_holds(&root, "ONE=new\n");
    journalled(
        &root,
        &[
            set(Instant::from_seconds(1000), SEED, "ONE", Some("old"), "new"),
            configured(Instant::from_seconds(1000), SEED, "sonarr"),
        ],
    );
    let recorded = std::fs::read_to_string(paths(&root).journal()).unwrap_or_default();

    let reversal = dispatch(
        Command::Undo {
            run: Some(Instant::from_seconds(1000)),
        },
        &ctx(&root).rehearsing(),
    )
    .await
    .ok()
    .and_then(|outcome| match outcome {
        Outcome::Undo(reversal) => Some(reversal),
        _ => None,
    })
    .unwrap_or_default();

    assert!(reversal.rehearsed, "{reversal:?}");
    assert_eq!(
        reversal.reversed.len(),
        1,
        "the change that goes back from here was not named on its own: {reversal:?}"
    );
    assert_eq!(
        reversal.left.first().map(|one| one.target.clone()),
        Some("sonarr".to_owned()),
        "the change that lives inside a service was promised anyway: {reversal:?}"
    );
    let why = reversal
        .left
        .first()
        .map(|one| one.because.clone())
        .unwrap_or_default();
    assert!(
        why.contains("through the service"),
        "the caveat does not say what it depends on: {why}"
    );
    let env = reading(&root);
    assert!(
        env.contains("ONE=new"),
        "a rehearsal put the setting back: {env}"
    );
    assert_eq!(
        std::fs::read_to_string(paths(&root).journal()).unwrap_or_default(),
        recorded,
        "a rehearsal recorded a reversal it did not make"
    );
}

/// Make the journal one that reads and cannot be written: the name it is written under
/// before it is moved into place is taken by a directory.
fn unrewritable(root: &Path) {
    let journal = paths(root).journal();
    let mut staging = journal.file_name().unwrap_or_default().to_os_string();
    staging.push(".writing");
    let _ = std::fs::create_dir_all(journal.with_file_name(staging).join("held"));
}

/// A journal that cannot be read refuses the reversal, and nothing is put back from a
/// record with a change missing from it.
#[tokio::test]
async fn a_journal_that_cannot_be_read_refuses_the_reversal() {
    let root = scratch("unreadable-journal");
    env_holds(&root, "ONE=new\n");
    let good = serde_json::to_string(&set(
        Instant::from_seconds(1000),
        SEED,
        "ONE",
        Some("old"),
        "new",
    ))
    .unwrap_or_default();
    let path = paths(&root).journal();
    let _ = std::fs::write(&path, format!("{{ not a change }}\n{good}\n"));

    let said = refusal(&root, Instant::from_seconds(1000)).await;
    assert!(said.contains("could not be read"), "{said}");
    assert!(reading(&root).contains("ONE=new"), "nothing was put back");
}

/// A reversal carried out and then not recorded is said as that: it stands, and it
/// cannot be put back in turn, which is what a reversal nobody can read back is.
#[tokio::test]
async fn a_reversal_that_cannot_be_recorded_says_it_stands_unrecorded() {
    let root = scratch("unrecorded-reversal");
    env_holds(&root, "ONE=new\n");
    journalled(
        &root,
        &[set(
            Instant::from_seconds(1000),
            SEED,
            "ONE",
            Some("old"),
            "new",
        )],
    );
    unrewritable(&root);

    let said = refusal(&root, Instant::from_seconds(1000)).await;
    assert!(said.contains("UNDO-3"), "{said}");
    assert!(said.contains("could not be recorded"), "{said}");
    assert!(
        reading(&root).contains("ONE=old"),
        "the reversal itself stands"
    );
}

/// A run that minted a key goes back by revoking the key, and the revoke is what the
/// record says was done.
#[tokio::test]
async fn a_run_that_minted_a_key_goes_back_by_revoking_it() {
    let root = scratch("key");
    let ctx = ctx(&root);
    let minted = dispatch(
        Command::Keys(lemonfiber_core::keys::run::Asked::Mint {
            name: "ha".to_owned(),
            scope: "read".to_owned(),
            purpose: "other".to_owned(),
            by: lemonfiber_core::keys::Minter::Operator,
            claim: false,
            proving: None,
        }),
        &ctx,
    )
    .await;
    assert!(
        minted.is_ok(),
        "{:?}",
        minted.err().map(|problem| problem.summary)
    );
    let journal = lemonfiber_core::app::recover::journal_at(&paths(&root).journal()).ok();
    let Some(at) = journal
        .as_ref()
        .and_then(|journal| journal.changes().last())
        .map(|change| change.at)
    else {
        unreachable!("a mint is journaled")
    };

    let reversed = dispatch(Command::Undo { run: Some(at) }, &ctx).await;

    let Ok(Outcome::Undo(reversal)) = reversed else {
        unreachable!("a run that minted a key can be put back")
    };
    assert!(reversal.reversed.iter().any(|undo| undo.target == "ha"));
    let kept = lemonfiber_core::keys::run::at(&ctx)
        .and_then(|path| lemonfiber_core::keys::Kept::at(&path).ok())
        .unwrap_or_default();
    assert!(kept
        .named("ha")
        .is_some_and(lemonfiber_core::keys::Record::is_revoked));
    let recorded = lemonfiber_core::app::recover::journal_at(&paths(&root).journal()).ok();
    assert!(
        recorded.is_some_and(|journal| journal.changes().iter().any(|change| matches!(
            &change.kind,
            Kind::KeyRevoked { name, .. } if name == "ha"
        )))
    );
}
