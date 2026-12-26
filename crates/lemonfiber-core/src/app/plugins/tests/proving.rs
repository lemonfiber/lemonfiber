//! Starting a plugin's service and asking its proofs before it is kept.

use super::*;

/// What the proofs on a report came to, in the order they were declared.
pub(super) fn verdicts(
    outcome: Result<Installs, Box<crate::error::Problem>>,
) -> Vec<Option<Verdict>> {
    report(outcome)
        .and_then(|one| one.install)
        .map(|one| one.proofs.into_iter().map(|proof| proof.came_to).collect())
        .unwrap_or_default()
}

/// A refusal's own code and the code of whatever it carries underneath it.
pub(super) fn beneath(outcome: Result<Installs, Box<crate::error::Problem>>) -> (String, String) {
    outcome
        .err()
        .map(|problem| {
            (
                problem.code.to_string(),
                problem
                    .cause
                    .map(|cause| cause.code.to_string())
                    .unwrap_or_default(),
            )
        })
        .unwrap_or_default()
}

/// The whole of what a proof buys: the plugin's own service is started, asked what
/// the manifest said it would answer, and recorded as installed only once it has
/// answered it.
#[tokio::test]
async fn a_plugin_whose_proof_holds_is_started_asked_and_then_recorded() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("proved", runner.clone(), answering(200));

    assert_eq!(
        counted(installing(&ctx, &source("proved", PROVING)).await),
        Some(1)
    );
    assert!(runner.ran("up"), "its own service was started");
    assert!(
        !runner.ran("rm"),
        "and nothing was taken back off the machine"
    );
}

/// A plugin waits for its forms: none of them running here, its service is started to prove
/// it, then stopped once it is installed.
#[tokio::test]
async fn a_plugin_none_of_whose_forms_run_is_stopped_once_installed_and_awaits_them() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("awaits", runner.clone(), answering(200));

    let install =
        report(installing(&ctx, &source("awaits", PROVING)).await).and_then(|one| one.install);

    assert_eq!(
        install
            .as_ref()
            .map(|one| (one.recorded, one.awaits.clone())),
        Some((true, vec!["library".to_owned()]))
    );
    assert!(runner.ran("up"), "its own service was started to prove it");
    assert!(
        runner.ran("stop"),
        "and stopped again once it was installed"
    );
    assert!(!runner.ran("rm"), "and left on the machine");
}

/// A plugin one of whose forms already runs here is left running once installed, and
/// awaits nothing.
#[tokio::test]
async fn a_plugin_whose_form_runs_here_is_left_running_and_awaits_nothing() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = proving("awaits-running", runner.clone(), answering(200));
    let library: Vec<String> = ctx
        .stack
        .checked_manifest(ctx.today())
        .ok()
        .and_then(|manifest| {
            crate::stack::closure::resolve(
                &manifest,
                &["library".to_owned()],
                ctx.settings.protocols,
            )
            .ok()
        })
        .map(|plan| plan.services)
        .unwrap_or_default();
    let held: Vec<&str> = library.iter().map(String::as_str).collect();
    ctx.seams.engine = Arc::new(crate::test_support::Reporting::holding(
        &held,
        crate::ports::docker::Lifecycle::Running,
        crate::ports::docker::Health::Healthy,
    ));

    let install = report(installing(&ctx, &source("awaits-running", PROVING)).await)
        .and_then(|one| one.install);

    assert_eq!(
        install
            .as_ref()
            .map(|one| (one.recorded, one.awaits.clone())),
        Some((true, Vec::new()))
    );
    assert!(!held.is_empty());
    assert!(!runner.ran("stop"), "nothing was stopped");
}

/// A plugin that would not stop once installed stays recorded and is said to await nothing,
/// since nothing was stopped for its forms to start again.
#[tokio::test]
async fn a_plugin_that_will_not_stop_once_installed_awaits_nothing() {
    let runner = Keyed::answering(
        vec![("stop", Ok(engine_refused("no such container")))],
        Ok(spoke("")),
    );
    let ctx = proving("awaits-unstopped", runner.clone(), answering(200));

    let install = report(installing(&ctx, &source("awaits-unstopped", PROVING)).await)
        .and_then(|one| one.install);

    assert_eq!(
        install
            .as_ref()
            .map(|one| (one.recorded, one.awaits.clone())),
        Some((true, Vec::new()))
    );
    assert!(runner.ran("stop"));
}

