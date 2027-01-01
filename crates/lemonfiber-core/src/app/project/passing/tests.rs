use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::ports::Chance;
use lemonfiber_fixtures::registered::{ELSEWHERE, REVISION, Registered};
use lemonfiber_ports::registry::{Image, Tagged};

use crate::app::Ctx;
use crate::config::{REACH_REGISTRY_KEY, Reaching};
use crate::pass::{File, Key, PINNED, Paths, SERVICE};
use crate::stack::RUNNING;
use crate::test_support::Holds as _;

const DIGEST: &str = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945";

/// A machine running the stack this build carries, asking `registry` what it publishes,
/// its guard taken out where not `guarded`; answers where the project is.
fn machine(name: &str, registry: &Arc<Registered>, guarded: bool) -> (Ctx, PathBuf) {
    machine_with(name, registry, guarded, &[])
}

/// The same, with a plugin's service under each of `also` installed beside the stack.
fn machine_with(
    name: &str,
    registry: &Arc<Registered>,
    guarded: bool,
    also: &[&str],
) -> (Ctx, PathBuf) {
    let env = crate::test_support::env_without_password(name);
    let stack = if guarded {
        crate::test_support::embedded()
    } else {
        let unguarded = env.with_file_name("unguarded");
        lemonfiber_fixtures::stack::manifest_without(&unguarded, "door");
        crate::stack::Source::External(Box::leak(unguarded.into_boxed_path()))
    };
    let mut ctx = crate::test_support::a_context()
        .over(stack)
        .build()
        .with_registry(Arc::clone(registry) as Arc<dyn lemonfiber_ports::registry::Registry>);
    ctx.settings.stack_dir = Some(env.with_file_name("data").join("stack"));
    ctx.settings.env_file = Some(env.to_path_buf());
    ctx = ctx.holding(env);
    let mut register = crate::plugin::Register::empty();
    for id in also {
        let service = crate::test_support::a_placed(id, &[], None);
        assert!(
            register
                .record(crate::test_support::an_installed("other", vec![service]))
                .is_ok()
        );
    }
    assert!(
        crate::app::record::keep(crate::app::plugins::kept_at(&ctx).as_deref(), &register).is_ok()
    );
    let project = super::super::directory(&ctx).unwrap_or_default();
    (ctx, project)
}

async fn readied(ctx: &Ctx) -> Option<String> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    super::readied(ctx, &manifest).await
}

fn held(project: &Path, file: File) -> Option<String> {
    std::fs::read_to_string(project.join("config").join(SERVICE).join(file.name())).ok()
}

#[tokio::test]
async fn a_guard_pins_this_releases_image_and_makes_the_pass_services_files() {
    let registry = Registered::publishing(DIGEST);
    let (ctx, project) = machine("pass-pinned", &registry, true);

    assert_eq!(readied(&ctx).await, None);

    let pin = crate::pass::pin(RUNNING, DIGEST);
    assert_eq!(
        std::fs::read_to_string(project.join(PINNED)).ok(),
        Some(crate::pass::held(&pin, REVISION))
    );
    assert_eq!(super::super::pinned(&ctx), Some(pin));
    assert_eq!(registry.asked(), vec![Tagged::new(crate::IMAGE, RUNNING)]);
    assert_eq!(registry.inspected(), vec![Image::new(crate::IMAGE, DIGEST)]);
    assert!(held(&project, File::Key).is_some_and(|text| Key::read(&text).is_ok()));
    assert_eq!(
        held(&project, File::Paths),
        Some(Paths::of(Vec::new(), Vec::new()).written())
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(project.join("config").join(SERVICE).join(File::Key.name()))
            .map(|metadata| metadata.permissions().mode() & 0o777)
            .ok();
        assert_eq!(mode, Some(0o600));
    }
}

