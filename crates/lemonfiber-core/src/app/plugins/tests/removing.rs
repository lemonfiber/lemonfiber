//! Taking a plugin off, and what goes with it.

use lemonfiber_fixtures::heard::Heard;

use super::*;

/// A rehearsed removal on a machine with no stack is refused by the layer that looks
/// for the record, as the real one is.
#[tokio::test]
async fn a_rehearsed_removal_with_nowhere_to_look_is_refused_as_the_real_one_is() {
    let ctx = proving(
        "no-stack-rehearsed",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("no-stack-rehearsed", PROVING)).await),
        Some(1)
    );
    let mut nowhere = ctx;
    nowhere.settings.stack_dir = None;
    nowhere.stack = crate::test_support::embedded();
    nowhere.dry_run = true;
    assert_eq!(refusal(removing(&nowhere, "komga").await), "UNDO-4");
}

/// A disk that refuses partway through a removal's reversal is reported, and the
/// plugin stays on the record — the next removal is what finishes it, rather than a
/// record that says it is gone with its files still on the disk.
#[cfg(unix)]
#[tokio::test]
async fn a_removal_the_disk_refuses_partway_leaves_the_plugin_recorded() {
    use std::os::unix::fs::PermissionsExt as _;

    let ctx = proving(
        "removal-refused-partway",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("removal-refused-partway", PROVING)).await),
        Some(1)
    );
    let config = stack_of(&ctx).join("config");
    let locked = std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o500));

    let stopped = refusal(removing(&ctx, "komga").await);

    let _ = std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o700));
    assert!(locked.is_ok());
    assert_eq!(stopped, crate::error::codes::setup::NOT_REMOVED.to_string());
    assert_eq!(
        counted(reading(&ctx).await),
        Some(1),
        "it is still recorded"
    );
}

/// A narrator that notes, as it hears each line, whether the container had already
/// been taken off by then — which is the whole of what *before* means here.
fn heard_beside(runner: &Arc<Recording>) -> Arc<Heard> {
    let runner = Arc::clone(runner);
    Arc::new(Heard::watching(move || runner.ran("rm")))
}

/// What stops is named before anything does, and named by service. The report of a
/// real removal arrives after the containers are gone, so a removal that only put it
/// there would be telling an operator about something already past.
#[tokio::test]
async fn what_a_removal_stops_is_said_before_it_stops_it() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = proving("interrupting", runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("interrupting", PROVING)).await),
        Some(1)
    );
    let heard = heard_beside(&runner);
    ctx.narrator = heard.clone();

    let gone = removal(removing(&ctx, "komga").await);

    assert_eq!(
        gone.map(|one| one.interrupts),
        Some(vec!["komga".to_owned()]),
        "the report names the service it took away"
    );
    assert_eq!(
        heard.said_while(),
        vec![(
            "removing komga stops komga — for good, since nothing is left to start again"
                .to_owned(),
            false
        )],
        "said once, and while the container was still there"
    );
    assert!(runner.ran("rm"), "and then it was taken off");
}

/// A rehearsal names the same services in its report and says nothing aloud: it
/// stops nothing, and the report is read before anybody agrees to the real run.
#[tokio::test]
async fn a_rehearsed_removal_names_what_it_would_stop_and_says_nothing_aloud() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = proving("interrupting-rehearsed", runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("interrupting-rehearsed", PROVING)).await),
        Some(1)
    );
    let heard = heard_beside(&runner);
    ctx.narrator = heard.clone();
    ctx.dry_run = true;

    let would = removal(removing(&ctx, "komga").await);

    assert_eq!(
        would.map(|one| one.interrupts),
        Some(vec!["komga".to_owned()])
    );
    assert_eq!(
        heard.said().len(),
        0,
        "nothing is said aloud about a stop that is not happening"
    );
}

