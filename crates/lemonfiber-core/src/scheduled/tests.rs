use super::fixtures::{installed, SETTING};
use super::{all, checked, named, reading};

#[test]
fn only_a_service_declaring_a_schedule_is_a_run_and_exit_one() {
    let installed = installed(&[("configarr", Some("@daily")), ("kept", None)]);
    let found = all(None, &installed);
    let [one] = found.as_slice() else {
        unreachable!("one scheduled: {found:?}");
    };
    assert_eq!(one.service, "configarr");
    assert_eq!(one.check(), "services.scheduled.configarr");
    assert!(named(all(None, &installed), "kept").is_none());
    assert!(named(all(None, &installed), "configarr").is_some());
}

#[test]
fn the_setting_names_the_times_and_the_default_stands_in_for_none() {
    let installed = installed(&[("configarr", Some("@daily"))]);
    let one =
        named(all(None, &installed), "configarr").unwrap_or_else(|| unreachable!("scheduled"));
    let daily = lemonfiber_manifest::schedule::Cron::parse("@daily");
    let hourly = lemonfiber_manifest::schedule::Cron::parse("0 * * * *");
    assert_eq!(one.times(&|_| None), daily);
    assert_eq!(one.times(&|_| Some("  ".to_owned())), daily);
    assert_eq!(one.times(&|_| Some("@hourly".to_owned())), hourly);
    assert_eq!(one.times(&|_| Some("whenever".to_owned())), None);
}

#[test]
fn a_setting_is_traced_to_the_service_whose_schedule_reads_it() {
    let found = all(None, &installed(&[("configarr", Some("@daily"))]));
    assert_eq!(
        reading(&found, SETTING).map(|one| one.service.as_str()),
        Some("configarr")
    );
    assert!(reading(&found, "configarr:other").is_none());
    assert_eq!(checked("x"), "services.scheduled.x");
}

#[test]
fn a_stack_service_the_project_writes_is_listed_before_the_installed_ones_as_it_declares() {
    let Ok(mut stack) = lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK) else {
        unreachable!("the embedded stack parses");
    };
    let timed = |setting: &str| {
        Some(lemonfiber_manifest::schedule::Schedule {
            setting: setting.to_owned(),
            default: "@hourly".to_owned(),
        })
    };
    let (Some(first), Some(second)) = (
        stack.services.first().cloned(),
        stack.services.get(1).cloned(),
    ) else {
        unreachable!("the embedded stack runs two services");
    };
    for service in &mut stack.services {
        service.schedule = None;
        if service.id == first.id {
            service.schedule = timed("first:schedule");
        }
        if service.id == second.id {
            service.schedule = timed("second:schedule");
            service.host_managed = true;
        }
    }
    let installed = installed(&[("configarr", Some("@daily"))]);

    let found = all(Some(&stack), &installed);
    let listed: Vec<(&str, &str)> = found
        .iter()
        .map(|one| (one.service.as_str(), one.name.as_str()))
        .collect();
    assert_eq!(
        listed,
        [
            (first.id.as_str(), first.name.as_str()),
            ("configarr", "configarr")
        ]
    );
    assert_eq!(
        named(all(Some(&stack), &installed), &first.id).map(|one| one.schedule),
        timed("first:schedule")
    );
    assert!(named(all(Some(&stack), &installed), &second.id).is_none());
    assert_eq!(all(Some(&stack), &[]).len(), 1);
}

fn ran(exit: Option<i32>, log: &[&str]) -> super::ScheduledRun {
    super::ScheduledRun {
        started: crate::instant::Instant::EPOCH,
        ended: crate::instant::Instant::EPOCH,
        exit,
        log: log.iter().map(|line| (*line).to_owned()).collect(),
    }
}

#[test]
fn a_run_that_did_not_exit_zero_says_how_and_its_last_lines_in_the_detail_alone() {
    assert!(super::failed("configarr", &ran(Some(0), &[])).is_none());
    let failed = super::failed("configarr", &ran(Some(3), &["one", "two"]))
        .unwrap_or_else(|| unreachable!("failed"));
    assert_eq!(failed.code, crate::error::codes::host::SCHEDULED_RUN_FAILED);
    assert!(failed.summary.ends_with("exited with 3"), "{failed:?}");
    assert!(!failed.meaning.contains("two"), "{failed:?}");
    assert_eq!(failed.detail.as_deref(), Some("one\ntwo"));
    let ended =
        super::failed("configarr", &ran(None, &[])).unwrap_or_else(|| unreachable!("failed"));
    assert!(
        ended.summary.ends_with("ended before it exited"),
        "{ended:?}"
    );
    assert!(ended.detail.is_none());

    let fault = super::fault(&failed, Some(3));
    assert_eq!(fault.exit, Some(3));
    assert_eq!(fault.kind, failed.code.as_str());
    assert_eq!(fault.summary, failed.summary);
}

