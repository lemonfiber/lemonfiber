//! What people put in a directory of a service since an update: there whichever way the version
//! before it comes back.

use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::support::{Recording, Reporting, spoke};
use lemonfiber_fixtures::volumed::Volumed;

use super::super::{
    PINNED, REPINNED, answering, document, next, on, source, stack_of, update, updating,
};
use super::keeping::{
    EARLIER, NEWER, archived, cut_off_before_the_record, held, kept, machine, made, root,
};
use super::undoing::{identified, last, why};
use crate::app::Ctx;
use crate::app::plugins::aside;
use crate::app::plugins::tests::undo;
use crate::archive::Fault;
use crate::ports::docker::{Health, Lifecycle};

/// The newer version, which mounts a directory people put things in.
fn shelving() -> String {
    mounting("spared = true\n")
}

/// The newer version, which `says` of the directory it mounts whose files lie there.
fn mounting(says: &str) -> String {
    let mount = format!("[[service.mount]]\nfrom = \"library\"\nto = \"/library\"\n{says}");
    next().replace("[[proof]]", &format!("{mount}\n[[proof]]"))
}

/// Where the book `name` is.
fn book(ctx: &Ctx, name: &str) -> PathBuf {
    let own = crate::plugin::mount_tree(&stack_of(ctx), "kiosk");
    own.join("library/Author").join(name)
}

/// Put the book `name` in the library.
fn added(ctx: &Ctx, name: &str) {
    let at = book(ctx, name);
    assert!(std::fs::create_dir_all(at.parent().unwrap_or(&at)).is_ok());
    assert!(std::fs::write(at, name).is_ok());
}

/// Whether each of `names` is in the library as it was put there.
fn has(ctx: &Ctx, names: &[&str]) -> bool {
    let whole = |name: &&str| std::fs::read_to_string(book(ctx, name)).is_ok_and(|it| it == **name);
    names.iter().all(whole)
}

/// What an update to the version with the library came to.
async fn shelved(ctx: &Ctx, name: &str) -> Option<bool> {
    moved_to(ctx, name, &shelving()).await
}

/// Whether an update to `version` holds.
async fn moved_to(ctx: &Ctx, name: &str, version: &str) -> Option<bool> {
    let done = update(updating(ctx, &source(&format!("{name}-next"), version)).await);
    done.map(|one| one.install.recorded)
}

/// A machine updated to the version that `says` whose files lie in its library, with one there.
async fn saying(name: &str, says: &str) -> Ctx {
    let ctx = machine(name).await;
    assert_eq!(moved_to(&ctx, name, &mounting(says)).await, Some(true));
    added(&ctx, "one.epub");
    identified(ctx)
}

/// Each sentence `back` says beyond what went back.
fn noted(back: &crate::app::putting_back::Reversal) -> Vec<String> {
    back.noted.iter().map(|one| one.because.why()).collect()
}

/// A machine updated to the version with the library, a book put in it since.
async fn shelf(name: &str) -> Ctx {
    let ctx = machine(name).await;
    assert_eq!(shelved(&ctx, name).await, Some(true));
    added(&ctx, "one.epub");
    identified(ctx)
}

#[tokio::test]
async fn an_undo_and_the_undo_of_it_leave_every_book_where_it_was_put() {
    let ctx = shelf("sparing-undone").await;

    let back = undo(&ctx, last(&ctx)).await.unwrap_or_default();

    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    assert!(!made(&ctx).exists());
    assert!(has(&ctx, &["one.epub"]));
    let now = document(&ctx);
    assert!(
        now.contains(PINNED) && now.contains("library:/library"),
        "{now}"
    );
    let said: Vec<String> = back.noted.iter().map(|one| one.because.why()).collect();
    assert!(
        said.iter().any(|why| why.contains("stays as it is")
            && why.contains("1 file,")
            && why.contains("may be missing in it until it is set again")
            && why.contains("1.2.0 starts on it as 1.3.0 left it")),
        "{said:?}"
    );

    added(&ctx, "two.epub");
    let again = undo(&ctx, last(&ctx)).await;

    assert!(again.is_ok(), "{again:?}");
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
    assert!(document(&ctx).contains(REPINNED));
    assert!(has(&ctx, &["one.epub", "two.epub"]));
}

#[tokio::test]
async fn an_undo_that_does_not_hold_leaves_every_book_where_it_was_put() {
    let ctx = shelf("sparing-unproved").await.with_http(answering(503));

    let refused = undo(&ctx, last(&ctx)).await.err();

    assert!(refused.is_some());
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
    assert!(has(&ctx, &["one.epub"]));
}

