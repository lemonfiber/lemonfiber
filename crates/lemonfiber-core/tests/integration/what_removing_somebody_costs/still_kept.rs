//! What lemonfiber keeps of somebody and could not take away with them.

use super::{answering, context, found, recorded_admin};

/// What lemonfiber keeps of somebody and could not take away is said once they are gone, each
/// part by its name, and not before.
#[tokio::test]
async fn what_a_removal_could_not_take_away_is_said() {
    let env = recorded_admin("told-still-kept");
    let phones = env.with_file_name(lemonfiber_core::config::paths::PUSH_ENDPOINTS);
    let services = env.with_file_name("notify-backends.json");
    for record in [&phones, &services] {
        assert!(std::fs::write(record, "not a record").is_ok());
    }

    let [read, done] = found(&context(&env, answering())).await;

    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
    for part in [
        "the phones they registered for notices",
        "the notification services they are told on could not be changed",
    ] {
        assert!(!read.contains(part), "{read}");
        assert!(done.contains(part), "{done}");
    }
    assert!(!done.contains("the devices they signed in on"), "{done}");
}
