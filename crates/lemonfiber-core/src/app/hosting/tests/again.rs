//! What installing a command again comes to, what it says of the forms a guard guards, and
//! what a reading says of its wakes.

use std::sync::Arc;

use lemonfiber_fixtures::hosting::Hosting as Fake;

use super::{a_machine, read, recording, HOSTABLE};
use crate::app::hosting::{hosting, waking};
use crate::app::{Hostable, Keeping};
use crate::model::HostingReport;
use crate::ports::hosting::{Held, Manager, Standing};

/// The forms a manager was last handed for the guard.
fn guarding(manager: &Fake) -> Vec<String> {
    manager
        .placed()
        .last()
        .map(|one| one.arguments.iter().skip(1).cloned().collect())
        .unwrap_or_default()
}

/// Ask for the guard with `forms`.
fn a_guard(forms: &[&str]) -> Keeping {
    Keeping::Install {
        what: Hostable::Watch,
        forms: forms.iter().map(|form| (*form).to_owned()).collect(),
    }
}

/// The forms the guard reads as guarding.
fn forms(report: &HostingReport) -> Option<Vec<String>> {
    report
        .commands
        .iter()
        .find(|command| command.name == "watch")
        .and_then(|command| command.forms.clone())
}

#[tokio::test]
async fn a_guard_installed_again_with_no_form_named_goes_on_guarding_what_it_guarded() {
    let manager = Fake::with(Manager::Systemd);
    let ctx = a_machine(Arc::clone(&manager));
    let first = read(&ctx, a_guard(&["tv", "movies"])).await;
    let both = Some(vec!["tv".to_owned(), "movies".to_owned()]);
    assert_eq!(forms(&first), both);
    assert!(first
        .changed
        .is_some_and(|changed| changed.forms == both && changed.forms_before.is_none()));

    let again = read(&ctx, a_guard(&[])).await;

    assert_eq!(manager.placed().len(), 2, "it was started again");
    assert_eq!(Some(guarding(&manager)), both);
    assert_eq!(forms(&again), both);
    assert!(again
        .changed
        .is_some_and(|changed| changed.forms == both && changed.forms_before == both));
}

#[tokio::test]
async fn a_guard_installed_again_with_forms_named_says_which_it_guarded_before() {
    let manager = Fake::with(Manager::Systemd);
    let ctx = a_machine(Arc::clone(&manager));
    let _ = read(&ctx, a_guard(&["tv", "movies"])).await;

    let narrowed = read(&ctx, a_guard(&["tv"])).await;

    assert_eq!(guarding(&manager), vec!["tv".to_owned()]);
    assert_eq!(
        narrowed
            .changed
            .map(|changed| (changed.forms, changed.forms_before)),
        Some((
            Some(vec!["tv".to_owned()]),
            Some(vec!["tv".to_owned(), "movies".to_owned()])
        ))
    );

    let rehearsing = ctx.rehearsing();
    let rehearsed = read(&rehearsing, a_guard(&["movies"])).await;
    assert!(rehearsed.changed.is_some_and(|changed| {
        changed.forms == Some(vec!["movies".to_owned()])
            && changed.forms_before == Some(vec!["tv".to_owned()])
    }));
    assert_eq!(guarding(&manager), vec!["tv".to_owned()]);
}

#[tokio::test]
async fn the_guard_alone_says_it_is_installed_with_forms_whether_or_not_it_is_installed() {
    let ctx = a_machine(Fake::with(Manager::Systemd));
    let with_forms = |report: &HostingReport| -> Vec<String> {
        report
            .commands
            .iter()
            .filter(|command| command.takes_forms)
            .map(|command| command.name.clone())
            .collect()
    };
    let bare = read(&ctx, Keeping::Read).await;
    assert!(bare.commands.len() > 1);
    assert_eq!(with_forms(&bare), vec!["watch".to_owned()]);
    assert_eq!(forms(&bare), None);

    let guarded = read(&ctx, a_guard(&["tv"])).await;
    assert_eq!(with_forms(&guarded), vec!["watch".to_owned()]);
}