/// Refused halfway, with neither version's data back in its place, and settled by the next act.
#[tokio::test]
async fn an_undo_stopped_halfway_leaves_every_book_where_it_was_put() {
    let ctx = archived(shelf("sparing-halfway").await, |vault| {
        vault.extract = Err(Fault::new("the disk is full"));
    });

    let said = why(undo(&ctx, last(&ctx)).await.err());

    assert!(said.contains("the disk is full"), "{said}");
    assert!(has(&ctx, &["one.epub"]));

    let ctx = archived(ctx, |_| ());
    let mended = aside::mended(&ctx).await;
    assert!(mended.is_ok(), "{mended:?}");
    assert!(has(&ctx, &["one.epub"]));
    let tree = stack_of(&ctx).join("mounts");
    let left: Vec<_> = std::fs::read_dir(tree)
        .into_iter()
        .flatten()
        .flatten()
        .map(|one| one.file_name())
        .collect();
    assert_eq!(left, ["kiosk"]);
}

#[tokio::test]
async fn an_update_cut_off_and_put_back_leaves_every_book_where_it_was_put() {
    let ctx = shelf("sparing-cut-off").await;
    cut_off_before_the_record(&ctx, Some(""));

    let mended = aside::mended(&ctx).await;

    assert!(mended.is_ok(), "{mended:?}");
    let left = kept(&ctx);
    assert!(
        matches!(left.as_slice(), [one] if one.starts_with("kiosk.left-")),
        "{left:?}"
    );
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    assert!(has(&ctx, &["one.epub"]));
}

#[tokio::test]
async fn an_update_that_does_not_hold_leaves_every_book_where_it_was_put() {
    let ctx = shelf("sparing-failed").await;
    assert!(undo(&ctx, last(&ctx)).await.is_ok());
    added(&ctx, "two.epub");
    let ctx = ctx.with_http(answering(503));

    assert_eq!(shelved(&ctx, "sparing-failed").await, Some(false));

    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    assert!(has(&ctx, &["one.epub", "two.epub"]));
    assert!(document(&ctx).contains("library:/library"));
}

/// With no room to unpack the older data beside the newer, nothing stops, on a rehearsal as on
/// the undo itself, and what is said names how much is needed and how much is free.
#[tokio::test]
async fn an_undo_without_room_is_refused_before_anything_stops() {
    let mut ctx = archived(shelf("sparing-roomless").await, |vault| {
        vault.space = Ok(crate::archive::Space {
            needed: 1 << 30,
            available: 1 << 30,
        });
    });
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    ctx.seams.runner = runner.clone();

    for ctx in [ctx.clone().rehearsing(), ctx.clone()] {
        let refused = undo(&ctx, last(&ctx)).await.err();
        assert_eq!(
            refused.as_ref().map(|one| one.code.to_string()).as_deref(),
            Some("UPDATE-6")
        );
        let said = why(refused);
        assert!(said.contains("1.0 GiB free"), "{said}");
        assert!(said.contains("Nothing was stopped"), "{said}");
    }

    let stopping =
        |command: &Vec<String>| command.iter().any(|word| word == "rm" || word == "stop");
    assert!(!runner.seen().iter().any(stopping));
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert!(has(&ctx, &["one.epub"]));
}

/// Which directories people put things in cannot be read, so nothing is put over any of them.
#[tokio::test]
async fn an_undo_is_refused_where_what_people_put_in_is_not_known() {
    let ctx = shelf("sparing-unread").await;
    let record = crate::app::project::sparing::kept_at(&ctx).unwrap_or_default();
    assert!(std::fs::write(record, "not a record").is_ok());

    let refused = undo(&ctx, last(&ctx)).await.err();

    assert!(refused.is_some());
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert!(has(&ctx, &["one.epub"]));
}

/// What the service keeps for itself goes back with its version, is named by what it is before
/// anything stops, and comes back where the undo is undone.
#[tokio::test]
async fn an_undo_puts_back_what_is_the_services_own_and_names_it() {
    let ctx = saying("sparing-state", "state = \"its index\"\n").await;
    let names = |said: &[String]| {
        said.iter().any(|why| {
            why.contains("its index, in") && why.contains("set aside until this is undone")
        })
    };

    let rehearsed = undo(&ctx.clone().rehearsing(), last(&ctx)).await;
    assert!(names(&noted(&rehearsed.unwrap_or_default())));
    assert!(has(&ctx, &["one.epub"]));

    let back = undo(&ctx, last(&ctx)).await.unwrap_or_default();
    assert!(names(&noted(&back)), "{back:?}");
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert!(!has(&ctx, &["one.epub"]));

    assert!(undo(&ctx, last(&ctx)).await.is_ok());
    assert!(has(&ctx, &["one.epub"]));
}

