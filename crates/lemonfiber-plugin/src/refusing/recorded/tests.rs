use crate::refusing::tests::{names, said, with};

/// Each table a service names a file it is recorded over in.
const TABLES: [&str; 2] = ["recorded_files", "recorded_replacements"];

/// What this build says of the fixture's service naming `file` at `path` in `table`.
fn laying(table: &str, path: &str, file: &str) -> Vec<String> {
    said(&with(&format!("{table} = {{ \"{path}\" = \"{file}\" }}\n")))
}

#[test]
fn a_file_laid_beneath_the_configuration_from_beneath_the_source_is_refused_nothing() {
    for table in TABLES {
        assert_eq!(
            said(&with(&format!(
                "{table} = {{ \"prefs/Preferences.xml\" = \"recording/komga/Preferences.xml\", \
                 \"./application.yml\" = \"./application.yml\" }}\n"
            ))),
            Vec::<String>::new(),
            "{table}"
        );
    }
}

#[test]
fn a_recorded_file_is_laid_beneath_the_service_s_configuration_directory() {
    for path in [
        "",
        "/config/application.yml",
        "../application.yml",
        "prefs/../../a.yml",
    ] {
        for table in TABLES {
            let said = laying(table, path, "application.yml");
            assert!(
                names(
                    &said,
                    &[
                        &format!("service komga.{table}.{path}"),
                        "not a path beneath the service's configuration directory"
                    ]
                ),
                "{table} {path}: {said:?}"
            );
        }
    }
}

#[test]
fn a_recorded_file_is_read_from_beneath_the_plugin_s_source() {
    for file in [
        "",
        "/etc/passwd",
        "../outside.yml",
        "recording/../../outside.yml",
    ] {
        for table in TABLES {
            let said = laying(table, "application.yml", file);
            assert!(
                names(
                    &said,
                    &[
                        &format!("service komga.{table}.application.yml"),
                        "not a path beneath the plugin's source"
                    ]
                ),
                "{table} {file}: {said:?}"
            );
        }
    }
}

#[test]
fn a_recorded_file_is_laid_on_no_service_a_recording_never_starts() {
    for table in TABLES {
        let said = said(&with(&format!(
            "schedule    = {{ setting = \"komga:sweep-at\", default = \"@daily\" }}\n\
             {table} = {{ \"application.yml\" = \"application.yml\" }}\n"
        )));
        assert!(
            names(
                &said,
                &[
                    &format!("service komga.{table}.application.yml"),
                    "declares schedule, which a recording never starts"
                ]
            ),
            "{table}: {said:?}"
        );
    }
}

#[test]
fn a_recorded_file_is_read_from_no_directory_an_install_writes_or_a_bundle_carries() {
    for (file, directory) in [
        ("config", "config/"),
        ("config/komga/application.yml", "config/"),
        ("./config/komga/application.yml", "config/"),
        ("conformance", "conformance/"),
        ("conformance/media.serve@1/application.yml", "conformance/"),
        ("./conformance/application.yml", "conformance/"),
    ] {
        for table in TABLES {
            let said = laying(table, "application.yml", file);
            assert!(
                names(
                    &said,
                    &[
                        &format!("service komga.{table}.application.yml"),
                        &format!("is read from {file}, beneath {directory}, where a file is"),
                        "a bundle carries"
                    ]
                ),
                "{table} {file}: {said:?}"
            );
        }
    }
    for file in [
        "configured/application.yml",
        "conformances/application.yml",
        "recording/config/application.yml",
    ] {
        for table in TABLES {
            assert_eq!(
                laying(table, "application.yml", file),
                Vec::<String>::new(),
                "{table} {file}"
            );
        }
    }
}
