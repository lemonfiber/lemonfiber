use std::sync::Arc;
use std::time::Duration;

use super::{narrowed, narrowing};
use crate::app::Ctx;
use crate::autostart::run::tests::{named, ran};
use crate::autostart::run::{load, save};
use crate::ports::docker::{Health, Lifecycle};
use crate::stack::compose::Action;
use crate::test_support::{a_context, spoke, Reporting, Scripted};

/// A machine nothing was ever started on, keeping its files in a directory of its own.
fn never_started(place: &str) -> Ctx {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new(&format!("narrowed-{place}"));
    let settings = crate::config::Settings {
        env_file: Some(scratch.join("config").join(".env")),
        stack_dir: Some(scratch.join("data").join("stack")),
        ..crate::config::Settings::default()
    };
    let ctx = a_context().holding(scratch).settings(settings).build();
    crate::test_support::every_part_has_run(&ctx);
    ctx
}

/// A machine whose last start named `earlier`.
fn last_started(place: &str, earlier: &[&str]) -> Ctx {
    let ctx = never_started(place);
    let mut returning = load(&ctx);
    returning.started(&named(earlier));
    save(&ctx, &returning);
    ctx
}

/// What a start of `forms` says it leaves out, once it was carried out on `ctx`.
fn started(ctx: &Ctx, forms: &[&str]) -> Option<String> {
    narrowed(ctx, &Action::Up, &named(forms), &ran(Some(0), false))
}

/// A start beside a running form says what lemonfiber goes by now, and the start of both.
#[test]
fn a_start_that_leaves_out_what_the_last_one_named_says_so_and_names_the_start_of_both() {
    let said = started(&last_started("both", &["tv"]), &["library"]).unwrap_or_default();

    assert!(said.contains("now only looks after library:"), "{said}");
    assert!(said.ends_with("run lemonfiber up tv library."), "{said}");
    assert!(!said.contains("no longer runs"), "{said}");
}

/// What runs at set times only with the forms left out is named, since nothing else says that
/// it is not run any more.
#[test]
fn each_service_run_at_set_times_that_is_left_out_is_named() {
    let said = started(&last_started("times", &["auto"]), &["library"]).unwrap_or_default();

    assert!(said.contains("It no longer runs Recyclarr."), "{said}");
    assert!(said.ends_with("run lemonfiber up auto library."), "{said}");
}

/// Forms the last start holds already are not named again beside it, and a last start of
/// every form is answered with a start of every form.
#[test]
fn a_start_of_part_of_what_ran_names_the_last_start_alone() {
    let part = started(&last_started("part", &["full"]), &["library"]).unwrap_or_default();
    assert!(part.ends_with("run lemonfiber up full."), "{part}");

    let all = started(&last_started("all", &[]), &["library"]).unwrap_or_default();
    assert!(all.ends_with("run lemonfiber up."), "{all}");
}

/// A start that holds all the last one held has left nothing out.
#[test]
fn a_start_that_holds_all_the_last_one_held_says_nothing() {
    let ctx = last_started("wider", &["tv"]);
    for forms in [&["tv"][..], &["tv", "library"], &["auto"], &[]] {
        assert_eq!(started(&ctx, forms), None, "{forms:?}");
    }
}

/// The first start on a machine leaves out nothing that ran before it.
#[test]
fn the_first_start_says_nothing() {
    let ctx = never_started("first");

    assert_eq!(started(&ctx, &["tv"]), None);
}

/// Nothing is said of a start that was not carried out, of another act, or of the first start
/// since the stack was stopped.
#[test]
fn only_a_start_beside_what_runs_says_what_it_leaves_out() {
    let ctx = last_started("only", &["tv"]);
    let library = named(&["library"]);

    for report in [ran(Some(1), false), ran(None, true)] {
        assert_eq!(narrowed(&ctx, &Action::Up, &library, &report), None);
    }
    assert_eq!(
        narrowed(&ctx, &Action::Down, &library, &ran(Some(0), false)),
        None
    );

    let mut returning = load(&ctx);
    returning.stopped();
    save(&ctx, &returning);
    assert_eq!(started(&ctx, &["library"]), None);
}

/// Where what ran before cannot be read, or is no form this release knows, a start says so
/// before it and after it.
#[test]
fn a_start_beside_one_that_cannot_be_read_says_so() {
    let unknown = last_started("unknown", &["no-such-form"]);
    let damaged = last_started("damaged", &["tv"]);
    let record = crate::app::targets::beside_env(&damaged, crate::config::paths::AUTOSTART);
    assert!(record.is_some_and(|at| std::fs::write(at, "{").is_ok()));

    for (ctx, why) in [(unknown, "no-such-form"), (damaged, "")] {
        let before = narrowing(&ctx, &Action::Up, &named(&["library"])).unwrap_or_default();
        assert!(
            before.contains("cannot be said") && before.contains(why),
            "{before}"
        );
        assert_eq!(started(&ctx, &["library"]), Some(before));
    }
}

/// A machine that ran `tv` and holds every service of `library`, whose Compose does as asked.
fn after_tv(place: &str) -> Ctx {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new(&format!("narrowed-{place}"));
    let settings = crate::config::Settings {
        env_file: Some(scratch.join(".env")),
        stack_dir: Some(scratch.join("stack")),
        ..crate::config::Settings::default()
    };
    let mut ctx = a_context()
        .holding(scratch)
        .runner(Arc::new(Scripted(Ok(spoke("")))))
        .settings(settings)
        .build()
        .with_patience(Duration::ZERO)
        .with_http(lemonfiber_fixtures::http::Fake::silent())
        .with_program(crate::test_support::fencing::alone());
    crate::test_support::every_part_has_run(&ctx);
    let (_, plan) = crate::app::engine::resolved(&ctx, &named(&["library"]))
        .unwrap_or_else(|why| unreachable!("the form resolves: {why:?}"));
    let running: Vec<&str> = plan.services.iter().map(String::as_str).collect();
    ctx.seams.engine = Arc::new(Reporting::holding(
        &running,
        Lifecycle::Running,
        Health::Healthy,
    ));
    let mut returning = load(&ctx);
    returning.started(&named(&["tv"]));
    save(&ctx, &returning);
    ctx
}

/// A start that is waited on and one that is streamed both say what they leave out, once.
#[tokio::test]
async fn both_ways_of_starting_say_what_they_leave_out() {
    let library = named(&["library"]);
    let waited = after_tv("waited");
    let streamed = after_tv("streamed");
    let none = crate::app::Containers::default();

    for again in [false, true] {
        let up = crate::app::engine::lifecycle(&waited, &library, &Action::Up).await;
        let went = crate::app::started(&streamed, &library, &[], (Some(0), &none)).await;
        for report in [up, went] {
            assert_eq!(
                report.as_ref().ok().map(|report| report.narrowed.is_some()),
                Some(!again),
                "{report:?}"
            );
        }
    }
}