/// The whole of what the second half of an install buys. The plugin's own proofs
/// held — its service answered exactly what the manifest said it would — and the
/// stack was still taken back, because a check that was passing before the install
/// is failing after it.
///
/// **A differential attributes by time rather than by cause, and that is
/// deliberate.** Nothing here can prove the install is what broke the engine check,
/// and neither can an operator's machine. What it can say is that the check held
/// before and does not now, which is the honest claim and the one worth acting on.
#[tokio::test]
async fn a_plugin_that_holds_its_own_proofs_and_breaks_the_stack_is_still_put_back() {
    let ctx = proving("collateral", losing("version"), answering(200));

    let install =
        report(installing(&ctx, &source("collateral", PROVING)).await).and_then(|one| one.install);
    assert_eq!(
        install
            .as_ref()
            .map(|one| came_to(one.proofs.first().and_then(|proof| proof.came_to.as_ref())))
            .as_deref(),
        Some("passed"),
        "the plugin answered its own proof"
    );
    assert_eq!(
        install.as_ref().map(|one| one.recorded),
        Some(false),
        "and is not recorded as installed"
    );
    let broke: Vec<String> = install
        .as_ref()
        .and_then(|one| one.verified.as_ref())
        .map(|checked| {
            checked
                .broke
                .iter()
                .map(|one| one.now.check.clone())
                .collect()
        })
        .unwrap_or_default();
    assert!(
        broke.iter().any(|check| check == "environment.engine"),
        "the check that changed is named: {broke:?}"
    );
    assert!(
        install
            .as_ref()
            .and_then(|one| one.reversed.as_ref())
            .is_some(),
        "and the install went back"
    );
    assert!(!project_of(&ctx).exists(), "so what it wrote is gone again");
}

/// A check that could no longer be told either way is reported and the install
/// still stands. *I could not tell* is not *it is still broken*, and an install
/// reversed on it would be punishing a plugin for something nobody established.
#[tokio::test]
async fn a_check_nothing_could_establish_is_reported_rather_than_held_against_it() {
    let ctx = proving("unsettled", losing("compose"), answering(200));

    let install =
        report(installing(&ctx, &source("unsettled", PROVING)).await).and_then(|one| one.install);
    let checked = install.as_ref().and_then(|one| one.verified.as_ref());
    assert!(
        checked.is_some_and(|one| one
            .unsettled
            .iter()
            .any(|changed| changed.now.check == "environment.compose")),
        "what could not be told is said out loud"
    );
    assert!(
        checked.is_some_and(crate::plugin::Verification::held),
        "and it does not stop the install"
    );
    assert_eq!(
        install.as_ref().map(|one| one.recorded),
        Some(true),
        "which is to say the plugin is installed"
    );
}

/// An install the stack was fine with says so, rather than saying nothing. A run
/// that reported no verification at all would leave a reader unable to tell a
/// clean reading from a reading nobody took.
#[tokio::test]
async fn an_install_the_stack_was_fine_with_says_the_checks_found_nothing() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("unbroken", runner, answering(200));

    let checked = report(installing(&ctx, &source("unbroken", PROVING)).await)
        .and_then(|one| one.install)
        .and_then(|one| one.verified);
    assert!(
        checked
            .as_ref()
            .is_some_and(crate::plugin::Verification::held),
        "the checks were taken and nothing was worse for it"
    );
    assert!(
        checked.is_some_and(|one| one.broke.is_empty() && one.unsettled.is_empty()),
        "on a machine every fake answers the same way twice"
    );
}

/// A rehearsal takes no reading at all, and says nothing about one. A heading
/// saying the checks found nothing would be a claim about a reading that never
/// happened.
#[tokio::test]
async fn a_rehearsal_reports_no_verification_because_it_took_none() {
    let ctx = rehearsing("unchecked");

    assert!(
        report(installing(&ctx, &source("unchecked", PROVING)).await)
            .and_then(|one| one.install)
            .is_some_and(|one| one.verified.is_none())
    );
}

