//! Handing the subtitle finder the household's languages and the providers it may use.

use super::*;

/// The providers a finder taking the hand-over offers: free, needing an account, needing a
/// paid tier, and free but refusing its credential.
fn offered() -> Vec<crate::ports::service::SubtitleProvider> {
    use crate::ports::service::{SubtitleProvider, SubtitleProviderState};
    let one =
        |name: &str, paid: bool, account: bool, state: SubtitleProviderState| SubtitleProvider {
            name: name.to_owned(),
            paid,
            account,
            state,
        };
    vec![
        one("podnapisi", false, false, SubtitleProviderState::Working),
        one("addic7ed", false, true, SubtitleProviderState::Off),
        one("opensubtitlescom", false, true, SubtitleProviderState::Off),
        one("paid", true, false, SubtitleProviderState::Off),
        one(
            "refusing",
            false,
            false,
            SubtitleProviderState::Refused {
                why: "bad key".to_owned(),
            },
        ),
    ]
}

/// A finder taking the hand-over: holding `held` languages before and now, offering
/// `offered`, and taking every watch and every choice.
fn handing(
    held: &crate::ports::service::SubtitleLanguages,
    offered: &[crate::ports::service::SubtitleProvider],
) -> Arc<Fake> {
    Fake::by_path(vec![
        subtitles::watching(&subtitles::unwatched()),
        subtitles::watch(subtitles::taken()),
        subtitles::holding_languages(held),
        subtitles::holding_now(held),
        subtitles::offering(offered),
        subtitles::use_providers(subtitles::taken()),
    ])
}

/// `ctx` with each of `recorded` recorded as the operator's setting.
fn recording(ctx: &Ctx, recorded: &[(&str, &str)]) {
    let Some(env) = ctx.settings.env_file.as_deref() else {
        return;
    };
    let settings = env.with_file_name(crate::config::paths::SETTINGS);
    let pairs: std::collections::BTreeMap<&str, Option<&str>> = recorded
        .iter()
        .map(|(name, value)| (*name, Some(*value)))
        .collect();
    let _ = crate::settings::store::recorded(&settings, &pairs);
}

/// The state of the wiring `connection` in `wirings`.
fn state_of(wirings: &[crate::seed::Wiring], connection: &str) -> Option<crate::seed::State> {
    wirings
        .iter()
        .find(|wiring| wiring.connection == connection)
        .map(|wiring| wiring.state.clone())
}

const LANGUAGES_HELD: &str = "Bazarr held to the household's subtitle languages";
const PROVIDERS_CHOSEN: &str = "Bazarr's subtitle providers";

/// The finder is held to the household's languages in their order, and handed every free
/// provider and those needing an account the operator opted into, never one needing a paid
/// tier and never one refusing its credential.
#[tokio::test]
async fn the_finder_is_held_to_the_households_languages_and_handed_the_providers_it_may_use() {
    use crate::ports::service::SubtitleLanguages;
    let http = handing(&SubtitleLanguages::default(), &offered());
    let ctx = finder_ctx(
        "the_finder_is_held_to_the_households_languages_and_handed_the_providers_it_may_use",
        http.clone(),
        true,
    );
    recording(
        &ctx,
        &[
            (crate::settings::own::SUBTITLE_LANGUAGES, "nl,en"),
            (crate::settings::own::SUBTITLE_PROVIDERS, "addic7ed,paid"),
        ],
    );

    let wirings =
        super::super::super::subtitles::seed_subtitles(&ctx, &moved_finder(curators())).await;

    assert_eq!(
        state_of(&wirings, LANGUAGES_HELD),
        Some(crate::seed::State::Wired),
        "{wirings:?}"
    );
    assert_eq!(
        state_of(&wirings, PROVIDERS_CHOSEN),
        Some(crate::seed::State::Wired)
    );
    let sent = http.requests();
    assert_eq!(
        subtitles::held_to(&sent),
        [SubtitleLanguages {
            codes: vec!["nl".to_owned(), "en".to_owned()]
        }]
    );
    assert_eq!(
        subtitles::chosen(&sent)
            .iter()
            .map(|chosen| chosen.names.clone())
            .collect::<Vec<_>>(),
        [vec!["podnapisi".to_owned(), "addic7ed".to_owned()]]
    );
}

