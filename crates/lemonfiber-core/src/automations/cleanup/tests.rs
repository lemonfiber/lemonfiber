mod reaching;

use super::choosing::{chosen, Asked, Held, Played, Unplaced, Weighed};
use super::store::Kept;
use crate::instant::{Instant, DAY};
use crate::model::{CleanupEvidence, CleanupPlan, CleanupRule};
use crate::ports::media::Kind;
use crate::ports::service::{CuratedFile, CuratorId, EpisodeNumbers};

const NOW: u64 = 1_000 * DAY;
const IDLE: u64 = 180 * DAY;
const FILM: i64 = 603;
const SERIES: i64 = 81_189;

fn days_ago(days: u64) -> Instant {
    Instant::from_seconds(NOW - days * DAY)
}

fn episode(number: u32) -> EpisodeNumbers {
    EpisodeNumbers { season: 1, number }
}

fn played(kind: Kind, reference: i64, episode: Option<EpisodeNumbers>, ago: u64) -> Played {
    Played {
        kind,
        reference,
        episode,
        heard: days_ago(ago),
        account: "ana".to_owned(),
        finished: true,
    }
}

fn film() -> Held {
    Held {
        curator: "radarr".to_owned(),
        kind: Kind::Movies,
        id: CuratorId::from(7),
        title: "The Matrix".to_owned(),
        reference: FILM,
        files: vec![CuratedFile {
            id: CuratorId::from(70),
            episodes: Vec::new(),
            path: "/data/media/movies/The Matrix (1999)/The Matrix.mkv".to_owned(),
            size: 8_000_000_000,
        }],
    }
}

fn series() -> Held {
    Held {
        curator: "sonarr".to_owned(),
        kind: Kind::Tv,
        id: CuratorId::from(3),
        title: "Breaking Bad".to_owned(),
        reference: SERIES,
        files: vec![
            CuratedFile {
                id: CuratorId::from(31),
                episodes: vec![episode(1), episode(2)],
                path: "/data/media/tv/Breaking Bad/S01E01-E02.mkv".to_owned(),
                size: 3_000_000_000,
            },
            CuratedFile {
                id: CuratorId::from(33),
                episodes: vec![episode(3)],
                path: "/data/media/tv/Breaking Bad/S01E03.mkv".to_owned(),
                size: 1_500_000_000,
            },
        ],
    }
}

fn asked(made: u64, member: &str, open: bool) -> Asked {
    Asked {
        kind: Some(Kind::Movies),
        item: Some(CuratorId::from(7)),
        member: Some(member.to_owned()),
        made: Some(days_ago(made)),
        open,
    }
}

fn weigh(played: &[Played], unplaced: &[Unplaced], asked: &[Asked], held: &[Held]) -> Vec<i64> {
    chosen(
        &Weighed {
            now: Instant::from_seconds(NOW),
            idle: IDLE,
            played,
            unplaced,
            asked,
        },
        held,
    )
    .iter()
    .flat_map(|title| {
        title
            .candidates
            .iter()
            .filter_map(|candidate| candidate.file.id.as_str().parse().ok())
    })
    .collect()
}

#[test]
fn a_film_played_and_left_idle_past_the_window_is_a_candidate_with_its_evidence() {
    let plays = [
        played(Kind::Movies, FILM, None, 200),
        played(Kind::Movies, FILM, None, 400),
    ];
    let titles = chosen(
        &Weighed {
            now: Instant::from_seconds(NOW),
            idle: IDLE,
            played: &plays,
            unplaced: &[],
            asked: &[],
        },
        &[film()],
    );
    let candidate = titles.first().and_then(|title| title.candidates.first());
    assert_eq!(
        candidate.map(|candidate| (candidate.rule, candidate.evidence, candidate.file.size)),
        Some((
            CleanupRule::PlayedAndIdle,
            CleanupEvidence {
                last_played: days_ago(200),
                finished: 2
            },
            8_000_000_000
        ))
    );
}

#[test]
fn a_film_played_within_the_window_or_never_played_is_no_candidate() {
    assert!(weigh(
        &[played(Kind::Movies, FILM, None, 179)],
        &[],
        &[],
        &[film()]
    )
    .is_empty());
    assert!(weigh(&[], &[], &[], &[film()]).is_empty());
}

#[test]
fn a_part_way_play_older_than_the_window_counts_as_abandoned() {
    let mut play = played(Kind::Movies, FILM, None, 365);
    play.finished = false;
    assert_eq!(weigh(&[play], &[], &[], &[film()]), [70]);
}

#[test]
fn a_file_holding_several_episodes_is_a_candidate_only_where_each_was_played() {
    let one = [played(Kind::Tv, SERIES, Some(episode(1)), 200)];
    assert!(weigh(&one, &[], &[], &[series()]).is_empty());
    let both = [
        played(Kind::Tv, SERIES, Some(episode(1)), 200),
        played(Kind::Tv, SERIES, Some(episode(2)), 250),
    ];
    assert_eq!(weigh(&both, &[], &[], &[series()]), [31]);
}