/// **A plugin's own contributed rows do not gate its own install, deliberately.**
/// The register is written last, so the second reading of the stack's checks does
/// not hold this plugin's rows — and it must not. What a contributed row says is
/// an ongoing fact about a service an operator is running; a freshly installed one
/// very often has nothing in it yet, and an install reversed for that would refuse
/// every plugin whose first row is *is there anything in here*. What gates the
/// install is what the plugin declared as a proof, which is the field that exists
/// for saying so.
#[tokio::test]
async fn a_plugins_own_contributed_row_does_not_gate_its_own_install() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving(
        "contributing",
        runner,
        Fake::by_path(vec![
            (
                "/api/v1/libraries",
                lemonfiber_fixtures::http::Answer::reply(200, "[]"),
            ),
            (
                "/api/v1/claim",
                lemonfiber_fixtures::http::Answer::reply(500, "no"),
            ),
        ]),
    );

    let install = report(installing(&ctx, &source("contributing", CONTRIBUTING)).await)
        .and_then(|one| one.install);
    assert_eq!(
        install.as_ref().map(|one| one.recorded),
        Some(true),
        "the plugin holds its own proof and is installed"
    );
    assert!(
        install
            .as_ref()
            .and_then(|one| one.verified.as_ref())
            .is_some_and(crate::plugin::Verification::held),
        "and the row it contributes is not among what the stack was asked"
    );
    assert!(
        install.is_some_and(|one| one
            .would
            .contributions
            .iter()
            .any(|row| row.id == "komga:claimed" && row.service.as_deref() == Some("komga"))),
        "though the record keeps it, with the service it asks already settled"
    );
}

/// The verdict is on the report, and so is what it was reached against — because a
/// verdict against a recording the author shipped and one against the service on
/// this machine are not the same claim, and a reader handed one has nothing else in
/// the document to tell them apart.
#[tokio::test]
async fn the_report_carries_the_verdict_and_says_it_was_the_service_that_answered() {
    let ctx = proving(
        "against",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    let shown =
        report(installing(&ctx, &source("against", PROVING)).await).and_then(|one| one.install);

    assert_eq!(
        shown.as_ref().and_then(|one| one.against),
        Some(crate::plugin::Evidence::Service)
    );
    let stated: Vec<Option<Verdict>> = shown
        .map(|one| one.proofs.into_iter().map(|proof| proof.came_to).collect())
        .unwrap_or_default();
    assert_eq!(came_to(stated.first().and_then(Option::as_ref)), "passed");
    assert!(
        why(stated.first().and_then(Option::as_ref)).is_empty(),
        "a proof that held carries no reason, because nothing stopped it"
    );
}

/// A proof declared to fail on a recording is held to its expectation as written when
/// the install asks the service: the declaration is about that recording alone.
#[tokio::test]
async fn a_proof_declared_to_fail_on_a_recording_is_held_to_its_expectation_live() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("declared-live", runner, answering(503));
    let declaring = PROVING.replacen(
        "expect  = { status = 200, json_array_min = 0 }\n",
        "expect  = { status = 200, json_array_min = 0 }\nexpected = [{ fixture = \"fixtures/starting.json\", \
         verdict = \"fails\", constraint = \"status\", reason = \"Recorded while it started.\" }]\n",
        1,
    );
    assert_ne!(
        declaring, PROVING,
        "the fixture no longer says what its proof expects"
    );

    let outcome = installing(&ctx, &source("declared-live", &declaring)).await;
    assert_eq!(
        came_to(verdicts(outcome).first().and_then(Option::as_ref)),
        "failed"
    );
}

/// A proof the service refuses stops the install, and the install goes back: the
/// container comes off the machine and every file it wrote is removed.
#[tokio::test]
async fn a_proof_the_service_refuses_puts_the_whole_install_back() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("refuted", runner.clone(), answering(503));

    let outcome = installing(&ctx, &source("refuted", PROVING)).await;
    assert_eq!(
        came_to(verdicts(outcome).first().and_then(Option::as_ref)),
        "failed"
    );

    assert!(runner.ran("rm"), "its container came off the machine");
    assert!(
        !project_of(&ctx).exists(),
        "and the project it wrote is gone"
    );
    assert_eq!(
        counted(reading(&ctx).await),
        Some(0),
        "and nothing is installed"
    );
}

