use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::Recording;
use lemonfiber_fixtures::volumed::Volumed;

use super::super::tests::{at, connecting, kept, machine, ours, serving_beside, told, who, ID};
use super::resumed;
use crate::app::fixtures::{keeping, FakeArchive};
use crate::app::targets::connected::{recorded, Account, Connected, Reach};
use crate::app::{record, Connecting, Ctx, Leaving, Owning};
use crate::archive::Fault;
use crate::config::paths::CONNECTED;
use crate::error::codes::connect as codes;
use crate::error::Code;
use crate::model::{ConnectionReport, ConnectionStanding};
use crate::plugin::configuration;
use crate::test_support::adapted::answered;
use crate::test_support::requests::{intake, REQUESTS};
use crate::within::stands;

const THEIRS: &str = "every request and everybody it knows";
const FIRST: &str = "as it was first started";

/// A stack whose request service is set up and holds [`THEIRS`], and what a run of it touches.
struct Used {
    ctx: Ctx,
    http: Arc<Fake>,
    runner: Arc<Recording>,
    vault: Arc<FakeArchive>,
    volumes: Arc<Volumed>,
    at: PathBuf,
    aside: PathBuf,
    part: PathBuf,
}

impl Used {
    /// The stack `name`, its request service `set_up` or not, backed up through `vault`.
    fn new(name: &str, vault: FakeArchive, set_up: bool) -> Self {
        let http = serving_beside(who(ID, true), &[], set_up);
        let runner = crate::test_support::egress::ran();
        let vault = Arc::new(vault);
        let mut ctx = keeping(machine(name, &http, &runner), &vault);
        let volumes = Volumed::none();
        ctx.seams.engine_volumes = Arc::clone(&volumes) as Arc<_>;
        let stack = crate::app::project::directory(&ctx).unwrap_or_default();
        let at = configuration(&stack, REQUESTS.plugin);
        let beside = |ending: &str| {
            let name = format!("{}.before-starting-over{ending}", REQUESTS.plugin);
            configuration(&stack, &name)
        };
        written(&at.join("db/db.sqlite3"), THEIRS);
        written(&at.join("settings.json"), THEIRS);
        let kept = crate::app::plugins::kept::root(&ctx, REQUESTS.plugin).unwrap_or_default();
        let ships = kept
            .join(crate::project::entry::CONFIGURATION_TREE)
            .join(REQUESTS.plugin);
        written(&ships.join("settings.json"), FIRST);
        Self {
            ctx,
            http,
            runner,
            vault,
            volumes,
            at,
            aside: beside(""),
            part: beside(".part"),
        }
    }

    /// What the request service's settings and its database hold.
    fn holds(&self) -> (Option<String>, Option<String>) {
        let read = |path: &str| std::fs::read_to_string(self.at.join(path)).ok();
        (read("settings.json"), read("db/db.sqlite3"))
    }

    /// Whether it holds everything it did before.
    fn whole(&self) -> bool {
        self.holds() == (Some(THEIRS.to_owned()), Some(THEIRS.to_owned())) && self.alone()
    }

    /// Whether it stands as at its first start, with nothing left aside.
    fn emptied(&self) -> bool {
        self.holds() == (Some(FIRST.to_owned()), None) && self.alone()
    }

    /// Whether nothing is left beside it.
    fn alone(&self) -> bool {
        !stands(&self.aside) && !stands(&self.part)
    }

    /// Everything it holds moved to `to`, as a run cut off after it leaves it.
    fn moved(&self, to: &Path) {
        assert!(std::fs::rename(&self.at, to).is_ok());
        assert!(std::fs::create_dir(&self.at).is_ok());
    }

    /// Its database alone moved aside, as a run cut off between two moves leaves it.
    fn halved(&self) {
        assert!(std::fs::create_dir(&self.part).is_ok());
        assert!(std::fs::rename(self.at.join("db"), self.part.join("db")).is_ok());
    }

    async fn offered(&self) -> ConnectionReport {
        told(&self.ctx, &connecting(None))
            .await
            .unwrap_or_else(|why| unreachable!("{why}"))
    }

