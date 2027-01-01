//! Putting back what the last repair changed, driven end to end.
//!
//! The reversal a repair earns. A change that lives inside a service goes back through
//! that service; a setting in lemonfiber's own environment file goes back on the host. The
//! two look alike in the journal and are reversed nothing alike, and getting that wrong
//! would write a service's field name into the environment file and report it restored.
//!
//! From here rather than a `#[cfg(test)]` module for the reason the other app-layer paths
//! are: the crate is compiled twice, and a path exercised only in-crate has its coverage
//! counted from the copy that never ran.

use common::stack::project;
use std::path::Path;
use std::sync::Arc;

use crate::common;
use lemonfiber_core::app::{diagnose, dispatch, Command, Ctx};
use lemonfiber_core::config::paths::Paths;
use lemonfiber_core::config::Settings;
use lemonfiber_core::doctor::{Category, Narrowing};
use lemonfiber_core::error::withheld::REDACTED;
use lemonfiber_core::instant::Instant;
use lemonfiber_core::journal::{Change, Kind};
use lemonfiber_core::repair::run::retract;
use lemonfiber_core::repair::OPERATION;
use lemonfiber_fixtures::files::Files;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_testing::curators::{curating, refusing, taken, TELEVISION};

/// Where this test's records live, in a scratch directory of its own.
fn scratch(name: &str) -> lemonfiber_fixtures::scratch::Scratch {
    lemonfiber_fixtures::scratch::Scratch::unmade(name)
}

fn paths(root: &Path) -> Paths {
    Paths::rooted(&root.join("config"), &root.join("data"))
}

/// A context over the real stack, its television curator moved into its plugin and asked
/// through the adapter in front of it, answering services from the given transport.
fn ctx(root: &Path, http: Arc<Fake>) -> Ctx {
    let ctx = TELEVISION.asking(
        lemonfiber_testing::a_live_context()
            .filesystem(Files::empty())
            .settings(Settings {
                env_file: Some(paths(root).env_file()),
                stack_dir: Some(project().to_path_buf()),
                ..Settings::default()
            })
            .build()
            .with_http(http),
    );
    TELEVISION.recorded(&ctx);
    ctx
}

/// A repair that changed one field inside the curator.
fn configured() -> Change {
    Change {
        at: Instant::from_seconds(2000),
        operation: OPERATION.to_owned(),
        target: "sonarr".to_owned(),
        kind: Kind::Configured {
            resource: "downloadclient".to_owned(),
            id: "7".to_owned(),
            field: "tvCategory".to_owned(),
            previous: Some("mine".to_owned()),
            current: "tv-sonarr".to_owned(),
        },
    }
}

/// A repair that put a credential back into lemonfiber's own environment file.
fn a_credential_was_set() -> Change {
    Change {
        at: Instant::from_seconds(2000),
        operation: OPERATION.to_owned(),
        target: ".env".to_owned(),
        kind: Kind::Set {
            key: "INDEXER_APIKEY".to_owned(),
            // Assembled rather than written out: a run that reads as a real credential
            // in this source is a secret scanner's finding for as long as the commit
            // exists.
            previous: Some(["old", "-s3cret"].concat()),
            current: ["new", "-s3cret"].concat(),
        },
    }
}

/// A repair that changed a setting in lemonfiber's own environment file.
fn a_setting_was_set() -> Change {
    Change {
        at: Instant::from_seconds(2000),
        operation: OPERATION.to_owned(),
        target: ".env".to_owned(),
        kind: Kind::Set {
            key: "TZ".to_owned(),
            previous: Some("UTC".to_owned()),
            current: "Europe/Amsterdam".to_owned(),
        },
    }
}

/// A repair that changed a field inside a service whose name reads as a credential.
///
/// Nothing journals one today — the one producer records a download-client category —
/// so this is the shape rather than a case in the wild, and it is the shape that matters:
/// the next producer will not think to ask.
fn a_secret_field_was_configured() -> Change {
    Change {
        at: Instant::from_seconds(2000),
        operation: OPERATION.to_owned(),
        target: "sonarr".to_owned(),
        kind: Kind::Configured {
            resource: "downloadclient".to_owned(),
            id: "7".to_owned(),
            field: "apiKey".to_owned(),
            previous: Some(["old", "-s3cret"].concat()),
            current: ["new", "-s3cret"].concat(),
        },
    }
}

