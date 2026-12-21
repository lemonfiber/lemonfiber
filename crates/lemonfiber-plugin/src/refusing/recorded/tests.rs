use crate::refusing::tests::{names, said, with};

const LAID: &str = "service komga.recorded_files";

/// What this build says of the fixture's service recorded over `file` laid at `path`.
fn laying(path: &str, file: &str) -> Vec<String> {
    said(&with(&format!(
        "recorded_files = {{ \"{path}\" = \"{file}\" }}\n"
    )))
}

#[test]
fn a_file_laid_beneath_the_configuration_from_beneath_the_source_is_refused_nothing() {
    assert_eq!(
        said(&with(
            "recorded_files = { \"prefs/Preferences.xml\" = \"recording/komga/Preferences.xml\", \
             \"./application.yml\" = \"./application.yml\" }\n"
        )),
        Vec::<String>::new()
    );
}

#[test]
fn a_recorded_file_is_laid_beneath_the_service_s_configuration_directory() {
    for path in [
        "",
        "/config/application.yml",
        "../application.yml",
        "prefs/../../a.yml",
    ] {
        let said = laying(path, "application.yml");
        assert!(
            names(
                &said,
                &[
                    LAID,
                    "not a path beneath the service's configuration directory"
                ]
            ),
            "{path}: {said:?}"
        );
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
        let said = laying("application.yml", file);
        assert!(
            names(&said, &[LAID, "not a path beneath the plugin's source"]),
            "{file}: {said:?}"
        );
    }
}

#[test]
fn a_recorded_file_is_laid_on_no_service_a_recording_never_starts() {
    let said = said(&with(
        "schedule    = { setting = \"komga:sweep-at\", default = \"@daily\" }\n\
         recorded_files = { \"application.yml\" = \"application.yml\" }\n",
    ));
    assert!(
        names(
            &said,
            &[LAID, "declares schedule, which a recording never starts"]
        ),
        "{said:?}"
    );
}
