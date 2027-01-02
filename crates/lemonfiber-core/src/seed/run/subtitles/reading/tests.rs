use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};

use super::super::testing::{found, items, older, stack, television_at};
use super::{
    NO_PROFILE, NO_PROVIDER, NO_PROVIDER_SAID, PROFILE_CHANGED, UNREACHED, answered, answered_with,
};
use crate::app::{Ctx, Outcome, SubtitlesAction};
use crate::instant::Instant;
use crate::model::{FetchOutcome, ProofState, SubtitlesReport, SubtitlesState};
use crate::ports::media::Kind;
use crate::ports::service::{
    CuratorId, MissingSubtitles, SubtitlePlacement, SubtitleProvider, SubtitleProviderState,
    SubtitledItem, SubtitlesFetched, UnfoundSubtitle,
};
use crate::seed::run::subtitles::proving::{NOT_RUN, NOTHING_TO_FETCH};
use crate::test_support::adapted::{answered as answer, asked_at, refusing, running, taken};
use crate::test_support::curators::{TELEVISION, curating};
use crate::test_support::subtitles::{MOVED, operation, unsupported, unwatched, watching_at};

fn item() -> SubtitledItem {
    SubtitledItem {
        which: Kind::Tv,
        id: CuratorId::integer(7),
        episode: None,
    }
}

fn provider(name: &str, state: SubtitleProviderState) -> SubtitleProvider {
    SubtitleProvider {
        name: name.to_owned(),
        paid: false,
        account: false,
        state,
    }
}

fn working() -> Vec<SubtitleProvider> {
    vec![
        provider("podnapisi", SubtitleProviderState::Working),
        provider("gestdown", SubtitleProviderState::Off),
    ]
}

fn missing(item: SubtitledItem, languages: &[&str]) -> MissingSubtitles {
    MissingSubtitles {
        item,
        languages: languages.iter().map(|one| (*one).to_owned()).collect(),
    }
}

fn placed(language: &str) -> SubtitlesFetched {
    SubtitlesFetched {
        placed: vec![SubtitlePlacement {
            language: language.to_owned(),
            provider: "podnapisi".to_owned(),
            file: "/tv/show/s01e01.nl.srt".to_owned(),
        }],
        unfound: Vec::new(),
    }
}

fn profiled(ctx: &Ctx, codes: &str) {
    let Some(env) = ctx.settings.env_file.as_deref() else {
        return;
    };
    let settings = env.with_file_name(crate::config::paths::SETTINGS);
    let pairs: std::collections::BTreeMap<&str, Option<&str>> =
        [(crate::settings::own::SUBTITLE_LANGUAGES, Some(codes))].into();
    let _ = crate::settings::store::recorded(&settings, &pairs);
}

struct Finder {
    providers: Answer,
    watching: Answer,
    missing: Vec<Answer>,
    fetch: Vec<Answer>,
    library: Answer,
}

impl Finder {
    fn proving(ctx: &Ctx) -> Self {
        let at = television_at(ctx);
        Self {
            providers: answer(&working()),
            watching: answer(&watching_at(&at.0, at.1)),
            missing: vec![answer(&vec![missing(item(), &["nl"])])],
            fetch: vec![answer(&placed("nl"))],
            library: items(&[7]),
        }
    }

    fn faked(self) -> Arc<Fake> {
        Fake::by_path_in_turn(vec![
            (operation("use_providers"), vec![taken()]),
            (operation("providers"), vec![self.providers]),
            (operation("watching"), vec![self.watching]),
            (operation("missing"), self.missing),
            (operation("fetch"), self.fetch),
            (curating(TELEVISION, "library"), vec![self.library]),
            ("", vec![refusing()]),
        ])
    }
}

async fn asked(ctx: &Ctx, http: &Arc<Fake>, action: SubtitlesAction) -> SubtitlesReport {
    let at = ctx.clone().with_http(http.clone());
    let fillers = crate::seed::run::settled_fillers(&at);
    assert!(fillers.is_some(), "the stack did not read");
    answered_with(&at, &fillers.unwrap_or_default(), action).await
}

fn outcome(report: &SubtitlesReport, nth: usize) -> Option<&FetchOutcome> {
    report.fetched.get(nth).map(|one| &one.outcome)
}

