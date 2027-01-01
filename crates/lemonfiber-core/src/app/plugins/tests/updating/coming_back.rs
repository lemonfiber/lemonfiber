//! Which version answers for the household's accounts while an update is undone, and what is left
//! where that one lets somebody keep a role they do not have now.

use std::sync::{Arc, Mutex};

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::{Recording, Reporting, spoke};

use super::super::{PINNED, REPINNED, stack_of};
use super::keeping::{NEWER, held, kept};
use super::undoing::{holding_accounts, last, moved, older_while_closed};
use crate::app::plugins::conformance::{against, witness};
use crate::app::plugins::tests::undo;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::service::Member;
use crate::test_support::media;

/// Whoever is kept out of the older data is kept out through the services of the version that
/// comes back, its adapter among them, and not of the one that is on: updating that one first
/// changes nothing of it.
#[tokio::test(start_paused = true)]
async fn the_version_coming_back_answers_for_its_own_accounts() {
    let (mut ctx, _) = holding_accounts(moved("undone-answering").await);
    let closed = stack_of(&ctx).join(".lemonfiber-closed.yml");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let told = Arc::clone(&seen);
    ctx.seams.runner = Arc::new(Recording::answering(Ok(spoke(""))).on("up", move || {
        let text = std::fs::read_to_string(&closed);
        if let (Ok(text), Ok(mut told)) = (text, told.lock()) {
            told.push((text.contains(PINNED), text.contains(REPINNED)));
        }
    }));

    let _ = undo(&ctx, last(&ctx)).await;

    let seen = seen.lock().map(|seen| seen.clone()).unwrap_or_default();
    assert_eq!(seen, [(true, false)]);
}

/// Where the adapter that comes back lets somebody keep a role they do not have now, the newer
/// version runs on with its data and the version kept stays. The refusal names them and why, says
/// that another try ends the same way and that any update loses the version kept, and gives
/// nobody the role.
#[tokio::test(start_paused = true)]
async fn a_role_the_older_adapter_keeps_turns_the_undo_back_with_everything_as_it_was() {
    let (mut ctx, seen) = holding_accounts(moved("undone-role").await);
    media::moved_in(&ctx);
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["kiosk"], Lifecycle::Running, Health::Healthy)
            .alongside(media::running()),
    );
    let mut ada = media::member("a7f3", "Ada", true);
    ada.access.administrator = true;
    let dora = media::member("d0ra", "Dora", true);
    let mut administering = dora.clone();
    administering.access.administrator = true;
    let holding = |members: &[Member]| {
        let mut routes = media::household(members, &dora, &[]);
        routes.insert(0, (media::identity("suspend"), vec![media::refusing()]));
        routes.push(("/api/v1/libraries", vec![Answer::reply(200, "[]")]));
        Fake::by_path_in_turn(routes)
    };
    let (now, older) = (
        holding(&[ada.clone(), dora.clone()]),
        holding(&[ada, administering]),
    );
    let ctx = ctx.with_http(older_while_closed(&seen, now, older));
    witness(&ctx, "kiosk", "media.serve", None).nonconforming("playing", "the newer one");

    let refused = undo(&ctx, last(&ctx)).await.err();

    let ways: Vec<String> = refused
        .iter()
        .flat_map(|one| &one.remedies)
        .map(|one| format!("{} {:?}", one.action, one.detail))
        .collect();
    let said = super::undoing::why(refused);
    for words in [
        "Dora administers kiosk",
        "ends the same way",
        "is on again, with its data",
    ] {
        assert!(said.contains(words), "{words}: {said}");
    }
    let way = ways.concat();
    let at = |words: &str| way.find(words);
    let (loss, step) = (
        at("replaces the version kept and the older data"),
        at("lemonfiber plugin update kiosk"),
    );
    assert!(ways.len() == 1 && loss.is_some() && loss < step, "{way}");
    assert!(way.contains("may not be able to read"), "{way}");
    assert!(
        !said.contains("give") && !way.contains("role"),
        "{said} {way}"
    );
    let register = crate::app::plugins::read_or_empty(&ctx);
    let version = register.holds("kiosk").map(|one| one.version.as_str());
    assert_eq!(version, Some("1.3.0"));
    assert!(against(&ctx, "kiosk", "media.serve").is_some_and(|why| why.contains("the newer one")));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
    assert_eq!(kept(&ctx), vec!["kiosk"]);
    let still = last(&ctx).and_then(|at| crate::app::plugins::aside::earlier(&ctx, "kiosk", at));
    assert!(still.is_some_and(|(aside, _)| aside.was.version == "1.2.0"));
}
