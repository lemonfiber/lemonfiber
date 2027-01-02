//! A household member asking as a member asks: through the web surface this build serves,
//! with a key scoped to them, by way of the Rust SDK.

use std::net::TcpListener;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use lemonfiber_sdk::contract::actions::AskAction;
use lemonfiber_sdk::contract::refusals::{NOT_CHECKED, NOT_WORKING};
use lemonfiber_sdk::contract::{Became, Payload, reads};
use lemonfiber_sdk::{Acted, Address, Client, Credential, Error};

use super::core::{Core, strings_under};

/// How long the web surface may take to listen.
const LISTENING_WITHIN: Duration = Duration::from_secs(60);

/// How often a wait for it looks again.
const LOOKING: Duration = Duration::from_millis(500);

/// What the member's key is minted as being for.
const PURPOSE: &str = "other";

/// How many times an ask the core could not check yet is asked again.
const CHECKED_AGAIN: u32 = 3;

/// How long a member waits before searching and asking once more, as a member does who
/// searches again.
const ASKED_AGAIN_AFTER: Duration = Duration::from_secs(60);

/// How many times a member searches and asks once more while what stands between them and
/// the title is an outside look-up that has not answered: an ask the core could not check
/// yet, or refused because what answers the asks did not answer; a search or an ask that
/// timed out; or a search that came back without the title. Any other refusal is said at
/// once.
const ASKED_AGAIN: u32 = 4;

/// What a failure opens with where its last round still waited on an outside look-up.
const LOOKED_UP_OUTSIDE: &str = "every round ended as it does while a look-up outside this \
    machine goes unanswered. ASKING-9 below is the request service leaving a title's \
    look-up unanswered, which a name server's fault on the runner causes too.\n";

/// What opens the failures before an ask that is answered as asked for already.
const ASKED_BEFORE: &str = "the title stands as on its way already, and the ask before failed. \
    Where nothing is fetched for it, this is why:\n";

/// The refusals an outside look-up that has not answered is said with.
const UNANSWERED: [&str; 2] = [NOT_CHECKED.code, NOT_WORKING.code];

/// Why a search and an ask did not go through, and whether it was an outside look-up that
/// had not answered.
struct Unasked {
    /// What was said, naming the title asked for.
    why: String,
    /// Whether an outside look-up behind it had not answered yet.
    waiting: bool,
}

impl Unasked {
    /// What the SDK said, waiting where it timed out or was refused as one of
    /// [`UNANSWERED`].
    fn said(why: &Error) -> Self {
        let waiting = match why {
            Error::TimedOut(_) => true,
            Error::Refused(refusal) => refusal
                .code
                .as_ref()
                .is_some_and(|code| UNANSWERED.contains(&code.code)),
            _ => false,
        };
        Self {
            why: format!("{why:?}"),
            waiting,
        }
    }
}

