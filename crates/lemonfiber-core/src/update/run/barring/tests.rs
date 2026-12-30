use lemonfiber_manifest::container::Data;

use super::super::moving::Read;
use super::super::{over, Asked, Underway};
use super::{barred, barring, Barring, Standing};
use crate::app::plugins::MoveOffered;
use crate::app::Ctx;
use crate::plugin::Installed;
use crate::test_support::{a_context, a_password, a_placed, an_installed, env_at};

/// The two plugins whose services take no data from before version 12.
const PLUGINS: [&str; 2] = ["comics", "books"];

/// A part of the stack the bundle offers to move onto its plugin.
const OFFERED: &str = "sonarr";

/// The version of `plugin` on offer: its one service, of the same name, takes data from
/// version 12 on.
fn pinned(plugin: &str) -> Installed {
    let mut placed = a_placed(plugin, &[], None);
    placed.fields.data = Some(Data {
        from: "12".to_owned(),
        asked: None,
    });
    an_installed(plugin, vec![placed])
}

/// The update of `plugin`, read.
fn offered(plugin: &str) -> Read {
    Read {
        offered: MoveOffered {
            plugin: plugin.to_owned(),
            service: plugin.to_owned(),
            configured_by: None,
            from: Some("0.19.2".to_owned()),
            shipped_in: None,
            withdrawn: None,
            changes: Vec::new(),
            interrupts: Vec::new(),
            taking: Vec::new(),
            reaching: Vec::new(),
            approvals: Vec::new(),
        },
        agreement: Ok("its-update".to_owned()),
        taking: Vec::new(),
        reaching: Vec::new(),
        approvals: Vec::new(),
        standing: Vec::new(),
        changes: Vec::new(),
        interrupts: vec![plugin.to_owned()],
    }
}

/// A machine whose stack holds data of each of `holding`, written by no version that is said.
fn machine(name: &str, holding: &[&str]) -> Ctx {
    let env_file = env_at(name, &a_password());
    let stack = env_file.with_file_name("data").join("stack");
    let ctx = a_context()
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(stack),
            ..crate::config::Settings::default()
        })
        .holding(env_file)
        .build();
    let stack = crate::app::project::directory(&ctx).unwrap_or_default();
    for service in holding {
        let at = crate::plugin::configuration(&stack, service);
        assert!(std::fs::create_dir_all(&at).is_ok());
        assert!(std::fs::write(at.join("library.db"), "years of it").is_ok());
    }
    ctx
}

/// **Every service in the way is named in one answer**, with the update to run again once
/// none is; one without data of its own is not in the way.
#[tokio::test]
async fn every_service_in_the_way_is_named_in_one_answer() {
    let read = PLUGINS.map(offered);

    let both = barring(&machine("barring-both", &PLUGINS), &read, |plugin| {
        Some(pinned(plugin))
    })
    .await;
    let one = barring(&machine("barring-one", &PLUGINS[..1]), &read, |plugin| {
        Some(pinned(plugin))
    })
    .await;
    let none = barring(&machine("barring-none", &[]), &read, |plugin| {
        Some(pinned(plugin))
    })
    .await;

    let named = |barring: &Barring| -> Vec<String> {
        let found = barring.in_the_way.iter();
        found.map(|one| one.service.clone()).collect()
    };
    assert_eq!(named(&both), PLUGINS);
    assert_eq!(both.then.join(" "), "lemonfiber update stack");
    assert_eq!(named(&one), PLUGINS[..1]);
    assert_eq!(none, Barring::default());
}

/// An update something stands in the way of takes nothing, and has failed where it was told
/// to act.
#[tokio::test]
async fn an_update_something_stands_in_the_way_of_takes_nothing() {
    let read = PLUGINS.map(offered);
    let stands = barring(&machine("barring-taken", &PLUGINS), &read, |plugin| {
        Some(pinned(plugin))
    })
    .await;

    for (confirm, state) in [
        (true, Standing::Failed),
        (false, Standing::UpdatesAvailable),
    ] {
        let asked = Asked {
            approved: Vec::new(),
            service: None,
            confirm,
            underway: Underway::Unsaid,
            offer: None,
        };
        let report = barred(Vec::new(), stands.clone(), &read, &asked);

        assert_eq!(report.state, state);
        assert_eq!(report.barring, stands);
        assert!(report.moved.is_empty() && report.interrupts.is_empty());
        assert_eq!(report.backup, None);
        assert_eq!(report.moves.len(), PLUGINS.len());
    }
}

/// A plugin the build pins no version of stands in nothing's way, and neither does anything
/// where there is no stack to hold data.
#[tokio::test]
async fn what_is_not_pinned_or_has_no_stack_is_not_in_the_way() {
    let read = PLUGINS.map(offered);
    let mut unstacked = machine("barring-unstacked", &PLUGINS);
    unstacked.stack = crate::stack::Source::Embedded(&crate::stack::BUNDLED);
    unstacked.settings.stack_dir = None;

    let unpinned = barring(&machine("barring-unpinned", &PLUGINS), &read, |_| None).await;
    let unstacked = barring(&unstacked, &read, |plugin| Some(pinned(plugin))).await;

    assert_eq!(unpinned, Barring::default());
    assert_eq!(unstacked, Barring::default());
}

/// **The whole update takes nothing over data a part on offer does not take**, told to act or
/// not, and names that part.
#[tokio::test]
async fn an_update_over_data_a_part_does_not_take_changes_nothing() {
    let ctx = machine("barring-whole", &[OFFERED])
        .with_images(lemonfiber_fixtures::pulled::Pulled::holding(Vec::new()));
    crate::test_support::every_part_has_run(&ctx);

    for confirm in [false, true] {
        let asked = Asked {
            approved: Vec::new(),
            service: Some(OFFERED.to_owned()),
            confirm,
            underway: Underway::Unsaid,
            offer: None,
        };
        let read = over(&ctx, asked, |plugin| Some(pinned(plugin))).await;

        let Ok(report) = read else {
            unreachable!("the update is read: {read:?}");
        };
        let named: Vec<&str> = report
            .barring
            .in_the_way
            .iter()
            .map(|one| one.service.as_str())
            .collect();
        assert_eq!(named, [OFFERED]);
        assert!(report.moved.is_empty() && report.guards.is_empty());
        assert_eq!(report.backup, None);
        assert!(crate::app::plugins::read_or_empty(&ctx)
            .installed()
            .is_empty());
    }
}
