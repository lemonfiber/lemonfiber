//! An administrator's role taken away since the update, what an undo stops and switches off as
//! it is said beforehand, and accounts of a service the stack runs itself.

use std::collections::BTreeMap;
use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::Reporting;

use super::super::{closing, staying, Aside, Returning};
use super::{answering_after, house, keeping_out, kept, with_a_door, DOOR};
use crate::app::staying::Staying;
use crate::ports::service::Member;
use crate::test_support::media;

/// What an undo came to for Bea, who administered the media server when its data was copied and
/// is a member since, `after` being who it says is in it once she was switched off and `on` what
/// it answers to switching her on, with what it was asked.
async fn demoted(
    name: &str,
    after: Answer,
    on: Answer,
) -> (Result<(), String>, Vec<String>, Arc<Fake>) {
    let (ctx, _) = house(name, true);
    let mut own = media::member("own", "admin", true);
    own.access.administrator = true;
    let member = media::member("b8e4", "Bea", true);
    let mut bea = member.clone();
    bea.access.administrator = true;
    let mut routes = media::household(&[own.clone(), bea.clone()], &member, &[]);
    let older = media::answered(&[own.clone(), bea]);
    routes.insert(0, (media::identity("household"), vec![older, after]));
    routes.insert(0, (media::identity("claimable"), vec![on]));
    let http = Fake::by_path_in_turn(routes);
    let ctx = ctx.with_http(http.clone());
    let staying = Staying {
        now: Some(vec![own, member]),
        removed: Vec::new(),
        ..Staying::default()
    };
    let Some((came, out)) = keeping_out(&ctx, &staying).await else {
        unreachable!("the media server is installed");
    };
    let said = out.said.into_iter().map(|one| one.because).collect();
    (came, said, http)
}

/// Bea, switched off, who administers the media server still or does not.
fn bea_off(administers: bool) -> [Member; 1] {
    let mut bea = media::member("b8e4", "Bea", true);
    bea.access.disabled = true;
    bea.access.administrator = administers;
    [bea]
}

/// Somebody who has stopped administering the media server since comes back as a member who signs
/// in as before, and is named.
#[tokio::test(start_paused = true)]
async fn an_undo_gives_nobody_an_administrators_role_back() {
    let after = media::answered(&bea_off(false));
    let (came, said, http) = demoted("closed-role", after, media::taken()).await;

    assert_eq!(came, Ok(()));
    assert!(
        said.iter()
            .any(|one| one.contains("a role taken from them since")
                && one.contains("how many wrong passwords")),
        "{said:?}"
    );
    let sent = http.requests();
    assert_eq!(media::asked_about(&sent, "suspend"), ["b8e4"]);
    assert_eq!(media::asked_about(&sent, "claimable"), ["b8e4"]);
}

/// Where the role stays on an account that is off, or she cannot be switched on again, the undo
/// goes on with her off, and what lets her in again is said.
#[tokio::test(start_paused = true)]
async fn somebody_whose_role_cannot_be_taken_alone_stays_off_and_is_named() {
    let (kept, unlit) = (
        "switch the account on and take the role from them",
        "could not be switched on again",
    );
    for (name, administers, on, words, asked) in [
        ("closed-role-kept", true, media::taken(), kept, 0),
        ("closed-role-off", false, media::refusing(), unlit, 1),
    ] {
        let after = media::answered(&bea_off(administers));
        let (came, said, http) = demoted(name, after, on).await;
        assert_eq!(came, Ok(()));
        assert!(
            said.iter()
                .any(|one| one.contains(words) && one.contains("lemonfiber reissue Bea")),
            "{said:?}"
        );
        let sent = http.requests();
        assert_eq!(media::asked_about(&sent, "suspend"), ["b8e4"]);
        assert_eq!(media::asked_about(&sent, "claimable").len(), asked);
    }
}

/// An answer that she is switched off is not believed: where the media server says she is on and
/// administers it, or does not say, the undo is turned back.
#[tokio::test(start_paused = true)]
async fn an_account_not_read_back_as_switched_off_turns_the_undo_back() {
    let mut on = media::member("b8e4", "Bea", true);
    on.access.administrator = true;
    let other = media::member("c1a2", "Carl", true);
    for (name, after, words) in [
        (
            "closed-role-lit",
            media::answered(&[on]),
            "Bea is not switched off",
        ),
        (
            "closed-role-gone",
            media::answered(&[other]),
            "Bea is not switched off",
        ),
        ("closed-role-untold", media::refusing(), "could not be read"),
    ] {
        let (came, _, http) = demoted(name, after, media::taken()).await;
        assert!(
            came.as_ref().is_err_and(|why| why.contains(words)),
            "{came:?}"
        );
        assert!(media::asked_about(&http.requests(), "claimable").is_empty());
    }
}

/// What an undo came to for Bea as [`demoted`] has her, where the media server refuses to switch
/// her off and says `after` that who is in it.
async fn unshut(name: &str, after: Member) -> Option<(Result<(), String>, super::KeptOut)> {
    let (ctx, _) = house(name, true);
    let mut own = media::member("own", "admin", true);
    own.access.administrator = true;
    let member = media::member("b8e4", "Bea", true);
    let mut bea = member.clone();
    bea.access.administrator = true;
    let mut routes = media::household(&[own.clone(), bea.clone()], &member, &[]);
    let turns = vec![
        media::answered(&[own.clone(), bea]),
        media::answered(&[after]),
    ];
    routes.insert(0, (media::identity("household"), turns));
    routes.insert(0, (media::identity("suspend"), vec![media::refusing()]));
    let ctx = ctx.with_http(Fake::by_path_in_turn(routes));
    let staying = Staying {
        now: Some(vec![own, member]),
        removed: Vec::new(),
        ..Staying::default()
    };
    keeping_out(&ctx, &staying).await
}

