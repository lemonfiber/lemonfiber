//! Adding or dropping a download protocol while something is coming down.

use super::{
    changing, env_at, held, over, reaching, refusal, stance, Said, AGREED, TORRENT, UNSAID, USENET,
};
use lemonfiber_core::app::{dispatch, Command, Ctx, Outcome, Setting, Waiting};
use lemonfiber_core::config::Protocols;
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::reconfigure::{Review, Stance};
use lemonfiber_fixtures::support::Reporting;
use lemonfiber_testing::{torrent, usenet};
use std::path::PathBuf;
use std::sync::Arc;

/// The same, having asked to wait for what is still coming down.
const WAITING: Said = Said {
    confirmed: false,
    waiting: Waiting::ForTheDownloads,
};

/// `ctx` reaching both download clients moved into their plugins, for a stack directory
/// tests share: each recorded beside its env file and keyed wherever its configuration
/// directory is, with the engine saying each adapter runs beside the curator.
fn downloading(ctx: Ctx) -> Ctx {
    let mut ctx = torrent::keyed(usenet::keyed(ctx));
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["sonarr"], Lifecycle::Running, Health::Healthy)
            .alongside(usenet::running())
            .alongside(torrent::running()),
    );
    ctx
}

#[tokio::test]
async fn dropping_torrents_while_one_is_coming_down_reports_it_and_offers_to_wait() {
    // Ninety-four per cent of the way down, and no tracker resumes that everywhere.
    // The operator almost never knows — they are thinking about the setting they
    // typed, not about what is inside the client it takes away.
    let from = PathBuf::from("/srv/media");
    let env = env_at("in-flight", &from);
    let ctx = downloading(over(
        env.to_path_buf(),
        &from,
        Protocols::both(),
        usenet::beside_torrents(&[torrent::carrying()], &[]),
        Vec::new(),
    ));

    let review = changing(&ctx, TORRENT, "off", UNSAID).await;

    let named: Vec<String> = review
        .as_ref()
        .map(|review| {
            review
                .findings
                .active
                .iter()
                .map(|download| download.name.clone())
                .collect()
        })
        .unwrap_or_default();
    assert!(named.contains(&torrent::CARRIED.to_owned()), "{named:?}");
    assert_eq!(stance(review.as_ref()), Some(Stance::Blocked));
    let refusal = refusal(review.as_ref()).unwrap_or_default();
    assert!(refusal.contains("--wait"), "{refusal}");
    assert!(refusal.contains("--confirm"), "{refusal}");
    // What it keeps is stated even while it is refusing, because that is the half the
    // operator is actually weighing.
    let kept = review
        .map(|review| review.findings.keeps.join(" | "))
        .unwrap_or_default();
    assert!(kept.contains("/srv/media/downloads"), "{kept}");
    assert_eq!(held(&env, TORRENT), None, "a refused change writes nothing");
}