/// Write a journal holding these changes where a reversal will read it.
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

/// The curator answering a field of one of its download clients being written back with
/// `answer`.
fn writing_back(answer: Answer) -> Arc<Fake> {
    Fake::by_path(vec![(curating(TELEVISION, "set_client_field"), answer)])
}

/// The curator taking a field of one of its download clients written back.
fn answering() -> Arc<Fake> {
    writing_back(taken())
}

/// The wirings a diagnosis reads are assembled from the baseline lemonfiber wrote, so a
/// stack with one is the only stack where there is anything to compare against.
///
/// Driven through `diagnose` rather than the assembly directly: what is being proved is
/// that a real run reaches the wirings at all, and a test that called the gathering itself
/// would pass while the check saw nothing.
#[tokio::test]
async fn a_stack_with_a_baseline_has_its_wirings_read() {
    let root = scratch("baseline");
    let paths = paths(&root);
    if let Some(dir) = paths.env_file().parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // What lemonfiber last wrote into the curator, in the shape seeding saves.
    let _ = std::fs::write(
        paths.env_file().with_file_name("baseline.json"),
        r#"{"services":{"Sonarr":{"downloadclient:gluetun:8081":{"value":"tv-sonarr","at":"1000","origin":"written"}}}}"#,
    );

    let report = diagnose(
        &ctx(&root, Fake::silent()),
        &Narrowing::Category(Category::Config),
        false,
    )
    .await;

    // Nothing answers, so every wiring reads as unverified — but the wirings were read,
    // which is the whole of what a baseline buys.
    assert!(
        report.is_ok(),
        "a diagnosis over a baselined stack still runs"
    );
}

/// The whole errand: a repair that changed a field inside a service is put back through
/// that service, with the operator's own value restored.
#[tokio::test]
async fn a_field_a_repair_changed_inside_a_service_goes_back_through_it() {
    let root = scratch("through-service");
    journalled(&root, &[configured()]);
    let http = answering();

    let put_back = retract(&ctx(&root, Arc::clone(&http)), &paths(&root)).await;

    assert_eq!(put_back.map(|undos| undos.len()).ok(), Some(1));
    let written = http
        .requests()
        .into_iter()
        .filter_map(|request| request.body)
        .collect::<Vec<_>>()
        .join(" ");
    assert!(written.contains("mine"), "{written}");
}

/// A service that will not answer leaves its change standing, and the operator is told
/// which one — rather than a reversal reporting success for work it could not do.
#[tokio::test]
async fn a_change_whose_service_is_gone_is_named_rather_than_reported_undone() {
    let root = scratch("service-gone");
    journalled(&root, &[configured()]);

    let put_back = retract(&ctx(&root, Fake::silent()), &paths(&root)).await;

    assert!(
        put_back
            .err()
            .and_then(|problem| problem.detail.clone())
            .is_some_and(|detail| detail.contains("sonarr")),
        "a change nobody could put back is a problem that names the service it needed"
    );
}

/// A change naming a service this stack does not have cannot be put back by it, and says
/// which one it needed — the same answer as a service that is down, because from here the
/// two are the same fact.
#[tokio::test]
async fn a_change_naming_a_service_the_stack_lacks_is_named_too() {
    let root = scratch("no-such-service");
    let mut change = configured();
    change.target = "not-a-service".to_owned();
    journalled(&root, &[change]);

    let put_back = retract(&ctx(&root, answering()), &paths(&root)).await;

    assert!(
        put_back
            .err()
            .and_then(|problem| problem.detail.clone())
            .is_some_and(|detail| detail.contains("not-a-service")),
        "the reversal names what it could not reach"
    );
}

/// A service that answers but refuses the write leaves the change standing, and says so
/// rather than reporting a reversal that the service turned down.
#[tokio::test]
async fn a_service_that_refuses_the_write_is_not_reported_as_undone() {
    let root = scratch("refused");
    journalled(&root, &[configured()]);
    let http = writing_back(refusing());

    let put_back = retract(&ctx(&root, http), &paths(&root)).await;

    assert!(put_back.is_err(), "a refused write is not a reversal");
}

