use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_plugin::Manifest;

use super::refused;

/// What is refused of the plugin declaring a key of its service, that service's file at
/// `path` replaced by `recording/app.yml`, which holds `holding` where it holds anything,
/// each as its location and its message.
fn refusing(named: &str, path: &str, holding: Option<&str>) -> Vec<(String, String)> {
    let source = Scratch::new(named);
    for (at, text) in [("config/qualitysync/app.yml", "key: {{secret:api-key}}\n")]
        .into_iter()
        .chain(holding.map(|text| ("recording/app.yml", text)))
    {
        let file = source.join(at);
        let _ = file.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(file, text);
    }
    judged(&source, path)
}

/// What is refused of that plugin's source at `source`.
fn judged(source: &Scratch, path: &str) -> Vec<(String, String)> {
    let manifest = Manifest::from_toml(&crate::plugin::program::tests::declaring_a_key());
    assert!(manifest.is_ok(), "the fixture reads: {manifest:?}");
    let Ok(mut manifest) = manifest else {
        return Vec::new();
    };
    for service in &mut manifest.services {
        service
            .recorded_replacements
            .insert(path.to_owned(), "recording/app.yml".to_owned());
    }
    refused(&manifest, source)
        .into_iter()
        .map(|one| (one.location, one.message))
        .collect()
}

#[test]
fn a_replacement_of_a_starting_file_naming_its_own_service_s_secret_is_refused_nothing() {
    assert_eq!(
        refusing(
            "replaced-holds",
            "app.yml",
            Some("dht: false\nkey: {{secret:api-key}}\n")
        ),
        Vec::new()
    );
}

#[test]
fn a_replacement_where_the_plugin_ships_no_starting_file_is_refused_naming_service_and_path() {
    assert_eq!(
        refusing("replaced-nothing", "other.yml", Some("dht: false\n")),
        vec![(
            "service qualitysync.recorded_replacements.other.yml".to_owned(),
            "other.yml is replaced for a recording, and no starting file lies there".to_owned()
        )]
    );
}

#[test]
fn a_replacement_naming_a_secret_the_plugin_does_not_declare_is_refused() {
    let refused = refusing(
        "replaced-undeclared",
        "app.yml",
        Some("key: {{secret:other}}\n"),
    );
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(
        refused.iter().all(|(location, message)| location
            == "service qualitysync.recorded_replacements.app.yml"
            && message.starts_with("recording/app.yml has the placeholder for secret other")),
        "{refused:?}"
    );
}

#[test]
fn a_replacement_that_is_not_there_is_left_to_the_recording() {
    assert_eq!(refusing("replaced-absent", "app.yml", None), Vec::new());
}

#[cfg(unix)]
#[test]
fn starting_files_that_cannot_be_read_refuse_the_table_saying_why() {
    let source = Scratch::new("replaced-linked");
    let elsewhere = Scratch::new("replaced-linked-elsewhere");
    let _ = std::fs::create_dir_all(source.join("config"));
    let _ = std::os::unix::fs::symlink(elsewhere.path(), source.join("config/qualitysync"));
    let refused = judged(&source, "app.yml");
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(
        refused.iter().all(|(location, message)| location
            == "service qualitysync.recorded_replacements"
            && message.contains("is a link")),
        "{refused:?}"
    );
}
