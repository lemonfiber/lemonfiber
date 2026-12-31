use std::sync::Arc;

use lemonfiber_fixtures::hosting::Hosting as Fake;
use lemonfiber_fixtures::machine::Woken;
use lemonfiber_fixtures::ports::Stopped;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::Reporting;

use super::{guard, Check, ReturnCheck, Verdict, WakingCheck};
use crate::app::{boot, Ctx};
use crate::config::paths::{BOOT, WAKES};
use crate::doctor::{Category, Finding, Narrowing};
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::hosting::{Held, Manager, Standing};
use crate::ports::Host;
use crate::test_support::{a_context, Holds as _};

/// The moment of each reading below, and when this machine last started.
const NOW: u64 = 1_800_000_000;
const BOOTED: u64 = NOW - 90_000;

/// A machine holding `held` under `name`, with `records` beside its settings and these
/// services running.
fn machine(
    case: &str,
    (name, held): (&str, Held),
    records: &[(&str, String)],
    running: &[&str],
) -> Ctx {
    let scratch = Scratch::named(&format!("doctor-waking-{case}"));
    for (at, text) in records {
        let at = scratch.join(at);
        let _ = std::fs::create_dir_all(at.parent().unwrap_or(&at));
        assert!(std::fs::write(at, text).is_ok());
    }
    let manager = Fake::holding(Manager::Systemd, name, held);
    let mut ctx = a_context()
        .engine(Arc::new(Reporting::holding(
            running,
            Lifecycle::Running,
            Health::None,
        )))
        .build()
        .with_hosting(manager as Arc<dyn Host>)
        .with_started(Arc::new(Woken {
            at: Some(BOOTED),
            awake: Some(90_000),
            away: Ok(0),
        }));
    ctx.seams.clock = Stopped::at(NOW);
    ctx.settings.env_file = Some(scratch.join(".env"));
    ctx.holding(scratch)
}

