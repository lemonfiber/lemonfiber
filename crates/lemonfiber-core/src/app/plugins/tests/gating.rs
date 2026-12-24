use super::*;

#[tokio::test]
async fn an_upstream_the_gate_cannot_read_the_stack_for_is_not_started_again() {
    use crate::seed::run::owning::Restarts as _;
    let installed = crate::test_support::an_installed(
        "comics",
        vec![crate::test_support::a_placed("komga", &[], Some(25600))],
    );
    let Some(placed) = installed.services.first() else {
        unreachable!("the plugin places one service");
    };
    let adapter = lemonfiber_contract::Contracted::new(
        Fake::silent(),
        "http://127.0.0.1:8080".to_owned(),
        "komga".to_owned(),
        "the-key".to_owned(),
    );
    let stack = std::path::PathBuf::from("/srv/stack");
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = a_context().runner(runner.clone()).build();
    ctx.stack = crate::test_support::nowhere();
    let restarted = super::super::proving::Restarted {
        ctx: &ctx,
        stack: &stack,
        installed: &installed,
        placed,
        adapter: &adapter,
    };

    let failed = restarted.restarted().await;

    let service = match &failed {
        Err(crate::ports::service::Failure::Refused { service, .. }) => Some(service.as_str()),
        _ => None,
    };
    assert_eq!(service, Some("komga"), "{failed:?}");
    assert!(runner.seen().is_empty(), "{:?}", runner.seen());
}

#[tokio::test]
async fn an_upstream_whose_directory_is_reached_through_a_link_is_not_started_again() {
    use crate::seed::run::owning::Restarts as _;
    let installed = crate::test_support::an_installed(
        "series",
        vec![crate::test_support::a_placed("sonarr", &[], Some(8989))],
    );
    let Some(placed) = installed.services.first() else {
        unreachable!("the plugin places one service");
    };
    let adapter = lemonfiber_contract::Contracted::new(
        Fake::silent(),
        "http://127.0.0.1:8080".to_owned(),
        "sonarr".to_owned(),
        "the-key".to_owned(),
    );
    let env = crate::test_support::env_without_password("claim-restart-linked");
    let project = env.with_file_name("stack");
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = a_context()
        .over(crate::test_support::embedded())
        .runner(runner.clone())
        .build();
    ctx.settings.stack_dir = Some(project.clone());
    ctx.settings.env_file = Some(env.to_path_buf());
    lemonfiber_fixtures::scratch::linked_away(&project, "sonarr");
    assert!(std::fs::write(
        project.join(crate::project::FILE),
        "services:\n  sonarr:\n    volumes:\n      - ./config/sonarr:/config\n",
    )
    .is_ok());
    let restarted = super::super::proving::Restarted {
        ctx: &ctx,
        stack: &project,
        installed: &installed,
        placed,
        adapter: &adapter,
    };

    let failed = restarted.restarted().await;

    let refused = match &failed {
        Err(crate::ports::service::Failure::Refused { service, detail }) => {
            Some((service.as_str(), detail.as_str()))
        }
        _ => None,
    };
    assert_eq!(
        refused.map(|(service, _)| service),
        Some("sonarr"),
        "{failed:?}"
    );
    assert!(
        refused.is_some_and(|(_, detail)| detail.contains("link")),
        "{failed:?}"
    );
    assert!(runner.seen().is_empty(), "{:?}", runner.seen());
}
