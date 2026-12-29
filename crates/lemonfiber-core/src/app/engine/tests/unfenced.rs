//! A start over containers holding ports and networks of their own whose services the
//! project places behind fences: each one the start reaches is gone before its fence comes
//! up on them, and every other keeps what it holds.

use std::collections::BTreeSet;
use std::sync::Arc;

use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::{refused, spoke, Recording, Reporting};

use super::sweeping::{machine_running, running};
use crate::app::{Command, Ctx, Restarting};
use crate::error::codes::life::RESTART_UNMET;
use crate::stack::compose::Action;

/// The form every container runs with.
const FORM: &str = "library";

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
    /// Each container running without the fence its service is placed behind.
    unfenced: BTreeSet<String>,
}

/// A machine whose engine runs every service of the form the project places behind a fence,
/// each on the networks the project now gives its fence, and holds every network of the
/// project.
async fn machine(name: &str) -> Machine {
    let networks = Networked::holding(&[("lemonfiber", "theirs")]);
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (dir, ctx) = machine_running(name, &networks, runner.clone(), running(&[]));
    let mut ctx = ctx.with_program(crate::test_support::fencing::alone());
    crate::test_support::adapted::parts_recorded(&ctx);
    let installed = crate::test_support::adapted::installed_parts();
    let Ok(manifest) = ctx.stack.manifest() else {
        unreachable!("the stack a test stands on reads");
    };
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    assert!(std::fs::create_dir_all(&directory).is_ok());
    let topology = crate::app::project::placed_on(&ctx, &manifest, &installed);
    let made = crate::app::project::networks_ensured(&ctx, &topology).await;
    assert!(made.is_ok(), "{:?}", made.err());
    for (file, text) in [
        (crate::fence::HELD, "203.0.113.7\n"),
        (crate::fence::NFTABLES_HELD, crate::fence::HOLDS),
    ] {
        assert!(std::fs::write(directory.join(file), text).is_ok());
    }
    crate::test_support::fencing::programmed(&ctx, &directory, &manifest, &installed);
    let project = crate::app::project::current(&ctx, &manifest, &installed);
    let written = crate::project::document::written(&project.text, &[], "lemonfiber");
    let unfenced = placed_behind(&ctx, &manifest, &project);
    let held: Vec<&str> = unfenced.iter().map(String::as_str).collect();
    let engine = held.iter().fold(running(&held), |engine, service| {
        let on: Vec<&str> = written
            .get(&crate::fence::of(service))
            .into_iter()
            .flat_map(|fence| &fence.networks)
            .map(|(network, ..)| network.as_str())
            .collect();
        assert!(!on.is_empty(), "{service} is placed behind a fence");
        engine.labelled(service, Some("before"), &on)
    });
    ctx.seams.engine = Arc::new(engine);
    Machine {
        _dir: dir,
        ctx,
        networks,
        runner,
        unfenced,
    }
}

/// Each service of the form `project` places behind a fence, the stack's own and an
/// adapter's among them.
fn placed_behind(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    project: &crate::project::Project,
) -> BTreeSet<String> {
    let Ok(plan) =
        crate::stack::closure::resolve(manifest, &[FORM.to_owned()], ctx.settings.supported())
    else {
        unreachable!("the form resolves");
    };
    let behind: BTreeSet<String> = crate::project::document::active(&project.text, &plan.profiles)
        .into_iter()
        .filter(|service| project.fences.contains_key(service))
        .collect();
    assert!(behind.contains("door") && behind.contains("caddy-adapter"));
    behind
}

/// Where among `seen` the first Compose command running `verb` is, and the services it names.
fn aimed(seen: &[Vec<String>], verb: &str) -> Option<(usize, BTreeSet<String>)> {
    seen.iter().enumerate().find_map(|(at, argv)| {
        let runs = |word: &str| argv.iter().any(|said| said == word);
        (runs("compose") && runs(verb)).then(|| {
            let named = argv.iter().skip_while(|word| *word != "--").skip(1);
            (at, named.cloned().collect())
        })
    })
}

/// `services`, as [`aimed`] names them.
fn named(services: &[&str]) -> BTreeSet<String> {
    services
        .iter()
        .map(|service| (*service).to_owned())
        .collect()
}

/// A start of the form, asked for or made at a login, takes every one of them away in one
/// command before the one creating the fences, and no network goes from under any.
#[tokio::test]
async fn a_start_takes_each_container_away_before_its_fence_takes_its_ports() {
    for (name, login) in [("unfenced-up", false), ("unfenced-login", true)] {
        let machine = machine(name).await;
        let forms = [FORM.to_owned()];

        let came_to = if login {
            Box::pin(crate::app::engine::booted(
                &machine.ctx,
                &forms,
                &Action::Up,
            ))
            .await
        } else {
            Box::pin(crate::app::engine::lifecycle(
                &machine.ctx,
                &forms,
                &Action::Up,
            ))
            .await
        };

        let seen = machine.runner.seen();
        let gone = aimed(&seen, "rm");
        let up = aimed(&seen, "up");
        assert_eq!(
            gone.as_ref().map(|(_, services)| services.clone()),
            Some(machine.unfenced.clone()),
            "{name}: {came_to:?}: {seen:?}"
        );
        assert!(
            gone.zip(up).is_some_and(|((gone, _), (up, _))| gone < up),
            "{name}: {seen:?}"
        );
        assert_eq!(machine.networks.taken(), Vec::<String>::new(), "{name}");
        assert_eq!(machine.networks.joined(), Vec::<String>::new(), "{name}");
    }
}