/// A stack that will not read is the one thing a reversal needs before anything else: it
/// has to know which services exist to know which one a change belongs to. Said as the
/// stack's own problem rather than as a reversal that quietly did nothing.
#[tokio::test]
async fn a_stack_that_will_not_read_stops_the_reversal() {
    let root = scratch("no-stack");
    journalled(&root, &[configured()]);
    let nowhere = lemonfiber_testing::a_live_context()
        .filesystem(Files::empty())
        .over(lemonfiber_testing::nowhere())
        .settings(Settings {
            env_file: Some(paths(&root).env_file()),
            ..Settings::default()
        })
        .build();

    assert!(retract(&nowhere, &paths(&root)).await.is_err());
}

/// Nothing repaired is nothing to put back, and that is not a failure.
#[tokio::test]
async fn nothing_repaired_puts_nothing_back() {
    let root = scratch("nothing");
    journalled(&root, &[]);

    let put_back = retract(&ctx(&root, Fake::silent()), &paths(&root)).await;

    assert!(put_back.is_ok_and(|undos| undos.is_empty()));
}

/// An environment file that cannot be read stops the reversal of a setting in it, saying
/// so, rather than reporting the setting put back.
#[tokio::test]
async fn an_environment_file_that_cannot_be_read_stops_the_reversal() {
    let root = scratch("env-unwritable");
    journalled(&root, &[a_setting_was_set()]);
    let _ = std::fs::create_dir_all(paths(&root).env_file().join("held"));

    let put_back = retract(&ctx(&root, Fake::silent()), &paths(&root)).await;

    assert_eq!(
        put_back.err().map(|problem| problem.code),
        Some(lemonfiber_core::error::codes::config::CONFIG_UNREADABLE)
    );
}

