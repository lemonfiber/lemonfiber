use std::path::Path;
use std::sync::Arc;

use lunarlight_token::Hash;

use super::{Page, invitations};
use crate::invitation::{Offer, Offers, Stage};
use crate::ports::service::Member;
use crate::test_support::guards::{DECLINE, Decline, Serving};

fn member(id: &str, name: &str, claimed: bool) -> Member {
    Member {
        id: id.to_owned(),
        name: name.to_owned(),
        claimed,
        tells_password: true,
        last_signed_in: None,
        ..Member::default()
    }
}

/// A password sealed once, whatever it is.
fn sealed() -> String {
    let bound = lemonfiber_ports::sealing::Bound {
        account: "9",
        issued: 1,
    };
    let password = lemonfiber_fixtures::passwords::a_password();
    password
        .as_bytes()
        .first_chunk()
        .and_then(|nonce| lemonfiber_ports::sealing::seal("0f", bound, *nonce, &password))
        .unwrap_or_default()
}

/// An offer its `secret` opens, or one that nothing opens yet.
fn offer(secret: Option<&str>) -> Offer {
    Offer {
        offered: crate::instant::Instant::from_seconds(1_791_021_600),
        lapses: crate::instant::Instant::from_seconds(1_791_194_400),
        claim: secret.map(|secret| Hash::of(secret).hex()),
        sealed: secret.map(|_| sealed()),
        code: false,
        stage: match secret {
            Some(_) => Stage::Ready,
            None => Stage::Unfinished,
        },
        made: true,
    }
}

/// Every offer an account of the household holds the password of is handed over, whatever the
/// media server says of a claim: whether somebody took it up is the service's own to tell.
#[test]
fn the_invitations_hold_each_finished_offer_of_the_household() {
    let offers: Offers = [
        ("9".to_owned(), offer(Some("ana-token"))),
        ("10".to_owned(), offer(None)),
        ("11".to_owned(), offer(Some("bo-token"))),
        ("12".to_owned(), offer(Some("gone-token"))),
    ]
    .into_iter()
    .collect();
    let household = [
        member("9", "ana", false),
        member("10", "cy", false),
        member("11", "bo", true),
    ];

    let held = invitations(&offers, &household, true);

    let handed: Vec<_> = held
        .invitations
        .iter()
        .map(|one| (one.account.as_str(), one.name.as_str()))
        .collect();
    assert_eq!(handed, [("11", "bo"), ("9", "ana")]);
    assert_eq!(held.least, Some(12));
    let ana = held.invitations.iter().find(|one| one.account == "9");
    assert!(ana.is_some_and(|one| {
        one.token == Hash::of("ana-token").hex()
            && !one.sealed.is_empty()
            && !one.code
            && (one.issued, one.lapses) == (1_791_021_600, 1_791_194_400)
    }));
}

/// An offer 0.19.2 left open is handed over as one to keep, which no secret opens, where the
/// service can be told to keep it and nobody chose a password since; and not where it would be
/// removed or where nothing names it.
#[test]
fn an_offer_left_open_is_handed_over_only_as_one_to_keep() {
    let open = |claim: Option<&str>| Offer {
        stage: Stage::Open,
        claim: claim.map(str::to_owned),
        ..Offer::begun(crate::instant::Instant::from_seconds(1_791_021_600))
    };
    let offers: Offers = [
        ("9", open(Some("d9"))),
        ("10", open(Some("d10"))),
        ("11", open(Some("d11"))),
        ("12", open(None)),
    ]
    .map(|(id, offer)| (id.to_owned(), offer))
    .into_iter()
    .collect();
    let mut untelling = member("10", "cy", true);
    untelling.tells_password = false;
    let household = [
        member("9", "ana", false),
        untelling,
        member("11", "bo", true),
        member("12", "ed", false),
    ];

    let handed = invitations(&offers, &household, true).invitations;

    let told: Vec<_> = handed
        .iter()
        .map(|one| (one.token.as_str(), one.issued, one.lapses, one.keep))
        .collect();
    assert_eq!(
        told,
        [
            ("d10", 1_791_021_600, 1_791_194_400, true),
            ("d9", 1_791_021_900, 1_791_194_400, true),
        ]
    );
    assert!(handed.iter().all(|one| one.sealed.is_empty() && !one.code));
    assert!(
        invitations(&offers, &household, false)
            .invitations
            .is_empty()
    );
}

