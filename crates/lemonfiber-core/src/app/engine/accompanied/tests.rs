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
        carried(&Action::Stop(named(&["tracklog"])), &installed, &|_| false),
        Action::Stop(named(&[
            "tracklog",
            "tracklog-tracker",
            "tracklog-announcer"
        ]))
    );
    assert_eq!(
        carried(
            &Action::Restart(named(&["tracklog-tracker"])),
            &installed,
            &|_| false
        ),
        Action::Restart(named(&["tracklog-tracker", "tracklog-announcer"]))
    );
    assert_eq!(
        carried(
            &Action::Stop(named(&["tracklog-announcer"])),
            &installed,
            &|_| false
        ),
        Action::Stop(named(&["tracklog-announcer"])),
        "stopping a service stops nothing it runs beside"
    );
}

#[test]
fn a_named_start_carries_what_each_runs_beside_and_what_runs_beside_it() {
    let installed = tracklog();
    assert_eq!(
        carried(
            &Action::Start(named(&["tracklog-announcer"])),
            &installed,
            &|_| false
        ),
        Action::Start(named(&[
            "tracklog-announcer",
            "tracklog-tracker",
            "tracklog"
        ]))
    );
    assert_eq!(
        carried(&Action::Start(named(&["tracklog"])), &installed, &|_| false),
        Action::Start(named(&[
            "tracklog",
            "tracklog-tracker",
            "tracklog-announcer"
        ]))
    );
    assert_eq!(
        carried(&Action::Start(named(&["tracklog-db"])), &installed, &|_| {
            false
        }),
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
        assert_eq!(
            carried(&action, &installed, &|_| false),
            action,
            "{action:?}"
        );
    }
}

/// A machine with `installed` over a stack no guard moves in.
fn machine(name: &str, installed: Vec<Installed>) -> crate::app::Ctx {
    let env = crate::test_support::env_without_password(&format!("accompanied-{name}"));
    let stack = env.with_file_name("data").join("stack");
    let mut register = crate::plugin::Register::empty();
    for one in installed {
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
    let ctx = machine("stop", tracklog());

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

#[test]
fn a_start_or_a_restart_carries_no_service_held_back_nor_follows_one() {
    let installed = tracklog();
    let held = |service: &str| service == "tracklog-tracker";
    assert_eq!(
        carried(&Action::Start(named(&["tracklog"])), &installed, &held),
        Action::Start(named(&["tracklog"]))
    );
    assert_eq!(
        carried(&Action::Restart(named(&["tracklog"])), &installed, &held),
        Action::Restart(named(&["tracklog"]))
    );
    let host = |service: &str| service == "tracklog";
    assert_eq!(
        carried(
            &Action::Start(named(&["tracklog-tracker"])),
            &installed,
            &host
        ),
        Action::Start(named(&["tracklog-tracker", "tracklog-announcer"])),
        "a host held back is not started for what runs beside it"
    );
}

#[test]
fn a_stop_carries_every_service_declared_with_the_one_it_names_held_back_or_not() {
    let held = |service: &str| service != "tracklog";
    assert_eq!(
        carried(&Action::Stop(named(&["tracklog"])), &tracklog(), &held),
        Action::Stop(named(&[
            "tracklog",
            "tracklog-tracker",
            "tracklog-announcer"
        ]))
    );
}

/// Each word of the command a named start of the tracklog application comes to on `ctx`.
async fn starting_tracklog(ctx: &crate::app::Ctx) -> Vec<String> {
    crate::app::engine::invocation(ctx, &[], &Action::Start(named(&["tracklog"])))
        .await
        .map(|invocation| invocation.command)
        .unwrap_or_default()
}

/// tracklog, with its tracker reading a setting only the operator gives, which nobody gave.
fn tracklog_waiting_for_a_value() -> Vec<Installed> {
    use lemonfiber_manifest::container::{Constant, RecordedWith, Setting, Value};
    let mut installed = tracklog();
    for placed in installed.iter_mut().flat_map(|one| one.services.iter_mut()) {
        if placed.service == "tracklog-tracker" {
            placed.fields.env = [(
                "ANNOUNCE".to_owned(),
                Value::Setting(Setting {
                    setting: "tracklog:announce".to_owned(),
                    default: Constant::Text(String::new()),
                    recorded_with: Some(RecordedWith::Minted),
                    was: None,
                    needs: lemonfiber_manifest::container::choices::Needs::new(),
                    one_of: None,
                    description: None,
                    reached_at: false,
                }),
            )]
            .into();
        }
    }
    installed
}

/// tracklog, with its tracker owing the proof that it speaks a contract, asked and not held.
fn tracklog_owing() -> Vec<Installed> {
    let mut installed = tracklog();
    for one in &mut installed {
        for placed in &mut one.services {
            if placed.service == "tracklog-tracker" {
                placed.speaks = vec!["network.egress-guard@1".to_owned()];
            }
        }
        one.owed = vec![crate::plugin::speaking("tracklog-tracker").proof];
        one.marked = vec![crate::test_support::a_mark("tracklog-tracker")];
    }
    installed
}

#[tokio::test]
async fn a_named_start_never_carries_a_service_beside_it_that_waits_for_a_value() {
    let ctx = machine("valued", tracklog_waiting_for_a_value());

    let command = starting_tracklog(&ctx).await;

    assert!(command.iter().any(|word| word == "tracklog"), "{command:?}");
    for held in ["tracklog-tracker", "tracklog-announcer"] {
        assert!(
            !command.iter().any(|word| word == held),
            "{held}: {command:?}"
        );
    }
}

#[tokio::test]
async fn a_named_start_never_carries_a_service_beside_it_whose_owed_proof_did_not_hold() {
    let ctx = machine("owed", tracklog_owing());

    let command = starting_tracklog(&ctx).await;

    assert!(command.iter().any(|word| word == "tracklog"), "{command:?}");
    for held in ["tracklog-tracker", "tracklog-announcer"] {
        assert!(
            !command.iter().any(|word| word == held),
            "{held}: {command:?}"
        );
    }
}
