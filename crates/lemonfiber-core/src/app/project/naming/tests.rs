use lemonfiber_fixtures::ports::Renamed;
use lemonfiber_manifest::container::{Constant, Setting, Value};

use crate::app::Ctx;
use crate::platform::Environment;
use crate::plugin::Installed;
use crate::test_support::Holds as _;

/// A Mac called `name`, running the stack this build carries.
fn machine(test: &str, name: Option<&str>) -> Ctx {
    let env = crate::test_support::env_without_password(test);
    let mut ctx = crate::test_support::a_context()
        .over(crate::test_support::embedded())
        .build()
        .with_site(Renamed::called(name));
    ctx.environment = Environment::MacOs;
    ctx.settings.stack_dir = Some(env.with_file_name("data").join("stack"));
    ctx.settings.env_file = Some(env.to_path_buf());
    ctx.holding(env)
}

/// A plugin whose service is told the addresses it answers at, where `told`.
fn viewer(told: bool) -> Vec<Installed> {
    let mut service = crate::test_support::a_placed("viewer", &[], None);
    service.fields.env.insert(
        "HOSTS".to_owned(),
        Value::Setting(Setting {
            setting: "viewer:hosts".to_owned(),
            default: Constant::Text(String::new()),
            recorded_with: None,
            was: None,
            needs: lemonfiber_manifest::container::choices::Needs::new(),
            one_of: None,
            description: None,
            reached_at: told,
        }),
    );
    vec![crate::test_support::an_installed("viewer", vec![service])]
}

#[tokio::test]
async fn a_machines_name_is_kept_for_a_service_told_where_it_answers() {
    let ctx = machine("naming-kept", Some("my-mac"));

    super::readied(&ctx, &[], &viewer(true)).await;

    assert_eq!(super::super::machine_name(&ctx).as_deref(), Some("my-mac"));
}

#[tokio::test]
async fn a_machine_that_no_longer_says_its_name_is_written_under_none() {
    let mut ctx = machine("naming-gone", Some("my-mac"));
    super::readied(&ctx, &[], &viewer(true)).await;
    ctx = ctx.with_site(Renamed::called(None));

    super::readied(&ctx, &[], &viewer(true)).await;

    assert_eq!(super::super::machine_name(&ctx), None);
}

#[tokio::test]
async fn it_is_asked_only_where_a_service_is_told_it_and_the_household_handed_it() {
    let site = Renamed::called(Some("my-mac"));
    let ctx = machine("naming-unasked", None).with_site(site.clone());
    let mut linux = ctx.clone();
    linux.environment = Environment::LinuxNative;

    super::readied(&ctx, &[], &viewer(false)).await;
    super::readied(&linux, &[], &viewer(true)).await;
    super::readied(&ctx.clone().rehearsing(), &[], &viewer(true)).await;

    assert_eq!(site.times(), 0);
    assert_eq!(super::super::machine_name(&ctx), None);
}