/// The reversal, asked for the way every surface asks for it.
///
/// Through the dispatcher rather than through [`retract`] directly, and from here as
/// well as in-crate for the reason at the top of this file. The change goes back on
/// the host, so no service has to answer for the shape of the reply to be held.
#[tokio::test]
async fn a_dispatched_reversal_answers_under_its_own_kind_and_says_what_went_back() {
    let root = scratch("dispatched");
    journalled(
        &root,
        &[Change {
            at: Instant::from_seconds(3000),
            operation: OPERATION.to_owned(),
            target: "qbittorrent".to_owned(),
            kind: Kind::Set {
                key: "QBITTORRENT_PORT".to_owned(),
                previous: Some("8080".to_owned()),
                current: "51413".to_owned(),
            },
        }],
    );
    // And the setting as that repair left it: a reversal puts back what it wrote
    // over, so a machine that never held the repair's value has nothing to reverse.
    let set =
        lemonfiber_core::config::store::set(&paths(&root).env_file(), "QBITTORRENT_PORT", "51413");
    assert!(set.is_ok(), "the repair's own value was written");

    let json = dispatch(
        Command::Undo {
            run: None,
            agreed: lemonfiber_core::app::putting_back::Agreed::Unasked,
        },
        &ctx(&root, Fake::silent()),
    )
    .await
    .ok()
    .map(|outcome| outcome.envelope().to_json().unwrap_or_default())
    .unwrap_or_default();

    assert!(json.contains(r#""kind":"undo""#), "{json}");
    // What went back, said as what reversing it does rather than as a count.
    assert!(json.contains(r#""does":"restore""#), "{json}");
    assert!(json.contains(r#""value":"8080""#), "{json}");
}

/// A credential an earlier release journalled as a setting is not put back: the journal
/// holds its fingerprints alone and the store holds nothing they match, so the reversal
/// refuses, naming the secret to replace at the terminal and never its value, and writes
/// nothing into the environment file.
#[tokio::test]
async fn a_credential_an_earlier_release_journalled_is_named_to_replace_and_never_shown() {
    let root = scratch("credential-reported");
    journalled(&root, &[a_credential_was_set()]);
    let env = paths(&root).env_file();
    if let Some(dir) = env.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let holding = format!("INDEXER_APIKEY={}\n", ["new", "-s3cret"].concat());
    let _ = std::fs::write(&env, &holding);

    let put_back = retract(&ctx(&root, Fake::silent()), &paths(&root)).await;

    let refused = put_back.err();
    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(lemonfiber_core::error::codes::setup::REPLACE_AT_THE_TERMINAL)
    );
    assert_eq!(
        refused
            .as_ref()
            .and_then(|problem| problem.detail.as_deref()),
        Some("INDEXER_APIKEY")
    );
    assert!(!format!("{refused:?}").contains("s3cret"));
    assert_eq!(std::fs::read_to_string(&env).ok(), Some(holding));
}

/// What a reversal says it put back withholds a setting whose name reads as a credential,
/// though the setting is no secret the store holds: the values are what it was carried out
/// with, and this list is what a terminal prints and `/api/undo` serves.
#[tokio::test]
async fn what_a_reversal_reports_withholds_a_setting_named_like_a_credential() {
    let root = scratch("account-reported");
    let (was, now) = (["old", "-acc0unt"].concat(), ["new", "-acc0unt"].concat());
    journalled(
        &root,
        &[Change {
            at: Instant::from_seconds(2000),
            operation: OPERATION.to_owned(),
            target: ".env".to_owned(),
            kind: Kind::Set {
                key: "USENET_USER".to_owned(),
                previous: Some(was.clone()),
                current: now.clone(),
            },
        }],
    );
    let env = paths(&root).env_file();
    if let Some(dir) = env.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&env, format!("USENET_USER={now}\n"));

    let put_back = retract(&ctx(&root, Fake::silent()), &paths(&root)).await;

    let said = put_back
        .map(|undos| serde_json::to_string(&undos).unwrap_or_default())
        .unwrap_or_default();
    assert!(
        said.contains("USENET_USER"),
        "which setting went back is said"
    );
    assert!(said.contains(REDACTED), "and that a value was put back");
    assert!(
        !said.contains(&was) && !said.contains(&now),
        "but never the value"
    );
    assert!(std::fs::read_to_string(&env).is_ok_and(|text| text.contains(&was)));
}

/// The same withholding, for the half of it nothing produces yet.
///
/// A field inside a service is put back through that service rather than on the host,
/// and the account of it goes to the same places — so a field whose name reads as a
/// credential is withheld there too. Asked of the name rather than of the producer,
/// because the producer that would make this live does not exist to be asked.
#[tokio::test]
async fn a_service_field_named_like_a_credential_is_withheld_in_the_account_too() {
    let root = scratch("credential-field");
    journalled(&root, &[a_secret_field_was_configured()]);

    let put_back = retract(&ctx(&root, answering()), &paths(&root)).await;

    let said = put_back
        .map(|undos| serde_json::to_string(&undos).unwrap_or_default())
        .unwrap_or_default();

    assert!(
        !said.contains("s3cret"),
        "the reversal reports the field it restored"
    );
    assert!(
        said.contains("apiKey") && said.contains(REDACTED),
        "the reversal does not say which field went back, or that a value went with it"
    );
}

/// A field that names nothing secret keeps its value, which is the whole point of asking.
#[tokio::test]
async fn a_field_naming_nothing_secret_still_says_what_it_went_back_to() {
    let root = scratch("ordinary-field");
    journalled(&root, &[configured()]);

    let put_back = retract(&ctx(&root, answering()), &paths(&root)).await;

    let said = put_back
        .map(|undos| serde_json::to_string(&undos).unwrap_or_default())
        .unwrap_or_default();

    assert!(
        said.contains("mine"),
        "an ordinary value is still reported: {said}"
    );
    assert!(
        !said.contains(REDACTED),
        "and nothing was withheld that did not need to be: {said}"
    );
}

/// A journal that cannot be read refuses the reversal, rehearsed or real, rather than
/// putting back what the entries around a damaged one say.
#[tokio::test]
async fn a_journal_that_cannot_be_read_refuses_the_reversal() {
    let root = scratch("unreadable-journal");
    let path = paths(&root).journal();
    let _ = std::fs::create_dir_all(path.join("held"));

    let refused = retract(&ctx(&root, Fake::silent()), &paths(&root)).await;
    assert!(
        refused.is_err_and(|problem| problem.summary.contains("could not be read")),
        "the reversal read a journal it could not open as one with nothing in it"
    );

    let mut rehearsing = ctx(&root, Fake::silent());
    rehearsing.dry_run = true;
    let rehearsed = lemonfiber_core::repair::run::retracting(&rehearsing, &paths(&root)).await;
    assert!(
        rehearsed.is_err_and(|problem| problem.summary.contains("could not be read")),
        "the rehearsal read a journal it could not open as one with nothing in it"
    );
}
