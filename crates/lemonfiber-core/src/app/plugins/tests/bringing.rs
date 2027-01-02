//! What a plugin's service kept in a volume nobody named through an update, one that does not
//! hold, and a removal.

use lemonfiber_fixtures::handing::Handing;
use lemonfiber_fixtures::support::Reporting;
use lemonfiber_fixtures::volumed::Volumed;
use lemonfiber_ports::docker::{Health, Lifecycle};

use super::*;
use crate::app::fixtures::{FakeArchive, paths};
use crate::archive::{Archiving, Space};

/// The new version, which mounts a directory of its own where the old one had a volume.
fn mounting() -> String {
    next().replace(
        "[[proof]]",
        "[[service.mount]]\nfrom = \"library\"\nto = \"/library\"\n\n[[proof]]",
    )
}

/// The volume the books lie in.
fn volume() -> String {
    Volumed::given(1)
}

/// A machine with the old version installed, a book in its volume, its container doing
/// `lifecycle`, and `available` bytes free.
async fn keeping(
    name: &str,
    lifecycle: Lifecycle,
    available: u64,
) -> (Ctx, Arc<Recording>, Arc<Volumed>) {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = proving(name, runner.clone(), answering(200));
    let installed = installing(&ctx, &source(name, PROVING)).await;
    assert_eq!(counted(installed), Some(1));
    let volumes = Volumed::holding(&[(volume().as_str(), &[("Author/a.epub", "a book")])]);
    volumes.had("id-kiosk", &volume(), "/library");
    ctx.seams.engine = Arc::new(Reporting::holding(&["kiosk"], lifecycle, Health::None));
    ctx.seams.engine_volumes = volumes.clone();
    ctx.archives = Some(Archiving {
        paths: paths(),
        vault: Arc::new(FakeArchive {
            space: Ok(Space {
                needed: 0,
                available,
            }),
            ..FakeArchive::roomy()
        }),
    });
    (ctx, runner, volumes)
}

/// Where the book at `inside` of the mount tree is.
fn book(ctx: &Ctx, inside: &str) -> PathBuf {
    let stack = crate::app::project::directory(ctx).unwrap_or_default();
    crate::plugin::mount_tree(&stack, "kiosk")
        .join(inside)
        .join("Author/a.epub")
}

/// How often `runner` was told `verb`.
fn told(runner: &Recording, verb: &str) -> usize {
    let seen = runner.seen();
    seen.iter()
        .filter(|command| command.iter().any(|word| word == verb))
        .count()
}

#[tokio::test]
async fn an_update_brings_the_books_along_before_the_container_goes() {
    let (ctx, _, volumes) = keeping("bringing-held", Lifecycle::Exited, u64::MAX).await;

    let done = update(updating(&ctx, &source("bringing-held-next", &mounting())).await);

    assert_eq!(done.as_ref().map(|one| one.install.recorded), Some(true));
    let carried: Vec<(usize, u64)> = done
        .iter()
        .flat_map(|one| &one.carried_over.carried)
        .map(|one| (one.files, one.bytes))
        .collect();
    assert_eq!(carried, [(1, 6)]);
    let kept = std::fs::read_to_string(book(&ctx, "library"));
    assert_eq!(kept.ok().as_deref(), Some("a book"));
    assert!(document(&ctx).contains("library:/library"));
    assert!(volumes.handed_over().contains(&volume()));
}

#[tokio::test]
async fn an_update_that_does_not_hold_puts_the_old_version_back_on_the_books() {
    let (ctx, _, _) = keeping("bringing-back", Lifecycle::Exited, u64::MAX).await;
    let ctx = ctx.with_http(answering(503));

    let failed = update(updating(&ctx, &source("bringing-back-next", &mounting())).await);

    assert!(failed.as_ref().is_some_and(|one| one.restored.is_some()));
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    let kept = std::fs::read_to_string(book(&ctx, "library"));
    assert_eq!(kept.ok().as_deref(), Some("a book"));
    let now = document(&ctx);
    assert!(
        now.contains(PINNED) && now.contains("library:/library"),
        "{now}"
    );
    let register = crate::app::plugins::read(&ctx).unwrap_or_default();
    let mounts: Vec<String> = register
        .installed()
        .iter()
        .flat_map(|one| &one.services)
        .flat_map(|placed| &placed.fields.mount)
        .map(|mount| mount.to.clone())
        .collect();
    assert_eq!(mounts, ["/library"]);
}

