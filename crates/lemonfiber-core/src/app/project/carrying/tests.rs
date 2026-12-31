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

use super::{carried_over, mounted, unmounted, Mounting, Recorded, LEFT_FREE};
use crate::app::fixtures::{paths, FakeArchive};
use crate::app::Ctx;
use crate::archive::{Archiving, Space};
use crate::model::CarriedOver;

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
    assert!(std::fs::write(dir.join(crate::project::FILE), PROJECT).is_ok());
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
        .stack_in(dir)
        .build();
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
        record.of("books", "/library").map(|one| one.volume.clone())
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
    let [carried] = over.carried.as_slice() else {
        panic!("one volume is carried: {over:?}");
    };
    assert_eq!(carried.service, "books");
    assert_eq!(carried.volume, library());
    assert_eq!((carried.files, carried.bytes), (2, 8));
    assert_eq!(carried.links, ["aside"]);
    assert_eq!(carried.to, machine.library().display().to_string());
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
    machine.volumes.changing(&import(), "unread", "");
    let _ = machine.carries(&["books"], &[]).await;
    machine
        .volumes
        .changing(&library(), "new.epub", "a new book");
    let _ = machine.carries(&["books"], &[]).await;

    let over = machine.carries(&["books"], &[]).await;

    let aside: Vec<PathBuf> = over
        .carried
        .iter()
        .filter_map(|one| one.aside.as_ref().map(PathBuf::from))
        .collect();
    let [aside] = aside.as_slice() else {
        panic!("the earlier copy is set aside: {over:?}");
    };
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

    let [refused] = over.uncarried.as_slice() else {
        panic!("one service is refused: {over:?}");
    };
    assert_eq!(refused.service, "books");
    assert!(refused.why.contains("take 8 B"), "{refused:?}");
    assert!(refused.why.contains("256.0 MiB free"), "{refused:?}");
    assert!(refused.remedy.contains("Free 1 B"), "{refused:?}");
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