#[tokio::test]
async fn a_pin_and_a_key_already_held_are_kept() {
    let registry = Registered::publishing(DIGEST);
    let (ctx, project) = machine("pass-kept", &registry, true);
    assert_eq!(readied(&ctx).await, None);
    let key = held(&project, File::Key);

    assert_eq!(readied(&ctx).await, None);

    assert_eq!(registry.asked().len(), 1, "a held pin was asked for again");
    assert_eq!(
        held(&project, File::Key),
        key,
        "a key that reads was replaced"
    );
}

#[tokio::test]
async fn a_key_that_does_not_read_is_made_again() {
    let registry = Registered::publishing(DIGEST);
    let (ctx, project) = machine("pass-rekeyed", &registry, true);
    assert_eq!(readied(&ctx).await, None);
    let key = project.join("config").join(SERVICE).join(File::Key.name());
    assert!(std::fs::write(&key, "not a key\n").is_ok());

    assert_eq!(readied(&ctx).await, None);

    assert!(held(&project, File::Key).is_some_and(|text| Key::read(&text).is_ok()));
}

#[tokio::test]
async fn a_pin_of_another_release_is_asked_again() {
    let registry = Registered::publishing(DIGEST);
    let (ctx, project) = machine("pass-another", &registry, true);
    let _ = std::fs::create_dir_all(&project);
    assert!(std::fs::write(project.join(PINNED), crate::pass::pin("0.0.1", DIGEST)).is_ok());
    assert_eq!(super::super::pinned(&ctx), None);

    assert_eq!(readied(&ctx).await, None);

    assert_eq!(registry.asked().len(), 1);
    assert_eq!(
        super::super::pinned(&ctx),
        Some(crate::pass::pin(RUNNING, DIGEST))
    );
}

#[tokio::test]
async fn an_image_built_from_another_commit_leaves_the_pass_service_out_and_says_so() {
    let registry = Registered::revised(DIGEST, Ok(Some(ELSEWHERE)));
    let (ctx, project) = machine("pass-another-build", &registry, true);

    let said = readied(&ctx).await.unwrap_or_default();

    assert!(
        said.contains(&format!("is built from {ELSEWHERE}")),
        "{said}"
    );
    assert!(
        said.contains(&format!("this build from {REVISION}")),
        "{said}"
    );
    assert!(
        said.contains("no image of this build is published"),
        "{said}"
    );
    assert!(!project.join(PINNED).exists());
    assert_eq!(held(&project, File::Key), None);
}

#[tokio::test]
async fn an_image_naming_no_commit_leaves_the_pass_service_out_and_says_so() {
    let registry = Registered::revised(DIGEST, Ok(None));
    let (ctx, project) = machine("pass-unrevised", &registry, true);

    let said = readied(&ctx).await.unwrap_or_default();

    assert!(said.contains("names no commit it was built from"), "{said}");
    assert!(said.contains(RUNNING), "{said}");
    assert!(!project.join(PINNED).exists());
}

#[tokio::test]
async fn a_build_naming_no_commit_asks_nothing_leaves_the_pass_service_out_and_says_so() {
    let registry = Registered::publishing(DIGEST);
    let (mut ctx, project) = machine("pass-uncommitted", &registry, true);
    ctx.built_from = None;

    let said = readied(&ctx).await.unwrap_or_default();

    assert!(
        said.contains("this build names no commit it was made from"),
        "{said}"
    );
    assert!(registry.asked().is_empty());
    assert!(!project.join(PINNED).exists());
}

#[tokio::test]
async fn an_image_whose_commit_cannot_be_read_leaves_the_pass_service_out_and_says_why() {
    let registry = Registered::revised(DIGEST, Err("its manifest names no configuration"));
    let (ctx, project) = machine("pass-unreadable-revision", &registry, true);

    let said = readied(&ctx).await.unwrap_or_default();

    assert!(said.contains("could not be pinned"), "{said}");
    assert!(said.contains("names no configuration"), "{said}");
    assert!(!project.join(PINNED).exists());
}

