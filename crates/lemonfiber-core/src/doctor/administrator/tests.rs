use std::path::Path;
use std::sync::Arc;

use lemonfiber_contract::wire::Kind;
use lemonfiber_fixtures::http::{Answer, Fake};

use super::{Administrator, AdministratorCheck, OnRecord};
use crate::app::targets::{last_refused, record_secret, MediaServer};
use crate::app::Ctx;
use crate::config::Settings;
use crate::doctor::{Category, Check, Finding, Verdict};
use crate::repair::{Attempt, Repair};
use crate::test_support::media;

/// A machine whose media server is contracted, holding a password for its administrator,
/// the adapter answering who is in the household with each of `answers` in turn.
struct Machine {
    ctx: Ctx,
    server: MediaServer,
    http: Arc<Fake>,
}

impl Machine {
    /// The machine, its files in a directory of the test's own named for `tag`.
    fn answering(tag: &str, answers: Vec<Answer>) -> Self {
        let env = crate::test_support::env_without_password(tag);
        let project = env.parent().unwrap_or(Path::new(".")).join("stack");
        let signed = Answer::reply(200, r#"{"id":"admin","token":"granted"}"#);
        let http = Fake::by_path_in_turn(vec![
            (media::identity("household"), answers),
            (media::identity("whoever"), vec![signed]),
        ]);
        let ctx = crate::test_support::contracted_context(
            &project,
            crate::test_support::MEDIA_ADAPTER,
            true,
        )
        .settings(Settings {
            env_file: Some(env.to_path_buf()),
            stack_dir: Some(project.clone()),
            ..Settings::default()
        })
        .holding(env)
        .build()
        .with_http(http.clone());
        let server = crate::test_support::stack()
            .manifest()
            .ok()
            .and_then(|manifest| {
                MediaServer::of(&crate::wiring::Fillers::of(
                    &manifest,
                    &[crate::test_support::a_contracted_media_server(Some(
                        "upstream",
                    ))],
                    &crate::wiring::Chosen::read(Some("identity.source=media-adapter")),
                    Some(&project),
                ))
            });
        let Some(server) = server else {
            unreachable!("the contracted media server fills the identity source");
        };
        assert!(record_secret(
            &ctx,
            &server.setting,
            "held",
            crate::app::credentials::OPERATION
        )
        .is_ok());
        Self { ctx, server, http }
    }

    /// Its administrator, with `on_record` of the password, asked where nothing is.
    async fn administrator(&self, on_record: OnRecord) -> Administrator {
        let asked = match on_record {
            OnRecord::Nothing => self.server.identifying(&self.ctx).await,
            OnRecord::Neither | OnRecord::Refused => None,
        };
        assert_eq!(asked.is_some(), on_record == OnRecord::Nothing);
        Administrator {
            id: "jellyfin".to_owned(),
            name: "Jellyfin".to_owned(),
            account: self.server.administrator().unwrap_or_default().to_owned(),
            setting: self.server.setting.clone(),
            on_record,
            asked,
            ctx: self.ctx.clone(),
            earlier: None,
        }
    }

    /// The one finding over it.
    async fn found(&self, on_record: OnRecord) -> Finding {
        found(self.administrator(on_record).await).await
    }
}

/// The one finding over `administrator`.
async fn found(administrator: Administrator) -> Finding {
    let mut findings = AdministratorCheck::new(Some(administrator)).run().await;
    assert_eq!(findings.len(), 1, "{findings:?}");
    findings.remove(0)
}

/// Whether `finding` fails naming the account, and the command that records a password.
fn names_the_way_back(machine: &Machine, finding: &Finding) -> bool {
    let setting = &machine.server.setting;
    let said = format!("{finding:?}");
    matches!(finding.verdict, Verdict::Fail(_))
        && said.contains(crate::config::MEDIA_SERVER_ADMIN_USER)
        && said.contains(&format!("lemonfiber config set {setting} <password>"))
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
    for on_record in [OnRecord::Neither, OnRecord::Refused] {
        let machine = Machine::answering("administrator-on-record", vec![Answer::reply(200, "[]")]);

        let finding = machine.found(on_record).await;

        assert_eq!(finding.check, "credentials.jellyfin");
        assert!(names_the_way_back(&machine, &finding), "{finding:?}");
        assert_eq!(
            format!("{finding:?}").contains("lemonfiber doctor asks it again"),
            on_record == OnRecord::Refused
        );
        assert!(
            machine.http.requests().is_empty(),
            "{:?}",
            machine.http.requests()
        );
    }
}

/// A media server that refuses the password held fails the same way, one that takes it
/// passes, and one that does not say leaves it unproven.
#[tokio::test]
async fn the_password_held_is_proven_by_asking_as_the_administrator() {
    let refusing = Machine::answering(
        "administrator-refusing",
        vec![media::refused(Kind::Unauthorised)],
    );
    let taking = Machine::answering("administrator-taking", vec![Answer::reply(200, "[]")]);
    let silent = Machine::answering(
        "administrator-silent",
        vec![media::refused(Kind::Unavailable)],
    );

    let refused = refusing.found(OnRecord::Nothing).await;
    let taken = taking.found(OnRecord::Nothing).await;
    let unsaid = silent.found(OnRecord::Nothing).await;
    let mut unreached = silent.administrator(OnRecord::Nothing).await;
    unreached.asked = None;
    let unasked = found(unreached).await;

    assert!(names_the_way_back(&refusing, &refused), "{refused:?}");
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

/// **A refusal is kept with the password it is about**, until the server takes that
/// password or another is recorded.
#[tokio::test]
async fn a_refusal_is_kept_until_the_password_is_taken_or_replaced() {
    let machine = Machine::answering(
        "administrator-remembered",
        vec![
            media::refused(Kind::Unauthorised),
            Answer::reply(200, "[]"),
            media::refused(Kind::Unauthorised),
        ],
    );
    assert!(!last_refused(&machine.ctx, &machine.server.setting));

    let _ = machine.found(OnRecord::Nothing).await;
    assert!(last_refused(&machine.ctx, &machine.server.setting));

    let _ = machine.found(OnRecord::Nothing).await;
    assert!(
        !last_refused(&machine.ctx, &machine.server.setting),
        "the server takes it"
    );

    let _ = machine.found(OnRecord::Nothing).await;
    assert!(last_refused(&machine.ctx, &machine.server.setting));
    let replaced = record_secret(
        &machine.ctx,
        &machine.server.setting,
        "another",
        crate::app::credentials::OPERATION,
    );
    assert!(replaced.is_ok() && !last_refused(&machine.ctx, &machine.server.setting));
}

/// **A refused password is not handed to the server by a page that asks by itself**, over
/// either contract, and is once somebody asks.
#[tokio::test]
async fn a_refused_password_reaches_the_server_only_where_somebody_asks() {
    let machine = Machine::answering(
        "administrator-by-a-page",
        vec![media::refused(Kind::Unauthorised)],
    );
    let page = machine.ctx.clone().by_itself();
    assert!(machine.server.identifying(&page).await.is_some());

    let _ = machine.found(OnRecord::Nothing).await;

    assert!(machine.server.identifying(&page).await.is_none());
    assert!(machine.server.administering(&page).await.is_none());
    assert!(machine.server.identifying(&machine.ctx).await.is_some());
}

/// **Somebody's own server is asked about the account lemonfiber made there**, never about
/// one of the same name as the stack's.
#[tokio::test]
async fn a_connected_server_is_signed_in_to_as_the_account_made_there_alone() {
    let refusing = vec![media::refused(Kind::Unauthorised), Answer::reply(200, "[]")];
    let mut machine = Machine::answering("administrator-connected", refusing);
    machine.server.served.operated = Some(crate::wiring::Operated {
        server: "4815162342".to_owned(),
        account: Some("lemonfiber-a1b2c3".to_owned()),
    });

    let said = format!("{:?}", machine.found(OnRecord::Nothing).await);
    let _ = machine.found(OnRecord::Nothing).await;

    assert!(said.contains("as lemonfiber-a1b2c3"), "{said}");
    let asked = media::asked(&machine.http.requests(), "whoever");
    assert_eq!(asked.len(), 1);
    for body in asked {
        let named = body.get("name").and_then(serde_json::Value::as_str);
        assert_eq!(named, Some("lemonfiber-a1b2c3"));
    }
}

/// A repair that has nothing to go by, and one the server was not seen to finish, say what
/// they leave.
#[tokio::test]
async fn a_repair_that_does_not_come_through_says_what_it_leaves() {
    let machine = Machine::answering("administrator-unmended", vec![Answer::reply(200, "[]")]);
    let repair = Repair {
        check: "credentials.jellyfin".to_owned(),
        does: String::new(),
        effects: Vec::new(),
        reversible: false,
    };

    for (earlier, says) in [
        (None, "no earlier password is kept"),
        (
            Some(machine.server.clone()),
            "did not show that it ended what was signed in",
        ),
    ] {
        let mut administrator = machine.administrator(OnRecord::Nothing).await;
        administrator.earlier = earlier;
        let check = AdministratorCheck::new(Some(administrator));
        let Some(mender) = check.mender() else {
            unreachable!("the check mends");
        };

        let came = mender.mend(&repair).await;

        assert!(
            matches!(&came, Attempt::Stopped { leaving } if leaving.contains(says)),
            "{came:?}"
        );
    }
}
