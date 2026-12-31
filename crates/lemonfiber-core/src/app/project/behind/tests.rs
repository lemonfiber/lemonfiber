use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::{refused, spoke, Recording, Reporting};

use super::{bounded, read, rejoined, Behind, Networks};
use crate::app::Ctx;
use crate::fence::asking::Engine;
use crate::ports::docker::{Health, Lifecycle};

const IMAGE: &str = "ghcr.io/lemonfiber/fence@sha256:0";

/// The project with `client` inside the network of `guard`, `helper` inside `client`'s, and
/// `tv` on a network of its own.
const PROJECT: &str = "\
services:
  guard:
    image: guard:1
    profiles: [torrent]
  client:
    image: client:1
    profiles: [torrent]
    network_mode: service:guard
  helper:
    image: helper:1
    profiles: [torrent]
    network_mode: service:client
  tv:
    image: tv:1
";

/// What the guard's network holds, and one that is gone, which keeps the tunnel's address.
const HELD: &str = "10.99.0.2\n127.0.0.1\n172.18.0.3\n";
const GONE: &str = "10.99.0.2\n127.0.0.1\n";

/// Every container running and healthy, each inside the one it is placed in.
fn up() -> Reporting {
    Reporting::holding(
        &["guard", "client", "helper", "tv"],
        Lifecycle::Running,
        Health::Healthy,
    )
    .within("client", "id-guard")
    .within("helper", "id-client")
}

/// A machine holding what `engine` does, whose networks hold `addresses`, with what it says
/// and what it runs.
fn machine(
    name: &str,
    engine: Reporting,
    addresses: &[(&str, &str)],
    runner: &Arc<Recording>,
) -> (Ctx, Arc<Heard>) {
    let dir = Scratch::new(&format!("behind-{name}"));
    let _ = std::fs::write(dir.join(crate::project::FILE), PROJECT);
    let narrator = Arc::new(Heard::default());
    let mut ctx = crate::test_support::a_context()
        .runner(runner.clone())
        .engine(Arc::new(engine))
        .stack_in(dir)
        .build();
    ctx.seams.program = Proving::addressed(addresses);
    ctx.narrator = narrator.clone();
    ctx.patience = std::time::Duration::ZERO;
    (ctx, narrator)
}

fn obeying() -> Arc<Recording> {
    Arc::new(Recording::answering(Ok(spoke(""))))
}

/// What reading the networks of the machine `ctx` is comes to, asked of `asked`.
async fn found(ctx: &Ctx, asked: &[&str]) -> Result<Networks, String> {
    let engine = Engine {
        program: ctx.seams.program.as_ref(),
        fetching: None,
    };
    let asked: Vec<String> = asked.iter().map(|one| (*one).to_owned()).collect();
    read(ctx, engine, Some(IMAGE), &asked).await
}

fn behind(service: &str) -> Behind {
    Behind {
        service: service.to_owned(),
        host: "guard".to_owned(),
    }
}

#[tokio::test]
async fn a_service_whose_network_lacks_what_the_guards_holds_is_left_behind() {
    let addresses = [("id-guard", HELD), ("id-client", GONE), ("id-helper", HELD)];
    let (ctx, _) = machine("lacking", up(), &addresses, &obeying());

    let networks = found(&ctx, &[]).await.unwrap_or_default();

    assert_eq!(networks.behind, [behind("client")]);
    assert_eq!(networks.inside, 2);
    assert!(networks.unread.is_empty());
}

#[tokio::test]
async fn a_service_in_a_container_that_is_no_longer_the_guards_is_left_behind_unread() {
    let engine = up().within("client", "id-an-earlier-guard");
    let addresses = [("id-guard", HELD), ("id-helper", HELD)];
    let (ctx, _) = machine("recreated", engine, &addresses, &obeying());

    let networks = found(&ctx, &["guard"]).await.unwrap_or_default();

    assert_eq!(networks.behind, [behind("client")]);
    assert!(networks.unread.is_empty());
}

#[tokio::test]
async fn a_network_that_cannot_be_read_is_never_said_to_be_gone() {
    let (ctx, _) = machine("unread", up(), &[("id-guard", HELD)], &obeying());

    let networks = found(&ctx, &["client"]).await.unwrap_or_default();

    assert!(networks.behind.is_empty());
    assert_eq!(networks.unread.len(), 1, "{networks:?}");
}

#[tokio::test]
async fn nothing_is_read_for_a_service_asked_of_that_shares_no_network() {
    let (ctx, _) = machine("alone", up(), &[], &obeying());

    assert_eq!(found(&ctx, &["tv"]).await, Ok(Networks::default()));
}

#[tokio::test]
async fn an_engine_that_does_not_answer_says_why() {
    let (ctx, _) = machine("absent", Reporting::absent(), &[], &obeying());

    assert!(found(&ctx, &[]).await.is_err());
}

#[tokio::test]
async fn a_service_left_behind_a_ready_guard_is_created_again_and_said() {
    let runner = obeying();
    let addresses = [("id-guard", HELD), ("id-client", GONE), ("id-helper", HELD)];
    let (ctx, narrator) = machine("healed", up(), &addresses, &runner);

    rejoined(&ctx, &["guard".to_owned()]).await;

    let ran = runner.seen();
    assert_eq!(ran.len(), 2, "{ran:?}");
    for command in &ran {
        assert_eq!(command.last().map(String::as_str), Some("client"));
        assert!(!command.iter().any(|word| word == "guard"), "{command:?}");
    }
    assert!(
        narrator
            .said()
            .iter()
            .any(|line| line.contains("client is started again")
                && line.contains("it could not be asked what it is doing")),
        "{:?}",
        narrator.said()
    );
}

