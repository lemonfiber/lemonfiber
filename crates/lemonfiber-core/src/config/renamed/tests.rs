use super::asked_now;

#[test]
fn a_credential_asked_for_by_an_earlier_name_is_asked_for_by_its_own() {
    assert_eq!(
        asked_now("Jellyfin Administrator Password").as_deref(),
        Some("media server administrator password")
    );
    assert_eq!(asked_now("sonarr_api_key"), None);
}
