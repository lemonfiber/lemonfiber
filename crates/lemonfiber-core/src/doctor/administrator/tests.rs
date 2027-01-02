use std::path::Path;
use std::sync::Arc;

use lemonfiber_contract::wire::Kind;
use lemonfiber_fixtures::http::{Answer, Fake};

use super::{Administrator, AdministratorCheck, OnRecord};
use crate::app::Ctx;
use crate::app::targets::{MediaServer, last_refused, record_secret};
use crate::config::Settings;
use crate::doctor::{Category, Check, Finding, Verdict};
use crate::repair::{Attempt, Repair};
use crate::test_support::media;

/// What a media server that takes the password answers a sign-in with.
const SIGNED: &str = r#"{"id":"admin","token":"granted"}"#;

/// What one that refuses it does.
const UNSIGNED: &str = "null";

/// A machine whose media server is contracted, holding a password for its administrator,
/// the adapter answering who is in the household with each of `answers` in turn.
struct Machine {
    ctx: Ctx,
    server: MediaServer,
    http: Arc<Fake>,
}

impl Machine {
    /// The machine, its files in a directory of the test's own named for `tag`, its media
    /// server signing the administrator in whenever it is asked.
    fn answering(tag: &str, answers: Vec<Answer>) -> Self {
        Self::signing(tag, answers, vec![Answer::reply(200, SIGNED)])
    }

    /// The same, its media server answering each sign-in with each of `signing` in turn.
    fn signing(tag: &str, answers: Vec<Answer>, signing: Vec<Answer>) -> Self {
        let env = crate::test_support::env_without_password(tag);
        let project = env.parent().unwrap_or(Path::new(".")).join("stack");
        let http = Fake::by_path_in_turn(vec![
            (media::identity("household"), answers),
            (media::identity("whoever"), signing),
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
        assert!(
            record_secret(
                &ctx,
                &server.setting,
                "held",
                crate::app::credentials::OPERATION
            )
            .is_ok()
        );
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
            setting: self.server.setting.clone(),
            on_record,
            asked,
            ctx: self.ctx.clone(),
            earlier: None,
        }
    }

    /// How often its adapter was asked for `operation`, each of which signs in once where its
    /// password is wrong.
    fn asked(&self, operation: &'static str) -> usize {
        let path = media::identity(operation);
        let asked = self.http.requests();
        asked.iter().filter(|one| one.url.contains(path)).count()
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
#[tokio::test(start_paused = true)]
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

/// **A request refused while the media server takes the password is not a refused password**:
/// the household is asked for once more, and what it says then counts.
#[tokio::test(start_paused = true)]
async fn a_session_another_sign_in_ended_is_not_a_refused_password() {
    let ended = |then| vec![media::refused(Kind::Unauthorised), then];
    let answering = Machine::answering("administrator-ended", ended(Answer::reply(200, "[]")));
    let silent = Machine::answering(
        "administrator-ended-silent",
        ended(media::refused(Kind::Unavailable)),
    );

    let proven = answering.found(OnRecord::Nothing).await;
    let unproven = silent.found(OnRecord::Nothing).await;

    assert!(matches!(proven.verdict, Verdict::Pass { .. }), "{proven:?}");
    assert!(!last_refused(&answering.ctx, &answering.server.setting));
    assert!(
        matches!(unproven.verdict, Verdict::Unverified { .. }),
        "{unproven:?}"
    );
}

/// **A wrong password costs one sign-in more than the refused one**, whether lemonfiber holds
/// it or its adapter alone, since a media server locks an account over too many of them.
#[tokio::test(start_paused = true)]
async fn a_wrong_password_is_tried_once_more_and_no_oftener() {
    for (tag, signing, by_itself, by_the_adapter) in [
        ("administrator-both-wrong", UNSIGNED, 1, 1),
        ("administrator-adapter-wrong", SIGNED, 1, 2),
    ] {
        let machine = Machine::signing(
            tag,
            vec![media::refused(Kind::Unauthorised)],
            vec![Answer::reply(200, signing)],
        );

        let fails = machine.found(OnRecord::Nothing).await;

        assert!(names_the_way_back(&machine, &fails), "{fails:?}");
        assert_eq!(machine.asked("whoever"), by_itself, "{tag}");
        assert_eq!(machine.asked("household"), by_the_adapter, "{tag}");
        let sent = machine.http.requests();
        let own = |one: &str| one.contains(crate::config::PROVING_DEVICE);
        assert!(
            sent.iter()
                .filter(|one| one.url.contains(media::identity("whoever")))
                .all(|one| one.body.as_deref().is_some_and(own)),
            "{tag}"
        );
    }
}

/// **A password refused earlier and not presented again is a refused one**, said with that it was
/// not asked again, whether the household or the sign-in itself is answered so, and it is not
/// tried once more.
#[tokio::test]
async fn a_password_refused_earlier_and_not_presented_again_fails_and_says_so() {
    let earlier = || {
        let refusal = r#"{"type":"unauthorised","detail":"x","remembered":true}"#;
        let problem = lemonfiber_contract::wire::PROBLEM;
        Answer::served(Kind::Unauthorised.status(), problem, refusal)
    };
    for (tag, household, sign_ins) in [
        ("administrator-earlier", earlier(), 0),
        (
            "administrator-earlier-signing",
            media::refused(Kind::Unauthorised),
            1,
        ),
    ] {
        let machine = Machine::signing(tag, vec![household], vec![earlier()]);

        let fails = machine.found(OnRecord::Nothing).await;

        assert!(names_the_way_back(&machine, &fails), "{fails:?}");
        assert!(
            matches!(&fails.verdict, Verdict::Fail(problem)
                if problem.detail.as_ref().is_some_and(|said| said.contains("not asked again"))),
            "{fails:?}"
        );
        assert_eq!(machine.asked("whoever"), sign_ins, "{tag}");
        assert_eq!(machine.asked("household"), 1, "{tag}");
    }
}

/// A sign-in the media server does not answer leaves the password unproven, and is not made
/// again.
#[tokio::test]
async fn a_sign_in_left_unanswered_proves_nothing() {
    let machine = Machine::signing(
        "administrator-sign-in-unsaid",
        vec![media::refused(Kind::Unauthorised)],
        vec![media::refused(Kind::Unavailable)],
    );

    let unproven = machine.found(OnRecord::Nothing).await;

    assert!(
        matches!(unproven.verdict, Verdict::Unverified { .. }),
        "{unproven:?}"
    );
    assert_eq!(machine.asked("whoever"), 1);
    assert_eq!(machine.asked("household"), 1);
}

/// **A refusal is kept with the password it is about**, until the server takes that
/// password or another is recorded.
#[tokio::test]
async fn a_refusal_is_kept_until_the_password_is_taken_or_replaced() {
    let machine = Machine::signing(
        "administrator-remembered",
        vec![
            media::refused(Kind::Unauthorised),
            Answer::reply(200, "[]"),
            media::refused(Kind::Unauthorised),
        ],
        [UNSIGNED, SIGNED, UNSIGNED]
            .map(|said| Answer::reply(200, said))
            .to_vec(),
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
#[tokio::test(start_paused = true)]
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
