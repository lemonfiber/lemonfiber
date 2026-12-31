use std::collections::BTreeSet;

use axum::http::StatusCode;
use lemonfiber_core::app::{conditions, member_faults, Ctx, Outcome};
use lemonfiber_core::model::{
    Episode, Held, HeldReport, HouseholdReport, Located, PartWay, PartWayReport, PlayReport,
    PlayingReport, Season, Title, TitleReport, TunedReport,
};
use lemonfiber_core::ports::service::Medium;
use lemonfiber_error::codes::admit::UNCONFIRMED;
use lemonfiber_error::codes::play::{
    DOOR_UNREADY, NOT_AN_ITEM, NO_BROWSER_ROUTE, PASSLESS, SERVER_SILENT,
};
use lemonfiber_error::codes::wish::NOT_WORKING;
use lemonfiber_error::household::{Obstacle, TOLD, UNTOLD};
use lemonfiber_error::{Code, Problem, Remedy};

use super::super::{checked, heard};
use super::{ctx_at, held, routed, UNSAID};
use crate::admission::{Caller, Knocking};
use crate::read::answered_for;
use crate::spoken::{true_to, Audience};

/// The type of the contract that says of an act a mark stalls that it is not working: the
/// mark is what the operator is shown.
const MARKED: &str = "StalledAct";

/// A title nothing locates, for `code`.
fn unlocated(code: Code) -> Held {
    Held {
        id: "0123456789abcdef0123456789abcdef".to_owned(),
        title: "Dune".to_owned(),
        year: None,
        medium: Medium::Film,
        at: Located {
            unlocated: Some(Obstacle::new(code, UNSAID)),
            ..Located::default()
        },
    }
}

/// A title located, where `held` says so, with `seasons`.
fn title(held: Held, seasons: Vec<Season>) -> Outcome {
    Outcome::Title(TitleReport {
        title: Some(Title {
            held,
            overview: None,
            minutes: None,
            genres: Vec::new(),
            certificate: None,
            released: None,
            seasons,
        }),
        ..TitleReport::default()
    })
}

/// Every answer that can hold something in the way, holding `code` in one place, by the
/// type of the contract that place is in.
fn answers(code: Code) -> Vec<(&'static str, Outcome)> {
    let findings = vec![Obstacle::new(code, UNSAID)];
    let one = Some(Obstacle::new(code, UNSAID));
    let located = || Held {
        at: Located::default(),
        ..unlocated(code)
    };
    let season = Season {
        id: "1".to_owned(),
        name: "Season 1".to_owned(),
        number: Some(1),
        episodes: vec![Episode {
            held: unlocated(code),
            number: Some(1),
            overview: None,
            minutes: None,
        }],
    };
    vec![
        (
            "HouseholdReport",
            Outcome::Household(HouseholdReport {
                findings: findings.clone(),
                ..HouseholdReport::default()
            }),
        ),
        (
            "HeldReport",
            Outcome::Held(HeldReport {
                findings: findings.clone(),
                ..HeldReport::default()
            }),
        ),
        (
            "Held",
            Outcome::Held(HeldReport {
                holdings: vec![located(), unlocated(code)],
                ..HeldReport::default()
            }),
        ),
        (
            "PlayingReport",
            Outcome::Playing(PlayingReport {
                findings: findings.clone(),
                ..PlayingReport::default()
            }),
        ),
        ("Title", title(unlocated(code), Vec::new())),
        ("Episode", title(located(), vec![season])),
        (
            "PartWayReport",
            Outcome::PartWay(PartWayReport {
                findings,
                ..PartWayReport::default()
            }),
        ),
        (
            "PartWay",
            Outcome::PartWay(PartWayReport {
                part_way: vec![PartWay {
                    held: unlocated(code),
                    position: 1,
                    length: None,
                }],
                ..PartWayReport::default()
            }),
        ),
        (
            "TunedReport",
            Outcome::Tuned(TunedReport {
                unlocated: one.clone(),
                ..TunedReport::default()
            }),
        ),
        (
            "PlayReport",
            Outcome::Play(PlayReport {
                unlocated: one,
                ..PlayReport::default()
            }),
        ),
    ]
}

/// What `answered` tells `audience`, put to what the operator is told, and its body.
fn told(ctx: &Ctx, answered: Result<Outcome, Box<Problem>>, audience: Audience) -> String {
    let reply = answered_for(answered, audience);
    heard(ctx, audience, &routed(reply.response()));
    reply.body.unwrap_or_default()
}

/// Every type of the contract that holds something in the way is one of [`answers`], or the
/// one a mark speaks for.
#[test]
fn every_answer_that_can_hold_something_in_the_way_is_held_here() {
    let defs = concat!(env!("CARGO_MANIFEST_DIR"), "/../../contract/web-api/defs");
    let holding: BTreeSet<String> = std::fs::read_dir(defs)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            std::fs::read_to_string(path).is_ok_and(|text| text.contains("\"Obstacle.json\""))
        })
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .collect();
    let covered: BTreeSet<String> = answers(DOOR_UNREADY)
        .into_iter()
        .map(|(named, _)| named.to_owned())
        .chain([MARKED.to_owned()])
        .collect();
    assert_eq!(holding, covered);
}