#[tokio::test]
async fn a_pin_kept_by_a_build_of_another_commit_is_asked_again() {
    let registry = Registered::revised(DIGEST, Ok(Some(ELSEWHERE)));
    let (ctx, project) = machine("pass-kept-elsewhere", &registry, true);
    let _ = std::fs::create_dir_all(&project);
    let pin = crate::pass::pin(RUNNING, DIGEST);
    assert!(std::fs::write(project.join(PINNED), crate::pass::held(&pin, ELSEWHERE)).is_ok());
    assert_eq!(super::super::pinned(&ctx), None);

    let said = readied(&ctx).await.unwrap_or_default();

    assert!(
        said.contains("no image of this build is published"),
        "{said}"
    );
    assert_eq!(registry.asked().len(), 1);
    assert_eq!(super::super::pinned(&ctx), None);
}

#[tokio::test]
async fn a_stack_with_no_guard_pins_and_makes_nothing() {
    let registry = Registered::publishing(DIGEST);
    let (ctx, project) = machine("pass-unguarded", &registry, false);

    assert_eq!(readied(&ctx).await, None);

    assert!(registry.asked().is_empty());
    assert!(!project.join(PINNED).exists());
    assert!(!project.join("config").join(SERVICE).exists());
}

#[tokio::test]
async fn a_release_with_no_published_image_leaves_the_pass_service_out_and_says_so() {
    let registry = Registered::unpublished();
    let (ctx, project) = machine("pass-unpublished", &registry, true);

    let said = readied(&ctx).await.unwrap_or_default();

    assert!(said.contains("no image of lemonfiber"), "{said}");
    assert!(said.contains(RUNNING), "{said}");
    assert!(!project.join(PINNED).exists());
    assert_eq!(held(&project, File::Key), None);
}

#[tokio::test]
async fn a_registry_out_of_reach_leaves_the_pass_service_out_and_says_why() {
    let registry = Registered::unreachable("connection refused");
    let (ctx, project) = machine("pass-unreachable", &registry, true);

    let said = readied(&ctx).await.unwrap_or_default();

    assert!(said.contains("could not be pinned"), "{said}");
    assert!(said.contains("connection refused"), "{said}");
    assert!(!project.join(PINNED).exists());
}

#[tokio::test]
async fn fetching_images_switched_off_asks_nothing_and_says_so() {
    let registry = Registered::publishing(DIGEST);
    let (mut ctx, project) = machine("pass-offline", &registry, true);
    ctx.settings.reaching = Reaching::without(REACH_REGISTRY_KEY);

    let said = readied(&ctx).await.unwrap_or_default();

    assert!(said.contains("switched off"), "{said}");
    assert!(registry.asked().is_empty());
    assert!(!project.join(PINNED).exists());
}

#[tokio::test]
async fn no_randomness_makes_no_key_and_says_so() {
    let registry = Registered::publishing(DIGEST);
    let (ctx, project) = machine("pass-unkeyed", &registry, true);
    let ctx = ctx.with_random(Arc::new(Chance::exactly(None)));

    let said = readied(&ctx).await.unwrap_or_default();

    assert!(said.contains("randomness"), "{said}");
    assert_eq!(held(&project, File::Key), None);
    assert!(
        !project.join(PINNED).exists(),
        "a pin was kept with no key beside it"
    );
}

#[tokio::test]
async fn a_service_holding_the_pass_services_id_leaves_it_out_and_makes_nothing() {
    let registry = Registered::publishing(DIGEST);
    let (ctx, project) = machine_with("pass-taken", &registry, true, &[SERVICE]);

    let said = readied(&ctx).await.unwrap_or_default();

    assert!(said.contains("named pass"), "{said}");
    assert!(registry.asked().is_empty());
    assert!(!project.join(PINNED).exists());
    assert_eq!(held(&project, File::Key), None);
}

#[tokio::test]
async fn a_registry_answering_no_digest_leaves_the_pass_service_out_and_says_so() {
    let registry = Registered::publishing("latest");
    let (ctx, project) = machine("pass-undigested", &registry, true);

    let said = readied(&ctx).await.unwrap_or_default();

    assert!(said.contains("named latest"), "{said}");
    assert!(said.contains("which is no digest"), "{said}");
    assert!(!project.join(PINNED).exists());
    assert_eq!(held(&project, File::Key), None);
}

