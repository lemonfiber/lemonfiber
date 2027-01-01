//! The folder a download client's completed downloads land in, handed to a curator that
//! takes one.

use super::common::service::*;
use lemonfiber_core::baseline::{Baseline, Origin};
use lemonfiber_core::journal::Journal;
use lemonfiber_core::ports::service::{Client as _, DownloadClient, RegisteredClient};
use lemonfiber_core::seed::{Baselines, State, wire_download_clients};
use lemonfiber_fixtures::ports::STAMPED;

const FOLDER: &str = "/data/downloads/complete/tv";

const FIELD: &str = "downloadclient:sabnzbd:8080:completed";

fn handed() -> DownloadClient {
    DownloadClient {
        completed: Some(FOLDER.to_owned()),
        ..client("SABnzbd", "sabnzbd", 8080)
    }
}

fn held_in(folder: Option<&str>) -> RegisteredClient {
    RegisteredClient {
        completed: folder.map(str::to_owned),
        ..holding("1", "sabnzbd", 8080, "their-tv")
    }
}

/// How a pass of the seed is run: whether it adopts, resets or only rehearses.
#[derive(Clone, Copy)]
struct Pass {
    adopt: bool,
    reset: bool,
    rehearsing: bool,
}

const SEED: Pass = Pass {
    adopt: false,
    reset: false,
    rehearsing: false,
};

const REHEARSAL: Pass = Pass {
    rehearsing: true,
    ..SEED
};

const ADOPTING: Pass = Pass {
    adopt: true,
    ..SEED
};

const RESETTING: Pass = Pass {
    reset: true,
    ..SEED
};

/// Wire `wanted` into `service` against `expected` on `pass`, answering every state,
/// what was recorded and what the service holds after.
async fn wired(
    service: &Receiving,
    wanted: &DownloadClient,
    expected: &Baseline,
    pass: Pass,
) -> (Vec<State>, Baseline, Vec<RegisteredClient>) {
    let mut journal = Journal::new();
    let mut records = Baseline::new();
    let wirings = wire_download_clients(
        service,
        "sonarr",
        std::slice::from_ref(wanted),
        &mut journal,
        &mut Baselines {
            expected,
            records: &mut records,
            adopt: pass.adopt,
            reset: pass.reset,
            rehearsing: pass.rehearsing,
        },
        STAMPED,
    )
    .await;
    let held = service.download_clients().await.unwrap_or_default();
    (
        wirings.into_iter().map(|wiring| wiring.state).collect(),
        records,
        held,
    )
}

fn lemonfiber_handed(folder: &str) -> Baseline {
    let mut baseline = Baseline::new();
    baseline.record("sonarr", FIELD, folder, STAMPED);
    baseline
}

#[tokio::test]
async fn a_client_registered_with_the_folder_holds_it_and_it_is_recorded() {
    let service = Receiving::with_clients(Mode::Normal, Vec::new());

    let (states, records, held) = wired(&service, &handed(), &Baseline::new(), SEED).await;

    assert_eq!(states, [State::Wired]);
    assert_eq!(records.expected("sonarr", FIELD), Some(FOLDER));
    assert_eq!(
        held.iter()
            .map(|one| one.completed.as_deref())
            .collect::<Vec<_>>(),
        [Some(FOLDER)]
    );
}

#[tokio::test]
async fn a_client_held_before_it_took_the_folder_is_handed_it_keeping_its_category() {
    let service = Receiving::with_clients(Mode::Normal, vec![held_in(None)]);

    let (states, records, held) = wired(&service, &handed(), &Baseline::new(), SEED).await;

    assert_eq!(states.get(1), Some(&State::Wired), "{states:?}");
    assert_eq!(records.expected("sonarr", FIELD), Some(FOLDER));
    assert_eq!(
        held,
        [RegisteredClient {
            completed: Some(FOLDER.to_owned()),
            ..held_in(None)
        }]
    );
}

#[tokio::test]
async fn the_folder_lemonfiber_handed_before_moves_to_the_one_its_category_completes_into() {
    let before = "/data/downloads/complete/series";
    let service = Receiving::with_clients(Mode::Normal, vec![held_in(Some(before))]);

    let (states, records, held) =
        wired(&service, &handed(), &lemonfiber_handed(before), SEED).await;

    assert_eq!(states.get(1), Some(&State::Wired), "{states:?}");
    assert_eq!(records.expected("sonarr", FIELD), Some(FOLDER));
    assert_eq!(
        held.iter()
            .map(|one| one.completed.as_deref())
            .collect::<Vec<_>>(),
        [Some(FOLDER)]
    );
}

