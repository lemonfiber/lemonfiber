use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::handing::Handing;
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::hosting::Hosting;
use lemonfiber_fixtures::support::Reporting;

use super::{mended, put_right, switched, Landed, Record, Revoked, Stage};
use crate::app::command::Teardown;
use crate::app::fixtures::{keeping_apart, FakeArchive, CURRENT};
use crate::app::plugins::conformance::{fills, witness};
use crate::app::{Command, Ctx};
use crate::backup::SCHEMA;
use crate::config::paths::Paths;
#[cfg(unix)]
use crate::error::codes::config::CONFIG_NOT_WRITTEN;
use crate::error::codes::life::RUN_STILL_GOING;
use crate::error::codes::restore::{CLAIM_UNFORGOTTEN, NOT_RESTORED};
use crate::held::switching::{switch, Before, Place, Unswitched};
use crate::ports::docker::{Health, Lifecycle, Writing};
use crate::ports::hosting::{Manager, Standing};
use crate::ports::{Host, Narrator};
use crate::seed::run::owning::Replaced;

/// What the media server's plugin is asked who is in the household as.
const SIGNS_IN: &str = "identity.source";

/// Hold an answer against the version of the media server's plugin that runs before a restore.
fn held_against_the_media_server(ctx: &Ctx) {
    witness(ctx, "jellyfin", SIGNS_IN, None).nonconforming("household", "the newer one");
    assert!(!fills(ctx, "jellyfin", SIGNS_IN));
}

/// `text` in the file at `path`, with each directory above it.
fn write(path: &Path, text: &str) {
    let _ = path.parent().map(std::fs::create_dir_all);
    assert!(std::fs::write(path, text).is_ok(), "{}", path.display());
}

/// What the file at `path` holds.
fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// A machine a restore has staged all of its copy on: of a service that was there, of one that
/// was not and of lemonfiber's configuration, in that order.
struct Machine {
    ctx: Ctx,
    paths: Paths,
    heard: Arc<Heard>,
    places: Vec<Place>,
}

impl Machine {
    fn staged() -> Self {
        let vault = Arc::new(FakeArchive::holding(CURRENT, SCHEMA));
        let heard = Arc::new(Heard::default());
        let ctx = crate::test_support::a_context()
            .trees(Handing::willing())
            .build()
            .with_narrator(Arc::clone(&heard) as Arc<dyn Narrator>);
        let mut ctx = keeping_apart(ctx, &vault);
        let Some(paths) = ctx.archives.as_ref().map(|kept| kept.paths.clone()) else {
            unreachable!("the run keeps its archives somewhere")
        };
        ctx.settings.env_file = Some(paths.env_file());
        ctx.settings.stack_dir = Some(paths.stack());
        let config = paths.config_dir().to_path_buf();
        let service = |name: &str| Place::of(&paths.service_config().join(name), None);
        let (was, new) = (service("sonarr"), service("radarr"));
        write(&was.at().join("db"), "old");
        write(&was.staged().join("db"), "restored");
        write(&new.staged().join("db"), "restored");
        let ours = Place::merged(config.clone());
        write(&config.join(".env"), "old");
        write(&config.join("theirs"), "kept");
        write(&config.join("baseline.json"), "forgotten");
        write(&ours.staged().join(".env"), "restored");
        Self {
            ctx,
            paths,
            heard,
            places: vec![was, new, ours],
        }
    }

    /// The record of its restore at `stage`, written where the next command looks.
    fn recorded(&self, stage: Stage, forgot: &Path) {
        let record = Record {
            stage,
            before: self.places.iter().map(Before::of).collect(),
            forgot: serde_json::from_value::<Replaced>(serde_json::json!({
                "path": forgot,
                "text": "as it was",
            }))
            .ok(),
            is_whole: true,
            revoked: Revoked {
                devices: vec![a_device_key()],
                ..Revoked::default()
            },
            household: None,
        };
        assert!(record.written(&self.paths.restoring()).is_ok());
    }

    /// Where who holds each part is recorded.
    fn baseline(&self) -> PathBuf {
        self.paths.config_dir().join("baseline.json")
    }