/// Where no version says whose files lie in a directory, an undo leaves them and names it, and
/// one that does not hold says that this may be why, and what helps.
#[tokio::test]
async fn an_undo_leaves_what_nobody_says_whose_it_is_and_says_so() {
    let ctx = saying("sparing-unsaid", "").await;
    let unproved = ctx.clone().with_http(answering(503));

    let refused = undo(&unproved, last(&ctx)).await.err();

    let ways: Vec<String> = refused
        .iter()
        .flat_map(|one| &one.remedies)
        .map(|way| way.action.clone())
        .collect();
    assert!(
        ways.iter()
            .any(|way| way.contains("update kiosk to a version that says whose files lie there")),
        "{ways:?}"
    );
    let said = why(refused);
    assert!(said.contains("does not say whose files lie in"), "{said}");
    assert!(has(&ctx, &["one.epub"]));

    let back = undo(&ctx, last(&ctx)).await.unwrap_or_default();
    let said = noted(&back);
    assert!(
        said.iter()
            .any(|why| why.contains("neither version says whether people put files there")),
        "{said:?}"
    );
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    assert!(has(&ctx, &["one.epub"]));
}

/// An update that does not hold puts back what lay there before it, and deletes nothing of what
/// it finds there: that is put aside, and the report says from where and to where.
#[tokio::test]
async fn a_failed_update_puts_what_nobody_says_whose_it_is_aside() {
    let ctx = saying("sparing-unsaid-failed", "").await;
    let later = mounting("")
        .replace("1.3.0", "1.4.0")
        .replace(REPINNED, PINNED);
    let mut ctx = ctx.with_http(answering(503));
    let (at, project) = (book(&ctx, "one.epub"), super::super::project_of(&ctx));
    ctx.seams.runner = Arc::new(Recording::answering(Ok(spoke(""))).on("up", move || {
        if std::fs::read_to_string(&project).is_ok_and(|text| text.contains(PINNED)) {
            let _ = std::fs::write(&at, "carried forward");
            let _ = std::fs::write(at.with_file_name("since.epub"), "since");
        }
    }));

    let next = source("sparing-unsaid-failed-next", &later);
    let failed = update(updating(&ctx, &next).await);

    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert!(has(&ctx, &["one.epub"]) && !book(&ctx, "since.epub").exists());
    let tree = stack_of(&ctx).join("mounts");
    let kept: Vec<PathBuf> = std::fs::read_dir(tree)
        .into_iter()
        .flatten()
        .flatten()
        .map(|one| one.path())
        .filter(|one| one.to_string_lossy().contains("kiosk.kept-"))
        .collect();
    assert_eq!(kept.len(), 1, "{kept:?}");
    let library = kept.first().cloned().unwrap_or_default().join("library");
    for (name, text) in [("one.epub", "carried forward"), ("since.epub", "since")] {
        let held = std::fs::read_to_string(library.join("Author").join(name));
        assert_eq!(held.ok().as_deref(), Some(text));
    }
    let said: Vec<String> = failed
        .into_iter()
        .filter_map(|one| one.install.reversed)
        .flat_map(|back| noted(&back))
        .collect();
    assert!(
        said.iter()
            .any(|why| why.contains("is not deleted")
                && why.contains(&library.display().to_string())),
        "{said:?}"
    );
}

/// What is the service's own by its manifest is put aside nowhere where an update does not hold.
#[tokio::test]
async fn a_failed_update_puts_nothing_of_the_services_own_aside() {
    let ctx = saying("sparing-own-failed", "state = \"its index\"\n").await;
    let later = mounting("state = \"its index\"\n")
        .replace("1.3.0", "1.4.0")
        .replace(REPINNED, PINNED);
    let ctx = ctx.with_http(answering(503));

    assert_eq!(
        moved_to(&ctx, "sparing-own-failed", &later).await,
        Some(false)
    );

    assert!(has(&ctx, &["one.epub"]));
    let held = std::fs::read_dir(stack_of(&ctx).join("mounts"));
    let held: Vec<_> = held.into_iter().flatten().flatten().collect();
    assert_eq!(held.len(), 1, "{held:?}");
}

