use std::sync::Arc;

use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::Reporting;
use lemonfiber_manifest::Criticality;

use super::{inside, marked, waiting};
use crate::app::Ctx;
use crate::docker::{Service, State};
use crate::ports::docker::{Health, Lifecycle};

/// A project with `client` inside the network of `guard`, and `apart` in one of its own.
const SHARING: &str = "\
services:
  guard:
    image: guard:1
  client:
    image: client:1
    network_mode: service:guard
  apart:
    image: apart:1
";

/// What the waiting program says after a while, and what it says once it is over.
const NOT_YET: &str = "fence: not started yet: /init waits: nothing answers on port 8000 yet";
const STARTED: &str = "fence: started: /init";

/// A machine running the project, its engine saying `lines` of its services in order.
fn machine(name: &str, lines: &[(&str, &str)]) -> Ctx {
    let dir = Scratch::new(&format!("awaiting-{name}"));
    let _ = std::fs::write(dir.join(crate::project::FILE), SHARING);
    let engine = lines.iter().fold(
        Reporting::holding(
            &["guard", "client", "apart"],
            Lifecycle::Running,
            Health::None,
        ),
        |engine, (service, line)| engine.saying(service, line),
    );
    crate::test_support::a_context()
        .engine(Arc::new(engine))
        .stack_in(dir)
        .build()
}

/// The service `id` in `state`.
fn service(id: &str, state: State) -> Service {
    Service {
        id: id.to_owned(),
        name: id.to_owned(),
        describes: String::new(),
        profile: String::new(),
        forms: Vec::new(),
        state,
        criticality: Criticality::Core,
        depends_on: Vec::new(),
        exit: None,
    }
}

#[tokio::test]
async fn a_service_whose_last_word_is_that_it_waits_is_said_to_wait() {
    for (name, lines, waits) in [
        ("waits", &[("client", NOT_YET)][..], true),
        (
            "gave-up",
            &[("client", "fence: not started: /init waited 60 seconds")],
            true,
        ),
        (
            "started",
            &[("client", NOT_YET), ("client", STARTED)],
            false,
        ),
        ("silent", &[], false),
        ("another", &[("apart", NOT_YET), ("guard", NOT_YET)], false),
    ] {
        let ctx = machine(name, lines);
        for state in [State::Running, State::CrashLooping, State::Starting] {
            let client = Service {
                depends_on: vec!["another".to_owned()],
                ..service("client", state)
            };
            let read = marked(&ctx, vec![client, service("apart", state)]).await;
            let states: Vec<State> = read.iter().map(|one| one.state).collect();
            let expected = if waits { State::AwaitingGuard } else { state };
            assert_eq!(states, [expected, state], "{name}");
            let needs = read.first().map(|one| one.depends_on.clone());
            let needed = if waits { "guard" } else { "another" };
            assert_eq!(needs, Some(vec![needed.to_owned()]), "{name}");
        }
    }
}

#[tokio::test]
async fn one_that_is_up_stopped_or_gone_is_left_as_it_is() {
    let ctx = machine("settled", &[("client", NOT_YET)]);
    for state in [State::Healthy, State::Stopped, State::Absent] {
        let read = marked(&ctx, vec![service("client", state)]).await;
        assert_eq!(read.first().map(|one| one.state), Some(state));
    }
    assert!(waiting(&ctx, &["apart".to_owned()]).await.is_empty());
    assert_eq!(inside(&ctx), [("client".to_owned(), "guard".to_owned())]);
}
