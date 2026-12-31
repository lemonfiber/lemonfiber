//! What a removal leaves because something is in it, and whose that is.

use super::*;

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
    journal_a_made(&ctx, &crate::plugin::owner("komga"), &own);
    journal_a_made(&ctx, &crate::plugin::owner("komga"), &own.join("deeper"));
    assert!(std::fs::write(own.join("deeper/written.db"), "x").is_ok());

    let gone = removal(removing(&ctx, "komga").await);

    let back = gone.map(|one| one.went_back).unwrap_or_default();
    assert!(back.left.is_empty(), "{:?}", back.left);
    let named: Vec<&str> = back
        .noted
        .iter()
        .filter(|one| one.because.why().contains("komga wrote there itself"))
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
    journal_a_made(&ctx, &crate::plugin::owner("komga"), &both);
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
        .map(|one| one.because.why())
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
    journal_a_made(&ctx, &crate::plugin::owner("komga"), &made);
    assert!(std::fs::write(made.join("whose"), "").is_ok());

    let gone = removal(removing(&ctx, "komga").await);

    let left = gone.map(|one| one.went_back.left).unwrap_or_default();
    assert!(
        left.iter()
            .any(|one| one.target == made.display().to_string()),
        "{left:?}"
    );
}
