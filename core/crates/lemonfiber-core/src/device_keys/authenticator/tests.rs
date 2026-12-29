use super::{maker, read, read_all, trusted, SETTING};

const MODEL: &str = "ee882879-721c-4913-9775-3dfcce97072a";

#[test]
fn an_aaguid_reads_in_lower_case_and_anything_else_names_no_model() {
    assert_eq!(read(&MODEL.to_uppercase()).as_deref(), Some(MODEL));
    for wrong in [
        "",
        "ee882879721c491397753dfcce97072a",
        "ee882879-721c-4913-9775-3dfcce97072",
        "ee882879-721c-4913-9775-3dfcce97072a-00",
        "ge882879-721c-4913-9775-3dfcce97072a",
        "ee88287-9721c-4913-9775-3dfcce97072a",
    ] {
        assert_eq!(read(wrong), None, "{wrong}");
    }
    assert_eq!(maker(MODEL), format!("authenticator:{MODEL}"));
}

#[test]
fn a_value_is_read_into_the_models_it_names_and_the_words_it_does_not() {
    let (named, wrong) = read_all(&format!(" {MODEL} ,nonsense"));
    assert_eq!(named, vec![MODEL.to_owned()]);
    assert_eq!(wrong, vec!["nonsense".to_owned()]);
}

#[test]
fn what_is_trusted_is_what_the_settings_store_holds_and_the_build_trusts_none() {
    let path = lemonfiber_fixtures::scratch::Scratch::new("authenticators")
        .within(crate::config::paths::SETTINGS);
    assert!(trusted(Some(&path)).is_ok_and(|models| models.is_empty()));
    assert!(trusted(None).is_ok_and(|models| models.is_empty()));
    let written = format!(
        "{{\"schema\":1,\"written_by\":\"0.0.0\",\"values\":{{\"{SETTING}\":\"{MODEL}\"}}}}"
    );
    assert!(std::fs::write(&path, written).is_ok());
    assert_eq!(
        trusted(Some(&path)).unwrap_or_default(),
        vec![MODEL.to_owned()]
    );
    assert!(std::fs::write(&path, "not a settings store").is_ok());
    assert!(trusted(Some(&path)).is_err());
}
