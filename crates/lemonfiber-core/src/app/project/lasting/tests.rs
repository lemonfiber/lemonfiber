use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::support::Reporting;
use lemonfiber_manifest::container::Network;
use lemonfiber_manifest::Manifest;

use super::{alone, answered, here, laid, readied, stood};
use crate::app::Ctx;
use crate::error::codes::stack::GUARD_UNCLOSED;
use crate::fence::lasting::{source, Lifts, LIFTS_HELD};
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::program::{Ended, Joined, Program, Ran, Unran};
use crate::test_support::Holds as _;

/// The image of a guard.
const GUARD: &str =
    "docker.io/guard/guard@sha256:aa1d000000000000000000000000000000000000000000000000000000000000";

/// Where the guard's image reads its last rules.
const RULES: &str = "/iptables/post-rules.txt";

/// Both families closed.
const BOTH: Lifts = Lifts {
    four: true,
    six: true,
};

/// A machine with the stack this build carries and a client inside its guard's network, its
/// engine running images as `program` does and holding `engine`; answers its stack too, the
/// guard reading its last rules, and where the project is.
fn machine(name: &str, program: &Arc<Proving>, engine: Reporting) -> (Ctx, Manifest, PathBuf) {
    let env = crate::test_support::env_without_password(name);
    let mut ctx = crate::test_support::a_context()
        .over(crate::test_support::embedded())
        .engine(Arc::new(engine))
        .networks(Networked::none())
        .build()
        .with_program(Arc::clone(program) as Arc<dyn Program>);
    ctx.settings.stack_dir = Some(env.with_file_name("data").join("stack"));
    ctx.settings.env_file = Some(env.to_path_buf());
    ctx = ctx.holding(env);
    let mut client = crate::test_support::a_placed("client", &[], None);
    client.fields.network = Some(Network {
        via: Some(lemonfiber_manifest::container::EGRESS_GUARD.to_owned()),
        ..Network::default()
    });
    let mut register = crate::plugin::Register::empty();
    assert!(register
        .record(crate::test_support::an_installed("client", vec![client]))
        .is_ok());
    assert!(
        crate::app::record::keep(crate::app::plugins::kept_at(&ctx).as_deref(), &register).is_ok()
    );
    let project = super::super::directory(&ctx).unwrap_or_default();
    let manifest = reading(&ctx, Some(RULES));
    (ctx, manifest, project)
}

/// The stack of `ctx`, its guard reading its last rules at `path`.
fn reading(ctx: &Ctx, path: Option<&str>) -> Manifest {
    let Ok(mut manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        unreachable!("the embedded stack reads");
    };
    for service in &mut manifest.services {
        if service.guards_egress() {
            service.last_rules = path.map(str::to_owned);
        }
    }
    manifest
}

/// An engine running the guard alone.
fn up() -> Reporting {
    Reporting::holding(&["gluetun"], Lifecycle::Running, Health::Healthy)
}

/// The one image tried.
fn guards() -> [String; 1] {
    [GUARD.to_owned()]
}

#[tokio::test]
async fn each_family_is_tried_in_the_guards_own_image_as_its_network_would_start() {
    let program = Proving::exiting(0, "held\n");
    let (ctx, _, _) = machine("lasting-tried", &program, up());

    assert_eq!(readied(&ctx, &guards()).await, None);

    assert_eq!(answered(&ctx).get(GUARD), Some(&BOTH));
    let asked = program.asked();
    let settings: Vec<Vec<&str>> = asked
        .iter()
        .map(|run| run.sysctls.keys().map(String::as_str).collect())
        .collect();
    assert_eq!(
        settings,
        [
            vec!["net.ipv4.ip_default_ttl"],
            vec![
                "net.ipv6.conf.all.hop_limit",
                "net.ipv6.conf.default.hop_limit"
            ],
        ]
    );
    for run in &asked {
        assert_eq!(run.image, GUARD);
        assert_eq!(run.program.as_deref(), Some("/bin/sh"));
        assert_eq!(run.network, Joined::Nothing);
        assert_eq!(run.cap_add, ["NET_ADMIN"]);
        assert!(run.sysctls.values().all(|value| value == "1"));
    }
}

#[tokio::test]
async fn a_family_the_engine_was_not_shown_to_take_is_not_closed() {
    let refused: Result<Ran, Unran> = Err(Unran::Refused {
        reason: "sysctl is not allowed".to_owned(),
    });
    let overran: Result<Ran, Unran> = Ok(Ran {
        ended: Ended::Overran,
        stdout: b"held\n".to_vec(),
    });
    let unreachable: Result<Ran, Unran> = Err(Unran::Unreachable {
        reason: "no engine answers".to_owned(),
    });
    let held = || Proving::exited(0, "held\n");
    for (index, (four, six, expected)) in [
        (held(), overran, (true, false)),
        (unreachable, held(), (false, true)),
        (held(), refused.clone(), (true, false)),
        (Proving::exited(1, ""), held(), (false, true)),
        (Proving::exited(0, "another\n"), refused, (false, false)),
    ]
    .into_iter()
    .enumerate()
    {
        let program = Proving::beginning(vec![four, six], Vec::new(), held());
        let (ctx, _, _) = machine(&format!("lasting-refused-{index}"), &program, up());

        assert_eq!(readied(&ctx, &guards()).await, None);

        let shown = answered(&ctx).get(GUARD).copied().unwrap_or_default();
        assert_eq!((shown.four, shown.six), expected);
    }
}

#[tokio::test]
async fn nothing_is_tried_for_no_guard_or_on_a_rehearsal() {
    let program = Proving::exiting(0, "held\n");
    let (ctx, _, project) = machine("lasting-untried", &program, up());

    assert_eq!(readied(&ctx, &[]).await, None);
    assert_eq!(readied(&ctx.clone().rehearsing(), &guards()).await, None);

    assert!(program.asked().is_empty());
    assert!(!project.join(LIFTS_HELD).exists());
}