    /// Answer the offer, agreeing to the start over where `agree`.
    async fn answered(&self, agree: bool) -> Result<ConnectionReport, Code> {
        let offer = self.offered().await.agreement;
        told(&self.ctx, &agreeing(offer.as_deref(), agree)).await
    }

    /// Whether the engine was made to read its directory anew, and nothing else, once.
    fn reread(&self) -> bool {
        matches!(self.volumes.read_again().as_slice(), [(at, image)]
            if *at == self.at && image.contains('@'))
    }

    /// Say in the record that lemonfiber was let in.
    fn let_in(&self) {
        let changed = record::changed::<Option<Connected>>(&self.ctx, CONNECTED, &mut |kept| {
            if let Some(kept) = kept {
                kept.account = Some(Account {
                    name: "lemonfiber-a1b2c3".to_owned(),
                    id: "77".to_owned(),
                });
                kept.reach = Reach::Open;
            }
        });
        assert!(changed.is_ok());
    }

    /// Whether the record still says the request service starts over.
    fn pending(&self) -> bool {
        recorded(&self.ctx)
            .ok()
            .flatten()
            .is_some_and(|one| one.starting_over.is_some())
    }
}

fn written(at: &Path, text: &str) {
    let made = at.parent().map(std::fs::create_dir_all);
    assert!(made.is_some_and(|made| made.is_ok()));
    assert!(std::fs::write(at, text).is_ok());
}

/// [`connecting`], agreeing to the start over where `agree`.
fn agreeing(agreement: Option<&str>, agree: bool) -> Owning {
    match connecting(agreement) {
        Owning::Connect(asked) => Owning::Connect(Connecting {
            agree_start_over: agree,
            ..asked
        }),
        other => other,
    }
}

#[tokio::test(start_paused = true)]
async fn the_offer_names_what_starts_over_and_nothing_where_nothing_does() {
    let used = Used::new("over-offered", FakeArchive::roomy(), true);
    let offered = used.offered().await;
    assert_eq!(offered.standing, ConnectionStanding::Offered);
    assert!(offered.starts_over.is_some_and(|name| !name.is_empty()));
    assert!(used.whole() && used.vault.writes().is_empty());

    let fresh = Used::new("over-fresh", FakeArchive::roomy(), false);
    assert_eq!(fresh.offered().await.starts_over, None);
}

/// Without the agreement of its own, and with it where nothing starts over, nothing is
/// changed, stopped or backed up.
#[tokio::test(start_paused = true)]
async fn it_is_agreed_to_apart_from_the_offer_and_only_where_something_starts_over() {
    for (name, set_up, agree, code) in [
        ("over-unagreed", true, false, codes::START_OVER_UNAGREED),
        ("over-nothing", false, true, codes::NOTHING_STARTS_OVER),
    ] {
        let used = Used::new(name, FakeArchive::roomy(), set_up);
        assert_eq!(used.answered(agree).await.err(), Some(code));
        assert!(!kept(&used.ctx) && used.whole());
        assert!(used.vault.writes().is_empty() && used.runner.seen().is_empty());
    }
    let nothing = Used::new("over-nothing-read", FakeArchive::roomy(), false);
    assert_eq!(
        told(&nothing.ctx, &agreeing(None, true)).await.err(),
        Some(codes::NOTHING_STARTS_OVER)
    );
}

/// The backup is made and unpacked before the record says anything, and the request service
/// keeps everything until lemonfiber is let in.
#[tokio::test(start_paused = true)]
async fn a_yes_backs_it_up_and_empties_nothing_until_lemonfiber_is_let_in() {
    let used = Used::new("over-agreed", FakeArchive::roomy(), true);

    let connected = used.answered(true).await;

    assert_eq!(
        connected.map(|one| one.standing),
        Ok(ConnectionStanding::Waiting)
    );
    assert_eq!(used.vault.writes().len(), 1);
    assert_eq!(used.vault.extractions(), used.vault.writes());
    assert_eq!(
        used.vault.aims(),
        [[format!("services/{}", REQUESTS.plugin)]]
    );
    assert!(used.whole() && used.pending());

    assert!(resumed(&used.ctx).await.is_ok());
    assert!(used.whole() && used.pending());
}

