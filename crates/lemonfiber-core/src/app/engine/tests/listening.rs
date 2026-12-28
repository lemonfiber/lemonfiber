//! A start over a stack whose services tell the core what happened has the core listen for
//! them from before anything comes up until the command ends.

use std::sync::{Arc, Mutex};

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::support::{spoke, Recording};

use super::sweeping::{machine_running, running};
use crate::app::Command;
use crate::listener::{tests::Ports, HOSTED};
use crate::platform::Environment;

#[tokio::test]
async fn a_start_listens_until_it_ends_and_says_last_that_nothing_does_from_then_on() {
    let ports = Ports::default();
    let at_up = Arc::new(Mutex::new(Vec::new()));
    let (noted, listening) = (Arc::clone(&at_up), ports.clone());
    let runner = Recording::answering(Ok(spoke(""))).on("up", move || {
        if let Ok(mut at_up) = noted.lock() {
            *at_up = listening.ours();
        }
    });
    let networks = Networked::holding(&[("lemonfiber", "theirs")]);
    let (dir, ctx) = machine_running("listening", &networks, Arc::new(runner), running(&[]));
    let heard = Arc::new(Heard::default());
    let mut ctx = ctx
        .with_program(crate::test_support::fencing::alone())
        .with_random(Arc::new(lemonfiber_adapters::Os))
        .with_listening(Arc::new(ports.clone()))
        .with_narrator(Arc::clone(&heard) as Arc<dyn crate::ports::Narrator>);
    ctx.environment = Environment::MacOs;
    ctx.settings.companion = Some(dir.join("config"));
    crate::test_support::adapted::parts_recorded(&ctx);

    let came_to = crate::app::dispatch(
        Command::Up {
            forms: vec!["library".to_owned()],
            offer: None,
        },
        &ctx,
    )
    .await;

    let at_up = at_up.lock().map(|at| at.len()).unwrap_or_default();
    assert_eq!(at_up, 1, "{came_to:?}");
    assert!(ports.ours().is_empty());
    let said = heard.said();
    assert!(
        said.last().is_some_and(|last| last.contains(HOSTED)),
        "{said:?}"
    );
    assert_eq!(
        said.iter().filter(|line| line.contains(HOSTED)).count(),
        1,
        "{said:?}"
    );
}