#[tokio::test]
async fn an_update_without_room_for_the_books_is_refused_and_changes_nothing() {
    let (ctx, runner, _) = keeping("bringing-cramped", Lifecycle::Running, 256 * 1024 * 1024).await;
    let asked = source("bringing-cramped-asked", &mounting());
    let rehearsed = updating(&ctx.clone().rehearsing(), &asked).await;
    assert_eq!(refusal(rehearsed), "UPDATE-6");
    let before = document(&ctx);
    let removed = told(&runner, "rm");

    let stops = told(&runner, "stop");
    let refused = updating(&ctx, &source("bringing-cramped-next", &mounting())).await;

    let (code, said) = super::refused(refused);
    assert_eq!(code, "UPDATE-6");
    assert!(said.contains("Docker volume without a name"), "{said}");
    assert_eq!(told(&runner, "rm"), removed, "no container was taken off");
    assert_eq!(told(&runner, "stop"), stops, "nothing was stopped");
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(document(&ctx), before);
    assert!(!book(&ctx, "library").exists());
}

/// Where Docker does not say whether files lie in a volume, that is no answer that none do.
#[tokio::test]
async fn an_update_that_cannot_look_for_the_books_is_refused_and_changes_nothing() {
    let (mut ctx, runner, _) = keeping("bringing-silent", Lifecycle::Running, u64::MAX).await;
    ctx.seams.engine_volumes = Volumed::silent();
    let before = runner.seen().len();

    let refused = updating(&ctx, &source("bringing-silent-next", &mounting())).await;

    assert_eq!(refusal(refused), "PLUGIN-61");
    let seen = runner.seen();
    let mut since = seen.iter().skip(before);
    assert!(
        !since.any(|argv| argv.iter().any(|word| word == "stop" || word == "rm")),
        "{seen:?}"
    );
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
}

/// Files whose place is reached through a link are not carried, and the update is refused.
#[cfg(unix)]
#[tokio::test]
async fn an_update_whose_library_would_go_through_a_link_is_refused() {
    let (ctx, runner, _) = keeping("bringing-linked", Lifecycle::Running, u64::MAX).await;
    let outside = lemonfiber_fixtures::scratch::Scratch::new("bringing-linked-to");
    let library = book(&ctx, "library");
    let library = library.ancestors().nth(2).unwrap_or(&library);
    let above = library.parent().unwrap_or(library);
    assert!(std::fs::create_dir_all(above).is_ok());
    assert!(std::os::unix::fs::symlink(&outside, library).is_ok());

    let stops = told(&runner, "stop");
    let refused = updating(&ctx, &source("bringing-linked-next", &mounting())).await;

    assert_eq!(refusal(refused), "PLUGIN-61");
    assert_eq!(told(&runner, "stop"), stops, "nothing was stopped");
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert!(std::fs::read_dir(&outside).is_ok_and(|mut held| held.next().is_none()));
}

/// What the service finds its files by is named where the volume did not hold it, and not where
/// it did.
#[tokio::test]
async fn an_update_says_where_the_books_came_without_the_file_that_lists_them() {
    let indexed = |index: &str| {
        let from = "to = \"/library\"\n";
        mounting().replace(from, &format!("{from}index = \"{index}\"\n"))
    };
    for (name, index, lacks) in [
        ("bringing-unlisted", "metadata.db", Some("metadata.db")),
        ("bringing-listed", "Author/a.epub", None),
    ] {
        let (ctx, _, _) = keeping(name, Lifecycle::Exited, u64::MAX).await;

        let next = source(&format!("{name}-next"), &indexed(index));
        let done = update(updating(&ctx, &next).await);

        let said: Vec<Option<String>> = done
            .into_iter()
            .flat_map(|one| one.carried_over.carried)
            .map(|one| one.lacks)
            .collect();
        assert_eq!(said, [lacks.map(str::to_owned)], "{name}");
    }
}