/// With no profile set the finder is held to no language at all, so it fetches nothing.
#[tokio::test]
async fn with_no_profile_set_the_finder_is_held_to_no_language() {
    use crate::ports::service::SubtitleLanguages;
    let held = SubtitleLanguages {
        codes: vec!["en".to_owned()],
    };
    let http = handing(&held, &offered());
    let ctx = finder_ctx(
        "with_no_profile_set_the_finder_is_held_to_no_language",
        http.clone(),
        true,
    );

    let wirings =
        super::super::super::subtitles::seed_subtitles(&ctx, &moved_finder(curators())).await;

    assert_eq!(
        state_of(&wirings, LANGUAGES_HELD),
        Some(crate::seed::State::Wired)
    );
    assert_eq!(
        subtitles::held_to(&http.requests()),
        [SubtitleLanguages::default()]
    );
}

/// A finder already holding the profile and using exactly the providers it may is left as
/// it is.
#[tokio::test]
async fn a_finder_already_holding_the_hand_over_is_left_as_it_is() {
    use crate::ports::service::{SubtitleLanguages, SubtitleProviderState};
    let held = SubtitleLanguages {
        codes: vec!["nl".to_owned()],
    };
    let mut offered = offered();
    offered.retain(|provider| provider.name != "refusing");
    if let Some(addic7ed) = offered
        .iter_mut()
        .find(|provider| provider.name == "addic7ed")
    {
        addic7ed.state = SubtitleProviderState::Working;
    }
    let http = handing(&held, &offered);
    let ctx = finder_ctx(
        "a_finder_already_holding_the_hand_over_is_left_as_it_is",
        http.clone(),
        true,
    );
    recording(
        &ctx,
        &[
            (crate::settings::own::SUBTITLE_LANGUAGES, "nl"),
            (crate::settings::own::SUBTITLE_PROVIDERS, "addic7ed"),
        ],
    );

    let wirings =
        super::super::super::subtitles::seed_subtitles(&ctx, &moved_finder(curators())).await;

    assert_eq!(
        state_of(&wirings, LANGUAGES_HELD),
        Some(crate::seed::State::AlreadyWired)
    );
    assert_eq!(
        state_of(&wirings, PROVIDERS_CHOSEN),
        Some(crate::seed::State::AlreadyWired)
    );
    assert!(subtitles::chosen(&http.requests()).is_empty());
}

/// A refused provider is remembered and left out of a later pass while it reads switched
/// off, until it answers working again.
#[tokio::test]
async fn a_refused_provider_stays_out_of_use_on_a_later_pass_while_it_is_off() {
    use crate::ports::service::{SubtitleLanguages, SubtitleProviderState};
    let name = "a_refused_provider_stays_out_of_use_on_a_later_pass_while_it_is_off";
    let first = handing(&SubtitleLanguages::default(), &offered());
    let ctx = finder_ctx(name, first, true);
    let _ = super::super::super::subtitles::seed_subtitles(&ctx, &moved_finder(curators())).await;
    let mut switched_off = offered();
    for provider in &mut switched_off {
        provider.state = SubtitleProviderState::Off;
    }
    let later = handing(&SubtitleLanguages::default(), &switched_off);

    let _ = super::super::super::subtitles::seed_subtitles(
        &ctx.clone().with_http(later.clone()),
        &moved_finder(curators()),
    )
    .await;

    assert_eq!(
        subtitles::chosen(&later.requests())
            .iter()
            .map(|chosen| chosen.names.clone())
            .collect::<Vec<_>>(),
        [vec!["podnapisi".to_owned()]]
    );
}

/// A rehearsal hands the finder nothing and says what it holds and what a real pass would
/// hand it.
#[tokio::test]
async fn a_rehearsed_pass_hands_the_finder_nothing() {
    use crate::ports::service::SubtitleLanguages;
    let http = handing(&SubtitleLanguages::default(), &offered());
    let ctx = finder_ctx(
        "a_rehearsed_pass_hands_the_finder_nothing",
        http.clone(),
        true,
    )
    .rehearsing();
    recording(&ctx, &[(crate::settings::own::SUBTITLE_LANGUAGES, "nl")]);

    let wirings =
        super::super::super::subtitles::seed_subtitles(&ctx, &moved_finder(curators())).await;

    assert_eq!(
        state_of(&wirings, LANGUAGES_HELD),
        Some(crate::seed::State::WouldWire {
            yours: Some("none".to_owned()),
            ours: Some("nl".to_owned())
        })
    );
    assert_eq!(
        state_of(&wirings, PROVIDERS_CHOSEN),
        Some(crate::seed::State::WouldWire {
            yours: Some("podnapisi, refusing".to_owned()),
            ours: Some("podnapisi".to_owned()),
        })
    );
    let sent = http.requests();
    assert!(subtitles::held_to(&sent).is_empty() && subtitles::chosen(&sent).is_empty());
}

