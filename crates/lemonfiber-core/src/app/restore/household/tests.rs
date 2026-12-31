use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use lemonfiber_fixtures::handing::Handing;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::{spoke, Recording};

use super::foretelling::NOBODY_TO_ASK;
use super::{chosen, foretold, reading, rehearsed, settled, shut, stands, unkept_of, AGAIN};
use crate::app::fixtures::{keeping_apart, FakeArchive};
use crate::app::plugins::conformance;
use crate::app::restore::{awaiting, run, Consent, Kept, Report};
use crate::app::staying::removals;
use crate::app::{engine, Ctx};
use crate::backup::Scope;
use crate::error::Code;
use crate::instant::Instant;
use crate::model::{
    Choice, Choosing, HouseholdChoice, HouseholdRestored, HouseholdToldBy, KeptOut, KeptOutHow,
};
use crate::ports::service::{Member, Opening, Signed};
use crate::test_support::media;

/// Everybody `then`, when the backup was made, and `now`: Ada administers the media server
/// throughout, Bea and Cas left since, and Dirk joined.
struct Household {
    now: Vec<Member>,
    then: Vec<Member>,
}

impl Household {
    fn new() -> Self {
        let mut ada = media::member("a7f3", "Ada", true);
        ada.access.administrator = true;
        Self {
            now: vec![ada.clone(), media::member("d1d1", "Dirk", true)],
            then: vec![ada, bea(), media::member("c0c0", "Cas", true)],
        }
    }
}

/// Bea, switched on with a password of her own.
fn bea() -> Member {
    media::member("b8e4", "Bea", true)
}

/// A household as the media server answers it.
fn answered(members: &[Member]) -> Answer {
    let mut routes = media::household(members, &bea(), &[]).into_iter();
    let household = routes.find(|(path, _)| *path == media::identity("household"));
    let Some(answer) = household.and_then(|(_, mut answers)| answers.pop()) else {
        unreachable!("the household is one of the things it is asked")
    };
    answer
}

mod again;
mod agreeing;
mod elsewhere;
mod older;
mod own;
mod roles;
mod unstated;

/// The media server signing lemonfiber's own account in, whatever password it is asked with.
fn signing_in() -> (&'static str, Vec<Answer>) {
    let signed = Signed {
        id: "own".to_owned(),
        token: "token".to_owned(),
    };
    let signed = media::answered(&Some(signed));
    (media::identity("whoever"), vec![signed])
}

/// The media server naming nobody else signed in as lemonfiber's own account.
fn signed_in() -> (&'static str, Vec<Answer>) {
    let nobody = media::answered(&Vec::<Signed>::new());
    (media::identity("sessions"), vec![nobody])
}

/// The media server's record of changed passwords, which reaches back and names nobody.
fn unchanged() -> Answer {
    media::answered(&serde_json::json!({ "reaches_back": true, "changed": [] }))
}

/// The minor of `identity.source` that offers trying an account without a password.
const TRIED_FROM: u32 = 2;

/// What a media server answers that says who is in the household with each of `told` in turn, and
/// `changed` of the passwords changed.
fn telling(told: Vec<Answer>, changed: Answer) -> Vec<(&'static str, Vec<Answer>)> {
    let mut routes = media::household(&[], &bea(), &[]);
    routes.retain(|(path, _)| *path != media::identity("household"));
    routes.push((media::identity("household"), told));
    routes.extend([signing_in(), signed_in()]);
    routes.push((media::identity("passwords_changed"), vec![changed]));
    let tried = media::identity("opens_without_password");
    routes.push((tried, vec![media::answered(&Opening::Asks)]));
    routes
}

/// A media server holding `members` that takes every write and remembers it.
fn accepting(members: &[Member]) -> Arc<Fake> {
    let mut routes = media::household(members, &bea(), &[]);
    routes.extend([signing_in(), signed_in()]);
    let tried = media::identity("opens_without_password");
    routes.insert(0, (tried, vec![media::answered(&Opening::Asks)]));
    media::remembering(routes)
}

/// How long each command to the engine takes.
const COMMAND: std::time::Duration = std::time::Duration::from_secs(1);

/// A stopped machine whose media server is a plugin and answers who is in the household with
/// each of `told` in turn, taking every write but where `refuses`, and a backup of its data.
struct Machine {
    ctx: Ctx,
    http: Arc<Fake>,
    runner: Arc<Recording>,
    archive: PathBuf,
}

impl Machine {
    fn answering(name: &str, told: Vec<Answer>, refuses: bool) -> Self {
        Self::recording(name, told, (refuses, unchanged()))
    }

