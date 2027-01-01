use lemonfiber_core::model::{Episode, Located, Pinned, Season};
use lemonfiber_core::model::{GrantReport, Held, Medium, PartWay, PartWayReport, TitleReport};
use lemonfiber_core::model::{
    SubtitleFlagReport, SubtitleFlagging, SubtitleLanguagesReport, Title, WatchedReport,
};

use super::{
    approved, clock, grant, part_way, played, subtitle_flagged, subtitle_languages, subtitled,
    title, watched,
};

fn held(at: Located) -> Held {
    Held {
        id: "f1".to_owned(),
        title: "Heat".to_owned(),
        year: Some(1995),
        medium: Medium::Film,
        at,
    }
}

fn a_title(at: Located) -> TitleReport {
    TitleReport {
        member: "ana".to_owned(),
        id: "a7".to_owned(),
        title: Some(Title {
            held: held(at),
            overview: Some("A heist.".to_owned()),
            minutes: Some(170),
            genres: vec!["Crime".to_owned()],
            certificate: Some("16".to_owned()),
            released: None,
            seasons: Vec::new(),
        }),
        rehearsed: false,
    }
}

#[test]
fn a_located_title_says_where_it_plays_and_what_the_door_presents() {
    let text = title(&a_title(Located {
        stream_from: Some("https://h:8920/Videos/f1/master.m3u8".to_owned()),
        door: Some(Pinned {
            fingerprint: "ab12".to_owned(),
        }),
        ..Located::default()
    }))
    .text();
    assert!(text.contains("Heat (1995, film)"), "{text}");
    assert!(text.contains("170 minutes · 16 · Crime"), "{text}");
    assert!(
        text.contains("plays from https://h:8920/Videos/f1/master.m3u8"),
        "{text}"
    );
    assert!(text.contains("the door presents ab12"), "{text}");
}

#[test]
fn an_unlocated_title_says_why() {
    let text = title(&a_title(Located {
        unlocated: Some(lemonfiber_error::household::Obstacle::new(
            lemonfiber_error::codes::play::SERVER_SILENT,
            "no address",
        )),
        ..Located::default()
    }))
    .text();
    assert!(text.contains("! no address"), "{text}");
    assert!(!text.contains("plays from"), "{text}");
}

#[test]
fn part_way_says_how_far_of_how_long() {
    let report = PartWayReport {
        member: "ana".to_owned(),
        part_way: vec![PartWay {
            held: held(Located::default()),
            position: 3725,
            length: Some(6000),
        }],
        available: true,
        ..PartWayReport::default()
    };
    let text = part_way(&report).text();
    assert!(text.contains("at 1:02:05 of 1:40:00"), "{text}");
}

#[test]
fn nothing_part_way_is_said_as_the_answer() {
    let report = PartWayReport {
        available: true,
        ..PartWayReport::default()
    };
    assert!(
        part_way(&report)
            .text()
            .contains("Nothing part-way through")
    );
}

#[test]
fn a_grant_and_a_rehearsal_of_one_read_differently() {
    let mut report = GrantReport {
        member: "ana".to_owned(),
        granted: true,
        token: Some("fe".repeat(16)),
        lasts_until: "2026-11-08".to_owned(),
        rehearsed: false,
    };
    let said = grant(&report).text();
    assert!(said.contains("now plays as ana, until 2026-11-08"));
    assert!(!said.contains(&"fe".repeat(16)));
    report.granted = false;
    assert!(grant(&report).text().contains("would play as ana"));
}

#[test]
fn progress_is_said_as_a_finish_or_a_time() {
    let mut report = WatchedReport {
        id: "f1".to_owned(),
        position: 90,
        ended: false,
        rehearsed: false,
    };
    assert!(watched(&report).text().contains("Recorded at 1:30."));
    report.ended = true;
    assert!(watched(&report).text().contains("finished"));
    assert_eq!(clock(59), "0:59");
}

#[test]
fn a_title_off_the_shelf_is_said_as_such() {
    let report = TitleReport {
        title: None,
        ..a_title(Located::default())
    };
    assert!(
        title(&report)
            .text()
            .contains("No such title on this shelf.")
    );
}

/// A series lists each season, and each episode by its number where it has one.
#[test]
fn a_series_lists_its_seasons_and_numbered_episodes() {
    let episode = |name: &str, number: Option<u32>| Episode {
        held: Held {
            title: name.to_owned(),
            medium: Medium::Episode,
            ..held(Located::default())
        },
        number,
        overview: None,
        minutes: None,
    };
    let mut report = a_title(Located::default());
    if let Some(title) = report.title.as_mut() {
        title.seasons = vec![Season {
            id: "s1".to_owned(),
            name: "Season 1".to_owned(),
            number: Some(1),
            episodes: vec![episode("Pilot", Some(1)), episode("Special", None)],
        }];
    }
    let text = title(&report).text();
    assert!(text.contains("  Season 1"), "{text}");
    assert!(text.contains("    1. Pilot"), "{text}");
    assert!(text.contains("    Special"), "{text}");
}