#[test]
fn a_setting_naming_no_time_says_which() {
    let installed = installed(&[("configarr", Some("@daily"))]);
    let one =
        named(all(None, &installed), "configarr").unwrap_or_else(|| unreachable!("scheduled"));
    let timeless = super::timeless(&one);
    assert!(timeless.summary.contains(SETTING), "{timeless:?}");
    assert!(timeless.summary.starts_with("configarr"), "{timeless:?}");
}

#[test]
fn a_key_reads_a_failed_runs_finding_without_the_lines_it_wrote() {
    let problem = super::failed("configarr", &ran(Some(3), &["one", "two"]))
        .unwrap_or_else(|| unreachable!("failed"));
    let finding = |check: &str| {
        crate::doctor::Finding::in_category(
            crate::doctor::Category::Services,
            check,
            "A service run on a schedule",
            crate::doctor::Verdict::Warn(problem.clone().with_detail("one\ntwo")),
        )
    };
    let report = crate::model::DoctorReport {
        overall: crate::doctor::Overall::Degraded,
        findings: vec![finding(&checked("configarr")), finding("services.other")],
        rehearsed: false,
    };
    let crate::app::Outcome::Doctor(keyed) = crate::app::Outcome::Doctor(report).for_a_key() else {
        unreachable!("a doctor report stays one");
    };
    let detail = |finding: &crate::doctor::Finding| match &finding.verdict {
        crate::doctor::Verdict::Warn(problem) => problem.detail.clone(),
        _ => None,
    };
    let [scheduled, other] = keyed.findings.as_slice() else {
        unreachable!("both findings kept: {keyed:?}");
    };
    assert_eq!(detail(scheduled), None);
    assert!(
        matches!(&scheduled.verdict, crate::doctor::Verdict::Warn(kept)
            if kept.code == problem.code && kept.summary == problem.summary
                && kept.meaning == problem.meaning && kept.remedies == problem.remedies),
        "{scheduled:?}"
    );
    assert_eq!(detail(other).as_deref(), Some("one\ntwo"));
}

#[test]
fn an_update_drops_each_service_it_no_longer_runs_on_a_schedule() {
    let was = installed(&[
        ("configarr", Some("@daily")),
        ("recyclarr", Some("@hourly")),
    ]);
    let would = installed(&[("configarr", Some("@weekly")), ("recyclarr", None)]);
    let (Some(was), Some(would)) = (was.first(), would.first()) else {
        unreachable!("one plugin each");
    };
    assert_eq!(super::dropped(was, would), ["recyclarr"]);
    assert!(super::dropped(would, was).is_empty());
}

#[test]
fn a_key_reads_a_failing_runs_finding_without_its_lines_and_a_passing_one_as_it_was() {
    let problem = super::failed("configarr", &ran(Some(1), &["one"]))
        .unwrap_or_else(|| unreachable!("failed"));
    let finding = |service: &str, verdict| {
        crate::doctor::Finding::in_category(
            crate::doctor::Category::Services,
            &checked(service),
            "A service run on a schedule",
            verdict,
        )
    };
    let passing = finding("recyclarr", crate::doctor::Verdict::Pass { note: None });
    let report = crate::model::DoctorReport {
        overall: crate::doctor::Overall::Broken,
        findings: vec![
            finding(
                "configarr",
                crate::doctor::Verdict::Fail(problem.with_detail("one")),
            ),
            passing.clone(),
        ],
        rehearsed: false,
    };
    let crate::app::Outcome::Doctor(keyed) = crate::app::Outcome::Doctor(report).for_a_key() else {
        unreachable!("a doctor report stays one");
    };
    let [failing, kept] = keyed.findings.as_slice() else {
        unreachable!("both findings kept: {keyed:?}");
    };
    assert!(
        matches!(&failing.verdict, crate::doctor::Verdict::Fail(problem) if problem.detail.is_none()),
        "{failing:?}"
    );
    assert_eq!(*kept, passing);
}

#[test]
fn a_key_reads_each_service_without_the_lines_its_last_run_wrote() {
    let service = crate::model::ScheduledService {
        id: "configarr".to_owned(),
        name: "Configarr".to_owned(),
        running: false,
        fired: true,
        health: crate::model::RunHealth::Failed,
        last: Some(ran(Some(1), &["a line it wrote"])),
        skipped: 0,
    };

    let read = super::unlogged(vec![service.clone()]);

    assert_eq!(
        read,
        vec![crate::model::ScheduledService {
            last: Some(ran(Some(1), &[])),
            ..service
        }]
    );
}

