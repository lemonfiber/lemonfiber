use crate::keys::{Claim, Secret};
use crate::test_support::a_context;

#[test]
fn a_secret_is_withheld_from_the_moment_it_is_made() {
    let ctx = a_context().build();
    let token = ctx.minting(crate::secret::generate);
    assert_eq!(token.map(|token| vec![token]), Some(ctx.withheld.certain()));

    let ctx = a_context().build();
    let key = ctx.minting(Secret::mint);
    let claim = ctx.minting(Claim::mint);
    let held = ctx.withheld.certain();
    assert!(key.is_some_and(|key| held.iter().any(|one| one == key.as_str())));
    assert!(claim.is_some_and(|claim| held.iter().any(|one| one == claim.as_str())));
}

#[test]
fn where_none_is_made_none_is_withheld() {
    let ctx = a_context().build();
    assert!(ctx.minting(|_| None::<String>).is_none());
    assert!(ctx.withheld.certain().is_empty());
}