#[tokio::test]
async fn a_removal_leaves_the_books_in_a_directory_named_after_where_they_were() {
    let (ctx, _, _) = keeping("bringing-removed", Lifecycle::Exited, u64::MAX).await;

    let done = removal(removing(&ctx, "kiosk").await);

    let to: Vec<String> = done
        .iter()
        .flat_map(|one| &one.carried_over.carried)
        .map(|one| one.to.clone())
        .collect();
    let library = book(&ctx, "library");
    assert!(library.exists());
    let named = library
        .ancestors()
        .nth(2)
        .map(|at| at.display().to_string());
    assert_eq!(to, Vec::from_iter(named));
}

#[tokio::test]
async fn a_removal_is_refused_where_the_books_cannot_come_along_unless_they_are_to_stay() {
    let (ctx, runner, _) = keeping("bringing-kept", Lifecycle::Exited, u64::MAX).await;
    let mut ctx = ctx;
    ctx.seams.trees = Handing::unpacking_nothing();
    let removed = told(&runner, "rm");

    let refused = removing(&ctx, "kiosk").await;

    let said = format!("{refused:?}");
    assert!(said.contains("--leave-volumes"), "{said}");
    assert_eq!(refusal(refused), "PLUGIN-61");
    assert_eq!(told(&runner, "rm"), removed);
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));

    let left = answered(
        &ctx,
        Asked::Remove {
            plugin: "kiosk".to_owned(),
            consent: crate::app::plugins::Consent::default(),
            leaves_volumes: true,
        },
    )
    .await;

    let left = removal(left);
    let named: Vec<String> = left
        .iter()
        .flat_map(|one| &one.carried_over.left)
        .map(|one| one.volume.clone())
        .collect();
    assert_eq!(named, [volume()]);
    assert_eq!(left.map(|one| one.removed), Some(true));
    assert!(!book(&ctx, "library").exists(), "nothing was copied");
}

#[tokio::test]
async fn a_removal_whose_place_for_the_books_holds_others_is_refused() {
    let (ctx, _, _) = keeping("bringing-occupied", Lifecycle::Exited, u64::MAX).await;
    let theirs = book(&ctx, "library");
    assert!(
        theirs
            .parent()
            .is_some_and(|above| std::fs::create_dir_all(above).is_ok())
    );
    assert!(std::fs::write(&theirs, "theirs").is_ok());

    let refused = removing(&ctx, "kiosk").await;

    assert_eq!(refusal(refused), "PLUGIN-61");
    let kept = std::fs::read_to_string(&theirs);
    assert_eq!(kept.ok().as_deref(), Some("theirs"));
}

#[tokio::test]
async fn an_update_that_mounts_nothing_there_hands_the_volume_to_the_new_container() {
    let (ctx, runner, volumes) = keeping("bringing-handed", Lifecycle::Exited, u64::MAX).await;
    volumes.declares("example.invalid/kiosk", "/library");
    let removed = told(&runner, "rm");

    let done = update(updating(&ctx, &source("bringing-handed-next", &next())).await);

    assert_eq!(done.as_ref().map(|one| one.install.recorded), Some(true));
    assert_eq!(told(&runner, "rm"), removed, "{:?}", runner.seen());
    assert!(told(&runner, "stop") > 0 && told(&runner, "--force-recreate") == 1);
    assert!(volumes.handed_over().is_empty(), "nothing was copied");
}

#[tokio::test]
async fn an_update_whose_image_makes_no_volume_there_leaves_the_books_in_the_services_tree() {
    let (ctx, _, volumes) = keeping("bringing-unhanded", Lifecycle::Exited, u64::MAX).await;

    let done = update(updating(&ctx, &source("bringing-unhanded-next", &next())).await);

    assert_eq!(done.map(|one| one.install.recorded), Some(true));
    assert!(volumes.handed_over().contains(&volume()));
    let kept = std::fs::read_to_string(book(&ctx, "library"));
    assert_eq!(kept.ok().as_deref(), Some("a book"));
}