    /// The same, `changed` being what it says of the passwords changed.
    fn recording(name: &str, told: Vec<Answer>, (refuses, changed): (bool, Answer)) -> Self {
        let env_file = crate::test_support::env_at(name, "a-password");
        let mut routes = telling(told, changed);
        if refuses {
            routes.insert(0, ("/suspend", vec![Answer::reply(500, "{}")]));
        }
        let http = media::remembering(routes);
        let stopped = Arc::new(AtomicBool::new(true));
        let (up, down) = (Arc::clone(&stopped), Arc::clone(&stopped));
        let runner = Arc::new(
            Recording::answering(Ok(spoke("")))
                .taking(COMMAND)
                .on("up", move || up.store(false, Ordering::Relaxed))
                .on("stop", move || down.store(true, Ordering::Relaxed)),
        );
        let ctx = crate::test_support::a_context()
            .engine(Arc::new(media::running().stopped_while(&stopped)))
            .trees(Handing::willing())
            .settings(crate::config::Settings {
                env_file: Some(env_file.to_path_buf()),
                stack_dir: Some(env_file.with_file_name("data").join("stack")),
                ..crate::config::Settings::default()
            })
            .holding(env_file)
            .build()
            .with_http(http.clone())
            .with_patience(std::time::Duration::ZERO);
        match media::speaking(TRIED_FROM) {
            Some(installed) => media::MOVED.moved_in_as(&ctx, installed),
            None => unreachable!("the bundle pins it"),
        }
        let hosted = ctx.stack.manifest().ok();
        let hosted = hosted.and_then(|manifest| crate::app::targets::hosted(&ctx, &manifest));
        let setting = hosted.map(|server| server.setting).unwrap_or_default();
        let kept = crate::app::targets::record_secret(&ctx, &setting, "held-then", "test");
        assert!(kept.is_ok(), "{kept:?}");
        let mut vault = FakeArchive::of_service(media::PLUGIN);
        vault.carrying = true;
        let mut ctx = keeping_apart(ctx, &Arc::new(vault));
        ctx.seams.runner = runner.clone();
        crate::test_support::every_part_has_run(&ctx);
        let paths = ctx.archives.as_ref().map(|kept| kept.paths.clone());
        let archive = paths
            .map(|paths| paths.data_dir().join("a-backup"))
            .unwrap_or_default();
        let held = archive.join("services").join(media::PLUGIN);
        assert!(std::fs::create_dir_all(&held).is_ok());
        assert!(std::fs::write(held.join("jellyfin.db"), "accounts").is_ok());
        Self {
            ctx,
            http,
            runner,
            archive,
        }
    }

    /// Put the backup back.
    async fn restored(&self) -> Report {
        let archive = Kept::At(self.archive.clone());
        let done = run(&self.ctx, &archive, false, (&Consent::Standing, None)).await;
        match done.map(|said| said.done) {
            Ok(Some(done)) => done,
            other => unreachable!("the backup is put back: {other:?}"),
        }
    }

    /// What the next start does for the household first.
    async fn next_start(&self) -> Option<HouseholdRestored> {
        let claim = engine::claimed(&self.ctx, "up").await;
        let Ok(claim) = claim else {
            unreachable!("nothing else holds the stack")
        };
        let came = settled(&self.ctx, &claim).await;
        engine::released(claim).await;
        came
    }

    /// Each command that started something, in order.
    fn starts(&self) -> Vec<Vec<String>> {
        let ran = self.runner.seen().into_iter();
        ran.filter(|argv| argv.iter().any(|word| word == "up"))
            .collect()
    }

    /// Whether what holds the accounts was stopped after it was last started.
    fn is_stopped(&self) -> bool {
        let ran = self.runner.seen();
        let last = ran
            .iter()
            .rev()
            .find(|argv| argv.iter().any(|word| word == "up" || word == "stop"));
        last.is_some_and(|argv| argv.iter().any(|word| word == "stop"))
    }

    /// Put the backup back, cut off as the media server is first started on the restored data.
    async fn cut_off(&self) {
        self.cut_off_at(2).await;
    }

    /// Put the backup back, cut off as the media server is started for the `start`th time: the
    /// first on what stands here, the second on the restored data.
    async fn cut_off_at(&self, start: usize) {
        let is_started = async {
            while self.starts().len() < start {
                tokio::time::sleep(COMMAND / 100).await;
            }
        };
        tokio::select! {
            biased;
            () = is_started => {}
            done = self.restored() => unreachable!("it was cut off before {done:?}"),
        }
    }

