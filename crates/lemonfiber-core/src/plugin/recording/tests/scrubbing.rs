//! What a recording of a program's run is written without: every value made for the run.

use lemonfiber_fixtures::proving::{Proving, CONTAINER, MACHINE};

use super::super::super::program::tests::{declaring_a_key, RUNNING};
use super::super::ran::scrubbed;
use super::{field, held, ran_minting, source, took, Took};
use crate::plugin::recorded::RunResult;

/// The bytes every secret is minted from.
const MINTED_FROM: u8 = 7;

/// The secret those bytes make.
fn minted() -> String {
    "07".repeat(32)
}

/// A program that prints a secret its throwaway copy was given has it written as redacted,
/// and the rest of what it wrote as it is.
#[tokio::test]
async fn a_secret_minted_for_the_copy_is_written_as_redacted_where_the_program_prints_it() {
    let at = source("scrubbing-run", &declaring_a_key());
    let starting = at.join("config/qualitysync");
    assert!(std::fs::create_dir_all(&starting).is_ok());
    assert!(std::fs::write(starting.join("app.yml"), "key: {{secret:api-key}}\n").is_ok());
    let program = Proving::exiting(0, &format!("v8.7.3 (key {})", minted()));

    let read = ran_minting(&at, program.as_ref(), Some(vec![MINTED_FROM; 32])).await;

    assert_eq!(took(&read), vec![Took::Unnoted], "{read:?}");
    let kept: serde_json::Value = serde_json::from_str(&held(&at)).unwrap_or_default();
    assert_eq!(
        field(&kept, "/result/stdout_starts_with"),
        "v8.7.3 (key <redacted>)"
    );
}

/// A program that prints where it runs has the container and the machine written as redacted.
#[tokio::test]
async fn where_a_program_ran_is_written_as_redacted() {
    let at = source("scrubbing-place", RUNNING);
    let short: String = CONTAINER.chars().take(12).collect();
    let program = Proving::exiting(0, &format!("v8.7.3 (on {short} of {MACHINE}, {CONTAINER})"));

    let read = ran_minting(&at, program.as_ref(), None).await;

    assert_eq!(took(&read), vec![Took::Unnoted], "{read:?}");
    let kept: serde_json::Value = serde_json::from_str(&held(&at)).unwrap_or_default();
    assert_eq!(
        field(&kept, "/result/stdout_starts_with"),
        "v8.7.3 (on <redacted> of <redacted>, <redacted>)"
    );
}

/// What still holds a value made for the run once it is scrubbed is not written at all.
#[test]
fn an_output_that_cannot_be_scrubbed_is_refused() {
    let wrote = |text: &str| RunResult {
        exit: 0,
        stdout_starts_with: text.to_owned(),
    };
    let made = ["redacted".to_owned()];

    let refused = scrubbed(&wrote("it is redacted"), &made);

    assert!(
        matches!(&refused, Err(Took::Unrecorded { why }) if why.contains("nothing is written")),
        "{refused:?}"
    );
    assert_eq!(scrubbed(&wrote("v8.7.3"), &made), Ok(wrote("v8.7.3")));
}
