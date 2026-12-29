use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::volumed::Volumed;

use super::{lying, readied, shown, starts, taken_down, unused, Mounting};
use crate::app::Ctx;
use crate::fence::{volume, Program, PROGRAM_HELD};
use crate::ports::docker::{EngineVolumes, Images};
use crate::ports::program::{Joined, Source};
use crate::test_support::Holds as _;

const FENCE: &str =
    "ghcr.io/lemonfiber/fence:0.20.0@sha256:9e1d000000000000000000000000000000000000000000000000000000000000";

/// An image a waiting service runs.
const RUN: &str =
    "lscr.io/linuxserver/client@sha256:aa1d000000000000000000000000000000000000000000000000000000000000";

/// A machine whose engine answers runs as `program`, images as `images` and volumes as
/// `volumes`; answers where the project is.
fn machine(
    name: &str,
    program: &Arc<Proving>,
    images: Arc<dyn Images>,
    volumes: &Arc<Volumed>,
) -> (Ctx, PathBuf) {
    let env = crate::test_support::env_without_password(name);
    let mut ctx = crate::test_support::a_context()
        .over(crate::test_support::embedded())
        .images(images)
        .engine_volumes(Arc::clone(volumes) as Arc<dyn EngineVolumes>)
        .build()
        .with_program(Arc::clone(program) as Arc<dyn crate::ports::program::Program>);
    ctx.settings.stack_dir = Some(env.with_file_name("data").join("stack"));
    ctx.settings.env_file = Some(env.to_path_buf());
    ctx = ctx.holding(env);
    let project = super::super::directory(&ctx).unwrap_or_default();
    (ctx, project)
}

/// The name of the volume of [`FENCE`] in `ctx`'s project.
fn named(ctx: &Ctx) -> String {
    volume(&ctx.settings.project, FENCE).unwrap_or_default()
}

/// What `project` keeps of the program.
fn kept(project: &std::path::Path) -> Option<String> {
    std::fs::read_to_string(project.join(PROGRAM_HELD)).ok()
}

/// The one image a waiting service runs, its configuration mounted at `/config`.
fn run() -> Mounting {
    mounting(RUN, &["/config"])
}

/// `image`, with something mounted at each of `paths` in it.
fn mounting(image: &str, paths: &[&str]) -> Mounting {
    let paths = paths.iter().map(|&path| path.to_owned()).collect();
    BTreeMap::from([(image.to_owned(), paths)])
}

#[tokio::test]
async fn the_volume_is_filled_by_the_engine_and_the_image_says_whether_it_is_whole() {
    let program = Proving::exiting(0, "held\n");
    let images = Pulled::holding(Vec::new());
    let (ctx, project) = machine("program-whole", &program, images, &Volumed::none());

    assert_eq!(readied(&ctx, &run(), Some(FENCE)).await, None);

    assert_eq!(kept(&project).as_deref(), Some(FENCE));
    let asked = program.asked();
    assert_eq!(asked.len(), 1);
    let run = asked.first().cloned();
    assert_eq!(
        run.as_ref()
            .map(|run| (run.args.clone(), run.network.clone())),
        Some((vec!["program".to_owned()], Joined::Nothing))
    );
    assert_eq!(run.as_ref().map(|run| run.cap_add.is_empty()), Some(true));
    let bound = run.and_then(|run| run.bound);
    assert_eq!(
        bound
            .as_ref()
            .map(|bound| (bound.target.as_str(), bound.read_only)),
        Some(("/lemonfiber", true))
    );
    assert_eq!(
        bound.map(|bound| bound.source),
        Some(Source::Volume {
            name: named(&ctx),
            project: ctx.settings.project.clone(),
            declared: "fence".to_owned(),
        })
    );
    assert_eq!(
        starts(&ctx).get(RUN).map(|start| start.entrypoint.clone()),
        Some(vec!["/init".to_owned()])
    );
}