/// The web surface, served for as long as this is held.
pub struct Served {
    /// The process serving it.
    child: Child,
    /// The port it listens on, on loopback.
    port: u16,
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Served {
    /// The web surface of `core`, served on a free loopback port, with nothing it prints
    /// on standard output, where it names the run's token, printed.
    ///
    /// # Errors
    ///
    /// Where no port is free, the build cannot be started, or it never listens.
    pub fn by(core: &Core) -> Result<Self, String> {
        let port = TcpListener::bind(("127.0.0.1", 0))
            .and_then(|bound| bound.local_addr())
            .map_err(|why| why.to_string())?
            .port();
        let child = Command::new(env!("CARGO_BIN_EXE_lemonfiber"))
            .args(core.dirs())
            .args(["ui", "--no-browser", "--port", &port.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|why| why.to_string())?;
        let served = Self { child, port };
        let listening = super::waited_every(LISTENING_WITHIN, LOOKING, || {
            std::net::TcpStream::connect(("127.0.0.1", port)).is_ok()
        });
        if listening {
            Ok(served)
        } else {
            Err(format!("the web surface never listened on {port}"))
        }
    }
}

/// `member`'s request for `asked`, sent with a key the operator minted for them alone,
/// searched for and asked once more after [`ASKED_AGAIN_AFTER`], up to [`ASKED_AGAIN`]
/// times, while an outside look-up has not answered. Where a title is answered as on its way
/// already once asking for it failed, that failure is printed: the request it left may never
/// have been sent on. The wait runs on the client's runtime, which so notices the web surface
/// closing the connection it left idle.
///
/// # Errors
///
/// Where the key is not minted, or the web surface takes no request, each named with the
/// title it asked for, whether an outside look-up was waited on to the last, and the causes
/// the core kept for asking not working.
pub fn asked(
    core: &Core,
    served: &Served,
    member: &str,
    asked: &super::Asked,
) -> Result<(), String> {
    let minted = core.run(
        &[
            "key",
            "mint",
            &format!("{member}-asks"),
            "--scope",
            &format!("member:{member}"),
            "--purpose",
            PURPOSE,
        ],
        "",
    );
    let secret = strings_under(&minted.said, "secret")
        .into_iter()
        .next()
        .ok_or_else(|| format!("no key minted:\n{}", minted.printed))?;
    let seasons = asked
        .seasons
        .iter()
        .map(|season| season.parse::<u32>().map_err(|why| why.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let address = Address::new(&format!("http://127.0.0.1:{}", served.port), None)
        .map_err(|why| why.to_string())?;
    let client = Client::new(
        address,
        Credential::new(secret).map_err(|why| why.to_string())?,
    )
    .map_err(|why| why.to_string())?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|why| why.to_string())?;
    let asking = || runtime.block_on(searched_and_acted(&client, member, asked, &seasons));
    let mut said = Vec::new();
    let mut opening = "";
    for round in 0..=ASKED_AGAIN {
        if round > 0 {
            runtime.block_on(async { tokio::time::sleep(ASKED_AGAIN_AFTER).await });
        }
        let unasked = match asking() {
            Ok(acted) => {
                if !said.is_empty() && already(&acted) {
                    println!("{ASKED_BEFORE}{}", said.join("\n"));
                }
                return Ok(());
            }
            Err(unasked) => unasked,
        };
        said.push(unasked.why);
        opening = if unasked.waiting {
            LOOKED_UP_OUTSIDE
        } else {
            ""
        };
        if !unasked.waiting {
            break;
        }
    }
    let kept = std::fs::read_to_string(core.paths().asking_faults()).unwrap_or_default();
    Err(format!(
        "{opening}{}\nwhat asking was kept as not working for: {kept}",
        said.join("\nasked once more: ")
    ))
}

/// `member`'s ask for `asked`, its seasons `seasons`, of the title as they find it now.
///
/// # Errors
///
/// Where the search finds nothing, or the ask is refused, naming the title asked for.
async fn searched_and_acted(
    client: &Client,
    member: &str,
    asked: &super::Asked,
    seasons: &[u32],
) -> Result<Acted, Unasked> {
    let (id, unit, found) = match asked.title {
        super::Title::Catalogued(id) => (id.to_owned(), None, None),
        super::Title::Found { unit, term, named } => {
            let (id, token) = found(client, member, asked.kind, unit, term, named).await?;
            (id, Some(unit.to_owned()), token)
        }
    };
    let ask = AskAction {
        id: Some(id.clone()),
        kind: Some(asked.kind.to_owned()),
        seasons: (!seasons.is_empty()).then(|| seasons.to_vec()),
        unit,
        found,
        ..AskAction::default()
    };
    acted(client, &ask).await.map_err(|unasked| Unasked {
        why: format!("asking for {id}: {}", unasked.why),
        ..unasked
    })
}

/// Ask, and ask again after the wait the core names while it could not yet check the
/// title the search found.
///
/// # Errors
///
/// Where the ask is refused for any other reason, or still unchecked after
/// [`CHECKED_AGAIN`] more.
async fn acted(client: &Client, ask: &AskAction) -> Result<Acted, Unasked> {
    let mut left = CHECKED_AGAIN;
    loop {
        match client.act(ask).await {
            Err(Error::Refused(refusal))
                if left > 0
                    && refusal
                        .code
                        .is_some_and(|code| code.code == NOT_CHECKED.code) =>
            {
                left -= 1;
                tokio::time::sleep(Duration::from_secs(refusal.retry_after.unwrap_or(1))).await;
            }
            answered => {
                return answered
                    .inspect(|acted| println!("asked: {acted:?}"))
                    .map_err(|why| Unasked::said(&why));
            }
        }
    }
}

/// Whether `acted` says that the title was asked for before and is on its way.
fn already(acted: &Acted) -> bool {
    matches!(acted, Acted::Answered(envelope)
        if matches!(&envelope.data, Payload::Asked(report) if report.outcome == Became::OnItsWay))
}

/// The id of the candidate called `named` that `member`'s search for `term`, as a `unit`
/// of `kind`, finds first, with the token that proves the search found it.
///
/// # Errors
///
/// Where the search is refused, or finds nothing by that name.
async fn found(
    client: &Client,
    member: &str,
    kind: &str,
    unit: &str,
    term: &str,
    named: &str,
) -> Result<(String, Option<String>), Unasked> {
    let search = reads::AskableRead {
        member: Some(member.to_owned()),
        term: Some(term.to_owned()),
        kind: Some(kind.to_owned()),
        unit: Some(unit.to_owned()),
        ..reads::AskableRead::default()
    };
    let page = client
        .read(&search)
        .await
        .map_err(|why| Unasked::said(&why))?
        .data;
    page.titles
        .iter()
        .find(|one| one.title.contains(named))
        .map(|one| (one.id.clone(), one.found.clone()))
        .ok_or_else(|| Unasked {
            why: format!("no {named} among what {term} finds: {page:?}"),
            waiting: true,
        })
}

#[test]
fn only_an_outside_look_up_that_has_not_answered_is_waited_on() {
    let refused = |code| {
        Error::from(lemonfiber_sdk::Refusal {
            because: lemonfiber_sdk::RefusedBecause::Failed,
            sentence: String::new(),
            status: 503,
            code,
            problem: None,
            retry_after: None,
        })
    };
    let unchecked = refused(Some(&NOT_CHECKED));
    let unanswered = refused(Some(&NOT_WORKING));
    let pictureless = refused(Some(&lemonfiber_sdk::contract::refusals::NO_PICTURE));
    let uncoded = refused(None);
    let timed_out = Error::TimedOut(Duration::from_secs(30));
    let unreachable = Error::Unreachable(String::new());

    let waited = [
        &unchecked,
        &unanswered,
        &timed_out,
        &pictureless,
        &uncoded,
        &unreachable,
    ]
    .map(|said| Unasked::said(said).waiting);

    assert_eq!(waited, [true, true, true, false, false, false]);
}
