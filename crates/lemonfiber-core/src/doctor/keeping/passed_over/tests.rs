use super::{PassedOverCheck, CHECK};
use crate::config::store;
use crate::doctor::open_accounts::tests::{machine, said};
use crate::doctor::Check as _;

/// Each setting in the file that is not in force is named by itself, with the command that sets
/// it. A file whose settings are all read passes.
#[tokio::test]
async fn a_setting_typed_into_the_file_is_named_with_what_sets_it() {
    let ctx = machine("passed-over", None);
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    assert!(store::set(&env, "TZ", "Europe/Amsterdam").is_ok());
    let check = PassedOverCheck::new(ctx);
    assert_eq!(
        said(&check.run().await),
        [(CHECK.to_owned(), "pass".to_owned())]
    );

    assert!(store::set(&env, "VPN_COUNTRIES", "Sweden").is_ok());
    assert!(store::set(&env, "DOMAIN", "home.example").is_ok());

    let every = said(&check.run().await);

    let names: Vec<&str> = every.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "config.passed-over.VPN_COUNTRIES",
            "config.passed-over.DOMAIN"
        ]
    );
    for (said, command) in every.iter().zip([
        "lemonfiber settings set gluetun:countries=",
        "lemonfiber settings set domain=",
    ]) {
        assert!(said.1.contains("SETTING-17") && said.1.contains(command));
        assert!(!said.1.contains("Sweden") && !said.1.contains("home.example"));
    }
}