    /// Put the first `count` of its copies in place, and be cut off.
    fn cut_off_after(&self, count: usize) {
        let first = self.places.iter().take(count).cloned().collect();
        assert!(switch(first).is_ok());
    }

    /// What the service that was there, the one that was not and the settings hold.
    fn holds(&self) -> [Option<String>; 3] {
        [
            read(&self.paths.service_config().join("sonarr/db")),
            read(&self.paths.service_config().join("radarr/db")),
            read(&self.paths.env_file()),
        ]
    }

    /// Everything a switch named beside or in what it switched that still stands.
    fn left(&self) -> Vec<String> {
        [
            self.paths.service_config(),
            self.paths.config_dir().to_path_buf(),
        ]
        .iter()
        .flat_map(|within| std::fs::read_dir(within).into_iter().flatten().flatten())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| Place::is_ours(name))
        .collect()
    }
}

/// The device key a restore revoked in its copy.
fn a_device_key() -> crate::device_keys::Record {
    crate::device_keys::Record {
        name: "pixel".to_owned(),
        public_key: String::new(),
        fingerprint: "ab".repeat(32),
        backing: crate::device_keys::Backing::Tee,
        app: String::new(),
        registered: crate::instant::Instant::from_seconds(1),
        under: String::new(),
        used: None,
        revoked: None,
        browser: None,
    }
}

/// A command that changes something of the stack.
fn acting() -> Command {
    Command::Up {
        forms: Vec::new(),
        offer: None,
    }
}

fn some(texts: [&str; 3]) -> [Option<String>; 3] {
    texts.map(|text| (!text.is_empty()).then(|| text.to_owned()))
}

/// However many of its renames were made, a restore cut off before the last is put back whole,
/// and the record of who holds each part with it.
#[tokio::test]
async fn a_restore_cut_off_while_it_switches_is_put_back_whole_by_the_next_command() {
    for count in 0..=3 {
        let machine = Machine::staged();
        machine.recorded(Stage::Switching, &machine.baseline());
        machine.cut_off_after(count);

        let settled = mended(&acting(), &machine.ctx).await;

        assert!(settled.is_ok(), "after {count}: {settled:?}");
        assert_eq!(machine.holds(), some(["old", "", "old"]), "after {count}");
        let baseline = read(&machine.baseline());
        assert_eq!(baseline.as_deref(), Some("as it was"), "after {count}");
        assert_eq!(machine.left(), Vec::<String>::new(), "after {count}");
        assert!(!machine.paths.restoring().exists(), "after {count}");
        let said = machine.heard.said().join(" ");
        assert!(said.contains("everything is as it was before it"), "{said}");
    }
}

/// Once every rename was made the restore stands, and only its last steps are left to do. What was
/// held against the plugins of before it is held no more.
#[tokio::test]
async fn a_restore_cut_off_once_it_had_switched_is_finished_by_the_next_command() {
    let machine = Machine::staged();
    held_against_the_media_server(&machine.ctx);
    machine.recorded(Stage::Switched, &machine.baseline());
    machine.cut_off_after(3);

    let settled = mended(&acting(), &machine.ctx).await;

    assert!(settled.is_ok(), "{settled:?}");
    assert_eq!(machine.holds(), some(["restored"; 3]));
    assert_eq!(
        read(&machine.paths.config_dir().join("theirs")).as_deref(),
        Some("kept")
    );
    assert_eq!(machine.left(), Vec::<String>::new());
    assert!(!machine.paths.restoring().exists());
    let said = machine.heard.said().join(" ");
    assert!(said.contains("its last steps are done now"), "{said}");
    assert!(fills(&machine.ctx, "jellyfin", SIGNS_IN));
}

/// What the restore revoked is journaled and told of by the command that finishes it, and not
/// where it was put back, since the key stands then.
#[tokio::test]
async fn the_device_keys_a_cut_off_restore_revoked_are_told_of_only_where_it_stands() {
    for (stage, count) in [(Stage::Switching, 1), (Stage::Switched, 3)] {
        let machine = Machine::staged();
        machine.recorded(stage, &machine.baseline());
        machine.cut_off_after(count);

        assert!(mended(&acting(), &machine.ctx).await.is_ok(), "{stage:?}");

        let told = crate::app::outbox::load(&machine.ctx)
            .history()
            .into_iter()
            .any(|alert| alert.meaning.contains("backup was restored"));
        assert_eq!(told, stage == Stage::Switched, "{stage:?}");
    }
}

