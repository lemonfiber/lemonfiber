use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::support::Reporting;

use super::{
    incurred, is_named, left_by, loaded, rehearsed, settled, standing, startable, told, tried,
    unread, wired, written, Debt, DOWN, SILENT,
};
use crate::app::fixtures::{keeping_apart, FakeArchive, CURRENT};
use crate::app::Ctx;
use crate::backup::{Grounds, SCHEMA};
use crate::config::paths::Paths;
use crate::doctor::{Category, Finding, Verdict};
use crate::error::codes::cred::CREDENTIAL_REJECTED;
use crate::error::{Problem, Remedy};
use crate::model::{AfterRestore, CredentialState};
use crate::ports::docker::{Health, Lifecycle};
use crate::seed::{Report, State, Wiring, NOT_ANSWERING};

/// `names`, as what is owed keeps them.
fn services(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// A machine whose engine answers as `engine` does, on which nothing answers over HTTP, with
/// what a restore owes the services `owed` written down.
fn machine(engine: Reporting, owed: &[&str]) -> (Ctx, Paths) {
    let vault = Arc::new(FakeArchive::holding(CURRENT, SCHEMA));
    let ctx = crate::test_support::a_context()
        .engine(Arc::new(engine))
        .build()
        .with_http(Fake::silent());
    let mut ctx = keeping_apart(ctx, &vault);
    let Some(paths) = ctx.archives.as_ref().map(|kept| kept.paths.clone()) else {
        unreachable!("the run keeps its archives somewhere")
    };
    ctx.settings.env_file = Some(paths.env_file());
    ctx.settings.stack_dir = Some(paths.stack());
    assert!(std::fs::create_dir_all(paths.config_dir()).is_ok());
    if !owed.is_empty() {
        written(
            &ctx,
            &Debt {
                unwired: services(owed),
                unchecked: services(owed),
                outside: false,
            },
        );
    }
    (ctx, paths)
}

/// The same, whose engine runs each of `up` and no other.
fn running(up: &[&str], owed: &[&str]) -> (Ctx, Paths) {
    machine(
        Reporting::holding(up, Lifecycle::Running, Health::Healthy),
        owed,
    )
}

/// What is owed `ctx` now: the services still to be wired, and those still to be checked.
fn owing(ctx: &Ctx) -> (BTreeSet<String>, BTreeSet<String>) {
    let debt = loaded(ctx).unwrap_or_default();
    (debt.unwired, debt.unchecked)
}

/// A pass of the seed that came to `states`, each a connection by its name.
fn passed(states: Vec<(&str, State)>) -> Report {
    Report {
        wirings: states
            .into_iter()
            .map(|(connection, state)| Wiring::settled(connection.to_owned(), state))
            .collect(),
        ..Report::default()
    }
}

/// A connection skipped since its service does not answer.
fn unanswered() -> State {
    State::Skipped {
        reason: NOT_ANSWERING.to_owned(),
    }
}

#[test]
fn a_restore_owes_each_service_that_has_files_and_no_other() {
    let (ctx, paths) = running(&[], &[]);
    let grounds = Grounds::of(&ctx, &paths);
    let kept = grounds.service("sonarr");
    let mounted = grounds.mounted("jellyfin");
    for at in [&kept, &mounted, &grounds.service("radarr")] {
        assert!(std::fs::create_dir_all(at).is_ok());
    }
    for at in [kept.join("sonarr.db"), mounted.join("list")] {
        assert!(std::fs::write(at, "held").is_ok());
    }

    assert!(incurred(&ctx, &paths).is_ok());

    let both = services(&["jellyfin", "sonarr"]);
    assert_eq!(owing(&ctx), (both.clone(), both));
    assert!(loaded(&ctx).is_ok_and(|debt| debt.outside));
}

#[test]
fn a_restore_that_cannot_write_down_what_it_owes_says_so() {
    let (ctx, paths) = running(&[], &[]);
    assert!(std::fs::create_dir_all(paths.restored()).is_ok());

    assert!(incurred(&ctx, &paths).is_err());

    assert!(unread(&ctx).is_some());
    assert_eq!(standing(&ctx), Vec::new());
}

#[test]
fn a_rehearsal_says_what_is_owed_and_settles_none_of_it() {
    let (nothing, _) = running(&[], &[]);
    assert_eq!(rehearsed(&nothing), None);

    let (ctx, _) = running(&["sonarr"], &["sonarr"]);
    let said = rehearsed(&ctx).unwrap_or_default();

    let owed: Vec<_> = said.owed.iter().map(|one| one.service.as_deref()).collect();
    assert_eq!(owed, [Some("sonarr")]);
    assert_eq!(owing(&ctx).0, services(&["sonarr"]));
}

#[tokio::test]
async fn a_start_of_one_form_settles_only_the_connections_of_what_runs() {
    let (ctx, _) = running(&["sonarr"], &["jellyfin", "sonarr"]);
    let report = passed(vec![
        ("SABnzbd into Sonarr", State::Wired),
        ("Jellyfin given a library", unanswered()),
    ]);

    wired(&ctx, &report).await;

    let (unwired, unchecked) = owing(&ctx);
    assert_eq!(unwired, services(&["jellyfin"]));
    assert_eq!(unchecked, services(&["jellyfin", "sonarr"]));
}

#[tokio::test]
async fn a_rehearsed_pass_and_a_silent_engine_settle_no_connection() {
    let (ctx, _) = running(&["sonarr"], &["sonarr"]);
    let rehearsal = Report {
        rehearsed: true,
        ..passed(Vec::new())
    };
    wired(&ctx, &rehearsal).await;
    assert_eq!(owing(&ctx).0, services(&["sonarr"]));

    let (silent, _) = machine(Reporting::absent(), &["sonarr"]);
    wired(&silent, &passed(Vec::new())).await;
    assert_eq!(owing(&silent).0, services(&["sonarr"]));
}

#[test]
fn a_connection_that_was_not_made_stays_owed_of_the_services_it_names() {
    let names = BTreeMap::from(
        [
            ("sonarr", "Sonarr"),
            ("sabnzbd", "SABnzbd"),
            ("jellyfin", "Jellyfin"),
        ]
        .map(|(id, name)| (id.to_owned(), name.to_owned())),
    );
    let failed = || State::Failed {
        detail: "it refused".to_owned(),
    };
    let every = ["jellyfin", "sabnzbd", "sonarr"];
    for (connection, state, up, left) in [
        (
            "SABnzbd into Sonarr",
            failed(),
            &every[..],
            &["sabnzbd", "sonarr"][..],
        ),
        (
            "SABnzbd into Sonarr",
            unanswered(),
            &every[..],
            &["sabnzbd", "sonarr"][..],
        ),
        (
            "SABnzbd into Sonarr",
            unanswered(),
            &["sonarr"][..],
            &[][..],
        ),
        (
            "the household's telling",
            failed(),
            &["sonarr"][..],
            &["sonarr"][..],
        ),
        (
            "the household's telling",
            unanswered(),
            &["sonarr"][..],
            &[][..],
        ),
        (
            "the household's telling",
            unanswered(),
            &every[..],
            &every[..],
        ),
        (
            "SABnzbd into Sonarr",
            State::AlreadyWired,
            &every[..],
            &[][..],
        ),
    ] {
        let report = passed(vec![(connection, state.clone())]);
        assert_eq!(
            left_by(&report.wirings, &names, &services(up)),
            services(left),
            "{connection}, {state:?}, {up:?}"
        );
    }
}

#[test]
fn a_name_is_found_as_words_of_its_own() {
    for (text, name, found) in [
        ("SABnzbd into Sonarr", "Sonarr", true),
        ("Sonarr's key into Seerr", "Sonarr", true),
        ("Overseerr", "seerr", false),
        ("Sonarr4 watched", "Sonarr", false),
        ("Sonarr", "", false),
    ] {
        assert_eq!(is_named(text, name), found, "{name} in {text}");
    }
}

#[test]
fn what_a_pass_made_and_could_not_make_are_told_apart() {
    let mut after = AfterRestore::default();
    let why = || "it said no".to_owned();
    let restarted = State::Restarted {
        service: "sonarr".to_owned(),
        left: None,
    };

    told(
        passed(vec![
            ("one", State::Wired),
            ("two", restarted),
            ("three", State::TakenBack),
            ("four", State::AlreadyWired),
            ("five", State::Skipped { reason: why() }),
            ("six", State::Failed { detail: why() }),
            ("seven", State::Refused { reason: why() }),
        ]),
        &mut after,
    );

    assert_eq!(after.reconciled, ["one", "two", "three"]);
    let unmade: Vec<_> = after
        .unmade
        .iter()
        .map(|one| (one.connection.as_str(), one.why.as_str()))
        .collect();
    assert_eq!(
        unmade,
        [
            ("five", "it said no"),
            ("six", "it said no"),
            ("seven", "it said no")
        ]
    );
}

/// What a finding of `verdict` about `service` comes to while `up` runs.
fn came_to(
    verdict: Verdict,
    service: Option<&str>,
    up: &[&str],
) -> Option<(CredentialState, Option<String>)> {
    let finding = Finding::in_category(Category::Credentials, "credentials.x", "X", verdict);
    let finding = match service {
        Some(service) => finding.about(service),
        None => finding,
    };
    tried(&finding, &services(up)).map(|one| (one.state, one.why))
}

#[test]
fn a_credential_is_valid_refused_or_not_known_and_never_valid_unasked() {
    let refusal = || Problem::declared(CREDENTIAL_REJECTED, "it refused");
    let pass = || Verdict::Pass {
        note: Some("4.0".to_owned()),
    };
    let skipped = || Verdict::Skipped {
        reason: "not yet".to_owned(),
    };
    let unverified = Verdict::Unverified {
        reason: "no answer".to_owned(),
        remedy: Remedy::new("Look"),
    };
    let sonarr = Some("sonarr");
    let up = ["sonarr"];
    let said = |state, why: &str| Some((state, Some(why.to_owned())));

    assert_eq!(
        came_to(pass(), sonarr, &up),
        said(CredentialState::Valid, "4.0")
    );
    assert_eq!(
        came_to(Verdict::Warn(refusal()), None, &up),
        said(CredentialState::Valid, "it refused")
    );
    assert_eq!(
        came_to(Verdict::Fail(refusal()), sonarr, &up),
        said(CredentialState::Refused, "it refused")
    );
    assert_eq!(
        came_to(unverified, sonarr, &up),
        said(CredentialState::NotKnown, "no answer")
    );
    assert_eq!(
        came_to(skipped(), sonarr, &up),
        said(CredentialState::NotKnown, "not yet")
    );
    assert_eq!(came_to(skipped(), None, &up), None);
    assert_eq!(
        came_to(pass(), sonarr, &[]),
        said(CredentialState::NotKnown, DOWN)
    );
}

#[tokio::test]
async fn a_silent_engine_leaves_everything_owed_and_calls_nothing_done() {
    let (ctx, _) = machine(Reporting::absent(), &["jellyfin", "sonarr"]);

    let after = settled(&ctx).await.unwrap_or_default();

    assert_eq!(after.undone, [SILENT]);
    assert_eq!((after.reconciled.len(), after.credentials.len()), (0, 0));
    assert_eq!(after.owed.len(), 2);
    let both = services(&["jellyfin", "sonarr"]);
    assert_eq!(owing(&ctx), (both.clone(), both));
}

#[tokio::test]
async fn a_start_that_owes_nothing_says_nothing() {
    let (ctx, _) = running(&["sonarr"], &[]);
    assert_eq!(settled(&ctx).await, None);
}

#[tokio::test]
async fn what_is_owed_a_service_this_stack_no_longer_has_goes() {
    let (ctx, paths) = running(&["sonarr"], &["gone"]);

    assert_eq!(settled(&ctx).await, None);

    assert!(!paths.restored().exists());
}

#[tokio::test]
async fn a_record_that_cannot_be_read_is_said_and_left() {
    let (ctx, paths) = running(&["sonarr"], &[]);
    assert!(crate::config::store::write(&paths.restored(), "[[not a record").is_ok());

    let after = settled(&ctx).await.unwrap_or_default();

    assert_eq!(after.undone.len(), 1);
    assert!(paths.restored().exists());
}

#[tokio::test(start_paused = true)]
async fn a_start_checks_the_credentials_of_what_runs_and_leaves_the_rest_owed() {
    let engine = crate::test_support::curators::TELEVISION
        .running()
        .alongside(Reporting::holding(
            &["sonarr"],
            Lifecycle::Running,
            Health::Healthy,
        ));
    let (ctx, _) = machine(engine, &["jellyfin", "sonarr"]);
    crate::test_support::curators::TELEVISION.moved_in(&ctx);
    let mut debt = loaded(&ctx).unwrap_or_default();
    debt.outside = true;
    written(&ctx, &debt);

    let after = settled(&ctx).await.unwrap_or_default();

    assert!(
        after
            .credentials
            .iter()
            .any(|one| one.service.as_deref() == Some("sonarr")
                && one.state == CredentialState::NotKnown),
        "{after:?}"
    );
    let left = |id: &str| {
        after
            .owed
            .iter()
            .find(|one| one.service.as_deref() == Some(id))
            .map(|one| (one.wiring, one.credentials))
    };
    assert_eq!(left("jellyfin"), Some((true, true)), "{after:?}");
    assert_eq!(
        left("sonarr").map(|(_, credentials)| credentials),
        Some(true)
    );
    assert!(after.owed.iter().all(|one| one.service.is_some()));
}

#[tokio::test]
async fn a_pass_and_a_check_that_cannot_be_made_say_why_and_leave_it_owed() {
    let (ctx, paths) = running(&["sonarr"], &["sonarr"]);
    let register = paths.config_dir().join(crate::config::paths::PLUGINS);
    assert!(std::fs::create_dir_all(register).is_ok());

    let after = settled(&ctx).await.unwrap_or_default();

    assert_eq!(after.undone.len(), 2, "{after:?}");
    assert_eq!(after.owed.len(), 1, "{after:?}");
}

/// What is owed a service that does not run stays owed, and nothing is tried for it.
#[tokio::test]
async fn a_start_without_what_is_owed_tries_nothing_and_leaves_it_owed() {
    let (ctx, _) = running(&["radarr"], &["sonarr"]);

    let after = settled(&ctx).await.unwrap_or_default();

    assert!(after.reconciled.is_empty() && after.unmade.is_empty());
    assert!(after.credentials.is_empty() && after.undone.is_empty());
    assert_eq!(owing(&ctx), (services(&["sonarr"]), services(&["sonarr"])));
}

/// A run that keeps no archives has nowhere to write down what is owed, and a stack that cannot be
/// read has nothing that starts.
#[test]
fn without_archives_or_a_stack_nothing_is_owed() {
    let (mut ctx, _) = running(&[], &[]);
    ctx.stack = crate::stack::Source::External(std::path::Path::new("/no/such/stack"));
    assert!(startable(&ctx).is_empty());

    ctx.archives = None;
    let debt = Debt {
        unwired: services(&["sonarr"]),
        ..Debt::default()
    };
    written(&ctx, &debt);
    assert_eq!(loaded(&ctx).ok(), Some(Debt::default()));
}