/// Taking one of two off leaves the record holding the other, rather than being
/// taken away with it.
#[tokio::test]
async fn removing_one_of_two_leaves_the_record_holding_the_other() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("two-of-them", runner, answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("two-of-them", PROVING)).await),
        Some(1)
    );
    let second = PROVING
        .replace("\"komga\"", "\"kavita\"")
        .replace("25600", "25601");
    assert_eq!(
        counted(installing(&ctx, &source("two-of-them-again", &second)).await),
        Some(2)
    );

    let gone = removal(removing(&ctx, "komga").await);
    assert!(gone.as_ref().is_some_and(|one| one.removed));
    assert!(document(&ctx).is_empty(), "its entry left the project");
    assert!(
        std::fs::read_to_string(project_of(&ctx))
            .is_ok_and(|project| project.contains("\n  kavita:\n")),
        "and the other's stayed in it"
    );
    assert_eq!(
        counted(reading(&ctx).await),
        Some(1),
        "the other is still there"
    );
    assert!(
        record_of(&ctx).exists(),
        "and the record is kept rather than taken away"
    );
}

/// A stack this build cannot read stops a removal before it takes anything,
/// because what the machine would be left without cannot be answered without it —
/// and answering *nothing* would be a guess with a removal attached to it.
#[tokio::test]
async fn a_removal_on_an_unreadable_stack_is_refused_before_it_takes_anything() {
    let ctx = proving(
        "unreadable-stack",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("unreadable-stack", PROVING)).await),
        Some(1)
    );
    let blind = a_context()
        .over(crate::test_support::nowhere())
        .settings(ctx.settings.clone())
        .build();
    assert_eq!(
        refusal(removing(&blind, "komga").await),
        crate::error::codes::stack::STACK_UNREADABLE.to_string()
    );
    assert!(!document(&ctx).is_empty(), "and nothing of its was taken");
}

/// A rehearsal says what would go back and touches none of it. A removal an
/// operator has not agreed to yet is a reading, and a reading that removed a
/// container would be the write done to describe itself.
#[tokio::test]
async fn rehearsing_a_removal_says_what_would_go_back_and_takes_nothing() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("rehearsed-removal", runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("rehearsed-removal", PROVING)).await),
        Some(1)
    );
    let mut rehearsing = ctx;
    rehearsing.dry_run = true;
    let gone = removal(removing(&rehearsing, "komga").await);

    assert_eq!(gone.as_ref().map(|one| one.removed), Some(false));
    assert!(
        gone.is_some_and(|one| one.went_back.rehearsed && !one.went_back.reversed.is_empty()),
        "it names what would go back"
    );
    assert!(!document(&rehearsing).is_empty(), "and none of it went");
    assert!(
        !runner.ran("rm"),
        "nothing was taken off the machine either"
    );
    assert_eq!(counted(reading(&rehearsing).await), Some(1));
}

/// A name nothing is installed under is refused, and the refusal says what is —
/// because the commonest reason to reach it is a name spelled the way an operator
/// remembers it rather than the way the plugin declares it.
#[tokio::test]
async fn removing_something_that_is_not_installed_is_refused_naming_what_is() {
    let ctx = proving(
        "not-installed",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        refusal(removing(&ctx, "komga").await),
        "PLUGIN-10",
        "on a machine with nothing installed"
    );
    assert_eq!(
        counted(installing(&ctx, &source("not-installed", PROVING)).await),
        Some(1)
    );
    let (code, said) = refused(removing(&ctx, "komgaa").await);
    assert_eq!(code, "PLUGIN-10");
    assert!(
        said.contains("What is installed: komga"),
        "it names what is there: {said}"
    );
}

/// A container the engine would not take off is named as still standing, because
/// *some of it worked* is the sentence that sends somebody looking by hand — and
/// the exit status says so rather than reporting a removal that worked.
#[tokio::test]
async fn a_removal_whose_container_would_not_come_off_names_it_as_still_standing() {
    let runner = Keyed::answering(
        vec![("rm", Ok(engine_refused("no such container")))],
        Ok(spoke("")),
    );
    let ctx = proving("stuck-removal", runner, answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("stuck-removal", PROVING)).await),
        Some(1)
    );

    let gone = removal(removing(&ctx, "komga").await);
    assert!(
        gone.as_ref().is_some_and(|one| one
            .went_back
            .left
            .iter()
            .any(|left| left.target == "komga" && left.because.contains("could not be taken off"))),
        "the container is named with the reason it is still there"
    );
    assert!(
        gone.is_some_and(|one| one.removed),
        "and the record is written all the same: the files went back, so a plugin \
             the register still named would be a plugin nothing describes"
    );
}