/// Whichever half of the backup fails, the request service and the connection stay as they
/// were.
#[tokio::test(start_paused = true)]
async fn a_backup_that_fails_or_cannot_be_read_changes_nothing() {
    let fault = || Err(Fault::new("the disk said no"));
    for (name, vault) in [
        (
            "over-unwritten",
            FakeArchive {
                write: fault(),
                ..FakeArchive::roomy()
            },
        ),
        (
            "over-unreadable",
            FakeArchive {
                extract: fault(),
                ..FakeArchive::roomy()
            },
        ),
    ] {
        let used = Used::new(name, vault, true);
        assert!(used.answered(true).await.is_err());
        assert!(!kept(&used.ctx) && used.whole());
        assert!(used.runner.ran("up"), "{name}: it is started again");
    }
}

#[tokio::test(start_paused = true)]
async fn one_whose_first_files_were_not_kept_is_not_even_stopped() {
    let used = Used::new("over-unkept", FakeArchive::roomy(), true);
    crate::app::plugins::kept::forgotten(&used.ctx, REQUESTS.plugin);

    assert_eq!(
        used.answered(true).await.err(),
        Some(codes::NOT_STARTED_OVER)
    );
    assert!(!kept(&used.ctx) && used.whole());
    assert!(used.runner.seen().is_empty() && used.vault.writes().is_empty());
}

#[tokio::test(start_paused = true)]
async fn once_let_in_it_stands_as_at_its_first_start_and_only_once() {
    let used = Used::new("over-let-in", FakeArchive::roomy(), true);
    assert!(used.answered(true).await.is_ok());
    used.let_in();

    assert!(resumed(&used.ctx.clone().rehearsing()).await.is_ok());
    assert!(used.whole());

    assert!(resumed(&used.ctx).await.is_ok());
    assert!(used.emptied() && !used.pending());
    assert!(owed(&used.ctx), "it is stopped and owes being set up");
    assert_eq!(
        used.vault.writes().len(),
        2,
        "again just before it is emptied"
    );
    assert_eq!(used.vault.extractions().len(), 2);

    written(&used.at.join("db/db.sqlite3"), "a new request");
    assert!(resumed(&used.ctx).await.is_ok());
    assert_eq!(used.holds().1.as_deref(), Some("a new request"));
}

/// Wherever a run was cut off, the next one ends with the request service as at its first
/// start, never with one half of what it held.
#[tokio::test(start_paused = true)]
async fn a_start_over_cut_off_at_any_step_is_finished_by_the_next_run() {
    type Cut = fn(&Used);
    let cuts: [(&str, Cut); 6] = [
        ("halved", Used::halved),
        ("unnamed", |used| used.moved(&used.part)),
        ("moved", |used| used.moved(&used.aside)),
        ("made-by-the-engine", |used| {
            used.moved(&used.aside);
            written(&used.at.join("settings.json"), "a key of its own");
        }),
        ("laid", |used| {
            used.moved(&used.aside);
            written(&used.at.join("settings.json"), FIRST);
        }),
        ("emptied", |used| {
            used.moved(&used.aside);
            written(&used.at.join("settings.json"), FIRST);
            let over = recorded(&used.ctx)
                .ok()
                .flatten()
                .and_then(|one| one.starting_over);
            let over = over.map(|over| super::StartingOver {
                emptied: true,
                ..over
            });
            assert!(super::noted(&used.ctx, over.as_ref()).is_ok());
        }),
    ];
    for (name, cut) in cuts {
        let used = Used::new(&format!("over-cut-{name}"), FakeArchive::roomy(), true);
        assert!(used.answered(true).await.is_ok());
        used.let_in();
        cut(&used);

        assert!(resumed(&used.ctx).await.is_ok(), "{name}");

        assert!(used.emptied() && !used.pending(), "{name}");
    }
}

