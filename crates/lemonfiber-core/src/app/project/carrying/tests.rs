//! What a service kept in a volume nobody named comes along before its container goes, and a
//! service whose files cannot is left as it was.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use lemonfiber_fixtures::handing::Handing;
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::spoke;
use lemonfiber_fixtures::volumed::Volumed;
use lemonfiber_ports::docker::{
    Container, Engine, ExecOutput, Failure, Health, Lifecycle, LogLine, LogQuery, Stats,
};
use lemonfiber_ports::process::{Failure as Unran, Output, Runner};
use tokio::sync::mpsc::Receiver;

use super::{
    adrift, carried_over, into_their_trees, keeping, left, mounted, unmounted, Mounting, Recorded,
    LEFT_FREE,
};
use crate::app::fixtures::{paths, FakeArchive};
use crate::app::Ctx;
use crate::archive::{Archiving, Space};
use crate::model::{Carried, CarriedOver, LeftOut, Uncarried};

/// The project whose two services each mount a directory of their own.
const PROJECT: &str = "\
services:
  books:
    image: books:2
    volumes:
      - ./config/books:/config
      - ./mounts/books/library:/library
      - ./mounts/books/import:/import:ro
  tv:
    image: tv:2
    volumes:
      - ./mounts/tv/cache:/cache
";

/// Containers that stop and start as they are told, and the commands that told them.
#[derive(Default)]
struct Standing {
    /// Each service's container, whose id is the service's name.
    doing: Mutex<BTreeMap<String, Lifecycle>>,
    /// Each command, by its verb and what it names.
    told: Mutex<Vec<String>>,
    /// Whether a stop does nothing.
    is_stubborn: bool,
    /// Whether the engine does not answer.
    is_silent: bool,
}

impl Standing {
    /// A container of each of `services`, doing `lifecycle`.
    fn doing(services: &[&str], lifecycle: Lifecycle) -> Self {
        let doing = services
            .iter()
            .map(|service| ((*service).to_owned(), lifecycle))
            .collect();
        Self {
            doing: Mutex::new(doing),
            ..Self::default()
        }
    }

    /// What each command told.
    fn heard(&self) -> Vec<String> {
        let told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        told.clone()
    }

    /// What the container of `service` does now.
    fn of(&self, service: &str) -> Option<Lifecycle> {
        let doing = self.doing.lock().unwrap_or_else(PoisonError::into_inner);
        doing.get(service).copied()
    }
}

#[async_trait]
impl Engine for Standing {
    async fn list(&self, project: &str) -> Result<Vec<Container>, Failure> {
        if self.is_silent {
            return Err(Failure::Unreachable {
                reason: "it did not answer".to_owned(),
            });
        }
        let doing = self.doing.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(doing
            .iter()
            .map(|(service, lifecycle)| Container {
                id: service.clone(),
                project: project.to_owned(),
                service: service.clone(),
                lifecycle: *lifecycle,
                health: Health::None,
                published: Vec::new(),
                mounts: Vec::new(),
                exit: None,
                entry: None,
                networks: Vec::new(),
                inside: None,
                image_id: String::new(),
                one_off: false,
            })
            .collect())
    }

    async fn exec(&self, _: &str, _: &[String]) -> Result<ExecOutput, Failure> {
        Err(Failure::Unreachable {
            reason: "nothing is run".to_owned(),
        })
    }

    async fn stats(&self, _: &str) -> Result<Receiver<(String, Stats)>, Failure> {
        Err(Failure::Unreachable {
            reason: "nothing is measured".to_owned(),
        })
    }

    async fn logs(&self, _: &str, _: &[String], _: LogQuery) -> Result<Receiver<LogLine>, Failure> {
        Err(Failure::Unreachable {
            reason: "nothing is logged".to_owned(),
        })
    }
}

#[async_trait]
impl Runner for Standing {
    async fn run(&self, argv: &[String]) -> Result<Output, Unran> {
        let named = argv.last().cloned().unwrap_or_default();
        let verb = ["stop", "restart"]
            .into_iter()
            .find(|verb| argv.iter().any(|word| word == verb));
        let verb = verb.unwrap_or("else");
        if let Ok(mut told) = self.told.lock() {
            told.push(format!("{verb} {named}"));
        }
        let after = match verb {
            "stop" if !self.is_stubborn => Some(Lifecycle::Exited),
            "restart" => Some(Lifecycle::Running),
            _ => None,
        };
        if let (Some(after), Ok(mut doing)) = (after, self.doing.lock()) {
            doing.insert(named, after);
        }
        Ok(spoke(""))
    }
}