/// A rehearsal of a finder already holding the profile leaves it as it is, and one that
/// cannot say which languages it holds is shown as not told.
#[tokio::test]
async fn a_rehearsal_reads_the_languages_the_finder_holds_or_says_it_was_not_told() {
    use crate::ports::service::SubtitleLanguages;
    let profile = SubtitleLanguages {
        codes: vec!["nl".to_owned()],
    };
    let holding = handing(&profile, &offered());
    let untold = Fake::by_path(vec![
        subtitles::watching(&subtitles::unwatched()),
        subtitles::watch(subtitles::taken()),
        subtitles::held_languages(subtitles::unsupported()),
        subtitles::offering(&offered()),
    ]);
    for (name, http, held) in [
        (
            "a_rehearsal_reads_the_languages_held",
            holding,
            crate::seed::State::AlreadyWired,
        ),
        (
            "a_rehearsal_says_the_finder_was_not_told",
            untold,
            crate::seed::State::WouldWire {
                yours: Some("not told".to_owned()),
                ours: Some("nl".to_owned()),
            },
        ),
    ] {
        let ctx = finder_ctx(name, http.clone(), true).rehearsing();
        recording(&ctx, &[(crate::settings::own::SUBTITLE_LANGUAGES, "nl")]);

        let wirings =
            super::super::super::subtitles::seed_subtitles(&ctx, &moved_finder(curators())).await;

        assert_eq!(state_of(&wirings, LANGUAGES_HELD), Some(held));
        assert!(subtitles::held_to(&http.requests()).is_empty());
    }

    let failing = Fake::by_path(vec![
        subtitles::watching(&subtitles::unwatched()),
        subtitles::watch(subtitles::taken()),
        subtitles::held_languages(subtitles::unavailable()),
        subtitles::offering(&offered()),
    ]);
    let ctx = finder_ctx(
        "a_rehearsal_names_a_finder_failing_to_say",
        failing.clone(),
        true,
    )
    .rehearsing();
    recording(&ctx, &[(crate::settings::own::SUBTITLE_LANGUAGES, "nl")]);

    let wirings =
        super::super::super::subtitles::seed_subtitles(&ctx, &moved_finder(curators())).await;

    assert!(
        matches!(
            state_of(&wirings, LANGUAGES_HELD),
            Some(crate::seed::State::Failed { .. })
        ),
        "{wirings:?}"
    );
    assert!(subtitles::held_to(&failing.requests()).is_empty());
}

/// A finder that cannot say which providers it offers, or refuses a choice or a profile,
/// is reported in its own words.
#[tokio::test]
async fn a_finder_failing_the_hand_over_is_reported_failed() {
    let http = Fake::by_path(vec![
        subtitles::watching(&subtitles::unwatched()),
        subtitles::watch(subtitles::taken()),
        subtitles::languages(subtitles::refusing()),
        subtitles::providers(subtitles::unavailable()),
    ]);
    let ctx = finder_ctx(
        "a_finder_failing_the_hand_over_is_reported_failed",
        http,
        true,
    );

    let wirings =
        super::super::super::subtitles::seed_subtitles(&ctx, &moved_finder(curators())).await;

    for connection in [LANGUAGES_HELD, PROVIDERS_CHOSEN] {
        assert!(
            matches!(
                state_of(&wirings, connection),
                Some(crate::seed::State::Failed { .. })
            ),
            "{connection}: {wirings:?}"
        );
    }
    let refusing_choice = Fake::by_path(vec![
        subtitles::watching(&subtitles::unwatched()),
        subtitles::watch(subtitles::taken()),
        subtitles::languages(subtitles::unsupported()),
        subtitles::offering(&offered()),
        subtitles::use_providers(subtitles::refusing()),
    ]);
    let ctx = finder_ctx(
        "a_finder_refusing_a_choice_is_reported_failed",
        refusing_choice,
        true,
    );
    let wirings =
        super::super::super::subtitles::seed_subtitles(&ctx, &moved_finder(curators())).await;
    assert_eq!(state_of(&wirings, LANGUAGES_HELD), None);
    assert!(matches!(
        state_of(&wirings, PROVIDERS_CHOSEN),
        Some(crate::seed::State::Failed { .. })
    ));
}