fn fetches(http: &Fake) -> Vec<SubtitledItem> {
    asked_at(&http.requests(), operation("fetch"))
        .into_iter()
        .filter_map(|asked| serde_json::from_value(asked.get("item")?.clone()).ok())
        .collect()
}

#[tokio::test]
async fn a_finder_using_no_provider_is_unconfigured() {
    let ctx = stack("a_finder_using_no_provider_is_unconfigured");
    profiled(&ctx, "nl");
    let finder = Finder {
        providers: answer(&vec![provider("podnapisi", SubtitleProviderState::Off)]),
        ..Finder::proving(&ctx)
    };

    let report = asked(&ctx, &finder.faked(), SubtitlesAction::Show).await;

    assert_eq!(report.state, SubtitlesState::Unconfigured);
    assert_eq!(report.proof.why.as_deref(), Some(NO_PROVIDER));
    assert_eq!(report.providers.len(), 1);
    assert_eq!(report.providers.first().map(|one| one.in_use), Some(false));
}

#[tokio::test]
async fn a_finder_not_saying_its_providers_is_unconfigured() {
    let ctx = stack("a_finder_not_saying_its_providers_is_unconfigured");
    profiled(&ctx, "nl");
    let finder = Finder {
        providers: unsupported(),
        ..Finder::proving(&ctx)
    };

    let report = asked(&ctx, &finder.faked(), SubtitlesAction::Show).await;

    assert_eq!(report.state, SubtitlesState::Unconfigured);
    assert_eq!(report.proof.why.as_deref(), Some(NO_PROVIDER_SAID));
}

#[tokio::test]
async fn a_curator_the_finder_does_not_watch_leaves_it_unconfigured() {
    let ctx = stack("a_curator_the_finder_does_not_watch_leaves_it_unconfigured");
    profiled(&ctx, "nl");
    let finder = Finder {
        watching: answer(&unwatched()),
        ..Finder::proving(&ctx)
    };

    let report = asked(&ctx, &finder.faked(), SubtitlesAction::Show).await;

    assert_eq!(report.state, SubtitlesState::Unconfigured);
    assert!(
        report
            .proof
            .why
            .as_deref()
            .is_some_and(|why| why.ends_with("is not watched"))
    );
}

#[tokio::test]
async fn an_unset_profile_is_no_profile_and_fetches_nothing() {
    let ctx = stack("an_unset_profile_is_no_profile_and_fetches_nothing");
    let http = Finder::proving(&ctx).faked();

    let report = asked(&ctx, &http, SubtitlesAction::Fetch { item: None }).await;

    assert_eq!(report.state, SubtitlesState::NoProfile);
    assert_eq!(report.proof.why.as_deref(), Some(NO_PROFILE));
    assert!(report.languages.is_empty());
    assert!(report.fetched.is_empty());
    assert!(fetches(&http).is_empty());
}

#[tokio::test]
async fn a_rate_limited_provider_in_use_degrades_the_finder() {
    let ctx = stack("a_rate_limited_provider_in_use_degrades_the_finder");
    profiled(&ctx, "nl");
    let finder = Finder {
        providers: answer(&vec![
            provider("podnapisi", SubtitleProviderState::Working),
            provider(
                "gestdown",
                SubtitleProviderState::RateLimited {
                    until: Instant::from_seconds(99),
                },
            ),
        ]),
        ..Finder::proving(&ctx)
    };

    let report = asked(&ctx, &finder.faked(), SubtitlesAction::Show).await;

    assert_eq!(report.state, SubtitlesState::Degraded);
    assert_eq!(report.proof.why.as_deref(), Some("not working: gestdown"));
}

#[tokio::test]
async fn a_finder_that_does_not_answer_is_unproven_and_its_proof_unknown() {
    let ctx = stack("a_finder_that_does_not_answer_is_unproven_and_its_proof_unknown");
    profiled(&ctx, "nl");
    let finder = Finder {
        providers: refusing(),
        ..Finder::proving(&ctx)
    };

    let report = asked(&ctx, &finder.faked(), SubtitlesAction::Show).await;

    assert_eq!(report.state, SubtitlesState::Unproven);
    assert_eq!(report.proof.state, ProofState::Unknown);
    assert!(report.proof.why.is_some());
}