    /// What choosing `choice` for `name` under `offer` came to, or the code it was refused with.
    async fn choosing(
        &self,
        choice: Choice,
        name: &str,
        offer: Option<&str>,
    ) -> Result<HouseholdChoice, Code> {
        let asked = Choosing {
            choice,
            name: (!name.is_empty()).then(|| name.to_owned()),
            agreement: offer.map(str::to_owned),
        };
        chosen(&self.ctx, &asked).await.map_err(|why| why.code)
    }

    /// Choose `choice` for `name`, read first and then answered.
    async fn chose(&self, choice: Choice, name: &str) -> Result<HouseholdChoice, Code> {
        let read = self.choosing(choice, name, None).await?;
        assert!(!read.done);
        self.choosing(choice, name, Some(&read.offer)).await
    }

    /// Whose account `operation` was asked about.
    fn asked(&self, operation: &str) -> Vec<String> {
        media::asked_about(&self.http.requests(), operation)
    }
}

/// The names in `kept`, with what was done.
fn names(kept: &[KeptOut]) -> Vec<(&str, KeptOutHow)> {
    kept.iter()
        .map(|one| (one.name.as_str(), one.how))
        .collect()
}

/// Bea was removed by lemonfiber and is switched on in the restored data: she is removed again,
/// and Cas, who is gone and nobody knows why, is switched off, before anything but this machine
/// reaches the media server.
#[tokio::test(start_paused = true)]
async fn whoever_left_since_is_kept_out_before_anybody_can_sign_in() {
    let house = Household::new();
    let told = vec![
        answered(&house.now),
        answered(&house.now),
        answered(&house.then),
    ];
    let machine = Machine::answering("restored-left", told, false);
    assert_eq!(removals::leaving(&machine.ctx, &bea()), None);

    let done = machine.restored().await.household;

    assert_eq!(done.household_shut, None);
    assert_eq!(machine.asked("withdraw"), ["b8e4"]);
    assert_eq!(machine.asked("suspend"), ["c0c0"]);
    assert_eq!(
        names(&done.kept_out),
        [
            ("Bea", KeptOutHow::Removed),
            ("Cas", KeptOutHow::SwitchedOff)
        ]
    );
    let again: Vec<Option<&str>> = done
        .kept_out
        .iter()
        .map(|one| one.again.as_deref())
        .collect();
    assert_eq!(again, [None, Some("lemonfiber reissue Cas")]);
    assert_eq!(done.invite_again, ["Dirk"]);
    assert_eq!(done.household_untold, None);
    assert!(!stands(&machine.ctx));
    let starts = machine.starts();
    assert_eq!(starts.len(), 2, "{starts:?}");
    assert!(starts.iter().all(|argv| is_alone(argv)), "{starts:?}");

    let after = reading(&machine.ctx, Some(&house.now));
    let after = after.map(|one| (one.kept_out.len(), one.invite_again));
    assert_eq!(
        after,
        Some((1, vec![])),
        "Dirk is in, and Cas has no account"
    );
}

/// Whether `argv` starts something where only this machine reaches it.
fn is_alone(argv: &[String]) -> bool {
    argv.iter().any(|word| word.ends_with("closed.yml"))
}

/// A restore cut off once its data is in place, with nobody kept out of it yet: the next start,
/// asked for or at a login, keeps them out before it starts anything else.
#[tokio::test(start_paused = true)]
async fn a_restore_cut_off_before_anybody_is_kept_out_is_finished_by_the_next_start() {
    for is_login in [false, true] {
        let house = Household::new();
        let told = vec![
            answered(&house.now),
            answered(&house.now),
            answered(&house.then),
        ];
        let machine = Machine::answering("restored-cut-off", told, false);
        assert_eq!(removals::leaving(&machine.ctx, &bea()), None);

        machine.cut_off().await;

        assert!(stands(&machine.ctx), "whom to keep out is still known");
        assert!(machine.asked("withdraw").is_empty());
        let before = machine.starts().len();
        let forms = ["library".to_owned()];
        let up = crate::stack::compose::Action::Up;
        let _ = if is_login {
            engine::booted(&machine.ctx, &forms, &up).await
        } else {
            engine::lifecycle(&machine.ctx, &forms, &up).await
        };

        let after = machine.starts().split_off(before);
        assert!(
            after.first().is_some_and(|argv| is_alone(argv)),
            "{after:?}"
        );
        assert_eq!(machine.asked("withdraw"), ["b8e4"]);
        assert_eq!(machine.asked("suspend"), ["c0c0"]);
        assert!(!stands(&machine.ctx));
    }
}