/// Every place the lines `said` name what was put aside of `library`, with what is in it.
fn put_aside(ctx: &Ctx, said: &[String]) -> Vec<PathBuf> {
    let tree = stack_of(ctx).join("mounts");
    let held = std::fs::read_dir(tree).into_iter().flatten().flatten();
    held.map(|one| one.path())
        .filter(|one| one.to_string_lossy().contains(".kept-"))
        .map(|one| one.join("library"))
        .filter(|at| {
            at.exists()
                && said
                    .iter()
                    .any(|line| line.contains(&at.display().to_string()))
        })
        .collect()
}

/// An update cut off before the newer version came on, or one of which that cannot be told, is
/// put back with what lies in a directory nobody says whose it is put aside where the report
/// says.
#[tokio::test]
async fn a_cut_off_update_deletes_nothing_nobody_says_whose_it_is() {
    for (name, mark) in [
        ("sparing-cut-before", None),
        ("sparing-cut-after", Some("")),
        ("sparing-cut-unread", Some("unread")),
    ] {
        let mut ctx = saying(name, "").await;
        cut_off_before_the_record(&ctx, mark);
        if mark == Some("unread") {
            let at = root(&ctx).join("kiosk.coming/came-on");
            assert!(std::fs::remove_file(&at).is_ok() && std::fs::create_dir(&at).is_ok());
        }
        let heard = Arc::new(Heard::default());
        ctx.narrator = heard.clone();

        let mended = aside::mended(&ctx).await;

        assert!(mended.is_ok(), "{name}: {mended:?}");
        assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"), "{name}");
        let said = heard.said();
        let put = put_aside(&ctx, &said);
        assert_eq!(put.len(), 1, "{name}: {said:?}");
        let held = put.iter().map(|at| at.join("Author/one.epub"));
        assert!(held.into_iter().all(|at| at.is_file()), "{name}");
        let is_unread = said.iter().any(|line| line.contains("cannot be read from"));
        assert_eq!(is_unread, mark == Some("unread"), "{name}: {said:?}");
    }
}

/// A machine whose service kept a book in a volume nobody named, updated to a version whose
/// image makes none there and that mounts nothing in its place.
async fn unhoused(name: &str) -> Ctx {
    let mut ctx = machine(name).await;
    let volume = Volumed::given(1);
    let volumes = Volumed::holding(&[(volume.as_str(), &[("Author/one.epub", "one.epub")])]);
    volumes.had("id-kiosk", &volume, "/library");
    ctx.seams.engine_volumes = volumes;
    ctx.seams.trees = lemonfiber_fixtures::handing::Handing::willing();
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["kiosk"],
        Lifecycle::Exited,
        Health::None,
    ));
    assert_eq!(moved_to(&ctx, name, &next()).await, Some(true));
    ctx.seams.engine_volumes = Volumed::none();
    identified(ctx)
}

/// The version that comes back reads the books where its volume was, and the undo says nothing
/// else.
#[tokio::test]
async fn an_undo_gives_the_old_version_the_books_no_version_mounts() {
    let ctx = unhoused("sparing-unhoused").await;
    assert!(has(&ctx, &["one.epub"]));
    assert!(!document(&ctx).contains(":/library"));

    let back = undo(&ctx, last(&ctx)).await;

    assert!(back.is_ok(), "{back:?}");
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    let now = document(&ctx);
    assert!(
        now.contains(PINNED) && now.contains("library:/library"),
        "{now}"
    );
    assert!(has(&ctx, &["one.epub"]));
    let said = noted(&back.unwrap_or_default());
    assert!(
        !said.iter().any(|why| why.contains("does not read it")),
        "{said:?}"
    );
}

/// What was put aside before stays at an undo, and is named.
#[tokio::test]
async fn an_undo_leaves_what_was_put_aside_before() {
    let ctx = shelf("sparing-aside").await;
    let earlier = book(&ctx, "one.epub")
        .parent()
        .and_then(|at| at.parent())
        .map(|at| at.with_file_name("library.kept-5"));
    let earlier = earlier.unwrap_or_default();
    assert!(std::fs::create_dir_all(&earlier).is_ok());
    assert!(std::fs::write(earlier.join("old.epub"), "old").is_ok());

    let back = undo(&ctx, last(&ctx)).await.unwrap_or_default();

    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    let old = std::fs::read_to_string(earlier.join("old.epub"));
    assert_eq!(old.ok().as_deref(), Some("old"));
    let said = noted(&back);
    let named = earlier.display().to_string();
    assert!(
        said.iter()
            .any(|why| why.contains(&named) && why.contains("put aside before")),
        "{said:?}"
    );
}

