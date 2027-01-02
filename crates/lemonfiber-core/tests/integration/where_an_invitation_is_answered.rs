//! Where the link of an invitation points: the household's own name over HTTPS where a phone
//! would open it without a warning, and the unencrypted address in the house otherwise.

use std::path::Path;
use std::sync::Arc;

use crate::common::household::recorded_admin;
use lemonfiber_core::app::{Allowance, Command, Inviting, Outcome, Reissuing, dispatch};
use lemonfiber_core::config::Settings;
use lemonfiber_core::error::Problem;
use lemonfiber_core::model::Invitation;
use lemonfiber_core::ports::http::Request;
use lemonfiber_core::ports::service::Member;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_testing::media;

/// The health check of the page's service under the household's own name.
const NAMED: &str = "https://decline.home.local/health";

/// The same at the unencrypted address in the house.
const IN_THE_HOUSE: &str = "http://192.168.1.20:5056/health";

/// Invite ana where the page's service answers its health check as `answering` says, and hand
/// back what was said and everything sent.
async fn inviting(
    tag: &str,
    answering: Vec<(&'static str, Answer)>,
) -> (Result<Invitation, Box<Problem>>, Vec<Request>) {
    let command = Command::Invite(Inviting {
        name: "ana".to_owned(),
        allowance: Allowance::default(),
        confirm: true,
        with_code: false,
    });
    asking(tag, command, &[], answering).await
}

/// Ask for `command` in a house holding `members`, as [`inviting`] does.
async fn asking(
    tag: &str,
    command: Command,
    members: &[Member],
    answering: Vec<(&'static str, Answer)>,
) -> (Result<Invitation, Box<Problem>>, Vec<Request>) {
    let env = recorded_admin(tag);
    let mut routes: Vec<_> = answering
        .into_iter()
        .map(|(at, answer)| (at, vec![answer]))
        .collect();
    routes.extend(media::household(
        members,
        &media::member("9", "ana", false),
        &[],
    ));
    let http = Fake::by_path_in_turn(routes);
    let ctx = media::inviting_in(
        lemonfiber_testing::a_context()
            .engine(Arc::new(media::running_to_invite()))
            .settings(Settings {
                env_file: Some(env.to_path_buf()),
                household_host: Some("192.168.1.20".to_owned()),
                ..Settings::default()
            })
            .build()
            .with_http(http.clone()),
    );
    let said = dispatch(command, &ctx).await;
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(Path::new("/")));
    let said = said.map(|outcome| match outcome {
        Outcome::Invitation(invitation) => invitation,
        other => unreachable!("an invitation answers with one, not {other:?}"),
    });
    (said, http.requests())
}

/// The link `said` carries and whether its page is encrypted.
fn link(said: Result<Invitation, Box<Problem>>) -> (String, Option<bool>) {
    let entry = said.map(|one| one.entry).unwrap_or_default();
    (entry.link.unwrap_or_default(), entry.encrypted)
}

#[tokio::test]
async fn a_name_that_answers_over_https_carries_the_link() {
    let (said, _) = inviting("page-named", vec![(NAMED, Answer::reply(200, "{}"))]).await;

    let (link, encrypted) = link(said);

    assert!(
        link.starts_with("https://decline.home.local/invitation/"),
        "{link}"
    );
    assert_eq!(encrypted, Some(true));
}

/// The ordinary house: the proxy answers the name with a certificate of its own, which the
/// transport refuses because no public root signed it, and the page's own port in the house
/// sends nobody on.
#[tokio::test]
async fn a_house_without_a_public_certificate_gets_a_link_that_opens() {
    let (said, _) = inviting(
        "page-in-the-house",
        vec![
            (NAMED, Answer::Silent),
            (IN_THE_HOUSE, Answer::reply(200, "{}")),
        ],
    )
    .await;

    let (link, encrypted) = link(said);

    assert!(
        link.starts_with("http://192.168.1.20:5056/invitation/"),
        "{link}"
    );
    assert_eq!(encrypted, Some(false));
}

/// A name that answers and does not serve the page is no name to hand out.
#[tokio::test]
async fn a_name_that_serves_something_else_carries_no_link() {
    let (said, _) = inviting("page-elsewhere", vec![(NAMED, Answer::reply(404, ""))]).await;

    assert!(link(said).0.starts_with("http://192.168.1.20:5056/"));
}

/// An address that only sends a browser on opens for nobody, so nobody is invited and why is
/// said.
#[tokio::test]
async fn an_address_that_only_sends_browsers_on_is_not_handed_out() {
    let (said, sent) = inviting("page-sent-on", vec![(IN_THE_HOUSE, Answer::reply(308, ""))]).await;

    let refused = said.err();
    assert_eq!(
        refused.as_ref().map(|problem| problem.code.as_str()),
        Some("INVITE-16")
    );
    assert!(media::asked(&sent, "invite").is_empty());
}

/// A reset is refused over such an address too, before the password they have stops working:
/// what ends it is said, and the media server is told nothing. Where the address opens the page
/// itself the same reset goes through.
#[tokio::test]
async fn a_reset_over_an_address_that_only_sends_browsers_on_changes_nothing() {
    let ana = [media::member("9", "ana", true)];
    for (tag, status, refusal) in [
        ("reset-sent-on", 308, Some("INVITE-16")),
        ("reset-sent-on-for-now", 302, Some("INVITE-16")),
        ("reset-opens", 200, None),
    ] {
        let command = Command::Reissue(Reissuing::at_the_terminal("ana".to_owned()));
        let health = vec![(IN_THE_HOUSE, Answer::reply(status, ""))];

        let (said, sent) = asking(tag, command, &ana, health).await;

        let refused = said.as_ref().err();
        assert_eq!(
            refused.map(|problem| problem.code.as_str()),
            refusal,
            "{tag}"
        );
        assert_eq!(
            refused.is_some_and(
                |problem| problem.summary.contains("http://192.168.1.20:5056")
                    && problem
                        .remedies
                        .iter()
                        .any(|remedy| remedy.action.contains("certificate"))
            ),
            refusal.is_some(),
            "{tag}: {said:?}"
        );
        for operation in ["reset", "suspend", "claimable"] {
            assert!(
                refusal.is_none() || media::asked(&sent, operation).is_empty(),
                "{tag}: {operation} was asked"
            );
        }
        assert_eq!(media::asked(&sent, "reset").is_empty(), refusal.is_some());
    }
}

/// Where the media server does not say that it made the account, one found by that name is left as
/// it is: somebody may have made it by hand. It stays on record as being made, and the operator is
/// told what settles it. Where the household holds none, nothing is left on record.
#[tokio::test]
async fn an_account_found_after_a_making_without_an_answer_is_named_and_never_removed() {
    let nobody: [lemonfiber_core::ports::service::Member; 0] = [];
    let none = || media::answered(&nobody);
    let hers = || media::answered(&[media::member("9", "Ana", false)]);
    for (tag, before, answer, after, named) in [
        ("late-found", none(), Answer::Late, hers(), true),
        ("late-unread", none(), Answer::Late, Answer::Silent, true),
        ("late-unmade", none(), Answer::Late, none(), false),
        ("refused-found", none(), media::refusing(), hers(), true),
        (
            "unread-found",
            Answer::Silent,
            media::refusing(),
            hers(),
            true,
        ),
    ] {
        let env = recorded_admin(tag);
        let mut routes = vec![
            (media::identity("household"), vec![before, after]),
            (media::identity("invite"), vec![answer]),
        ];
        routes.extend(media::household(
            &[],
            &media::member("9", "ana", false),
            &[],
        ));
        let http = Fake::by_path_in_turn(routes);
        let ctx = media::inviting_in(
            lemonfiber_testing::a_context()
                .engine(Arc::new(media::running_to_invite()))
                .settings(Settings {
                    env_file: Some(env.to_path_buf()),
                    household_host: Some("192.168.1.20".to_owned()),
                    ..Settings::default()
                })
                .build()
                .with_http(http.clone()),
        );

        let said = dispatch(
            Command::Invite(Inviting {
                name: "ana".to_owned(),
                allowance: Allowance::default(),
                confirm: true,
                with_code: false,
            }),
            &ctx,
        )
        .await;
        let kept =
            std::fs::read_to_string(env.with_file_name("invitations.json")).unwrap_or_default();
        let _ = std::fs::remove_dir_all(env.parent().unwrap_or(Path::new("/")));

        let told = said.err().is_some_and(|problem| {
            problem
                .remedies
                .iter()
                .any(|remedy| remedy.detail.as_deref() == Some("lemonfiber reissue ana"))
        });
        assert_eq!(told, named, "{tag}");
        assert!(
            media::asked_about(&http.requests(), "withdraw").is_empty(),
            "{tag}"
        );
        let noted = serde_json::from_str::<serde_json::Value>(&kept)
            .is_ok_and(|record| record.pointer("/making/ana").is_some());
        assert_eq!(noted, named, "{tag}: {kept}");
    }
}
