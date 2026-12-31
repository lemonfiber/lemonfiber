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
        std::sync::Arc::new(lemonfiber_contract::Unwithheld(
            "a test reads what its adapter answers",
        )),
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
        std::sync::Arc::new(lemonfiber_contract::Unwithheld(
            "a test reads what its adapter answers",
        )),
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

/// What restarting an upstream that is stopped and whose network went comes to, `runner`
/// answering every command.
async fn restarting_severed(
    name: &str,
    runner: &Arc<Recording>,
) -> Result<(), crate::ports::service::Failure> {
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
        std::sync::Arc::new(lemonfiber_contract::Unwithheld(
            "a test reads what its adapter answers",
        )),
    );
    let env = crate::test_support::env_without_password(name);
    let project = env.with_file_name("stack");
    let mut ctx = a_context()
        .over(crate::test_support::embedded())
        .runner(runner.clone())
        .build();
    ctx.settings.stack_dir = Some(project.clone());
    ctx.settings.env_file = Some(env.to_path_buf());
    assert!(std::fs::create_dir_all(&project).is_ok());
    assert!(std::fs::write(
        project.join(crate::project::FILE),
        "services:\n  sonarr:\n    image: sonarr:1\n",
    )
    .is_ok());
    let networks = lemonfiber_fixtures::networked::Networked::none();
    networks.starting_on("id-sonarr", "lemonfiber_own__sonarr");
    ctx.seams.networks = networks;
    ctx.seams.engine = Arc::new(lemonfiber_fixtures::support::Reporting::holding(
        &["sonarr"],
        crate::ports::docker::Lifecycle::Exited,
        crate::ports::docker::Health::None,
    ));
    let restarted = super::super::proving::Restarted {
        ctx: &ctx,
        stack: &project,
        installed: &installed,
        placed,
        adapter: &adapter,
    };

    restarted.restarted().await
}

/// The plugin restarts its upstream to claim it: one stopped whose network went meanwhile is
/// created again first, its volumes kept.
#[tokio::test(start_paused = true)]
async fn a_stopped_upstream_whose_network_went_is_created_again_before_the_plugin_restarts_it() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));

    let done = restarting_severed("claim-restart-severed", &runner).await;

    assert!(done.is_ok(), "{done:?}");
    let ran = runner.seen();
    let at = |verb: &str| {
        ran.iter().position(|argv| {
            argv.iter().any(|word| word == verb) && argv.iter().any(|word| word == "sonarr")
        })
    };
    assert!(
        at("rm").is_some() && at("rm") < at("create") && at("create") < at("restart"),
        "{ran:?}"
    );
    assert!(
        !ran.iter()
            .flatten()
            .any(|word| word == "-v" || word == "--volumes"),
        "{ran:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn an_upstream_that_cannot_be_created_again_is_not_restarted_and_that_is_said() {
    let runner = Arc::new(
        Recording::answering(Ok(spoke("")))
            .but("rm", lemonfiber_fixtures::support::refused("in use")),
    );

    let failed = restarting_severed("claim-restart-stuck", &runner).await;

    assert!(
        matches!(&failed, Err(crate::ports::service::Failure::Refused { service, .. })
            if service == "sonarr"),
        "{failed:?}"
    );
    assert!(runner.ran("rm"), "{:?}", runner.seen());
    assert!(!runner.ran("restart"), "{:?}", runner.seen());
}