/// The minor of the service from which how a claimed account is told may be left out.
const UNTOLD_FROM: u32 = 2;

/// The pinned service still has to be told how the media server tells a claimed account, so it
/// is: once the pinned one takes a hand-over without, the field has to go.
#[test]
fn the_pinned_service_is_told_how_a_claimed_account_is_told() {
    use lemonfiber_contract::capabilities::invite::decline;

    let pinned = lemonfiber_bundled::PINNED
        .iter()
        .find(|one| one.first_party.plugin == super::SERVICE);
    let speaks = pinned.and_then(|one| {
        one.copy
            .split('"')
            .filter_map(lemonfiber_contract::declared)
            .find(|one| one.capability == decline::CAPABILITY && one.major == decline::MAJOR)
    });

    assert!(
        speaks.is_some_and(|one| one.minor < UNTOLD_FROM),
        "the pinned decline takes invitations without `claimed`: stop handing it over"
    );
    assert!(invitations(&Offers::default(), &[], true).claimed.is_some());
}

#[test]
fn an_account_is_declined_where_its_offers_token_was_refused() {
    use crate::ports::service::Declined;

    let offers: Offers = [
        ("9".to_owned(), offer(Some("ana-token"))),
        ("10".to_owned(), offer(Some("bo-token"))),
        ("11".to_owned(), offer(None)),
    ]
    .into_iter()
    .collect();
    let refusals = [
        Declined {
            token: Hash::of("ana-token").hex(),
            account: "9".to_owned(),
            at: 1,
        },
        Declined {
            token: Hash::of("an-older-token").hex(),
            account: "10".to_owned(),
            at: 1,
        },
    ];

    let declined = super::refused(&offers, &refusals);

    assert_eq!(
        declined.into_iter().collect::<Vec<_>>(),
        vec!["9".to_owned()]
    );
}

#[test]
fn an_account_is_removed_at_its_lapse_only_for_the_offer_standing_now() {
    use crate::ports::service::{Lapsed, LeftBecause, TakenBack};

    let offers: Offers = [
        ("9".to_owned(), offer(Some("ana-token"))),
        ("10".to_owned(), offer(Some("bo-token"))),
        ("11".to_owned(), offer(Some("cy-token"))),
        ("12".to_owned(), offer(None)),
    ]
    .into_iter()
    .collect();
    let lapse = |token: &str, account: &str, name: &str, outcome| Lapsed {
        token: Hash::of(token).hex(),
        account: account.to_owned(),
        name: name.to_owned(),
        issued: 1,
        at: 2,
        outcome,
    };
    let lapses = [
        lapse("ana-token", "9", "ana", TakenBack::Removed),
        lapse("an-older-token", "10", "bo", TakenBack::Removed),
        lapse(
            "cy-token",
            "11",
            "cy",
            TakenBack::Left {
                why: LeftBecause::Claimed,
            },
        ),
        lapse("bo-token", "somebody-else", "bo", TakenBack::Removed),
    ];

    let removed = super::removed(&offers, &lapses);

    assert_eq!(
        removed.into_iter().collect::<Vec<_>>(),
        vec![("9".to_owned(), "ana".to_owned())]
    );
}

