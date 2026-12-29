//! A Usenet login given by flags, which a run nobody watches proves before it keeps.

use std::path::Path;
use std::sync::Arc;

use lemonfiber_core::platform::Environment;
use lemonfiber_core::validate::{Credential, Validation, Validator};

use super::{engine_quiet, scratch, setting_up, within, working_ctx, Scripted};
use crate::setup::{Paths, SetupFlags};

/// A validator that says the same of every credential.
struct Saying(fn() -> Validation);

#[async_trait::async_trait]
impl Validator for Saying {
    async fn validate(&self, _credential: &Credential) -> Validation {
        (self.0)()
    }
}

fn accepted() -> Validation {
    Validation::Valid {
        observed: "the provider accepted the login".to_owned(),
    }
}

fn unanswered() -> Validation {
    Validation::Unreachable {
        detail: "nothing answered".to_owned(),
    }
}

/// The password the flags give, assembled so no credential sits in this source.
fn password() -> String {
    ["not", "a", "real", "one"].join("-")
}

/// Setup with a Usenet login given by flags and a standing yes, run against a provider
/// whose every login comes to `outcome`, under `name`: the scratch it ran in, held for as
/// long as it is read, and where it kept things.
async fn run_with_login(
    name: &str,
    outcome: fn() -> Validation,
) -> (lemonfiber_fixtures::scratch::Scratch, Paths) {
    let (scratch, paths) = scratch(name);
    let mut ctx = within(working_ctx(), &paths).with_validator(Arc::new(Saying(outcome)));
    ctx.environment = Environment::LinuxNative;
    ctx.seams.engine = Arc::new(engine_quiet());
    let given = lemonfiber::cli::RawSetup {
        yes: true,
        protocols: Some("usenet".to_owned()),
        data_location: Some(scratch.join("media")),
        library: Some("docker".to_owned()),
        vpn: Some(false),
        household: Some(true),
        autostart: Some(false),
        usenet_host: Some("news.lemonfiber.invalid".to_owned()),
        usenet_port: Some(563),
        usenet_user: Some("flags".to_owned()),
        usenet_pass: Some(password()),
        usenet_tls: Some(true),
        ..lemonfiber::cli::RawSetup::default()
    };
    let Ok(flags) = SetupFlags::parse(given) else {
        unreachable!("the flags given are a whole setup")
    };
    let _ = setting_up(ctx, &paths, &Scripted::saying(false, &[]), flags).await;
    (scratch, paths)
}

fn holds_password(file: &Path) -> bool {
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .contains(&password())
}

#[tokio::test(start_paused = true)]
async fn a_login_given_by_flags_that_nothing_proves_ends_the_run_with_nothing_applied() {
    let (_scratch, paths) = run_with_login("flags-unproven", unanswered).await;

    assert!(!paths.env_file().exists());
    assert!(
        !holds_password(&paths.setup_progress()),
        "the unproven login was saved"
    );
}

/// A Usenet login given by flags is proved as the walk records it, and kept once proven,
/// so a run nobody watches still applies.
#[tokio::test(start_paused = true)]
async fn a_login_given_by_flags_is_proved_and_kept_by_the_standing_yes() {
    let (_scratch, paths) = run_with_login("flags-login", accepted).await;

    assert!(paths.env_file().exists());
}
