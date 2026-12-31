use super::*;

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
