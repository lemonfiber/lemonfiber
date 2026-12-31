use super::*;
use crate::app::targets::connected::Reach;

/// A restore of everything names what lemonfiber made at a server it does not run, before it
/// writes the only list of it over and once it has.
#[tokio::test]
async fn a_restore_names_what_stays_at_the_operators_own_server_before_its_list_goes() {
    let dir = scratch("restore-connected");
    let vault = Arc::new(FakeArchive::holding(CURRENT, SCHEMA));
    let mut ctx = rooted_at(&dir, "/srv/media", &vault);
    ctx.settings.env_file = Some(Paths::at(&dir, &dir).env_file());
    let bare = run(&ctx, &kept(), false, &Consent::List).await;
    assert_eq!(bare.ok().and_then(|said| said.elsewhere), None);
    crate::test_support::connected_as(&ctx, "media-upstream");

    for (consent, done) in [(Consent::List, false), (Consent::Standing, true)] {
        let said = run(&ctx, &kept(), false, &consent).await;
        let said = said.map(|said| (said.done.is_some(), said.elsewhere.map(|left| left.what)));
        assert!(
            matches!(&said, Ok((did, Some(what)))
                if *did == done && what.contains("lemonfiber-a1b2c3")),
            "{said:?}"
        );
    }
}

/// The context of a machine whose record of a connection holds `here`, or nothing, and the one
/// thing its backup puts back: a connection that stood when it was taken.
fn holding(named: &str, here: Option<&str>, extract: Result<(), Fault>) -> Ctx {
    let dir = scratch(named);
    let mut ctx = rooted_at(
        &dir,
        "/srv/media",
        &Arc::new(FakeArchive::holding(CURRENT, SCHEMA)),
    );
    ctx.settings.env_file = Some(Paths::at(&dir, &dir).env_file());
    crate::test_support::connected_as(&ctx, "media-upstream");
    let at = Paths::at(&dir, &dir).connected();
    let stood = std::fs::read_to_string(&at).unwrap_or_default();
    assert!(!stood.is_empty());
    let left = match here {
        Some(here) => std::fs::write(&at, here),
        None => std::fs::remove_file(&at),
    };
    assert!(left.is_ok());
    assert_eq!(crate::connecting::run::ended(&ctx), here.is_some());
    let vault = Arc::new(FakeArchive {
        putting: vec![(at, stood)],
        extract,
        ..FakeArchive::holding(CURRENT, SCHEMA)
    });
    ctx.with_archives(Archiving {
        paths: Paths::at(&dir, &dir),
        vault,
    })
    .holding(dir)
}

/// Whether the connection of `ctx` stands as one that is left; nothing where none is recorded.
fn left(ctx: &Ctx) -> Option<bool> {
    let connected = crate::app::targets::connected::recorded(ctx).ok().flatten();
    connected.map(|one| one.returning && one.reach == Reach::Apart)
}

/// A connection ended since the backup does not stand again, also where the restore fails once
/// it wrote something; one this machine never ended is put back as it was.
#[tokio::test]
async fn a_connection_ended_since_the_backup_does_not_stand_again() {
    let ctx = holding("restore-ended", Some("null"), Ok(()));
    assert!(run(&ctx, &kept(), false, &Consent::Standing).await.is_ok());
    assert_eq!(left(&ctx), Some(true));

    let cut_off = Err(Fault::new("disk full").once_committed());
    let ctx = holding("restore-ended-cut-off", Some("null"), cut_off);
    assert!(run(&ctx, &kept(), false, &Consent::Standing).await.is_err());
    assert_eq!(left(&ctx), Some(true));

    let ctx = holding("restore-never-ended", None, Ok(()));
    assert!(run(&ctx, &kept(), false, &Consent::Standing).await.is_ok());
    assert_eq!(left(&ctx), Some(false));
}