/// A machine with nowhere to look for what was changed is refused by the rollback
/// layer, in the rollback layer's own words. A removal that answered anyway would
/// be reporting a plugin as gone on the strength of a record it never read.
#[tokio::test]
async fn a_removal_with_nowhere_to_look_for_the_record_is_refused_by_the_layer_that_looks() {
    let ctx = proving(
        "no-stack",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("no-stack", PROVING)).await),
        Some(1)
    );

    let mut nowhere = ctx;
    nowhere.settings.stack_dir = None;
    nowhere.stack = crate::test_support::embedded();

    assert_eq!(
        refusal(removing(&nowhere, "komga").await),
        "UNDO-4",
        "the layer that looks for the record is the one that says it cannot"
    );
}

/// A register that cannot be rewritten stops a removal the way it stops an
/// install, and says what the run left.
#[tokio::test]
async fn a_register_that_cannot_be_rewritten_stops_the_removal() {
    let ctx = proving(
        "unwritable-removal",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("unwritable-removal", PROVING)).await),
        Some(1)
    );
    let register = record_of(&ctx);
    assert!(unrewritable(&register));

    let (code, said) = refused(removing(&ctx, "komga").await);
    assert_eq!(code, "PLUGIN-8");
    assert!(said.contains("was put back"), "{said}");

    let _ = std::fs::remove_dir_all(staging_of(&register));
}

/// **A removal inherits the rollback layer's refusals rather than restating them.**
/// A setting somebody has set by hand since is drift, and putting it back would
/// discard their edit — so the removal refuses and says what the file holds instead
/// of overwriting it.
#[tokio::test]
async fn a_setting_edited_since_the_install_refuses_the_removal() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("drifted", runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("drifted", PROVING)).await),
        Some(1)
    );

    // A setting the plugin is on the record as having written, and an operator's
    // own value in the file where that change would be put back.
    let key = "LEMONFIBER_PLUGIN_TEST_KEY";
    journal_a_set(&ctx, "plugin komga", key, "what the plugin wrote");
    let _ = ctx
        .settings
        .env_file
        .as_deref()
        .map(|file| crate::config::store::set(file, key, "what the operator wrote"));

    let (code, said) = refused(removing(&ctx, "komga").await);
    assert_eq!(
        code, "UNDO-3",
        "the rollback layer's own refusal, not a second one"
    );
    assert!(
        said.contains("somebody has set it since"),
        "and its own words: {said}"
    );
    assert!(
        !runner.ran("rm"),
        "and refused before anything was taken: a removal that stopped the container \
             and then refused would leave a plugin recorded as installed and not running"
    );
    assert_eq!(
        counted(reading(&ctx).await),
        Some(1),
        "it is still installed"
    );
}

/// A plugin whose id is one of lemonfiber's own operations takes none of that
/// operation's changes with it when it is removed: neither a setting it wrote nor a
/// directory it made.
#[tokio::test]
async fn a_plugin_named_after_an_operation_takes_none_of_its_changes() {
    let ctx = proving(
        "named-apply",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    let apply = PROVING.replacen("id          = \"komga\"", "id          = \"apply\"", 1);
    assert_eq!(
        counted(installing(&ctx, &source("named-apply", &apply)).await),
        Some(1)
    );
    let key = "LEMONFIBER_PLUGIN_TEST_KEY";
    journal_a_set(&ctx, crate::wizard::APPLY, key, "what setup wrote");
    let _ = ctx
        .settings
        .env_file
        .as_deref()
        .map(|file| crate::config::store::set(file, key, "what setup wrote"));
    let made = stack_of(&ctx).with_file_name("media");
    journal_a_made(&ctx, crate::wizard::APPLY, &made);

    let gone = removal(removing(&ctx, "apply").await);

    assert!(gone.is_some_and(|one| one.removed), "it is removed");
    assert_eq!(setting(&ctx, key).as_deref(), Some("what setup wrote"));
    assert!(made.is_dir(), "the directory setup made is still there");
}

/// A path made under a plugin's bare id is that plugin's, and goes back with it, where
/// the id names no operation of lemonfiber's.
#[tokio::test]
async fn a_path_made_under_the_bare_id_goes_back_with_the_plugin() {
    let ctx = proving(
        "bare-id",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("bare-id", PROVING)).await),
        Some(1)
    );
    let made = stack_of(&ctx).join("config/komga-cache");
    journal_a_made(&ctx, "komga", &made);

    let gone = removal(removing(&ctx, "komga").await);

    assert!(gone.is_some_and(|one| one.removed), "it is removed");
    assert!(!made.exists(), "what it made under its bare id is gone");
}