/// A context over a stack written out on the real disk whose decline service, moved into
/// its plugin, answers as `decline` does.
fn reaching(decline: Decline) -> crate::app::Ctx {
    let mut ctx = crate::test_support::a_context().build();
    ctx.settings.env_file =
        crate::app::targets::project_directory(&ctx.stack, None).map(|at| at.join(".env"));
    let decline = Arc::new(decline);
    DECLINE.reaching(ctx).with_http(
        Serving::beside(lemonfiber_fixtures::http::Fake::silent())
            .decline(&decline)
            .transport(),
    )
}

/// What the decline service answers it declined is read, and an answer it will not give
/// declines nobody and removed nobody: what it says cannot be told.
#[tokio::test]
async fn what_the_service_will_not_answer_declines_and_removed_nobody() {
    let offers: Offers = [("9".to_owned(), offer(Some("ana-token")))]
        .into_iter()
        .collect();
    let declining = || {
        Decline::default().declining(vec![crate::ports::service::Declined {
            token: Hash::of("ana-token").hex(),
            account: "9".to_owned(),
            at: 1,
        }])
    };
    assert_eq!(
        super::declined(&reaching(declining()), &offers)
            .await
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["9".to_owned()],
        "what the service answers is what is read"
    );

    let silent = reaching(declining().refusing(&["refusals", "lapses"]));

    assert!(super::declined(&silent, &offers).await.is_empty());
    assert!(super::removed_at_lapse(&silent, &offers).await.is_empty());
}

/// With no record on disk, or no stack written out to hold one, there is nothing to read,
/// and nobody is declined or removed.
#[tokio::test]
async fn without_a_stack_on_disk_nobody_is_declined() {
    let ctx = crate::test_support::a_context().build();
    let offers: Offers = [("9".to_owned(), offer(Some("ana-token")))]
        .into_iter()
        .collect();

    assert!(super::declined(&ctx, &offers).await.is_empty());
    assert!(super::removed_at_lapse(&ctx, &offers).await.is_empty());

    let unwritten = crate::test_support::a_context()
        .over(crate::stack::Source::Embedded(
            &crate::test_support::STACKLET,
        ))
        .build();
    assert!(super::declined(&unwritten, &offers).await.is_empty());
    assert!(
        super::removed_at_lapse(&unwritten, &offers)
            .await
            .is_empty()
    );
}

/// The plugin that fills the decline service in the tests that ask it.
const THEIRS: &str = "their-decline";

/// The decline service filled by [`THEIRS`] alone, speaking its contract where `speaks`,
/// written at `project` and trusted as first-party.
fn filled_by_theirs(project: &Path, speaks: bool) -> crate::wiring::Fillers {
    use crate::test_support::{CONTRACTED_PORT, a_placed, an_installed, contracted};
    let installed = if speaks {
        contracted(THEIRS, THEIRS, super::decline::CAPABILITY)
    } else {
        an_installed(
            THEIRS,
            vec![a_placed(
                THEIRS,
                &[super::decline::CAPABILITY],
                Some(CONTRACTED_PORT),
            )],
        )
    };
    crate::test_support::stack_fillers(
        Vec::new(),
        &[installed],
        Some(project),
        &crate::test_support::first_party(THEIRS),
    )
}

/// A context reaching [`THEIRS`] holding its key where `keyed`, over a stack written to
/// `project`, answering every call over `http`.
fn reaching_theirs(
    project: &Path,
    keyed: bool,
    http: std::sync::Arc<lemonfiber_fixtures::http::Fake>,
) -> crate::app::Ctx {
    crate::test_support::contracted_context(project, THEIRS, keyed)
        .settings(crate::config::Settings {
            env_file: Some(project.join(".env")),
            stack_dir: Some(project.to_path_buf()),
            ..crate::config::Settings::default()
        })
        .build()
        .with_http(http)
}