/// Where its first files cannot be laid, everything it held is put back and it is tried again.
#[tokio::test(start_paused = true)]
async fn one_that_cannot_start_over_is_put_back_whole() {
    let used = Used::new("over-put-back", FakeArchive::roomy(), true);
    assert!(used.answered(true).await.is_ok());
    used.let_in();
    used.moved(&used.aside);
    written(&used.at.join("settings.json"), FIRST);
    crate::app::plugins::kept::forgotten(&used.ctx, REQUESTS.plugin);

    assert_eq!(
        resumed(&used.ctx).await.err().map(|why| why.code),
        Some(codes::NOT_STARTED_OVER)
    );
    assert!(used.whole() && used.pending() && !owed(&used.ctx));
}

/// Whether a request service here is written down as emptied and not set up.
fn owed(ctx: &Ctx) -> bool {
    matches!(super::super::unset(ctx), Ok(Some(_)))
}

/// Whether anything was started in what `used` ran after the first `from` commands.
fn started(used: &Used, from: usize) -> bool {
    let ran = used.runner.seen().split_off(from);
    ran.iter().any(|line| line.iter().any(|word| word == "up"))
}

/// An engine that would not read the directory anew leaves the service stopped, and the next
/// time it is to be set up starts it.
#[tokio::test(start_paused = true)]
async fn it_is_not_started_on_a_directory_the_engine_did_not_read_anew() {
    let mut used = Used::new("over-unread", FakeArchive::roomy(), true);
    assert!(used.answered(true).await.is_ok());
    used.let_in();
    assert!(resumed(&used.ctx).await.is_ok());
    let (volumes, starts) = (Arc::clone(&used.volumes), used.runner.seen().len());
    used.ctx.seams.engine_volumes = Volumed::silent() as Arc<_>;

    assert!(super::super::opened(&used.ctx).await.is_some());
    assert!(!started(&used, starts) && owed(&used.ctx));

    used.ctx.seams.engine_volumes = volumes as Arc<_>;
    assert_eq!(super::super::opened(&used.ctx).await, None);
    assert!(started(&used, starts) && used.reread());
}

/// Emptied, it stays stopped until it is about to be set up, is stopped again where that did not
/// set it up, and owes nothing once it did.
#[tokio::test(start_paused = true)]
async fn an_emptied_request_service_is_never_left_running_without_an_owner() {
    let used = Used::new("over-unset", FakeArchive::roomy(), true);
    assert!(used.answered(true).await.is_ok());
    used.let_in();
    let before = used.runner.seen().len();

    assert!(resumed(&used.ctx).await.is_ok());
    assert!(!started(&used, before) && owed(&used.ctx));

    used.http
        .from_now(intake("initialized"), vec![answered(&false)]);
    assert_eq!(super::super::opened(&used.ctx).await, None);
    let opened = used.runner.seen().len();
    let said = super::super::closed(&used.ctx).await;
    assert!(said.is_some_and(|one| matches!(one.state, crate::seed::State::Failed { .. })));
    let after = used.runner.seen().split_off(opened);
    assert!(after
        .iter()
        .any(|line| line.iter().any(|word| word == "stop")));
    assert!(owed(&used.ctx));

    used.http
        .from_now(intake("initialized"), vec![answered(&true)]);
    assert_eq!(super::super::opened(&used.ctx).await, None);
    assert_eq!(super::super::closed(&used.ctx).await, None);
    assert!(!owed(&used.ctx));
}

/// One that is emptied and stopped knows nobody, so it neither starts over again nor keeps a
/// server from being connected or left.
#[tokio::test(start_paused = true)]
async fn one_that_owes_being_set_up_knows_nobody() {
    let used = Used::new("over-knows-nobody", FakeArchive::roomy(), true);
    assert!(used.answered(true).await.is_ok());
    used.let_in();
    assert!(resumed(&used.ctx).await.is_ok() && owed(&used.ctx));
    used.http
        .from_now(intake("initialized"), vec![Answer::unreached("stopped")]);

    let over = super::used(&used.ctx, crate::connecting::refusing::requests_in_use).await;

    assert_eq!(over.map_err(|why| why.code), Ok(None));
}

