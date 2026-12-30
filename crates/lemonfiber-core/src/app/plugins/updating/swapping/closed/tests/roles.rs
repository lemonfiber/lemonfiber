//! An administrator's role taken away since the update, what an undo stops and switches off as
//! it is said beforehand, and accounts of a service the stack runs itself.

use std::collections::BTreeMap;
use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::Reporting;

use super::super::{closing, staying, Aside, Returning};
use super::{house, keeping_out, kept, with_a_door, DOOR};
use crate::app::staying::Staying;
use crate::test_support::media;

/// What an undo came to for Bea, who administered the media server when its data was copied and
/// is a member since, `after` being who it says is in it once that role was taken, with what it
/// was asked and what an account is switched on with answering `on`.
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
    };
    let Some((came, out)) = keeping_out(&ctx, &staying).await else {
        unreachable!("the media server is installed");
    };
    let said = out.said.into_iter().map(|one| one.because).collect();
    (came, said, http)
}

/// Somebody who has stopped administering the media server since comes back as a member who can
/// sign in, and is named.
#[tokio::test(start_paused = true)]
async fn an_undo_gives_nobody_an_administrators_role_back() {
    let mut off = media::member("b8e4", "Bea", true);
    off.access.disabled = true;
    let (came, said, http) = demoted("closed-role", media::answered(&[off]), media::taken()).await;

    assert_eq!(came, Ok(()));
    assert!(
        said.iter()
            .any(|one| one.contains("a role taken from them since")),
        "{said:?}"
    );
    let sent = http.requests();
    assert_eq!(media::asked_about(&sent, "suspend"), ["b8e4"]);
    assert_eq!(media::asked_about(&sent, "claimable"), ["b8e4"]);
}

/// Where the role stays, nobody can tell, or the account cannot be switched on as a member, the
/// undo goes no further, and why is said.
#[tokio::test(start_paused = true)]
async fn a_role_that_cannot_be_taken_again_turns_the_undo_back() {
    let mut still = media::member("b8e4", "Bea", true);
    still.access.administrator = true;
    let member = media::member("b8e4", "Bea", true);
    for (name, after, on, words) in [
        (
            "closed-role-kept",
            media::answered(&[still]),
            media::taken(),
            "Bea still administers it",
        ),
        (
            "closed-role-untold",
            media::refusing(),
            media::taken(),
            "could not be removed from it",
        ),
        (
            "closed-role-off",
            media::answered(&[member]),
            media::refusing(),
            "Bea: ",
        ),
    ] {
        let (came, _, _) = demoted(name, after, on).await;
        assert!(
            came.as_ref().is_err_and(|why| why.contains(words)),
            "{came:?}"
        );
    }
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
                && one.because.contains("comes back as a member")),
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
