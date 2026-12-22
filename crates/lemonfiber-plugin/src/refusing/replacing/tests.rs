use super::super::tests::{names, said, INSTALLABLE};

const SERVICE: &str = "[[service]]\nid          = \"komga\"";

const PORT: &str = "port        = 25600";

const HOSTNAME: &str = "hostname        = \"comics\"";

/// The fixture with its service taken over as `id`, published on `port`, with `added`
/// after its id.
fn taken_over(id: &str, port: u16, added: &str) -> String {
    INSTALLABLE
        .replace(
            SERVICE,
            &format!("[[service]]\nid          = \"{id}\"\n{added}"),
        )
        .replace(PORT, &format!("port        = {port}"))
}

/// What validation says of the fixture's service taken over as `id` on `port`.
fn standing_in(id: &str, port: u16, added: &str) -> Vec<String> {
    said(&taken_over(id, port, added))
}

/// What validation says of the fixture's service replacing seerr, proxied at `hostname`.
fn seerr_at(hostname: &str) -> Vec<String> {
    said(
        &taken_over("seerr", 25600, "replaces    = \"seerr\"")
            .replace(HOSTNAME, &format!("hostname        = \"{hostname}\"")),
    )
}

#[test]
fn a_service_replacing_the_stack_service_it_is_named_as_takes_its_id_and_port() {
    let said = standing_in("jellyfin", 8095, "replaces    = \"jellyfin\"");
    assert!(!names(&said, &["service jellyfin.id"]), "got: {said:?}");
    assert!(!names(&said, &["service jellyfin.port"]), "got: {said:?}");
    assert!(
        !names(&said, &["service jellyfin.replaces"]),
        "got: {said:?}"
    );
}

#[test]
fn a_service_naming_another_than_itself_is_refused_and_still_collides() {
    let said = standing_in("jellyfin", 8095, "replaces    = \"seerr\"");
    assert!(
        names(&said, &["service jellyfin.replaces", "seerr", "its own"]),
        "got: {said:?}"
    );
    assert!(names(&said, &["service jellyfin.id"]), "got: {said:?}");
    assert!(names(&said, &["service jellyfin.port"]), "got: {said:?}");
}

#[test]
fn a_service_replacing_what_the_stack_does_not_ship_is_refused() {
    let said = standing_in("komga", 25600, "replaces    = \"komga\"");
    assert!(
        names(
            &said,
            &["service komga.replaces", "komga", "does not declare"]
        ),
        "got: {said:?}"
    );
}

#[test]
fn replacing_one_service_takes_no_other_services_port() {
    let said = standing_in("jellyfin", 8096, "replaces    = \"jellyfin\"");
    assert!(
        names(&said, &["service jellyfin.port", "8096", "door"]),
        "got: {said:?}"
    );
}

#[test]
fn a_service_replacing_the_stack_service_takes_only_the_name_the_proxy_routes_to_it() {
    let own = seerr_at("requests");
    let other = seerr_at("watch");
    assert!(!names(&own, &["wiring.hostname"]), "got: {own:?}");
    assert!(
        names(&other, &["wiring.hostname", "watch"]),
        "got: {other:?}"
    );
}

/// The id of every plugin the bundle this build carries offers, in the order it pins them.
fn offered() -> Vec<&'static str> {
    lemonfiber_bundled::PINNED
        .iter()
        .filter(|pinned| pinned.stage == Some(lemonfiber_bundled::Stage::Offered))
        .map(|pinned| pinned.first_party.plugin)
        .collect()
}

/// The fixture as the plugin `plugin`, with its service taken over as `id` and `added`
/// after its id.
fn as_plugin(plugin: &str, id: &str, added: &str) -> Vec<String> {
    said(&taken_over(id, 25600, added).replacen(
        "[plugin]\nid          = \"komga\"",
        &format!("[plugin]\nid          = \"{plugin}\""),
        1,
    ))
}

#[test]
fn the_bundle_offers_at_least_two_plugins_these_tests_can_name() {
    assert!(offered().len() >= 2, "{:?}", offered());
    assert!(INSTALLABLE.contains("[plugin]\nid          = \"komga\""));
}

#[test]
fn a_service_of_an_offered_plugin_may_replace_the_plugins_own_id() {
    for plugin in offered() {
        let replacing = format!("replaces    = \"{plugin}\"");
        let said = as_plugin(plugin, plugin, &replacing);
        assert!(
            !names(&said, &[&format!("service {plugin}.replaces")]),
            "{plugin}: {said:?}"
        );
        let elsewhere = as_plugin("komga", plugin, &replacing);
        assert!(
            names(&elsewhere, &[&format!("service {plugin}.replaces")]),
            "{plugin}: {elsewhere:?}"
        );
    }
}

#[test]
fn a_service_naming_an_offered_plugin_it_is_not_part_of_is_refused() {
    let Some(&plugin) = offered().first() else {
        return;
    };
    let said = standing_in(plugin, 25600, &format!("replaces    = \"{plugin}\""));
    assert!(
        names(
            &said,
            &[&format!("service {plugin}.replaces"), "does not declare"]
        ),
        "got: {said:?}"
    );
}

#[test]
fn a_service_of_an_offered_plugin_naming_another_offered_plugin_is_refused() {
    let named = offered();
    let (Some(&plugin), Some(&other)) = (named.first(), named.get(1)) else {
        return;
    };
    let said = as_plugin(plugin, plugin, &format!("replaces    = \"{other}\""));
    assert!(
        names(
            &said,
            &[&format!("service {plugin}.replaces"), other, "its own"]
        ),
        "got: {said:?}"
    );
    assert!(
        names(
            &said,
            &[&format!("service {plugin}.replaces"), "does not declare"]
        ),
        "got: {said:?}"
    );
}