/// What a service wrote into its own directory stays with a removal that worked: it is said
/// with where it is and how to remove it, and nothing is left that did not go back.
#[tokio::test]
async fn what_a_service_wrote_itself_stays_and_is_named_without_failing_the_removal() {
    let ctx = proving(
        "own-files",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("own-files", PROVING)).await),
        Some(1)
    );
    let Some(project) = crate::app::project::directory(&ctx) else {
        unreachable!("the machine keeps a project")
    };
    let own = crate::plugin::configuration(&project, "komga");
    journal_a_made(&ctx, "komga", &own);
    journal_a_made(&ctx, "komga", &own.join("deeper"));
    assert!(std::fs::write(own.join("deeper/written.db"), "x").is_ok());

    let gone = removal(removing(&ctx, "komga").await);

    let back = gone.map(|one| one.went_back).unwrap_or_default();
    assert!(back.left.is_empty(), "{:?}", back.left);
    let named: Vec<&str> = back
        .noted
        .iter()
        .filter(|one| one.because.contains("komga wrote there itself"))
        .map(|one| one.target.as_str())
        .collect();
    assert_eq!(named, [own.display().to_string()], "named once, at its top");
    assert!(own.join("deeper/written.db").is_file(), "and it is there");
}

/// A directory left because another plugin has a file in it is named with whose it is, and
/// nobody is told to delete it.
#[tokio::test]
async fn a_directory_another_plugin_uses_stays_and_says_whose_files_are_in_it() {
    let ctx = proving(
        "shared-files",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("shared-files", PROVING)).await),
        Some(1)
    );
    let kavita = PROVING.replace("komga", "kavita").replace("25600", "25700");
    assert_eq!(
        counted(installing(&ctx, &source("shared-files-beside", &kavita)).await),
        Some(2)
    );
    let Some(project) = crate::app::project::directory(&ctx) else {
        unreachable!("the machine keeps a project")
    };
    let both = project.join("shared");
    journal_a_made(&ctx, "komga", &both);
    assert!(std::fs::write(both.join("kavita.json"), "{}").is_ok());
    let path = both.join("kavita.json").display().to_string();
    journal(
        &ctx,
        Change {
            at: ctx.stamp(),
            operation: crate::plugin::owner("kavita"),
            target: path.clone(),
            kind: crate::journal::Kind::Made { path },
        },
    );

    let gone = removal(removing(&ctx, "komga").await);

    let back = gone.map(|one| one.went_back).unwrap_or_default();
    assert!(back.left.is_empty(), "{:?}", back.left);
    let said = back
        .noted
        .iter()
        .find(|one| one.target == both.display().to_string())
        .map(|one| one.because.clone())
        .unwrap_or_default();
    assert!(said.contains("files of kavita are in it"), "{said}");
    assert!(!said.contains("delete"), "{said}");
}

/// A directory holding a file nobody here accounts for is still reported as left.
#[tokio::test]
async fn a_directory_holding_what_nobody_accounts_for_stays_a_change_that_did_not_go_back() {
    let ctx = proving(
        "unaccounted-files",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("unaccounted-files", PROVING)).await),
        Some(1)
    );
    let Some(project) = crate::app::project::directory(&ctx) else {
        unreachable!("the machine keeps a project")
    };
    let made = project.join("elsewhere");
    journal_a_made(&ctx, "komga", &made);
    assert!(std::fs::write(made.join("whose"), "").is_ok());

    let gone = removal(removing(&ctx, "komga").await);

    let left = gone.map(|one| one.went_back.left).unwrap_or_default();
    assert!(
        left.iter()
            .any(|one| one.target == made.display().to_string()),
        "{left:?}"
    );
}

