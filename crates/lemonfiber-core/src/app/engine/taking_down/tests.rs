use std::sync::Arc;

use lemonfiber_fixtures::handing::Handing;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::{Recording, Reporting, spoke};
use lemonfiber_fixtures::volumed::Volumed;
use lemonfiber_ports::docker::{Health, Lifecycle};

use super::down;
use crate::app::Ctx;
use crate::app::fixtures::{FakeArchive, paths};
use crate::archive::Archiving;

/// The project whose `books` mounts a directory of its own.
const PROJECT: &str = "\
services:
  books:
    image: books:2
    volumes:
      - ./mounts/books/library:/library
  tv:
    image: tv:2
";

/// A machine with stopped containers of `services`, `books` keeping a file in a volume nobody
/// named that `hands` unpack.
fn machine(services: &[&str], hands: Arc<Handing>) -> (Ctx, Arc<Recording>) {
    let dir = Scratch::new("leaving");
    let stack = dir.join("stack");
    assert!(std::fs::create_dir_all(&stack).is_ok());
    assert!(std::fs::write(stack.join(crate::project::FILE), PROJECT).is_ok());
    let volumes = Volumed::holding(&[(Volumed::given(1).as_str(), &[("a.epub", "a book")])]);
    volumes.had("id-books", &Volumed::given(1), "/library");
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = crate::test_support::a_context()
        .runner(runner.clone())
        .engine(Arc::new(Reporting::holding(
            services,
            Lifecycle::Exited,
            Health::None,
        )))
        .engine_volumes(volumes)
        .holding(dir)
        .build();
    ctx.settings.stack_dir = Some(stack);
    ctx.stack = crate::test_support::embedded();
    let env = crate::test_support::env_without_password("leaving");
    ctx.settings.env_file = Some(env.to_path_buf());
    ctx = crate::test_support::Holds::holding(ctx, env);
    ctx.seams.trees = hands;
    ctx.archives = Some(Archiving {
        paths: paths(),
        vault: Arc::new(FakeArchive {
            space: Ok(crate::archive::Space {
                needed: 0,
                available: u64::MAX,
            }),
            ..FakeArchive::roomy()
        }),
    });
    (ctx, runner)
}

/// The command a stack goes down with.
fn command() -> Vec<String> {
    ["docker", "compose", "down"].map(str::to_owned).to_vec()
}

#[tokio::test]
async fn a_stack_whose_files_came_along_goes_down_whole() {
    let (ctx, _) = machine(&["books", "tv"], Handing::willing());

    assert_eq!(down(&ctx, &command()).await, command());
    assert_eq!(ctx.carrying.taken().carried.len(), 1);
}

#[tokio::test]
async fn a_service_whose_files_could_not_keeps_its_container_and_the_others_go() {
    let (ctx, runner) = machine(&["books", "tv"], Handing::unpacking_nothing());

    let command = down(&ctx, &command()).await;

    assert!(command.contains(&"rm".to_owned()), "{command:?}");
    assert_eq!(command.last().map(String::as_str), Some("tv"));
    assert!(!command.contains(&"books".to_owned()), "{command:?}");
    assert!(runner.ran("stop"));
    assert!(ctx.carrying.taken().refuses("books"));
}

#[tokio::test]
async fn a_service_alone_whose_files_could_not_come_along_is_only_stopped() {
    let (ctx, _) = machine(&["books"], Handing::unpacking_nothing());

    let command = down(&ctx, &command()).await;

    assert!(command.contains(&"stop".to_owned()), "{command:?}");
    assert_eq!(command.last().map(String::as_str), Some("books"));
}

/// Where the engine does not say what there is, nothing is taken away: a container may be all
/// that points to somebody's files.
#[tokio::test]
async fn nothing_is_taken_away_where_the_engine_does_not_say_what_there_is() {
    let (mut ctx, _) = machine(&["books"], Handing::unpacking_nothing());
    ctx.seams.engine = Arc::new(Reporting::absent());

    let command = down(&ctx, &command()).await;

    assert_eq!(command.last().map(String::as_str), Some("stop"));
    assert!(!command.contains(&"down".to_owned()), "{command:?}");
    assert!(ctx.carrying.taken().unasked);
}
