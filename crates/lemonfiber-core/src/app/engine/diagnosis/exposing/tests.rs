use super::{alone, household_is_here, warned};
use crate::app::Ctx;
use crate::config::Settings;
use crate::plugin::{Placed, Reached};
use crate::test_support::{a_context, a_placed, an_installed, spoke};
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::Keyed;

/// The services of the stack and of a plugin with one service reached each way, on this
/// machine alone.
fn named(exposed: &[(String, String)], household_is_here: bool) -> Vec<String> {
    let reached = |service: &str, reached| Placed {
        reached,
        ..a_placed(service, &[], None)
    };
    let port = 8080;
    let hostname = "shown".to_owned();
    let group = None;
    let plugin = an_installed(
        "beside",
        vec![
            reached("kept", Some(Reached::Loopback { port, group: None })),
            reached(
                "shared",
                Some(Reached::Household {
                    port,
                    hostname: hostname.clone(),
                    group: None,
                }),
            ),
            reached(
                "fronted",
                Some(Reached::Proxied {
                    port,
                    hostname,
                    group,
                }),
            ),
            reached("silent", None),
        ],
    );
    let manifest = a_context().build().stack.manifest();
    let Ok(manifest) = manifest else {
        unreachable!("the embedded stack parses");
    };
    alone(&manifest, &[plugin], exposed, household_is_here)
}

fn holds(named: &[String], one: &str) -> bool {
    named.iter().any(|name| name == one)
}

/// Each service published on this machine alone is named as people know it, and none the
/// household reaches, none that publishes nothing and none the operator exposed.
#[test]
fn only_what_is_kept_to_this_machine_is_named() {
    let found = named(&[], false);
    for one in ["Sonarr", "Jellyfin", "kept"] {
        assert!(holds(&found, one), "{one}: {found:?}");
    }
    for other in ["Seerr", "shared", "fronted", "silent"] {
        assert!(!holds(&found, other), "{other}: {found:?}");
    }
    let exposed = [("sonarr".to_owned(), "on purpose".to_owned())];
    let found = named(&exposed, false);
    assert!(
        !holds(&found, "Sonarr") && holds(&found, "kept"),
        "{found:?}"
    );
}

/// Where the household's own services are kept to this machine too, they are named with them.
#[test]
fn a_household_service_kept_to_this_machine_is_named_too() {
    let found = named(&[], true);
    for one in ["Sonarr", "Seerr", "kept", "shared"] {
        assert!(holds(&found, one), "{one}: {found:?}");
    }
    assert!(!holds(&found, "silent"), "{found:?}");
}

/// A context whose settings hold `written`, over an engine of a version Docker names.
fn over(name: &str, written: &str) -> (Ctx, Scratch) {
    let dir = Scratch::named(name);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(std::fs::create_dir_all(&dir).is_ok());
    let env = dir.join(".env");
    assert!(std::fs::write(&env, written).is_ok());
    let version = r#"{"Version":"27.5.1","Components":[{"Name":"Engine"}]}"#;
    let info = r#"{"OperatingSystem":"Debian GNU/Linux 12"}"#;
    let answers = vec![("version", Ok(spoke(version))), ("info", Ok(spoke(info)))];
    let ctx = a_context()
        .runner(Keyed::answering(answers, Ok(spoke(""))))
        .settings(Settings {
            env_file: Some(env),
            ..Settings::default()
        })
        .build();
    (ctx, dir)
}

/// The household's services are kept to this machine where they are published on its loopback
/// address alone.
#[tokio::test]
async fn the_household_is_here_only_where_it_is_published_on_loopback() {
    for (at, written, here) in [
        ("unset", "", false),
        ("everywhere", "LAN_BIND=0.0.0.0\n", false),
        ("address", "LAN_BIND=192.168.1.10\n", false),
        ("loopback", "LAN_BIND=127.0.0.1\n", true),
        ("unread", "LAN_BIND=home\n", false),
    ] {
        let (ctx, _dir) = over(&format!("exposing-{at}"), written);
        assert_eq!(household_is_here(&ctx), here, "{at}");
        let said = warned(&ctx).await.map(|problem| problem.meaning);
        assert!(
            said.is_some_and(|said| said.contains("Sonarr") && said.contains("Seerr") == here),
            "{at}"
        );
    }
}