/// A directory a plugin made on the way to where the project is kept is the project's,
/// and stays when the plugin goes.
#[tokio::test]
async fn the_directories_the_project_lies_in_stay_when_the_plugin_that_made_them_goes() {
    let ctx = proving(
        "project-lies",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("project-lies", PROVING)).await),
        Some(1)
    );
    let Some(project) = crate::app::project::directory(&ctx) else {
        unreachable!("the machine keeps a project")
    };
    let _ = std::fs::create_dir_all(&project);
    journal_a_made(&ctx, "komga", &project);
    journal_a_made(&ctx, "komga", project.parent().unwrap_or(&project));

    let gone = removal(removing(&ctx, "komga").await);

    assert!(
        gone.is_some_and(|one| one.removed && one.went_back.left.is_empty()),
        "it is removed, and nothing is left that it was asked to put back"
    );
    assert!(project.is_dir(), "the project's directory is still there");
}

/// A project the operator edited since lemonfiber wrote it is not written over by a
/// removal, which says so.
#[tokio::test]
async fn a_removal_over_an_edited_project_is_refused_naming_it() {
    let ctx = proving(
        "removal-edited",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("removal-edited", PROVING)).await),
        Some(1)
    );
    let project = crate::app::project::path(&ctx).unwrap_or_default();
    assert!(std::fs::write(&project, "services: {}\n# mine\n").is_ok());

    let refused = removing(&ctx, "komga").await;

    assert!(
        refused.is_err_and(|problem| problem.code == crate::error::codes::stack::PROJECT_EDITED),
        "refused, naming the edit"
    );
}

/// What the environment file holds for `key`.
fn setting(ctx: &Ctx, key: &str) -> Option<String> {
    ctx.settings
        .env_file
        .as_deref()
        .and_then(|file| crate::config::store::read(file).ok())
        .and_then(|file| file.get(key).map(str::to_owned))
}

/// A credential kept for the plugin's service goes with the plugin, and one kept under
/// a name that is not the plugin's stays.
#[tokio::test]
async fn a_credential_kept_for_the_plugin_goes_with_it() {
    let ctx = proving(
        "credential-kept",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("credential-kept", PROVING)).await),
        Some(1)
    );
    let file = ctx.settings.env_file.clone().unwrap_or_default();
    let _ = crate::config::store::set(&file, "PLUGIN_KOMGA_KOMGA_PASSWORD", "minted");
    let _ = crate::config::store::set(&file, "KOMGA_PASSWORD", "somebody else's");

    let gone = removal(removing(&ctx, "komga").await);

    assert!(gone.is_some_and(|one| one.removed), "it is removed");
    let read = crate::config::store::read(&file).unwrap_or_default();
    assert_eq!(read.get("PLUGIN_KOMGA_KOMGA_PASSWORD"), None);
    assert_eq!(read.get("KOMGA_PASSWORD"), Some("somebody else's"));
    let held =
        crate::settings::Secrets::at(&file.with_file_name("secrets.json")).unwrap_or_default();
    assert_eq!(held.value("PLUGIN_KOMGA_KOMGA_PASSWORD"), None);
    assert_eq!(held.value("KOMGA_PASSWORD"), None);
    for left in ["settings.json", "settings.json.lock"] {
        assert!(
            !file.with_file_name(left).exists(),
            "{left} was left behind"
        );
    }
}

/// And the one refusal that is not a refusal: a change that re-points where data
/// lives goes back and says plainly that the data does not move with it.
#[tokio::test]
async fn re_pointing_where_data_lives_says_the_data_does_not_move_back() {
    let ctx = proving(
        "repointed",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("repointed", PROVING)).await),
        Some(1)
    );
    journal_a_set(
        &ctx,
        "plugin komga",
        crate::config::DATA_ROOT_KEY,
        "/srv/elsewhere",
    );

    let gone = removal(removing(&ctx, "komga").await);
    assert!(
        gone.as_ref().is_some_and(|one| one.removed),
        "it is removed rather than refused"
    );
    assert!(
        gone.is_some_and(|one| one
            .went_back
            .noted
            .iter()
            .any(|note| note.because.contains("data does not move with it"))),
        "and the reversal says plainly that the library stays where it was moved to"
    );
}

