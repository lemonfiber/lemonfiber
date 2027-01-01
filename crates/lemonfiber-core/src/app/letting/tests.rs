use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::walking::Walking;

use super::stop_seeding;
use crate::config::Settings;
use crate::error::codes::space::ANOTHER_OFFER;
use crate::error::codes::space::NOT_HELD;
use crate::error::codes::space::NOTHING_TO_ASK;
use crate::error::codes::space::STILL_HELD;
use crate::ports::filesystem::{FsKind, Identity, StorageFacts};
use crate::ports::occupancy::Occupant;
use crate::ports::service::Seeded;
use crate::space::letting::agreement;
use crate::space::{Candidate, RATIO_CONSEQUENCE, Standing};
use crate::test_support::{
    CONTRACTED_KEY, SeedFs, a_context, contracted, contracted_context, env_without_password, json,
    torrent,
};

/// The download every case here names, and what it is called on both sides.
const HELD: &str = "Imported";

/// A walked file with a given number of names pointing at it.
fn file(path: &str, bytes: u64, inode: u64, links: u64) -> Occupant {
    Occupant {
        path: PathBuf::from(path),
        bytes,
        identity: Some(Identity { file: inode, links }),
    }
}

/// A volume of a terabyte with room to spare, so no case here is about the level.
fn facts() -> StorageFacts {
    StorageFacts {
        point: PathBuf::from("/srv"),
        kind: FsKind::classify("ext4"),
        removable: false,
        available: 900_000_000_000,
        total: 1_000_000_000_000,
    }
}

/// Settings naming a data location, and the directory this case keeps its own
/// files in — different per case, because they are written to a real disk and the
/// cases run at the same time.
fn measuring(scratch: &str) -> (Settings, lemonfiber_fixtures::scratch::Scratch) {
    let env = env_without_password(scratch);
    let settings = Settings {
        data_root: Some(PathBuf::from("/srv/media")),
        env_file: Some(env.to_path_buf()),
        ..Settings::default()
    };
    (settings, env)
}

/// The tree every case here walks: one download imported into a library, which is
/// the second name that says it is seeding after a good import.
fn a_tree() -> Vec<Occupant> {
    vec![
        file("/srv/media/downloads/Imported/a.mkv", 8_000, 41, 2),
        file("/srv/media/films/Imported/a.mkv", 8_000, 41, 2),
    ]
}

/// The client's listing of that one completed torrent, at a ratio of 1.75, as its
/// adapter answers it.
fn listing() -> Answer {
    torrent::answered(&vec![Seeded {
        name: HELD.to_owned(),
        bytes: 8_000,
        ratio: 175,
    }])
}

/// The client's listing of nothing completed, as its adapter answers it.
fn listing_nothing() -> Answer {
    torrent::answered(&Vec::<Seeded>::new())
}

/// The offer this stack's one download stands as, derived from the model rather
/// than from a run — so what a case answers with is the name the offer *should*
/// carry rather than the one it happened to print.
fn standing() -> String {
    agreement(&Candidate {
        name: HELD.to_owned(),
        bytes: 8_000,
        standing: Standing::Seeding { ratio: 175 },
        consequence: Some(RATIO_CONSEQUENCE.to_owned()),
    })
}

/// A context over that tree, its torrent client moved into its plugin, whose transport
/// answers from `routes`.
fn over(scratch: &str, routes: Arc<Fake>) -> crate::app::Ctx {
    let (settings, env) = measuring(scratch);
    torrent::reaching(
        a_context()
            .settings(settings)
            .holding(env)
            .build()
            .with_http(routes)
            .with_filesystem(Arc::new(SeedFs::keyed(None).with_facts(facts())))
            .with_occupancy(Walking::holding(a_tree())),
    )
}

/// The client's answer about what is still arriving, which is a different
/// question from what has arrived — and one the account asks on its way past.
fn arriving() -> &'static str {
    torrent::operation("transfers")
}

/// The client's answer about what it is still holding, which is this errand's.
fn completed() -> &'static str {
    torrent::operation("seeding")
}

/// The client letting a completed download go.
fn letting_go() -> &'static str {
    torrent::operation("stop_seeding")
}

/// A context whose client holds that download and answers every listing with it.
fn holding(scratch: &str) -> crate::app::Ctx {
    over(
        scratch,
        Fake::by_path(vec![
            (arriving(), torrent::answered(&Vec::<Seeded>::new())),
            (completed(), listing()),
        ]),
    )
}

#[tokio::test]
async fn a_stack_with_no_torrent_client_has_nothing_to_ask() {
    let ctx = a_context()
        .settings(Settings {
            data_root: Some(PathBuf::from("/srv/media")),
            ..Settings::default()
        })
        .build()
        .with_filesystem(Arc::new(SeedFs::keyed(None).with_facts(facts())))
        .with_occupancy(Walking::holding(a_tree()));
    let refused = stop_seeding(&ctx, HELD.to_owned(), None).await;
    assert!(refused.is_err_and(|problem| problem.code == NOTHING_TO_ASK));
}

#[tokio::test]
async fn a_name_the_client_is_not_holding_is_refused_rather_than_guessed_at() {
    let refused = stop_seeding(
        &holding("letting-unheld"),
        "Something.Else".to_owned(),
        None,
    )
    .await;
    assert!(refused.is_err_and(|problem| problem.code == NOT_HELD));
}

#[tokio::test]
async fn an_unanswered_request_states_the_consequence_and_takes_nothing() {
    let offer = stop_seeding(&holding("letting-offered"), HELD.to_owned(), None).await;
    assert!(
        offer.is_ok_and(|offer| offer.gone.is_none()
            && offer.download.standing == Standing::Seeding { ratio: 175 }
            && offer
                .download
                .consequence
                .is_some_and(|said| said.contains("ratio"))
            && offer.goes.contains("library")
            && offer.agreement == standing()),
        "the cost is said, the offer names itself, and nothing has been removed"
    );
}