#[test]
fn what_could_not_be_read_part_way_is_said() {
    let report = PartWayReport {
        member: "ana".to_owned(),
        findings: vec![lemonfiber_error::household::Obstacle::new(
            lemonfiber_error::codes::play::SERVER_SILENT,
            "unread",
        )],
        ..PartWayReport::default()
    };
    let text = part_way(&report).text();
    assert!(text.contains("  ! unread"), "{text}");
    assert!(!text.contains("Nothing part-way through"), "{text}");
}

/// A channel is a line with its number, its name, what is on and its certificate where
/// each is known, and its id; no channel at all is said as the answer.
#[test]
fn channels_are_listed_with_what_is_on_and_none_is_said_as_the_answer() {
    use lemonfiber_core::model::ChannelsReport;
    use lemonfiber_core::ports::service::{Channel, Programme};
    let mut report = ChannelsReport {
        member: "Ada".to_owned(),
        id: "a7f3".to_owned(),
        channels: vec![
            Channel {
                id: "c1".to_owned(),
                name: "Kids".to_owned(),
                number: Some("7".to_owned()),
                now: Some(Programme {
                    title: "Cartoons".to_owned(),
                    certificate: Some("U".to_owned()),
                    ends: None,
                }),
            },
            Channel {
                id: "c2".to_owned(),
                name: "News".to_owned(),
                number: None,
                now: Some(Programme {
                    title: "Headlines".to_owned(),
                    certificate: None,
                    ends: None,
                }),
            },
            Channel {
                id: "c3".to_owned(),
                name: "Quiet".to_owned(),
                number: None,
                now: None,
            },
        ],
        rehearsed: false,
    };
    let text = super::channels(&report).text();
    assert!(text.contains("Ada — live TV"), "{text}");
    assert!(text.contains("  7 Kids — Cartoons (U)  [c1]"), "{text}");
    assert!(text.contains("  News — Headlines  [c2]"), "{text}");
    assert!(text.contains("  Quiet  [c3]"), "{text}");
    report.channels.clear();
    assert!(
        super::channels(&report)
            .text()
            .contains("No channel this member may watch now")
    );
}

/// A guide is a line for each channel, then each programme with when it starts and ends
/// and its certificate where it has one, then where the guide ends or that it holds
/// nothing; no channel at all is said as the answer.
#[test]
fn a_guide_lists_each_channels_programmes_and_where_its_guide_ends() {
    use lemonfiber_core::instant::Instant;
    use lemonfiber_core::model::{GuideReport, Guided};
    use lemonfiber_core::ports::service::Airing;
    let at = |hour: u64| Instant::from_seconds(1_794_592_800 + hour * 3_600);
    let mut report = GuideReport {
        member: "Ada".to_owned(),
        id: "a7f3".to_owned(),
        channels: vec![
            Guided {
                id: "c1".to_owned(),
                name: "Kids".to_owned(),
                number: Some("7".to_owned()),
                programmes: vec![
                    Airing {
                        title: "Cartoons".to_owned(),
                        certificate: Some("U".to_owned()),
                        starts: at(0),
                        ends: at(1),
                    },
                    Airing {
                        title: "A quiz".to_owned(),
                        certificate: None,
                        starts: at(2),
                        ends: at(3),
                    },
                ],
                guide_until: Some(at(3)),
            },
            Guided {
                id: "c3".to_owned(),
                name: "Quiet".to_owned(),
                ..Guided::default()
            },
        ],
        rehearsed: false,
    };
    let text = super::guide(&report).text();
    assert!(text.contains("Ada — live TV guide"), "{text}");
    assert!(text.contains("  7 Kids  [c1]"), "{text}");
    assert!(
        text.contains(&format!(
            "    {} to {} — Cartoons (U)",
            at(0).said(),
            at(1).said()
        )),
        "{text}"
    );
    assert!(
        text.contains(&format!(
            "    {} to {} — A quiz\n",
            at(2).said(),
            at(3).said()
        )),
        "{text}"
    );
    assert!(
        text.contains(&format!("    The guide reaches {}.", at(3).said())),
        "{text}"
    );
    assert!(text.contains("  Quiet  [c3]"), "{text}");
    assert!(
        text.contains("    The media server's guide holds nothing on it from now."),
        "{text}"
    );
    report.channels.clear();
    assert!(
        super::guide(&report)
            .text()
            .contains("No channel this member may watch now")
    );
}