#[tokio::test]
async fn a_refused_reinstall_says_what_becomes_of_the_one_that_was_there() {
    let guard = Hostable::Watch;
    let boot = Hostable::Boot;
    for (what, standing, says) in [
        (guard, Standing::Running, "still installed, and runs"),
        (
            guard,
            Standing::Stopped,
            "While it does not, nothing here stops the stack",
        ),
        (
            guard,
            Standing::Absent,
            "is gone too, so nothing here stops the stack",
        ),
        (
            boot,
            Standing::Stopped,
            "for boot before is still installed.",
        ),
    ] {
        let held = |standing| Fake::installed(what.name(), standing);
        let manager = Fake::holding(Manager::Systemd, what.name(), held(Standing::Running));
        let left = if standing == Standing::Absent {
            Held::absent()
        } else {
            held(standing)
        };
        manager.refuse_next("Job failed", left);
        let ctx = a_machine(Arc::clone(&manager));
        let forms = match what {
            Hostable::Watch => vec!["tv".to_owned()],
            _ => Vec::new(),
        };

        let refused = hosting(&ctx, Keeping::Install { what, forms }).await.err();

        assert!(
            refused
                .as_ref()
                .is_some_and(|problem| problem.meaning.contains(says)
                    && problem.detail.as_deref() == Some("Job failed")),
            "{says}: {refused:?}"
        );
    }
}

#[tokio::test]
async fn only_what_may_be_over_with_its_work_done_is_installed_as_such() {
    let manager = Fake::with(Manager::Systemd);
    let ctx = a_machine(Arc::clone(&manager));
    for what in HOSTABLE {
        let asked = match what {
            Hostable::Watch => a_guard(&["tv"]),
            what => Keeping::Install {
                what,
                forms: Vec::new(),
            },
        };
        let _ = read(&ctx, asked).await;
    }
    let ending: Vec<String> = manager
        .placed()
        .into_iter()
        .filter(|one| one.ends)
        .map(|one| one.name)
        .collect();
    assert_eq!(ending, vec!["expiring".to_owned(), "boot".to_owned()]);
}

#[tokio::test]
async fn a_first_guard_with_no_form_named_is_refused_naming_the_forms_there_are() {
    let ctx = a_machine(Fake::with(Manager::Launchd));
    let refused = hosting(&ctx, a_guard(&[])).await.err();
    let remedy = refused
        .and_then(|problem| problem.remedies.first().cloned())
        .map(|remedy| remedy.action)
        .unwrap_or_default();
    let there: Vec<String> = crate::app::engine::forms(&ctx)
        .map(|report| report.forms.into_iter().map(|form| form.id).collect())
        .unwrap_or_default();
    assert!(!there.is_empty());
    for form in there {
        assert!(remedy.contains(&form), "{remedy}");
    }

    let mut stackless = a_machine(Fake::with(Manager::Launchd));
    stackless.stack = crate::test_support::nowhere();
    assert!(hosting(&stackless, a_guard(&[]))
        .await
        .is_err_and(|problem| problem.code.as_str() != "HOST-6"));
}

#[tokio::test]
async fn only_an_installed_command_that_wakes_on_a_rhythm_says_how_it_wakes() {
    let manager = Fake::with(Manager::Systemd);
    let ctx = recording("wakes", Arc::clone(&manager));
    let says = |report: &HostingReport, name: &str| {
        report
            .commands
            .iter()
            .any(|command| command.name == name && command.wakes.is_some())
    };
    let install = |what| Keeping::Install {
        what,
        forms: Vec::new(),
    };
    assert!(!says(&read(&ctx, Keeping::Read).await, "metrics"));
    let _ = read(&ctx, install(Hostable::Boot)).await;
    let report = read(&ctx, install(Hostable::Metrics)).await;
    assert!(says(&report, "metrics"));
    assert!(!says(&report, "boot"));
    assert!(report
        .commands
        .iter()
        .all(|command| command.name == "watch" || command.forms.is_none()));
}

#[tokio::test]
async fn a_job_taken_back_leaves_nothing_it_kept_of_its_wakes() {
    let manager = Fake::with(Manager::Systemd);
    let ctx = recording("forgotten", Arc::clone(&manager));
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    assert!(std::fs::write(env, "").is_ok());
    drop(waking::Waking::begun(&ctx, crate::app::watcher::covering::METRICS).await);
    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::WAKES)
        .unwrap_or_default()
        .join("metrics.json");
    assert!(at.exists());
    let _ = read(
        &ctx,
        Keeping::Remove {
            what: Hostable::Metrics,
        },
    )
    .await;
    assert!(!at.exists());
}
