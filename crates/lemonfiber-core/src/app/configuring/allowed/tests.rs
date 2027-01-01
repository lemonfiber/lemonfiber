use std::path::Path;

use super::{declared, identity, refusal};
use crate::config::env::EnvFile;
use crate::test_support::a_context;

/// A context over the stack this build carries, whose settings file sits in `config`,
/// with its data in `data`.
fn ctx_in(config: &Path, data: &Path) -> crate::app::Ctx {
    a_context()
        .over(crate::test_support::embedded())
        .settings(crate::config::Settings {
            env_file: Some(config.join(".env")),
            stack_dir: Some(data.join("stack")),
            home: Some(Path::new("/home/op").to_path_buf()),
            ..crate::config::Settings::default()
        })
        .build()
}

/// A name nothing reads is refused, and one lemonfiber, the stack or the file already
/// reads is weighed as it always was.
#[tokio::test]
async fn a_name_nothing_reads_is_refused() {
    let ctx = ctx_in(Path::new("/home/op/.config/lemonfiber"), Path::new("/data"));
    let held = EnvFile::parse("SONARR_API_KEY=0123\n");

    for refused in ["COMPOSE_FILE", "DOCKER_HOST", "NOTHING_READS_THIS"] {
        assert!(
            refusal(&ctx, &held, refused, "x")
                .await
                .is_some_and(|why| why.contains(refused)),
            "{refused} is refused"
        );
    }
    for (known, value) in [
        ("LEMONFIBER_EXPLANATIONS", "x"),
        ("TZ", "Asia/Tokyo"),
        ("SONARR_API_KEY", "x"),
    ] {
        assert_eq!(
            refusal(&ctx, &held, known, value).await,
            None,
            "{known} is known"
        );
    }
}

/// The zone the stack runs in is one the time zone database names, or it is refused.
#[tokio::test]
async fn a_zone_the_database_does_not_name_is_refused() {
    let ctx = ctx_in(Path::new("/home/op/.config/lemonfiber"), Path::new("/data"));
    assert!(
        refusal(&ctx, &EnvFile::default(), "TZ", "Mars/Olympus")
            .await
            .is_some_and(|why| why.starts_with("TZ is the zone the stack runs in"))
    );
}

/// The embedded stack declares the names something it runs reads, and none of the keys
/// its plugins now mint; a stack on disk declares what its own file does, and one with no
/// such file declares nothing.
#[tokio::test]
async fn the_embedded_stack_declares_what_it_reads_and_one_on_disk_its_own_file() {
    for embedded in [
        declared(crate::stack::Source::Embedded(&crate::stack::BUNDLED)).await,
        declared(crate::stack::Source::Embedded(
            &crate::test_support::STACKLET,
        ))
        .await,
    ] {
        for key in [
            "DATA_ROOT",
            "TZ",
            "LAN_BIND",
            "VPN_COUNTRIES",
            "RECYCLARR_CRON",
        ] {
            assert!(embedded.iter().any(|one| one == key), "{key} {embedded:?}");
        }
        assert!(
            !embedded.iter().any(|one| one == "SONARR_API_KEY"),
            "{embedded:?}"
        );
    }

    let dir = lemonfiber_fixtures::scratch::Scratch::new("declared-external");
    let _ = std::fs::write(dir.join(".env.example"), "# ours\nOURS=1\n");
    let external = dir.leaked();
    assert_eq!(
        declared(crate::stack::Source::External(external)).await,
        vec!["OURS"]
    );
    assert!(declared(crate::test_support::nowhere()).await.is_empty());
}

/// The user and group the services run as are numbers, and never root's.
#[test]
fn a_service_user_is_a_number_and_never_root() {
    assert_eq!(identity("PUID", "1000"), None);
    assert!(identity("PUID", "0").is_some_and(|why| why.contains("PUID")));
    assert!(identity("PGID", "staff").is_some());
}

/// The retired overlay key is refused whatever it names, naming the one file the overlay
/// is read from.
#[tokio::test]
async fn the_retired_overlay_key_is_refused_naming_the_overlays_one_place() {
    let ctx = ctx_in(
        Path::new("/home/op/.config/lemonfiber"),
        Path::new("/data/lf"),
    );
    let held = EnvFile::parse("LEMONFIBER_OVERLAY=/home/op/.config/lemonfiber/beside.yml\n");
    for value in ["/home/op/.config/lemonfiber/beside.yml", ""] {
        let refused = refusal(&ctx, &held, crate::config::OVERLAY_KEY, value)
            .await
            .unwrap_or_default();
        assert!(
            refused.contains("/home/op/.config/lemonfiber/overlay.yml"),
            "{refused}"
        );
    }
    let nowhere = a_context().build();
    let refused = refusal(&nowhere, &held, crate::config::OVERLAY_KEY, "")
        .await
        .unwrap_or_default();
    assert!(refused.contains("the one file overlay.yml"), "{refused}");
}

