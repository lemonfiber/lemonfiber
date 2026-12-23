//! A start, a stop or a restart naming a service carrying each service declared `with` it,
//! and a start carrying the one each it names is declared `with`.

use super::carried;
use crate::plugin::Installed;
use crate::stack::compose::Action;
use crate::test_support::{a_placed, an_installed};

/// A plugin whose tracker runs only beside its application, and whose announcer runs only
/// beside the tracker, beside a database declared `with` nothing.
fn tracklog() -> Vec<Installed> {
    let mut tracker = a_placed("tracklog-tracker", &[], Some(3001));
    tracker.fields.with = Some("tracklog".to_owned());
    let mut announcer = a_placed("tracklog-announcer", &[], None);
    announcer.fields.with = Some("tracklog-tracker".to_owned());
    vec![an_installed(
        "tracklog",
        vec![
            a_placed("tracklog", &[], Some(3000)),
            tracker,
            announcer,
            a_placed("tracklog-db", &[], None),
        ],
    )]
}

/// Each of `ids`, owned.
fn named(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

#[test]
fn a_named_stop_or_restart_carries_every_service_declared_with_one_it_names() {
    let installed = tracklog();
    assert_eq!(
        carried(&Action::Stop(named(&["tracklog"])), &installed),
        Action::Stop(named(&[
            "tracklog",
            "tracklog-tracker",
            "tracklog-announcer"
        ]))
    );
    assert_eq!(
        carried(&Action::Restart(named(&["tracklog-tracker"])), &installed),
        Action::Restart(named(&["tracklog-tracker", "tracklog-announcer"]))
    );
    assert_eq!(
        carried(&Action::Stop(named(&["tracklog-announcer"])), &installed),
        Action::Stop(named(&["tracklog-announcer"])),
        "stopping a service stops nothing it runs beside"
    );
}

#[test]
fn a_named_start_carries_what_each_runs_beside_and_what_runs_beside_it() {
    let installed = tracklog();
    assert_eq!(
        carried(&Action::Start(named(&["tracklog-announcer"])), &installed),
        Action::Start(named(&[
            "tracklog-announcer",
            "tracklog-tracker",
            "tracklog"
        ]))
    );
    assert_eq!(
        carried(&Action::Start(named(&["tracklog"])), &installed),
        Action::Start(named(&[
            "tracklog",
            "tracklog-tracker",
            "tracklog-announcer"
        ]))
    );
    assert_eq!(
        carried(&Action::Start(named(&["tracklog-db"])), &installed),
        Action::Start(named(&["tracklog-db"]))
    );
}

#[test]
fn an_action_naming_no_service_is_left_as_it_is() {
    let installed = tracklog();
    for action in [
        Action::Up,
        Action::Down,
        Action::Start(Vec::new()),
        Action::Stop(Vec::new()),
        Action::Restart(Vec::new()),
        Action::Once("tracklog".to_owned()),
    ] {
        assert_eq!(carried(&action, &installed), action, "{action:?}");
    }
}

/// A machine with the tracklog plugin installed over a stack no guard moves in.
fn machine(name: &str) -> crate::app::Ctx {
    let env = crate::test_support::env_without_password(&format!("accompanied-{name}"));
    let stack = env.with_file_name("data").join("stack");
    let mut register = crate::plugin::Register::empty();
    for one in tracklog() {
        assert!(register.record(one).is_ok());
    }
    assert!(std::fs::write(
        env.with_file_name(crate::config::paths::PLUGINS),
        serde_json::to_string(&register).unwrap_or_default()
    )
    .is_ok());
    crate::test_support::a_context()
        .over(crate::test_support::unguarded_stack())
        .settings(crate::config::Settings {
            env_file: Some(env.to_path_buf()),
            stack_dir: Some(stack),
            ..crate::config::Settings::default()
        })
        .holding(env)
        .build()
}

#[tokio::test]
async fn a_stop_the_operator_names_stops_what_runs_beside_it_too() {
    let ctx = machine("stop");

    let command = crate::app::engine::invocation(&ctx, &[], &Action::Stop(named(&["tracklog"])))
        .await
        .map(|invocation| invocation.command)
        .unwrap_or_default();

    for service in ["tracklog", "tracklog-tracker", "tracklog-announcer"] {
        assert!(
            command.iter().any(|word| word == service),
            "{service}: {command:?}"
        );
    }
    assert!(
        !command.iter().any(|word| word == "tracklog-db"),
        "{command:?}"
    );
}