/// A command that changes nothing says so and leaves it to one that does.
#[tokio::test]
async fn a_read_says_that_a_restore_was_cut_off_and_settles_nothing() {
    let machine = Machine::staged();
    machine.recorded(Stage::Switching, &machine.baseline());
    machine.cut_off_after(1);

    assert!(mended(&Command::History, &machine.ctx).await.is_ok());

    assert_eq!(machine.holds(), some(["restored", "", "old"]));
    assert!(machine.paths.restoring().exists());
    let said = machine.heard.said().join(" ");
    assert!(said.contains("A restore was cut off"), "{said}");
}

/// A record that cannot be read stops what would start or change something, and never what
/// stops it.
#[tokio::test]
async fn a_record_that_cannot_be_read_refuses_everything_but_stopping() {
    let machine = Machine::staged();
    write(&machine.paths.restoring(), "[[not a record");

    let refused = mended(&acting(), &machine.ctx).await.err();
    let stopping = Command::Down(Teardown {
        forms: Vec::new(),
        wait: crate::app::engine::Waiting::default(),
    });
    let stopped = mended(&stopping, &machine.ctx).await;

    assert_eq!(refused.map(|problem| problem.code), Some(NOT_RESTORED));
    assert!(stopped.is_ok());
    let said = machine.heard.said().join(" ");
    assert!(said.contains("could not be settled"), "{said}");
}

/// What a restore that was cut off left is not touched while a run of a service on its schedule
/// may be writing there, and the next command settles it once that run has ended.
#[tokio::test(start_paused = true)]
async fn a_run_that_does_not_end_leaves_a_cut_off_restore_for_the_next_command() {
    let mut machine = Machine::staged();
    machine.recorded(Stage::Switching, &machine.baseline());
    machine.cut_off_after(1);
    let idle = Arc::clone(&machine.ctx.seams.engine);
    machine.ctx.seams.engine = Arc::new(
        Reporting::holding(&["recyclarr"], Lifecycle::Running, Health::None).running_once(),
    );

    let refused = mended(&acting(), &machine.ctx).await.err();

    assert_eq!(refused.map(|problem| problem.code), Some(RUN_STILL_GOING));
    assert_eq!(machine.holds(), some(["restored", "", "old"]));
    assert!(machine.paths.restoring().exists());

    machine.ctx.seams.engine = idle;
    assert!(mended(&acting(), &machine.ctx).await.is_ok());
    assert_eq!(machine.holds(), some(["old", "", "old"]));
}

#[tokio::test]
async fn a_restore_put_back_whose_claims_could_not_be_is_said_once() {
    let machine = Machine::staged();
    let taken = machine.paths.config_dir().join("taken");
    assert!(std::fs::create_dir(&taken).is_ok());
    machine.recorded(Stage::Switching, &taken);

    let refused = mended(&acting(), &machine.ctx).await.err();

    assert_eq!(refused.map(|problem| problem.code), Some(CLAIM_UNFORGOTTEN));
    assert!(mended(&acting(), &machine.ctx).await.is_ok());
}

/// A restore of one service that was cut off once it had switched is finished without a word of
/// what still runs, since lemonfiber's own settings are as they were.
#[tokio::test]
async fn a_restore_of_one_service_that_had_switched_names_no_command_that_still_runs() {
    let machine = Machine::staged();
    held_against_the_media_server(&machine.ctx);
    machine.recorded(Stage::Switched, &machine.baseline());
    machine.cut_off_after(3);
    let at = machine.paths.restoring();
    let mut record: serde_json::Value =
        serde_json::from_str(&read(&at).unwrap_or_default()).unwrap_or_default();
    if let Some(is_whole) = record.get_mut("is_whole") {
        *is_whole = false.into();
    }
    write(&at, &record.to_string());

    assert!(mended(&acting(), &machine.ctx).await.is_ok());

    assert!(!at.exists());
    assert_eq!(
        machine.heard.said().last().map(String::as_str),
        Some(super::FINISHED)
    );
    assert!(!fills(&machine.ctx, "jellyfin", SIGNS_IN));
}