/// Where standing beside moved each service is taken only as moves that read.
#[tokio::test]
async fn the_beside_moves_are_taken_only_where_each_reads() {
    let ctx = ctx_in(Path::new("/home/op/.config/lemonfiber"), Path::new("/data"));
    let held = EnvFile::default();
    let key = crate::config::BESIDE_KEY;
    assert_eq!(
        refusal(&ctx, &held, key, "sonarr:8989=18989,radarr:7878=17878").await,
        None
    );
    assert_eq!(refusal(&ctx, &held, key, "").await, None);
    for refused in ["sonarr", "sonarr:8989", "sonarr:x=1", "sonarr:1=70000"] {
        assert!(
            refusal(&ctx, &held, key, refused).await.is_some(),
            "{refused}"
        );
    }
}

/// What reaches the host is checked through the one entry point, setting by setting.
#[tokio::test]
async fn what_reaches_the_host_is_checked_by_name() {
    let ctx = ctx_in(Path::new("/home/op/.config/lemonfiber"), Path::new("/data"));
    let held = EnvFile::default();

    assert!(
        refusal(&ctx, &held, crate::config::DATA_ROOT_KEY, "/")
            .await
            .is_some()
    );
    assert!(
        refusal(&ctx, &held, crate::config::PGID_KEY, "0")
            .await
            .is_some()
    );
    assert_eq!(
        refusal(&ctx, &held, crate::config::DATA_ROOT_KEY, "/srv/media").await,
        None
    );
}

/// A name only the stack on disk declares is known: its declaration is read without
/// holding the runtime, and the change is weighed rather than refused.
#[tokio::test]
async fn a_name_only_the_stack_on_disk_declares_is_weighed() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("declared-on-disk");
    let _ = std::fs::write(dir.join(".env.example"), "STACK_ONLY=1\n");
    let external = dir.leaked();
    let ctx = a_context()
        .over(crate::stack::Source::External(external))
        .build();
    let held = EnvFile::default();

    assert_eq!(refusal(&ctx, &held, "STACK_ONLY", "2").await, None);
    assert!(refusal(&ctx, &held, "NOT_DECLARED", "2").await.is_some());
}

/// The key a refusal tells the operator to record the household's address under is one
/// `config set` accepts, so the remedy is a command that works.
#[tokio::test]
async fn the_household_address_a_remedy_names_is_a_key_config_set_accepts() {
    let ctx = ctx_in(Path::new("/home/op/.config/lemonfiber"), Path::new("/data"));
    assert_eq!(
        refusal(
            &ctx,
            &EnvFile::parse(""),
            crate::config::HOUSEHOLD_HOST_KEY,
            "192.168.1.20"
        )
        .await,
        None
    );
}

/// The protocol the operator's indexer serves is torrent or usenet, and on a stack
/// downloading over one alone it is that one.
#[tokio::test]
async fn an_indexer_protocol_the_stack_does_not_download_over_is_refused() {
    let ctx = ctx_in(Path::new("/home/op/.config/lemonfiber"), Path::new("/data"));
    let torrents = EnvFile::parse("LEMONFIBER_TORRENT=on\n");
    let both = EnvFile::parse("LEMONFIBER_TORRENT=on\nLEMONFIBER_USENET=on\n");

    assert!(
        refusal(&ctx, &both, "INDEXER_PROTOCOL", "newznab")
            .await
            .is_some_and(|why| why.contains("torrent or usenet"))
    );
    assert!(
        refusal(&ctx, &torrents, "INDEXER_PROTOCOL", "usenet")
            .await
            .is_some_and(|why| why.contains("downloads over torrent alone"))
    );
    for (held, value) in [
        (&torrents, "torrent"),
        (&both, "usenet"),
        (&both, "Torrent"),
    ] {
        assert_eq!(
            refusal(&ctx, held, "INDEXER_PROTOCOL", value).await,
            None,
            "{value}"
        );
    }
}

/// A credential held only as the replacement waiting to take its place may be recorded by
/// name, since the one in force is then the operator's to give.
#[tokio::test]
async fn a_credential_whose_replacement_alone_is_held_is_known() {
    let config = lemonfiber_fixtures::scratch::Scratch::new("allowed-replacement-alone");
    let ctx = ctx_in(&config, Path::new("/data"));
    let held = EnvFile::parse("");
    let key = "MEDIA_ADAPTER_ADMIN_PASSWORD";
    assert!(refusal(&ctx, &held, key, "x").await.is_some());

    crate::test_support::recorded_as(
        &config.join(".env"),
        &crate::app::credentials::pending::pending(key),
        "waiting",
    );

    assert_eq!(refusal(&ctx, &held, key, "x").await, None);
}