/// A request service whose plugin is gone owes nothing, so it holds nothing up.
#[tokio::test(start_paused = true)]
async fn one_that_is_not_installed_any_more_does_not_start_over() {
    let used = Used::new("over-gone", FakeArchive::roomy(), true);
    assert!(used.answered(true).await.is_ok());
    used.let_in();
    let register = crate::app::plugins::read(&used.ctx);
    let mut register = register.unwrap_or_else(|why| unreachable!("{}", why.summary));
    register.forget(REQUESTS.plugin);
    let at = crate::app::plugins::kept_at(&used.ctx);
    assert!(record::keep(at.as_deref(), &register).is_ok());

    assert!(resumed(&used.ctx).await.is_ok());

    assert!(!used.pending() && used.whole() && !owed(&used.ctx));
}

/// Once emptied, what is refused says so and where everything it held is.
#[test]
fn what_is_said_of_an_emptied_one_names_the_backup() {
    let said = crate::connecting::refusing::emptied_not_set_up("Asking", "no room", Some("/b.tar"));
    assert!(said.summary.contains("emptied") && said.meaning.contains("/b.tar"));
    assert!(!said.meaning.contains("keeps what it holds"));
}

/// Leaving the server before it let lemonfiber in keeps every request, also where a start over
/// was cut off, and what was moved aside goes where it did start over.
#[tokio::test(start_paused = true)]
async fn leaving_puts_back_what_was_not_started_over() {
    type Cut = fn(&Used);
    let cuts: [(&str, Cut, bool); 4] = [
        ("over-left", |_| (), false),
        ("over-left-halved", Used::halved, false),
        ("over-left-moved", |used| used.moved(&used.aside), false),
        ("over-left-emptied", |used| used.moved(&used.aside), true),
    ];
    for (name, cut, emptied) in cuts {
        let used = Used::new(name, FakeArchive::roomy(), true);
        assert!(used.answered(true).await.is_ok());
        cut(&used);
        if emptied {
            written(&used.at.join("settings.json"), FIRST);
            let over = recorded(&used.ctx)
                .ok()
                .flatten()
                .and_then(|one| one.starting_over);
            let over = over.map(|over| super::StartingOver {
                emptied: true,
                ..over
            });
            assert!(super::noted(&used.ctx, over.as_ref()).is_ok());
        }
        let leaving = |agreement: Option<String>| {
            Owning::Disconnect(Leaving {
                agreement,
                ..Leaving::default()
            })
        };
        let offer = told(&used.ctx, &leaving(None))
            .await
            .ok()
            .and_then(|one| one.agreement);
        used.http.from_now(at("who"), vec![ours()]);
        assert!(told(&used.ctx, &leaving(offer)).await.is_ok(), "{name}");

        assert!(!kept(&used.ctx), "{name}");
        assert_eq!(used.whole(), !emptied, "{name}");
        assert_eq!(used.emptied(), emptied, "{name}");
        let returned = name == "over-left-halved" || name == "over-left-moved";
        assert_eq!(used.reread(), returned, "{name}");
    }
}

/// What was asked since the yes is in no backup yet, so nothing is emptied where another one
/// cannot be made.
#[tokio::test(start_paused = true)]
async fn nothing_is_emptied_without_a_backup_of_what_it_held_last() {
    let used = Used::new("over-late", FakeArchive::roomy(), true);
    assert!(used.answered(true).await.is_ok());
    used.let_in();
    let failing = Arc::new(FakeArchive {
        write: Err(Fault::new("the disk said no")),
        ..FakeArchive::roomy()
    });
    let ctx = keeping(used.ctx.clone(), &failing);

    assert!(resumed(&ctx).await.is_err());

    assert!(used.whole() && used.pending());
    assert!(resumed(&used.ctx).await.is_ok());
    assert!(used.emptied() && !used.pending());
}

#[tokio::test(start_paused = true)]
async fn a_backup_unpacked_by_a_run_that_was_cut_off_is_taken_away() {
    let mut used = Used::new("over-proof", FakeArchive::roomy(), false);
    let beneath = used.at.with_file_name("lemonfibers-own");
    let paths = crate::config::paths::Paths::rooted(&beneath, &beneath);
    let proof = paths.backups().join(super::PROOF);
    if let Some(archives) = &mut used.ctx.archives {
        archives.paths = paths;
    }
    written(&proof.join("settings.json"), THEIRS);

    assert!(resumed(&used.ctx.clone().rehearsing()).await.is_ok());
    assert!(stands(&proof));
    assert!(resumed(&used.ctx).await.is_ok());
    assert!(!stands(&proof));
}