#[tokio::test]
async fn a_service_left_behind_a_guard_that_is_not_ready_is_left_and_named() {
    let runner = obeying();
    let engine = Reporting::holding(&["guard", "client"], Lifecycle::Running, Health::Unhealthy)
        .within("client", "id-guard");
    let addresses = [("id-guard", HELD), ("id-client", GONE)];
    let (ctx, narrator) = machine("unready", engine, &addresses, &runner);

    rejoined(&ctx, &["guard".to_owned()]).await;

    assert!(runner.seen().is_empty());
    assert!(
        narrator
            .said()
            .iter()
            .any(|line| line.contains("client is left as it is")),
        "{:?}",
        narrator.said()
    );
}

#[tokio::test]
async fn a_service_still_in_the_guards_network_is_left_running() {
    let runner = obeying();
    let addresses = [("id-guard", HELD), ("id-client", HELD), ("id-helper", HELD)];
    let (ctx, narrator) = machine("joined", up(), &addresses, &runner);

    rejoined(&ctx, &["guard".to_owned()]).await;

    assert!(runner.seen().is_empty());
    assert!(narrator.said().is_empty());
}

#[tokio::test]
async fn a_service_that_will_not_be_created_again_is_said_with_why() {
    let runner = Arc::new(Recording::answering(Ok(refused("no space left"))));
    let addresses = [("id-guard", HELD), ("id-client", GONE), ("id-helper", HELD)];
    let (ctx, narrator) = machine("refused", up(), &addresses, &runner);

    rejoined(&ctx, &["client".to_owned()]).await;

    assert!(
        narrator
            .said()
            .iter()
            .any(|line| line.contains("client could not be started again: no space left")),
        "{:?}",
        narrator.said()
    );
}

/// A service left behind whose image is not here and cannot be fetched is left as it is, and
/// said with why.
#[tokio::test]
async fn a_service_whose_image_cannot_be_fetched_is_not_taken_away() {
    let runner = Arc::new(Recording::answering(Ok(refused("manifest unknown"))));
    let addresses = [("id-guard", HELD), ("id-client", GONE), ("id-helper", HELD)];
    let (mut ctx, narrator) = machine("unfetched", up(), &addresses, &runner);
    ctx.seams.images = lemonfiber_fixtures::pulled::Pulled::identifying(&[]);

    rejoined(&ctx, &["client".to_owned()]).await;

    let ran = runner.seen();
    assert!(
        matches!(ran.as_slice(), [only] if only.iter().any(|word| word == "pull")),
        "{ran:?}"
    );
    let said = narrator.said();
    assert!(
        said.iter()
            .any(|line| line.contains("client could not be started again: manifest unknown")),
        "{said:?}"
    );
}

/// A service left behind that mounts the data location is not created again while that is not
/// there: it is said, and nothing is taken away.
#[tokio::test]
async fn a_service_over_a_drive_that_is_gone_is_left_where_it_is_and_said() {
    let runner = obeying();
    let addresses = [("id-guard", HELD), ("id-client", GONE), ("id-helper", HELD)];
    let (mut ctx, narrator) = machine("driveless", up(), &addresses, &runner);
    crate::test_support::drive_gone(&mut ctx);

    rejoined(&ctx, &["guard".to_owned()]).await;

    assert!(runner.seen().is_empty(), "{:?}", runner.seen());
    let said = narrator.said();
    assert!(
        said.iter()
            .any(|line| line.contains("client is left as it is")),
        "{said:?}"
    );
}

/// A service left behind a guard that is still coming up is started again once the guard is
/// ready, and not before.
#[tokio::test(start_paused = true)]
async fn a_service_left_behind_a_guard_still_coming_up_waits_until_it_is_ready() {
    let runner = obeying();
    let engine = Reporting::holding(&["guard", "client"], Lifecycle::Running, Health::Starting)
        .within("client", "id-guard")
        .settling_after(4);
    let addresses = [("id-guard", HELD), ("id-client", GONE)];
    let (mut ctx, narrator) = machine("coming-up", engine, &addresses, &runner);
    ctx.patience = std::time::Duration::from_secs(60);
    let began = tokio::time::Instant::now();

    rejoined(&ctx, &["guard".to_owned()]).await;

    assert!(began.elapsed() >= super::POLL, "{:?}", began.elapsed());
    let said = narrator.said();
    assert!(
        said.iter()
            .any(|line| line.contains("so client is started again")),
        "{said:?}"
    );
}

/// A service that had to wait for the guard it runs behind has the whole bound from when it was
/// started; where nothing was started again, the bound counts from the start, and a guard that
/// used it up leaves none.
#[tokio::test(start_paused = true)]
async fn a_service_that_waited_for_its_guard_has_as_long_as_any_other() {
    let whole = std::time::Duration::from_secs(60);
    let held = |health| {
        Reporting::holding(&["guard", "client"], Lifecycle::Running, health)
            .within("client", "id-guard")
    };
    for (name, engine, took, left) in [
        ("waited", held(Health::Starting).settling_after(21), 10, 60),
        ("in-vain", held(Health::Starting), 60, 0),
    ] {
        let runner = obeying();
        let addresses = [("id-guard", HELD), ("id-client", GONE)];
        let (mut ctx, _) = machine(name, engine, &addresses, &runner);
        ctx.seams.clock = lemonfiber_fixtures::ports::Following::started();
        let began = tokio::time::Instant::now();

        let ctx = bounded(&ctx, &["guard".to_owned()], whole).await;

        assert_eq!(
            (began.elapsed().as_secs(), ctx.left().as_secs()),
            (took, left),
            "{name}"
        );
        assert_eq!(runner.seen().is_empty(), left == 0, "{name}");
    }
}
