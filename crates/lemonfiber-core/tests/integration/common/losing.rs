//! A household of ana's in which a device of hers is lost, for the tests that reset her.

use std::sync::Arc;
use std::time::Duration;

use lemonfiber_core::app::admitting::{
    Answer as Answered, Arrived, Asked, Calling, Carried, Opened,
};
use lemonfiber_core::app::{dispatch, Allowance, Command, Ctx, Inviting, Outcome, Reissuing};
use lemonfiber_core::config::Settings;
use lemonfiber_core::error::Problem;
use lemonfiber_core::keys::run::Asked as Minting;
use lemonfiber_core::keys::Minter;
use lemonfiber_core::model::Invitation;
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::ports::process::Output;
use lemonfiber_core::ports::service::{Member, Signed};
use lemonfiber_core::stack::Source;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::ports::{stamp, Chance, Stopped, HOUR};
use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::support::{refused, Question, Recording, Reporting};
use lemonfiber_sidecar::TokenHash;
use lemonfiber_testing::adapted::Adapted;
use lemonfiber_testing::requests::{self, REQUESTS};
use lemonfiber_testing::{media, Holds as _};

use super::household::recorded_admin;

/// The request service itself, which its adapter fronts.
const SERVICE: &str = "seerr";

/// Where an adapter says whether what it fronts answers.
const READY: &str = "/lemonfiber/adapter/v1/ready";

/// Every operation of the media server's contracts that changes something: each that answers
/// nothing, and the one that makes an account.
pub fn changing() -> Vec<String> {
    let nothing = serde_json::json!("null");
    lemonfiber_contract::capabilities::all()
        .into_iter()
        .filter(|held| ["identity.source", "media.serve"].contains(&held.name))
        .flat_map(|held| held.operations)
        .filter(|one| one.name == "invite" || one.answered.get("type") == Some(&nothing))
        .map(|one| one.path())
        .collect()
}

