//! How the household list says each account is got in to, over a media server that keeps a
//! password on every account and does not say whether anybody was told it: what is known comes
//! from the decline service, the server's own log and lemonfiber's record, and what none of
//! them knows is said as not known.

use std::path::Path;
use std::sync::Arc;

use crate::common::household::recorded_admin;
use lemonfiber_core::app::{dispatch, Command, Outcome, Whom};
use lemonfiber_core::config::Settings;
use lemonfiber_core::model::{HouseholdReport, MemberEntry, MemberStanding, WayIn};
use lemonfiber_core::ports::service::{ClaimMade, ClaimedAt, Claiming, Claims, CodeUsed, Member};
use lemonfiber_core::stack::Source;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_testing::guards::{with_decline, Decline};
use lemonfiber_testing::media;

/// `hours` from now, in seconds.
fn at(hours: i64) -> u64 {
    let now = jiff::Timestamp::now().as_second();
    u64::try_from(now + hours * 3_600).unwrap_or_default()
}

/// Somebody the server says has a password, as it says of everybody.
fn somebody(id: &str, name: &str) -> Member {
    let mut member = media::member(id, name, true);
    member.tells_password = false;
    member.last_seen = None;
    member
}

/// What one reading of the household answered, sent and left on record.
struct Read {
    report: Option<HouseholdReport>,
    taken: Vec<String>,
    accesses: String,
    offers: String,
}

impl Read {
    fn of(&self, name: &str) -> (Option<MemberStanding>, MemberEntry) {
        let member = self
            .report
            .iter()
            .flat_map(|report| &report.members)
            .find(|member| member.name == name);
        (
            member.map(|member| member.standing),
            member
                .map(|member| member.entry.clone())
                .unwrap_or_default(),
        )
    }

    fn noted(&self) -> String {
        let noted = self.report.as_ref().map(|report| report.noted.join("\n"));
        noted.unwrap_or_default()
    }
}

/// Read `whom` of a household of ana, bo, cy and ed, all offered `ago` hours ago, where the
/// decline service answers `decline`, the server `changed` and `record` is what is on record.
async fn read(
    tag: &str,
    whom: Option<Whom>,
    ago: i64,
    (decline, changed): (Decline, Answer),
    record: Option<&str>,
) -> Read {
    let env = recorded_admin(&format!("got-in-{tag}"));
    let ids = ["1a", "2b", "3c", "4d"];
    let offers: serde_json::Map<String, serde_json::Value> = ids
        .iter()
        .map(|id| {
            let offer = serde_json::json!({"offered": at(-ago), "lapses": at(48 - ago)});
            ((*id).to_owned(), offer)
        })
        .collect();
    let offers = media::on_offer(&serde_json::Value::Object(offers));
    let _ = std::fs::write(env.with_file_name("invitations.json"), offers);
    if let Some(record) = record {
        let _ = std::fs::write(env.with_file_name("accesses.json"), record);
    }
    let stack = lemonfiber_fixtures::scratch::Scratch::named(&format!("got-in-stack-{tag}"));
    lemonfiber_fixtures::stack::manifest_into(&stack);
    let mut owner = media::member("1", "owner", true);
    owner.access.administrator = true;
    let household = [
        owner.clone(),
        somebody("1a", "ana"),
        somebody("2b", "bo"),
        somebody("3c", "cy"),
        somebody("4d", "ed"),
    ];
    let mut routes = vec![(media::identity("passwords_changed"), vec![changed])];
    routes.extend(media::household(&household, &owner, &[]));
    let http = Fake::by_path_in_turn(routes);
    let ctx = media::keyed_in(
        lemonfiber_testing::a_context()
            .over(Source::External(stack.leaked()))
            .engine(Arc::new(media::running()))
            .clock(Arc::new(lemonfiber_adapters::System))
            .settings(Settings {
                env_file: Some(env.to_path_buf()),
                household_host: Some("192.168.1.20".to_owned()),
                ..Settings::default()
            })
            .build()
            .with_http(http.clone()),
    );
    let ctx = with_decline(ctx, &Arc::new(decline));

    let said = dispatch(Command::Household { member: whom }, &ctx).await;

    let kept = |name: &str| std::fs::read_to_string(env.with_file_name(name)).unwrap_or_default();
    let (accesses, offers) = (kept("accesses.json"), kept("invitations.json"));
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(Path::new("/")));
    let sent = http.requests();
    Read {
        report: match said {
            Ok(Outcome::Household(report)) => Some(report),
            _ => None,
        },
        taken: ["withdraw", "suspend"]
            .iter()
            .flat_map(|operation| media::asked_about(&sent, operation))
            .collect(),
        accesses,
        offers,
    }
}