/// A machine, and what its engine holds.
struct Machine {
    ctx: Ctx,
    project: PathBuf,
    standing: Arc<Standing>,
    volumes: Arc<Volumed>,
    hands: Arc<Handing>,
    heard: Arc<Heard>,
}

/// The volume the library is in.
fn library() -> String {
    Volumed::given(1)
}

/// The volume the import folder is in, which holds nothing.
fn import() -> String {
    Volumed::given(2)
}

/// A machine whose `books` keeps two books in a volume nobody named and nothing in another,
/// its containers as `standing` has them, unpacking through `hands`.
fn machine(name: &str, standing: Standing, hands: Arc<Handing>) -> Machine {
    let dir = Scratch::new(&format!("carrying-{name}"));
    let stack = dir.join("stack");
    assert!(std::fs::create_dir_all(&stack).is_ok());
    assert!(std::fs::write(stack.join(crate::project::FILE), PROJECT).is_ok());
    let volumes = Volumed::holding(&[
        (
            library().as_str(),
            &[("Author/a.epub", "a book"), ("metadata.db", "db")],
        ),
        (import().as_str(), &[]),
    ]);
    volumes.had("books", &library(), "/library");
    volumes.had("books", &import(), "/import");
    let (standing, heard) = (Arc::new(standing), Arc::new(Heard::default()));
    let mut ctx = crate::test_support::a_context()
        .engine(standing.clone())
        .runner(standing.clone())
        .engine_volumes(volumes.clone())
        .holding(dir)
        .build();
    ctx.settings.stack_dir = Some(stack);
    let env = crate::test_support::env_without_password(&format!("carrying-{name}"));
    ctx.settings.env_file = Some(env.to_path_buf());
    ctx = crate::test_support::Holds::holding(ctx, env);
    ctx.seams.trees = hands.clone();
    ctx.narrator = heard.clone();
    ctx.archives = Some(Archiving {
        paths: paths(),
        vault: Arc::new(with_free(u64::MAX)),
    });
    let project = crate::app::project::directory(&ctx).unwrap_or_default();
    Machine {
        ctx,
        project,
        standing,
        volumes,
        hands,
        heard,
    }
}

/// An archive that reads `available` bytes free.
fn with_free(available: u64) -> FakeArchive {
    FakeArchive {
        space: Ok(Space {
            needed: 0,
            available,
        }),
        ..FakeArchive::roomy()
    }
}

/// The machine whose `books` runs, unpacking as it is asked.
fn running(name: &str) -> Machine {
    machine(
        name,
        Standing::doing(&["books", "tv"], Lifecycle::Running),
        Handing::willing(),
    )
}

impl Machine {
    /// Where the library goes.
    fn library(&self) -> PathBuf {
        self.project.join("mounts/books/library")
    }

    /// Carry over before the containers of `going` go and `starting` is started.
    async fn carries(&self, going: &[&str], starting: &[&str]) -> CarriedOver {
        let owned = |services: &[&str]| -> Vec<String> {
            services.iter().map(|one| (*one).to_owned()).collect()
        };
        let mounts = |service: &str| mounted(&self.ctx, service);
        carried_over(&self.ctx, (&owned(going), &owned(starting)), &mounts).await
    }

    /// Whether the volume the library was in is on record.
    fn on_record(&self) -> Option<String> {
        let record = Recorded::read(&self.ctx).ok()?;
        let last = record.at("books", "/library").next()?;
        Some(last.volume.clone())
    }