/// Files were carried into the library. Where a version calls it the service's own state, that
/// holds: it goes back with the version and what came since is kept with the other one. Where
/// one says people put files there, or none says it, every file stays.
#[tokio::test]
async fn a_library_that_was_carried_goes_back_only_where_a_version_calls_it_its_own() {
    for (name, says, stays) in [
        ("sparing-carried-state", "state = \"its index\"\n", false),
        ("sparing-carried-spared", "spared = true\n", true),
        ("sparing-carried-unsaid", "", true),
    ] {
        let ctx = saying(name, says).await;
        let library = crate::plugin::mount_tree(&stack_of(&ctx), "kiosk").join("library");
        let noted = crate::app::project::sparing::noted(&ctx, std::slice::from_ref(&library));
        assert!(noted.is_ok(), "{noted:?}");

        assert!(undo(&ctx, last(&ctx)).await.is_ok(), "{name}");
        assert_eq!(has(&ctx, &["one.epub"]), stays, "{name}");

        assert!(undo(&ctx, last(&ctx)).await.is_ok(), "{name}");
        assert!(has(&ctx, &["one.epub"]), "{name}: nothing was deleted");
    }
}

/// The newer version mounts a directory nobody says anything of and lets nobody into it, and
/// does not hold. What it left there is set aside unread, the doctor names it, and it is among
/// what an uninstall of the configuration leaves, and says so.
#[cfg(unix)]
#[tokio::test]
async fn a_directory_that_lets_nobody_in_outlives_the_update_and_the_configuration() {
    use std::os::unix::fs::PermissionsExt as _;

    use crate::app::command::Removing;
    use crate::uninstall::Tier;

    let mode = |at: &std::path::Path, mode| {
        std::fs::set_permissions(at, std::fs::Permissions::from_mode(mode)).is_ok()
    };
    let mut ctx = machine("sparing-unread").await.with_http(answering(503));
    let (project, library) = (
        crate::app::plugins::tests::project_of(&ctx),
        crate::plugin::mount_tree(&stack_of(&ctx), "kiosk").join("library"),
    );
    ctx.seams.runner = Arc::new(Recording::answering(Ok(spoke(""))).on("up", move || {
        if std::fs::read_to_string(&project).is_ok_and(|text| text.contains(REPINNED)) {
            let _ = std::fs::create_dir_all(&library);
            let _ = std::fs::write(library.join("index"), NEWER);
            let _ = mode(&library, 0o000);
        }
    }));

    let _ = moved_to(&ctx, "sparing-unread", &mounting("")).await;

    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    let put = crate::app::project::sparing::put_aside(&ctx).unwrap_or_default();
    let aside: Vec<PathBuf> = put.into_iter().map(|one| one.at).collect();
    assert_eq!(aside.len(), 1, "{aside:?}");
    let aside = aside.first().cloned().unwrap_or_default();

    let asked = Removing::surveying(Tier::Configuration);
    let read = crate::uninstall::run::uninstall(&ctx, asked).await;
    let standing = crate::app::project::sparing::standing(&ctx);
    assert_eq!(standing.ok(), Some(vec![aside.clone()]), "{read:?}");
    let items = read.map(|one| one.manifest.items).unwrap_or_default();
    let named = items
        .iter()
        .find(|one| one.name.contains(&aside.display().to_string()));
    assert!(named.is_some_and(|one| one.kept.is_some()), "{items:?}");
    let held = [aside.clone(), aside.join("library")];
    for at in &held {
        let _ = mode(at, 0o700);
    }
    let mut files = held
        .iter()
        .map(|at| std::fs::read_to_string(at.join("index")).ok());
    assert!(files.any(|one| one.as_deref() == Some(NEWER)), "{held:?}");
}

/// A directory neither version mounts stays at an undo, and is said not to be read.
#[tokio::test]
async fn an_undo_says_which_directory_the_old_version_does_not_read() {
    let ctx = shelf("sparing-unmounted").await;
    let other = crate::plugin::mount_tree(&stack_of(&ctx), "kiosk").join("covers");
    assert!(std::fs::create_dir_all(&other).is_ok());
    assert!(std::fs::write(other.join("a.jpg"), "a cover").is_ok());
    let noting = crate::app::project::sparing::noted(&ctx, std::slice::from_ref(&other));
    assert!(noting.is_ok(), "{noting:?}");

    let back = undo(&ctx, last(&ctx)).await.unwrap_or_default();

    let said = noted(&back);
    let named = other.display().to_string();
    let about = said.iter().find(|why| why.contains(&named));
    assert!(
        about.is_some_and(|why| why.contains("does not read it")),
        "{said:?}"
    );
    assert!(other.join("a.jpg").exists());
}
