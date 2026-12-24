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
