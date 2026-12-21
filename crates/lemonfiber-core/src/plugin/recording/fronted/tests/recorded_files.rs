use super::{answering, engine, failed_at, recorded, source, FRONTED};

/// `FRONTED` with its upstream started over `upstream` and its adapter, whose
/// configuration is mounted at `/adapter`, over `adapter`, each a file laid at a path
/// beneath its configuration directory from a file beneath the source.
fn recording(upstream: &str, adapter: &str) -> String {
    FRONTED
        .replace(
            "replaces    = \"jellyfin\"\n",
            &format!("replaces    = \"jellyfin\"\nrecorded_files = {{ {upstream} }}\n"),
        )
        .replace(
            "config_path = \"/config\"\nlistens     = 8080\n",
            &format!(
                "config_path = \"/adapter\"\nlistens     = 8080\nrecorded_files = {{ {adapter} }}\n"
            ),
        )
}

/// `files` written beneath `at`, each directory on the way made.
fn written(at: &std::path::Path, files: &[(&str, &str)]) {
    for (path, text) in files {
        let file = at.join(path);
        let _ = file.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(file, text);
    }
}

#[tokio::test]
async fn an_upstream_and_its_adapter_are_started_over_the_files_their_manifest_records_them_over() {
    let at = source(
        "fronted-recorded-files",
        &recording(
            "\"prefs/Preferences.xml\" = \"recording/jellyfin/Preferences.xml\"",
            "\"adapter.toml\" = \"recording/adapter.toml\"",
        ),
    );
    written(
        &at,
        &[
            ("config/jellyfin/system.xml", "shipped"),
            (
                "recording/jellyfin/Preferences.xml",
                "<Preferences GdmEnabled=\"0\"/>",
            ),
            ("recording/adapter.toml", "told = true"),
        ],
    );
    let serving = engine();

    let read = recorded(&at, &serving, &answering(), Some(7)).await;

    assert_eq!(failed_at(&read), Vec::new());
    let mounted = serving.mounted();
    let mut handed: Vec<(String, String)> = mounted
        .iter()
        .filter(|(path, _)| {
            ["Preferences.xml", "adapter.toml", "system.xml"]
                .iter()
                .any(|named| path.ends_with(named))
        })
        .map(|(path, bytes)| (path.clone(), String::from_utf8_lossy(bytes).into_owned()))
        .collect();
    handed.sort();
    handed.dedup();
    assert_eq!(
        handed,
        [
            ("/adapter/adapter.toml", "told = true"),
            (
                "/config/prefs/Preferences.xml",
                "<Preferences GdmEnabled=\"0\"/>"
            ),
            ("/config/system.xml", "shipped"),
        ]
        .map(|(path, text)| (path.to_owned(), text.to_owned()))
        .to_vec()
    );
    assert!(
        !at.join("config/jellyfin/prefs").exists(),
        "the plugin's own starting files are left as shipped"
    );
}

#[tokio::test]
async fn a_recorded_file_laid_over_a_starting_file_fails_the_service_naming_it() {
    let at = source(
        "fronted-recorded-over",
        &recording(
            "\"system.xml\" = \"recording/system.xml\"",
            "\"adapter.toml\" = \"recording/adapter.toml\"",
        ),
    );
    written(
        &at,
        &[
            ("config/jellyfin/system.xml", "shipped"),
            ("recording/system.xml", "recorded"),
            ("recording/adapter.toml", "told = true"),
        ],
    );
    let serving = engine();

    let read = recorded(&at, &serving, &answering(), Some(7)).await;

    let failed = failed_at(&read);
    assert!(
        failed.iter().any(|(step, why)| step == "recorded files"
            && why.contains("system.xml is a starting file already")),
        "{failed:?}"
    );
    assert!(serving.asked().is_empty(), "nothing is started");
}
