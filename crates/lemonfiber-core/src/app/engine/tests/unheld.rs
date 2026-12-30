//! A start on an engine whose containers were not shown to hold a fence's rules: refused
//! before it changes anything where a service it would hold back has a container, and gone on
//! with otherwise; a rehearsal asks the engine nothing.

use std::sync::Arc;

use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::{spoke, Recording, Reporting};

use super::sweeping::{machine_running, running};
use crate::app::{Command, Ctx, Outcome};
use crate::error::codes::stack::FENCE_UNHELD;
use crate::error::Problem;
use crate::model::LifecycleReport;
use crate::stack::compose::Action;

mod unfetched;

/// A service running behind a fence.
const FENCED: &str = "door";

/// One running behind none.
const PLAIN: &str = "navidrome";

/// One running behind none that nobody has to claim.
const UNCLAIMED: &str = "caddy";

/// What the fence's image says where its container could not hold the rules.
const REFUSED: &str = "nft: Operation not permitted";

/// The form holding both.
fn form() -> Vec<String> {
    vec!["library".to_owned()]
}

/// An engine whose containers cannot hold a fence's rules.
fn unable() -> Arc<Proving> {
    Proving::exiting(1, REFUSED)
}

/// A machine with every part the bundle installs installed.
struct Machine {
    /// What it keeps on disk, held for as long as the test runs.
    _dir: Scratch,
    /// The context over it.
    ctx: Ctx,
    /// Its networks.
    networks: Arc<Networked>,
    /// What runs its commands.
    runner: Arc<Recording>,
}

impl Machine {
    /// A machine running `services`, its engine running the fence's image as `program` does.
    fn running(name: &str, services: &[&str], program: &Arc<Proving>) -> Self {
        let networks = Networked::holding(&[("lemonfiber", "gone__left")]);
        let runner = Arc::new(Recording::answering(Ok(spoke(""))));
        let (dir, ctx) = machine_running(name, &networks, runner.clone(), running(services));
        let ctx = ctx.with_program(program.clone());
        crate::test_support::adapted::parts_recorded(&ctx);
        Self {
            _dir: dir,
            ctx,
            networks,
            runner,
        }
    }

    /// Whether it wrote its project, changed a network or ran a command changing anything.
    fn changed(&self) -> bool {
        crate::app::project::path(&self.ctx).is_some_and(|project| project.exists())
            || !self.networks.taken().is_empty()
            || !self.networks.made().is_empty()
            || self.runner.seen().iter().any(|argv| {
                argv.iter()
                    .any(|word| ["up", "rm", "stop"].contains(&word.as_str()))
            })
    }
}

/// What `command` came to on `ctx`.
async fn asked(ctx: &Ctx, command: Command) -> Result<LifecycleReport, Box<Problem>> {
    match crate::app::dispatch(command, ctx).await? {
        Outcome::Lifecycle(report) => Ok(*report),
        other => unreachable!("a start answers with its lifecycle report, not {other:?}"),
    }
}

/// An up of the form.
fn up() -> Command {
    Command::Up {
        forms: form(),
        offer: None,
    }
}

#[tokio::test]
async fn no_start_or_switch_changes_anything_on_a_rootless_engine() {
    let mut machine = Machine::running("unheld-rootless", &[PLAIN], &Proving::fencing());
    machine.ctx.seams.engine = Arc::new(running(&[PLAIN]).saying_rootless(true));
    let switch = Command::Switch {
        forms: form(),
        offer: None,
    };

    for command in [up(), switch] {
        let refused = asked(&machine.ctx, command).await.err();

        assert_eq!(
            refused.map(|problem| problem.code),
            Some(crate::error::codes::env::ENGINE_ROOTLESS)
        );
    }
    let followed = crate::app::engine::start_progress(&machine.ctx, &form(), &[], None).await;
    assert_eq!(
        followed.err().map(|problem| problem.code),
        Some(crate::error::codes::env::ENGINE_ROOTLESS)
    );
    assert!(!machine.changed());
}

