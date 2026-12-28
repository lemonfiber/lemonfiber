use std::sync::Arc;

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::wire::Kind;
use lemonfiber_fixtures::http::{Answer, Fake};

use super::{Administrator, AdministratorCheck};
use crate::doctor::{Category, Check, Finding, Verdict};
use crate::test_support::media;

/// The setting the administrator's password is recorded under here.
const SETTING: &str = crate::config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY;

/// The media server's administrator, `refused` as the record says, asked through `asked`.
fn administrator(refused: bool, asked: Option<Arc<dyn source::Fills>>) -> Administrator {
    Administrator {
        id: "jellyfin".to_owned(),
        name: "Jellyfin".to_owned(),
        setting: SETTING.to_owned(),
        refused,
        asked,
        earlier: None,
    }
}

/// The media server over its contract, answering who is in the household with `answer`.
async fn answering(answer: Answer) -> (Option<Arc<dyn source::Fills>>, Arc<Fake>) {
    let http = Fake::by_path(vec![(media::identity("household"), answer)]);
    let project = lemonfiber_fixtures::scratch::Scratch::new("administrator-asked");
    let ctx =
        crate::test_support::contracted_context(&project, crate::test_support::MEDIA_ADAPTER, true)
            .build()
            .with_http(http.clone());
    let server = crate::test_support::stack()
        .manifest()
        .ok()
        .and_then(|manifest| {
            crate::app::targets::MediaServer::of(&crate::wiring::Fillers::of(
                &manifest,
                &[crate::test_support::a_contracted_media_server(Some(
                    "upstream",
                ))],
                &crate::wiring::Chosen::read(Some("identity.source=media-adapter")),
                Some(&project),
            ))
        });
    let asked = match server {
        Some(server) => server.identifying(&ctx).await,
        None => None,
    };
    (asked, http)
}

/// The one finding over `administrator`.
async fn found(administrator: Administrator) -> Finding {
    let mut findings = AdministratorCheck::new(Some(administrator)).run().await;
    assert_eq!(findings.len(), 1, "{findings:?}");
    findings.remove(0)
}

/// Whether `finding` fails naming the account, and the command that records a password.
fn names_the_way_back(finding: &Finding) -> bool {
    let said = format!("{finding:?}");
    matches!(finding.verdict, Verdict::Fail(_))
        && said.contains(crate::config::MEDIA_SERVER_ADMIN_USER)
        && said.contains(&format!("lemonfiber config set {SETTING} <password>"))
        && said.contains("lemonfiber seed")
        && said.contains("signs in and watches as before")
}

/// A stack with no administrator's password to hold says nothing of one.
#[tokio::test]
async fn no_administrator_is_no_finding() {
    let check = AdministratorCheck::new(None);

    assert_eq!(check.category(), Category::Credentials);
    assert!(check.run().await.is_empty());
}

/// **A password on record as refused is said with what gives one that works**, and the
/// media server is not asked again over it.
#[tokio::test]
async fn a_password_on_record_as_refused_fails_with_the_way_back() {
    let (asked, http) = answering(Answer::reply(200, "[]")).await;

    let finding = found(administrator(true, asked)).await;

    assert_eq!(finding.check, "credentials.jellyfin");
    assert!(names_the_way_back(&finding), "{finding:?}");
    assert!(
        !http.asked_for(media::identity("household")),
        "{:?}",
        http.requests()
    );
}

/// A media server that refuses the password held fails the same way, one that takes it
/// passes, and one that does not say leaves it unproven.
#[tokio::test]
async fn the_password_held_is_proven_by_asking_as_the_administrator() {
    let (refusing, _) = answering(media::refused(Kind::Unauthorised)).await;
    let (taking, _) = answering(Answer::reply(200, "[]")).await;
    let (silent, _) = answering(media::refused(Kind::Unavailable)).await;
    assert!(refusing.is_some() && taking.is_some() && silent.is_some());

    let refused = found(administrator(false, refusing)).await;
    let taken = found(administrator(false, taking)).await;
    let unsaid = found(administrator(false, silent)).await;
    let unasked = found(administrator(false, None)).await;

    assert!(names_the_way_back(&refused), "{refused:?}");
    assert!(matches!(taken.verdict, Verdict::Pass { .. }), "{taken:?}");
    assert!(
        matches!(unsaid.verdict, Verdict::Unverified { .. }),
        "{unsaid:?}"
    );
    assert!(
        matches!(unasked.verdict, Verdict::Skipped { .. }),
        "{unasked:?}"
    );
}