#[tokio::test]
async fn a_watch_the_finder_will_not_say_leaves_the_proof_unknown() {
    let ctx = stack("a_watch_the_finder_will_not_say_leaves_the_proof_unknown");
    profiled(&ctx, "nl");
    let finder = Finder {
        watching: refusing(),
        ..Finder::proving(&ctx)
    };

    let report = asked(&ctx, &finder.faked(), SubtitlesAction::Show).await;

    assert_eq!(report.proof.state, ProofState::Unknown);
}

#[tokio::test]
async fn a_finder_whose_adapter_is_not_running_cannot_be_reached() {
    let mut ctx = stack("a_finder_whose_adapter_is_not_running_cannot_be_reached");
    ctx.seams.engine = Arc::new(crate::test_support::adapted::running(&[TELEVISION]));
    let http = Fake::by_path(vec![("", refusing())]);

    let report = asked(&ctx, &http, SubtitlesAction::Show).await;

    assert_eq!(report.state, SubtitlesState::Unproven);
    assert_eq!(report.proof.state, ProofState::Unknown);
    assert_eq!(report.proof.why.as_deref(), Some(UNREACHED));
}

#[tokio::test]
async fn a_finder_never_proved_is_unproven() {
    let ctx = stack("a_finder_never_proved_is_unproven");
    profiled(&ctx, "nl");

    let report = asked(&ctx, &Finder::proving(&ctx).faked(), SubtitlesAction::Show).await;

    assert_eq!(report.state, SubtitlesState::Unproven);
    assert_eq!(report.proof.why.as_deref(), Some(NOT_RUN));
    assert_eq!(report.proof.checked, None);
    assert_eq!(report.missing, [missing(item(), &["nl"])]);
    assert_eq!(report.languages, ["nl"]);
}

#[tokio::test]
async fn a_test_fetch_placing_a_wanted_language_proves_the_finder_ready() {
    let ctx = stack("a_test_fetch_placing_a_wanted_language_proves_the_finder_ready");
    profiled(&ctx, "nl");
    let http = Finder::proving(&ctx).faked();

    let report = asked(&ctx, &http, SubtitlesAction::Prove).await;

    assert_eq!(fetches(&http), [item()]);
    assert_eq!(report.proof.state, ProofState::Working);
    assert_eq!(report.proof.why, None);
    assert_eq!(report.proof.against, "a test fetch for tv item 7");
    assert!(report.proof.checked.is_some());
    assert_eq!(report.fetched.len(), 1);
    assert!(matches!(
        outcome(&report, 0),
        Some(FetchOutcome::Fetched { .. })
    ));

    let read = asked(&ctx, &http, SubtitlesAction::Show).await;
    assert_eq!(read.proof.state, ProofState::Working);
    assert_eq!(fetches(&http), [item()]);
}

#[tokio::test]
async fn a_proved_finder_missing_nothing_is_complete() {
    let ctx = stack("a_proved_finder_missing_nothing_is_complete");
    profiled(&ctx, "nl");
    let finder = Finder {
        missing: vec![
            answer(&vec![missing(item(), &["nl"])]),
            answer(&Vec::<MissingSubtitles>::new()),
        ],
        ..Finder::proving(&ctx)
    };

    let report = asked(&ctx, &finder.faked(), SubtitlesAction::Prove).await;

    assert_eq!(report.state, SubtitlesState::Complete);
}

#[tokio::test]
async fn a_proved_finder_still_missing_an_item_is_ready() {
    let ctx = stack("a_proved_finder_still_missing_an_item_is_ready");
    profiled(&ctx, "nl");

    let report = asked(&ctx, &Finder::proving(&ctx).faked(), SubtitlesAction::Prove).await;

    assert_eq!(report.state, SubtitlesState::Ready);
}

#[tokio::test]
async fn a_proved_finder_not_saying_what_is_missing_is_ready() {
    let ctx = stack("a_proved_finder_not_saying_what_is_missing_is_ready");
    profiled(&ctx, "nl");
    let finder = Finder {
        missing: vec![answer(&vec![missing(item(), &["nl"])]), unsupported()],
        ..Finder::proving(&ctx)
    };

    let report = asked(&ctx, &finder.faked(), SubtitlesAction::Prove).await;

    assert_eq!(report.state, SubtitlesState::Ready);
    assert!(report.missing.is_empty());
}