#[tokio::test]
async fn a_removal_names_the_directory_it_leaves_the_books_in() {
    let (ctx, _, _) = keeping("bringing-spared", Lifecycle::Exited, u64::MAX).await;

    let done = removal(removing(&ctx, "kiosk").await);

    let kept: Vec<&str> = done
        .iter()
        .flat_map(|one| &one.spared)
        .map(|one| one.service.as_str())
        .collect();
    assert_eq!(kept, ["kiosk"]);
}

/// A machine as [`keeping`] has it, a service of the operator's overlay running in the network of
/// the plugin's and keeping in a volume of its own a file whose name climbs out of it, which keeps
/// the volume from being copied.
async fn housing(name: &str) -> (Ctx, Arc<Recording>) {
    let (mut ctx, runner, volumes) = keeping(name, Lifecycle::Running, u64::MAX).await;
    let overlay = project_of(&ctx).with_file_name("overlay.yml");
    let beside = "services:\n  reader:\n    image: reader:1\n    network_mode: \"service:kiosk\"\n";
    assert!(std::fs::write(&overlay, beside).is_ok());
    ctx.settings.overlays = vec![overlay];
    volumes.planted(&Volumed::given(2), "../../outside");
    volumes.had("id-reader", &Volumed::given(2), "/library");
    let engine = Reporting::holding(&["kiosk", "reader"], Lifecycle::Running, Health::None);
    ctx.seams.engine = Arc::new(engine.within("reader", "id-kiosk"));
    (ctx, runner)
}

#[tokio::test]
async fn an_update_under_a_service_whose_files_cannot_come_along_is_refused_before_it_starts() {
    let (ctx, runner) = housing("bringing-housed").await;
    let (removed, before) = (told(&runner, "rm"), document(&ctx));

    let stops = told(&runner, "stop");
    let refused = updating(&ctx, &source("bringing-housed-next", &next())).await;

    let said = refused.err().map(|problem| problem.summary);
    assert!(
        said.as_ref()
            .is_some_and(|said| said.contains("the files reader keeps could not come along")),
        "{said:?}"
    );
    assert_eq!(told(&runner, "rm"), removed, "no container was taken off");
    assert_eq!(told(&runner, "stop"), stops, "nothing was stopped");
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(document(&ctx), before);
}

#[tokio::test]
async fn one_that_ran_beside_what_an_act_replaced_and_is_off_is_started_again() {
    let (ctx, runner, _) = keeping("bringing-beside", Lifecycle::Running, u64::MAX).await;
    let ran = ["kiosk", "reader"].map(str::to_owned);
    ctx.carrying.ran_beside(&ran);
    let before = runner.seen().len();

    super::super::bringing_along::put_back(&ctx).await;

    let since: Vec<Vec<String>> = runner.seen().split_off(before);
    assert!(
        matches!(since.as_slice(), [one] if one.contains(&"restart".to_owned())
            && one.last().is_some_and(|last| last == "reader")
            && !one.contains(&"kiosk".to_owned())),
        "{since:?}"
    );
}

