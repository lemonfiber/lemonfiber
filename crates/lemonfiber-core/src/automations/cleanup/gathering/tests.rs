use super::{Gap, asked_of, curator_gap, place};
use crate::ports::media::Kind;
use crate::ports::service::{
    CuratorId, EpisodeNumbers, Failure, HouseholdRequest, MediaStatus, Medium, RequestStatus,
};

const PILOT: EpisodeNumbers = EpisodeNumbers {
    season: 1,
    number: 1,
};

fn placed(
    medium: Medium,
    reference: Option<i64>,
    episode: Option<EpisodeNumbers>,
) -> Option<(Kind, i64, Option<EpisodeNumbers>)> {
    place(medium, reference, episode).map(|place| (place.kind, place.reference, place.episode))
}

fn request(
    request_status: Option<RequestStatus>,
    media_status: Option<MediaStatus>,
) -> HouseholdRequest {
    HouseholdRequest {
        id: 1,
        made: None,
        member: "Ana".to_owned(),
        member_id: Some("ana".to_owned()),
        kind: Some(Kind::Movies),
        title_id: None,
        item: Some(7),
        arrived: None,
        shelf_id: None,
        request_status,
        media_status,
    }
}

#[test]
fn a_film_or_an_episode_the_media_server_names_is_placed_and_nothing_else_is() {
    assert_eq!(
        placed(Medium::Film, Some(603), Some(PILOT)),
        Some((Kind::Movies, 603, None))
    );
    assert_eq!(
        placed(Medium::Episode, Some(81), Some(PILOT)),
        Some((Kind::Tv, 81, Some(PILOT)))
    );
    for (medium, reference, episode) in [
        (Medium::Episode, Some(81), None),
        (Medium::Film, None, None),
        (Medium::Series, Some(81), None),
        (Medium::Other, Some(81), None),
    ] {
        assert_eq!(placed(medium, reference, episode), None, "{medium:?}");
    }
}

#[test]
fn a_request_is_open_until_it_was_refused_failed_finished_or_its_media_arrived() {
    for (request_status, media_status, open) in [
        (None, None, true),
        (
            Some(RequestStatus::Pending),
            Some(MediaStatus::Available),
            true,
        ),
        (Some(RequestStatus::Approved), None, true),
        (
            Some(RequestStatus::Approved),
            Some(MediaStatus::Unknown),
            true,
        ),
        (
            Some(RequestStatus::Approved),
            Some(MediaStatus::Pending),
            true,
        ),
        (
            Some(RequestStatus::Approved),
            Some(MediaStatus::Processing),
            true,
        ),
        (
            Some(RequestStatus::Approved),
            Some(MediaStatus::PartlyAvailable),
            true,
        ),
        (
            Some(RequestStatus::Approved),
            Some(MediaStatus::Available),
            false,
        ),
        (
            Some(RequestStatus::Approved),
            Some(MediaStatus::Deleted),
            false,
        ),
        (Some(RequestStatus::Declined), None, false),
        (Some(RequestStatus::Failed), None, false),
        (Some(RequestStatus::Completed), None, false),
    ] {
        let asked = asked_of(request(request_status, media_status));
        assert_eq!(asked.open, open, "{request_status:?} with {media_status:?}");
        assert_eq!(
            (asked.kind, asked.item, asked.member.as_deref()),
            (Some(Kind::Movies), Some(CuratorId::from(7)), Some("ana"))
        );
    }
}

#[test]
fn a_curator_without_files_or_refusing_the_key_answers_short_and_one_silent_is_unasked() {
    let service = || "radarr".to_owned();
    assert_eq!(
        curator_gap(
            "radarr",
            &Failure::Unsupported {
                service: service(),
                detail: "minor 9".to_owned(),
                behind: None,
            }
        ),
        Gap {
            why: "radarr's adapter does not answer the files it holds".to_owned(),
            unasked: false,
        }
    );
    assert_eq!(
        curator_gap("radarr", &Failure::Unauthorised { service: service() }),
        Gap {
            why: "radarr refused the key lemonfiber holds for it".to_owned(),
            unasked: false,
        }
    );
    let remembered = curator_gap("radarr", &Failure::Remembered { service: service() });
    assert!(!remembered.unasked);
    assert!(
        remembered
            .why
            .starts_with("radarr refused the credential earlier"),
        "{}",
        remembered.why
    );
    assert_eq!(
        curator_gap("radarr", &Failure::Unavailable { service: service() }),
        Gap {
            why: "radarr did not answer: radarr is not answering".to_owned(),
            unasked: true,
        }
    );
}