/// Nothing is waited for of a restore cut off while the media server says who is in the household:
/// nothing was replaced by then.
#[tokio::test(start_paused = true)]
async fn a_restore_cut_off_before_anything_is_replaced_leaves_nothing_to_wait_for() {
    for (start, waited) in [(1, 0), (2, 1)] {
        let house = Household::new();
        let told = vec![answered(&house.now)];
        let machine = Machine::answering("restored-unwaited", told, false);

        machine.cut_off_at(start).await;

        let standing = awaiting::standing(&machine.ctx).map(|all| all.len());
        assert_eq!(standing.ok(), Some(waited), "cut off at start {start}");
        assert_eq!(stands(&machine.ctx), waited > 0);
    }
}

/// An account that is gone by the time it is switched off is out already, and one the media
/// server keeps is named with why.
#[tokio::test(start_paused = true)]
async fn an_account_that_is_gone_is_out_and_one_that_is_kept_is_named() {
    let house = Household::new();
    let without_cas: Vec<Member> = house.then.iter().take(2).cloned().collect();
    for (left, is_out) in [(without_cas, true), (house.then.clone(), false)] {
        let told = vec![
            answered(&house.now),
            answered(&house.now),
            answered(&house.then),
            answered(&left),
        ];
        let machine = Machine::answering("restored-gone", told, true);
        assert_eq!(removals::leaving(&machine.ctx, &bea()), None);

        let done = machine.restored().await.household;

        assert_eq!(done.household_shut.is_none(), is_out, "{done:?}");
        assert_eq!(stands(&machine.ctx), !is_out);
        let stuck = unkept_of(&machine.ctx);
        assert_eq!(stuck.is_none(), is_out);
        assert!(stuck.is_none_or(|why| why.starts_with("Cas: ")));
    }
}

/// Where somebody cannot be kept out the media server stays stopped and says why, nothing is
/// connected, nobody signs in to lemonfiber on those accounts, and the next start tries again
/// before anything else.
#[tokio::test(start_paused = true)]
async fn a_media_server_somebody_could_not_be_kept_out_of_stays_stopped_until_they_are() {
    let house = Household::new();
    let told = vec![
        answered(&house.now),
        answered(&house.now),
        answered(&house.then),
    ];
    let machine = Machine::answering("restored-held", told.clone(), true);

    let done = machine.restored().await.household;

    let Some(shut_for) = done.household_shut else {
        unreachable!("it stays stopped")
    };
    let named: Vec<&str> = shut_for.stuck.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(named, ["Bea", "Cas"]);
    assert!(shut_for.why.contains("Cas: "), "{}", shut_for.why);
    assert!(shut_for.remedy.contains(AGAIN), "{}", shut_for.remedy);
    assert!(done.kept_out.is_empty());
    assert!(stands(&machine.ctx));
    assert!(rehearsed(&machine.ctx).is_some_and(|one| one.household_shut.is_some()));
    let Ok(manifest) = machine.ctx.stack.manifest() else {
        unreachable!("the carried stack reads")
    };
    let installed = crate::app::plugins::read_or_empty(&machine.ctx);
    let held = shut(&machine.ctx, &manifest, installed.installed());
    assert!(held.contains(&media::PLUGIN.to_owned()), "{held:?}");
    let project = crate::app::project::current(&machine.ctx, &manifest, installed.installed());
    assert!(project.shut.contains(&media::PLUGIN.to_owned()));
    assert!(project.waiting.contains(&media::ADAPTER.to_owned()));
    let owed = super::super::owing::settled(&machine.ctx).await;
    let undone = owed.map(|one| one.undone).unwrap_or_default();
    assert!(
        undone.iter().any(|one| one.contains("not kept out")),
        "{undone:?}"
    );

    let mut again = machine;
    again.http = accepting(&house.then);
    again.ctx = again.ctx.with_http(again.http.clone());

    let came = again.next_start().await.unwrap_or_default();

    assert_eq!(came.household_shut, None);
    assert_eq!(came.kept_out.len(), 2);
    assert_eq!(again.asked("suspend").len(), 2);
    assert!(!stands(&again.ctx));
    assert_eq!(again.next_start().await, None);
}