#[tokio::test]
async fn a_test_fetch_placing_nothing_wanted_leaves_it_unproven_with_why() {
    let ctx = stack("a_test_fetch_placing_nothing_wanted_leaves_it_unproven_with_why");
    profiled(&ctx, "nl");
    let unfound = SubtitlesFetched {
        placed: placed("en").placed,
        unfound: vec![UnfoundSubtitle {
            language: "nl".to_owned(),
            why: "no provider has it".to_owned(),
        }],
    };
    let finder = Finder {
        fetch: vec![answer(&unfound)],
        ..Finder::proving(&ctx)
    };

    let report = asked(&ctx, &finder.faked(), SubtitlesAction::Prove).await;

    assert_eq!(report.state, SubtitlesState::Unproven);
    assert_eq!(
        report.proof.why.as_deref(),
        Some("the test fetch placed no subtitle in a wanted language (nl: no provider has it)")
    );
    assert_eq!(report.proof.against, "a test fetch for tv item 7");
}

#[tokio::test]
async fn a_test_fetch_saying_nothing_of_what_it_missed_says_it_placed_none() {
    let ctx = stack("a_test_fetch_saying_nothing_of_what_it_missed_says_it_placed_none");
    profiled(&ctx, "nl");
    let finder = Finder {
        fetch: vec![answer(&SubtitlesFetched::default())],
        ..Finder::proving(&ctx)
    };

    let report = asked(&ctx, &finder.faked(), SubtitlesAction::Prove).await;

    assert_eq!(
        report.proof.why.as_deref(),
        Some("the test fetch placed no subtitle in a wanted language")
    );
}

#[tokio::test]
async fn a_test_fetch_the_finder_refuses_leaves_it_unproven() {
    let ctx = stack("a_test_fetch_the_finder_refuses_leaves_it_unproven");
    profiled(&ctx, "nl");
    let finder = Finder {
        fetch: vec![refusing()],
        ..Finder::proving(&ctx)
    };

    let report = asked(&ctx, &finder.faked(), SubtitlesAction::Prove).await;

    assert_eq!(report.state, SubtitlesState::Unproven);
    assert_eq!(report.proof.state, ProofState::Unproven);
    assert!(matches!(
        outcome(&report, 0),
        Some(FetchOutcome::Unanswered { .. })
    ));
}

#[tokio::test]
async fn an_item_without_a_file_on_disk_is_never_picked() {
    let ctx = stack("an_item_without_a_file_on_disk_is_never_picked");
    profiled(&ctx, "nl");
    for has_file in [None, Some(false)] {
        let finder = Finder {
            library: found(&[7], has_file),
            ..Finder::proving(&ctx)
        };
        let http = finder.faked();

        let report = asked(&ctx, &http, SubtitlesAction::Prove).await;

        assert!(fetches(&http).is_empty());
        assert_eq!(report.proof.why.as_deref(), Some(NOTHING_TO_FETCH));
        assert_eq!(
            report.proof.against,
            "a test fetch for an item a watched curator holds a file of"
        );
    }
}

fn library_reads(http: &Fake) -> usize {
    http.requests()
        .iter()
        .filter(|one| one.url.ends_with(curating(TELEVISION, "library")))
        .count()
}

#[tokio::test]
async fn an_item_of_a_curator_whose_library_does_not_answer_is_never_picked() {
    let ctx = stack("an_item_of_a_curator_whose_library_does_not_answer_is_never_picked");
    profiled(&ctx, "nl");
    let finder = Finder {
        library: refusing(),
        ..Finder::proving(&ctx)
    };
    let http = finder.faked();

    let report = asked(&ctx, &http, SubtitlesAction::Prove).await;

    assert_eq!(library_reads(&http), 1);
    assert!(fetches(&http).is_empty());
    assert_eq!(report.proof.why.as_deref(), Some(NOTHING_TO_FETCH));
}

#[tokio::test]
async fn an_item_of_a_curator_that_cannot_be_asked_is_never_picked() {
    let mut ctx = stack("an_item_of_a_curator_that_cannot_be_asked_is_never_picked");
    ctx.seams.engine = Arc::new(running(&[MOVED]));
    profiled(&ctx, "nl");
    let http = Finder::proving(&ctx).faked();

    let report = asked(&ctx, &http, SubtitlesAction::Prove).await;

    assert_eq!(library_reads(&http), 0);
    assert!(fetches(&http).is_empty());
    assert_eq!(report.proof.why.as_deref(), Some(NOTHING_TO_FETCH));
}

