//! The stack the bundle assembles: a stack manifest lemonfiber reads, a service for every
//! part the bundle pins, each installed part's as its own copy declares the service it
//! takes the place of and providing what the part provides, and the secrets each part's
//! variables are filled from.

use std::collections::BTreeSet;
use std::path::Path;

use toml::{Table, Value};

const CATALOGUE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/plugins");

/// The fields of an installed part's upstream service this test reads apart from the rest:
/// what it replaces, which names the stack service it becomes, and its environment, whose
/// secrets are held to what the copy declares.
const READ_APART: [&str; 2] = ["replaces", "env"];

/// Each variable a part takes from a secret it declares, as its service, the variable
/// and the secret: the media stack's own services declare none of them.
const FROM_SECRETS: [(&str, &str, &str); 4] = [
    ("gluetun", "WIREGUARD_PRIVATE_KEY", "wireguard-key"),
    (
        "gluetun",
        "WIREGUARD_PRESHARED_KEY",
        "wireguard-preshared-key",
    ),
    ("gluetun", "OPENVPN_USER", "openvpn-user"),
    ("gluetun", "OPENVPN_PASSWORD", "openvpn-password"),
];

fn services(text: &str) -> Vec<Table> {
    let parsed: Table = toml::from_str(text).unwrap_or_default();
    parsed
        .get("service")
        .and_then(Value::as_array)
        .map(|services| {
            services
                .iter()
                .filter_map(|one| one.as_table().cloned())
                .collect()
        })
        .unwrap_or_default()
}

fn id(service: &Table) -> &str {
    service
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn secret_named(value: &Value) -> Option<&str> {
    value.as_table()?.get("secret")?.as_str()
}

fn from_secrets(service: &Table) -> Vec<(String, String, String)> {
    service
        .get("env")
        .and_then(Value::as_table)
        .into_iter()
        .flatten()
        .filter_map(|(variable, value)| {
            secret_named(value)
                .map(|secret| (id(service).to_owned(), variable.clone(), secret.to_owned()))
        })
        .collect()
}

fn declared_secrets(service: &Table) -> BTreeSet<String> {
    service
        .get("secret")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|secret| secret.get("id").and_then(Value::as_str))
        .map(ToOwned::to_owned)
        .collect()
}

fn held() -> Vec<lemonfiber_bundle::Held> {
    let Ok((_, held)) = lemonfiber_bundle::read(Path::new(CATALOGUE)) else {
        unreachable!("the embedded bundle reads; the build refuses one that does not");
    };
    held
}

fn assembled() -> String {
    let root = Path::new(CATALOGUE);
    let text = std::fs::read_to_string(root.join(lemonfiber_bundle::FILE)).unwrap_or_default();
    lemonfiber_bundle::assembled(&text, &held(), env!("CARGO_PKG_VERSION")).unwrap_or_default()
}

#[test]
fn the_assembled_stack_reads_as_a_stack_manifest() {
    assert!(lemonfiber_manifest::Manifest::from_toml(&assembled()).is_ok());
}

#[test]
fn the_embedded_stack_runs_a_service_for_every_part_the_bundle_pins() {
    let ours: BTreeSet<String> = services(lemonfiber_bundled::STACK)
        .iter()
        .map(|one| id(one).to_owned())
        .collect();
    let pinned: BTreeSet<String> = held()
        .into_iter()
        .filter(|one| one.pin.stage != Some(lemonfiber_bundle::Stage::Offered))
        .map(|one| one.pin.id)
        .collect();
    assert!(!pinned.is_empty());
    assert_eq!(ours, pinned);
}

#[test]
fn every_field_a_plugins_service_has_and_a_stack_service_does_not_is_left_out_of_the_stack() {
    let fields = |schema: &str, service: &str| -> BTreeSet<String> {
        serde_json::from_str::<serde_json::Value>(schema)
            .ok()
            .and_then(|schema| {
                let properties = schema.pointer(&format!("/$defs/{service}/properties"))?;
                Some(properties.as_object()?.keys().cloned().collect())
            })
            .unwrap_or_default()
    };
    let stack = fields(
        include_str!("../../../contract/stack-manifest.schema.json"),
        "Service",
    );
    let plugin = fields(
        include_str!("../../../contract/plugin-manifest.schema.json"),
        "PluginService",
    );
    assert!(!stack.is_empty() && !plugin.is_empty());
    let unknown: Vec<&String> = plugin
        .difference(&stack)
        .filter(|field| {
            *field != "replaces" && !lemonfiber_bundle::PLUGIN_ONLY.contains(&field.as_str())
        })
        .collect();
    assert_eq!(unknown, Vec::<&String>::new());
}

#[test]
fn an_installed_part_is_embedded_as_its_copy_declares_the_service_it_takes_the_place_of() {
    let installed: Vec<lemonfiber_bundle::Held> = held()
        .into_iter()
        .filter(|one| one.pin.stage == Some(lemonfiber_bundle::Stage::Installed))
        .collect();
    assert!(!installed.is_empty());
    for one in installed {
        let embedded = services(lemonfiber_bundled::STACK)
            .into_iter()
            .find(|service| id(service) == one.pin.id)
            .unwrap_or_default();
        let declared = services(&one.copy)
            .into_iter()
            .find(|service| {
                service.get("replaces").and_then(Value::as_str) == Some(one.pin.id.as_str())
            })
            .unwrap_or_default();
        assert!(!declared.is_empty(), "{}", one.pin.id);
        for (field, value) in &declared {
            if lemonfiber_bundle::PLUGIN_ONLY.contains(&field.as_str())
                || READ_APART.contains(&field.as_str())
            {
                continue;
            }
            assert_eq!(embedded.get(field), Some(value), "{} {field}", one.pin.id);
        }
        for field in lemonfiber_bundle::PLUGIN_ONLY
            .into_iter()
            .chain(["replaces", "api", "claim"])
        {
            assert!(embedded.get(field).is_none(), "{} {field}", one.pin.id);
        }
        let copied = services(&one.copy);
        let provided: BTreeSet<&str> = copied
            .iter()
            .filter_map(|service| service.get("provides").and_then(Value::as_array))
            .flatten()
            .filter_map(Value::as_str)
            .filter(|_| !declared.contains_key(lemonfiber_bundle::SCHEDULED))
            .collect();
        let embedded_provides: BTreeSet<&str> = embedded
            .get("provides")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(embedded_provides, provided, "{}", one.pin.id);
    }
}

