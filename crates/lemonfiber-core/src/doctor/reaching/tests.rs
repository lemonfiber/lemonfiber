use std::sync::Arc;

use async_trait::async_trait;

use super::super::{Check, Verdict};
use super::{Reaching, ReachingCheck, Read, Reads};
use crate::error::Problem;

/// What is read, as given.
struct Given(Result<Read, String>);

#[async_trait]
impl Reads for Given {
    async fn read(&self) -> Result<Read, String> {
        self.0.clone()
    }
}

async fn found(read: Result<Read, String>) -> Verdict {
    let check = ReachingCheck::new(Arc::new(Given(read)));
    assert!(check.reports().is_some());
    assert_eq!(check.category(), super::Category::Services);
    let mut found = check.run().await;
    assert_eq!(found.len(), 1);
    found
        .pop()
        .map_or_else(|| unreachable!("one finding"), |finding| finding.verdict)
}

/// `service` of the plugin `charts`, `granted` or not, its fence `older` or not.
fn one(service: &str, granted: bool, older: bool) -> Reaching {
    Reaching {
        plugin: "charts".to_owned(),
        service: service.to_owned(),
        granted,
        older,
    }
}

async fn warned(read: Read) -> Problem {
    match found(Ok(read)).await {
        Verdict::Warn(problem) => problem,
        other => unreachable!("a warning: {other:?}"),
    }
}

/// Every command `problem` offers.
fn offered(problem: &Problem) -> Vec<&str> {
    problem
        .remedies
        .iter()
        .filter_map(|remedy| remedy.detail.as_deref())
        .collect()
}

#[tokio::test]
async fn nothing_reaching_the_core_so_passes_saying_nothing() {
    assert_eq!(
        found(Ok(Read::default())).await,
        Verdict::Pass { note: None }
    );
}

#[tokio::test]
async fn a_service_let_through_and_answered_passes_naming_where_it_reaches() {
    let verdict = found(Ok(Read {
        reaching: vec![one("charts", true, false)],
        opening: Some(Ok("172.17.0.1:20123".to_owned())),
        silent: None,
    }))
    .await;
    assert!(
        matches!(&verdict, Verdict::Pass { note: Some(note) }
            if note.contains("charts (plugin charts)") && note.contains("172.17.0.1:20123")),
        "{verdict:?}"
    );
}

#[tokio::test]
async fn a_service_not_let_through_is_warned_of_with_the_one_command_that_lets_its_plugin() {
    let problem = warned(Read {
        reaching: vec![
            one("charts", false, false),
            one("charts-adapter", false, false),
        ],
        ..Read::default()
    })
    .await;

    assert_eq!(problem.code, crate::error::codes::plugin::CORE_HELD_OFF);
    assert!(
        problem.meaning.contains("charts (plugin charts)")
            && problem.meaning.contains("charts-adapter (plugin charts)"),
        "{problem:?}"
    );
    assert_eq!(
        offered(&problem),
        ["lemonfiber credentials grant charts core"]
    );
}

#[tokio::test]
async fn a_fence_of_an_older_port_is_named_with_the_start_that_creates_it_again() {
    let problem = warned(Read {
        reaching: vec![
            one("charts", true, true),
            one("charts-adapter", true, false),
        ],
        opening: Some(Ok("172.17.0.1:20123".to_owned())),
        silent: None,
    })
    .await;

    assert!(
        problem
            .meaning
            .contains("The fence of charts (plugin charts) was created before")
            && !problem.meaning.contains("charts-adapter"),
        "{problem:?}"
    );
    assert_eq!(offered(&problem), ["lemonfiber up"]);
}

#[tokio::test]
async fn a_fence_left_open_while_the_core_is_silent_says_what_it_stays_open_to() {
    let problem = warned(Read {
        reaching: vec![one("charts", true, false)],
        opening: Some(Ok("172.17.0.1:20123".to_owned())),
        silent: Some("nothing answers there".to_owned()),
    })
    .await;

    assert!(
        problem.meaning.contains("stay open to 172.17.0.1:20123")
            && problem.meaning.contains("whatever else may listen there")
            && problem.meaning.contains("nothing answers there"),
        "{problem:?}"
    );
    assert_eq!(offered(&problem), [crate::listener::HOSTED]);
}

#[tokio::test]
async fn a_fence_kept_closed_says_why() {
    let problem = warned(Read {
        reaching: vec![one("charts", true, false), one("other", false, false)],
        opening: Some(Err("no port is drawn".to_owned())),
        silent: Some("no port is drawn".to_owned()),
    })
    .await;

    assert!(
        problem
            .meaning
            .contains("stays closed to lemonfiber: no port is drawn")
            && problem
                .meaning
                .contains("other (plugin charts) not let through"),
        "{problem:?}"
    );
    assert_eq!(offered(&problem).len(), 2, "{problem:?}");
}

#[tokio::test]
async fn a_record_that_cannot_be_read_is_unverified_and_never_nothing() {
    let verdict = found(Err("it does not read".to_owned())).await;
    assert!(
        matches!(&verdict, Verdict::Unverified { reason, .. } if reason.contains("does not read")),
        "{verdict:?}"
    );
}
