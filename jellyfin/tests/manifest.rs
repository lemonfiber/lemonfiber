//! The manifest, as the core at the pinned commit reads it.

#[test]
fn the_pinned_core_refuses_nothing_in_the_manifest() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/plugin.toml"))
        .unwrap_or_default();
    let read: Result<lemonfiber_plugin::Manifest, _> = toml::from_str(&text);
    let refused: Vec<String> = match read {
        Ok(manifest) => lemonfiber_plugin::refusals(&manifest, &[])
            .into_iter()
            .map(|violation| format!("{}: {}", violation.location, violation.message))
            .collect(),
        Err(why) => vec![why.to_string()],
    };
    assert!(refused.is_empty(), "{refused:#?}");
}

/// The service of the manifest named `id`.
fn service(id: &str) -> toml::Table {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/plugin.toml"))
        .unwrap_or_default()
        .parse::<toml::Table>()
        .unwrap_or_default()
        .get("service")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_table)
        .find(|service| service.get("id").and_then(toml::Value::as_str) == Some(id))
        .cloned()
        .unwrap_or_default()
}

#[test]
fn the_adapter_alone_declares_metrics_and_only_the_series_it_answers_on_the_port_it_speaks_on() {
    let adapter = service("jellyfin-adapter");
    let declared = |field: &str| {
        adapter
            .get("metrics")
            .and_then(|metrics| metrics.get(field))
            .cloned()
    };
    assert_eq!(declared("port"), adapter.get("listens").cloned());
    assert_eq!(
        declared("path"),
        Some(lemonfiber_adapter_kit::exporting::PATH.into())
    );
    assert_eq!(
        declared("series"),
        Some(jellyfin_adapter::jellyfin::SERIES.to_vec().into())
    );
    for unpublished in ["port", "publish"] {
        assert!(!adapter.contains_key(unpublished), "{unpublished}");
    }
    assert!(!service("jellyfin").contains_key("metrics"));
}
