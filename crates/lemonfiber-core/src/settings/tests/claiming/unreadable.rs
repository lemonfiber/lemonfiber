//! A start over a secret store that cannot be read withholds whole every word an adapter
//! may have written into what it came to.

use lemonfiber_fixtures::http::{Answer, Fake};

use super::{claiming, stopped_the_part, CLAIM, OWNER, READY};
use crate::app::engine::first::started;
use crate::app::engine::Containers;

#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn a_start_over_a_store_that_cannot_be_read_withholds_every_word_an_adapter_wrote() {
    use std::os::unix::fs::PermissionsExt as _;
    let echoed = r#"{"type":"refused","detail":"could not sign in as somebody"}"#;
    let http = Fake::by_path_in_turn(vec![
        (READY, vec![Answer::reply(200, "true")]),
        (OWNER, vec![Answer::reply(200, "\"open\"")]),
        (
            CLAIM,
            vec![Answer::served(500, "application/problem+json", echoed)],
        ),
    ]);
    let machine = claiming("unreadable-store", http);
    let secrets = crate::settings::secrets_at(&machine.ctx).unwrap_or_default();
    assert!(crate::settings::Stores::read(&machine.ctx).is_ok());
    let _ = std::fs::set_permissions(&secrets, std::fs::Permissions::from_mode(0o000));

    let first = started(
        &machine.ctx,
        &Containers::default(),
        &["answering".to_owned()],
    )
    .await;

    let _ = std::fs::set_permissions(&secrets, std::fs::Permissions::from_mode(0o600));
    assert!(
        first
            .unclaimed
            .iter()
            .map(|one| one.why.as_str())
            .eq(["<withheld>"]),
        "{first:?}"
    );
    let words = serde_json::to_string(&first).unwrap_or_default();
    assert!(!words.contains("somebody"), "{words}");
    let seen = machine.runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}
