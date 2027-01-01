//! What a member may mint, see and revoke.

use super::*;

#[tokio::test]
async fn a_member_mints_only_a_key_scoped_to_themselves() {
    let (ctx, _) = a_machine("member-self", Some(ana()));
    allowing_members(&ctx);
    let ana = Minter::Member { id: "9".to_owned() };
    let someone = Minter::Member {
        id: "10".to_owned(),
    };
    for (scope, by) in [("read", &ana), ("act", &ana), ("member:ana", &someone)] {
        let refused = mint(&ctx, "k", scope, "mcp", by, None).await;
        assert!(
            refused.is_err_and(|problem| problem.code == NOT_FOR_YOURSELF),
            "{scope}"
        );
    }
    assert!(
        mint(&ctx, "anas", "member:ana", "mcp", &ana, None)
            .await
            .is_ok()
    );
    let listing = list(&ctx, &Minter::Operator).await;
    assert!(listing.is_ok_and(|listing| {
        listing
            .keys
            .iter()
            .any(|key| key.name == "anas" && key.member_minted)
    }));
}

#[tokio::test]
async fn a_member_revokes_only_a_key_scoped_to_themselves() {
    let (ctx, _) = a_machine("member-revoke", Some(ana()));
    assert!(
        mint(&ctx, "ha", "act", "home-assistant", &Minter::Operator, None)
            .await
            .is_ok()
    );
    let ana = Minter::Member { id: "9".to_owned() };
    // Somebody else's key is answered as no key at all, so a member learns nothing of
    // what else this machine holds.
    let refused = revoke(&ctx, "ha", &ana).await;
    assert!(
        refused.is_err_and(
            |problem| problem.code == NO_SUCH_KEY && !problem.meaning.contains("revoked")
        )
    );
    assert!(
        kept(&ctx)
            .named("ha")
            .is_some_and(|record| !record.is_revoked())
    );
}

#[tokio::test]
async fn a_member_mints_nothing_until_the_operator_allows_it() {
    let (ctx, heard) = a_machine("member-unallowed", Some(ana()));
    let ana = Minter::Member { id: "9".to_owned() };
    let refused = mint(&ctx, "anas", "member:ana", "mcp", &ana, None).await;
    assert!(refused.is_err_and(|problem| problem.code == MEMBERS_MAY_NOT_MINT));
    assert!(kept(&ctx).keys.is_empty());
    assert!(heard.said().is_empty());
    // The operator mints a member's key whatever the setting says.
    assert!(
        mint(
            &ctx,
            "for-ana",
            "member:ana",
            "mcp",
            &Minter::Operator,
            None
        )
        .await
        .is_ok()
    );
}

#[tokio::test]
async fn a_member_keeps_and_revokes_their_keys_after_the_setting_is_turned_off() {
    let (ctx, heard) = a_machine("member-turned-off", Some(ana()));
    allowing_members(&ctx);
    let ana = Minter::Member { id: "9".to_owned() };
    assert!(
        mint(&ctx, "anas", "member:ana", "mcp", &ana, None)
            .await
            .is_ok()
    );
    let Some(env) = ctx.settings.env_file.as_deref() else {
        unreachable!("a machine built here keeps its configuration somewhere")
    };
    assert!(crate::config::store::set(env, crate::config::MEMBER_KEYS_KEY, "off").is_ok());
    let again = mint(&ctx, "anas-two", "member:ana", "mcp", &ana, None).await;
    assert!(again.is_err_and(|problem| problem.code == MEMBERS_MAY_NOT_MINT));
    assert!(
        kept(&ctx)
            .named("anas")
            .is_some_and(|record| !record.is_revoked())
    );
    assert!(revoke(&ctx, "anas", &ana).await.is_ok());
    let summary = "The key named anas was revoked, with the scope member:ana".to_owned();
    assert!(heard.said().contains(&summary));
    assert!(journaled(&ctx).contains(&Kind::KeyRevoked {
        name: "anas".to_owned(),
        scope: "member:ana".to_owned(),
    }));
}

#[tokio::test]
async fn a_member_sees_only_their_own_keys_and_never_another_keys_name() {
    let (ctx, _) = a_machine("member-sees", Some(ana()));
    allowing_members(&ctx);
    assert!(
        mint(&ctx, "ha", "act", "home-assistant", &Minter::Operator, None)
            .await
            .is_ok()
    );
    let ana = Minter::Member { id: "9".to_owned() };
    assert!(
        mint(&ctx, "anas", "member:ana", "mcp", &ana, None)
            .await
            .is_ok()
    );
    let listing = list(&ctx, &ana).await;
    assert!(listing.is_ok_and(
        |listing| listing.keys.len() == 1 && listing.keys.iter().all(|key| key.name == "anas")
    ));
    let taken = mint(&ctx, "ha", "member:ana", "mcp", &ana, None).await;
    assert!(taken.is_err_and(|problem| problem.code == NAME_TAKEN
        && !problem.meaning.contains("act")
        && !problem.meaning.contains("minted")));
    let operator = list(&ctx, &Minter::Operator).await;
    assert!(operator.is_ok_and(|listing| {
        listing.keys.len() == 2
            && listing
                .keys
                .iter()
                .any(|key| key.name == "anas" && key.member_minted)
    }));
}
