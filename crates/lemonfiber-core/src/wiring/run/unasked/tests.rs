use lemonfiber_bundled::PINNED;

use super::{asking, problem, said, started};
use crate::app::Ctx;
use crate::error::Problem;

/// What people choose where they choose which accounts the household signs in with.
const ACCOUNTS: &str = "identity.source";

/// A machine set up and never started, keeping its files in a directory of its own.
fn fresh(named: &str) -> Ctx {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new(&format!("unasked-{named}"));
    let settings = crate::config::Settings {
        env_file: Some(scratch.join("config").join(".env")),
        stack_dir: Some(scratch.join("data").join("stack")),
        ..crate::config::Settings::default()
    };
    crate::test_support::a_context()
        .holding(scratch)
        .settings(settings)
        .build()
}

/// The stack `ctx` runs, with nothing installed.
fn manifest(ctx: &Ctx) -> lemonfiber_manifest::Manifest {
    match ctx.stack.manifest() {
        Ok(manifest) => manifest,
        Err(why) => unreachable!("the stack a test stands on reads: {why:?}"),
    }
}

/// The command the refusal of a choice for `capability` names first on `ctx`.
fn named(ctx: &Ctx, capability: &str) -> Option<String> {
    first(&problem(ctx, &manifest(ctx), &[], capability))
}

/// The command `problem` names first.
fn first(problem: &Problem) -> Option<String> {
    problem.remedies.first()?.detail.clone()
}

/// The smallest start that installs what would ask is named, beside every form the last start
/// named, since a start replaces the record of them.
#[test]
fn a_choice_nothing_installed_asks_for_yet_names_the_start_that_installs_what_does() {
    let ctx = fresh("started");
    assert_eq!(
        named(&ctx, ACCOUNTS).as_deref(),
        Some("lemonfiber up library")
    );

    let mut returning = crate::autostart::run::load(&ctx);
    returning.started(&["tv".to_owned()]);
    crate::autostart::run::save(&ctx, &returning);
    assert_eq!(
        named(&ctx, ACCOUNTS).as_deref(),
        Some("lemonfiber up tv library")
    );

    returning.stopped();
    crate::autostart::run::save(&ctx, &returning);
    assert_eq!(
        named(&ctx, ACCOUNTS).as_deref(),
        Some("lemonfiber up library")
    );
}

/// The refusal says in plain words what is being chosen, and which part asks for it.
#[test]
fn the_refusal_says_what_the_choice_is_about_and_who_asks_for_it() {
    let ctx = fresh("said");

    let refused = problem(&ctx, &manifest(&ctx), &[], ACCOUNTS);

    assert_eq!(
        refused.summary,
        "nothing installed here asks for identity.source yet"
    );
    assert!(
        refused
            .meaning
            .contains("whether a person is who they say they are")
            && refused
                .meaning
                .contains("asks for it, and lemonfiber installs it"),
        "{}",
        refused.meaning
    );
}

/// What only a plugin the operator installs asks for is answered with that plugin.
#[test]
fn a_choice_only_an_offered_plugin_asks_for_names_its_install() {
    let ctx = fresh("offered");
    let offered: Vec<_> = PINNED
        .iter()
        .filter(|one| one.first_party.plugin == "medusa")
        .copied()
        .collect();

    let asker = started(
        (&ctx, &manifest(&ctx)),
        &asking(&offered, &[], "download.torrent"),
        &[],
    );

    assert_eq!(
        first(&said("download.torrent", asker.as_ref())).as_deref(),
        Some("lemonfiber plugin install medusa")
    );
}

/// What is installed already would ask for nothing more, and what nothing in this build asks
/// for is said to be asked for by nothing.
#[test]
fn a_choice_nothing_in_this_build_would_ask_for_says_so() {
    let ctx = fresh("nothing");
    let parts = crate::test_support::adapted::installed_parts();
    let known = |capability: &str| asking(PINNED, &parts, capability);
    assert!(known(ACCOUNTS).is_empty());

    let refused = problem(&ctx, &manifest(&ctx), &[], "release.announce");

    assert_eq!(
        refused.summary,
        "nothing in this stack asks for release.announce"
    );
    assert_eq!(first(&refused).as_deref(), Some("lemonfiber wiring"));
}