#[tokio::test]
async fn a_run_that_keeps_no_archives_has_no_restore_to_settle() {
    let ctx = crate::test_support::a_context().build();
    assert!(mended(&acting(), &ctx).await.is_ok());
}

/// What could not be put back stays on record for the next command, and a refusal that
/// replaced nothing takes the record away.
#[test]
fn a_refused_switch_keeps_its_record_only_while_something_is_astray() {
    for is_astray in [true, false] {
        let machine = Machine::staged();
        machine.recorded(Stage::Switching, &machine.baseline());
        let at = machine.paths.restoring();
        let Ok(Some(record)) = Record::read(&at) else {
            unreachable!("the record was just written")
        };
        let lies = PathBuf::from("/s/sonarr.replaced");
        let refused = Unswitched {
            at: PathBuf::from("/s/radarr"),
            why: std::io::Error::other("busy"),
            astray: if is_astray {
                vec![(lies, PathBuf::from("/s/sonarr"))]
            } else {
                Vec::new()
            },
        };

        let refused = record.unplaced(&at, &refused);

        assert_eq!(refused.overwrote, is_astray);
        assert_eq!(at.exists(), is_astray);
        let detail = refused.problem.detail.unwrap_or_default();
        assert!(detail.contains("busy"), "{detail}");
    }
}

/// Without a record nothing is moved, and where the record cannot be written again once
/// everything was, all of it goes back.
#[test]
fn a_restore_whose_record_cannot_be_written_leaves_everything_as_it_was() {
    let machine = Machine::staged();
    let at = machine.paths.restoring();
    assert!(std::fs::create_dir_all(&at).is_ok());
    let places = machine.places.clone();

    let refused = switched(
        &machine.paths,
        places,
        None,
        true,
        (Revoked::default(), None),
    )
    .err();

    assert!(refused.is_some_and(|refused| !refused.overwrote));
    assert_eq!(machine.holds(), some(["old", "", "old"]));
    assert!(std::fs::remove_dir(&at).is_ok());

    let data = Place::new(at.parent().map(Path::to_path_buf).unwrap_or_default());
    write(&data.staged().join("restoring.json/in-the-way"), "");

    let refused = switched(
        &machine.paths,
        vec![data],
        None,
        true,
        (Revoked::default(), None),
    )
    .err();

    assert!(refused.is_some_and(|refused| !refused.overwrote));
    assert_eq!(machine.holds(), some(["old", "", "old"]));
    assert!(!at.exists());
}

/// A refusal over a restore that replaced nothing says first that who holds each part could not
/// be recorded again.
#[test]
fn a_refused_restore_that_cannot_record_who_holds_each_part_again_says_that() {
    let machine = Machine::staged();
    let taken = machine.paths.config_dir().join("taken");
    assert!(std::fs::create_dir(&taken).is_ok());
    machine.recorded(Stage::Switching, &taken);
    let at = machine.paths.restoring();
    let Ok(Some(record)) = Record::read(&at) else {
        unreachable!("the record was just written")
    };
    let full = std::io::Error::other("the disk is full");

    let refused = record.undone(&at, super::not_switched(&at, &full));

    assert_eq!(refused.problem.code, CLAIM_UNFORGOTTEN);
    assert!(!refused.overwrote && !at.exists());
}

/// What a restore replaced and could not let go of is named.
#[tokio::test]
async fn what_a_restore_could_not_let_go_of_is_said_to_stand() {
    let machine = Machine::staged();
    machine.recorded(Stage::Switched, &machine.baseline());
    machine.cut_off_after(3);
    let Some(ours) = machine.places.last() else {
        unreachable!("lemonfiber's configuration is the last")
    };
    write(&ours.staged().join("late"), "");
    let landed = Landed {
        record: machine.paths.restoring(),
        places: machine.places.clone(),
        revoked: Revoked::default(),
    };

    let standing = landed.settled(&machine.ctx, Vec::new()).await;

    assert_eq!(standing, [ours.replaced()]);
    assert!(!machine.paths.restoring().exists());
}