/// The reversal is the rollback layer's, reported in the rollback layer's own
/// shape: what went back, and what did not with the reason each is standing.
#[tokio::test]
async fn what_a_failed_install_put_back_is_reported_as_the_reversal_it_was() {
    let ctx = proving(
        "reversed",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(503),
    );
    let put_back = report(installing(&ctx, &source("reversed", PROVING)).await)
        .and_then(|one| one.install)
        .and_then(|one| one.reversed);

    let put_back = put_back.unwrap_or_default();
    assert!(!put_back.reversed.is_empty(), "what went back is named");
    assert!(put_back.left.is_empty(), "and nothing was left standing");
    assert!(put_back
        .reversed
        .iter()
        .any(|undo| undo.target.ends_with(crate::project::FILE)));
}

/// A service that never answers is unproven rather than refuted, and the install
/// goes back all the same. What it is called and what it costs are two decisions:
/// nothing answered, so nothing was established, and installing over that would
/// report an install as complete on the strength of a question nobody answered.
#[tokio::test]
async fn a_service_that_never_answers_is_unproven_and_the_install_still_goes_back() {
    let ctx = proving(
        "silent",
        Arc::new(Recording::answering(Ok(spoke("")))),
        Fake::silent(),
    );

    let outcome = installing(&ctx, &source("silent", PROVING)).await;
    assert_eq!(
        came_to(verdicts(outcome).first().and_then(Option::as_ref)),
        "unproven"
    );
    assert_eq!(counted(reading(&ctx).await), Some(0));
}

/// A service that has not answered *yet* is asked again. A container Compose has
/// just created is not a service that is listening, and an install that took the
/// first refusal would fail on every image that takes a moment to open its socket.
#[tokio::test(start_paused = true)]
async fn a_service_that_has_not_answered_yet_is_asked_again() {
    let http = Fake::by_path_in_turn(vec![(
        "/api/v1/libraries",
        vec![
            lemonfiber_fixtures::http::Answer::Silent,
            lemonfiber_fixtures::http::Answer::reply(200, "[]"),
        ],
    )]);
    let mut ctx = proving(
        "patient",
        Arc::new(Recording::answering(Ok(spoke("")))),
        http.clone(),
    );
    ctx.patience = std::time::Duration::from_secs(30);

    assert_eq!(
        counted(installing(&ctx, &source("patient", PROVING)).await),
        Some(1)
    );
    let asked = http
        .requests()
        .into_iter()
        .filter(|request| request.url.contains("/api/v1/libraries"))
        .count();
    assert_eq!(asked, 2, "the proof was asked twice");
}

/// A proof of a service that publishes no port is unproven naming it, because
/// there is nowhere to ask rather than somewhere to guess.
#[tokio::test]
async fn a_proof_of_a_service_with_no_port_has_nowhere_to_ask() {
    let unpublished = PROVING.replace("port        = 25600\n", "");
    let unpublished = unpublished.replace("bind        = \"lan\"\n", "");
    let ctx = proving(
        "unpublished",
        Arc::new(Recording::answering(Ok(spoke("")))),
        Fake::silent(),
    );

    let stated = verdicts(installing(&ctx, &source("unpublished", &unpublished)).await);
    assert_eq!(came_to(stated.first().and_then(Option::as_ref)), "unproven");
    assert!(why(stated.first().and_then(Option::as_ref)).contains("publishes no port"));
}