/// Narrowed to the protocol being dropped: a torrent is in no danger from switching Usenet
/// off, and naming it would be reporting work nothing is about to interrupt.
#[tokio::test]
async fn dropping_usenet_names_what_is_coming_down_over_usenet_and_not_the_torrents() {
    let from = PathBuf::from("/srv/media");
    let env = env_at("usenet-in-flight", &from);
    let ctx = downloading(over(
        env.to_path_buf(),
        &from,
        Protocols::both(),
        usenet::beside_torrents(&[torrent::carrying()], &[usenet::carrying()]),
        Vec::new(),
    ));

    let review = changing(&ctx, USENET, "off", UNSAID).await;

    let named: Vec<(String, String)> = review
        .as_ref()
        .map(|review| {
            review
                .findings
                .active
                .iter()
                .map(|download| (download.protocol.clone(), download.name.clone()))
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(
        named,
        vec![("usenet".to_owned(), usenet::CARRIED.to_owned())],
        "only what the dropped protocol is carrying"
    );
    assert_eq!(stance(review.as_ref()), Some(Stance::Blocked));
    assert_eq!(held(&env, USENET), None);
}

/// A client of the protocol being dropped that runs and does not answer refuses the change as
/// a download would, named, and a client of the other protocol is not.
#[tokio::test]
async fn dropping_a_protocol_whose_client_does_not_answer_names_that_client_alone() {
    let from = PathBuf::from("/srv/media");
    let env = env_at("silent", &from);
    let mut ctx = downloading(over(
        env.to_path_buf(),
        &from,
        Protocols::both(),
        lemonfiber_fixtures::http::Fake::silent(),
        Vec::new(),
    ));
    ctx.seams.engine = Arc::new(
        Reporting::holding(
            &["sonarr", torrent::PLUGIN, "sabnzbd"],
            Lifecycle::Running,
            Health::Healthy,
        )
        .alongside(usenet::running())
        .alongside(torrent::running()),
    );

    let review = changing(&ctx, TORRENT, "off", UNSAID).await;

    let named: Vec<String> = review
        .as_ref()
        .map(|review| {
            let unread = review.findings.active_unread.iter();
            unread.map(|client| client.service.clone()).collect()
        })
        .unwrap_or_default();
    assert_eq!(named, vec![torrent::PLUGIN.to_owned()]);
    assert_eq!(stance(review.as_ref()), Some(Stance::Blocked));
    let refusal = refusal(review.as_ref()).unwrap_or_default();
    assert!(refusal.contains(torrent::PLUGIN), "{refusal}");
    assert_eq!(held(&env, TORRENT), None, "a refused change writes nothing");
}

#[tokio::test]
async fn the_offer_to_wait_taken_up_lets_the_downloads_finish_and_then_makes_the_change() {
    // The clients hold nothing, so the wait is over as soon as it begins — which is
    // the case worth driving: what is proven here is that the change goes through the
    // wait rather than around it, and a fixture that never drained would only prove a
    // test can hang.
    let from = PathBuf::from("/srv/media");
    let env = env_at("waited", &from);
    let ctx = downloading(over(
        env.to_path_buf(),
        &from,
        Protocols::both(),
        usenet::beside_torrents(&[torrent::finished()], &[]),
        Vec::new(),
    ));

    let review = changing(
        &ctx,
        TORRENT,
        "off",
        Said {
            confirmed: true,
            ..WAITING
        },
    )
    .await;

    assert_eq!(stance(review.as_ref()), Some(Stance::Applied));
    assert!(review.is_some_and(|review| review.findings.active.is_empty()));
    assert_eq!(held(&env, TORRENT).as_deref(), Some("off"));
}

/// `ctx` with both download clients themselves running beside their adapters.
fn running_both(mut ctx: Ctx) -> Ctx {
    ctx.seams.engine = Arc::new(
        Reporting::holding(
            &["sonarr", torrent::PLUGIN, usenet::PLUGIN],
            Lifecycle::Running,
            Health::Healthy,
        )
        .alongside(usenet::running())
        .alongside(torrent::running()),
    );
    ctx
}

/// The wait a change takes is for the protocol it drops: a client of the other one that does
/// not answer, and one still downloading, hold it up no more than the change stops them.
#[tokio::test(start_paused = true)]
async fn waiting_to_drop_a_protocol_waits_for_no_client_of_the_other() {
    let from = PathBuf::from("/srv/media");
    for (name, usenet_says) in [
        ("other-silent", torrent::unavailable()),
        ("other-busy", usenet::transfers(&[usenet::carrying()]).1),
    ] {
        let env = env_at(name, &from);
        let ctx = running_both(downloading(over(
            env.to_path_buf(),
            &from,
            Protocols::both(),
            lemonfiber_fixtures::http::Fake::by_path(vec![
                torrent::transfers(&[torrent::finished()]),
                (usenet::operation("transfers"), usenet_says),
            ]),
            Vec::new(),
        )));
        let began = tokio::time::Instant::now();

        let agreed = Said {
            confirmed: true,
            ..WAITING
        };
        // Bounded, since a client still downloading is waited for without an end.
        let review = tokio::time::timeout(
            std::time::Duration::from_secs(60 * 60),
            changing(&ctx, TORRENT, "off", agreed),
        )
        .await
        .ok()
        .flatten();

        assert_eq!(stance(review.as_ref()), Some(Stance::Applied), "{name}");
        assert_eq!(held(&env, TORRENT).as_deref(), Some("off"), "{name}");
        assert!(
            began.elapsed() < std::time::Duration::from_secs(10),
            "{name}: {:?}",
            began.elapsed()
        );
    }
}

/// A client of the protocol being dropped that never says what it is downloading ends the
/// wait, and nothing is written.
#[tokio::test(start_paused = true)]
async fn a_change_whose_wait_ends_on_a_silent_client_writes_nothing() {
    let from = PathBuf::from("/srv/media");
    let env = env_at("wait-silent", &from);
    let ctx = running_both(downloading(over(
        env.to_path_buf(),
        &from,
        Protocols::both(),
        lemonfiber_fixtures::http::Fake::silent(),
        Vec::new(),
    )));

    let refused = dispatch(
        Command::ConfigSet(
            Setting::to(TORRENT, "off")
                .agreed(true)
                .waiting(Waiting::ForTheDownloads),
        ),
        &ctx,
    )
    .await
    .err();

    assert_eq!(
        refused.as_ref().map(|why| why.code),
        Some(lemonfiber_core::error::codes::life::CLIENT_SILENT)
    );
    let summary = refused.map(|why| why.summary).unwrap_or_default();
    assert!(summary.contains(torrent::PLUGIN), "{summary}");
    assert!(!summary.contains(usenet::PLUGIN), "{summary}");
    assert_eq!(held(&env, TORRENT), None);
}

#[tokio::test]
async fn asking_a_change_that_takes_nothing_away_to_wait_waits_for_nothing() {
    // A wait is the offer a *reduction* makes. Asked of a change that opens something,
    // it must not sit down in front of every download on the machine.
    let from = PathBuf::from("/srv/media");
    let env = env_at("not-a-reduction", &from);
    let fake = usenet::beside_torrents(&[torrent::carrying()], &[]);
    let ctx = downloading(over(
        env.to_path_buf(),
        &from,
        Protocols::none(),
        Arc::clone(&fake),
        Vec::new(),
    ));

    let review = changing(&ctx, USENET, "on", WAITING).await;

    assert_eq!(stance(review.as_ref()), Some(Stance::Pending));
    assert!(
        fake.requests().is_empty(),
        "a change that takes nothing away asked the clients anyway: {:?}",
        fake.requests()
    );
}

#[tokio::test]
async fn adding_usenet_asks_for_its_own_login_and_never_for_a_tunnel() {
    let from = PathBuf::from("/srv/media");
    let env = env_at("adding", &from);
    let ctx = reaching(env.to_path_buf(), &from, Protocols::none(), Vec::new());

    let review = changing(&ctx, USENET, "on", AGREED).await;

    let opened: Vec<String> = review
        .as_ref()
        .map(|review| {
            review
                .findings
                .opens
                .iter()
                .filter_map(|open| open.setting.clone())
                .collect()
        })
        .unwrap_or_default();
    assert!(opened.contains(&"USENET_HOST".to_owned()), "{opened:?}");
    assert!(!opened.contains(&"VPN_PROVIDER".to_owned()), "{opened:?}");
    assert_eq!(stance(review.as_ref()), Some(Stance::Applied));
    assert_eq!(held(&env, USENET).as_deref(), Some("on"));
}

#[tokio::test]
async fn switching_on_what_is_already_on_opens_nothing_and_keeps_nothing() {
    // A change that leaves the protocols where they are says nothing about them: a
    // report of what a protocol opens, attached to a change that opened nothing, is a
    // warning nobody caused.
    let from = PathBuf::from("/srv/media");
    let env = env_at("already-on", &from);
    let ctx = reaching(
        env.to_path_buf(),
        &from,
        Protocols {
            usenet: true,
            torrent: false,
        },
        Vec::new(),
    );

    let review = changing(&ctx, USENET, "on", AGREED).await;

    assert!(review.is_some_and(|review| !review.findings.any()));
}

/// A change asked for with `offer`, waiting for what is still coming down, or nothing where
/// it was still waiting after an hour.
async fn waiting_on(ctx: &Ctx, offer: Option<String>) -> Option<Review> {
    let change = Setting::to(TORRENT, "off")
        .offered(offer)
        .waiting(Waiting::ForTheDownloads);
    let hour = std::time::Duration::from_secs(60 * 60);
    let answered = tokio::time::timeout(hour, dispatch(Command::ConfigSet(change), ctx)).await;
    match answered {
        Ok(Ok(Outcome::Config(report))) => report.review,
        _ => None,
    }
}

/// A review names what is still coming down and waits for none of it, with no offer and with
/// one that does not fit; the offer that stands waits, and writes nothing while it does.
#[tokio::test(start_paused = true)]
async fn only_the_offer_that_stands_waits_for_what_is_coming_down() {
    let from = PathBuf::from("/srv/media");
    let env = env_at("offered-wait", &from);
    let ctx = running_both(downloading(over(
        env.to_path_buf(),
        &from,
        Protocols::both(),
        usenet::beside_torrents(&[torrent::carrying()], &[]),
        Vec::new(),
    )));

    let mut offer = None;
    for asked in [None, Some("00000000".to_owned())] {
        let review = waiting_on(&ctx, asked).await;
        assert_eq!(stance(review.as_ref()), Some(Stance::Pending), "{review:?}");
        assert!(
            review.as_ref().is_some_and(
                |review| review.findings.active.len() == 1 && !review.findings.stops.is_empty()
            ),
            "{review:?}"
        );
        offer = review.and_then(|review| review.offer);
    }
    assert!(offer.is_some());

    assert_eq!(waiting_on(&ctx, offer).await, None);
    assert_eq!(held(&env, TORRENT), None);
}

/// Whoever changes the setting by hand while a wait goes on, as soon as the wait says what it
/// waits for.
struct Meanwhile(PathBuf);

#[async_trait::async_trait]
impl lemonfiber_core::ports::narration::Narrator for Meanwhile {
    async fn say(&self, said: &str) {
        if said.starts_with("waiting for 1 download") {
            let _ = lemonfiber_core::config::store::set(&self.0, TORRENT, "on");
        }
    }
}

/// A stack whose torrent client answers each of `turns` in turn, the last repeating, with the
/// settings file it reads.
fn taking_turns(
    name: &str,
    turns: Vec<Vec<lemonfiber_core::ports::service::Download>>,
) -> (lemonfiber_fixtures::scratch::Scratch, Ctx) {
    let from = PathBuf::from("/srv/media");
    let env = env_at(name, &from);
    let answers = turns
        .iter()
        .map(|downloads| torrent::transfers(downloads).1)
        .collect();
    let http = lemonfiber_fixtures::http::Fake::by_path_in_turn(vec![
        (torrent::operation("transfers"), answers),
        (
            usenet::operation("transfers"),
            vec![usenet::transfers(&[]).1],
        ),
    ]);
    let stack = over(
        env.to_path_buf(),
        &from,
        Protocols::both(),
        http,
        Vec::new(),
    );
    (env, running_both(downloading(stack)))
}

/// Dropping torrents, asked for with `offer`, or nothing where it went wrong.
async fn dropping(ctx: &Ctx, offer: Option<String>, waiting: Waiting) -> Option<Review> {
    let change = Setting::to(TORRENT, "off").offered(offer).waiting(waiting);
    match dispatch(Command::ConfigSet(change), ctx).await {
        Ok(Outcome::Config(report)) => report.review,
        _ => None,
    }
}

/// A download that finished since the review takes nothing from the yes, waited for or not.
#[tokio::test(start_paused = true)]
async fn an_offer_still_fits_once_what_it_interrupts_has_finished() {
    let coming = || vec![torrent::carrying()];
    let done = || vec![torrent::finished()];
    for (name, turns, waiting) in [
        ("offered-done", vec![coming(), done()], Waiting::Never),
        (
            "offered-waited",
            vec![coming(), coming(), coming(), done()],
            Waiting::ForTheDownloads,
        ),
    ] {
        let (env, ctx) = taking_turns(name, turns);
        let review = dropping(&ctx, None, Waiting::Never).await;
        let named = review.as_ref().map(|review| review.findings.active.len());
        assert_eq!(named, Some(1), "{name}: {review:?}");

        let applied = dropping(&ctx, review.and_then(|review| review.offer), waiting).await;

        assert_eq!(
            stance(applied.as_ref()),
            Some(Stance::Applied),
            "{applied:?}"
        );
        assert_eq!(held(&env, TORRENT).as_deref(), Some("off"), "{name}");
    }
}

/// A download that started since the review was not agreed to, so nothing is written and the
/// review names it.
#[tokio::test]
async fn an_offer_does_not_fit_a_download_that_started_since() {
    let another = lemonfiber_core::ports::service::Download {
        name: "Another.iso".to_owned(),
        ..torrent::carrying()
    };
    let (env, ctx) = taking_turns(
        "offered-new",
        vec![
            vec![torrent::carrying()],
            vec![torrent::carrying(), another],
        ],
    );
    let first = dropping(&ctx, None, Waiting::Never).await;
    let offer = first.and_then(|review| review.offer);
    assert!(offer.is_some());

    let anew = dropping(&ctx, offer, Waiting::Never).await;

    assert_eq!(stance(anew.as_ref()), Some(Stance::Pending), "{anew:?}");
    assert_eq!(anew.map(|review| review.findings.active.len()), Some(2));
    assert_eq!(held(&env, TORRENT), None);
}

/// A setting changed by hand while the downloads were waited for is read again: the offer
/// was given for what it held before, so nothing is written over it.
#[tokio::test(start_paused = true)]
async fn a_setting_changed_during_the_wait_is_not_written_over() {
    let coming = || vec![torrent::carrying()];
    let (env, ctx) = taking_turns(
        "offered-changed",
        vec![coming(), coming(), coming(), vec![torrent::finished()]],
    );
    let ctx = ctx.with_narrator(Arc::new(Meanwhile(env.to_path_buf())));
    let first = dropping(&ctx, None, Waiting::Never).await;
    let offer = first.and_then(|review| review.offer);
    assert!(offer.is_some());

    let anew = dropping(&ctx, offer.clone(), Waiting::ForTheDownloads).await;

    assert_eq!(stance(anew.as_ref()), Some(Stance::Pending), "{anew:?}");
    assert!(
        anew.is_some_and(|review| review.change.from.as_deref() == Some("on")
            && review.offer.is_some()
            && review.offer != offer)
    );
    assert_eq!(held(&env, TORRENT).as_deref(), Some("on"));
}