/// The one finding the two checks of `ctx` make between them, each answering to its name.
async fn one(ctx: &Ctx) -> Finding {
    let checks: [Box<dyn Check>; 2] = [
        Box::new(WakingCheck::new(ctx.clone())),
        Box::new(ReturnCheck::new(ctx.clone())),
    ];
    let mut found = Vec::new();
    for check in &checks {
        assert_eq!(check.category(), Category::Services);
        let made = check.run().await;
        for finding in &made {
            let alone = Narrowing::parse(&finding.check);
            assert!(alone.is_some_and(|alone| alone.runs(check.as_ref()) && alone.keeps(finding)));
        }
        found.extend(made);
    }
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

/// The code, summary, detail and remedy's command a finding warns with, where it warns.
fn warned(finding: &Finding) -> Option<(&str, String, String, String)> {
    let Verdict::Warn(problem) = &finding.verdict else {
        return None;
    };
    Some((
        problem.code.as_str(),
        problem.summary.clone(),
        problem.detail.clone().unwrap_or_default(),
        problem
            .remedies
            .iter()
            .filter_map(|remedy| remedy.detail.clone())
            .collect::<Vec<_>>()
            .join("; "),
    ))
}

/// Where the record of `job` is kept, beside the settings.
fn record(job: &str) -> String {
    format!("{WAKES}/{job}.json")
}

/// A record of a wake completed `ago` seconds ago, and why the last came to nothing.
fn woke(ago: u64) -> String {
    let (at, awake) = (NOW - ago, 90_000 - ago);
    format!(
        "{{\"completed\":{{\"at\":{at},\"awake\":{awake}}},\
         \"missed\":{{\"at\":{NOW},\"why\":\"It was full.\"}}}}"
    )
}

#[tokio::test]
async fn a_running_job_that_stopped_waking_is_named_with_since_when_why_and_how_to_start_it() {
    let record = record("metrics");
    let installed = || ("metrics", Fake::installed("metrics", Standing::Running));

    let late = machine("late", installed(), &[(&record, woke(10_800))], &[]);
    let finding = one(&late).await;
    assert_eq!(finding.check, "hosting.metrics");
    let (code, summary, detail, command) = warned(&finding).unwrap_or_default();
    assert_eq!(code, "HOST-9");
    let since = crate::instant::Instant::from_seconds(NOW - 10_800).said();
    assert!(
        summary.contains("metrics") && summary.contains(&since),
        "{summary}"
    );
    assert_eq!(detail, "It was full.");
    assert_eq!(command, "lemonfiber hosting install metrics");

    let fine = machine("fine", installed(), &[(&record, woke(60))], &[]);
    assert!(matches!(one(&fine).await.verdict, Verdict::Pass { .. }));

    let begun = format!("{{\"started\":{{\"at\":{BOOTED},\"awake\":1}}}}");
    let never = machine("never", installed(), &[(&record, begun)], &[]);
    let finding = one(&never).await;
    let (code, summary, detail, _) = warned(&finding).unwrap_or_default();
    assert_eq!(code, "HOST-9");
    assert!(summary.contains("since it started"), "{summary}");
    assert_eq!(detail, "");
}

#[tokio::test]
async fn a_job_whose_wakes_cannot_be_told_is_unverified() {
    let installed = ("metrics", Fake::installed("metrics", Standing::Unsaid));
    let unread = machine(
        "unread",
        installed,
        &[(&record("metrics"), "{\"started\"".to_owned())],
        &[],
    );
    assert!(matches!(
        one(&unread).await.verdict,
        Verdict::Unverified { ref reason, .. } if reason.contains("cannot be read")
    ));
}

#[tokio::test]
async fn an_installed_job_that_does_not_run_is_warned_about_once_and_never_as_late() {
    for (case, held) in [
        ("stopped", Fake::installed("metrics", Standing::Stopped)),
        ("orphaned", Fake::orphaned("metrics")),
    ] {
        let ctx = machine(
            case,
            ("metrics", held),
            &[(&record("metrics"), woke(10_800))],
            &[],
        );
        let finding = one(&ctx).await;
        let (code, summary, detail, command) = warned(&finding).unwrap_or_default();
        assert_eq!(code, "HOST-10", "{case}");
        assert!(summary.contains("is not running"), "{summary}");
        assert_eq!(detail, "It was full.");
        assert_eq!(command, "lemonfiber hosting install metrics");
    }
}

#[tokio::test]
async fn a_job_that_is_not_installed_is_not_spoken_of() {
    let ctx = machine("absent", ("metrics", Held::absent()), &[], &[]);
    assert!(WakingCheck::new(ctx.clone()).run().await.is_empty());
    assert!(ReturnCheck::new(ctx.clone()).run().await.is_empty());
    let nowhere = ctx.with_hosting(Fake::unsupported() as Arc<dyn Host>);
    assert!(WakingCheck::new(nowhere).run().await.is_empty());
}

#[tokio::test]
async fn a_clock_that_ended_because_no_period_is_arranged_ended_as_it_should() {
    let stopped = || ("expiring", Fake::installed("expiring", Standing::Stopped));
    let withdrawn = machine("withdrawn", stopped(), &[], &[]);
    assert!(matches!(
        one(&withdrawn).await.verdict,
        Verdict::Pass { note: Some(ref note) } if note.contains("no period is arranged")
    ));

    let arranged = machine("arranged", stopped(), &[], &[]);
    let agreed = crate::asking::Expiry::agreed_to(30, None);
    assert!(crate::app::arrangement::keep(&arranged, &agreed).is_ok());
    let finding = one(&arranged).await;
    assert_eq!(warned(&finding).map(|said| said.0), Some("HOST-10"));
}

/// What a run at this boot came to, as it is kept.
fn came_to(outcome: &str, not_back: &str) -> String {
    format!(
        "{{\"at\":{BOOTED},\"verified\":{{\"against\":{BOOTED},\"at\":{BOOTED},\
         \"outcome\":\"{outcome}\",\"not_back\":[{not_back}],\
         \"tunnel\":{{\"state\":\"not-checked\"}},\"said\":\"the stack would not start\"}}}}"
    )
}

/// Why a run at this boot started nothing, as it is kept.
fn declined(why: &str) -> String {
    format!("{{\"declined\":{{\"against\":{BOOTED},\"said\":\"{why}\"}}}}")
}

/// What a case is named, what is kept, which services run, and why the doctor warns.
type Case<'a> = (&'a str, Option<&'a String>, &'a [&'a str], Option<&'a str>);

#[tokio::test]
async fn a_stack_that_did_not_come_back_is_warned_about_until_it_runs() {
    let boot = |standing| ("boot", Fake::installed("boot", standing));
    let failed = came_to("failed", "");
    let part = came_to("waiting-for-install", "\"sonarr\"");
    let engine = declined(boot::ENGINE_NEVER_CAME);
    let purpose = declined("the stack was stopped on purpose");
    let passed = came_to("passed", "");
    let cases: [Case; 8] = [
        ("failed", Some(&failed), &[], Some("would not start")),
        ("failed-since-up", Some(&failed), &["jellyfin"], None),
        ("part", Some(&part), &["jellyfin"], Some("would not start")),
        ("part-since-up", Some(&part), &["sonarr"], None),
        ("engine", Some(&engine), &[], Some("engine never answered")),
        ("on-purpose", Some(&purpose), &[], None),
        ("untried", None, &[], Some("nothing tried to start it")),
        ("passed", Some(&passed), &[], None),
    ];
    for (case, kept, running, why) in cases {
        let records: Vec<(&str, String)> =
            kept.map(|text| (BOOT, text.clone())).into_iter().collect();
        let ctx = machine(
            &format!("boot-{case}"),
            boot(Standing::Stopped),
            &records,
            running,
        );
        let finding = one(&ctx).await;
        assert_eq!(finding.check, boot::CHECK);
        match why {
            None => assert!(matches!(finding.verdict, Verdict::Pass { .. }), "{case}"),
            Some(why) => {
                let (code, _, detail, command) = warned(&finding).unwrap_or_default();
                assert_eq!(code, "HOST-11", "{case}");
                assert!(detail.contains(why), "{case}: {detail}");
                assert_eq!(command, "lemonfiber up");
            }
        }
    }
}

/// A stack that came back passes, and what did not follow its start is named beside it; one
/// that did not and runs since is not said to have come back.
#[tokio::test]
async fn a_stack_that_came_back_names_what_did_not_follow_its_start() {
    let step = "\"unsettled\":[{\"step\":\"The proxy's routes\",\"why\":\"it did not answer\",\
                \"remedy\":{\"action\":\"Try it again\",\"detail\":\"lemonfiber seed\",\
                \"by_hand\":false}}],\"said\"";
    for outcome in ["passed", "failed"] {
        let kept = came_to(outcome, "").replace("\"said\"", step);
        let boot = ("boot", Fake::installed("boot", Standing::Stopped));
        let name = format!("boot-unsettled-{outcome}");
        let ctx = machine(&name, boot, &[(BOOT, kept)], &["jellyfin"]);

        let verdict = one(&ctx).await.verdict;

        assert!(
            matches!(&verdict, Verdict::Pass { note: Some(note) }
                if note.contains("The proxy's routes")
                    && note.contains("lemonfiber boot says why")
                    && !note.contains("came back")),
            "{verdict:?}"
        );
    }
}

#[tokio::test]
async fn a_boot_still_going_or_not_to_be_told_is_not_a_failed_one() {
    let going = machine(
        "boot-going",
        ("boot", Fake::installed("boot", Standing::Running)),
        &[],
        &[],
    );
    assert!(matches!(one(&going).await.verdict, Verdict::Pass { .. }));

    let stopped = || ("boot", Fake::installed("boot", Standing::Stopped));
    let damaged = [(BOOT, "{\"at\"".to_owned())];
    let unread = machine("boot-unread", stopped(), &damaged, &[]);
    assert!(matches!(
        one(&unread).await.verdict,
        Verdict::Unverified { .. }
    ));
    let unsaid = machine("boot-unsaid", stopped(), &[], &[]).with_started(Arc::new(Woken {
        at: None,
        awake: None,
        away: Ok(0),
    }));
    assert!(matches!(
        one(&unsaid).await.verdict,
        Verdict::Unverified { .. }
    ));

    let gone = machine("boot-gone", ("boot", Fake::orphaned("boot")), &[], &[]);
    let finding = one(&gone).await;
    assert_eq!(warned(&finding).map(|said| said.0), Some("HOST-10"));

    let mut unheard = machine("boot-unheard", stopped(), &[], &["jellyfin"]);
    unheard.seams.engine = Arc::new(Reporting::absent());
    let finding = one(&unheard).await;
    assert_eq!(warned(&finding).map(|said| said.0), Some("HOST-11"));
}

/// A machine with a data location that hosts nothing.
fn unwatched(case: &str) -> Ctx {
    let mut ctx = machine(case, ("metrics", Held::absent()), &[], &[]);
    ctx.settings.data_root = Some(std::path::PathBuf::from("/srv/media"));
    ctx
}

/// The note a finding passes with.
fn noted(finding: &Finding) -> &str {
    match &finding.verdict {
        Verdict::Pass { note: Some(note) } => note,
        _ => "",
    }
}

#[tokio::test]
async fn what_does_not_happen_without_the_guard_is_said_as_information() {
    let mut ctx = unwatched("unwatched");
    ctx.stack = crate::test_support::nowhere();
    let finding = one(&ctx).await;
    assert_eq!(finding.check, "hosting.watch");
    let note = noted(&finding);
    assert!(
        note.starts_with("If your data drive goes, nothing stops the stack"),
        "{note}"
    );
    assert!(
        note.ends_with("lemonfiber hosting install watch <form>"),
        "{note}"
    );
    for not_here in ["VPN", "Subtitles", "queue heal"] {
        assert!(!note.contains(not_here), "{note}");
    }

    let mut returning = crate::autostart::run::load(&ctx);
    returning.started(&["library".to_owned(), "tv".to_owned()]);
    crate::autostart::run::save(&ctx, &returning);
    assert!(noted(&one(&ctx).await).ends_with("hosting install watch library tv"));

    let hosted = Fake::installed("watch", Standing::Running);
    let guarded =
        ctx.with_hosting(Fake::holding(Manager::Systemd, "watch", hosted) as Arc<dyn Host>);
    let finding = one(&guarded).await;
    assert!(!noted(&finding).contains("nothing stops the stack"));
}

#[tokio::test]
async fn what_the_stack_and_the_settings_add_to_it_is_said_too() {
    let ctx = unwatched("unwatched-whole");
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let on = crate::config::STUCK_SEARCH_AGAIN_KEY;
    assert!(crate::config::store::set(&env, on, "true").is_ok());
    crate::test_support::adapted::parts_recorded(&ctx);
    let unset = noted(&one(&ctx).await).to_owned();
    assert!(!unset.contains("VPN"), "no tunnel is set up: {unset}");
    let mut register = crate::plugin::Register::empty();
    let tunnel = crate::test_support::contracted("tunnel", "tunnel", guard::CAPABILITY);
    let others = crate::test_support::adapted::installed_parts()
        .into_iter()
        .filter(|one| one.plugin != "gluetun");
    for one in others.chain([tunnel]) {
        assert!(register.record(one).is_ok());
    }
    let kept = crate::app::plugins::kept_at(&ctx);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());

    let finding = one(&ctx).await;

    let note = noted(&finding);
    for said in ["VPN", "Subtitles of titles you delete", "queue heal"] {
        assert!(note.contains(said), "{said}: {note}");
    }
}

#[tokio::test]
async fn a_yes_to_starting_with_the_machine_that_installed_nothing_is_said() {
    let ctx = machine("yes", ("metrics", Held::absent()), &[], &[]);
    let answered = |yes: bool| {
        let returning = crate::autostart::run::load(&ctx).answering(yes);
        crate::autostart::run::save(&ctx, &returning);
    };
    answered(false);
    assert!(ReturnCheck::new(ctx.clone()).run().await.is_empty());

    answered(true);
    let finding = one(&ctx).await;

    assert_eq!(finding.check, boot::CHECK);
    assert!(
        matches!(&finding.verdict, Verdict::Unverified { reason, remedy }
            if reason.contains("nothing of lemonfiber's runs then")
                && remedy.detail.as_deref() == Some("lemonfiber hosting install boot")),
        "{:?}",
        finding.verdict
    );
}