/// A rehearsal asks nothing, so it states the proofs with no verdict against them
/// and says nothing about what answered — which is a different fact from a proof
/// that was asked and established nothing.
#[tokio::test]
async fn a_rehearsed_install_states_its_proofs_and_asks_none_of_them() {
    let ctx = {
        let mut ctx = proving(
            "unasked",
            Arc::new(Recording::answering(Ok(spoke("")))),
            Fake::silent(),
        );
        ctx.dry_run = true;
        ctx
    };
    let shown =
        report(installing(&ctx, &source("unasked", PROVING)).await).and_then(|one| one.install);

    assert_eq!(shown.as_ref().and_then(|one| one.against), None);
    let stated: Vec<Option<Verdict>> = shown
        .map(|one| one.proofs.into_iter().map(|proof| proof.came_to).collect())
        .unwrap_or_default();
    assert_eq!(stated.len(), 1, "the proof it would run is stated");
    assert_eq!(came_to(stated.first().and_then(Option::as_ref)), "unasked");
}

/// A stack directory is where a plugin's container has to go, so a machine
/// without one is refused by name rather than installed half-way.
#[tokio::test]
async fn a_machine_with_no_stack_directory_refuses_the_install_naming_it() {
    let env_file = env_at("no-stack", &a_password());
    let ctx = a_context()
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: None,
            ..crate::config::Settings::default()
        })
        .over(crate::test_support::embedded())
        .build();
    assert_eq!(
        refusal(installing(&ctx, &source("no-stack", MANIFEST)).await),
        "PLUGIN-6"
    );
}

/// And a rehearsal on that same machine is refused in the same words, because a
/// rehearsal is the account the install then follows. One that answered here
/// would be describing an operation this machine cannot carry out, and the
/// operator would find that out on the run they thought they had checked. What
/// answers with no machine at all is `plugin claims`, which is a different
/// question.
#[tokio::test]
async fn a_rehearsal_is_refused_wherever_the_install_would_be() {
    let env_file = env_at("no-stack-rehearsed", &a_password());
    let mut ctx = a_context()
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: None,
            ..crate::config::Settings::default()
        })
        .over(crate::test_support::embedded())
        .build();
    ctx.dry_run = true;
    assert_eq!(
        refusal(installing(&ctx, &source("no-stack-rehearsed", MANIFEST)).await),
        "PLUGIN-6"
    );
}

/// A proof is put only where its path is a route on the service it asks.
///
/// The reader refuses any other path, so an install never reaches here with one;
/// this is the join itself, asked directly. The transport would answer the path
/// with what the proof expects, so a proof that had been put would have held.
#[tokio::test]
async fn a_proof_whose_path_is_not_a_route_on_its_service_is_never_put() {
    let ctx = proving(
        "unrouted",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    for path in ["@elsewhere:9000/api/v1/libraries", "api/v1/libraries"] {
        let text = PROVING.replace("/api/v1/libraries", path);
        let read = lemonfiber_plugin::Manifest::from_toml(&text);
        assert!(read.is_ok(), "the fixture reads: {read:?}");
        let Some(proof) = read
            .ok()
            .and_then(|manifest| manifest.proofs.into_iter().next())
        else {
            continue;
        };
        let now = ctx.seams.clock.now();
        let verdict = super::super::proving::answering(
            &ctx,
            proof
                .request
                .as_ref()
                .unwrap_or(&lemonfiber_plugin::Request {
                    method: String::new(),
                    path: String::new(),
                    accept: None,
                    varies: std::collections::BTreeMap::new(),
                    headers: std::collections::BTreeMap::new(),
                }),
            &proof.expect,
            "http://komga:25600",
            now,
        )
        .await;
        assert_eq!(came_to(Some(&verdict)), "unproven", "{path}");
        assert!(
            why(Some(&verdict)).contains("not a route"),
            "{path}: {verdict:?}"
        );
    }
}

/// A plugin whose project mounts a directory reached through a link is not started, and
/// the install is put back, saying why underneath.
#[cfg(unix)]
#[tokio::test]
async fn a_plugin_over_a_linked_directory_is_not_started_and_is_put_back() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("proving-linked", runner.clone(), answering(200));
    lemonfiber_fixtures::scratch::linked_away(
        &crate::app::project::directory(&ctx).unwrap_or_default(),
        "navidrome",
    );

    let refused = beneath(installing(&ctx, &source("proving-linked", PROVING)).await);

    assert_eq!(refused.1, "LIFE-11", "{refused:?}");
    assert!(!runner.ran("up"), "{:?}", runner.seen());
}