#[tokio::test]
async fn an_agreement_given_for_another_reading_is_refused() {
    let refused = stop_seeding(
        &holding("letting-stale"),
        HELD.to_owned(),
        Some("deadbeef".to_owned()),
    )
    .await;
    assert!(refused.is_err_and(|problem| problem.code == ANOTHER_OFFER && problem.status() == 400));
}

#[tokio::test]
async fn a_rehearsal_says_what_would_go_and_asks_the_client_for_nothing() {
    // The transport can answer no removal at all, so a run that reached one would
    // be reported as having failed rather than passing quietly.
    let ctx = holding("letting-rehearsed").rehearsing();
    let taken = stop_seeding(&ctx, HELD.to_owned(), Some(standing())).await;
    assert!(
        taken.is_ok_and(|taken| taken
            .gone
            .is_some_and(|gone| gone.rehearsed && gone.bytes == 8_000 && gone.name == HELD)),
        "a rehearsal reports what would go without asking anything"
    );
}

#[tokio::test]
async fn an_answered_offer_is_the_only_thing_that_reaches_the_client() {
    let asking = Fake::by_path_in_turn(vec![
        (letting_go(), vec![torrent::taken()]),
        (arriving(), vec![torrent::answered(&Vec::<Seeded>::new())]),
        (
            completed(),
            // Three readings, in order: the offer's own, the answered run's, and the
            // read-back that says it has gone.
            vec![listing(), listing(), listing_nothing()],
        ),
    ]);
    let ctx = over("letting-taken", Arc::clone(&asking));

    assert!(stop_seeding(&ctx, HELD.to_owned(), None).await.is_ok());
    assert!(
        !asking.asked_for(letting_go()),
        "a reading removes nothing, whatever it found"
    );

    let taken = stop_seeding(&ctx, HELD.to_owned(), Some(standing())).await;
    assert!(
        taken.is_ok_and(|taken| taken
            .gone
            .is_some_and(|gone| !gone.rehearsed && gone.bytes == 8_000)),
        "answered by name, it goes, and the client is asked to take its files too"
    );
    assert!(asking.asked_for(letting_go()));
}

#[tokio::test]
async fn a_client_that_will_not_let_it_go_is_reported_rather_than_called_done() {
    // Still held is the honest reading: a removal called done while the client
    // goes on seeding would have a ratio recorded as lost while it is earned.
    let ctx = over(
        "letting-refused",
        Fake::by_path(vec![
            (letting_go(), Answer::Silent),
            (arriving(), torrent::answered(&Vec::<Seeded>::new())),
            (completed(), listing()),
        ]),
    );
    let refused = stop_seeding(&ctx, HELD.to_owned(), Some(standing())).await;
    assert!(refused.is_err_and(|problem| problem.code == STILL_HELD));
}

#[tokio::test]
async fn a_torrent_client_speaking_its_contract_is_told_over_it_to_let_go() {
    let project = Scratch::new("letting-contracted");
    let mut register = crate::plugin::Register::empty();
    assert!(
        register
            .record(contracted("seeding", "fetcher", "download.torrent"))
            .is_ok()
    );
    let held = Seeded {
        name: HELD.to_owned(),
        bytes: 8_000,
        ratio: 175,
    };
    let asking = Fake::by_path(vec![
        ("download.torrent/v1/transfers", Answer::reply(200, "[]")),
        (
            "download.torrent/v1/seeding",
            Answer::reply(200, json(&vec![held])),
        ),
        (
            "download.torrent/v1/stop_seeding",
            Answer::reply(200, "null"),
        ),
    ]);
    let env = env_without_password("letting-contracted");
    let ctx = contracted_context(&project, "fetcher", true)
        .over(crate::stack::Source::Embedded(&crate::stack::BUNDLED))
        .settings(Settings {
            data_root: Some(PathBuf::from("/srv/media")),
            env_file: Some(env.to_path_buf()),
            stack_dir: Some(project.to_path_buf()),
            ..Settings::default()
        })
        .build()
        .with_http(asking.clone())
        .with_filesystem(Arc::new(SeedFs::keyed(None).with_facts(facts())))
        .with_occupancy(Walking::holding(a_tree()));
    let kept = crate::app::plugins::kept_at(&ctx).unwrap_or_default();
    assert!(std::fs::write(&kept, register.to_json().unwrap_or_default()).is_ok());

    let offer = stop_seeding(&ctx, HELD.to_owned(), None).await;
    assert!(offer.is_ok_and(|offer| offer.gone.is_none() && offer.agreement == standing()));
    assert!(!asking.asked_for("stop_seeding"));

    let taken = stop_seeding(&ctx, HELD.to_owned(), Some(standing())).await;
    assert!(taken.is_ok_and(|taken| {
        taken
            .gone
            .is_some_and(|gone| !gone.rehearsed && gone.name == HELD)
    }));
    let told: Vec<_> = asking
        .requests()
        .into_iter()
        .filter(|asked| asked.url.ends_with("/stop_seeding"))
        .map(|asked| {
            let key = asked
                .headers
                .into_iter()
                .find(|(name, _)| name == "Authorization")
                .map(|(_, value)| value);
            (asked.url, asked.body, key)
        })
        .collect();
    assert_eq!(
        told,
        vec![(
            "http://127.0.0.1:8080/lemonfiber/download.torrent/v1/stop_seeding".to_owned(),
            Some(json(&serde_json::json!({ "name": HELD }))),
            Some(format!("Bearer {CONTRACTED_KEY}")),
        )]
    );
    assert!(!asking.asked_for("/api/v2/"));
}
