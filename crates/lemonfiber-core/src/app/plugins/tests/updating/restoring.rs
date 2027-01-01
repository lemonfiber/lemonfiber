//! A restore over a machine whose update of a plugin was cut off: one of everything goes ahead
//! and leaves nothing for a later act to put back, and any other waits.

use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::support::Reporting;

use super::super::{journalled, record_of};
use super::cut_off::{stuck, untold};
use super::keeping::{EARLIER, archived, database, held, kept, machine, root, updated};
use crate::app::fixtures::{FakeArchive, archiving};
use crate::app::plugins::aside;
use crate::app::restore::{Consent, Kept, Restoration};
use crate::app::{Command, Ctx, Outcome, Restoring, dispatch};
use crate::archive::Fault;
use crate::error::Problem;
use crate::journal::Kind;
use crate::ports::docker::{Health, Lifecycle};

/// What the service held when the backup was taken.
const BACKED_UP: &str = "held by the backup";

/// `ctx` stopped, keeping its archives with `change` made to what holds them, and an archive of
/// everything beside it.
fn stopped(ctx: Ctx, change: impl FnOnce(&mut FakeArchive)) -> (Ctx, PathBuf) {
    let archive = record_of(&ctx).with_file_name("whole-backup");
    let service = archive.join("services/kiosk");
    assert!(std::fs::create_dir_all(&service).is_ok());
    assert!(std::fs::write(service.join("database.sqlite"), BACKED_UP).is_ok());
    let mut ctx = archived(ctx, change);
    ctx.settings.data_root = Some(PathBuf::from("/srv/media"));
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["kiosk"],
        Lifecycle::Exited,
        Health::None,
    ));
    (ctx, archive)
}

/// What restoring the archive at `from`, agreed to, came to.
async fn restored(ctx: &Ctx, from: PathBuf) -> Result<Restoration, Box<Problem>> {
    let restore = Command::Restore(Restoring {
        archive: Kept::At(from),
        repoint: false,
        consent: Consent::Standing,
    });
    match dispatch(restore, ctx).await? {
        Outcome::Restore(restoration) => Ok(restoration),
        other => unreachable!("a restore answers with its restoration, not {other:?}"),
    }
}

/// Whether the one thing kept beneath `ctx`'s root is what a restore set aside.
fn set_aside(ctx: &Ctx) -> bool {
    let kept = kept(ctx);
    kept.len() == 1 && kept.iter().all(|one| one.starts_with("kiosk.left-"))
}

/// A restore of everything goes ahead over an update that cannot be put back, its record there
/// or gone, says where what that update kept is now, and the next command leaves the restored
/// data alone.
#[tokio::test(start_paused = true)]
async fn the_next_command_leaves_what_a_whole_restore_put_back_alone() {
    for (name, recorded) in [("restored-over", true), ("restored-lost", false)] {
        let ctx = stuck(name).await;
        if !recorded {
            assert!(std::fs::remove_file(record_of(&ctx)).is_ok());
        }
        let (ctx, archive) = stopped(ctx, |_| ());

        let done = restored(&ctx, archive).await.ok().and_then(|one| one.done);

        let aside = done.map(|one| one.set_aside).unwrap_or_default();
        assert_eq!(aside.len(), 1, "{name}");
        assert!(
            aside
                .iter()
                .all(|one| one.plugin == "kiosk"
                    && PathBuf::from(&one.at).join("about.json").exists()),
            "{aside:?}"
        );
        assert!(set_aside(&ctx), "{:?}", kept(&ctx));
        assert_eq!(held(&ctx).as_deref(), Some(BACKED_UP));

        let mut next = ctx.clone();
        let heard = Arc::new(Heard::default());
        next.narrator = heard.clone();
        next.seams.engine = Arc::new(Reporting::holding(
            &["kiosk"],
            Lifecycle::Running,
            Health::Healthy,
        ));
        assert!(aside::mended(&next).await.is_ok());
        let _ = dispatch(
            Command::Up {
                forms: vec!["library".to_owned()],
                offer: None,
            },
            &next,
        )
        .await;
        aside::swept(&next);

        assert_eq!(held(&next).as_deref(), Some(BACKED_UP), "{name}");
        assert!(set_aside(&next), "{:?}", kept(&next));
        assert!(
            !heard
                .said()
                .iter()
                .any(|line| line.contains("is put back on")),
            "{:?}",
            heard.said()
        );
    }
}

