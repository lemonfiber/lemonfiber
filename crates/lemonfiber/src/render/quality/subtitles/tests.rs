use lemonfiber_core::instant::Instant;
use lemonfiber_core::model::{
    FetchOutcome, ItemFetched, Proof, ProofState, SubtitleProviderRead, SubtitlesReport,
    SubtitlesState,
};
use lemonfiber_core::ports::media::Kind;
use lemonfiber_core::ports::service::{
    MissingSubtitles, SubtitlePlacement, SubtitleProviderState, SubtitledItem, UnfoundSubtitle,
};

use super::subtitles;
use crate::render::news::moment;

fn item() -> SubtitledItem {
    SubtitledItem {
        which: Kind::Tv,
        id: lemonfiber_ports::service::CuratorId::from(7),
        episode: None,
    }
}

fn unset(state: SubtitlesState) -> SubtitlesReport {
    SubtitlesReport {
        state,
        finder: None,
        languages: Vec::new(),
        providers: Vec::new(),
        missing: Vec::new(),
        proof: Proof {
            state: ProofState::Unproven,
            checked: None,
            against: "a test fetch".to_owned(),
            why: Some("no subtitle finder watches a curator".to_owned()),
        },
        fetched: Vec::new(),
        rehearsed: false,
    }
}

fn provider(
    name: &str,
    paid: bool,
    account: bool,
    state: SubtitleProviderState,
) -> SubtitleProviderRead {
    SubtitleProviderRead {
        name: name.to_owned(),
        paid,
        account,
        in_use: state != SubtitleProviderState::Off,
        state,
    }
}

#[test]
fn a_stack_without_a_finder_says_where_subtitles_stand_and_why() {
    assert_eq!(
        subtitles(&unset(SubtitlesState::Unconfigured)).text(),
        "Subtitles: not set up\n  proof: not proved yet, against a test fetch\n  never checked yet\n  \
         no subtitle finder watches a curator\n  languages: none set"
    );
}

#[test]
fn each_state_and_proof_is_said_in_words() {
    let said = |state| {
        let mut report = unset(state);
        report.rehearsed = true;
        subtitles(&report).text()
    };
    for (state, words) in [
        (SubtitlesState::NoProfile, "no language profile set"),
        (SubtitlesState::Unproven, "not proved yet"),
        (SubtitlesState::Ready, "ready"),
        (SubtitlesState::Fetching, "fetching"),
        (SubtitlesState::Complete, "complete"),
        (SubtitlesState::Degraded, "degraded"),
    ] {
        assert!(
            said(state).starts_with(&format!("Subtitles: {words} (rehearsal)\n")),
            "{state:?}"
        );
    }
    for (state, words) in [
        (ProofState::Working, "working"),
        (ProofState::Unknown, "cannot be told"),
    ] {
        let mut report = unset(SubtitlesState::Ready);
        report.proof.state = state;
        assert!(
            subtitles(&report)
                .text()
                .contains(&format!("proof: {words}, against"))
        );
    }
}

#[test]
fn a_finder_is_said_with_its_providers_what_is_missing_and_what_each_fetch_came_to() {
    let report = SubtitlesReport {
        finder: Some("bazarr".to_owned()),
        languages: vec!["nl".to_owned(), "en".to_owned()],
        providers: vec![
            provider("podnapisi", false, false, SubtitleProviderState::Working),
            provider("addic7ed", false, true, SubtitleProviderState::Off),
            provider("paid", true, true, SubtitleProviderState::Off),
            provider(
                "gestdown",
                false,
                false,
                SubtitleProviderState::RateLimited {
                    until: Instant::from_seconds(1_795_563_600),
                },
            ),
            provider(
                "down",
                false,
                false,
                SubtitleProviderState::Unavailable {
                    why: "timed out".to_owned(),
                },
            ),
            provider(
                "keyed",
                false,
                true,
                SubtitleProviderState::Refused {
                    why: "bad key".to_owned(),
                },
            ),
        ],
        missing: vec![MissingSubtitles {
            item: item(),
            languages: vec!["nl".to_owned()],
        }],
        proof: Proof {
            state: ProofState::Working,
            checked: Some(1_795_563_600),
            against: "a test fetch for tv item 7".to_owned(),
            why: None,
        },
        fetched: vec![
            ItemFetched {
                item: item(),
                outcome: FetchOutcome::Fetched {
                    placed: vec![SubtitlePlacement {
                        language: "nl".to_owned(),
                        provider: "podnapisi".to_owned(),
                        file: "/tv/a.nl.srt".to_owned(),
                    }],
                    unfound: vec![UnfoundSubtitle {
                        language: "en".to_owned(),
                        why: "none found".to_owned(),
                    }],
                },
            },
            ItemFetched {
                item: item(),
                outcome: FetchOutcome::Fetched {
                    placed: Vec::new(),
                    unfound: Vec::new(),
                },
            },
            ItemFetched {
                item: item(),
                outcome: FetchOutcome::Rehearsed,
            },
            ItemFetched {
                item: item(),
                outcome: FetchOutcome::Unanswered {
                    why: "refused".to_owned(),
                },
            },
        ],
        ..unset(SubtitlesState::Ready)
    };

    let at = moment(1_795_563_600);
    assert_eq!(
        subtitles(&report).text(),
        format!(
            "Subtitles by bazarr: ready\n  proof: working, against a test fetch for tv item 7\n  \
             last checked {at}\n  languages: nl, en\n  provider podnapisi: in use, working\n  \
             provider addic7ed: not in use, off, needs an account\n  \
             provider paid: not in use, off, needs a paid tier\n  \
             provider gestdown: in use, rate-limited until {at}\n  \
             provider down: in use, unavailable: timed out\n  \
             provider keyed: in use, refused: bad key, needs an account\n  \
             missing tv item 7: nl\n  \
             fetched tv item 7: placed nl from podnapisi at /tv/a.nl.srt; found no en: none found\n  \
             fetched tv item 7: nothing placed\n  would fetch tv item 7\n  \
             did not fetch tv item 7: refused"
        )
    );
}

#[test]
fn an_outcome_that_is_no_choice_about_the_media_renders_nothing_here() {
    use lemonfiber_core::app::Outcome;
    use lemonfiber_core::model::StuckReport;
    assert!(
        super::super::media_held(&Outcome::Stuck(StuckReport::default()))
            .text()
            .is_empty()
    );
    assert_eq!(
        super::super::media_held(&Outcome::Subtitles(unset(SubtitlesState::Ready))).text(),
        subtitles(&unset(SubtitlesState::Ready)).text()
    );
}