#[test]
fn a_key_reads_a_run_and_a_status_without_the_lines_and_anything_else_as_it_was() {
    let report = crate::model::RunReport {
        service: "configarr".to_owned(),
        rehearsed: false,
        due: true,
        ran: Some(ran(Some(0), &["a line it wrote"])),
        skipped: 0,
        held: None,
    };
    let status = crate::model::StatusReport {
        forms: Vec::new(),
        active_forms: Vec::new(),
        filtered: Vec::new(),
        waiting: Vec::new(),
        marked: Vec::new(),
        nonconforming: Vec::new(),
        low: Vec::new(),
        condition: crate::docker::Condition::Active,
        services: Vec::new(),
        undeclared: Vec::new(),
        scheduled: vec![crate::model::ScheduledService {
            id: "configarr".to_owned(),
            name: "Configarr".to_owned(),
            running: false,
            fired: true,
            health: crate::model::RunHealth::Succeeded,
            last: Some(ran(Some(0), &["a line it wrote"])),
            skipped: 0,
        }],
        since_restore: None,
        owed: Vec::new(),
        disturbs: crate::model::Disturbances::all(std::time::Duration::ZERO),
    };
    let other =
        crate::app::Outcome::Preview(crate::stack::closure::Plan::one("configarr", "notify"));

    let crate::app::Outcome::Ran(ran_keyed) = crate::app::Outcome::Ran(report).for_a_key() else {
        unreachable!("a run stays one");
    };
    let crate::app::Outcome::Status(status_keyed) = crate::app::Outcome::Status(status).for_a_key()
    else {
        unreachable!("a status stays one");
    };

    assert_eq!(ran_keyed.ran.map(|one| one.log), Some(Vec::new()));
    assert_eq!(
        status_keyed
            .scheduled
            .into_iter()
            .map(|one| one.last.map(|last| last.log))
            .collect::<Vec<_>>(),
        vec![Some(Vec::new())]
    );
    assert_eq!(other.clone().for_a_key(), other);
}

#[test]
fn what_is_installed_reaches_a_key_with_each_mark_and_none_of_its_detail() {
    use crate::app::Outcome;
    use crate::plugin::{Installs, Mark, Stands};
    let marked = |stands: Stands, proofs| {
        let mut one = crate::test_support::an_installed("guard", Vec::new());
        one.mark(vec![Mark {
            plugin: None,
            service: "tunnel".to_owned(),
            stands,
            proofs,
        }]);
        Outcome::Plugins(Installs {
            installed: vec![one],
            ..Installs::default()
        })
    };
    let detailed = marked(
        Stands::Running {
            because: Some("busy".to_owned()),
        },
        Some(Vec::new()),
    );
    assert_eq!(
        detailed.for_a_key(),
        marked(Stands::Running { because: None }, None)
    );
}

/// **What a service that did not stay up wrote is the operator's alone**: a key and a member are
/// told which service it is and none of its lines.
#[test]
fn a_start_reaches_a_key_and_a_member_without_what_a_service_that_fell_wrote() {
    use crate::app::Outcome;
    let mut started = crate::app::boot::nothing_started("");
    started.down = vec![crate::model::Down {
        service: "server".to_owned(),
        name: "The server".to_owned(),
        how: crate::model::Fell::Stopped,
        said: vec!["a line it wrote".to_owned()],
        because: None,
    }];
    let started = Outcome::from(started);
    let told = |outcome: Outcome| {
        let Outcome::Lifecycle(report) = outcome else {
            unreachable!("a start stays one");
        };
        report
            .down
            .into_iter()
            .map(|one| (one.service, one.said.len()))
            .collect::<Vec<_>>()
    };

    assert_eq!(told(started.clone()), [("server".to_owned(), 1)]);
    assert_eq!(
        told(started.clone().for_a_key()),
        [("server".to_owned(), 0)]
    );
    assert_eq!(
        told(started.for_household().outcome),
        [("server".to_owned(), 0)]
    );
}

/// **What a service in trouble said for itself is the operator's alone**: a key is told the
/// finding, and none of its lines.
#[test]
fn a_doctor_finding_reaches_a_key_without_what_its_service_said() {
    let mut finding = crate::doctor::Finding::in_category(
        crate::doctor::Category::Services,
        "services.server",
        "The server",
        crate::doctor::Verdict::Pass { note: None },
    );
    finding.said = Some("a line it wrote".to_owned());
    let report = crate::app::Outcome::Doctor(crate::model::DoctorReport {
        overall: crate::doctor::Overall::Degraded,
        findings: vec![finding],
        rehearsed: false,
    });
    let said = |outcome: crate::app::Outcome| {
        let crate::app::Outcome::Doctor(report) = outcome else {
            unreachable!("a doctor report stays one");
        };
        report
            .findings
            .into_iter()
            .map(|one| (one.check, one.said))
            .collect::<Vec<_>>()
    };
    let check = "services.server".to_owned();

    assert_eq!(
        said(report.clone()),
        [(check.clone(), Some("a line it wrote".to_owned()))]
    );
    assert_eq!(said(report.for_a_key()), [(check, None)]);
}
