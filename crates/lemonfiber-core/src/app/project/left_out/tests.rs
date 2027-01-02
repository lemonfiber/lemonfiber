use std::sync::Arc;

use lemonfiber_fixtures::support::Reporting;
use lemonfiber_ports::docker::{Health, Lifecycle};

use super::{noted, standing};
use crate::app::Ctx;
use crate::model::{LeftOut, Waiting, Wanted};
use crate::test_support::Holds;

/// The project: a guard, and a client inside its network.
const PROJECT: &str = "\
services:
  guard:
    image: guard:2
  client:
    image: client:2
    network_mode: \"service:guard\"
";

/// A machine whose engine holds a container of each of `services`, created from another entry
/// than the project gives it.
fn machine(name: &str, services: &[&str]) -> Ctx {
    let env = crate::test_support::env_without_password(name);
    let stack = env.with_file_name("data").join("stack");
    assert!(std::fs::create_dir_all(&stack).is_ok());
    assert!(std::fs::write(stack.join(crate::project::FILE), PROJECT).is_ok());
    let mut ctx = crate::test_support::a_context()
        .engine(Arc::new(Reporting::holding(
            services,
            Lifecycle::Running,
            Health::None,
        )))
        .build();
    ctx.settings.env_file = Some(env.to_path_buf());
    ctx.settings.stack_dir = Some(stack);
    ctx.stack = crate::test_support::embedded();
    Holds::holding(ctx, env)
}

/// The guard, refused for its files, which `runs_on` or not.
fn guard(runs_on: bool) -> LeftOut {
    LeftOut {
        service: "guard".to_owned(),
        runs_on,
        wants: Wanted::Files {
            why: "the disk is full".to_owned(),
            remedy: "Free 1 GiB".to_owned(),
        },
    }
}

/// The client, left out for the guard.
fn client() -> LeftOut {
    LeftOut {
        service: "client".to_owned(),
        runs_on: false,
        wants: Wanted::Service {
            service: "guard".to_owned(),
        },
    }
}

/// What `ctx` names as left out, `waiting` waiting for the operator.
async fn named(ctx: &Ctx, waiting: &[Waiting]) -> Vec<String> {
    let standing = standing(ctx, waiting).await.unwrap_or_default();
    standing.into_iter().map(|one| one.service).collect()
}

/// Every service of the project.
fn both() -> Vec<String> {
    ["guard", "client"].map(str::to_owned).to_vec()
}

#[tokio::test]
async fn what_was_left_out_is_named_until_it_has_a_container() {
    let ctx = machine("left-out-absent", &[]);
    assert!(
        noted(&ctx, &both(), &[guard(false), client()])
            .await
            .is_ok()
    );
    assert_eq!(named(&ctx, &[]).await, ["guard", "client"]);

    let mut started = ctx.clone();
    started.seams.engine = Arc::new(Reporting::holding(
        &["guard", "client"],
        Lifecycle::Running,
        Health::None,
    ));

    assert!(named(&started, &[]).await.is_empty());
}

/// A record of which container was kept is not written where the engine does not say which there
/// are: it would drop out unseen once it does.
#[tokio::test]
async fn nothing_is_written_down_while_the_engine_does_not_say_what_there_is() {
    let mut ctx = machine("left-out-silent", &["guard"]);
    ctx.seams.engine = Arc::new(Reporting::absent());

    assert!(noted(&ctx, &both(), &[guard(true)]).await.is_err());
}

#[tokio::test]
async fn a_refused_service_that_runs_on_is_named_until_its_change_is_in() {
    let ctx = machine("left-out-running", &["guard"]);
    assert!(noted(&ctx, &both(), &[guard(true)]).await.is_ok());
    let said = standing(&ctx, &[]).await.unwrap_or_default();
    let said: Vec<String> = said.iter().map(LeftOut::said).collect();
    assert_eq!(
        said,
        [
            "guard stays as it was, and what changed for it is not in: it waits for its files, \
          which could not be copied out of a Docker volume without a name: the disk is full. \
          Free 1 GiB"
        ]
    );

    let digest = super::super::converging::digests(&ctx).remove("guard");
    let mut changed = ctx.clone();
    changed.seams.engine = Arc::new(
        Reporting::holding(&["guard"], Lifecycle::Running, Health::None).labelled(
            "guard",
            digest.as_deref(),
            &[],
        ),
    );

    assert!(named(&changed, &[]).await.is_empty());
}

