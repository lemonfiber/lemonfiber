use super::{SharingCheck, CHECK};
use crate::config::credentials::ORDINALS_KEY;
use crate::config::store;
use crate::doctor::open_accounts::tests::{machine, said};
use crate::doctor::Check as _;

/// What the check says on a machine whose services hold `ordinals`, and the numbers it gives.
async fn found(tag: &str, ordinals: &str) -> (String, String) {
    let ctx = machine(&format!("sharing-{tag}"), None);
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    assert!(store::set(&env, ORDINALS_KEY, ordinals).is_ok());
    let check = ctx
        .stack
        .checked_manifest(ctx.today())
        .map(|manifest| SharingCheck::of(&crate::app::targets::fillers_here(&ctx, &manifest)));
    let Ok(check) = check else {
        return (String::new(), String::new());
    };
    let said = said(&check.run().await);
    assert_eq!(said.len(), 1);
    let words = said
        .into_iter()
        .find(|(name, _)| name == CHECK)
        .map(|(_, words)| words)
        .unwrap_or_default();
    (words, check.apart)
}

/// Both services are named, with the setting that gives each its own number.
#[tokio::test]
async fn two_services_whose_credentials_would_share_a_name_are_named_with_what_parts_them() {
    let (words, apart) = found(
        "both",
        "nzbhydra2@indexer.search=1,prowlarr@indexer.search=1",
    )
    .await;

    for said in ["CRED-12", "nzbhydra2", "prowlarr", "INDEXER_SEARCH_API_KEY"] {
        assert!(words.contains(said), "{said}: {words}");
    }
    assert!(words.contains(&format!("config set {ORDINALS_KEY} ")));
    assert_eq!(found("parted", &apart).await.0, "pass", "{apart}");
}