/// A restore refused before it overwrote anything, or that failed half-way, leaves what the
/// update kept where it is, and the one that failed says where that is.
#[tokio::test(start_paused = true)]
async fn a_restore_that_does_not_land_leaves_what_was_kept_where_it_is() {
    let (mut ctx, archive) = stopped(stuck("restored-refused").await, |_| ());
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["kiosk"],
        Lifecycle::Running,
        Health::Healthy,
    ));
    let refused = restored(&ctx, archive).await.err();
    assert!(refused.is_some_and(|why| !why.meaning.contains("kiosk.coming")));
    assert_eq!(kept(&ctx), vec!["kiosk.coming"]);

    let (ctx, archive) = stopped(stuck("restored-half").await, |vault| {
        vault.extract = Err(Fault {
            committed: true,
            ..Fault::new("the disk is full")
        });
    });
    let failed = restored(&ctx, archive).await.err();
    assert!(
        failed
            .as_ref()
            .is_some_and(|why| why.meaning.contains("restore again")
                && why
                    .meaning
                    .contains(&root(&ctx).join("kiosk.coming").display().to_string())),
        "{failed:?}"
    );
    assert_eq!(kept(&ctx), vec!["kiosk.coming"]);
}

/// Where what was kept cannot be moved away, the restore says so rather than leaving the next
/// command to put it over the restored data unsaid.
#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn what_a_whole_restore_cannot_move_away_is_said() {
    use std::os::unix::fs::PermissionsExt as _;

    let (ctx, archive) = stopped(stuck("restored-unmoved").await, |_| ());
    let mode =
        |mode| std::fs::set_permissions(root(&ctx), std::fs::Permissions::from_mode(mode)).is_ok();
    assert!(mode(0o500));

    let refused = restored(&ctx, archive).await.err();

    assert!(mode(0o700));

    assert!(
        refused
            .as_ref()
            .is_some_and(|why| why.summary.contains("The backup is back")
                && why.meaning.contains("over the data just restored")),
        "{refused:?}"
    );
    assert_eq!(held(&ctx).as_deref(), Some(BACKED_UP));
}

/// A restore of one service waits for the update to be settled, and is refused where it cannot
/// be, with nothing unpacked.
#[tokio::test(start_paused = true)]
async fn a_restore_of_one_service_waits_for_the_update_to_be_settled() {
    let (ctx, archive) = stopped(stuck("restored-one").await, |_| ());
    let mut vault = FakeArchive::of_service("sonarr");
    vault.extract = Err(Fault::new("the disk is full"));
    let vault = Arc::new(vault);
    let ctx = ctx.with_archives(archiving(&vault));

    let refused = restored(&ctx, archive.clone()).await.err();

    assert_eq!(
        refused.map(|why| why.code.to_string()).as_deref(),
        Some("UPDATE-7")
    );
    assert!(!vault.extractions().contains(&archive));
    assert_eq!(kept(&ctx), vec!["kiosk.coming"]);
    assert_ne!(held(&ctx).as_deref(), Some(EARLIER));
}

/// A version kept from an update the change record does not hold, as after a restore of an
/// older one, cannot be undone and is taken away, whatever number of days is set.
#[tokio::test]
async fn a_version_whose_update_the_record_no_longer_holds_is_kept_no_longer() {
    for (name, days) in [("untold-history", None), ("untold-days", Some("30"))] {
        let ctx = machine(name).await;
        assert!(updated(&ctx, name).await.is_some());
        if let Some(days) = days {
            crate::test_support::settings_recorded(&ctx, &[("LEMONFIBER_PLUGIN_UNDO_DAYS", days)]);
        }
        let told = journalled(&ctx);
        let update = told
            .iter()
            .find(|change| matches!(change.kind, Kind::Updated { .. }));
        let Some(update) = update else {
            unreachable!("the update is on the record")
        };
        aside::swept(&ctx);
        assert_eq!(kept(&ctx), vec!["kiosk"], "{name}");

        untold(&ctx);

        let refused = crate::app::plugins::going_back::undone(&ctx, update).await;
        assert!(refused.is_err_and(|why| why.meaning.contains("is not kept")));
        assert!(database(&ctx).exists());
        aside::swept(&ctx);
        assert_eq!(kept(&ctx), Vec::<String>::new(), "{name}");
    }
}