#[test]
fn an_installed_part_whose_service_joins_its_siblings_is_embedded_without_them_and_validated() {
    let joining: Vec<String> = held()
        .into_iter()
        .filter(|one| one.pin.stage == Some(lemonfiber_bundle::Stage::Installed))
        .filter(|one| {
            services(&one.copy)
                .iter()
                .any(|service| id(service) == one.pin.id && service.contains_key("joins"))
        })
        .map(|one| one.pin.id)
        .collect();
    assert!(!joining.is_empty());
    let embedded = services(lemonfiber_bundled::STACK);
    for joins in &joining {
        let kept = embedded.iter().find(|service| id(service) == joins);
        assert!(
            kept.is_some_and(|kept| !kept.contains_key("joins")),
            "{joins}: {kept:?}"
        );
    }
    let manifest = lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK);
    assert!(manifest.is_ok(), "{manifest:?}");
    let today = i64::try_from(lemonfiber_manifest::TODAY)
        .ok()
        .and_then(lemonfiber_manifest::Date::from_unix_seconds);
    assert!(today.is_some());
    if let (Ok(manifest), Some(today)) = (manifest, today) {
        let said: Vec<String> = lemonfiber_manifest::validate(&manifest, today)
            .iter()
            .map(ToString::to_string)
            .collect();
        assert!(said.is_empty(), "{said:?}");
    }
}

#[test]
fn every_variable_a_part_takes_from_a_secret_is_embedded_as_named() {
    let found: BTreeSet<(String, String, String)> = services(lemonfiber_bundled::STACK)
        .iter()
        .flat_map(from_secrets)
        .collect();
    let named: BTreeSet<(String, String, String)> = FROM_SECRETS
        .iter()
        .map(|(service, variable, secret)| {
            (
                (*service).to_owned(),
                (*variable).to_owned(),
                (*secret).to_owned(),
            )
        })
        .collect();
    assert_eq!(found, named);
}

#[test]
fn every_embedded_service_declares_exactly_the_secrets_its_env_names() {
    for service in services(lemonfiber_bundled::STACK) {
        let named: BTreeSet<String> = from_secrets(&service)
            .into_iter()
            .map(|(_, _, secret)| secret)
            .collect();
        assert_eq!(declared_secrets(&service), named, "{}", id(&service));
    }
}

#[test]
fn the_embedded_gluetun_declares_its_wireguard_key_as_its_own() {
    let gluetun = services(lemonfiber_bundled::STACK)
        .into_iter()
        .find(|one| id(one) == "gluetun")
        .unwrap_or_default();
    let declared = gluetun
        .get("secret")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|secret| secret.get("id").and_then(Value::as_str) == Some("wireguard-key"));
    assert_eq!(
        declared
            .and_then(|secret| secret.get("of"))
            .and_then(Value::as_str),
        Some("gluetun")
    );
    assert!(declared
        .and_then(|secret| secret.get("why"))
        .and_then(Value::as_str)
        .is_some_and(|why| !why.is_empty()));
}

/// The `[plugin].id` of every plugin in the catalogue with a service speaking `facet`.
fn speakers(facet: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let Ok(plugins) = std::fs::read_dir(Path::new(CATALOGUE).join("bundle/plugins")) else {
        return found;
    };
    for plugin in plugins.flatten() {
        let Ok(text) = std::fs::read_to_string(plugin.path().join("plugin.toml")) else {
            continue;
        };
        let parsed: Table = toml::from_str(&text).unwrap_or_default();
        let named = parsed
            .get("plugin")
            .and_then(|plugin| plugin.get("id"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let speaks = services(&text).iter().any(|service| {
            service
                .get("speaks")
                .and_then(Value::as_array)
                .is_some_and(|spoken| {
                    spoken
                        .iter()
                        .filter_map(Value::as_str)
                        .any(|contract| contract.split('@').next() == Some(facet))
                })
        });
        if speaks {
            found.insert(named);
        }
    }
    found
}

#[test]
fn each_facet_is_spoken_by_the_plugins_named_here_and_no_other() {
    let spoken: Vec<(&str, BTreeSet<String>)> = lemonfiber_contract::capabilities::FACETS
        .iter()
        .map(|facet| (*facet, speakers(facet)))
        .collect();

    assert_eq!(
        spoken,
        vec![
            (
                "indexer.pull",
                ["bindery", "lidarr", "medusa", "radarr", "sonarr"]
                    .map(str::to_owned)
                    .into()
            ),
            (
                "owner.claim",
                [
                    "audiobookshelf",
                    "bindery",
                    "calibre-web-automated",
                    "navidrome",
                    "nzbhydra2",
                    "trackarr",
                    "uptime-kuma"
                ]
                .map(str::to_owned)
                .into()
            ),
            ("server.connect", BTreeSet::new()),
        ]
    );
}
