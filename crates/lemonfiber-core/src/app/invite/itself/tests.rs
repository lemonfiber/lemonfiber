use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_fixtures::http::Fake;

use super::signs_in_itself;
use crate::app::command::Whom;
use crate::app::standing::Unserved;
use crate::app::{dispatch, Command, Ctx, Filling, Linking, Outcome};
use crate::error::codes::invite::SIGNS_IN_ITSELF;
use crate::wiring::FILLS_KEY;

/// The adapter of the bundle that fills `capability` in front of `server`, as a choice.
fn choice(capability: &str, server: &str) -> String {
    crate::test_support::adapted::installed_parts()
        .iter()
        .flat_map(|plugin| &plugin.services)
        .find(|placed| {
            placed.provides.iter().any(|one| one == capability)
                && placed.fronts.as_deref().unwrap_or(&placed.service) == server
        })
        .map(|placed| format!("{capability}={}", placed.service))
        .unwrap_or_default()
}

/// A household with every part of the bundle recorded, watching from `server` and holding
/// its accounts in Jellyfin, with everything it asks over HTTP heard.
fn watching(tag: &str, server: &str) -> (Ctx, std::sync::Arc<Fake>) {
    let http = Fake::silent();
    let scratch = lemonfiber_fixtures::scratch::Scratch::named(&format!("itself-{tag}"));
    let at = scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&at);
    let _ = std::fs::create_dir_all(&at);
    let mut ctx = crate::test_support::a_context()
        .holding(scratch)
        .build()
        .with_http(http.clone());
    let env = at.join(".env");
    let chosen = [
        choice(serve::CAPABILITY, server),
        choice(source::CAPABILITY, "jellyfin"),
    ]
    .join(",");
    ctx.settings.env_file = Some(env.clone());
    ctx.settings.household_host = Some("192.168.1.20".to_owned());
    crate::test_support::adapted::parts_recorded(&ctx);
    assert!(crate::config::store::set(&env, FILLS_KEY, &chosen).is_ok());
    (ctx, http)
}

async fn itself(ctx: &Ctx) -> Option<crate::model::SignsInItself> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    signs_in_itself(ctx, &manifest).await
}

#[tokio::test]
async fn a_server_signing_its_own_household_in_is_named_at_its_own_address() {
    let (ctx, _) = watching("navidrome", "navidrome");
    let itself = itself(&ctx).await;
    assert_eq!(
        itself.as_ref().and_then(|one| one.address.as_deref()),
        Some("http://192.168.1.20:4533")
    );
    assert!(itself.is_some_and(|one| one.said.contains("Whoever has an account in Jellyfin")));

    let (ctx, _) = watching("jellyfin", "jellyfin");
    assert_eq!(self::itself(&ctx).await, None);
}

#[tokio::test]
async fn an_invitation_to_it_is_refused_before_anything_is_asked() {
    let (ctx, http) = watching("refused", "navidrome");
    let refused = crate::app::invite::offer(
        &ctx,
        "ana".to_owned(),
        crate::app::Allowance::default(),
        crate::app::invite::Asked {
            confirm: true,
            with_code: false,
        },
    )
    .await;
    let Err(problem) = refused else {
        unreachable!("{refused:?}");
    };
    assert_eq!(problem.code, SIGNS_IN_ITSELF);
    assert!(problem.meaning.contains("Navidrome itself"), "{problem:?}");
    assert_eq!(
        problem
            .remedies
            .first()
            .and_then(|remedy| remedy.detail.as_deref()),
        Some("http://192.168.1.20:4533")
    );
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

#[test]
fn a_refusal_with_no_address_to_send_them_to_still_says_what_to_do() {
    let refused = crate::app::invite::refusals::signs_in_itself(&crate::model::SignsInItself {
        said: "People sign in there themselves.".to_owned(),
        address: None,
    });
    assert_eq!(refused.meaning, "People sign in there themselves.");
    let ways: Vec<(&str, Option<&str>)> = refused
        .remedies
        .iter()
        .map(|remedy| (remedy.action.as_str(), remedy.detail.as_deref()))
        .collect();
    assert_eq!(
        ways,
        [
            ("Have them make their account in that media server", None),
            (
                "Or choose the media server the invited accounts are in",
                Some("lemonfiber wiring")
            ),
        ]
    );
}

#[tokio::test]
async fn the_operators_reading_says_where_an_account_is_made_and_a_members_does_not() {
    let (ctx, _) = watching("reading", "navidrome");
    for (member, there) in [(None, true), (Some(Whom::Named("ana".to_owned())), false)] {
        let read = dispatch(Command::Household { member }, &ctx).await;
        let Ok(Outcome::Household(report)) = read else {
            unreachable!("{read:?}");
        };
        assert_eq!(report.signs_in_itself.is_some(), there);
    }
}

#[tokio::test]
async fn inviting_is_not_set_up_there_and_is_behind_the_guard() {
    for (server, there) in [("navidrome", true), ("jellyfin", false)] {
        let (ctx, _) = watching(&format!("unready-{server}"), server);
        let unready = crate::app::standing::weighed(&ctx).await.unready;
        assert_eq!(
            unready.iter().any(|one| one.action == Unserved::Invite),
            there,
            "{server}"
        );
        assert!(unready.iter().any(|one| one.action == Unserved::Play));
    }
}

/// Choosing such a server says beforehand what it means, and choosing back says nothing.
#[tokio::test]
async fn choosing_it_says_beforehand_what_it_means_for_inviting() {
    for (watched, now, said) in [
        ("navidrome", "audiobookshelf", true),
        ("navidrome", "jellyfin", false),
    ] {
        let (ctx, _) = watching(&format!("choosing-{now}"), watched);
        let service = choice(serve::CAPABILITY, now);
        let fill = Linking::Fill(Filling {
            capability: serve::CAPABILITY.to_owned(),
            service: service
                .split_once('=')
                .map(|(_, service)| service.to_owned())
                .unwrap_or_default(),
            reason: None,
            agreement: None,
        });
        let read = dispatch(Command::Wiring(fill), &ctx).await;
        let Ok(Outcome::Substitution(report)) = read else {
            unreachable!("{now}: {read:?}");
        };
        assert!(!report.applied);
        assert_eq!(report.signing_in.is_some(), said, "{now}: {report:?}");
    }
}