    /// What stands in the mount tree of `books`.
    fn tree(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.project.join("mounts/books"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

#[test]
fn only_the_directories_of_its_own_tree_are_the_ones_a_service_has() {
    let machine = running("mounted");
    let at = |from: &str, at: &str| Mounting {
        from: machine.project.join("mounts/books").join(from),
        at: at.to_owned(),
    };

    assert_eq!(
        mounted(&machine.ctx, "books"),
        [at("library", "/library"), at("import", "/import")]
    );
    assert_eq!(mounted(&machine.ctx, "nothing"), []);
}

#[tokio::test]
async fn a_library_is_carried_over_once_its_service_stands_still_and_an_empty_volume_is_not() {
    let machine = running("carried");
    machine.volumes.link(&library(), "aside", "/etc/passwd");

    let over = machine.carries(&["books"], &[]).await;

    assert_eq!(machine.standing.heard(), ["stop books"]);
    let carried = Carried {
        service: "books".to_owned(),
        volume: library(),
        to: machine.library().display().to_string(),
        files: 2,
        bytes: 8,
        links: vec!["aside".to_owned()],
        aside: None,
        unread: false,
    };
    assert_eq!(over.carried, [carried]);
    assert!(over.uncarried.is_empty() && over.outside.is_empty() && over.lost.is_empty());
    let book = machine.library().join("Author/a.epub");
    assert_eq!(
        std::fs::read_to_string(&book).ok().as_deref(),
        Some("a book")
    );
    assert_eq!(machine.hands.owner(&book), (911, 1911, 0o640));
    assert_eq!(machine.tree(), ["library"]);
    assert_eq!(machine.on_record(), None);
    let said = machine.heard.said().join("\n");
    for part in ["2 files", "books is stopped", "keeps its own copy"] {
        assert!(said.contains(part), "{part}: {said}");
    }
}

#[tokio::test]
async fn a_library_carried_over_is_not_carried_again() {
    let machine = running("once");
    let _ = machine.carries(&["books"], &[]).await;

    let over = machine.carries(&["books"], &[]).await;

    assert!(over.is_empty(), "{over:?}");
    assert_eq!(machine.standing.heard(), ["stop books"]);
}

#[tokio::test]
async fn a_service_that_went_on_in_its_volume_has_it_carried_again_and_the_earlier_copy_kept() {
    let machine = running("stale");
    let _ = machine.carries(&["books"], &[]).await;
    machine.volumes.wrote(&library(), "new.epub", "a new book");

    let over = machine.carries(&["books"], &[]).await;

    let aside: Vec<PathBuf> = over
        .carried
        .iter()
        .filter_map(|one| one.aside.as_ref().map(PathBuf::from))
        .collect();
    assert_eq!(aside.len(), 1, "{over:?}");
    let aside = aside.first().cloned().unwrap_or_default();
    assert!(aside.join("Author/a.epub").exists());
    assert!(!aside.join("new.epub").exists());
    assert!(machine.library().join("new.epub").exists());
}

#[tokio::test]
async fn a_mount_that_holds_something_else_is_left_and_named() {
    let machine = running("full");
    assert!(std::fs::create_dir_all(machine.library()).is_ok());
    assert!(std::fs::write(machine.library().join("theirs"), "kept").is_ok());

    let over = machine.carries(&["books"], &[]).await;

    assert!(
        over.carried.is_empty() && over.uncarried.is_empty(),
        "{over:?}"
    );
    let named: Vec<&str> = over.outside.iter().map(|one| one.volume.as_str()).collect();
    assert_eq!(named, [library().as_str()]);
    assert!(machine.standing.heard().is_empty());
    assert!(!machine.library().join("metadata.db").exists());
}

#[tokio::test]
async fn too_little_room_is_refused_with_both_numbers_before_anything_stops() {
    let mut machine = running("cramped");
    machine.ctx.archives = Some(Archiving {
        paths: paths(),
        vault: Arc::new(with_free(LEFT_FREE + 7)),
    });

    let over = machine.carries(&["books", "tv"], &[]).await;

    assert!(over.refuses("books") && !over.refuses("tv"), "{over:?}");
    let refused = over.uncarried.first();
    let why = refused.map(|one| one.why.clone()).unwrap_or_default();
    let remedy = refused.map(|one| one.remedy.clone()).unwrap_or_default();
    assert!(why.contains("take 8 B"), "{why}");
    assert!(why.contains("256.0 MiB free"), "{why}");
    assert!(remedy.contains("Free 1 B"), "{remedy}");
    assert!(machine.standing.heard().is_empty());
    assert_eq!(machine.standing.of("books"), Some(Lifecycle::Running));
    assert_eq!(machine.on_record(), Some(library()));
}

#[tokio::test]
async fn free_space_nobody_can_read_is_refused() {
    let mut machine = running("unread-space");
    machine.ctx.archives = None;

    let over = machine.carries(&["books"], &[]).await;

    assert!(over.refuses("books") && !over.refuses("tv"));
    assert!(machine.standing.heard().is_empty());
}

#[tokio::test]
async fn a_service_that_does_not_stop_is_not_copied() {
    let standing = Standing {
        is_stubborn: true,
        ..Standing::doing(&["books"], Lifecycle::Running)
    };
    let machine = machine("stubborn", standing, Handing::willing());

    let over = machine.carries(&["books"], &[]).await;

    assert!(
        over.uncarried
            .iter()
            .any(|one| one.why.contains("did not stop")),
        "{over:?}"
    );
    assert_eq!(machine.tree(), Vec::<String>::new());
}

#[tokio::test]
async fn a_copy_that_fails_starts_the_service_again_in_its_volume() {
    let machine = machine(
        "failed",
        Standing::doing(&["books"], Lifecycle::Running),
        Handing::unpacking_nothing(),
    );

    let over = machine.carries(&["books"], &[]).await;

    assert!(over.refuses("books"), "{over:?}");
    assert_eq!(machine.standing.heard(), ["stop books", "restart books"]);
    assert_eq!(machine.standing.of("books"), Some(Lifecycle::Running));
    assert_eq!(machine.tree(), Vec::<String>::new());
    assert_eq!(machine.on_record(), Some(library()));
}

#[tokio::test]
async fn a_service_that_stood_still_is_not_started_for_a_copy_that_fails() {
    let machine = machine(
        "stood-still",
        Standing::doing(&["books"], Lifecycle::Exited),
        Handing::unpacking_nothing(),
    );

    assert!(machine.carries(&["books"], &[]).await.refuses("books"));

    assert!(machine.standing.heard().is_empty());
}

#[tokio::test]
async fn a_container_that_is_gone_is_read_off_the_record_and_left_out_where_that_fails() {
    for (name, hands, carries) in [
        ("recorded", Handing::willing(), true),
        ("recorded-failed", Handing::unpacking_nothing(), false),
    ] {
        let mut machine = running(name);
        let bare = |_: &str| Vec::new();
        let _ = carried_over(&machine.ctx, (&["books".to_owned()], &[]), &bare).await;
        assert_eq!(machine.on_record(), Some(library()), "{name}");
        if let Ok(mut doing) = machine.standing.doing.lock() {
            doing.remove("books");
        }
        machine.ctx.seams.trees = hands;

        let over = machine.carries(&[], &["books", "tv"]).await;

        assert_eq!(over.carried.len(), usize::from(carries), "{name}: {over:?}");
        assert_eq!(over.refuses("books"), !carries, "{name}");
        assert_eq!(machine.on_record().is_none(), carries, "{name}");
        let start = ["compose", "up", "--detach"].map(str::to_owned);
        let left_out = machine.ctx.carrying.without(&start);
        assert_eq!(left_out.contains(&"--scale=books=0".to_owned()), !carries);
        assert!(machine.standing.heard().is_empty(), "{name}");
    }
}

#[tokio::test]
async fn a_volume_on_record_that_is_gone_is_said_and_forgotten() {
    let machine = running("lost");
    let bare = |_: &str| Vec::new();
    let _ = carried_over(&machine.ctx, (&["books".to_owned()], &[]), &bare).await;
    if let Ok(mut doing) = machine.standing.doing.lock() {
        doing.remove("books");
    }
    machine.volumes.lost(&library());

    let over = machine.carries(&[], &["books"]).await;

    let lost: Vec<&str> = over.lost.iter().map(|one| one.volume.as_str()).collect();
    assert_eq!(lost, [library().as_str()]);
    assert!(over.uncarried.is_empty());
    assert_eq!(machine.on_record(), None);
    assert!(machine.carries(&[], &["books"]).await.is_empty());
}

#[tokio::test]
async fn an_engine_that_does_not_answer_refuses_every_service_that_would_go() {
    let standing = Standing {
        is_silent: true,
        ..Standing::default()
    };
    let machine = machine("silent", standing, Handing::willing());

    let over = machine.carries(&["books", "tv"], &[]).await;

    assert!(over.refuses("books") && over.refuses("tv"));
}

#[tokio::test]
async fn volumes_the_engine_does_not_tell_of_refuse_the_service() {
    let mut machine = running("untold");
    machine.ctx.seams.engine_volumes = Volumed::silent();

    assert!(machine.carries(&["books"], &[]).await.refuses("books"));
    assert!(machine.standing.heard().is_empty());
}

#[cfg(unix)]
#[tokio::test]
async fn a_mount_reached_through_a_link_is_refused_and_nothing_written_behind_it() {
    let machine = running("linked");
    let elsewhere = machine.project.join("elsewhere");
    assert!(std::fs::create_dir_all(&elsewhere).is_ok());
    assert!(std::fs::create_dir_all(machine.project.join("mounts/books")).is_ok());
    assert!(std::os::unix::fs::symlink(&elsewhere, machine.library()).is_ok());

    let over = machine.carries(&["books"], &[]).await;

    assert!(
        over.uncarried
            .iter()
            .any(|one| one.why.contains("through a link")),
        "{over:?}"
    );
    assert!(std::fs::read_dir(&elsewhere).is_ok_and(|held| held.count() == 0));
}

#[tokio::test]
async fn a_service_that_has_the_place_of_the_copy_as_its_own_is_refused() {
    let machine = running("overlapping");
    let mounts = |_: &str| {
        let at = |from: &str, at: &str| Mounting {
            from: machine.project.join("mounts/books").join(from),
            at: at.to_owned(),
        };
        vec![at("library", "/library"), at("library.arriving", "/other")]
    };

    let over = carried_over(&machine.ctx, (&["books".to_owned()], &[]), &mounts).await;

    assert!(
        over.uncarried
            .iter()
            .any(|one| one.why.contains("library.arriving")),
        "{over:?}"
    );
    assert!(machine.standing.heard().is_empty());
}

#[tokio::test]
async fn an_entry_of_the_record_that_names_no_volume_or_no_path_is_not_read() {
    let machine = running("planted");
    let at = crate::app::targets::beside_env(&machine.ctx, "nameless-volumes.json");
    let entry = |volume: &str, at: &str| {
        format!(r#"{{"service":"books","at":"{at}","volume":"{volume}","since":1}}"#)
    };
    let planted = format!(
        "[{},{}]",
        entry("../../etc", "/library"),
        entry(&library(), "/../library")
    );
    assert!(at.is_some_and(|at| std::fs::write(at, planted).is_ok()));

    assert_eq!(
        Recorded::read(&machine.ctx).unwrap_or_default(),
        Recorded::default()
    );
}

#[tokio::test]
async fn a_record_that_cannot_be_read_refuses_the_service() {
    let machine = running("damaged");
    let at = crate::app::targets::beside_env(&machine.ctx, "nameless-volumes.json");
    assert!(at.is_some_and(|at| std::fs::write(at, "not a record").is_ok()));

    assert!(machine.carries(&["books"], &[]).await.refuses("books"));
}

#[test]
fn a_path_nothing_is_mounted_at_has_a_place_only_beneath_the_services_tree() {
    let machine = running("unmounted");

    let place = unmounted(&machine.ctx, "books", "/calibre-library");

    assert_eq!(
        place.map(|one| one.from),
        Some(machine.project.join("mounts/books/calibre-library"))
    );
    for at in ["library", "/", "/../out", "/a/../../b"] {
        assert_eq!(unmounted(&machine.ctx, "books", at), None, "{at}");
    }
}

/// The library, on the way out of a machine that mounts nothing in its place.
async fn leaves(machine: &Machine) -> Result<CarriedOver, Uncarried> {
    let bare = |_: &str| Vec::new();
    into_their_trees(&machine.ctx, &["books".to_owned()], &bare).await
}

#[tokio::test]
async fn a_service_that_leaves_after_its_container_went_has_its_files_read_off_the_record() {
    let machine = running("left");
    let bare = |_: &str| Vec::new();
    let _ = carried_over(&machine.ctx, (&["books".to_owned()], &[]), &bare).await;
    if let Ok(mut doing) = machine.standing.doing.lock() {
        doing.remove("books");
    }

    let over = leaves(&machine).await.unwrap_or_default();

    assert_eq!(over.carried.len(), 1, "{over:?}");
    assert!(machine.library().join("Author/a.epub").exists());
}

#[tokio::test]
async fn a_service_does_not_leave_where_the_engine_does_not_say_what_it_has() {
    let mut machine = running("unsaid");
    machine.ctx.seams.engine_volumes = Volumed::silent();

    let refused = leaves(&machine).await.err();

    assert_eq!(refused.map(|one| one.service).as_deref(), Some("books"));
}

#[tokio::test]
async fn a_service_does_not_leave_where_no_directory_can_be_named_after_its_volume() {
    let machine = running("placeless");
    machine.volumes.had("books", &library(), "/");

    let refused = leaves(&machine).await.err();

    assert!(
        refused
            .as_ref()
            .is_some_and(|one| one.why.contains("named after /")),
        "{refused:?}"
    );
    assert!(machine.standing.heard().is_empty());
}

/// The volume a container created after the first one has.
fn later() -> String {
    Volumed::given(3)
}

/// A machine whose `books` went with the library on record and was created again on another
/// volume, which holds `files`.
async fn created_since(name: &str, files: &[(&str, &str)]) -> Machine {
    let machine = running(name);
    let bare = |_: &str| Vec::new();
    let _ = carried_over(&machine.ctx, (&["books".to_owned()], &[]), &bare).await;
    machine.volumes.replaced("books", "/library", &later());
    for (file, text) in files {
        machine.volumes.wrote(&later(), file, text);
    }
    machine
}

#[tokio::test]
async fn a_library_a_container_lost_sight_of_is_carried_where_its_new_volume_is_empty() {
    let machine = created_since("lost-sight", &[]).await;

    let over = machine.carries(&["books"], &[]).await;

    let from: Vec<&str> = over.carried.iter().map(|one| one.volume.as_str()).collect();
    assert_eq!(from, [library().as_str()], "{over:?}");
    assert!(over.outside.is_empty());
}

#[tokio::test]
async fn of_two_volumes_with_files_the_one_in_use_is_carried_and_the_other_named_once() {
    let machine = created_since("two", &[("new.epub", "a new book")]).await;

    let over = machine.carries(&["books"], &[]).await;

    let from: Vec<&str> = over.carried.iter().map(|one| one.volume.as_str()).collect();
    assert_eq!(from, [later().as_str()], "{over:?}");
    let left: Vec<&str> = over.outside.iter().map(|one| one.volume.as_str()).collect();
    assert_eq!(left, [library().as_str()]);
    assert!(machine.carries(&["books"], &[]).await.is_empty());
}

#[tokio::test]
async fn a_container_keeps_a_volume_no_directory_is_declared_for() {
    let machine = running("keeping");
    let services = ["books", "tv"].map(str::to_owned);
    let bare = |_: &str| Vec::new();
    let mounts = |service: &str| mounted(&machine.ctx, service);

    assert_eq!(keeping(&machine.ctx, &services, &bare).await, ["books"]);
    assert!(keeping(&machine.ctx, &services, &mounts).await.is_empty());

    let mut untold = running("keeping-untold");
    untold.ctx.seams.engine_volumes = Volumed::silent();
    assert_eq!(
        keeping(&untold.ctx, &services, &bare).await,
        ["books", "tv"]
    );
}

#[tokio::test]
async fn a_volume_nobody_has_is_told_of_only_where_a_directory_for_it_is_empty() {
    let machine = running("adrift");
    let orphan = Volumed::given(4);
    machine.volumes.replaced("gone", "/library", &orphan);
    machine.volumes.wrote(&orphan, "a.epub", "a book");
    machine.volumes.replaced("gone", "/library", &later());

    let found = adrift(&machine.ctx, &[machine.library()]).await;

    let named: Vec<(&str, usize)> = found
        .iter()
        .map(|one| (one.volume.as_str(), one.files))
        .collect();
    assert_eq!(named, [(orphan.as_str(), 1)], "{found:?}");
    assert!(adrift(&machine.ctx, &[]).await.is_empty());
}

#[tokio::test]
async fn a_volume_on_record_is_not_told_of_as_nobodys() {
    let machine = created_since("adrift-recorded", &[]).await;

    assert!(adrift(&machine.ctx, &[machine.library()]).await.is_empty());
}

#[tokio::test]
async fn volumes_left_are_named_for_a_container_that_is_there_and_one_that_went() {
    let machine = running("left-there");
    let books = ["books".to_owned()];
    let named = |over: CarriedOver| -> Vec<String> {
        over.left.into_iter().map(|one| one.volume).collect()
    };

    assert_eq!(named(left(&machine.ctx, &books).await), [library()]);

    let bare = |_: &str| Vec::new();
    let _ = carried_over(&machine.ctx, (&books, &[]), &bare).await;
    if let Ok(mut doing) = machine.standing.doing.lock() {
        doing.remove("books");
    }
    assert_eq!(named(left(&machine.ctx, &books).await), [library()]);
}

#[tokio::test]
async fn what_runs_in_the_network_of_a_service_left_out_is_left_out_with_it() {
    let mut machine = created_since("networkless", &[]).await;
    let inside =
        "  reader:\n    image: reader:1\n    network_mode: \"service:books\"\n  deeper:\n    \
                  image: deeper:1\n    network_mode: \"service:reader\"\n";
    let project = machine.project.join(crate::project::FILE);
    assert!(std::fs::write(project, format!("{PROJECT}{inside}")).is_ok());
    if let Ok(mut doing) = machine.standing.doing.lock() {
        doing.remove("books");
    }
    machine.ctx.seams.trees = Handing::unpacking_nothing();

    let started = crate::app::project::renewed(&machine.ctx, &[], &[], |gone| gone).await;

    assert!(started.is_ok(), "{started:?}");
    let absent = machine.ctx.carrying.absent();
    let absent: Vec<&str> = absent.iter().map(String::as_str).collect();
    assert_eq!(absent, ["books", "deeper", "reader"]);
    let start = ["up", "--detach", "--", "books", "tv"].map(str::to_owned);
    let started = machine.ctx.carrying.without(&start);
    let left_out = started.iter().filter(|word| word.starts_with("--scale="));
    assert_eq!(left_out.count(), 3, "{started:?}");
    assert!(started.contains(&"tv".to_owned()), "{started:?}");
    let over = machine.ctx.carrying.taken();
    let said: Vec<String> = over.left_out.iter().map(LeftOut::said).collect();
    assert!(
        matches!(said.as_slice(), [first, second, third]
            if first.starts_with("books is not started: it waits for its files, ")
                && second == "reader is not started: it waits for books, which it runs through"
                && third == "deeper is not started: it waits for reader, which it runs through"),
        "one cause, said once: {said:?}"
    );
}

#[tokio::test]
async fn a_refused_service_runs_on_with_the_one_it_runs_inside_and_both_are_on_record() {
    let mut machine = running("runs-on");
    let project = PROJECT.replace(
        "    image: books:2\n",
        "    image: books:2\n    network_mode: \"service:tv\"\n",
    );
    let at = machine.project.join(crate::project::FILE);
    assert!(std::fs::write(at, project).is_ok());
    machine.ctx.seams.trees = Handing::unpacking_nothing();

    let started = crate::app::project::renewed(&machine.ctx, &[], &[], |gone| gone).await;

    assert!(started.is_ok(), "{started:?}");
    let standing = crate::app::project::left_out::standing(&machine.ctx, &[]).await;
    let standing = standing.unwrap_or_default();
    let named: Vec<(&str, bool)> = standing
        .iter()
        .map(|one| (one.service.as_str(), one.runs_on))
        .collect();
    assert_eq!(named, [("books", true), ("tv", true)], "{standing:?}");
    assert!(machine.standing.of("books").is_some() && machine.standing.of("tv").is_some());
}

#[tokio::test]
async fn what_runs_in_the_network_of_a_service_an_act_replaces_comes_along_and_starts_again() {
    let machine = running("beside");
    let project = PROJECT.replace(
        "    image: books:2\n",
        "    image: books:2\n    network_mode: \"service:tv\"\n",
    );
    let at = machine.project.join(crate::project::FILE);
    assert!(std::fs::write(at, project).is_ok());
    let host = ["tv".to_owned()];

    let over = crate::app::project::insiders_carried(&machine.ctx, &host).await;

    let carried: Vec<&str> = over
        .carried
        .iter()
        .map(|one| one.service.as_str())
        .collect();
    assert_eq!(carried, ["books"], "{over:?}");
    assert_eq!(machine.standing.of("books"), Some(Lifecycle::Exited));
    let again = crate::app::project::with_running_insiders(&machine.ctx, &host).await;
    assert_eq!(again, ["tv", "books"], "stopped for its files alone");
    let mut anew = machine.ctx.clone();
    anew.carrying = Arc::default();
    let others = crate::app::project::with_running_insiders(&anew, &host).await;
    assert_eq!(others, ["tv"], "one that was off stays off");
}