/// A fault inside an answer that succeeded is told to the operator as a refusal is, wherever
/// the answer holds it, and a member is told they were only where they were.
#[test]
fn a_fault_inside_any_answer_is_told_to_the_operator() {
    for code in [DOOR_UNREADY, NO_BROWSER_ROUTE, PASSLESS, SERVER_SILENT] {
        for (named, outcome) in answers(code) {
            let ctx = ctx_at(&format!("faulted-inside-{named}-{code}"));
            let said = told(&ctx, Ok(outcome), Audience::Household);
            assert!(said.contains(TOLD), "{named} {code}: {said}");
            let raised = held(&ctx).unwrap_or_default();
            assert!(raised.contains(code.as_str()), "{named} {code}: {raised}");
            assert!(!raised.contains(UNSAID), "{named} {code}: {raised}");
        }
    }
}

/// A member is asked to tell the operator exactly where the fault is not kept to tell them by, in
/// whatever answer they meet it, and never where it is.
#[tokio::test]
async fn a_member_is_asked_to_tell_the_operator_only_where_the_fault_was_not_kept() {
    for (named, outcome) in answers(SERVER_SILENT) {
        let ctx = ctx_at(&format!("faulted-true-{named}"));
        let env = ctx.settings.env_file.clone().unwrap_or_default();
        let store = env.with_file_name("conditions.json");
        for kept in [true, false] {
            if !kept {
                assert!(std::fs::remove_file(&store).is_ok());
                assert!(std::fs::create_dir(&store).is_ok());
            }
            let answered = answered_for(Ok(outcome.clone()), Audience::Household);
            let response = routed(answered.response());
            let told = heard(&ctx, Audience::Household, &response);
            let body = true_to(told, response).await.into_body();
            let said = axum::body::to_bytes(body, usize::MAX).await;
            let said = String::from_utf8(said.unwrap_or_default().to_vec()).unwrap_or_default();

            assert_eq!(held(&ctx).is_some(), kept, "{named}");
            assert_eq!(said.contains(TOLD), kept, "{named}: {said}");
            assert_eq!(said.contains(UNTOLD), !kept, "{named}: {said}");
        }
    }
}

/// What a member's own asking met is no fault, wherever an answer holds it, and says of
/// nobody that they were told.
#[test]
fn what_is_no_fault_inside_an_answer_tells_the_operator_nothing() {
    for (named, outcome) in answers(NOT_AN_ITEM) {
        let ctx = ctx_at(&format!("faulted-inside-theirs-{named}"));
        let said = told(&ctx, Ok(outcome), Audience::Household);
        assert!(!said.contains(TOLD), "{named}: {said}");
        assert_eq!(held(&ctx), None, "{named}");
    }
}

/// An answer holding a fault never clears one told before, whatever its status, and the next
/// that holds none does.
#[test]
fn an_answer_holding_a_fault_clears_nothing() {
    for (named, outcome) in answers(PASSLESS) {
        let ctx = ctx_at(&format!("faulted-inside-kept-{named}"));
        told(&ctx, Ok(outcome.clone()), Audience::Household);
        told(&ctx, Ok(outcome), Audience::Household);
        assert!(held(&ctx).is_some(), "{named}");
        told(
            &ctx,
            Ok(Outcome::Play(PlayReport::default())),
            Audience::Household,
        );
        assert_eq!(held(&ctx), None, "{named}");
    }
}

/// A command that fails for a member is told to the operator as every other refusal is,
/// under words of its own as under the ones a fault is said in.
#[test]
fn a_command_that_fails_for_a_member_is_told_to_the_operator() {
    for code in [SERVER_SILENT, NOT_WORKING, DOOR_UNREADY] {
        let ctx = ctx_at(&format!("faulted-command-{code}"));
        let failed = Box::new(Problem::new(code, UNSAID, UNSAID, Remedy::new(UNSAID)));
        let said = told(&ctx, Err(failed), Audience::Household);
        assert!(said.contains(TOLD), "{code}: {said}");
        let raised = held(&ctx).unwrap_or_default();
        assert!(raised.contains(code.as_str()), "{code}: {raised}");
        assert!(!raised.contains(UNSAID), "{code}: {raised}");
    }
}

/// The operator and a key read the same answers without being told of them a second time.
#[test]
fn what_the_operator_and_a_key_read_raises_nothing() {
    for audience in [Audience::Operator, Audience::Key] {
        for (named, outcome) in answers(DOOR_UNREADY) {
            let ctx = ctx_at(&format!("faulted-inside-read-{named}-{audience:?}"));
            told(&ctx, Ok(outcome), audience);
            assert!(conditions::load(&ctx).is_empty(), "{named} {audience:?}");
        }
    }
}

/// What the store holds of the check of who a member is.
fn unchecked(ctx: &Ctx) -> Option<String> {
    conditions::load(ctx)
        .get(&member_faults::check(super::super::CHECKED))
        .filter(|condition| condition.cleared.is_none())
        .map(|condition| condition.summary.clone())
}

/// A member the media server could not be asked about is told the operator was told, so they
/// are, until a member is known again; nobody else's knock says anything of it.
#[test]
fn a_member_who_could_not_be_checked_is_told_to_the_operator() {
    let ctx = ctx_at("faulted-unchecked");
    let refused = crate::router::refused(&Knocking::Unconfirmed);
    assert_eq!(
        refused.map(|response| response.status()),
        Some(StatusCode::FORBIDDEN)
    );

    checked(&ctx, &Knocking::Unconfirmed);
    let raised = unchecked(&ctx).unwrap_or_default();
    assert!(raised.contains(UNCONFIRMED.as_str()), "{raised}");

    for other in [
        Knocking::Nobody,
        Knocking::Held(5),
        Knocking::Exposed,
        Knocking::Known(Caller::Operator),
    ] {
        checked(&ctx, &other);
        assert!(unchecked(&ctx).is_some());
    }

    checked(&ctx, &Knocking::Known(Caller::Member("a7f3".to_owned())));
    assert_eq!(unchecked(&ctx), None);
}
