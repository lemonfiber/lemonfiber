use std::path::{Path, PathBuf};

use lemonfiber_fixtures::scratch::Scratch;

use super::{alone, clean_up, holds_only, is_ours, left, lifted, places, unseen, MARK, RECORD};
use crate::app::Ctx;

/// `text` in the file at `path`, with each directory above it.
fn write(path: &Path, text: &str) {
    let _ = path.parent().map(std::fs::create_dir_all);
    assert!(std::fs::write(path, text).is_ok(), "{}", path.display());
}

/// A directory holding a stack that mounts a directory of each kind for a service, and a run
/// over it.
fn stack(name: &str) -> (Scratch, PathBuf, Ctx) {
    let scratch = Scratch::named(name);
    let stack = scratch.path().join("stack");
    write(&stack.join("config/sonarr/config.xml"), "sonarr");
    write(
        &stack.join("config/sonarr.replaced/config.xml"),
        "a switch's own",
    );
    write(&stack.join("mounts/caddy/site/Caddyfile"), "respond ok");
    let mut ctx = crate::test_support::a_context().build();
    ctx.stack = crate::stack::Source::External(Box::leak(stack.clone().into_boxed_path()));
    (scratch, stack, ctx)
}

/// `places`, as text.
fn named(places: impl IntoIterator<Item = PathBuf>) -> Vec<String> {
    let mut named: Vec<String> = places
        .into_iter()
        .map(|place| place.display().to_string())
        .collect();
    named.sort();
    named
}

#[test]
fn each_directory_the_project_mounts_for_a_service_is_a_place_and_the_library_is_none() {
    let (_scratch, stack, ctx) = stack("in-place-mounted");
    write(&stack.join("mounts/caddy/unmounted/file"), "x");
    write(
        &stack.join(crate::project::FILE),
        "services:\n  caddy:\n    volumes:\n      - /srv/media:/data\n      \
         - ./config/caddy:/config\n      - ./mounts/caddy/site:/site\n      \
         - ./mounts/../../outside:/outside\n",
    );
    write(&stack.join("../outside/file"), "x");

    assert_eq!(
        named(places(&ctx, &stack)),
        ["config/sonarr", "mounts/caddy/site"]
    );
}

#[test]
fn with_no_project_to_read_each_directory_beneath_a_services_mount_tree_is_a_place() {
    let (_scratch, stack, ctx) = stack("in-place-unread");

    assert_eq!(
        named(places(&ctx, &stack)),
        ["config/sonarr", "mounts/caddy/site"]
    );
}

#[test]
fn a_file_says_what_it_is_and_which_command_ends_it_and_goes_again() {
    let (_scratch, stack, ctx) = stack("in-place-round");
    let places = places(&ctx, &stack);
    assert!(std::fs::remove_dir_all(&stack).is_ok());

    let came = left(&stack, &places, "lemonfiber");

    assert!(came.iter().all(|(_, outcome)| outcome.is_ok()), "{came:?}");
    let file = stack.join("config/sonarr");
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    assert!(text.starts_with(MARK), "{text}");
    assert!(text.contains(&clean_up("lemonfiber")), "{text}");
    assert!(is_ours(&file) && alone(&stack) && holds_only(&stack.join("mounts/caddy")));
    assert_eq!(super::places(&ctx, &stack), places);
    let again = left(&stack, &places, "lemonfiber");
    assert!(
        again.iter().all(|(_, outcome)| outcome.is_ok()),
        "{again:?}"
    );

    let gone = lifted(&stack);

    assert_eq!(gone.places, places);
    assert!(gone.others.is_empty());
    assert!(!stack.exists());
}

#[test]
fn what_is_in_a_place_instead_stays_and_is_named() {
    let (_scratch, stack, ctx) = stack("in-place-others");
    let places = places(&ctx, &stack);
    assert!(std::fs::remove_dir_all(&stack).is_ok());
    let _ = left(&stack, &places, "lemonfiber");
    let (theirs, made) = (stack.join("config/sonarr"), stack.join("mounts/caddy/site"));
    write(&theirs, "the operator's own");
    assert!(std::fs::remove_file(&made).is_ok() && std::fs::create_dir(&made).is_ok());
    assert!(!alone(&stack));

    let gone = lifted(&stack);

    assert!(gone.places.is_empty());
    assert_eq!(gone.others, [theirs.clone(), made.clone()]);
    assert!(theirs.is_file() && made.is_dir());
    assert!(!stack.join(RECORD).exists());
    assert_eq!(lifted(&stack), super::Lifted::default());
}

#[test]
fn a_place_something_is_in_already_and_a_stack_that_cannot_be_written_are_named() {
    let (_scratch, stack, ctx) = stack("in-place-refused");
    let places = places(&ctx, &stack);

    let came = left(&stack, &places, "lemonfiber");
    assert_eq!(came.len(), 2);
    assert!(came.iter().all(|(_, outcome)| outcome.is_err()), "{came:?}");
    assert!(stack.join("config/sonarr/config.xml").exists());

    let file = stack.join("config/sonarr/config.xml");
    let came = left(&file, &places, "lemonfiber");
    assert_eq!(came.len(), 1);
    assert!(came.iter().all(|(_, outcome)| outcome.is_err()), "{came:?}");
}

#[cfg(unix)]
#[test]
fn a_file_that_will_not_go_is_named_and_asked_about_again() {
    use std::os::unix::fs::PermissionsExt as _;
    let (_scratch, stack, ctx) = stack("in-place-stuck");
    let places = places(&ctx, &stack);
    assert!(std::fs::remove_dir_all(&stack).is_ok());
    let _ = left(&stack, &places, "lemonfiber");
    let within = stack.join("config");
    let mode = |mode| {
        let set = std::fs::set_permissions(&within, std::fs::Permissions::from_mode(mode));
        assert!(set.is_ok());
    };

    mode(0o500);
    let refused = lifted(&stack);
    mode(0o700);

    assert_eq!(refused.others, [within.join("sonarr")]);
    assert_eq!(named(lifted(&stack).places), ["config/sonarr"]);
}

/// The command names the project and nothing that could take a volume, and holds no character a
/// shell reads as anything but itself.
#[test]
fn the_command_that_removes_the_containers_takes_no_volume_and_reads_alike_in_every_shell() {
    let said = unseen("lemonfiber").clean_up;

    assert!(said.contains("--project-name lemonfiber down"), "{said}");
    assert!(!said.contains(" -v") && !said.contains("volume") && !said.contains("prune"));
    let is_plain = |one: char| one.is_ascii_alphanumeric() || one == '-' || one == ' ';
    assert!(said.chars().all(is_plain), "{said}");
}
