use super::{carried, manifest_into, manifest_without, manifest_written, pinned, unmetered};
use crate::scratch::Scratch;

#[test]
fn a_copy_reads_back_as_the_carried_stack() {
    let into_scratch = Scratch::named("fixtures-stack-copy");
    let into = into_scratch.to_path_buf();
    manifest_into(&into);
    let read: Option<toml::Table> = lemonfiber_manifest::read(&into)
        .ok()
        .and_then(|text| toml::from_str(&text).ok())
        .map(|mut table: toml::Table| {
            table.remove("include");
            table
        });
    assert!(read.is_some());
    assert_eq!(read, Some(carried()));
    let _ = std::fs::remove_dir_all(&into);
}

fn gluetun_env(stack: &toml::Table) -> toml::Table {
    stack
        .get("service")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .find(|service| service.get("id").and_then(toml::Value::as_str) == Some("gluetun"))
        .and_then(|service| service.get("env"))
        .and_then(toml::Value::as_table)
        .cloned()
        .unwrap_or_default()
}

#[test]
fn the_carried_stack_leaves_out_each_secret_and_only_the_variables_naming_one() {
    let bundled: toml::Table = toml::from_str(lemonfiber_bundled::STACK).unwrap_or_default();
    let mut expected = gluetun_env(&bundled);
    let secret = |value: &toml::Value| value.get("secret").is_some();
    assert!(expected.get("WIREGUARD_PRIVATE_KEY").is_some_and(secret));
    expected.retain(|_, value| !secret(value));
    assert!(!expected.is_empty());
    let stack = carried();
    assert_eq!(gluetun_env(&stack), expected);
    assert!(
        stack
            .get("service")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .all(|service| service.get("secret").is_none())
    );
}

#[test]
fn a_service_taken_out_takes_its_file_its_entry_and_its_links() {
    let into_scratch = Scratch::named("fixtures-stack-without");
    let into = into_scratch.to_path_buf();
    manifest_into(&into);
    manifest_without(&into, "decline");
    assert!(!into.join("services/decline.toml").exists());
    let text = lemonfiber_manifest::read(&into).unwrap_or_default();
    let manifest = lemonfiber_manifest::Manifest::from_toml(&text).ok();
    assert!(
        manifest
            .iter()
            .flat_map(|one| &one.services)
            .all(|service| service.id != "decline")
    );
    assert!(manifest.is_some_and(|one| one.wirings.iter().all(|wiring| wiring.by != "decline")));
    let _ = std::fs::remove_dir_all(&into);
}

#[test]
fn a_manifest_in_one_text_is_laid_out_a_file_per_service() {
    let into_scratch = Scratch::named("fixtures-stack-written");
    let into = into_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&into);
    manifest_written(
        &into,
        "schema_version = 1\n\n[[service]]\nid = \"a\"\n\n[service.health]\nkind = \"x\"\n\n[[wiring]]\nby = \"a\"\n\n[[service]]\nname = \"b\"\n",
    );
    let root = std::fs::read_to_string(into.join("stack.toml")).unwrap_or_default();
    assert!(
        root.starts_with(
            "include = [\"services/a.toml\", \"services/service-1.toml\"]\nschema_version = 1"
        ),
        "{root}"
    );
    assert!(
        root.contains("[[wiring]]") && !root.contains("[[service]]"),
        "{root}"
    );
    let first = std::fs::read_to_string(into.join("services/a.toml")).unwrap_or_default();
    assert!(first.contains("[service.health]"), "{first}");
    assert!(into.join("services/service-1.toml").is_file());
    let _ = std::fs::remove_dir_all(&into);
}

#[test]
fn a_manifest_with_no_services_is_written_as_it_is() {
    let into_scratch = Scratch::named("fixtures-stack-bare");
    let into = into_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&into);
    manifest_written(&into, "version = \n");
    assert_eq!(
        std::fs::read_to_string(into.join("stack.toml"))
            .ok()
            .as_deref(),
        Some("version = \n")
    );
    let _ = std::fs::remove_dir_all(&into);
}

#[test]
fn a_pin_is_read_from_the_carried_stack_and_an_unknown_id_is_none() {
    let read = pinned("sonarr").map(|service| (service.id.clone(), service.reference()));
    assert!(
        read.as_ref()
            .is_some_and(|(id, reference)| id == "sonarr" && reference.contains("@sha256:")),
        "{read:?}"
    );
    assert!(pinned("no-such-service").is_none());
}

#[test]
fn the_unmetered_stack_is_the_bundled_one_with_no_service_declaring_an_exporter() {
    let metered = |stack: &str| {
        let read: toml::Table = toml::from_str(stack).unwrap_or_default();
        let services = read
            .get("service")
            .and_then(toml::Value::as_array)
            .cloned()
            .unwrap_or_default();
        let counted = services
            .iter()
            .filter(|service| service.get("metrics").is_some())
            .count();
        (services.len(), counted)
    };
    let (declared, counted) = metered(lemonfiber_bundled::STACK);
    assert!(counted > 0, "the bundled stack declares an exporter");
    assert_eq!(metered(&unmetered()), (declared, 0));
}