#[tokio::test]
async fn an_item_missing_only_a_language_outside_the_profile_is_never_picked() {
    let ctx = stack("an_item_missing_only_a_language_outside_the_profile_is_never_picked");
    profiled(&ctx, "nl");
    let finder = Finder {
        missing: vec![answer(&vec![missing(item(), &["fr"])])],
        ..Finder::proving(&ctx)
    };
    let http = finder.faked();

    let report = asked(&ctx, &http, SubtitlesAction::Prove).await;

    assert!(fetches(&http).is_empty());
    assert_eq!(report.proof.why.as_deref(), Some(NOTHING_TO_FETCH));
}

#[tokio::test]
async fn a_proof_whose_missing_items_cannot_be_read_is_unknown() {
    let ctx = stack("a_proof_whose_missing_items_cannot_be_read_is_unknown");
    profiled(&ctx, "nl");
    let finder = Finder {
        missing: vec![refusing()],
        ..Finder::proving(&ctx)
    };

    let report = asked(&ctx, &finder.faked(), SubtitlesAction::Prove).await;

    assert_eq!(report.state, SubtitlesState::Unproven);
    assert_eq!(report.proof.state, ProofState::Unknown);
}

#[tokio::test]
async fn a_proof_held_to_another_profile_proves_nothing_now() {
    let ctx = stack("a_proof_held_to_another_profile_proves_nothing_now");
    profiled(&ctx, "nl");
    let http = Finder::proving(&ctx).faked();
    let _ = asked(&ctx, &http, SubtitlesAction::Prove).await;
    profiled(&ctx, "nl,en");

    let report = asked(&ctx, &http, SubtitlesAction::Show).await;

    assert_eq!(report.state, SubtitlesState::Unproven);
    assert_eq!(report.proof.why.as_deref(), Some(PROFILE_CHANGED));
}

#[tokio::test]
async fn a_degraded_finder_is_not_test_fetched() {
    let ctx = stack("a_degraded_finder_is_not_test_fetched");
    profiled(&ctx, "nl");
    let finder = Finder {
        providers: answer(&vec![provider(
            "podnapisi",
            SubtitleProviderState::Unavailable {
                why: "down".to_owned(),
            },
        )]),
        ..Finder::proving(&ctx)
    };
    let http = finder.faked();

    let report = asked(&ctx, &http, SubtitlesAction::Prove).await;

    assert_eq!(report.state, SubtitlesState::Degraded);
    assert!(fetches(&http).is_empty());
    assert!(report.fetched.is_empty());
}

#[tokio::test]
async fn a_rehearsed_proof_names_the_item_and_fetches_nothing() {
    let ctx = stack("a_rehearsed_proof_names_the_item_and_fetches_nothing");
    profiled(&ctx, "nl");
    let http = Finder::proving(&ctx).faked();
    let mut rehearsing = ctx.clone();
    rehearsing.dry_run = true;

    let report = asked(&rehearsing, &http, SubtitlesAction::Prove).await;

    assert!(report.rehearsed);
    assert!(fetches(&http).is_empty());
    assert_eq!(report.fetched.len(), 1);
    assert_eq!(report.fetched.first().map(|one| &one.item), Some(&item()));
    assert_eq!(outcome(&report, 0), Some(&FetchOutcome::Rehearsed));
    assert_eq!(report.proof.why.as_deref(), Some(NOT_RUN));
}

#[tokio::test]
async fn a_rehearsed_proof_with_nothing_to_pick_names_nothing() {
    let ctx = stack("a_rehearsed_proof_with_nothing_to_pick_names_nothing");
    profiled(&ctx, "nl");
    let finder = Finder {
        missing: vec![answer(&Vec::<MissingSubtitles>::new())],
        ..Finder::proving(&ctx)
    };
    let mut rehearsing = ctx.clone();
    rehearsing.dry_run = true;

    let report = asked(&rehearsing, &finder.faked(), SubtitlesAction::Prove).await;

    assert!(report.fetched.is_empty());
}

