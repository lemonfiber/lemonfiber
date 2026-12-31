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
    journal_a_made(&ctx, "komga", &own);
    journal_a_made(&ctx, "komga", &own.join("deeper"));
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

/// The plugin whose service stands for the operator's own server stays until that is
/// disconnected, since nothing else can take out what lemonfiber made there.
#[tokio::test]
async fn a_plugin_standing_for_the_operators_own_server_is_not_removed() {
    let ctx = proving(
        "connected-removed",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("connected-removed", PROVING)).await),
        Some(1)
    );
    crate::test_support::connected_as(&ctx, "komga");

    let refused = refusal(removing(&ctx, "komga").await);

    assert_eq!(
        refused,
        crate::error::codes::connect::ALREADY_CONNECTED.to_string()
    );
    assert_eq!(counted(reading(&ctx).await), Some(1));
}

/// Nor is its install put back, which minted no secret here and would take its files away.
#[tokio::test]
async fn an_install_without_a_secret_standing_for_their_server_is_not_put_back() {
    let ctx = proving(
        "connected-undone",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    let installed = report(installing(&ctx, &source("connected-undone", PROVING)).await);
    let stamp = installed.and_then(|report| {
        let one = report.installed.first();
        one.and_then(|one| one.installed_at)
    });
    assert!(stamp.is_some());
    crate::test_support::connected_as(&ctx, "komga");

    let undone =
        crate::app::putting_back::undo(&ctx, stamp, &crate::app::putting_back::Agreed::Unasked)
            .await;

    assert_eq!(
        undone.err().map(|problem| problem.code),
        Some(crate::error::codes::connect::ALREADY_CONNECTED)
    );
}

/// Nor is it updated to a version that is not made to stand for one.
#[tokio::test]
async fn a_plugin_standing_for_their_server_is_not_updated_to_one_that_cannot() {
    let ctx = proving(
        "connected-updated",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    let installed = installing(&ctx, &source("connected-updated", PROVING)).await;
    assert_eq!(counted(installed), Some(1));
    crate::test_support::connected_as(&ctx, "komga");

    let refused = refusal(updating(&ctx, &source("connected-updated-next", &next())).await);

    assert_eq!(
        refused,
        crate::error::codes::connect::ALREADY_CONNECTED.to_string()
    );
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
}
