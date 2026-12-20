use super::Held;

#[test]
fn what_a_back_end_is_reached_with_is_never_debugged() {
    let said = format!(
        "{:?}",
        Held {
            token: Some("token-secret".to_owned()),
            reader: Some("reader-secret".to_owned()),
        }
    );
    assert!(
        said.starts_with("Held") && !said.contains("secret"),
        "{said}"
    );
}