#[tokio::test]
async fn a_fetch_asks_for_each_item_missing_a_wanted_language() {
    let ctx = stack("a_fetch_asks_for_each_item_missing_a_wanted_language");
    profiled(&ctx, "nl");
    let other = SubtitledItem {
        which: Kind::Tv,
        id: CuratorId::integer(8),
        episode: None,
    };
    let outside = SubtitledItem {
        which: Kind::Tv,
        id: CuratorId::integer(9),
        episode: None,
    };
    let finder = Finder {
        missing: vec![answer(&vec![
            missing(item(), &["nl"]),
            missing(other.clone(), &["en", "nl"]),
            missing(outside, &["fr"]),
        ])],
        fetch: vec![answer(&placed("nl")), refusing()],
        ..Finder::proving(&ctx)
    };
    let http = finder.faked();

    let report = asked(&ctx, &http, SubtitlesAction::Fetch { item: None }).await;

    assert_eq!(fetches(&http), [item(), other]);
    assert_eq!(report.fetched.len(), 2);
    assert!(matches!(
        outcome(&report, 0),
        Some(FetchOutcome::Fetched { .. })
    ));
    assert!(matches!(
        outcome(&report, 1),
        Some(FetchOutcome::Unanswered { .. })
    ));
}

#[tokio::test]
async fn a_fetch_for_one_item_asks_for_it_alone_by_the_integer_its_curator_answered() {
    let ctx = older("a_fetch_for_one_item_asks_for_that_item_alone_by_the_integer_its_curator");
    profiled(&ctx, "nl");
    let http = Finder::proving(&ctx).faked();
    let named = SubtitledItem {
        id: CuratorId::from("7"),
        ..item()
    };

    let report = asked(&ctx, &http, SubtitlesAction::Fetch { item: Some(named) }).await;

    assert_eq!(fetches(&http), [item()]);
    assert_eq!(
        asked_at(&http.requests(), operation("fetch"))
            .first()
            .and_then(|asked| asked.pointer("/item/id").cloned()),
        Some(serde_json::json!(7))
    );
    assert_eq!(
        report
            .fetched
            .first()
            .map(|one| one.item.id.answered_as_integer()),
        Some(true)
    );
}

#[tokio::test]
async fn a_named_item_no_watched_curator_answers_as_an_integer_is_not_handed_to_an_older_finder() {
    let ctx = older("a_fetch_for_an_item_no_watched_curator_answers_as_an_integer");
    profiled(&ctx, "nl");
    let http = Finder::proving(&ctx).faked();
    let named = SubtitledItem {
        id: CuratorId::from("5f0c3b8e"),
        ..item()
    };

    let report = asked(&ctx, &http, SubtitlesAction::Fetch { item: Some(named) }).await;

    assert!(fetches(&http).is_empty());
    assert_eq!(
        outcome(&report, 0),
        Some(&FetchOutcome::Unanswered {
            why: "the finder speaks subtitles.fetch below minor 3, which takes only an id a \
                  curator answered as an integer, and no curator it watches answers tv item \
                  5f0c3b8e as one"
                .to_owned()
        })
    );
}

#[tokio::test]
async fn a_named_item_its_curator_answered_as_an_integer_is_fetched_reading_no_library() {
    let ctx = stack("a_named_item_answered_as_an_integer_is_fetched_reading_no_library");
    profiled(&ctx, "nl");
    let http = Finder::proving(&ctx).faked();

    let report = asked(&ctx, &http, SubtitlesAction::Fetch { item: Some(item()) }).await;

    assert_eq!(fetches(&http), [item()]);
    assert_eq!(library_reads(&http), 0);
    assert!(matches!(
        outcome(&report, 0),
        Some(FetchOutcome::Fetched { .. })
    ));
}

