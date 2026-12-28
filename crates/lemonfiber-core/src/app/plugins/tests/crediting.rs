use super::*;

/// A recipe telling the stack's television curator something, carrying the credential
/// lemonfiber holds for it.
const TELLING: &str = r#"
[[recipe]]
id    = "tell"
title = "Tell Sonarr"
why   = "To say hello"

[[recipe.input]]
name   = "key"
origin = "credential-store"
of     = "sonarr"

[[recipe.step]]
id     = "status"
call   = { method = "GET", to = "sonarr", path = "/api/v3/system/status", headers = { X-Api-Key = "{{key}}" } }
expect = { status = 200 }

[[recipe.pair]]
value = "key"
to    = "sonarr"

[requires]
capabilities = ["recipe.run"]
"#;

/// The key [`TELLING`] carried to the curator, installed under `name` in a context the
/// published key `k3y` is recorded in and `prepared` leaves.
async fn told_with(name: &str, prepared: fn(&crate::app::Ctx)) -> Vec<String> {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let http = Fake::by_path(vec![
        (
            "/api/v1/libraries",
            lemonfiber_fixtures::http::Answer::reply(200, "[]"),
        ),
        (
            "/api/v3/system/status",
            lemonfiber_fixtures::http::Answer::reply(200, "{}"),
        ),
    ]);
    let ctx = proving(name, runner, http.clone());
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let key = crate::config::for_service("sonarr", crate::config::API_KEY_SUFFIX);
    crate::test_support::recorded_as(&env, &key, "k3y");
    prepared(&ctx);
    let plugin = source(name, &format!("{PROVING}{TELLING}"));
    let at = crate::plugin::Source::Path(plugin.to_path_buf());
    let asked = super::install(at, super::super::Consent::default());
    let install = report(answered(&ctx, asked).await).and_then(|one| one.install);
    assert_eq!(install.map(|one| one.recorded), Some(true));
    http.requests()
        .into_iter()
        .filter(|one| one.url.contains("/api/v3/system/status"))
        .flat_map(|one| one.headers)
        .filter(|(name, _)| name == "X-Api-Key")
        .map(|(_, value)| value)
        .collect()
}

/// A credential the credential store holds for a service of the stack's is the key
/// lemonfiber publishes for it, carried to that service.
#[tokio::test]
async fn a_credential_input_is_the_key_lemonfiber_publishes_for_its_service() {
    assert_eq!(told_with("credential", |_| {}).await, ["k3y"]);
}

/// Where a first-party part moved its own service in place of the stack's, the credential
/// is the key lemonfiber minted for it, which the adapter in front of it is handed too.
#[tokio::test]
async fn a_credential_input_of_a_moved_part_is_the_key_lemonfiber_minted_for_it() {
    let carried = told_with("credential-moved", |ctx| {
        crate::test_support::curators::TELEVISION.recorded(ctx);
        crate::test_support::curators::TELEVISION.minted(ctx, "minted-k3y");
    })
    .await;
    assert_eq!(carried, ["minted-k3y"]);
}

/// **Removing a plugin ends every grant of its services' credentials.** Another plugin
/// granted the removed service's key no longer holds the grant, and the removal names it
/// as ended, saying the plugin may still hold the credential and how to take it back.
#[tokio::test]
async fn removing_a_plugin_ends_every_grant_of_its_services_credentials() {
    let ctx = proving(
        "grant-ended",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("grant-ended", PROVING)).await),
        Some(1)
    );
    let grant = crate::plugin::Grant {
        credential: "PLUGIN_KOMGA_KOMGA_API_KEY".to_owned(),
        owner: crate::plugin::Owner::Service("komga".to_owned()),
        ..crate::test_support::a_grant()
    };
    let mut reader = crate::test_support::a_crossing_reader();
    reader.granted = vec![grant.clone()];
    let mut register = crate::app::plugins::read(&ctx).unwrap_or_default();
    assert!(register.record(reader).is_ok());
    let at = ctx
        .settings
        .env_file
        .as_deref()
        .map(|file| file.with_file_name(crate::config::paths::PLUGINS))
        .unwrap_or_default();
    assert!(std::fs::write(&at, serde_json::to_string(&register).unwrap_or_default()).is_ok());

    let gone = removal(removing(&ctx, "komga").await);

    assert!(
        gone.as_ref().is_some_and(|one| one.removed
            && one.ended
                == vec![crate::credential::Ended {
                    grant: crate::credential::Granted::of("reader", &grant),
                    held: true,
                    rotate: Some(
                        "lemonfiber credentials --rotate PLUGIN_KOMGA_KOMGA_API_KEY".to_owned()
                    ),
                }]),
        "{gone:?}"
    );
    assert_eq!(
        crate::app::plugins::read(&ctx)
            .ok()
            .and_then(|register| register.holds("reader").map(|one| one.granted.clone())),
        Some(Vec::new())
    );
}