/// Leave the connected server, answering the offer where `answer`, agreeing to the start over
/// where `agree`.
async fn left(used: &Used, answer: bool, agree: bool) -> Result<ConnectionReport, Code> {
    let leaving = |agreement, agree_start_over| {
        Owning::Disconnect(Leaving {
            agreement,
            agree_start_over,
            ..Leaving::default()
        })
    };
    let offered = told(&used.ctx, &leaving(None, false)).await?;
    if !answer {
        return Ok(offered);
    }
    used.http.from_now(at("who"), vec![who(ID, true), ours()]);
    told(&used.ctx, &leaving(offered.agreement, agree)).await
}

/// A connected server whose people the request service knows, once it has started over for it.
async fn connected(name: &str, vault: FakeArchive) -> Used {
    let used = Used::new(name, vault, true);
    assert!(used.answered(true).await.is_ok());
    used.let_in();
    assert!(super::noted(&used.ctx, None).is_ok());
    used.http.from_now(at("who"), vec![who(ID, true)]);
    used.http
        .from_now(at("leave"), vec![crate::test_support::adapted::taken()]);
    used
}

#[tokio::test(start_paused = true)]
async fn leaving_names_what_starts_over_and_asks_apart_for_it() {
    let used = connected("over-back-offer", FakeArchive::roomy()).await;

    let offered = left(&used, false, false).await;
    assert!(offered.is_ok_and(|one| one.starts_over.is_some()));
    let refused = left(&used, true, false).await.err();

    assert_eq!(refused, Some(codes::START_OVER_UNAGREED));
    assert!(kept(&used.ctx) && used.whole());
    assert_eq!(used.vault.writes().len(), 1, "only the one of connecting");
    assert!(!used.http.asked_for(at("leave")));
}

#[tokio::test(start_paused = true)]
async fn once_the_server_is_left_the_request_service_starts_over() {
    let used = connected("over-back", FakeArchive::roomy()).await;

    let report = left(&used, true, true).await;

    assert_eq!(report.map(|one| one.standing), Ok(ConnectionStanding::None));
    assert!(used.emptied() && !kept(&used.ctx));
    assert_eq!(used.vault.writes().len(), 3);
}

/// Where its backup fails nothing is taken out of the server, and the connection stays.
#[tokio::test(start_paused = true)]
async fn a_server_is_not_left_where_the_backup_fails() {
    let mut used = connected("over-back-unwritten", FakeArchive::roomy()).await;
    let failing = Arc::new(FakeArchive {
        write: Err(Fault::new("the disk said no")),
        ..FakeArchive::roomy()
    });
    used.ctx = keeping(used.ctx.clone(), &failing);

    assert!(left(&used, true, true).await.is_err());

    assert!(kept(&used.ctx) && used.whole() && !used.pending());
    assert!(!used.http.asked_for(at("leave")));
}

/// Cut off while the server lemonfiber runs did not answer yet, the request service keeps
/// everything, and the next run starts it over.
#[tokio::test(start_paused = true)]
async fn a_start_over_on_the_way_back_that_was_cut_off_is_finished() {
    let used = connected("over-back-cut", FakeArchive::roomy()).await;
    let offer = left(&used, false, false).await.ok();
    let agreement = offer.and_then(|one| one.agreement);
    let yes = Owning::Disconnect(Leaving {
        agreement,
        agree_start_over: true,
        ..Leaving::default()
    });

    assert_eq!(
        told(&used.ctx, &yes).await.err(),
        Some(codes::OURS_NOT_BACK)
    );
    assert!(used.whole() && used.pending());

    used.http.from_now(at("who"), vec![ours()]);
    assert!(super::super::leaving::resumed(&used.ctx).await.is_ok());
    assert!(used.emptied() && !kept(&used.ctx));
}