#[test]
fn the_plan_holds_its_titles_by_curator_whatever_order_the_curators_answered_in() {
    let plays = [
        played(Kind::Movies, FILM, None, 200),
        played(Kind::Tv, SERIES, Some(episode(1)), 200),
        played(Kind::Tv, SERIES, Some(episode(2)), 200),
    ];
    assert_eq!(
        weigh(&plays, &[], &[], &[series(), film()]),
        weigh(&plays, &[], &[], &[film(), series()])
    );
    assert_eq!(weigh(&plays, &[], &[], &[series(), film()]), [70, 31]);
}

#[test]
fn a_series_is_judged_file_by_file_so_a_recent_episode_keeps_only_its_own_file() {
    let plays = [
        played(Kind::Tv, SERIES, Some(episode(1)), 200),
        played(Kind::Tv, SERIES, Some(episode(2)), 200),
        played(Kind::Tv, SERIES, Some(episode(3)), 5),
    ];
    assert_eq!(weigh(&plays, &[], &[], &[series()]), [31]);
}

#[test]
fn a_title_holds_its_candidates_by_file_whatever_order_the_curator_answered_them_in() {
    let plays = [
        played(Kind::Tv, SERIES, Some(episode(1)), 200),
        played(Kind::Tv, SERIES, Some(episode(2)), 200),
        played(Kind::Tv, SERIES, Some(episode(3)), 200),
    ];
    let mut reversed = series();
    reversed.files.reverse();

    assert_eq!(weigh(&plays, &[], &[], &[reversed]), [31, 33]);
    assert_eq!(weigh(&plays, &[], &[], &[series()]), [31, 33]);
}

#[test]
fn an_open_request_for_the_title_keeps_every_file_of_it() {
    let plays = [played(Kind::Movies, FILM, None, 200)];
    assert!(weigh(&plays, &[], &[asked(400, "ben", true)], &[film()]).is_empty());
}

#[test]
fn an_asker_who_has_not_finished_it_protects_it_until_their_ask_falls_out_of_the_window() {
    let plays = [played(Kind::Movies, FILM, None, 200)];
    assert!(weigh(&plays, &[], &[asked(30, "ben", false)], &[film()]).is_empty());
    assert_eq!(
        weigh(&plays, &[], &[asked(300, "ben", false)], &[film()]),
        [70]
    );
}

#[test]
fn an_asker_who_finished_it_protects_nothing() {
    let plays = [played(Kind::Movies, FILM, None, 200)];
    assert_eq!(
        weigh(&plays, &[], &[asked(190, "ana", false)], &[film()]),
        [70]
    );
}

#[test]
fn a_recent_play_the_media_server_no_longer_places_keeps_the_title_it_was_played_under() {
    let plays = [played(Kind::Movies, FILM, None, 200)];
    let unplaced = |kind, name: &str, ago| {
        [Unplaced {
            kind,
            name: name.to_owned(),
            heard: days_ago(ago),
        }]
    };
    for (name, stays) in [
        ("the matrix", true),
        ("The Matrix (1999)", true),
        ("The  Matrix!", true),
        ("The Matrix Reloaded", false),
    ] {
        let chosen = weigh(&plays, &unplaced(Kind::Movies, name, 3), &[], &[film()]);
        assert_eq!(chosen.is_empty(), stays, "{name}");
    }
    let series = unplaced(Kind::Tv, "The Matrix", 3);
    assert!(!weigh(&plays, &series, &[], &[film()]).is_empty());
    let old = unplaced(Kind::Movies, "The Matrix", 190);
    assert!(!weigh(&plays, &old, &[], &[film()]).is_empty());
}

#[test]
fn a_plan_id_changes_when_any_size_or_piece_of_evidence_does() {
    let plays = [played(Kind::Movies, FILM, None, 200)];
    let weighed = Weighed {
        now: Instant::from_seconds(NOW),
        idle: IDLE,
        played: &plays,
        unplaced: &[],
        asked: &[],
    };
    let first = super::identified(&chosen(&weighed, &[film()]));
    let mut grown = film();
    if let Some(file) = grown.files.first_mut() {
        file.size += 1;
    }
    assert_ne!(first, super::identified(&chosen(&weighed, &[grown])));
    assert_eq!(first, super::identified(&chosen(&weighed, &[film()])));
    assert_eq!(first.len(), 64);
}

#[test]
fn a_plan_is_applied_once_and_one_never_drawn_is_not_applied() {
    let plan = |id: &str| CleanupPlan {
        id: id.to_owned(),
        drawn: days_ago(0),
        reclaims: 1,
        titles: Vec::new(),
        held_back: Vec::new(),
        limit: None,
    };
    let mut kept = Kept::default();
    kept.drew(Some(plan("a")));
    kept.drew(Some(plan("b")));
    assert!(kept.may_apply("a") && kept.may_apply("b"));
    assert!(!kept.may_apply("never"));
    kept.spend("b");
    assert!(!kept.may_apply("b"));
    assert_eq!(kept.plan, None);
    kept.drew(None);
    assert!(kept.nothing_matches);
}