/// Where the media server of now does not say who is in the household, only whom lemonfiber
/// removed itself stays out, and that is said.
#[tokio::test(start_paused = true)]
async fn without_an_answer_only_whom_lemonfiber_removed_stays_out_and_that_is_said() {
    let house = Household::new();
    let told = vec![Answer::reply(500, "{}"), answered(&house.then)];
    let machine = Machine::answering("restored-silent", told, false);
    assert_eq!(removals::leaving(&machine.ctx, &bea()), None);

    let done = machine.restored().await.household;

    assert_eq!(names(&done.kept_out), [("Bea", KeptOutHow::Removed)]);
    assert!(done.invite_again.is_empty());
    let why = done.household_untold.unwrap_or_default();
    assert!(why.contains("did not answer"), "{why}");
    assert!(why.contains("began after the backup"), "{why}");
}

/// An answer kept against the media server's adapter stops nobody from being kept out: it is asked
/// all the same, says who was in the household, and what was kept against it stays kept.
#[tokio::test(start_paused = true)]
async fn an_answer_kept_against_the_adapter_does_not_leave_the_media_server_stopped() {
    let house = Household::new();
    let told = vec![
        answered(&house.now),
        answered(&house.now),
        answered(&house.then),
    ];
    let machine = Machine::answering("restored-nonconforming", told, false);
    let witness = conformance::witness(&machine.ctx, media::PLUGIN, "identity.source", None);
    witness.nonconforming("household", "it did not read");
    let before = conformance::held(&machine.ctx).unwrap_or_default();

    let done = machine.restored().await.household;

    assert_eq!(done.household_shut, None);
    assert_eq!(done.kept_out.len(), 2);
    assert_eq!(before.len(), 1);
    assert_eq!(conformance::held(&machine.ctx).ok(), Some(before));
}

/// What says whom to keep out and cannot be read is never taken for nobody.
#[tokio::test(start_paused = true)]
async fn a_record_of_whom_to_keep_out_that_cannot_be_read_keeps_it_shut() {
    let machine = Machine::answering("restored-unread", vec![answered(&[])], false);
    let paths = machine.ctx.archives.as_ref().map(|kept| kept.paths.clone());
    let at = paths
        .map(|paths| paths.household_owed())
        .unwrap_or_default();
    assert!(std::fs::write(&at, "{").is_ok());

    assert!(stands(&machine.ctx));
    let Ok(manifest) = machine.ctx.stack.manifest() else {
        unreachable!("the carried stack reads")
    };
    let installed = crate::app::plugins::read_or_empty(&machine.ctx);
    let held = shut(&machine.ctx, &manifest, installed.installed());
    assert!(held.contains(&media::ADAPTER.to_owned()), "{held:?}");
    let came = machine.next_start().await.unwrap_or_default();
    assert!(came.household_shut.is_some());
}

/// How who left will be told is said beforehand, from what stands on this machine.
#[test]
fn how_who_left_will_be_told_is_said_before_the_yes() {
    let machine = Machine::answering("foretold", vec![answered(&[])], false);
    let ctx = &machine.ctx;
    let of = |name: &str| Scope::Service {
        name: name.to_owned(),
    };
    let long_ago = Instant::from_seconds(1);
    let ahead = Instant::from_seconds(9_000_000_000);
    assert_eq!(removals::leaving(ctx, &bea()), None);

    let asked = foretold(ctx, &of(media::PLUGIN), None, long_ago);
    assert!(asked.as_ref().is_some_and(|one| one.untried.is_none()));
    let asked = asked.map(|one| (one.kept_out, one.noted, one.why));
    assert_eq!(
        asked,
        Some((HouseholdToldBy::Asked, vec!["Bea".to_owned()], None))
    );
    assert_eq!(foretold(ctx, &of("sonarr"), None, long_ago), None);

    let installed = crate::app::plugins::read_or_empty(ctx).to_json();
    let then = installed.unwrap_or_default().into_bytes();
    let kept = crate::app::plugins::kept_at(ctx).unwrap_or_default();
    assert!(std::fs::remove_file(kept).is_ok());
    let untold = foretold(ctx, &Scope::WholeStack, Some(&then), long_ago);
    assert_eq!(
        untold.as_ref().map(|one| one.kept_out),
        Some(HouseholdToldBy::Untold)
    );
    let noted = foretold(ctx, &Scope::WholeStack, Some(&then), ahead);
    let noted = noted.map(|one| (one.kept_out, one.noted, one.why));
    assert_eq!(
        noted,
        Some((
            HouseholdToldBy::Noted,
            Vec::new(),
            Some(NOBODY_TO_ASK.to_owned())
        ))
    );
    assert_eq!(foretold(ctx, &Scope::WholeStack, None, long_ago), None);
}