/// Another command may have settled it while this one waited for the stack.
#[tokio::test]
async fn a_restore_another_command_settled_meanwhile_is_left() {
    let machine = Machine::staged();
    let Some(archives) = machine.ctx.archives.as_ref() else {
        unreachable!("the run keeps its archives somewhere")
    };

    assert!(put_right(&machine.ctx, archives).await.is_ok());

    assert_eq!(machine.holds(), some(["old", "", "old"]));
}

/// A record in whose place something else lies, and a directory whose own record does not read,
/// each stop the next command.
#[tokio::test]
async fn a_restore_whose_record_or_place_does_not_read_is_refused() {
    let machine = Machine::staged();
    assert!(std::fs::create_dir_all(machine.paths.restoring()).is_ok());
    let unread = mended(&acting(), &machine.ctx).await.err();
    assert_eq!(unread.map(|problem| problem.code), Some(NOT_RESTORED));

    let machine = Machine::staged();
    machine.recorded(Stage::Switching, &machine.baseline());
    let within = machine.paths.config_dir().join(".switching");
    assert!(std::fs::create_dir(within).is_ok());
    let unread = mended(&acting(), &machine.ctx).await.err();
    assert_eq!(unread.map(|problem| problem.code), Some(NOT_RESTORED));
}

/// A command that went on running through a whole restore still knows what stood before it, and
/// is named with what starts it again.
#[tokio::test]
async fn what_runs_on_after_a_restore_that_was_finished_later_is_named() {
    let machine = Machine::staged();
    machine.recorded(Stage::Switched, &machine.baseline());
    machine.cut_off_after(3);
    let running = Hosting::installed("watch", Standing::Running);
    let manager = Hosting::holding(Manager::Launchd, "watch", running);
    let ctx = machine.ctx.with_hosting(manager as Arc<dyn Host>);

    assert!(mended(&acting(), &ctx).await.is_ok());

    let said = machine.heard.said().join(" ");
    assert!(
        said.contains("watch still runs as it did before it"),
        "{said}"
    );
}

/// Device keys that cannot be written into the copy refuse the restore.
#[cfg(unix)]
#[test]
fn a_copy_that_cannot_take_the_device_keys_is_refused() {
    use std::os::unix::fs::PermissionsExt as _;

    let machine = Machine::staged();
    let today = machine.paths.config_dir().join(crate::device_keys::FILE);
    let kept = crate::device_keys::Kept {
        keys: vec![a_device_key()],
    };
    assert!(crate::settings::kept::written(&today, &kept).is_ok());
    let shut = machine.paths.config_dir().join("shut");
    assert!(std::fs::create_dir(&shut).is_ok());
    let mode = |mode| std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(mode));
    assert!(mode(0o500).is_ok());

    let now = crate::instant::Instant::from_seconds(9);
    let refused = crate::device_keys::run::spent(&today, &shut.join("copy.json"), now).err();

    assert!(mode(0o700).is_ok());
    assert_eq!(
        refused.map(|problem| problem.code),
        Some(CONFIG_NOT_WRITTEN)
    );
}

/// Whom a restore that was cut off while it switched had to keep out is nobody any more once
/// everything is back, unless an earlier restore had somebody to keep out still.
#[tokio::test(start_paused = true)]
async fn whom_a_restore_put_back_had_to_keep_out_is_owed_only_where_an_earlier_one_stood() {
    for stood in [false, true] {
        let machine = Machine::staged();
        machine.recorded(Stage::Switching, &machine.baseline());
        let at = machine.paths.household_owed();
        write(&at, "whom to keep out");
        let recorded = machine.paths.restoring();
        let mut record: serde_json::Value = read(&recorded)
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let household = serde_json::json!({
            "at": at,
            "owed": {
                "plugin": "jellyfin",
                "services": ["jellyfin"],
                "staying": { "now": null, "removed": [], "opens": {} },
                "at": 5,
                "phase": "owed",
            },
            "stood": stood,
        });
        if let Some(record) = record.as_object_mut() {
            record.insert("household".to_owned(), household);
        }
        write(&recorded, &record.to_string());
        machine.cut_off_after(1);

        assert!(mended(&acting(), &machine.ctx).await.is_ok());

        assert_eq!(at.exists(), stood);
    }
}