#[tokio::test]
async fn a_folder_the_operator_chose_is_kept_and_said_drifted() {
    let theirs = "/mnt/finished";
    let service = Receiving::with_clients(Mode::Normal, vec![held_in(Some(theirs))]);

    let (states, records, held) = wired(&service, &handed(), &Baseline::new(), SEED).await;

    assert_eq!(states.get(1), Some(&State::Drifted), "{states:?}");
    assert_eq!(records.expected("sonarr", FIELD), None);
    assert_eq!(held, [held_in(Some(theirs))]);
}

#[tokio::test]
async fn a_client_holding_the_folder_is_left_as_it_is() {
    let service = Receiving::with_clients(Mode::Normal, vec![held_in(Some(FOLDER))]);

    let (states, records, held) = wired(&service, &handed(), &Baseline::new(), SEED).await;

    assert_eq!(states.len(), 1, "{states:?}");
    assert_eq!(records.expected("sonarr", FIELD), Some(FOLDER));
    assert_eq!(held, [held_in(Some(FOLDER))]);
}

#[tokio::test]
async fn a_rehearsal_says_the_folder_it_would_hand_and_hands_none() {
    let service = Receiving::with_clients(Mode::Normal, vec![held_in(None)]);

    let (states, records, held) = wired(&service, &handed(), &Baseline::new(), REHEARSAL).await;

    assert_eq!(
        states.get(1),
        Some(&State::WouldWire {
            yours: None,
            ours: Some(FOLDER.to_owned()),
        }),
        "{states:?}"
    );
    assert_eq!(records.expected("sonarr", FIELD), None);
    assert_eq!(held, [held_in(None)]);
}

#[tokio::test]
async fn a_curator_handed_no_folder_is_never_asked_about_one() {
    let service = Receiving::with_clients(Mode::Normal, vec![held_in(None)]);

    let (states, records, held) = wired(
        &service,
        &client("SABnzbd", "sabnzbd", 8080),
        &Baseline::new(),
        SEED,
    )
    .await;

    assert_eq!(states.len(), 1, "{states:?}");
    assert_eq!(records.expected("sonarr", FIELD), None);
    assert_eq!(held, [held_in(None)]);
}

#[tokio::test]
async fn an_adopting_pass_takes_the_operators_folder_as_theirs() {
    let theirs = "/mnt/finished";
    let service = Receiving::with_clients(Mode::Normal, vec![held_in(Some(theirs))]);

    let (states, records, held) = wired(&service, &handed(), &Baseline::new(), ADOPTING).await;

    assert_eq!(states.get(1), Some(&State::Adopted), "{states:?}");
    assert!(
        records
            .entry("sonarr", FIELD)
            .is_some_and(|record| record.value == theirs && record.origin == Origin::Adopted)
    );
    assert_eq!(held, [held_in(Some(theirs))]);
}

#[tokio::test]
async fn a_reset_putting_the_category_back_hands_the_folder_with_it() {
    let theirs = "/mnt/finished";
    let service = Receiving::with_clients(Mode::Normal, vec![held_in(Some(theirs))]);
    let mut expected = Baseline::new();
    expected.record("sonarr", "downloadclient:sabnzbd:8080", "tv", STAMPED);

    let (states, records, held) = wired(&service, &handed(), &expected, RESETTING).await;

    assert_eq!(states, [State::Wired]);
    assert_eq!(records.expected("sonarr", FIELD), Some(FOLDER));
    assert_eq!(
        held.iter()
            .map(|one| one.completed.as_deref())
            .collect::<Vec<_>>(),
        [Some(FOLDER)]
    );
}

#[tokio::test]
async fn a_client_refusing_the_folder_is_said_failed_and_nothing_is_recorded() {
    let service = Receiving::with_clients(Mode::RefusesUpdate, vec![held_in(None)]);

    let (states, records, held) = wired(&service, &handed(), &Baseline::new(), SEED).await;

    assert!(
        matches!(states.get(1), Some(State::Failed { .. })),
        "{states:?}"
    );
    assert_eq!(records.expected("sonarr", FIELD), None);
    assert_eq!(held, [held_in(None)]);
}

#[tokio::test]
async fn a_client_holding_no_category_is_handed_the_folder_with_lemonfibers() {
    let uncategorised = RegisteredClient {
        category: None,
        ..held_in(None)
    };
    let service = Receiving::with_clients(Mode::Normal, vec![uncategorised.clone()]);

    let (states, records, held) = wired(&service, &handed(), &Baseline::new(), SEED).await;

    assert_eq!(states.get(1), Some(&State::Wired), "{states:?}");
    assert_eq!(records.expected("sonarr", FIELD), Some(FOLDER));
    assert_eq!(
        held,
        [RegisteredClient {
            category: Some(handed().category),
            completed: Some(FOLDER.to_owned()),
            ..uncategorised
        }]
    );
}