/// **What a plugin contributed goes with it, and the run afterwards reads as one on
/// a machine that never saw it.** Compared whole rather than checked for an absent
/// row, because *answers exactly as* is a claim about the report and not about the
/// absence of one line in it.
///
/// Nothing withdraws anything. The rows a diagnosis runs are read from the register
/// on every run, so a plugin taken out of the register takes its rows with it —
/// which is why there is no withdrawal to get wrong.
#[tokio::test]
async fn what_a_plugin_contributed_goes_with_it_when_the_plugin_does() {
    let ctx = proving(
        "withdrawing",
        Arc::new(Recording::answering(Ok(spoke("")))),
        Fake::by_path(vec![
            (
                "/api/v1/libraries",
                lemonfiber_fixtures::http::Answer::reply(200, "[]"),
            ),
            (
                "/api/v1/claim",
                lemonfiber_fixtures::http::Answer::reply(200, "{}"),
            ),
        ]),
    );
    // Every finding but the one that counts lemonfiber's own files. A machine that
    // has installed and removed a plugin has a history of having done so, and the
    // journal holding it is one of the files whose permissions are checked. That is
    // a true fact about the machine and must not be erased: what the rule asks to go
    // is what the plugin contributed, not the record that it was here.
    let looked = || async {
        crate::app::diagnose(&ctx, &crate::doctor::Narrowing::Suite, false)
            .await
            .map(|report| {
                report
                    .findings
                    .into_iter()
                    .filter(|finding| finding.check != "config.credential-permissions")
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };

    let never = looked().await;
    assert!(!never.is_empty(), "the bundled rows ran");
    assert_eq!(
        counted(installing(&ctx, &source("withdrawing", CONTRIBUTING)).await),
        Some(1)
    );
    let holding = looked().await;
    assert_ne!(holding, never, "the plugin's row was there to be withdrawn");

    assert!(removal(removing(&ctx, "komga").await).is_some_and(|one| one.removed));
    assert_eq!(
        looked().await,
        never,
        "and a run after it reads as one on a machine that never saw it"
    );
}

/// A journal that cannot be read refuses a removal before anything comes off, asked
/// both ways a removal asks: whether it would go ahead, and going ahead.
#[tokio::test]
async fn a_journal_that_cannot_be_read_refuses_a_removal() {
    let ctx = ctx("removal-unreadable-journal");
    let journal = crate::app::targets::layout(&ctx)
        .map(|paths| paths.journal())
        .unwrap_or_default();
    assert!(std::fs::create_dir_all(journal.join("held")).is_ok());

    let whose = |change: &crate::journal::Change| crate::plugin::owns("komga", change);
    let admitted = crate::app::putting_back::admitted(&ctx, "plugin komga", &whose);
    assert!(
        admitted.is_err_and(|problem| problem.summary.contains("could not be read")),
        "a removal was admitted over a journal nothing could read"
    );
    let everything = crate::app::putting_back::everything(&ctx, "plugin komga", &whose).await;
    assert!(
        everything.is_err_and(|problem| problem.summary.contains("could not be read")),
        "a removal went ahead over a journal nothing could read"
    );
}

/// A plugin whose journal cannot be read stays installed: what is its own is read there.
#[tokio::test]
async fn an_installed_plugin_whose_journal_cannot_be_read_is_not_removed() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("remove-unreadable-journal", runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("remove-unreadable-journal", PROVING)).await),
        Some(1)
    );
    let journal = crate::app::targets::layout(&ctx)
        .map(|paths| paths.journal())
        .unwrap_or_default();
    assert!(std::fs::remove_file(&journal).is_ok());
    assert!(std::fs::create_dir_all(journal.join("held")).is_ok());
    let before = runner.seen().len();

    let refused = removing(&ctx, "komga").await.err();

    assert!(
        refused
            .as_ref()
            .is_some_and(|problem| problem.summary.contains("could not be read")),
        "{refused:?}"
    );
    assert_eq!(counted(reading(&ctx).await), Some(1));
    assert_eq!(
        runner.seen().len(),
        before,
        "nothing was asked of the engine"
    );
}