#[tokio::test]
async fn only_a_rehearsal_says_an_installed_guard_may_restart() {
    use crate::test_support::egress::{answering, guard, machine, ran};
    let ctx = machine(
        "proving-rehearsed",
        answering(lemonfiber_fixtures::http::Answer::reply(205, "")),
        ran(),
        true,
    );

    assert!(super::super::proving::rehearsed(&ctx, &guard(), false).is_some());
    assert_eq!(super::super::proving::rehearsed(&ctx, &guard(), true), None);
}

#[tokio::test]
async fn an_upstream_the_engine_will_not_start_again_fails_a_claim_taken_on_restart() {
    use crate::seed::run::owning::Restarts as _;
    let installed = crate::test_support::an_installed(
        "comics",
        vec![crate::test_support::a_placed("komga", &[], Some(25600))],
    );
    let Some(placed) = installed.services.first() else {
        unreachable!("the plugin places one service");
    };
    let adapter = lemonfiber_contract::Contracted::new(
        Fake::silent(),
        "http://127.0.0.1:8080".to_owned(),
        "komga".to_owned(),
        "the-key".to_owned(),
    );
    let stack = std::path::PathBuf::from("/srv/stack");
    for (runner, said) in [
        (
            Recording::answering(Ok(engine_refused("no such service"))),
            "refused to start it again: no such service",
        ),
        (
            Recording::answering(Err(crate::ports::process::Failure::NotFound {
                program: "docker".to_owned(),
            })),
            "docker was not found",
        ),
    ] {
        let ctx = a_context().runner(Arc::new(runner)).build();
        let restarted = super::super::proving::Restarted {
            ctx: &ctx,
            stack: &stack,
            installed: &installed,
            placed,
            adapter: &adapter,
        };
        let failed = restarted.restarted().await;
        assert!(
            matches!(&failed, Err(crate::ports::service::Failure::Refused { service, detail })
                if service == "komga" && detail.contains(said)),
            "{failed:?}"
        );
    }
}

/// A service is installed and started under whichever posture its manifest declares,
/// confined or standard: the posture is written, and never a reason to refuse.
#[tokio::test]
async fn a_service_is_installed_and_started_under_either_posture_and_never_refused_over_it() {
    use lemonfiber_manifest::container::Posture;
    for (posture, written) in [
        ("confined", Posture::Confined),
        ("standard", Posture::Standard),
    ] {
        let name = format!("posture-{posture}");
        let runner = Arc::new(Recording::answering(Ok(spoke(""))));
        let ctx = proving(&name, runner.clone(), answering(200));
        let declared = PROVING.replacen(
            "config_path = \"/app/data\"\n",
            &format!("config_path = \"/app/data\"\nposture     = \"{posture}\"\n"),
            1,
        );

        let installed = installing(&ctx, &source(&name, &declared)).await;

        assert!(
            installed.as_ref().is_ok_and(|report| {
                report
                    .installed
                    .iter()
                    .flat_map(|one| one.services.iter())
                    .any(|placed| placed.fields.posture == written)
            }),
            "{posture}: {installed:?}"
        );
        assert!(runner.ran("up"), "{posture}: its service was started");
    }
}

/// An installed plugin's service declaring egress is started with the egress written beside
/// it, and taken back off the machine with it.
#[tokio::test]
async fn an_installed_service_declaring_egress_starts_and_leaves_with_its_egress() {
    use lemonfiber_manifest::container::egressed::{Egress, Host};
    let mut lookup = crate::test_support::a_placed("lookup", &[], Some(5055));
    lookup.fields.egress = Some(Egress {
        hosts: vec![Host {
            host: "api.themoviedb.org".to_owned(),
            read_from: vec!["server/index.ts:186".to_owned()],
        }],
        opens: Vec::new(),
        read_at: None,
    });
    let installed = crate::test_support::an_installed("looking", vec![lookup]);
    let runner = crate::test_support::egress::ran();
    let ctx = crate::test_support::egress::recorded(
        "proving-egressed",
        installed.clone(),
        "lookup",
        Fake::silent(),
        runner.clone(),
        false,
    );
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    let _ = std::fs::write(directory.join(crate::fence::HELD), "192.168.1.20\n");

    assert_eq!(
        super::super::proving::up(&ctx, &installed, &directory, &[]).await,
        None
    );
    assert!(super::super::proving::removed(&ctx, &installed, &directory).await);

    let named = |verb: &str| {
        runner.seen().iter().any(|argv| {
            [verb, "lookup", "lookup-egress"]
                .iter()
                .all(|word| argv.iter().any(|said| said == word))
        })
    };
    assert!(named("up"), "{:?}", runner.seen());
    assert!(named("rm"), "{:?}", runner.seen());
}