/// A decline service that speaks its contract is asked over it.
#[tokio::test]
async fn a_decline_service_speaking_its_contract_is_asked_over_it() {
    use lemonfiber_fixtures::http::{Answer, Fake};
    let project = lemonfiber_fixtures::scratch::Scratch::new("decline-asked-over");
    let http = Fake::always(Answer::reply(200, "null"));
    let ctx = reaching_theirs(&project, true, http.clone());

    let asked = super::asked(&ctx, &filled_by_theirs(&project, true)).await;
    let held = match asked {
        Some(decline) => decline.held().await.ok(),
        None => None,
    };

    assert_eq!(held, Some(None));
    assert_eq!(
        http.request().map(|request| request.url),
        Some(format!(
            "http://127.0.0.1:{}/lemonfiber/invite.decline/v1/held",
            crate::test_support::CONTRACTED_PORT
        ))
    );
}

/// A decline service that speaks its contract and cannot be reached over it is not
/// asked at all.
#[tokio::test]
async fn a_decline_service_that_cannot_be_reached_over_its_contract_is_not_asked() {
    use lemonfiber_fixtures::http::{Answer, Fake};
    let project = lemonfiber_fixtures::scratch::Scratch::new("decline-asked-unanswered");
    let http = Fake::always(Answer::reply(200, "null"));
    let ctx = reaching_theirs(&project, false, http.clone());

    assert!(
        super::asked(&ctx, &filled_by_theirs(&project, true))
            .await
            .is_none()
    );
    assert!(http.request().is_none());
}

/// A plugin filling the decline service that speaks no contract is asked nothing, a
/// first-party one standing in for the stack's own included.
#[tokio::test]
async fn a_plugin_speaking_no_contract_is_not_asked_even_standing_in() {
    use lemonfiber_fixtures::http::{Answer, Fake};
    let project = lemonfiber_fixtures::scratch::Scratch::new("decline-asked-unspoken");
    let ctx = reaching_theirs(&project, true, Fake::always(Answer::reply(200, "null")));
    let unspoken = filled_by_theirs(&project, false);
    let mut standing = crate::test_support::a_placed(
        THEIRS,
        &[super::decline::CAPABILITY],
        Some(crate::test_support::CONTRACTED_PORT),
    );
    standing.replaces = Some(THEIRS.to_owned());
    let mut theirs = crate::test_support::an_installed(THEIRS, vec![standing]);
    theirs.manifest = crate::test_support::CONTRACTED_MANIFEST.to_owned();
    theirs.tree = crate::test_support::A_TREE.to_owned();
    let stood_in = crate::test_support::stack_fillers(
        Vec::new(),
        &[theirs],
        Some(&project),
        &crate::test_support::first_party(THEIRS),
    );

    assert!(
        stood_in
            .service(THEIRS)
            .is_some_and(crate::wiring::Filler::stands_in)
    );
    for fillers in [unspoken, stood_in] {
        assert!(super::asked(&ctx, &fillers).await.is_none());
    }
}

/// Whom a decline service is handed for `ana`'s offer, with the media server answering who is
/// in the household with `household`, and an offer to `bo` recorded in between.
async fn handed_over(tag: &str, household: lemonfiber_fixtures::http::Answer) -> Vec<String> {
    use crate::test_support::media;
    let scratch = lemonfiber_fixtures::scratch::Scratch::named(&format!("handed-over-{tag}"));
    let _ = std::fs::create_dir_all(&scratch);
    let ctx = media::reaching(
        crate::test_support::a_context()
            .settings(crate::config::Settings {
                env_file: Some(scratch.join(".env")),
                ..crate::config::Settings::default()
            })
            .build()
            .with_http(lemonfiber_fixtures::http::Fake::by_path(vec![(
                media::identity("household"),
                household,
            )])),
    );
    let ana: Offers = [("9".to_owned(), offer(Some("ana-token")))]
        .into_iter()
        .collect();
    crate::app::record::keep_beside(&ctx, crate::invitation::RECORD, &ana);
    let Some(server) = crate::app::members::household(&ctx).await else {
        unreachable!("a stack whose media server moved in has a household")
    };
    let both: Offers = ana
        .iter()
        .map(|(id, offer)| (id.clone(), offer.clone()))
        .chain([("11".to_owned(), offer(Some("bo-token")))])
        .collect();
    let record = scratch.join(crate::invitation::RECORD);
    let service = Arc::new(
        Decline::default()
            .meanwhile(move || assert!(crate::app::record::keep(Some(&record), &both).is_ok())),
    );
    let page = Page {
        declining: service.clone(),
        address: String::new(),
        encrypted: false,
        keeps: true,
    };

    let handed = super::handed_over(&ctx, server.as_ref(), &page, &member("9", "ana", false)).await;

    let table = service.invitations();
    assert_eq!(handed.is_some(), table.is_some());
    table
        .into_iter()
        .flat_map(|table| table.invitations)
        .map(|one| one.name)
        .collect()
}

