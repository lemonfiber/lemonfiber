//! What a manifest declares for its recordings alone, which no install or update writes.

use super::*;

/// `manifest` with its service standing in for a mirror it reaches and told the mirror's
/// address in `MIRROR_URL` while it is recorded.
fn told(manifest: &str) -> String {
    manifest.replace(
        "takes_data  = true\n",
        "takes_data  = true\nstand_ins   = { \"mirror.komga.org\" = \"mirror.json\" }\n\
         stand_in_env = { MIRROR_URL = \"mirror.komga.org\" }\n",
    )
}

/// A source of `manifest` with the stand-in its service names beside it.
fn told_source(named: &str, manifest: &str) -> lemonfiber_fixtures::scratch::Scratch {
    let at = source(named, &told(manifest));
    let _ = std::fs::write(
        at.join("mirror.json"),
        r#"{ "port": 80, "tls": false, "headers": {}, "answers": [] }"#,
    );
    at
}

/// A variable a manifest names for a stand-in's address is set in a recording alone: the
/// install and the update that follows write the service without it.
#[tokio::test]
async fn an_install_and_an_update_write_no_variable_told_a_stand_in_s_address() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("update-told", runner, answering(200));
    assert_eq!(
        counted(installing(&ctx, &told_source("update-told", PROVING)).await),
        Some(1)
    );
    let installed = document(&ctx);
    assert!(installed.contains(PINNED), "{installed}");
    assert!(!installed.contains("MIRROR_URL"), "{installed}");

    let done = update(updating(&ctx, &told_source("update-told-next", &next())).await);

    assert_eq!(done.as_ref().map(|one| one.install.recorded), Some(true));
    let updated = document(&ctx);
    assert!(updated.contains(REPINNED), "{updated}");
    assert!(!updated.contains("MIRROR_URL"), "{updated}");
}

/// A source of `manifest` whose service ships a starting file and is started over a
/// recorded file in its recordings alone.
fn recording_source(named: &str, manifest: &str) -> lemonfiber_fixtures::scratch::Scratch {
    let at = source(
        named,
        &manifest.replace(
            "takes_data  = true\n",
            "takes_data  = true\nrecorded_files = { \"prefs.xml\" = \"recording/prefs.xml\" }\n",
        ),
    );
    for (path, text) in [
        ("config/komga/application.yml", "shipped: true\n"),
        ("recording/prefs.xml", "<Preferences GdmEnabled=\"0\"/>"),
    ] {
        let file = at.join(path);
        let _ = file.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(file, text);
    }
    at
}

/// A file a manifest records its service over is laid in a recording alone: the install
/// and the update that follows write the service's starting files and never it.
#[tokio::test]
async fn an_install_and_an_update_write_no_file_a_recording_starts_the_service_over() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("update-recorded", runner, answering(200));
    let config = stack_of(&ctx).join("config/komga");
    assert_eq!(
        counted(installing(&ctx, &recording_source("update-recorded", PROVING)).await),
        Some(1)
    );
    assert!(config.join("application.yml").is_file());
    assert!(!config.join("prefs.xml").exists());
    assert!(!document(&ctx).contains("prefs.xml"));

    let done = update(updating(&ctx, &recording_source("update-recorded-next", &next())).await);

    assert_eq!(done.as_ref().map(|one| one.install.recorded), Some(true));
    assert!(document(&ctx).contains(REPINNED));
    assert!(config.join("application.yml").is_file());
    assert!(!config.join("prefs.xml").exists());
    assert!(!document(&ctx).contains("prefs.xml"));
}