#[tokio::test]
async fn what_waits_for_the_operator_is_named_as_that_alone_until_it_no_longer_does() {
    let ctx = machine("left-out-waiting", &[]);
    assert!(
        noted(&ctx, &both(), &[guard(false), client()])
            .await
            .is_ok()
    );
    let waiting = [Waiting {
        service: "guard".to_owned(),
        wants: vec![Wanted::Secret {
            secret: "vpn:private-key".to_owned(),
        }],
    }];

    assert_eq!(named(&ctx, &waiting).await, ["client"]);
    assert_eq!(named(&ctx, &[]).await, ["guard", "client"]);
}

#[tokio::test]
async fn a_service_the_project_has_no_more_is_not_named() {
    let ctx = machine("left-out-removed", &[]);
    assert!(
        noted(&ctx, &both(), &[guard(false), client()])
            .await
            .is_ok()
    );
    let stack = crate::app::project::directory(&ctx).unwrap_or_default();
    let project = "services:\n  guard:\n    image: guard:2\n";
    assert!(std::fs::write(stack.join(crate::project::FILE), project).is_ok());

    assert_eq!(named(&ctx, &[]).await, ["guard"]);
}

#[tokio::test]
async fn a_start_judges_what_it_reaches_and_nothing_else() {
    let ctx = machine("left-out-judged", &[]);
    assert!(
        noted(&ctx, &both(), &[guard(false), client()])
            .await
            .is_ok()
    );

    assert!(noted(&ctx, &["guard".to_owned()], &[]).await.is_ok());

    assert_eq!(named(&ctx, &[]).await, ["client"]);
}

#[tokio::test]
async fn a_record_that_cannot_be_read_is_said() {
    let ctx = machine("left-out-damaged", &[]);
    let at = crate::app::targets::beside_env(&ctx, super::FILE).unwrap_or_default();
    assert!(std::fs::write(at, "{").is_ok());

    assert!(standing(&ctx, &[]).await.is_err());
    assert!(noted(&ctx, &both(), &[]).await.is_err());
}

/// The guard's container, `lifecycle`, of the entry `labelled` gives it.
fn holding(ctx: &Ctx, lifecycle: Lifecycle, labelled: Option<&str>) -> Ctx {
    let mut ctx = ctx.clone();
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["guard"], lifecycle, Health::None).labelled("guard", labelled, &[]),
    );
    ctx
}

#[tokio::test]
async fn a_refused_service_that_is_stopped_is_named_for_as_long_as_its_change_is_not_in() {
    let ctx = machine("left-out-stopped", &["guard"]);
    let running = holding(&ctx, Lifecycle::Running, Some("an older entry"));
    assert!(noted(&running, &both(), &[guard(true)]).await.is_ok());

    let stopped = holding(&ctx, Lifecycle::Exited, Some("an older entry"));

    assert_eq!(named(&stopped, &[]).await, ["guard"]);
}

#[tokio::test]
async fn a_service_refused_for_another_reason_than_its_entry_is_named_while_it_is_that_container() {
    let ctx = machine("left-out-current", &["guard"]);
    let digest = super::super::converging::digests(&ctx).remove("guard");
    let stopped = holding(&ctx, Lifecycle::Exited, digest.as_deref());
    assert!(noted(&stopped, &both(), &[guard(true)]).await.is_ok());

    assert_eq!(named(&stopped, &[]).await, ["guard"]);
    let mut anew = ctx.clone();
    anew.seams.engine = Arc::new(Reporting::holding(&[], Lifecycle::Running, Health::None));
    assert!(named(&anew, &[]).await.is_empty(), "its container is gone");
}