/// An answer naming a reading other than the one standing now takes nothing away: the
/// plugin is still installed and still recorded.
#[tokio::test]
async fn a_removal_answering_a_reading_that_moved_takes_nothing_away() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("remove-moved", runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("remove-moved", PROVING)).await),
        Some(1)
    );
    let before = runner.seen().len();
    let asked = Asked::Remove {
        plugin: "komga".to_owned(),
        consent: stale(),
    };
    assert_eq!(refusal(plugins(&ctx, &asked).await), "PLUGIN-25");
    assert_eq!(counted(reading(&ctx).await), Some(1));
    assert_eq!(
        runner.seen().len(),
        before,
        "nothing was asked of the engine"
    );
}

/// With nowhere to look for what was changed, a removal is refused before anything is
/// taken, by the judgement the reversal would make.
#[test]
fn a_removal_with_nowhere_to_look_is_not_admitted() {
    let mut nowhere = ctx("not-admitted");
    nowhere.settings.stack_dir = None;
    nowhere.stack = crate::test_support::embedded();
    let whose = |change: &crate::journal::Change| crate::plugin::owns("komga", change);
    let admitted =
        crate::app::putting_back::admitted(&nowhere, &crate::plugin::owner("komga"), &whose);
    assert_eq!(
        admitted.err().map(|problem| problem.code.to_string()),
        Some("UNDO-4".to_owned())
    );
}

/// An install and a removal each write the project, and each journals the overlay the
/// operator wrote or changed before it, by content.
#[tokio::test]
async fn an_install_and_a_removal_each_journal_the_overlay_as_it_stands() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("overlaid", runner, answering(200));
    let overlay = crate::overlay::at(
        ctx.settings
            .env_file
            .as_deref()
            .unwrap_or_else(|| std::path::Path::new("")),
    );
    let (written, changed) = ("services: {}\n", "services:\n  komga: {}\n");
    let (was, now) = (
        crate::credential::fingerprint(written),
        crate::credential::fingerprint(changed),
    );
    let _ = std::fs::write(&overlay, written);

    assert_eq!(
        counted(installing(&ctx, &source("overlaid", PROVING)).await),
        Some(1)
    );
    let installed = crate::test_support::overlaid(&ctx);
    let _ = std::fs::write(&overlay, changed);
    let gone = removal(removing(&ctx, "komga").await);

    assert!(gone.as_ref().is_some_and(|one| one.removed));
    assert_eq!(installed, [(None, Some(was.clone()))]);
    assert_eq!(
        crate::test_support::overlaid(&ctx),
        [(None, Some(was.clone())), (Some(was), Some(now))]
    );
}

/// **Removing a plugin ends every grant of its services' credentials.** Another plugin
/// granted the removed service's key no longer holds the grant, and the removal names it
/// as ended, saying the plugin may still hold the credential and how to take it back.
#[tokio::test]
async fn removing_a_plugin_ends_every_grant_of_its_services_credentials() {
    let ctx = proving(
        "grant-ended",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("grant-ended", PROVING)).await),
        Some(1)
    );
    let grant = crate::plugin::Grant {
        credential: "PLUGIN_KOMGA_KOMGA_API_KEY".to_owned(),
        owner: crate::plugin::Owner::Service("komga".to_owned()),
        ..crate::test_support::a_grant()
    };
    let mut reader = crate::test_support::a_crossing_reader();
    reader.granted = vec![grant.clone()];
    let mut register = crate::app::plugins::read(&ctx).unwrap_or_default();
    assert!(register.record(reader).is_ok());
    let at = ctx
        .settings
        .env_file
        .as_deref()
        .map(|file| file.with_file_name(crate::config::paths::PLUGINS))
        .unwrap_or_default();
    assert!(std::fs::write(&at, serde_json::to_string(&register).unwrap_or_default()).is_ok());

    let gone = removal(removing(&ctx, "komga").await);

    assert!(
        gone.as_ref().is_some_and(|one| one.removed
            && one.ended
                == vec![crate::credential::Ended {
                    grant: crate::credential::Granted::of("reader", &grant),
                    held: true,
                    rotate: "lemonfiber credentials --rotate PLUGIN_KOMGA_KOMGA_API_KEY".to_owned(),
                }]),
        "{gone:?}"
    );
    assert_eq!(
        crate::app::plugins::read(&ctx)
            .ok()
            .and_then(|register| register.holds("reader").map(|one| one.granted.clone())),
        Some(Vec::new())
    );
}
