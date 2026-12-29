use std::sync::Arc;

use async_trait::async_trait;

use super::super::{Check, Verdict};
use super::{Grants, WithheldCheck};
use crate::credential::{GrantState, Granted};
use crate::plugin::Whose;

/// Credentials waiting as given, or a record that cannot be read.
struct Waiting(Result<Vec<Granted>, ()>);

#[async_trait]
impl Grants for Waiting {
    async fn withheld(&self) -> Result<Vec<Granted>, ()> {
        self.0.clone()
    }
}

async fn found(withheld: Result<Vec<Granted>, ()>) -> Vec<Verdict> {
    WithheldCheck::new(Arc::new(Waiting(withheld)))
        .run()
        .await
        .into_iter()
        .map(|finding| finding.verdict)
        .collect()
}

/// The Usenet login, waiting for a grant to the Usenet client's plugin.
fn the_login() -> Granted {
    Granted {
        plugin: "sabnzbd".to_owned(),
        credential: "USENET_PASS".to_owned(),
        owner: Whose::Operator,
        of: None,
        serves: "download.usenet".to_owned(),
        asks: Some("sabnzbd".to_owned()),
        state: GrantState::Waiting,
        at: None,
    }
}

#[tokio::test]
async fn nothing_waiting_passes() {
    assert!(matches!(
        found(Ok(Vec::new())).await.as_slice(),
        [Verdict::Pass { .. }]
    ));
}

#[tokio::test]
async fn a_credential_withheld_is_warned_of_with_why_and_the_grant_that_cures_it() {
    let verdicts = found(Ok(vec![the_login()])).await;

    let [Verdict::Warn(problem)] = verdicts.as_slice() else {
        unreachable!("one warning: {verdicts:?}")
    };
    assert_eq!(problem.code, crate::error::codes::plugin::GRANT_WAITING);
    assert!(
        problem.summary.contains("USENET_PASS is not handed"),
        "{problem:?}"
    );
    assert!(
        problem.meaning.contains("fills download.usenet"),
        "{problem:?}"
    );
    assert_eq!(
        problem
            .remedies
            .first()
            .and_then(|remedy| remedy.detail.as_deref()),
        Some("lemonfiber credentials grant sabnzbd USENET_PASS")
    );
}

#[tokio::test]
async fn two_withheld_are_named_together() {
    let mut key = the_login();
    key.credential = "INDEXER_APIKEY".to_owned();
    key.serves = "indexer.search".to_owned();

    let verdicts = found(Ok(vec![the_login(), key])).await;

    assert!(
        matches!(verdicts.as_slice(), [Verdict::Warn(problem)]
            if problem.summary.contains("USENET_PASS, INDEXER_APIKEY are")),
        "{verdicts:?}"
    );
}

#[tokio::test]
async fn an_unreadable_record_is_unverified() {
    assert!(matches!(
        found(Err(())).await.as_slice(),
        [Verdict::Unverified { .. }]
    ));
}