#[tokio::test]
async fn half_a_program_is_taken_away_by_its_name_and_filled_again() {
    let name = volume("lemonfiber", FENCE).unwrap_or_default();
    let volumes = Volumed::holding(&[(name.as_str(), &[("fence", "half")]), ("another", &[])]);
    let program = Proving::beginning(
        vec![Proving::exited(1, "it is not this image's program\n")],
        Vec::new(),
        Proving::exited(0, "held\n"),
    );
    let images = Pulled::holding(Vec::new());
    let (mut ctx, project) = machine("program-half", &program, images, &volumes);
    ctx.settings.project = "lemonfiber".to_owned();

    assert_eq!(readied(&ctx, &run(), Some(FENCE)).await, None);

    assert_eq!(volumes.taken_away(), [name]);
    assert_eq!(program.asked().len(), 2);
    assert_eq!(kept(&project).as_deref(), Some(FENCE));
}

#[tokio::test]
async fn a_volume_that_stays_wrong_or_an_engine_that_does_not_answer_keeps_no_program() {
    for (index, program) in [
        Proving::exiting(1, "half\n"),
        Proving::overrunning("held\n"),
        Proving::unreachable(),
    ]
    .into_iter()
    .enumerate()
    {
        let images = Pulled::holding(Vec::new());
        let named = format!("program-wrong-{index}");
        let (ctx, project) = machine(&named, &program, images, &Volumed::none());
        let _ = std::fs::create_dir_all(&project);
        let _ = std::fs::write(project.join(PROGRAM_HELD), FENCE);

        assert!(readied(&ctx, &run(), Some(FENCE)).await.is_some());

        assert_eq!(kept(&project).as_deref(), Some(""));
        assert_eq!(shown(&ctx), Program::Unshown);
    }
}

#[tokio::test]
async fn a_program_no_volume_can_hold_is_said_with_why() {
    let untold = "ghcr.io/lemonfiber/fence:0.20.0";
    let program = Proving::exiting(1, "half\n");
    let images = Pulled::holding(Vec::new());
    let (ctx, _) = machine("program-untold", &program, images, &Volumed::none());

    let why = readied(&ctx, &run(), Some(untold)).await;

    assert!(why.is_some_and(|why| why.contains("pinned by no digest")));
    assert!(program.asked().is_empty());

    let name = volume("lemonfiber", FENCE).unwrap_or_default();
    let images = Pulled::holding(Vec::new());
    let held = Volumed::refusing(&[name.as_str()]);
    let (mut ctx, _) = machine("program-in-use", &program, images, &held);
    ctx.settings.project = "lemonfiber".to_owned();

    let why = readied(&ctx, &run(), Some(FENCE)).await.unwrap_or_default();

    assert!(why.contains("could not go") && why.contains("is in use"));
}

#[tokio::test]
async fn a_fence_image_too_old_to_wait_is_said_to_be_with_the_command_and_asked_once() {
    let program = Proving::exiting(2, "");
    let images = Pulled::holding(Vec::new());
    let volumes = Volumed::none();
    let (ctx, project) = machine("program-outdated", &program, images, &volumes);

    let why = readied(&ctx, &run(), Some(FENCE)).await.unwrap_or_default();

    assert!(why.contains("too old") && why.contains("lemonfiber update self"));
    assert_eq!(program.asked().len(), 1);
    assert!(volumes.taken_away().is_empty());
    let held = kept(&project).unwrap_or_default();
    assert_eq!(Program::read(&held, Some(FENCE)), Program::Outdated);
}

#[test]
fn what_was_kept_of_the_program_is_of_the_fence_it_was_kept_for() {
    for program in [Program::Held, Program::Unshown, Program::Outdated] {
        let held = program.kept(FENCE);
        assert_eq!(Program::read(&held, Some(FENCE)), program);
        assert_eq!(Program::read(&held, Some(RUN)), Program::Unshown);
        assert_eq!(Program::read(&held, None), Program::Unshown);
    }
}

#[tokio::test]
async fn an_image_whose_start_is_not_told_is_named_and_not_kept() {
    let program = Proving::exiting(0, "held\n");
    for (index, images) in [
        Pulled::startless(),
        Pulled::nameless(),
        Pulled::unreachable("no engine"),
    ]
    .into_iter()
    .enumerate()
    {
        let named = format!("start-untold-{index}");
        let (ctx, _) = machine(&named, &program, images, &Volumed::none());

        let why = readied(&ctx, &run(), Some(FENCE)).await;

        assert!(why.is_some_and(|why| why.contains(RUN)));
        assert!(starts(&ctx).is_empty());
    }
}