/// An installed service running behind a fence, whether it declares one or is confined and
/// publishes a port, is started with that fence and taken back off the machine with it.
#[tokio::test]
async fn an_installed_service_behind_a_fence_starts_and_leaves_with_it() {
    use lemonfiber_manifest::container::{Network, Posture};
    let mut declared = crate::test_support::a_placed("lookup", &[], Some(5055));
    declared.fields.network = Some(Network {
        fenced: true,
        ..Network::default()
    });
    let mut confined = crate::test_support::a_placed("lookup", &[], Some(5055));
    confined.fields.posture = Posture::Confined;
    for (name, lookup) in [("declared", declared), ("confined", confined)] {
        let installed = crate::test_support::an_installed("looking", vec![lookup]);
        let runner = crate::test_support::egress::ran();
        let ctx = crate::test_support::egress::recorded(
            &format!("proving-fenced-{name}"),
            installed.clone(),
            "lookup",
            Fake::silent(),
            runner.clone(),
            false,
        );
        let directory = crate::app::project::directory(&ctx).unwrap_or_default();
        crate::test_support::fencing::kept(&ctx, &directory, &installed);

        assert_eq!(
            super::super::proving::up(&ctx, &installed, &directory, &[]).await,
            None,
            "{name}"
        );
        assert!(
            super::super::proving::removed(&ctx, &installed, &directory).await,
            "{name}"
        );

        for verb in ["up", "rm"] {
            assert!(
                runner.seen().iter().any(|argv| {
                    [verb, "lookup", "lookup-fence"]
                        .iter()
                        .all(|word| argv.iter().any(|said| said == word))
                }),
                "{name}: {verb}: {:?}",
                runner.seen()
            );
        }
    }
}

/// A service held back for a value only the operator gives is not started by its install,
/// and its proofs are not asked: the plugin is recorded with them owed.
#[tokio::test]
async fn a_service_held_back_is_not_started_and_its_proofs_are_owed() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("owed", runner.clone(), answering(200));
    let held = PROVING.replace(
        "[[proof]]",
        "[service.env]\nKOMGA_TOKEN = { setting = \"komga:token\", default = \"\", recorded_with = \
         \"0000\" }\n\n[[proof]]",
    );

    let outcome = installing(&ctx, &source("owed", &held)).await;
    assert_eq!(verdicts(outcome), vec![None]);
    assert!(!runner.ran("up"), "the held-back service was not started");
    let recorded = report(reading(&ctx).await).map(|one| {
        one.installed
            .into_iter()
            .map(|installed| installed.owed)
            .collect::<Vec<_>>()
    });
    assert_eq!(recorded, Some(vec![vec!["answers".to_owned()]]));
}

/// A proof asked of a held-back service is owed, and whether the rest held is read
/// without it.
#[test]
fn a_proof_of_a_held_back_service_is_owed_and_left_out_of_what_held() {
    let proof = |id: &str, of: &str, came_to: Option<Verdict>| crate::plugin::Proving {
        proof: id.to_owned(),
        establishes: String::new(),
        of: Some(of.to_owned()),
        asks: String::new(),
        why: String::new(),
        came_to,
    };
    let stated = vec![
        proof("asked", "running", Some(Verdict::Passed)),
        proof("owed", "waiting", None),
    ];
    let held = vec!["waiting".to_owned()];
    let owed = super::super::proving::owed(&stated, &held);
    assert_eq!(owed, vec!["owed".to_owned()]);
    assert!(super::super::proving::held_but_owed(&stated, &owed));
    assert!(!super::super::proving::held(&stated));
}