#[tokio::test]
async fn an_install_holds_and_names_another_service_that_was_left_out_beside_it() {
    let name = "bringing-left-out";
    let ctx = proving(
        name,
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    let held = source(name, PROVING);
    let from = crate::plugin::Source::Path(held.to_path_buf());
    let read = plugins(
        &ctx,
        &install(from.clone(), crate::app::plugins::Consent::default()),
    )
    .await;
    let read = read.unwrap_or_default();
    let approved = read
        .install
        .as_ref()
        .map(|one| one.would.asked(&crate::plugin::taking(&one.would)));
    let consent = crate::app::plugins::Consent {
        agreement: read.agreement,
        approved: approved.unwrap_or_default(),
        ..crate::app::plugins::Consent::default()
    };
    ctx.carrying.noted(crate::model::CarriedOver {
        left_out: vec![crate::model::LeftOut {
            service: "books".to_owned(),
            runs_on: false,
            wants: crate::model::Wanted::Files {
                why: "the disk is full".to_owned(),
                remedy: "Free 1 GiB".to_owned(),
            },
        }],
        ..crate::model::CarriedOver::default()
    });

    let done = plugins(&ctx, &install(from, consent))
        .await
        .unwrap_or_default();

    let install = done.install.as_ref();
    assert_eq!(install.map(|one| one.recorded), Some(true));
    assert!(install.is_some_and(|one| one.reversed.is_none()));
    let left: Vec<&str> = done
        .carried_over
        .left_out
        .iter()
        .map(|one| one.service.as_str())
        .collect();
    assert_eq!(left, ["books"]);
}

/// The version that was replaced, as it is on record.
fn on_record(ctx: &Ctx) -> Option<crate::plugin::Installed> {
    let register = crate::app::plugins::read(ctx).unwrap_or_default();
    register.installed().first().cloned()
}

/// Its containers come off for a reversal and the plugin stays installed: only its container
/// leads to the books, so that stays too, with its volume.
#[tokio::test]
async fn containers_that_come_off_leave_the_one_that_alone_leads_to_the_books() {
    let (ctx, runner, _) = keeping("bringing-off", Lifecycle::Exited, u64::MAX).await;
    let stack = crate::app::project::directory(&ctx).unwrap_or_default();
    let removed = told(&runner, "rm");

    let stays = match on_record(&ctx) {
        Some(one) => crate::app::plugins::before_it_comes_off(&ctx, &one, &stack).await,
        None => Ok(()),
    };

    let said = stays.err().unwrap_or_default();
    assert!(said.contains("only its container leads to"), "{said}");
    assert_eq!(told(&runner, "rm"), removed);
}

/// The newer image makes no volume where the books are, so they come along into the service's
/// own tree, which its version mounts nowhere. The older version comes back with that mounted
/// where its volume was: it sees every book.
#[tokio::test]
async fn an_update_put_back_gives_the_old_version_the_books_no_version_mounts() {
    let (ctx, _, _) = keeping("bringing-unseen", Lifecycle::Exited, u64::MAX).await;
    let ctx = ctx.with_http(answering(503));

    let failed = update(updating(&ctx, &source("bringing-unseen-next", &next())).await);

    assert!(
        failed
            .as_ref()
            .and_then(|one| one.restored.as_ref())
            .is_some_and(|back| back.placed),
        "{failed:?}"
    );
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    let now = document(&ctx);
    assert!(
        now.contains(PINNED) && now.contains("/library:/library"),
        "{now}"
    );
    let kept = std::fs::read_to_string(book(&ctx, "library"));
    assert_eq!(kept.ok().as_deref(), Some("a book"));
    let mounts: Vec<String> = on_record(&ctx)
        .iter()
        .flat_map(|one| &one.services)
        .flat_map(|placed| &placed.fields.mount)
        .map(|mount| mount.to.clone())
        .collect();
    assert_eq!(mounts, ["/library"]);
}

/// The volume lay inside the data mount, where a version is given none of its own: the older one
/// is not put on without the books, which stay where they were copied to.
#[tokio::test]
async fn an_old_version_that_could_not_see_the_books_is_not_put_on() {
    let (ctx, _, volumes) = keeping("bringing-unseeable", Lifecycle::Exited, u64::MAX).await;
    volumes.had("id-kiosk", &volume(), "/data/books");
    let ctx = ctx.with_http(answering(503));

    let failed = update(updating(&ctx, &source("bringing-unseeable-next", &next())).await);

    let back = failed.as_ref().and_then(|one| one.restored.as_ref());
    assert!(back.is_some_and(|back| !back.placed), "{failed:?}");
    let said = format!("{failed:?}");
    assert!(said.contains("would start without the files in"), "{said}");
    let kept = std::fs::read_to_string(book(&ctx, "data/books"));
    assert_eq!(kept.ok().as_deref(), Some("a book"));
}