/// A live stream opened says where each path is served, the door it presents and a code
/// for each; one closed, rehearsed or unlocated says that instead.
#[test]
fn a_live_stream_says_where_it_is_served_or_why_it_is_not() {
    use lemonfiber_core::model::TunedReport;
    let opened = TunedReport {
        channel: "c1".to_owned(),
        member: "Ada".to_owned(),
        stream: Some("ls1".to_owned()),
        direct: Some("https://h:8920/live/ls1/stream.ts?pass=p".to_owned()),
        transcoded: Some("https://h:8920/videos/c1/live.m3u8?pass=p".to_owned()),
        fingerprint: Some("ab12".to_owned()),
        lapses: Some(1_800_000_000),
        unlocated: None,
        rehearsed: false,
    };
    let text = super::tuned(&opened).text();
    assert!(text.contains("Channel c1 is open for Ada as ls1"), "{text}");
    assert!(text.contains("the door presents ab12"), "{text}");
    assert!(text.contains("As the tuner sends it:"), "{text}");
    assert!(
        text.contains("  https://h:8920/videos/c1/live.m3u8?pass=p"),
        "{text}"
    );
    assert_eq!(text.matches("The same, for a camera:").count(), 2, "{text}");

    let closed = TunedReport {
        channel: "c1".to_owned(),
        member: "Ada".to_owned(),
        ..TunedReport::default()
    };
    assert!(
        super::tuned(&closed)
            .text()
            .contains("Channel c1 is closed for Ada.")
    );
    let rehearsed = TunedReport {
        rehearsed: true,
        ..closed.clone()
    };
    assert!(
        super::tuned(&rehearsed)
            .text()
            .contains("rehearsed, so nothing was opened")
    );
    let unlocated = TunedReport {
        unlocated: Some(lemonfiber_error::household::Obstacle::new(
            lemonfiber_error::codes::play::PASSLESS,
            "no door",
        )),
        ..closed
    };
    assert_eq!(
        super::tuned(&unlocated).text().trim(),
        "! no door (PLAY-17)"
    );
}

/// A title playing in a browser says where, on what pass, with a code; a rehearsal says
/// it would play, and an unlocated one why it does not.
#[test]
fn a_browser_play_says_where_it_plays_or_why_it_does_not() {
    use lemonfiber_core::model::PlayReport;
    let rehearsed = PlayReport {
        id: "f1".to_owned(),
        member: "Ada".to_owned(),
        ..PlayReport::default()
    };
    assert!(
        super::play(&rehearsed)
            .text()
            .contains("f1 would play in a browser as Ada.")
    );
    let playing = PlayReport {
        stream_from: Some("https://door.example/videos/f1/master.m3u8?pass=p".to_owned()),
        lapses: Some(1_800_000_000),
        ..rehearsed.clone()
    };
    let text = super::play(&playing).text();
    assert!(
        text.contains("f1 plays in a browser as Ada, on a pass lapsing at"),
        "{text}"
    );
    assert!(text.contains("The same, for a camera:"), "{text}");
    let unlocated = PlayReport {
        unlocated: Some(lemonfiber_error::household::Obstacle::new(
            lemonfiber_error::codes::play::NO_BROWSER_ROUTE,
            "no route",
        )),
        ..rehearsed
    };
    assert_eq!(
        super::play(&unlocated).text().trim(),
        "! no route (PLAY-19)"
    );
}

#[test]
fn a_flag_says_only_whether_another_subtitle_is_looked_for() {
    let mut report = SubtitleFlagReport {
        id: "f1".to_owned(),
        language: "nl".to_owned(),
        flagged: SubtitleFlagging::Looking,
        rehearsed: false,
    };
    assert_eq!(
        subtitle_flagged(&report).text(),
        "Another subtitle is being looked for."
    );
    report.flagged = SubtitleFlagging::NonePlaced;
    assert!(
        subtitle_flagged(&report)
            .text()
            .contains("No subtitle was placed for it in that language.")
    );
}

#[test]
fn the_household_languages_are_printed_by_name_in_their_order() {
    let report = SubtitleLanguagesReport {
        languages: vec!["Dutch".to_owned(), "English".to_owned()],
    };
    assert_eq!(subtitle_languages(&report).text(), "Dutch\nEnglish");
    assert_eq!(
        subtitle_languages(&SubtitleLanguagesReport::default()).text(),
        "No subtitle language is wanted."
    );
}

