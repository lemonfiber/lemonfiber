use lemonfiber_fixtures::guarded::Kept;

use super::{Unguarded, guard};
use crate::ports::service::{Addressee, Answers, Guarded, MAY, Undeclarable};

const PROXY: &str = "10.80.96.3";

const PASS: &str = "http://10.80.96.1/pass";

const UPSTREAM: &str = "http://jellyfin:8096";

const ADAPTER: &str = "http://jellyfin-adapter:8080";

/// The envelope around Jellyfin's declaration, its question sent to the media server.
fn envelope() -> Guarded {
    Guarded {
        declared: declared::declared(),
        upstream: UPSTREAM.to_owned(),
        adapter: None,
        proxy: PROXY.to_owned(),
        pass: PASS.to_owned(),
        kept_out: Vec::new(),
    }
}

/// `envelope()` with its question the one a guard sends the adapter.
fn asking_the_adapter(adapter: Option<&str>) -> Guarded {
    let mut guarded = envelope();
    if let Some(question) = guarded.declared.question.as_mut() {
        question.to = Addressee::Adapter;
        MAY.clone_into(&mut question.path);
        question.answers = Answers::from_adapter();
    }
    for path in &mut guarded.declared.bytes {
        path.space = Some("item".to_owned());
    }
    guarded.adapter = adapter.map(str::to_owned);
    guarded
}

#[tokio::test]
async fn the_guard_is_handed_the_declaration_verbatim_with_where_it_reaches_and_whom_it_trusts() {
    let kept = Kept::default();
    assert!(guard(&kept, envelope()).await.is_ok());
    assert_eq!(kept.handed(), [envelope()]);
    let adapter = Kept::default();
    let asked = asking_the_adapter(Some(ADAPTER));
    assert!(guard(&adapter, asked.clone()).await.is_ok());
    assert_eq!(adapter.handed(), [asked]);
}

#[tokio::test]
async fn a_declaration_that_fails_its_check_is_refused_and_never_handed_to_the_guard() {
    let kept = Kept::default();
    let mut guarded = envelope();
    guarded.declared.question = None;
    assert!(matches!(
        guard(&kept, guarded).await,
        Err(Unguarded::Undeclarable(Undeclarable::Unasked { .. }))
    ));
    assert!(kept.handed().is_empty());
}

#[tokio::test]
async fn an_envelope_that_does_not_say_where_its_question_goes_is_refused_and_never_handed() {
    let kept = Kept::default();
    let mut nowhere = Vec::new();
    for upstream in [
        "",
        "jellyfin:8096",
        "http://jellyfin:8096/under",
        "http://u@jellyfin",
    ] {
        let mut guarded = envelope();
        upstream.clone_into(&mut guarded.upstream);
        nowhere.push(guarded);
    }
    nowhere.push(asking_the_adapter(None));
    nowhere.push(asking_the_adapter(Some("jellyfin-adapter")));
    let mut beside = envelope();
    beside.adapter = Some("//elsewhere".to_owned());
    nowhere.push(beside);
    for guarded in nowhere {
        let said = format!("{guarded:?}");
        assert!(
            matches!(guard(&kept, guarded).await, Err(Unguarded::Unaddressed(_))),
            "{said}"
        );
    }
    assert!(kept.handed().is_empty());
}

#[tokio::test]
async fn a_guard_that_refuses_the_envelope_is_said_to_have_refused_it() {
    let kept = Kept::refusing();
    assert!(matches!(
        guard(&kept, envelope()).await,
        Err(Unguarded::Untaken(_))
    ));
}

mod declared;