#[test]
fn the_rules_a_project_mounts_are_laid_beside_it_and_no_others() {
    let program = Proving::unreachable();
    let (ctx, _, project) = machine("lasting-laid", &program, up());
    let text = format!("volumes: [\"{}:{RULES}:ro\"]", source(&BOTH.file()));

    assert!(laid(&ctx, &text).is_ok());

    let at = |lifts: Lifts| project.join("last-rules").join(lifts.file());
    assert_eq!(std::fs::read_to_string(at(BOTH)).ok(), Some(BOTH.rules()));
    assert!(!at(Lifts::default()).exists());
    assert!(laid(&ctx, "services: {}").is_ok());
}

#[test]
fn rules_that_cannot_be_laid_are_a_refusal() {
    let program = Proving::unreachable();
    let (ctx, _, project) = machine("lasting-unlaid", &program, up());
    let _ = std::fs::create_dir_all(&project);
    let _ = std::fs::write(project.join("last-rules"), "in the way");

    assert!(laid(&ctx, &source(&BOTH.file())).is_err());
}

#[tokio::test]
async fn a_start_goes_on_once_the_guards_last_rule_stands() {
    let open = Proving::exited(1, "open: it was let go\n");
    let program = Proving::beginning(vec![open], Vec::new(), Proving::exited(0, "refused\n"));
    let (ctx, manifest, _) = machine("lasting-stood", &program, up());

    let client = ["client".to_owned()];
    let stands = stood(&ctx, &manifest, &client, Duration::from_mins(1)).await;

    assert!(stands.is_ok(), "{stands:?}");
    let asked = program.asked();
    assert_eq!(asked.len(), 2);
    assert!(asked.iter().all(|run| run.args == ["resolver"]
        && run.network == Joined::Namespace("id-gluetun".to_owned())
        && run.cap_add.is_empty()));
}

#[tokio::test]
async fn a_guard_whose_last_rules_do_not_stand_fails_the_start_by_name_with_the_file() {
    for (index, (program, said)) in [
        (
            Proving::exiting(1, "open: it was let go\n"),
            "open: it was let go",
        ),
        (Proving::exiting(2, ""), "exited 2"),
        (Proving::unreachable(), "no engine in a test"),
    ]
    .into_iter()
    .enumerate()
    {
        let (ctx, manifest, _) = machine(&format!("lasting-open-{index}"), &program, up());

        let guard = ["gluetun".to_owned()];
        let refused = stood(&ctx, &manifest, &guard, Duration::ZERO).await;

        let Err(problem) = refused else {
            unreachable!("a guard that is open is no start that went well");
        };
        assert_eq!(problem.code, GUARD_UNCLOSED);
        assert!(problem.summary.contains("gluetun") && problem.summary.contains(RULES));
        assert!(
            problem
                .detail
                .as_deref()
                .is_some_and(|why| why.contains(said)),
            "{problem:?}"
        );
    }
}

#[tokio::test]
async fn a_guard_that_is_not_up_or_not_started_or_names_no_file_is_not_asked() {
    let program = Proving::exiting(1, "open\n");
    let guard = ["gluetun".to_owned()];
    let down = Reporting::holding(&["gluetun"], Lifecycle::Exited, Health::None);
    let (ctx, manifest, _) = machine("lasting-down", &program, down);
    assert!(stood(&ctx, &manifest, &guard, Duration::ZERO).await.is_ok());

    let (ctx, manifest, _) = machine("lasting-unasked", &program, up());
    let other = ["sonarr".to_owned()];
    assert!(stood(&ctx, &manifest, &other, Duration::ZERO).await.is_ok());
    let unnamed = reading(&ctx, None);
    assert!(stood(&ctx, &unnamed, &guard, Duration::ZERO).await.is_ok());

    assert!(program.asked().is_empty());
}

#[tokio::test]
async fn an_engine_that_does_not_list_its_containers_is_a_refusal() {
    let program = Proving::exiting(0, "refused\n");
    let (ctx, manifest, _) = machine("lasting-unlisted", &program, Reporting::absent());

    let guard = ["gluetun".to_owned()];
    assert!(stood(&ctx, &manifest, &guard, Duration::ZERO)
        .await
        .is_err());
}

#[tokio::test]
async fn a_guard_the_waiting_program_holds_alone_is_said() {
    let program = Proving::unreachable();
    let (ctx, manifest, project) = machine("lasting-alone", &program, up());

    assert!(here(&ctx, &manifest)
        .iter()
        .any(|guard| guard.inside.contains(&"client".to_owned())));
    let said = alone(&ctx, &manifest).await;
    assert!(
        matches!(said.as_slice(), [one] if one.contains("closed over IPv4 from")),
        "{said:?}"
    );

    let image = manifest
        .services
        .iter()
        .find(|service| service.guards_egress())
        .map(lemonfiber_manifest::Service::reference)
        .unwrap_or_default();
    let four = Lifts {
        four: true,
        six: false,
    };
    let shown = std::collections::BTreeMap::from([(image, four)]);
    let _ = std::fs::create_dir_all(&project);
    let text = serde_json::to_string(&shown).unwrap_or_default();
    let _ = std::fs::write(project.join(LIFTS_HELD), text);
    assert!(alone(&ctx, &manifest).await.is_empty());

    let mut unlisted = ctx;
    unlisted.seams.networks = Networked::unlisting();
    let said = alone(&unlisted, &manifest).await;
    assert!(
        matches!(said.as_slice(), [one] if one.contains("closed over IPv6 from")),
        "{said:?}"
    );
}