/// A start of one of them alone takes that one away before it is started again, and leaves
/// every other as it runs, on every network it is on.
#[tokio::test]
async fn a_start_of_one_service_moves_that_one_and_leaves_the_others_as_they_run() {
    let machine = machine("unfenced-door").await;
    let door = Action::Start(vec!["door".to_owned()]);

    let came_to = Box::pin(crate::app::engine::lifecycle(&machine.ctx, &[], &door)).await;

    let seen = machine.runner.seen();
    let gone = aimed(&seen, "rm");
    let up = aimed(&seen, "up");
    for aimed in [&gone, &up] {
        assert_eq!(
            aimed.as_ref().map(|(_, services)| services.clone()),
            Some(named(&["door"])),
            "{came_to:?}: {seen:?}"
        );
    }
    assert!(
        gone.zip(up).is_some_and(|((gone, _), (up, _))| gone < up),
        "{seen:?}"
    );
    assert_eq!(machine.networks.taken(), Vec::<String>::new());
    assert_eq!(machine.networks.joined(), Vec::<String>::new());
}

/// A restart of one of them restarts the container it has: nothing is taken away, nothing is
/// created, and no container changes networks.
#[tokio::test]
async fn a_restart_of_one_service_leaves_every_container_as_it_was_created() {
    let machine = machine("unfenced-restart").await;
    let door = Action::Restart(vec!["door".to_owned()]);

    let came_to = Box::pin(crate::app::engine::lifecycle(&machine.ctx, &[], &door)).await;

    let seen = machine.runner.seen();
    assert_eq!(
        aimed(&seen, "restart").map(|(_, services)| services),
        Some(named(&["door"])),
        "{came_to:?}: {seen:?}"
    );
    for verb in ["rm", "up"] {
        assert_eq!(aimed(&seen, verb), None, "{seen:?}");
    }
    assert_eq!(machine.networks.taken(), Vec::<String>::new());
    assert_eq!(machine.networks.joined(), Vec::<String>::new());
}

/// A restart of the whole form is refused, asked for or rehearsed, naming what each service
/// waits for that no start created, before anything is restarted.
#[tokio::test]
async fn a_restart_of_everything_is_refused_while_a_fence_was_never_created() {
    let Machine {
        _dir,
        ctx,
        networks,
        runner,
        unfenced,
    } = machine("unfenced-restart-all").await;

    for ctx in [ctx.clone().rehearsing(), ctx] {
        let restart = Restarting {
            forms: vec![FORM.to_owned()],
            services: Vec::new(),
            offer: None,
        };
        let refused = Box::pin(crate::app::dispatch(Command::Restart(restart), &ctx))
            .await
            .err();

        assert!(
            refused
                .as_ref()
                .is_some_and(|problem| problem.code == RESTART_UNMET
                    && unfenced
                        .iter()
                        .all(|service| problem.summary.contains(&format!(
                            "{service} waits for {}",
                            crate::fence::of(service)
                        )))),
            "{refused:?}"
        );
    }

    let seen = runner.seen();
    for verb in ["restart", "rm", "up"] {
        assert_eq!(aimed(&seen, verb), None, "{seen:?}");
    }
    assert_eq!(networks.taken(), Vec::<String>::new());
}

/// A restart is let through to the engine where the engine will not say what it holds.
#[tokio::test]
async fn a_restart_over_an_engine_that_will_not_list_what_it_holds_is_not_refused_for_it() {
    let mut machine = machine("unfenced-unlisted").await;
    machine.ctx.seams.engine = Arc::new(Reporting::absent());

    let _ = Box::pin(crate::app::engine::lifecycle(
        &machine.ctx,
        &[FORM.to_owned()],
        &Action::Restart(Vec::new()),
    ))
    .await;

    let seen = machine.runner.seen();
    assert!(aimed(&seen, "restart").is_some(), "{seen:?}");
}

/// A restart the engine refuses ends as that refusal: nothing is taken away for it and
/// nothing is started again after it.
#[tokio::test]
async fn a_restart_the_engine_refuses_starts_nothing_again() {
    let mut machine = machine("unfenced-refused").await;
    let runner = Arc::new(Recording::answering(Ok(refused("no space left"))));
    machine.ctx.seams.runner = runner.clone();
    let door = Action::Restart(vec!["door".to_owned()]);

    let came_to = Box::pin(crate::app::engine::lifecycle(&machine.ctx, &[], &door)).await;

    let seen = runner.seen();
    assert_eq!(
        came_to.map(|report| report.status).ok(),
        Some(Some(1)),
        "{seen:?}"
    );
    for verb in ["rm", "up"] {
        assert_eq!(aimed(&seen, verb), None, "{seen:?}");
    }
}