/// Put a directory holding a file where `path` is written, so no write lands there.
fn blocked(path: &Path) {
    assert!(std::fs::create_dir_all(path.join("held")).is_ok());
}

#[tokio::test]
async fn a_pin_that_cannot_be_written_says_why_and_is_asked_again() {
    let registry = Registered::publishing(DIGEST);
    let (ctx, project) = machine("pass-unpinnable", &registry, true);
    blocked(&project.join(PINNED));

    let said = readied(&ctx).await.unwrap_or_default();

    assert!(said.contains(PINNED), "{said}");
    assert_eq!(super::super::pinned(&ctx), None);
    assert!(held(&project, File::Key).is_some_and(|text| Key::read(&text).is_ok()));
}

#[tokio::test]
async fn a_key_that_cannot_be_written_says_why_and_pins_nothing() {
    let registry = Registered::publishing(DIGEST);
    let (ctx, project) = machine("pass-unwritable-key", &registry, true);
    blocked(&project.join("config").join(SERVICE).join(File::Key.name()));

    let said = readied(&ctx).await.unwrap_or_default();

    assert!(said.contains(File::Key.name()), "{said}");
    assert!(!project.join(PINNED).exists());
    assert_eq!(held(&project, File::Paths), None);
}

#[tokio::test]
async fn live_paths_that_cannot_be_written_say_why_and_pin_nothing() {
    let registry = Registered::publishing(DIGEST);
    let (ctx, project) = machine("pass-unwritable-live", &registry, true);
    blocked(
        &project
            .join("config")
            .join(SERVICE)
            .join(File::Paths.name()),
    );

    let said = readied(&ctx).await.unwrap_or_default();

    assert!(said.contains(File::Paths.name()), "{said}");
    assert!(!project.join(PINNED).exists());
    assert!(held(&project, File::Key).is_some_and(|text| Key::read(&text).is_ok()));
}

/// A renewal is kept where the pass service reads it, under the member it was issued to,
/// with the key the project keeps for it; a renewal that lapsed is forgotten at the next, and a
/// leaver's at once.
#[tokio::test]
async fn a_renewal_is_kept_for_the_pass_service_and_a_lapsed_or_leavers_one_forgotten() {
    let registry = Registered::publishing(DIGEST);
    let (ctx, project) = machine("pass-renewed", &registry, true);
    assert_eq!(readied(&ctx).await, None);
    let Some(key) = super::key(&ctx) else {
        unreachable!("the project keeps a key once the pass service is readied");
    };
    let renewals = || {
        held(&project, File::Renewals)
            .and_then(|text| crate::pass::Renewals::read(&text).ok())
            .map(|read| read.passes)
            .unwrap_or_default()
    };
    let now = ctx.seconds();

    let lapsing = key.issued("ls1", "a7f3", now);
    assert!(super::renewed(&ctx, &[lapsing], "a7f3", now));
    let lasting = key.issued("ls2", "a7f3", now);
    assert!(super::renewed(&ctx, &[lasting], "a7f3", now + 600));
    let theirs = key.issued("ls3", "b8e4", now);
    assert!(super::renewed(&ctx, &[theirs], "b8e4", now + 600));
    assert_eq!(renewals().len(), 2);

    super::unrenewed(&ctx, "b8e4");
    let kept = renewals();
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert!(
        kept.values()
            .all(|renewed| renewed.member == "a7f3" && renewed.lapses == now + 600)
    );
}

/// With no project there is no key and nowhere to keep a renewal.
#[test]
fn with_no_project_there_is_no_key_and_no_renewal_is_kept() {
    let ctx = crate::test_support::a_context()
        .over(crate::test_support::embedded())
        .build();
    assert!(super::super::directory(&ctx).is_none());
    assert!(super::key(&ctx).is_none());
    assert!(!super::renewed(&ctx, &[], "a7f3", 1));
}