/// The machine with `sonarr` on a mount point, and its engine.
fn mounted(mut machine: Machine) -> (Machine, Arc<Handing>) {
    let engine = Handing::willing();
    machine.ctx.seams.trees = Arc::<Handing>::clone(&engine);
    let at = machine.paths.service_config().join("sonarr");
    let place = Place::mounted(at, Some(machine.paths.switching()));
    write(&place.staged().join("db"), "restored");
    if let Some(first) = machine.places.first_mut() {
        *first = place;
    }
    (machine, engine)
}

/// A container somebody else started, which may write everything there is.
fn somebodys() -> Vec<Writing> {
    vec![Writing {
        name: "files".to_owned(),
        sources: vec![PathBuf::from("/")],
        ..Writing::default()
    }]
}

/// Cut off at either stage, a restore into a mount point is settled only once nothing writes
/// there, and what stands is untouched until then.
#[tokio::test]
async fn a_restore_cut_off_in_a_mount_point_waits_for_what_writes_there_to_stop() {
    for (stage, holds) in [
        (Stage::Switching, ["old", "", "old"]),
        (Stage::Switched, ["restored", "restored", "restored"]),
    ] {
        let (machine, engine) = mounted(Machine::staged());
        machine.recorded(stage, &machine.baseline());
        machine.cut_off_after(3);
        let before = machine.holds();
        engine.run(somebodys());

        let refused = mended(&acting(), &machine.ctx).await.err();

        let Some(refused) = refused else {
            unreachable!("something may write there")
        };
        assert_eq!(refused.code, crate::error::codes::restore::STILL_RUNNING);
        assert!(refused.detail.is_some_and(|named| named.contains("files")));
        assert_eq!(machine.holds(), before);
        assert!(machine.paths.restoring().exists());

        engine.run(Vec::new());
        let settled = mended(&acting(), &machine.ctx).await;
        assert!(settled.is_ok(), "{settled:?}");
        assert_eq!(machine.holds(), some(holds));
        assert!(!machine.paths.restoring().exists() && !machine.paths.switching().exists());
    }
}

/// Something that began to write once every part was in place: what was replaced there is left and
/// answered, and no later act puts it back over what the restore brought.
#[tokio::test]
async fn what_was_replaced_where_something_writes_again_is_left_and_named() {
    let (machine, engine) = mounted(Machine::staged());
    machine.recorded(Stage::Switched, &machine.baseline());
    machine.cut_off_after(3);
    engine.run(somebodys());
    let landed = Landed {
        record: machine.paths.restoring(),
        places: machine.places.clone(),
        revoked: Revoked::default(),
    };

    let standing = landed.settled(&machine.ctx, Vec::new()).await;

    let replaced = machine.places.first().map(Place::replaced);
    assert_eq!(standing.first(), replaced.as_ref());
    assert_eq!(machine.holds(), some(["restored", "restored", "restored"]));
    assert!(!machine.paths.restoring().exists() && !machine.paths.switching().exists());
}

/// While the record of a switch inside a directory stays, so does that of the restore: the next
/// command tries again instead of taking the switch back.
#[tokio::test]
async fn a_restore_is_not_over_while_a_record_of_a_switch_would_not_go() {
    let machine = Machine::staged();
    machine.recorded(Stage::Switched, &machine.baseline());
    let within = machine.paths.config_dir().join(".switching");
    assert!(std::fs::create_dir(within).is_ok());
    let landed = Landed {
        record: machine.paths.restoring(),
        places: machine.places.clone(),
        revoked: Revoked::default(),
    };

    let _ = landed.settled(&machine.ctx, Vec::new()).await;

    assert!(machine.paths.restoring().exists());
}
