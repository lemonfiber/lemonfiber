use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};

use super::super::handing::{self, Skipped};
use super::super::reading::answered_with;
use super::super::testing::{items, stack, television_at};
use crate::app::{Ctx, SubtitlesAction};
use crate::instant::Instant;
use crate::model::ProofState;
use crate::ports::media::Kind;
use crate::ports::service::{
    ChosenProviders, MissingSubtitles, SubtitleProvider, SubtitleProviderState, SubtitledItem,
};
use crate::test_support::adapted::{answered as answer, refusing, taken};
use crate::test_support::curators::{curating, TELEVISION};
use crate::test_support::subtitles::{chosen, operation, watching_at};

fn item() -> SubtitledItem {
    SubtitledItem {
        which: Kind::Tv,
        id: lemonfiber_ports::service::CuratorId::from(7),
        episode: None,
    }
}

fn refused() -> SubtitleProviderState {
    SubtitleProviderState::Refused {
        why: "bad key".to_owned(),
    }
}

fn offered(again: SubtitleProviderState) -> Vec<SubtitleProvider> {
    vec![
        SubtitleProvider {
            name: "podnapisi".to_owned(),
            paid: false,
            account: false,
            state: SubtitleProviderState::Working,
        },
        SubtitleProvider {
            name: "refusing".to_owned(),
            paid: false,
            account: false,
            state: again,
        },
    ]
}

async fn skipping(ctx: &Ctx) {
    handing::update(ctx, |held| {
        held.skipped.insert(
            "refusing".to_owned(),
            Skipped::Refused {
                why: "bad key".to_owned(),
            },
        );
    })
    .await;
}

fn finder(ctx: &Ctx, providers: Vec<Answer>, uses: Vec<Answer>) -> Arc<Fake> {
    let at = television_at(ctx);
    Fake::by_path_in_turn(vec![
        (operation("use_providers"), uses),
        (operation("providers"), providers),
        (
            operation("watching"),
            vec![answer(&watching_at(&at.0, at.1))],
        ),
        (
            operation("missing"),
            vec![answer(&Vec::<MissingSubtitles>::new())],
        ),
        (curating(TELEVISION, "library"), vec![items(&[7])]),
        ("", vec![refusing()]),
    ])
}

async fn proved(ctx: &Ctx, http: &Arc<Fake>) -> crate::model::SubtitlesReport {
    let at = ctx.clone().with_http(http.clone());
    let fillers = crate::seed::run::settled_fillers(&at);
    assert!(fillers.is_some(), "the stack did not read");
    answered_with(&at, &fillers.unwrap_or_default(), SubtitlesAction::Prove).await
}

fn names(chosen: &ChosenProviders) -> Vec<&str> {
    chosen.names.iter().map(String::as_str).collect()
}

#[tokio::test]
async fn a_refused_provider_answering_working_once_handed_stays_in_use() {
    let ctx = stack("a_refused_provider_answering_working_once_handed_stays_in_use");
    skipping(&ctx).await;
    let http = finder(
        &ctx,
        vec![
            answer(&offered(refused())),
            answer(&offered(SubtitleProviderState::Working)),
        ],
        vec![taken()],
    );

    let _ = proved(&ctx, &http).await;

    let handed = chosen(&http.requests());
    assert_eq!(handed.len(), 1);
    assert_eq!(
        handed.first().map(names),
        Some(vec!["podnapisi", "refusing"])
    );
    assert!(handing::read_kept(&ctx).skipped.is_empty());
}

#[tokio::test]
async fn a_refused_provider_refusing_once_handed_is_left_out_again() {
    let ctx = stack("a_refused_provider_refusing_once_handed_is_left_out_again");
    skipping(&ctx).await;
    let http = finder(&ctx, vec![answer(&offered(refused()))], vec![taken()]);

    let _ = proved(&ctx, &http).await;

    let handed = chosen(&http.requests());
    assert_eq!(handed.len(), 2);
    assert_eq!(
        handed.first().map(names),
        Some(vec!["podnapisi", "refusing"])
    );
    assert_eq!(handed.get(1).map(names), Some(vec!["podnapisi"]));
    assert!(handing::read_kept(&ctx).skipped.contains_key("refusing"));
}

#[tokio::test]
async fn a_provider_skipped_for_asking_too_often_is_not_handed_with_a_refused_one() {
    let ctx = stack("a_provider_skipped_for_asking_too_often_is_not_handed_with_a_refused_one");
    skipping(&ctx).await;
    let throttled = SubtitleProviderState::RateLimited {
        until: Instant::from_seconds(u64::MAX),
    };
    handing::update(&ctx, |held| {
        held.skipped.insert(
            "throttled".to_owned(),
            Skipped::RateLimited {
                until: Instant::from_seconds(u64::MAX),
            },
        );
    })
    .await;
    let with_throttled = |again: SubtitleProviderState| {
        let mut providers = offered(again);
        providers.push(SubtitleProvider {
            name: "throttled".to_owned(),
            paid: false,
            account: false,
            state: throttled.clone(),
        });
        providers
    };
    let http = finder(
        &ctx,
        vec![
            answer(&with_throttled(refused())),
            answer(&with_throttled(SubtitleProviderState::Working)),
        ],
        vec![taken()],
    );

    let _ = proved(&ctx, &http).await;

    let handed = chosen(&http.requests());
    assert_eq!(handed.len(), 1);
    assert_eq!(
        handed.first().map(names),
        Some(vec!["podnapisi", "refusing"])
    );
    assert_eq!(
        handing::read_kept(&ctx)
            .skipped
            .into_iter()
            .collect::<Vec<_>>(),
        vec![(
            "throttled".to_owned(),
            Skipped::RateLimited {
                until: Instant::from_seconds(u64::MAX)
            }
        )]
    );
}

#[tokio::test]
async fn nothing_is_handed_where_no_provider_is_skipped_as_refused() {
    let ctx = stack("nothing_is_handed_where_no_provider_is_skipped_as_refused");
    let http = finder(&ctx, vec![answer(&offered(refused()))], vec![taken()]);

    let _ = proved(&ctx, &http).await;

    assert!(chosen(&http.requests()).is_empty());
}

#[tokio::test]
async fn a_rehearsed_proof_hands_nothing() {
    let ctx = stack("a_rehearsed_proof_hands_nothing");
    skipping(&ctx).await;
    let http = finder(&ctx, vec![answer(&offered(refused()))], vec![taken()]);
    let mut rehearsing = ctx.clone();
    rehearsing.dry_run = true;

    let _ = proved(&rehearsing, &http).await;

    assert!(chosen(&http.requests()).is_empty());
}

#[tokio::test]
async fn a_hand_over_the_finder_does_not_answer_leaves_the_proof_unknown() {
    let refusals: [(Vec<Answer>, Vec<Answer>); 4] = [
        (vec![refusing()], vec![taken()]),
        (vec![answer(&offered(refused()))], vec![refusing()]),
        (vec![answer(&offered(refused())), refusing()], vec![taken()]),
        (vec![answer(&offered(refused()))], vec![taken(), refusing()]),
    ];
    for (turn, (providers, uses)) in refusals.into_iter().enumerate() {
        let ctx = stack(&format!(
            "a_hand_over_the_finder_does_not_answer_leaves_the_proof_unknown_{turn}"
        ));
        skipping(&ctx).await;
        let http = finder(&ctx, providers, uses);

        let report = proved(&ctx, &http).await;

        assert_eq!(report.proof.state, ProofState::Unknown, "turn {turn}");
    }
}
