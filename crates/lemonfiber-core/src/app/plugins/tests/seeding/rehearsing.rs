//! A plugin whose adapter configures a rehearsal of its upstream, that rehearsal's starting
//! file naming the key the adapter presents to both.

use lemonfiber_fixtures::proving::Proving;

use super::*;
use crate::credential::Settled;

/// The seeded manifest, its adapter configuring a sibling on its upstream's image, held
/// inside the stack, as its rehearsal.
fn rehearsed() -> String {
    seeded()
        .replacen(
            "fronts      = \"komga\"\n",
            "fronts      = \"komga\"\nshares_config = \"/upstream\"\n\
             rehearsal   = { service = \"komga-rehearsal\", at = \"/rehearsal\" }\n",
            1,
        )
        .replacen(
            "\n[[proof]]",
            r#"
[[service]]
id          = "komga-rehearsal"
name        = "Komga rehearsal"
image       = "example.invalid/komga"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.11.0"
criticality = "optional"
config_path = "/app/data"
network     = { internal = true }

[[proof]]"#,
            1,
        )
}

/// Each service whose starting file names the key.
const HOLDING: [&str; 2] = ["komga", "komga-rehearsal"];

/// Where `service` keeps its settings beneath `root`.
fn settings_of(root: &std::path::Path, service: &str) -> PathBuf {
    root.join("config").join(service).join("application.yml")
}

/// The plugin's source, each of [`HOLDING`] shipping a starting file that names the key.
fn shipping(name: &str) -> lemonfiber_fixtures::scratch::Scratch {
    let at = source(name, &rehearsed());
    for service in HOLDING {
        let file = settings_of(&at, service);
        let _ = file.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(file, "komga:\n  api-key: {{secret:upstream-key}}\n");
    }
    at
}

/// A machine whose engine holds a fence, with the plugin installed on it, and the key it
/// minted.
async fn installed(name: &str) -> (Ctx, String) {
    let ctx = seeding(name).with_program(Proving::commanded(
        vec![(
            crate::app::project::FENCE_PROBED,
            Proving::exited(0, crate::fence::HOLDS),
        )],
        Proving::exited(0, "203.0.113.7\n"),
    ));
    let outcome = installing(&ctx, &shipping(name)).await;
    assert!(outcome.is_ok(), "{outcome:?}");
    let key = minted(&ctx).unwrap_or_default();
    assert_eq!(key.len(), 32, "{key:?}");
    (ctx, key)
}

/// Whether each of [`HOLDING`] holds `key` in its settings, in a file its owner alone reads.
fn hold(ctx: &Ctx, key: &str) {
    for service in HOLDING {
        let file = settings_of(&stack_of(ctx), service);
        assert_eq!(
            read(&file),
            format!("komga:\n  api-key: {key}\n"),
            "{service}"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(
                std::fs::metadata(&file)
                    .map(|held| held.permissions().mode() & 0o777)
                    .ok(),
                Some(0o600),
                "{service}"
            );
        }
    }
}

#[tokio::test]
async fn an_install_writes_the_key_into_the_rehearsals_starting_file_and_journals_it() {
    let (ctx, key) = installed("seeded-rehearsal").await;

    hold(&ctx, &key);
    assert!(
        made_paths(&ctx)
            .iter()
            .any(|path| path.ends_with("config/komga-rehearsal/application.yml")),
        "{:?}",
        made_paths(&ctx)
    );
}

#[tokio::test]
async fn a_replaced_key_is_written_into_the_rehearsals_starting_file_too() {
    let (ctx, before) = installed("seeded-rehearsal-replaced").await;

    let rotated = crate::app::credentials::credentials(
        &ctx,
        crate::app::command::Asking::Rotate {
            credential: "komga upstream-key".to_owned(),
            agreement: None,
        },
    )
    .await
    .ok()
    .and_then(|inventory| inventory.rotated);

    assert!(
        rotated
            .as_ref()
            .is_some_and(|rotation| matches!(rotation.settled, Settled::Unchecked { .. })),
        "{rotated:?}"
    );
    let after = minted(&ctx).unwrap_or_default();
    assert_ne!(after, before);
    hold(&ctx, &after);
}