#[tokio::test]
async fn a_named_item_whose_curator_cannot_be_asked_or_read_is_not_handed_to_an_older_finder() {
    for (tag, stopped) in [
        ("a_named_item_whose_curator_is_not_running", true),
        ("a_named_item_whose_curator_library_does_not_answer", false),
    ] {
        let mut ctx = older(tag);
        profiled(&ctx, "nl");
        let http = Finder {
            library: refusing(),
            ..Finder::proving(&ctx)
        }
        .faked();
        if stopped {
            ctx.seams.engine = Arc::new(running(&[MOVED]));
        }
        let named = SubtitledItem {
            id: CuratorId::from("7"),
            ..item()
        };

        let report = asked(&ctx, &http, SubtitlesAction::Fetch { item: Some(named) }).await;

        assert!(fetches(&http).is_empty(), "{tag}");
        assert_eq!(library_reads(&http) > 0, !stopped, "{tag}");
        assert_eq!(
            outcome(&report, 0),
            Some(&FetchOutcome::Unanswered {
                why: "the finder speaks subtitles.fetch below minor 3, which takes only an id a \
                      curator answered as an integer, and no curator it watches answers tv item \
                      7 as one"
                    .to_owned()
            }),
            "{tag}"
        );
    }
}

#[tokio::test]
async fn a_fetch_for_a_kind_no_watched_curator_files_asks_nothing() {
    let ctx = older("a_fetch_for_a_kind_no_watched_curator_files_asks_nothing");
    profiled(&ctx, "nl");
    let http = Finder::proving(&ctx).faked();
    let film = SubtitledItem {
        which: Kind::Movies,
        id: CuratorId::from(3),
        episode: None,
    };

    let report = asked(&ctx, &http, SubtitlesAction::Fetch { item: Some(film) }).await;

    assert!(fetches(&http).is_empty());
    assert_eq!(
        outcome(&report, 0),
        Some(&FetchOutcome::Unanswered {
            why: "the finder watches no curator filing movies".to_owned()
        })
    );
}

#[tokio::test]
async fn a_rehearsed_fetch_names_each_fetch_and_asks_none() {
    let ctx = stack("a_rehearsed_fetch_names_each_fetch_and_asks_none");
    profiled(&ctx, "nl");
    let http = Finder::proving(&ctx).faked();
    let mut rehearsing = ctx.clone();
    rehearsing.dry_run = true;

    let report = asked(&rehearsing, &http, SubtitlesAction::Fetch { item: None }).await;

    assert!(fetches(&http).is_empty());
    assert_eq!(outcome(&report, 0), Some(&FetchOutcome::Rehearsed));
}

#[tokio::test]
async fn a_fetch_whose_missing_items_cannot_be_read_is_unknown() {
    let ctx = stack("a_fetch_whose_missing_items_cannot_be_read_is_unknown");
    profiled(&ctx, "nl");
    let finder = Finder {
        missing: vec![refusing()],
        ..Finder::proving(&ctx)
    };

    let report = asked(&ctx, &finder.faked(), SubtitlesAction::Fetch { item: None }).await;

    assert_eq!(report.proof.state, ProofState::Unknown);
    assert!(report.fetched.is_empty());
}

#[tokio::test]
async fn a_fetch_while_another_runs_fetches_nothing_and_a_proved_finder_reads_fetching() {
    let ctx =
        stack("a_fetch_while_another_runs_fetches_nothing_and_a_proved_finder_reads_fetching");
    profiled(&ctx, "nl");
    let http = Finder::proving(&ctx).faked();
    let _ = asked(&ctx, &http, SubtitlesAction::Prove).await;
    let hold = super::super::fetching::hold_path(&ctx)
        .and_then(|path| crate::config::held::Hold::tried(&path));
    assert!(hold.is_some(), "the fetch hold could not be taken");

    let report = asked(&ctx, &http, SubtitlesAction::Fetch { item: None }).await;

    assert!(report.fetched.is_empty());
    assert_eq!(fetches(&http), [item()]);
    assert_eq!(report.state, SubtitlesState::Fetching);
    drop(hold);
    let after = asked(&ctx, &http, SubtitlesAction::Show).await;
    assert_eq!(after.state, SubtitlesState::Ready);
}

#[tokio::test]
async fn the_read_is_answered_as_the_subtitles_outcome() {
    let ctx = stack("the_read_is_answered_as_the_subtitles_outcome");
    let http = Finder::proving(&ctx).faked();

    let outcome = answered(&ctx.clone().with_http(http), SubtitlesAction::Show).await;

    assert!(
        matches!(&outcome, Ok(Outcome::Subtitles(report)) if report.state == SubtitlesState::NoProfile),
        "{outcome:?}"
    );
}
