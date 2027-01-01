use super::super::tests::{names, said, with};

#[test]
fn a_plugins_choices_and_needs_are_held_to_the_rules_every_manifest_is() {
    let text = with(
        "[service.env]\nA = { setting = \"kiosk:mode\", default = \"fast\", one_of = [\"fast\", \
         \"slow\"] }\nB = { setting = \"kiosk:mode\", default = \"fast\", one_of = [\"fast\"] }\nC \
         = { setting = \"kiosk:speed\", default = \"1\", needs = { \"kiosk:mode\" = [\"warp\"] } \
         }\n",
    );
    let found = said(&text);
    assert!(
        names(
            &found,
            &[
                "service kiosk.env.B.one_of",
                "declares the choices of setting kiosk:mode, which service kiosk.env.A declares"
            ]
        ),
        "{found:?}"
    );
    assert!(
        names(
            &found,
            &[
                "service kiosk.env.C.needs",
                "lists warp for setting kiosk:mode, which is not one of its values: fast, slow"
            ]
        ),
        "{found:?}"
    );

    let fine = with(
        "[service.env]\nA = { setting = \"kiosk:mode\", default = \"fast\", one_of = [\"fast\", \
         \"slow\"] }\n",
    );
    let fine = said(&fine);
    assert!(!fine.iter().any(|line| line.contains("one_of")), "{fine:?}");
}

#[test]
fn a_secrets_needs_are_judged_in_the_service_that_reads_it() {
    let text = format!(
        "{}\n[[secret]]\nid = \"openvpn-user\"\nof = \"kiosk\"\nwhy = \"Signs in over \
         OpenVPN.\"\nneeds = {{ \"kiosk:tunnel\" = [\"openvpn\"] }}\n",
        with("[service.env]\nUSER = { secret = \"openvpn-user\" }\n")
    );
    let found = said(&text);
    assert!(
        names(
            &found,
            &[
                "secret kiosk:openvpn-user.needs",
                "names setting kiosk:tunnel, which service kiosk does not read"
            ]
        ),
        "{found:?}"
    );
}

#[test]
fn a_secret_written_into_a_url_anywhere_but_its_user_or_password_is_refused_naming_the_variable() {
    let reading = |within: &str| {
        said(&format!(
            "{}\n[[secret]]\nid = \"db-password\"\nof = \"kiosk\"\nwhy = \"Signs in to the \
             database.\"\n",
            with(&format!(
                "[service.env]\nDATABASE_URL = {{ secret = \"db-password\", within = \"{within}\" }}\n"
            ))
        ))
    };
    let found = reading("postgres://kiosk:pw@{secret}:5432/kiosk");
    assert!(
        names(
            &found,
            &[
                "service kiosk.env.DATABASE_URL.within",
                "outside the URL's user and password"
            ]
        ),
        "{found:?}"
    );
    let fine = reading("postgres://kiosk:{secret}@db:5432/kiosk");
    assert!(!fine.iter().any(|line| line.contains("within")), "{fine:?}");
}
