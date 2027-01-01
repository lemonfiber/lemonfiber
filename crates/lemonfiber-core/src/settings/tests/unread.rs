//! A setting changed while what runs cannot be read.

use std::sync::Arc;

use lemonfiber_fixtures::support::Reporting;

use super::changing::{Machine, asked, change, code, machine, recorded, running};

const MODE: &str = "comics:mode";

/// The offer reading the change on `machine` makes.
async fn offered(machine: &Machine) -> String {
    change(asked(&machine.ctx, MODE, Some("fast"), None).await)
        .map(|change| change.agreement)
        .unwrap_or_default()
}

/// Whether `said` says what runs could not be read, and what starts each reader.
fn named(said: Option<&str>) -> bool {
    said.is_some_and(|said| {
        said.contains("what runs could not be read")
            && said.contains("lemonfiber up --service kiosk,")
            && said.contains("lemonfiber up --service kiosk-worker")
    })
}

#[tokio::test]
async fn a_setting_changed_where_what_runs_cannot_be_read_names_each_reader() {
    let machine = machine("unread-made", Reporting::absent());

    let reading = change(asked(&machine.ctx, MODE, Some("fast"), None).await);
    let offer = offered(&machine).await;
    let made = change(asked(&machine.ctx, MODE, Some("fast"), Some(&offer)).await);

    for (one, applied) in [(&reading, false), (&made, true)] {
        assert_eq!(one.as_ref().map(|one| one.applied), Some(applied));
        assert!(
            named(
                one.as_ref()
                    .and_then(|one| one.unrestarted.as_ref())
                    .map(crate::error::Reason::why)
                    .as_deref()
            ),
            "{one:?}"
        );
    }
    assert_eq!(recorded(&machine, MODE).as_deref(), Some("fast"));
}

#[tokio::test]
async fn an_offer_read_over_a_silent_engine_is_refused_once_a_reader_is_seen_running() {
    let mut machine = machine("unread-back", Reporting::absent());
    let offer = offered(&machine).await;
    machine.ctx.seams.engine = Arc::new(running(&["kiosk"]));

    let refused = asked(&machine.ctx, MODE, Some("fast"), Some(&offer)).await;

    assert_eq!(code(&refused), Some("SETTING-5"));
    assert!(refused.is_err_and(|problem| problem.meaning.contains("the services it restarts")));
    assert_eq!(recorded(&machine, MODE), None);
}

#[tokio::test]
async fn an_offer_read_over_a_silent_engine_stands_where_no_reader_runs() {
    let mut machine = machine("unread-idle", Reporting::absent());
    let offer = offered(&machine).await;
    machine.ctx.seams.engine = Arc::new(running(&[]));

    let made = change(asked(&machine.ctx, MODE, Some("fast"), Some(&offer)).await);

    assert_eq!(
        made.map(|one| (one.applied, one.unrestarted)),
        Some((true, None))
    );
}

#[tokio::test]
async fn an_offer_answered_once_the_engine_went_silent_is_refused_saying_so() {
    let mut machine = machine("unread-gone", running(&["kiosk"]));
    let offer = offered(&machine).await;
    machine.ctx.seams.engine = Arc::new(Reporting::absent());

    let refused = asked(&machine.ctx, MODE, Some("fast"), Some(&offer)).await;

    assert_eq!(code(&refused), Some("SETTING-5"));
    assert!(
        named(
            refused
                .as_ref()
                .err()
                .and_then(|problem| problem.detail.as_deref())
        ),
        "{refused:?}"
    );
    assert_eq!(recorded(&machine, MODE), None);
}

#[test]
fn what_could_not_be_read_and_what_did_not_come_up_are_both_said() {
    let both = |unread: Option<&str>, unrestarted: Option<&str>| {
        super::super::restarting::both(unread.map(Into::into), unrestarted.map(Into::into))
            .map(|why| why.why())
    };

    assert_eq!(both(None, None), None);
    assert_eq!(both(None, Some("no room")).as_deref(), Some("no room"));
    assert_eq!(
        both(Some("unread"), Some("no room")).as_deref(),
        Some("unread; no room")
    );
}