#[tokio::test]
async fn a_start_once_told_is_not_asked_for_again_and_goes_with_its_service() {
    let program = Proving::exiting(0, "held\n");
    let images = Pulled::holding(Vec::new());
    let (ctx, _) = machine("start-kept", &program, images, &Volumed::none());
    assert_eq!(readied(&ctx, &run(), Some(FENCE)).await, None);
    let ctx = ctx.with_images(Pulled::startless());

    assert_eq!(readied(&ctx, &run(), Some(FENCE)).await, None);
    assert!(starts(&ctx).contains_key(RUN));

    let other = mounting("another@sha256:1", &[]);
    assert!(readied(&ctx, &other, Some(FENCE)).await.is_some());
    assert!(!starts(&ctx).contains_key(RUN));
}

#[tokio::test]
async fn where_an_images_mounts_lie_is_kept_with_the_paths_asked_and_asked_again_for_another() {
    let program = Proving::exiting(0, "held\n");
    let images = Pulled::leading(&[("/config", "/lemonfiber")]);
    let (ctx, _) = machine("lying-kept", &program, images, &Volumed::none());
    let covering = |ctx: &Ctx| {
        run()
            .get(RUN)
            .and_then(|paths| lying(ctx).get(RUN)?.covering(paths).cloned())
            .map(|led| led.to)
    };

    assert_eq!(readied(&ctx, &run(), Some(FENCE)).await, None);
    assert_eq!(covering(&ctx).as_deref(), Some("/lemonfiber"));

    let ctx = ctx.with_images(Pulled::unlooked());
    assert_eq!(readied(&ctx, &run(), Some(FENCE)).await, None);
    assert_eq!(covering(&ctx).as_deref(), Some("/lemonfiber"));

    let more = mounting(RUN, &["/config", "/downloads"]);
    let why = readied(&ctx, &more, Some(FENCE)).await.unwrap_or_default();
    assert!(why.contains("comes to lie is not known"), "{why}");
    assert!(lying(&ctx).is_empty());
    assert!(starts(&ctx).contains_key(RUN));
}

#[tokio::test]
async fn nothing_is_asked_where_nothing_waits_or_a_rehearsal_runs() {
    let program = Proving::exiting(0, "held\n");
    let images = Pulled::holding(Vec::new());
    let (ctx, project) = machine("program-unasked", &program, images, &Volumed::none());

    assert_eq!(readied(&ctx, &BTreeMap::new(), Some(FENCE)).await, None);
    assert_eq!(readied(&ctx, &run(), None).await, None);
    let rehearsing = ctx.clone().rehearsing();
    assert_eq!(readied(&rehearsing, &run(), Some(FENCE)).await, None);

    assert!(program.asked().is_empty());
    assert_eq!(kept(&project), None);
}

#[tokio::test]
async fn an_earlier_fences_volume_goes_by_its_name_and_nothing_else_does() {
    let ours = lemonfiber_bundled::FENCE
        .and_then(|image| volume("lemonfiber", image))
        .unwrap_or_default();
    let earlier = "lemonfiber_fence-000000000000";
    let held: [(&str, &[(&str, &str)]); 4] = [
        (ours.as_str(), &[]),
        (earlier, &[]),
        ("lemonfiber_data", &[]),
        ("other_fence-000000000000", &[]),
    ];
    let program = Proving::exiting(0, "held\n");
    for down in [false, true] {
        let volumes = Volumed::holding(&held);
        let images = Pulled::holding(Vec::new());
        let named = format!("program-gone-{down}");
        let (mut ctx, _) = machine(&named, &program, images, &volumes);
        ctx.settings.project = "lemonfiber".to_owned();
        if down {
            taken_down(&ctx).await;
        } else {
            unused(&ctx).await;
        }

        let went = volumes.taken_away();
        assert!(went.contains(&earlier.to_owned()));
        assert_eq!(went.contains(&ours), down);
        assert_eq!(went.len(), if down { 2 } else { 1 });
    }
}