/// How a household is made: its tag, what is answered first, and its members.
type Making = fn(&str, Vec<(&'static str, Vec<Answer>)>, &[Member]) -> Home;

/// What lemonfiber's own record can hold under ana's name, and what a lost device then comes to.
struct ByRecord {
    /// What it is called.
    case: &'static str,
    /// The record.
    record: &'static str,
    /// Whether one person alone is on it under that name, whose sessions end.
    ends: bool,
    /// Whether the keys can be revoked.
    revoking: bool,
    /// Said before it is agreed to.
    promised: &'static str,
    /// Said after.
    told: [&'static str; 2],
}

/// Ana and bo on record.
const BOTH: &str = r#"{"accounts":{"9":{"name":"Ana"},"7":{"name":"bo"}}}"#;

/// One person on record, one whose keys cannot be revoked, nobody and two.
const BY_RECORD: [ByRecord; 4] = [
    ByRecord {
        case: "one",
        record: BOTH,
        ends: true,
        revoking: true,
        promised: "somebody renamed since",
        told: [
            "holds under that name is signed out of lemonfiber",
            "Every key made for them is revoked.",
        ],
    },
    ByRecord {
        case: "unrevoked",
        record: BOTH,
        ends: true,
        revoking: false,
        promised: "somebody renamed since",
        told: [
            "holds under that name is signed out of lemonfiber",
            "a program that holds one still gets in",
        ],
    },
    ByRecord {
        case: "nobody",
        record: r#"{"accounts":{"7":{"name":"bo"}}}"#,
        ends: false,
        revoking: true,
        promised: "nobody can be found on record",
        told: ["could not be told", "a key made for them still works"],
    },
    ByRecord {
        case: "two",
        record: r#"{"accounts":{"9":{"name":"ana"},"4":{"name":"Ana"}}}"#,
        ends: false,
        revoking: true,
        promised: "more than one person",
        told: [
            "more than one person",
            "every key made for them still works",
        ],
    },
];

/// Lose a device of ana's in households made as `making` does, the media server not saying who is
/// in them, for each thing lemonfiber's own record can hold under her name.
///
/// Each time the reset is refused with `code` and says what became of the sessions and the keys,
/// what is agreed to is what was promised before, and the media server is asked to change nothing.
/// Once it answers again, with ana renamed, what was ended opens nothing, and bo's stays open.
pub async fn lost_by_record(tag: &str, making: Making, code: &str) {
    for one in &BY_RECORD {
        lost_as(&format!("{tag}-by-record-{}", one.case), making, code, one).await;
    }
}

/// [`lost_by_record`], for `one` of them.
async fn lost_as(tag: &str, making: Making, code: &str, one: &ByRecord) {
    let standing = || (media::identity("standing"), vec![media::answered(&true)]);
    let called = |name: &str| {
        [
            media::member("9", name, true),
            media::member("7", "bo", true),
        ]
    };
    let home = making(tag, vec![standing()], &called("ana"));
    let (key, session) = (home.key("tv", "ana").await, home.session("9", 0).await);
    let (his_key, his) = (home.key("den", "bo").await, home.session("7", 0).await);
    for open in [&key, &session, &his_key, &his] {
        assert!(home.admits(open).await, "{tag}");
    }
    home.recorded(one.record);
    home.granting();
    let watching = one.case != "unrevoked";
    if watching {
        home.tuned();
    }
    if !one.revoking {
        home.keys_unreadable();
    }
    let silence = vec![
        (media::identity("household"), vec![Answer::Silent]),
        (requests::intake("end_sessions"), vec![media::taken()]),
    ];
    let home = home.answered_by(&making(&format!("{tag}-silent"), silence, &called("ana")));

    let would = home.reset(true, false).await.err();
    let last = would.and_then(|why| why.remedies.last().cloned());
    let last = last.map(|remedy| (remedy.action, remedy.detail.unwrap_or_default()));
    let (action, command) = last.unwrap_or_default();
    for promised in [one.promised, "nothing at the media server"] {
        assert!(action.contains(promised), "{tag}: {promised}: {action}");
    }
    assert_eq!(command, "lemonfiber reissue ana --lost --confirm", "{tag}");
    let goes_on = "live television with it may go on until the media server answers";
    assert_eq!(action.contains(goes_on), one.ends && watching, "{action}");
    assert!(home.grants("9") && !home.ended(), "{tag}");

    let refused = home.reset(true, true).await.err();
    let refused = refused.map(|why| (why.code.as_str().to_owned(), why.meaning));
    let (refused, said) = refused.unwrap_or_default();

    assert_eq!(refused, code, "{tag}");
    for told in one.told {
        assert!(said.contains(told), "{tag}: {told}: {said}");
    }
    assert_eq!(said.contains(goes_on), one.ends && watching, "{said}");
    assert!(home.changed().is_empty(), "{tag}: {:?}", home.changed());
    assert!(home.ended(), "{tag}");
    assert_eq!(home.grants("9"), !one.ends, "{tag}");
    assert!(home.grants("7"), "{tag}");
    let back = making(&format!("{tag}-back"), vec![standing()], &called("cy"));
    let home = home.answered_by(&back);
    assert_eq!(home.admits(&session).await, !one.ends, "{tag}");
    assert!(home.admits(&his).await, "{tag}");
    if one.revoking {
        assert_eq!(home.admits(&key).await, !one.ends, "{tag}");
        assert!(home.admits(&his_key).await, "{tag}");
    }
}

/// A household of ana alone, with everything it asks and runs written down.
pub struct Home {
    /// Where its settings are kept.
    pub env: lemonfiber_fixtures::scratch::Scratch,
    /// What it runs in.
    ctx: Ctx,
    /// Everything it asks.
    pub http: Arc<Fake>,
    /// Every command it has the engine run.
    pub runner: Arc<Recording>,
}

impl Home {
    /// The household under `tag`, whose request service stands as `lifecycle`, answering `first`
    /// before what every other operation answers.
    pub fn new(tag: &str, lifecycle: Lifecycle, first: Vec<(&'static str, Vec<Answer>)>) -> Self {
        Self::of(tag, lifecycle, first, &[media::member("9", "ana", true)])
    }

    /// A household of `members` whose request service runs.
    pub fn running(tag: &str, first: Vec<(&'static str, Vec<Answer>)>, members: &[Member]) -> Self {
        Self::of(tag, Lifecycle::Running, first, members)
    }

    /// The same with `members` in place of ana alone.
    pub fn of(
        tag: &str,
        lifecycle: Lifecycle,
        first: Vec<(&'static str, Vec<Answer>)>,
        members: &[Member],
    ) -> Self {
        let env = recorded_admin(tag);
        let stack = super::household::stack_beside(&env);
        let addressed = std::fs::write(stack.join("fence.addresses"), "192.168.65.254\n");
        assert!(addressed.is_ok(), "{addressed:?}");
        let mut routes = first;
        routes.push((READY, vec![media::answered(&true)]));
        routes.extend(media::household(
            members,
            &media::member("9", "ana", true),
            &[],
        ));
        let http = Fake::by_path_in_turn(routes);
        let runner = Arc::new(Recording::answering(Ok(Output {
            status: Some(0),
            stdout: String::new(),
            stderr: String::new(),
        })));
        let service = Reporting::holding(&[SERVICE], lifecycle, Health::Healthy);
        let engine = media::running_to_invite()
            .alongside(REQUESTS.running())
            .alongside(service);
        let ctx = REQUESTS.keyed_in(
            media::inviting_in(
                lemonfiber_testing::a_context()
                    .engine(Arc::new(engine))
                    .runner(runner.clone())
                    .over(Source::External(stack.leaked()))
                    .settings(Settings {
                        env_file: Some(env.to_path_buf()),
                        stack_dir: Some(stack.to_path_buf()),
                        household_host: Some("192.168.1.20".to_owned()),
                        ..Settings::default()
                    })
                    .build()
                    .with_http(http.clone())
                    .with_program(Proving::fencing()),
            )
            .holding(stack),
        );
        Self {
            env,
            ctx,
            http,
            runner,
        }
    }

    /// The same house, everything it asks answered as `other` is from now on.
    pub fn answered_by(mut self, other: &Self) -> Self {
        self.http = other.http.clone();
        self.ctx = self.ctx.with_http(other.http.clone());
        self
    }

    /// Where the media server was asked to change something, in order.
    pub fn changed(&self) -> Vec<String> {
        let changing = changing();
        let asked = self.http.requests().into_iter().map(|request| request.url);
        asked
            .filter(|url| changing.iter().any(|path| url.ends_with(path)))
            .collect()
    }

    /// Have a live stream open for ana.
    pub fn tuned(&self) {
        let open = serde_json::json!([{
            "member": "9",
            "channel": "news",
            "closes_by": "ls1",
            "direct": null,
            "transcoded": null,
            "streams": [],
            "issued": 4_102_444_800_u64,
            "lapses": 4_102_444_800_u64,
        }]);
        let written = std::fs::write(self.env.with_file_name("tuned.json"), open.to_string());
        assert!(written.is_ok(), "{written:?}");
    }

    /// Have ana and bo each hold a grant.
    pub fn granting(&self) {
        let grant = serde_json::json!({ "renewed": "2026-08-01", "signed_in_as": [] });
        let held = serde_json::json!({ "9": grant, "7": grant }).to_string();
        let written = std::fs::write(self.env.with_file_name("grants.json"), held);
        assert!(written.is_ok(), "{written:?}");
    }

    /// Whether `member` still holds a grant.
    pub fn grants(&self, member: &str) -> bool {
        std::fs::read_to_string(self.env.with_file_name("grants.json"))
            .ok()
            .and_then(|held| serde_json::from_str::<serde_json::Value>(&held).ok())
            .is_some_and(|held| held.get(member).is_some())
    }

    /// The same house, `plugin`'s adapter declaring `spoken` in place of what it declares for
    /// that contract.
    pub fn speaking(self, plugin: Adapted, spoken: &str) -> Self {
        let Some(mut installed) = plugin.installed() else {
            unreachable!("the bundle pins {}", plugin.plugin)
        };
        let capability = |contract: &str| contract.split('@').next().map(str::to_owned);
        for placed in &mut installed.services {
            for one in &mut placed.speaks {
                if capability(one) == capability(spoken) {
                    spoken.clone_into(one);
                }
            }
            let speaks = placed.speaks.clone();
            lemonfiber_testing::adapted::restated(placed, speaks);
        }
        plugin.moved_in_as(&self.ctx, installed);
        self
    }

    /// The same house, `plugin` stating nothing of what it offers, whatever it declares.
    pub fn stating_nothing(self, plugin: Adapted) -> Self {
        let Some(mut installed) = plugin.installed() else {
            unreachable!("the bundle pins {}", plugin.plugin)
        };
        for placed in &mut installed.services {
            placed.offers.clear();
        }
        plugin.moved_in_as(&self.ctx, installed);
        self
    }

    /// The same house, `plugin` stating that it does not offer `operation`.
    pub fn withholding(self, plugin: Adapted, operation: &str) -> Self {
        let Some(mut installed) = plugin.installed() else {
            unreachable!("the bundle pins {}", plugin.plugin)
        };
        for placed in &mut installed.services {
            for offered in placed.offers.values_mut() {
                offered.operations.remove(operation);
            }
        }
        plugin.moved_in_as(&self.ctx, installed);
        self
    }

    /// The same house, `plugin`'s adapter asked over no contract of `capability`.
    pub fn never_speaking(self, plugin: Adapted, capability: &str) -> Self {
        let Some(mut installed) = plugin.installed() else {
            unreachable!("the bundle pins {}", plugin.plugin)
        };
        for placed in &mut installed.services {
            placed
                .speaks
                .retain(|one| one.split('@').next() != Some(capability));
        }
        plugin.moved_in_as(&self.ctx, installed);
        self
    }

    /// The same house, `plugin`'s adapter holding no key it can be asked with.
    pub fn unkeyed(mut self, plugin: Adapted) -> Self {
        let removed = plugin.key_at(&self.ctx).map(std::fs::remove_file);
        assert!(removed.is_some_and(|removed| removed.is_ok()));
        self.ctx.seams.confined = lemonfiber_testing::a_context().build().seams.confined;
        self
    }

    /// The same house, its container engine answering nothing.
    pub fn without_an_engine(mut self) -> Self {
        self.ctx.seams.engine = Arc::new(Reporting::absent().refusing(&[Question::List]));
        self
    }

    /// The same house, its container engine carrying out no command.
    pub fn stopping_nothing(mut self) -> Self {
        self.ctx.seams.runner = Arc::new(Recording::answering(Ok(refused("not now"))));
        self
    }

    /// The same house, the stack gone from where it was written.
    pub fn without_a_stack(self) -> Self {
        let removed = self
            .ctx
            .settings
            .stack_dir
            .as_ref()
            .map(std::fs::remove_dir_all);
        assert!(removed.is_some_and(|removed| removed.is_ok()));
        self
    }

    /// The same house, nothing recorded of the account lemonfiber administers its media server
    /// with.
    pub fn unadministered(self) -> Self {
        let written = std::fs::write(&self.env, "");
        assert!(written.is_ok(), "{written:?}");
        self
    }

    /// The same house, `seconds` into the day it stands on otherwise.
    pub fn later(mut self, seconds: u64) -> Self {
        self.ctx.seams.clock = Stopped::into_today(seconds);
        self
    }

    /// The same house on a machine that gives no randomness.
    pub fn without_randomness(mut self) -> Self {
        self.ctx = self.ctx.with_random(Arc::new(Chance::exactly(None)));
        self
    }

    /// Invite ana.
    pub async fn invite(&self) -> Result<Invitation, Box<Problem>> {
        self.inviting(false).await
    }

    /// Invite ana, with a one-time code where `with_code`.
    pub async fn inviting(&self, with_code: bool) -> Result<Invitation, Box<Problem>> {
        let inviting = Inviting {
            name: "ana".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
            with_code,
        };
        let invited = self.run(Command::Invite(inviting)).await;
        invited.map(|outcome| match outcome {
            Outcome::Invitation(invitation) => invitation,
            other => unreachable!("an invitation answers with one, not {other:?}"),
        })
    }

    /// Put `held` in the record of offers, as it is.
    pub fn offers(&self, held: &str) {
        let written = std::fs::write(self.env.with_file_name("invitations.json"), held);
        assert!(written.is_ok(), "{written:?}");
    }

    /// Reset ana, with a device of hers `lost` and agreed to where `confirm`.
    pub async fn reset(&self, lost: bool, confirm: bool) -> Result<Invitation, Box<Problem>> {
        dispatch(
            Command::Reissue(Reissuing {
                lost,
                confirm,
                ..Reissuing::at_the_terminal("ana".to_owned())
            }),
            &self.ctx,
        )
        .await
        .map(|outcome| match outcome {
            Outcome::Invitation(invitation) => invitation,
            other => unreachable!("a member's reset answers with an invitation, not {other:?}"),
        })
    }

    /// The same house, its accounts held at `host`, a service outside the stack.
    pub fn held_at(self, host: &str) -> Self {
        media::held_at(&self.ctx, host);
        self
    }

    /// What `command` comes to here.
    pub async fn run(&self, command: Command) -> Result<Outcome, Box<Problem>> {
        dispatch(command, &self.ctx).await
    }

    /// A session `member` opened here, `later` seconds from now.
    pub async fn session(&self, member: &str, later: u64) -> String {
        let who = Opened::Member(Signed {
            id: member.to_owned(),
            token: format!("session-of-{member}"),
        });
        let now = self.ctx.seams.clock.now() + Duration::from_secs(later);
        let sessions = &self.ctx.admitting.sessions;
        let opened = sessions
            .opened(self.ctx.seams.random.as_ref(), now, who)
            .await;
        opened.map(|one| one.token).unwrap_or_default()
    }

    /// The secret of a key made for `member`, called `name`.
    pub async fn key(&self, name: &str, member: &str) -> String {
        let minting = Minting::Mint {
            name: name.to_owned(),
            scope: format!("member:{member}"),
            purpose: "other".to_owned(),
            by: Minter::Operator,
            claim: false,
            proving: None,
        };
        let minted = self.run(Command::Keys(minting)).await;
        let said = minted.map(|outcome| outcome.envelope().to_json());
        let Ok(Some(said)) = said else {
            unreachable!("a key is made for {member}: {said:?}")
        };
        let secret = said
            .split('"')
            .find(|word| lemonfiber_core::keys::shaped(word));
        secret.unwrap_or_default().to_owned()
    }

    /// Whether the session or key `token` still admits its member here.
    pub async fn admits(&self, token: &str) -> bool {
        let carried = Carried {
            offered: Some(token.to_owned()),
            arrived: Some(Arrived {
                from: std::net::Ipv4Addr::LOCALHOST.into(),
                encrypted: true,
            }),
            woken: false,
        };
        let answered = self.run(Command::Admission(Asked::Caller(carried))).await;
        matches!(
            answered,
            Ok(Outcome::Admitting(Answered::Caller(Calling::Known { .. })))
        )
    }

    /// Ana's lost device ended by another process on this machine, which holds none of the
    /// sessions opened here.
    pub async fn lost_elsewhere(&self) -> Result<Outcome, Box<Problem>> {
        let mut ctx = self.ctx.clone();
        ctx.admitting = Arc::default();
        let lost = Reissuing {
            lost: true,
            confirm: true,
            ..Reissuing::at_the_terminal("ana".to_owned())
        };
        dispatch(Command::Reissue(lost), &ctx).await
    }

    /// The accounts `operation` was asked about so far.
    pub fn asked(&self, operation: &str) -> Vec<String> {
        media::asked_about(&self.http.requests(), operation)
    }

    /// Whether the request service was asked to end every session.
    pub fn ended(&self) -> bool {
        self.http
            .requests()
            .iter()
            .any(|asked| asked.url.contains(requests::intake("end_sessions")))
    }

    /// The devices the media server was asked to sign out.
    pub fn signed_out(&self) -> Vec<String> {
        media::served(&self.http.requests(), "sign_out")
            .iter()
            .filter_map(|asked| asked["device"].as_str().map(str::to_owned))
            .collect()
    }

    /// Leave the keys a file that cannot be read as any.
    pub fn keys_unreadable(&self) {
        let written = std::fs::write(self.env.with_file_name("keys.json"), "not keys");
        assert!(written.is_ok(), "{written:?}");
    }

    /// The same house, the record called `name` read and never written.
    pub fn never_writing(self, name: &str) -> Self {
        let held = self.env.with_file_name(format!("{name}.lock"));
        let made = std::fs::create_dir(held);
        assert!(made.is_ok(), "{made:?}");
        self
    }

    /// Put `held` in the record of accounts.
    pub fn recorded(&self, held: &str) {
        let written = std::fs::write(self.env.with_file_name("accesses.json"), held);
        assert!(written.is_ok(), "{written:?}");
    }

    /// Whether the record of offers names ana's account.
    pub fn offered(&self) -> bool {
        std::fs::read_to_string(self.env.with_file_name("invitations.json"))
            .ok()
            .and_then(|held| serde_json::from_str::<serde_json::Value>(&held).ok())
            .is_some_and(|held| held.pointer("/offers/9").is_some())
    }

    /// Put an offer out for ana's account, made an hour ago.
    pub fn offering(&self) {
        self.offered_hours_ago(1);
    }

    /// The same, made `ago` hours ago and good for two days.
    pub fn offered_hours_ago(&self, ago: i64) {
        let at = |hours: i64| format!("{}Z", stamp(hours * HOUR));
        let offers = serde_json::json!({"9": {
            "offered": at(-ago),
            "lapses": at(48 - ago),
            "claim": TokenHash::of("before").as_str(),
            "sealed": "sealed",
        }});
        let written = std::fs::write(
            self.env.with_file_name("invitations.json"),
            media::on_offer(&offers),
        );
        assert!(written.is_ok(), "{written:?}");
    }
}