#[tokio::test]
async fn a_start_that_would_leave_out_a_service_with_a_container_is_refused_and_changes_nothing() {
    let switch = Command::Switch {
        forms: form(),
        offer: None,
    };
    for (index, (program, summary, detail)) in [
        (unable(), "cannot hold the firewall rules", REFUSED),
        (
            Proving::unreachable(),
            "could not be asked",
            "no engine in a test",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let machine = Machine::running(&format!("unheld-{index}"), &[FENCED, PLAIN], &program);

        for command in [up(), switch.clone()] {
            let refused = asked(&machine.ctx, command).await.err();

            assert_eq!(
                refused.as_ref().map(|problem| problem.code),
                Some(FENCE_UNHELD),
                "{refused:?}"
            );
            assert!(
                refused.is_some_and(|problem| problem.summary.contains(summary)
                    && problem.summary.contains(FENCED)
                    && !problem.summary.contains(PLAIN)
                    && problem.summary.contains("nothing was changed")
                    && problem.detail.is_some_and(|said| said.contains(detail))),
                "{summary}"
            );
        }
        let streamed = crate::app::start_progress(&machine.ctx, &form(), &[], None).await;
        assert_eq!(
            streamed.err().map(|problem| problem.code),
            Some(FENCE_UNHELD)
        );
        let login = Box::pin(crate::app::engine::booted(
            &machine.ctx,
            &form(),
            &Action::Up,
        ))
        .await;
        assert_eq!(login.err().map(|problem| problem.code), Some(FENCE_UNHELD));
        assert!(!machine.changed(), "{:?}", machine.runner.seen());
    }
}

#[tokio::test]
async fn a_start_leaving_out_no_service_with_a_container_goes_on_and_waits_on_nothing_it_left_out()
{
    let machine = Machine::running("unheld-fresh", &[UNCLAIMED], &unable());

    let report = Box::pin(crate::app::engine::lifecycle(
        &machine.ctx,
        &form(),
        &Action::Up,
    ))
    .await;

    let Err(problem) = report else {
        unreachable!("no container of most of the form came up");
    };
    assert_eq!(problem.code, crate::app::NEVER_SETTLED);
    let missing: Vec<&str> = problem
        .summary
        .split([',', ' '])
        .filter(|word| !word.is_empty())
        .collect();
    assert!(missing.contains(&"seerr-adapter"), "{missing:?}");
    assert!(!missing.contains(&FENCED), "{missing:?}");
    assert!(machine.changed());
}

/// An engine lemonfiber cannot drive is refused as one by the start's own pre-flight rather
/// than over its firewall rules.
#[tokio::test]
async fn a_start_on_an_engine_that_cannot_be_driven_is_refused_as_that() {
    let mut machine = Machine::running("unheld-undriven", &[FENCED, PLAIN], &unable());
    machine.ctx.settings.docker = crate::ports::docker::Target::at(
        "gopher://nas.local",
        crate::ports::docker::Origin::Variable,
    );
    let undriven = machine.ctx.settings.docker.refusal();

    let refused = asked(&machine.ctx, up()).await.err();

    assert!(undriven.is_some());
    assert_eq!(
        refused.map(|problem| problem.code),
        undriven.map(|why| crate::error::Diagnose::problem(&why).code)
    );
    assert!(!machine.changed(), "{:?}", machine.runner.seen());
}

#[tokio::test]
async fn a_start_naming_a_service_is_refused_only_where_that_one_needs_a_fence() {
    let machine = Machine::running("unheld-named", &[FENCED, PLAIN], &unable());
    let mut codes = Vec::new();
    for service in [FENCED, PLAIN] {
        let start = Action::Start(vec![service.to_owned()]);
        let came_to = Box::pin(crate::app::engine::lifecycle(&machine.ctx, &form(), &start)).await;
        codes.push(came_to.err().map(|problem| problem.code));
    }

    assert_eq!(codes.first(), Some(&Some(FENCE_UNHELD)));
    assert_ne!(codes.last(), Some(&Some(FENCE_UNHELD)));
}

#[tokio::test]
async fn a_rehearsed_start_asks_the_engine_nothing_and_says_the_start_asks_first() {
    let program = unable();
    let machine = Machine::running("unheld-rehearsed", &[FENCED], &program);
    let rehearsing = machine.ctx.clone().rehearsing();

    for command in [
        up(),
        Command::Switch {
            forms: form(),
            offer: None,
        },
    ] {
        let said = asked(&rehearsing, command)
            .await
            .ok()
            .and_then(|report| report.fencing)
            .unwrap_or_default();

        assert!(
            said.contains("the start asks first") && said.contains(FENCED),
            "{said}"
        );
    }

    assert!(program.asked().is_empty(), "{:?}", program.asked());
    assert!(!machine.changed());
}

/// Making the networks for a change that names no service held back leaves each network one
/// stands on, undeclared or in another shape, and takes every other away; while a fence can
/// be written it takes away those too.
#[tokio::test]
async fn a_change_leaves_every_network_a_service_held_back_stands_on() {
    for (name, held) in [("unheld-standing", false), ("held-standing", true)] {
        let mut machine = Machine::running(name, &[], &unable());
        let Ok(manifest) = machine.ctx.stack.manifest() else {
            unreachable!("the stack a test stands on reads");
        };
        let installed = crate::test_support::adapted::installed_parts();
        let mut topology = crate::app::project::placed_on(&machine.ctx, &manifest, &installed);
        let own = topology
            .networks
            .keys()
            .find(|declared| declared.starts_with(&format!("own__{FENCED}")))
            .cloned()
            .unwrap_or_default();
        topology.networks.retain(|declared, _| *declared == own);
        assert_eq!(topology.networks.len(), 1, "the door has its own network");
        let own_named = format!("lemonfiber_{own}");
        let networks = Networked::holding(&[
            ("lemonfiber", "gone__left"),
            ("lemonfiber", "gone__under"),
            ("lemonfiber", &own),
        ]);
        machine.ctx.seams.networks = networks.clone();
        machine.ctx.seams.engine = Arc::new(running(&[FENCED]).labelled(
            FENCED,
            Some("before"),
            &[own_named.as_str(), "lemonfiber_gone__under"],
        ));
        if held {
            let directory = crate::app::project::directory(&machine.ctx).unwrap_or_default();
            assert!(std::fs::create_dir_all(&directory).is_ok());
            for (file, text) in [
                (crate::fence::HELD, "203.0.113.7\n"),
                (crate::fence::NFTABLES_HELD, crate::fence::HOLDS),
            ] {
                assert!(std::fs::write(directory.join(file), text).is_ok());
            }
        }

        let made = crate::app::project::networks_ensured(&machine.ctx, &topology).await;

        assert!(made.is_ok(), "{name}: {:?}", made.err());
        let taken = networks.taken();
        let took = |network: &str| taken.iter().any(|one| one == network);
        assert!(took("lemonfiber_gone__left"), "{name}: {taken:?}");
        assert_eq!(took("lemonfiber_gone__under"), held, "{name}: {taken:?}");
        assert_eq!(took(&own_named), held, "{name}: {taken:?}");
    }
}

/// A start of forms reaches every service of a profile it activates for one of its own to
/// run inside, whichever plugin brings it, and an action naming services reaches those.
#[test]
fn a_start_reaches_every_service_the_profiles_it_activates_start() {
    let plan = crate::stack::closure::Plan::one("client", "torrent");
    let mut hosted = plan.clone();
    hosted.profiles.insert("vpn".to_owned());
    let text = "\
services:
  client: { profiles: [torrent] }
  guard: { profiles: [vpn] }
  guard-adapter: { profiles: [vpn] }
  elsewhere: { profiles: [media] }
  always: { image: a }
";
    let reaching = |action: &Action, plan| {
        let mut reached = crate::app::engine::composing::reaching(action, plan, text);
        reached.sort_unstable();
        reached
    };

    assert_eq!(reaching(&Action::Up, &plan), ["always", "client"]);
    for whole in [Action::Up, Action::Start(Vec::new())] {
        assert_eq!(
            reaching(&whole, &hosted),
            ["always", "client", "guard", "guard-adapter"]
        );
    }
    assert_eq!(
        reaching(&Action::Start(vec!["guard".to_owned()]), &hosted),
        ["guard"]
    );
}

/// A form's estimate counts what each service it starts declares, the ones only a plugin
/// brings among them, and what the fence of each behind one holds at rest; an adapter whose
/// manifest gives no figure is named.
#[test]
fn a_forms_estimate_counts_every_service_and_fence_and_names_an_adapter_without_a_figure() {
    let machine = Machine::running("unheld-estimate", &[], &unable());
    let Ok((manifest, plan)) = crate::app::engine::resolved(&machine.ctx, &form()) else {
        unreachable!("the form resolves");
    };
    let installed = crate::test_support::adapted::installed_parts();
    let brought: Vec<&crate::plugin::Placed> = installed
        .iter()
        .filter(|one| plan.profiles.contains(&crate::plugin::profile_of(one)))
        .flat_map(|one| &one.services)
        .filter(|placed| !manifest.services.iter().any(|one| one.id == placed.service))
        .collect();
    let figures = manifest
        .services
        .iter()
        .filter(|service| plan.services.contains(&service.id))
        .filter_map(|service| service.memory_mib)
        .chain(brought.iter().filter_map(|placed| placed.memory_mib));
    let declared: u64 = figures.map(u64::from).sum();
    let fenced = crate::app::engine::estimating::Running::of(
        &machine.ctx,
        &manifest,
        (&installed, &[]),
        &plan,
    )
    .behind_fences(&machine.ctx)
    .len();

    assert!(fenced > 0);
    assert_eq!(
        Ok(plan.footprint.estimated_mib),
        u64::try_from(fenced).map(|fenced| declared + fenced)
    );
    let named = &plan.footprint.unestimated;
    assert!(
        brought
            .iter()
            .filter(|placed| placed.memory_mib.is_none())
            .all(|placed| named.contains(&placed.service)),
        "{named:?}"
    );
    assert!(named.contains(&"seerr-adapter".to_owned()), "{named:?}");
}

/// An engine that lists its networks and not its containers may be running a service the
/// start would leave out, so what it says of the rules decides; one listing neither is down,
/// and the start is refused as it is without the question.
#[tokio::test]
async fn a_start_on_an_engine_that_lists_no_containers_is_decided_by_the_rules_unless_it_is_down() {
    let mut codes = Vec::new();
    for (name, networks) in [
        ("unheld-unlisted", Networked::none()),
        ("unheld-down", Networked::unlisting()),
    ] {
        let mut machine = Machine::running(name, &[], &unable());
        machine.ctx.seams.engine = Arc::new(Reporting::absent());
        machine.ctx.seams.networks = networks;
        let came_to = asked(&machine.ctx, up()).await;
        codes.push(came_to.err().map(|problem| problem.code));
    }

    assert_eq!(
        codes,
        [
            Some(FENCE_UNHELD),
            Some(crate::error::codes::stack::NETWORK_NOT_MADE)
        ]
    );
}

/// A start of one service leaves every other running as it was, and names each of them that
/// runs outside the fence the project places it behind; the doctor fails for them until one
/// start puts them behind it.
#[tokio::test]
async fn a_start_of_one_service_names_each_other_still_outside_its_fence() {
    let machine = Machine::running("unheld-outside", &[FENCED, UNCLAIMED], &Proving::fencing());
    let start = Action::Start(vec![UNCLAIMED.to_owned()]);

    let report = Box::pin(crate::app::engine::lifecycle(&machine.ctx, &form(), &start)).await;
    let narrowing = crate::doctor::Narrowing::parse("services.outside-fence");
    let found = Box::pin(crate::app::engine::diagnose(
        &machine.ctx,
        &narrowing.unwrap_or_else(|| unreachable!("a check is named by its identifier")),
        false,
    ))
    .await;

    assert_eq!(
        report
            .as_ref()
            .ok()
            .map(|report| report.outside_fence.clone()),
        Some(vec![FENCED.to_owned()]),
        "{report:?}"
    );
    assert!(
        found
            .as_ref()
            .is_ok_and(|report| report.findings.iter().any(|one| matches!(
                &one.verdict,
                crate::doctor::Verdict::Fail(problem) if problem.summary.contains(FENCED)
            ))),
        "{found:?}"
    );
}

/// The one check before every start and restart refuses a rootless engine for each act that
/// runs a container, and asks nothing for one that runs none.
#[tokio::test]
async fn each_act_that_runs_a_container_is_refused_on_a_rootless_engine() {
    let mut machine = Machine::running("unheld-rootless-acts", &[PLAIN], &Proving::fencing());
    machine.ctx.seams.engine = Arc::new(running(&[PLAIN]).saying_rootless(true));
    let services = vec![PLAIN.to_owned()];
    let refused = |action: Action| {
        let (ctx, services) = (&machine.ctx, &services);
        async move {
            let answered = crate::app::engine::before(ctx, &action, services).await;
            answered.err().map(|problem| problem.code)
        }
    };

    for action in [
        Action::Up,
        Action::Start(services.clone()),
        Action::Restart(services.clone()),
        Action::Once(PLAIN.to_owned()),
    ] {
        assert_eq!(
            refused(action.clone()).await,
            Some(crate::error::codes::env::ENGINE_ROOTLESS),
            "{action:?}"
        );
    }
    for action in [Action::Down, Action::Stop(services.clone())] {
        assert_eq!(refused(action.clone()).await, None, "{action:?}");
    }
    assert!(!machine.changed());
}

/// A restart named by hand is refused before anything is asked of the stack.
#[tokio::test]
async fn a_restart_changes_nothing_on_a_rootless_engine() {
    let mut machine = Machine::running("unheld-rootless-restart", &[PLAIN], &Proving::fencing());
    machine.ctx.seams.engine = Arc::new(running(&[PLAIN]).saying_rootless(true));
    let restart = Command::Restart(crate::app::Restarting {
        forms: Vec::new(),
        services: vec![PLAIN.to_owned()],
        offer: None,
    });

    let refused = asked(&machine.ctx, restart).await.err();

    assert_eq!(
        refused.map(|problem| problem.code),
        Some(crate::error::codes::env::ENGINE_ROOTLESS)
    );
    assert!(!machine.changed());
}