/// Where the media server refuses to switch her off, what it says after decides: an account that is
/// off keeps her out, the role gone and the account on is all she was to lose, and otherwise the
/// undo is turned back for good, saying why another try or an update of the plugin first does not
/// help.
#[tokio::test(start_paused = true)]
async fn a_refusal_to_switch_somebody_off_is_judged_by_what_is_read_back() {
    let member = media::member("b8e4", "Bea", true);
    let mut still = member.clone();
    still.access.administrator = true;

    let mut shut = still.clone();
    shut.access.disabled = true;
    let off = unshut("closed-role-shut", shut).await;
    assert!(
        off.as_ref().is_some_and(|(came, out)| came.is_ok()
            && out.said.iter().any(|one| one
                .because
                .contains("switch the account on and take the role from them"))),
        "{off:?}"
    );

    let taken = unshut("closed-role-alone", member).await;
    assert!(
        taken.as_ref().is_some_and(|(came, out)| came.is_ok()
            && out
                .said
                .iter()
                .any(|one| one.because.contains("they sign in as a member"))),
        "{taken:?}"
    );

    let kept = unshut("closed-role-on", still).await;
    assert!(
        kept.as_ref().is_some_and(|(came, out)| out.is_lasting
            && came.as_ref().is_err_and(
                |why| why.contains("Bea administers") && why.contains("ends the same way")
            )),
        "{kept:?}"
    );
}

/// An administrator switched off for another reason is not switched on again.
#[tokio::test(start_paused = true)]
async fn an_administrator_who_left_stays_off() {
    let (ctx, _) = house("closed-role-left", true);
    let mut own = media::member("own", "admin", true);
    own.access.administrator = true;
    let mut bea = media::member("b8e4", "Bea", true);
    bea.access.administrator = true;
    let http = answering_after(&[own.clone(), bea.clone()], &bea_off(true), &bea);
    let ctx = ctx.with_http(http.clone());
    let staying = Staying {
        now: Some(vec![own]),
        removed: Vec::new(),
        ..Staying::default()
    };

    let came = keeping_out(&ctx, &staying).await;

    let said = |words: &str| {
        came.as_ref().is_some_and(|(came, out)| {
            came.is_ok() && out.said.iter().any(|one| one.because.contains(words))
        })
    };
    assert!(said("they were not in the household any more"), "{came:?}");
    assert!(
        said("does not say that switching it off took that role"),
        "{came:?}"
    );
    assert!(!said("make them administrator again"), "{came:?}");
    assert!(media::asked_about(&http.requests(), "claimable").is_empty());
}

/// The version kept, with the data of its media server.
fn with_data(aside: Option<Aside>) -> Option<Aside> {
    aside.map(|aside| Aside {
        state: BTreeMap::from([(media::PLUGIN.to_owned(), Vec::new())]),
        ..aside
    })
}

/// What leads the household to the accounts and whose accounts are switched off is said before
/// anything stops, what cannot be told to run among it, and nothing where no accounts come back.
#[tokio::test(start_paused = true)]
async fn what_stops_and_whose_accounts_are_switched_off_is_said_beforehand() {
    let ctx = with_a_door(house("closed-foretold", true).0);
    let mut unread = ctx.clone();
    unread.seams.engine = Arc::new(Reporting::absent());
    let at = std::path::PathBuf::new();
    let installed = crate::app::plugins::read_or_empty(&ctx);
    let Some((manifest, bare)) = ctx.stack.manifest().ok().zip(kept(&ctx, &[])) else {
        unreachable!("the media server is installed");
    };
    let holding = with_data(Some(bare.clone())).unwrap_or_else(|| bare.clone());
    let returning = |aside| Returning { aside, at: &at };
    let of = (&manifest, installed.installed());

    for ctx in [&ctx, &unread] {
        let said = closing(ctx, &returning(&holding), of).await;
        let targets: Vec<&str> = said.iter().map(|one| one.target.as_str()).collect();
        assert!(
            targets.first().is_some_and(|one| one.contains(DOOR)),
            "{said:?}"
        );
        assert!(
            said.iter().any(|one| one.because.contains("switched off")
                && one.because.contains("comes back without that role")),
            "{said:?}"
        );
    }
    assert!(closing(&ctx, &returning(&bare), of).await.is_empty());
    let (alone, _) = house("closed-foretold-alone", true);
    let said = closing(&alone, &returning(&holding), (&manifest, &[])).await;
    assert_eq!(said.len(), 1, "{said:?}");
}

/// Older accounts of a service the stack runs itself are not put back: nobody could be kept out
/// of them.
#[tokio::test(start_paused = true)]
async fn an_undo_that_would_put_accounts_back_in_the_stacks_own_service_is_refused() {
    let (ctx, _) = house("closed-stacks-own", true);
    let Some((manifest, mut aside)) = ctx.stack.manifest().ok().zip(with_data(kept(&ctx, &[])))
    else {
        unreachable!("the media server is installed");
    };
    aside.was.services.clear();
    let at = std::path::PathBuf::new();
    let returning = Returning {
        aside: &aside,
        at: &at,
    };

    let refused = staying(&ctx, &returning, &manifest).await.err();

    assert!(refused.is_some_and(|why| why.meaning.contains("a service the stack runs itself")),);
}