/// Ana chose a password on the page, bo got in with a code, and of cy it is only known that
/// somebody began.
fn claimed() -> Decline {
    let claim = |account: &str, name: &str, finished| ClaimMade {
        token: "t".to_owned(),
        account: account.to_owned(),
        name: name.to_owned(),
        at: at(-1),
        by: ClaimedAt::Page,
        finished,
        not_alone: false,
    };
    let claims = Claims {
        claims: vec![claim("1a", "ana", true), claim("3c", "cy", false)],
        codes: vec![CodeUsed {
            account: "2b".to_owned(),
            at: at(-1),
        }],
    };
    Decline::default().claiming(Claiming::NotOpen, claims)
}

/// Each is said as what is known of it, a claim is written down, and only the offer of whoever
/// chose a password goes off the record.
#[tokio::test]
async fn each_account_is_said_as_what_is_known_of_it() {
    let read = read("known", None, 2, (claimed(), media::changed(&[])), None).await;

    let ways = ["ana", "bo", "cy", "ed"].map(|name| read.of(name).1.way_in);
    let expected = [
        WayIn::Password,
        WayIn::Code,
        WayIn::NotKnown,
        WayIn::Invited,
    ];
    assert_eq!(ways, expected.map(Some));
    assert_eq!(read.of("ana").0, Some(MemberStanding::Active));
    assert_eq!(read.of("ed").0, Some(MemberStanding::Invited));
    assert!(read.accesses.contains("1a") && read.accesses.contains("2b"));
    let still_out = ["2b", "3c", "4d"].iter().all(|id| read.offers.contains(id));
    assert!(still_out && !read.offers.contains("1a"), "{}", read.offers);
    assert!(read.taken.is_empty());
}

/// Past the window only the invitation nobody took up is taken back, on a server that calls
/// every account claimed.
#[tokio::test]
async fn only_what_nobody_took_up_is_taken_back_where_the_server_calls_everybody_claimed() {
    let read = read("lapsed", None, 60, (claimed(), media::changed(&[])), None).await;

    assert_eq!(read.taken, ["4d"]);
    assert_eq!(read.of("ed").0, Some(MemberStanding::Expired));
    assert!(read.noted().contains("cy"), "{}", read.noted());
}

/// Where the server does not say whose password was changed, nothing is taken back and nobody
/// is shown as safe who is not known to be.
#[tokio::test]
async fn a_server_that_does_not_say_takes_nobody_back() {
    let read = read("silent", None, 60, (claimed(), media::refusing()), None).await;

    assert!(read.taken.is_empty(), "{:?}", read.taken);
    assert_eq!(read.of("ana").1.way_in, Some(WayIn::Password));
    for name in ["bo", "cy", "ed"] {
        assert_eq!(read.of(name).1.way_in, Some(WayIn::NotKnown), "{name}");
    }
}

/// A record that cannot be read is not an empty one: nobody's way in is known, nothing is taken
/// back, and the file is left as it was.
#[tokio::test]
async fn a_record_that_cannot_be_read_leaves_everybody_not_known() {
    let answers = (claimed(), media::changed(&[]));
    let read = read("damaged", None, 60, answers, Some("not a record")).await;

    for name in ["owner", "ana", "bo", "cy", "ed"] {
        assert_eq!(read.of(name).1.way_in, Some(WayIn::NotKnown), "{name}");
    }
    assert!(read.taken.is_empty(), "{:?}", read.taken);
    assert_eq!(read.accesses, "not a record");
    assert!(read
        .noted()
        .contains("how anybody here gets in is not known"));
}

/// Somebody reading their own household is told nothing of how the operator sees them get in.
#[tokio::test]
async fn a_member_is_told_nothing_of_their_own_way_in() {
    let answers = (claimed(), media::changed(&[]));
    let own = Some(Whom::Themselves("2b".to_owned()));
    let read = read("member", own, 2, answers, None).await;

    let members = read.report.iter().flat_map(|report| &report.members);
    let entries: Vec<_> = members
        .map(|member| (&member.name, &member.entry))
        .collect();
    assert!(
        matches!(entries.as_slice(), [(name, entry)] if *name == "bo"
            && **entry == MemberEntry::default()),
        "{entries:?}"
    );
}

/// What a new account may watch is read without reading anybody's way in.
#[tokio::test]
async fn the_defaults_of_the_household_name_nobody() {
    let answers = (claimed(), media::changed(&[]));
    let read = read("defaults", Some(Whom::Defaults), 60, answers, None).await;

    let members = read.report.iter().flat_map(|report| &report.members);
    let names: Vec<&str> = members.map(|member| member.name.as_str()).collect();
    assert_eq!(names, [""]);
    assert!(read.taken.is_empty() && read.accesses.is_empty());
}

/// Claims that could not be read are said to be, and nothing is written down of them.
#[tokio::test]
async fn claims_that_are_not_read_are_said_to_be() {
    let refusing = claimed().refusing(&["claims"]);
    let answers = (refusing, media::changed(&[]));
    let read = read("unclaimed", None, 2, answers, None).await;

    assert!(read
        .noted()
        .contains("the service people choose their password at did not say who did"));
    assert!(read.accesses.is_empty(), "{}", read.accesses);
}