#[test]
fn a_subtitle_answer_is_printed_by_its_kind_and_nothing_else_is() {
    use lemonfiber_core::app::Outcome;
    let named = SubtitleLanguagesReport {
        languages: vec!["Dutch".to_owned()],
    };
    assert_eq!(
        subtitled(&Outcome::SubtitleLanguages(named)).text(),
        "Dutch"
    );
    assert_eq!(
        subtitled(&Outcome::Watched(WatchedReport::default())).text(),
        ""
    );
}

#[test]
fn a_device_let_in_is_said_to_play_now_and_a_rehearsal_to_have_let_none_in() {
    use lemonfiber_core::model::ApprovalReport;
    assert_eq!(
        approved(ApprovalReport {
            approved: true,
            rehearsed: false,
        })
        .text(),
        "The device may play now."
    );
    assert_eq!(
        approved(ApprovalReport {
            approved: false,
            rehearsed: true,
        })
        .text(),
        "Rehearsed, so no device was let in."
    );
}

#[test]
fn a_device_let_in_is_printed_by_its_kind_and_nothing_else_is() {
    use lemonfiber_core::app::Outcome;
    use lemonfiber_core::model::ApprovalReport;
    assert_eq!(
        played(&Outcome::Approved(ApprovalReport {
            approved: true,
            rehearsed: false,
        }))
        .text(),
        "The device may play now."
    );
    assert_eq!(
        played(&Outcome::Watched(WatchedReport::default())).text(),
        ""
    );
}

#[test]
fn a_viewing_history_says_what_was_watched_when_and_how_far_or_why_none_is_said() {
    use lemonfiber_core::app::Outcome;
    use lemonfiber_core::instant::Instant;
    use lemonfiber_core::model::{Completion, HistoryState, ViewingHistoryReport, WatchedPlay};
    let history = |state, plays| {
        super::watching(&Outcome::ViewingHistory(ViewingHistoryReport {
            state,
            begins: None,
            plays,
            rehearsed: false,
        }))
        .text()
    };
    let begun = super::watching(&Outcome::ViewingHistory(ViewingHistoryReport {
        state: HistoryState::Kept,
        begins: Some(Instant::from_seconds(0)),
        plays: Vec::new(),
        rehearsed: false,
    }))
    .text();
    assert!(begun.starts_with("The history begins "), "{begun}");
    let film = WatchedPlay {
        title: "Heat".to_owned(),
        series: None,
        episode: None,
        medium: Medium::Film,
        watched: Instant::from_seconds(0),
        completion: Completion::Unknown,
    };
    assert!(history(HistoryState::Kept, vec![film.clone()]).contains("Heat, "));
    assert!(history(HistoryState::Kept, vec![film.clone()]).contains("how far is not known"));
    let episode = WatchedPlay {
        title: "Pilot".to_owned(),
        series: Some("Spring Tide".to_owned()),
        episode: Some(lemonfiber_core::ports::service::EpisodeNumbers {
            season: 2,
            number: 5,
        }),
        medium: Medium::Episode,
        completion: Completion::Finished,
        ..film.clone()
    };
    let unnumbered = WatchedPlay {
        episode: None,
        completion: Completion::Partly { percent: 40 },
        ..episode.clone()
    };
    let said = history(HistoryState::Kept, vec![episode, unnumbered]);
    assert!(said.contains("Spring Tide S02E05 Pilot, "), "{said}");
    assert!(said.contains(", finished"), "{said}");
    assert!(said.contains("Spring Tide: Pilot, "), "{said}");
    assert!(said.contains(", 40% through"), "{said}");
    assert!(
        super::watching(&Outcome::Playing(
            lemonfiber_core::model::PlayingReport::default()
        ))
        .text()
        .is_empty()
    );
    assert_eq!(
        history(HistoryState::Kept, Vec::new()),
        "Nothing watched yet."
    );
    assert_eq!(
        history(HistoryState::Off, vec![film]),
        "Viewing history is off, so none is kept."
    );
    assert_eq!(
        history(HistoryState::Hidden, Vec::new()),
        "Viewing history is hidden."
    );
}

#[test]
fn a_renewed_grant_says_until_when_it_holds_and_a_rehearsal_renews_nothing() {
    let renewal = |rehearsed| {
        lemonfiber_core::app::Outcome::Renewed(lemonfiber_core::screening::Renewed {
            member: "ada".to_owned(),
            lasts_until: "2026-12-25".to_owned(),
            rehearsed,
        })
    };
    let holds = played(&renewal(false)).text();
    assert!(
        holds.contains("ada's grant to play holds until 2026-12-25"),
        "{holds}"
    );
    assert!(!holds.contains("rehearsal"), "{holds}");
    let rehearsed = played(&renewal(true)).text();
    assert!(
        rehearsed.contains("A rehearsal renews nothing"),
        "{rehearsed}"
    );
}