/// An offer recorded while the table is handed over is in the one handed over last.
#[tokio::test]
async fn an_offer_recorded_meanwhile_is_handed_over_too() {
    let household = crate::test_support::media::answered(&[member("11", "bo", false)]);

    let mut handed = handed_over("meanwhile", household).await;
    handed.sort();

    assert_eq!(handed, ["ana", "bo"]);
}

/// With no household to read, the service keeps the table it holds rather than one that
/// names nobody else.
#[tokio::test]
async fn nothing_is_handed_over_where_the_household_cannot_be_read() {
    let handed = handed_over("unread", crate::test_support::media::refusing()).await;

    assert!(handed.is_empty(), "{handed:?}");
}

/// What carrying the offers `each` of ana's came to for a service that `keeps` accounts, the media
/// server answering who is in the household with `household`, and whom the service was handed.
async fn carried(
    tag: &str,
    stage: Stage,
    keeps: bool,
    household: lemonfiber_fixtures::http::Answer,
) -> (Option<bool>, usize) {
    use crate::test_support::media;
    let scratch = lemonfiber_fixtures::scratch::Scratch::named(&format!("carried-over-{tag}"));
    let _ = std::fs::create_dir_all(&scratch);
    let routes = vec![(media::identity("household"), household)];
    let ctx = media::reaching(
        crate::test_support::a_context()
            .settings(crate::config::Settings {
                env_file: Some(scratch.join(".env")),
                ..crate::config::Settings::default()
            })
            .build()
            .with_http(lemonfiber_fixtures::http::Fake::by_path(routes)),
    );
    let ana = Offer {
        stage,
        ..offer(Some("ana-token"))
    };
    let offers = Offers::from_iter([("9".to_owned(), ana)]);
    crate::app::record::keep_beside(&ctx, crate::invitation::RECORD, &offers);
    let service = Decline::default();

    let ending = super::Ending {
        service: &service,
        keeps,
    };
    let manifest = ctx.stack.checked_manifest(ctx.today());
    let fillers = manifest.map(|manifest| crate::app::targets::fillers_here(&ctx, &manifest));
    let Ok(fillers) = fillers else {
        unreachable!("the stack shipped can be read")
    };
    let came_to = super::carried_over(&ctx, &fillers, ending).await;

    let handed = service.invitations().map_or(0, |one| one.invitations.len());
    (came_to, handed)
}

/// The service is handed an offer 0.19.2 left open without anybody being invited, where it can be
/// told to keep the account; that the media server did not say who is in the household is said.
#[tokio::test]
async fn an_offer_left_open_is_carried_over_to_a_service_that_keeps_its_account() {
    use crate::test_support::media;
    let here = || media::answered(&[member("9", "ana", false)]);

    let open = carried("open", Stage::Open, true, here()).await;
    assert_eq!(open, (Some(true), 1));
    let untold = carried("untold", Stage::Open, true, media::refusing()).await;
    assert_eq!(untold, (Some(false), 0));
    let removing = carried("removing", Stage::Open, false, here()).await;
    assert_eq!(removing, (None, 0));
    let ready = carried("ready", Stage::Ready, true, here()).await;
    assert_eq!(ready, (None, 0));
}
