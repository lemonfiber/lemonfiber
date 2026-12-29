//! What a restore of everything does, over a real archive on a real disk, with what was taken
//! away of lemonfiber's own since the backup was made.

use lemonfiber_core::app::restore::{Consent, Outcome, ReturnKind};
use lemonfiber_core::config::paths::Paths;

use crate::laid_out::{write, Machine};

/// A phone called `name`, as the record of phones holds it.
fn phone(name: &str) -> serde_json::Value {
    serde_json::json!({
        "name": name, "endpoint": format!("https://push/{name}"), "p256dh": "", "auth": "",
        "registered": lemonfiber_core::instant::Instant::from_seconds(1_800_000_000),
    })
}

/// The restore names what differs before it overwrites anything, a yes for that listing is
/// spent on no other, and what was taken away is not in the files it puts in place.
#[tokio::test]
async fn a_password_and_a_phone_taken_away_since_do_not_come_back() {
    let machine = Machine::laid_out("taken-away", false);
    let root = machine.scratch.path();
    let paths = Paths::rooted(&root.join("cfg"), &root.join("share"));
    let phones = |of: &[&str]| {
        let held: Vec<_> = of.iter().map(|name| phone(name)).collect();
        serde_json::json!({ "endpoints": held }).to_string()
    };
    let set = |verifier: &str, of: &[&str]| {
        let password = serde_json::json!({ "verifier": verifier }).to_string();
        write(&paths.admission(), &password);
        write(&paths.push_endpoints(), &phones(of));
    };
    set("then", &["old", "kept"]);
    let report = machine.taken(None).await;
    let alike = machine.answered(&report.path, &Consent::List).await;
    set("today", &["kept"]);

    let listed = machine.answered(&report.path, &Consent::List).await;
    let would = listed.map(|one| one.would).ok();
    let alike = alike.map(|one| one.would).ok();
    let agreement = |one: &Option<lemonfiber_core::app::restore::Preview>| {
        one.as_ref()
            .map(|one| one.agreement.clone())
            .unwrap_or_default()
    };
    let stale = Consent::Given {
        listing: agreement(&alike),
    };
    let refused = machine.answered(&report.path, &stale).await;
    let read = Consent::Given {
        listing: agreement(&would),
    };
    let done = machine.answered(&report.path, &read).await;

    assert!(alike.is_some_and(|one| one.returns.is_empty()));
    let rows: Vec<(ReturnKind, Outcome, usize)> = would
        .iter()
        .flat_map(|one| &one.returns)
        .map(|one| (one.kind, one.outcome, one.names.len()))
        .collect();
    assert_eq!(
        rows,
        [
            (ReturnKind::OperatorPassword, Outcome::StaysOut, 0),
            (ReturnKind::PushEndpoints, Outcome::StaysOut, 1),
        ]
    );
    assert_eq!(
        refused.err().map(|why| why.status()),
        Some(400),
        "a listing that moved is read again"
    );
    assert!(done.is_ok_and(|one| one.done.is_some()));
    let text = |at: &std::path::Path| std::fs::read_to_string(at).unwrap_or_default();
    assert!(text(&paths.admission()).contains("today"));
    let phones = text(&paths.push_endpoints());
    assert!(
        phones.contains("push/kept") && !phones.contains("push/old"),
        "{phones}"
    );
}
