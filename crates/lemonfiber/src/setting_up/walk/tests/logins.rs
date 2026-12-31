//! A Usenet login a walk is given: refused, limited, entered again or left unset.

use super::*;

/// Setup by flags on Linux with a Usenet login whose provider answers `outcome`.
async fn by_flags_proving(
    name: &str,
    outcome: Validation,
) -> (
    lemonfiber_fixtures::scratch::Scratch,
    Paths,
    Result<(), crate::setting_up::Unwalked>,
) {
    let (dir, paths) = scratch(name);
    let mut ctx = ctx(
        &paths,
        Answering::with(vec![outcome]),
        Arc::new(lemonfiber_adapters::Disk),
    );
    ctx.environment = Environment::LinuxNative;
    let given = crate::cli::RawSetup {
        yes: true,
        protocols: Some("usenet".to_owned()),
        data_location: Some(dir.join("media")),
        library: Some("docker".to_owned()),
        vpn: Some(false),
        household: Some(true),
        autostart: Some(false),
        usenet_host: Some("news.lemonfiber.invalid".to_owned()),
        usenet_port: Some(563),
        usenet_user: Some("arm".to_owned()),
        usenet_pass: Some(lemonfiber_fixtures::passwords::a_password()),
        usenet_tls: Some(true),
        ..crate::cli::RawSetup::default()
    };
    let Ok(flags) = crate::setting_up::SetupFlags::parse(given) else {
        unreachable!("the flags given are a whole setup")
    };
    let concluded = crate::setting_up::by_flags(&ctx, &paths, flags)
        .await
        .map(drop);
    (dir, paths, concluded)
}

#[tokio::test]
async fn setup_by_flags_with_a_login_its_provider_refused_ends_with_the_refusal() {
    let (_dir, paths, concluded) = by_flags_proving("walk-by-flags", refused()).await;

    assert!(
        matches!(&concluded, Err(crate::setting_up::Unwalked::Failed(problem)) if problem.code == GIVEN_REJECTED),
        "it ends with the refusal"
    );
    assert!(!paths.env_file().exists());
}

#[tokio::test]
async fn setup_by_flags_with_a_login_its_provider_accepted_and_limits_is_applied() {
    let (_dir, paths, concluded) = by_flags_proving("walk-by-flags-limited", limited()).await;

    assert!(concluded.is_ok(), "it is applied");
    assert!(paths.env_file().exists());
}

#[tokio::test]
async fn a_login_that_fails_is_entered_again_where_the_operator_retries() {
    let (dir, paths) = scratch("walk-provider-retry");
    let validator = Answering::with(vec![refused(), valid()]);
    let ctx = ctx(
        &paths,
        validator.clone(),
        Arc::new(lemonfiber_adapters::Disk),
    );
    let prompt = Scripted::providing(dir.join("media"), CredentialChoice::Retry);

    let walked = walked(&ctx, &prompt).await;

    assert_eq!(outcome(walked), Some(SetupOutcome::Applied));
    assert_eq!(validator.asked(), 2);
    assert_eq!(*prompt.failed.borrow(), 1);
    assert!(prompt.providers.borrow().is_empty());
}

#[tokio::test]
async fn a_login_that_fails_is_left_unset_where_the_operator_skips_it() {
    let (dir, paths) = scratch("walk-provider-skip");
    let validator = Answering::with(vec![refused()]);
    let ctx = ctx(
        &paths,
        validator.clone(),
        Arc::new(lemonfiber_adapters::Disk),
    );
    let prompt = Scripted::providing(dir.join("media"), CredentialChoice::Skip);

    let walked = walked(&ctx, &prompt).await;

    assert_eq!(outcome(walked), Some(SetupOutcome::Applied));
    assert_eq!(validator.asked(), 1);
    assert_eq!(prompt.providers.borrow().len(), 1);
}
