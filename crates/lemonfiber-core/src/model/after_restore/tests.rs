use super::OwedAfterRestore;

#[test]
fn what_is_owed_a_service_is_said_with_its_name() {
    for (wiring, credentials, said) in [
        (true, true, "Sonarr: its connections and its credentials"),
        (true, false, "Sonarr: its connections"),
        (false, true, "Sonarr: its credentials"),
    ] {
        let owed = OwedAfterRestore {
            service: Some("sonarr".to_owned()),
            name: "Sonarr".to_owned(),
            wiring,
            credentials,
        };
        assert_eq!(owed.said(), said);
    }
}
