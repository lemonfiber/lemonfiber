use super::{Household, PlayingCheck, CHECK};
use crate::doctor::{Category, Check as _, Verdict};
use crate::error::codes::play::{NO_BROWSER_ROUTE, PASSLESS};
use crate::ports::service::{Access, Member};
use crate::screening::door::Unrouted;
use crate::screening::Lacking;

fn every() -> [Lacking; 7] {
    [
        Lacking::Route(Unrouted::Unread),
        Lacking::Route(Unrouted::Proxy),
        Lacking::Route(Unrouted::Guard),
        Lacking::Route(Unrouted::Contested(crate::doctor::keeping_out::Contested {
            said: "one and two each guard".to_owned(),
            choosing: "lemonfiber wiring fill stream.guard one".to_owned(),
        })),
        Lacking::Route(Unrouted::Domain),
        Lacking::Pass,
        Lacking::Answer,
    ]
}

async fn found(lacking: Option<Lacking>, household: Household) -> Option<Verdict> {
    let found = PlayingCheck::new(lacking, household).run().await;
    let [finding] = found.as_slice() else {
        return None;
    };
    assert_eq!(finding.check, CHECK);
    Some(finding.verdict.clone())
}

#[tokio::test]
async fn a_browser_that_plays_passes_whoever_is_there() {
    for household in [Household::Somebody, Household::Nobody, Household::Unread] {
        assert_eq!(
            found(None, household).await,
            Some(Verdict::Pass { note: None })
        );
    }
}

/// A warning and never a failure, whichever part is missing, saying what is, the way out
/// and how it is set aside.
#[tokio::test]
async fn somebody_who_can_play_nothing_is_a_warning_that_can_be_set_aside() {
    for lacking in every() {
        let Some(Verdict::Warn(problem)) = found(Some(lacking.clone()), Household::Somebody).await
        else {
            unreachable!("{lacking:?} is no warning");
        };
        let code = match lacking {
            Lacking::Route(_) => NO_BROWSER_ROUTE,
            Lacking::Pass | Lacking::Answer => PASSLESS,
        };
        assert_eq!(problem.code, code);
        assert_eq!(problem.detail.as_deref(), Some(lacking.said()));
        assert_eq!(problem.remedies.first(), Some(&lacking.remedy()));
        assert_eq!(
            problem
                .remedies
                .last()
                .and_then(|remedy| remedy.detail.as_deref()),
            Some("lemonfiber doctor --accept services.browser-playing")
        );
    }
}

#[tokio::test]
async fn an_empty_household_is_told_as_information_and_an_unread_one_as_unread() {
    for lacking in every() {
        assert!(matches!(
            found(Some(lacking.clone()), Household::Nobody).await,
            Some(Verdict::Pass { note: Some(note) }) if note.contains(lacking.said())
        ));
        assert!(matches!(
            found(Some(lacking.clone()), Household::Unread).await,
            Some(Verdict::Skipped { reason }) if reason.contains(lacking.said())
        ));
    }
}

/// Whoever runs the media server is no member who misses anything, and an invitation nobody
/// has taken up is somebody.
#[test]
fn whoever_runs_the_media_server_alone_is_nobody_in_the_household() {
    let account = |administrator, claimed| Member {
        claimed,
        access: Access {
            administrator,
            ..Access::default()
        },
        ..Member::default()
    };
    assert_eq!(Household::of(None), Household::Unread);
    assert_eq!(Household::of(Some(&[])), Household::Nobody);
    assert_eq!(
        Household::of(Some(&[account(true, true)])),
        Household::Nobody
    );
    assert_eq!(
        Household::of(Some(&[account(true, true), account(false, false)])),
        Household::Somebody
    );
}

#[test]
fn it_is_a_services_check() {
    let check = PlayingCheck::new(None, Household::Nobody);
    assert_eq!(check.category(), Category::Services);
}
