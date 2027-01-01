use crate::refusing::tests::{INSTALLABLE, names, said};

/// The fixture with a second service carrying `carried` out of the machine, its table ending
/// in `added`, and `after` appended to the manifest.
fn carrying(carried: &str, added: &str, after: &str) -> Vec<String> {
    let posture = if added.contains("posture") {
        ""
    } else {
        "posture     = \"confined\"\n"
    };
    let egress = format!(
        r#"[[service]]
id          = "kiosk-egress"
name        = "Kiosk egress"
image       = "docker.io/example/kiosk"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.11.0"
criticality = "optional"
{posture}listens     = 3128
network     = {{ egress_for = "{carried}" }}
{added}
"#
    );
    let text = INSTALLABLE
        .replace("[[claim]]\n", &format!("{egress}\n[[claim]]\n"))
        .replace("[[wiring]]\n", "[[wiring]]\nservice         = \"kiosk\"\n")
        .replace(
            "id      = \"kiosk.serves\"\n",
            "id      = \"kiosk.serves\"\nservice = \"kiosk\"\n",
        );
    said(&format!("{text}{after}"))
}

#[test]
fn a_service_may_carry_another_of_its_plugin_out_of_the_machine_holding_nothing() {
    let said = carrying("kiosk", "", "");
    assert!(said.is_empty(), "{said:?}");
}

#[test]
fn an_egress_naming_no_other_service_of_its_plugin_is_refused() {
    for carried in ["seerr", "kiosk-egress"] {
        let said = carrying(carried, "", "");
        assert!(
            names(&said, &["service kiosk-egress.network.egress_for"]),
            "{carried}: {said:?}"
        );
    }
}

#[test]
fn an_egress_that_asks_for_anything_is_refused() {
    let said = carrying(
        "kiosk",
        "",
        "\n[[ask]]\nservice    = \"kiosk-egress\"\ncapability = \"media.serve\"\n",
    );
    assert!(
        names(
            &said,
            &["service kiosk-egress.network.egress_for", "makes an ask"]
        ),
        "{said:?}"
    );
}

#[test]
fn an_egress_holding_anything_or_reachable_from_outside_is_refused() {
    for (added, why) in [
        ("config_path = \"/config\"\n", "a configuration directory"),
        ("takes_data  = true\n", "the data mount"),
        ("port        = 3128\n", "a port"),
        ("posture     = \"standard\"\n", "is not confined"),
        ("provides    = [\"media.serve\"]\n", "provides a capability"),
    ] {
        let said = carrying("kiosk", added, "");
        assert!(
            names(&said, &["service kiosk-egress.network.egress_for", why]),
            "{why}: {said:?}"
        );
    }
}

/// The tag the fixture's service is pinned at.
fn pinned() -> String {
    INSTALLABLE
        .lines()
        .find_map(|line| line.strip_prefix("tag"))
        .and_then(|rest| rest.split('"').nth(1))
        .unwrap_or_default()
        .to_owned()
}

/// The fixture's service declaring `egress` read at `read_at`, with a second service named
/// `beside` where one is given.
fn declaring(read_at: &str, beside: Option<&str>) -> Vec<String> {
    let egress = format!(
        "[service.egress]\nread_at = \"{read_at}\"\nhosts   = [{{ host = \"api.themoviedb.org\", read_from = [\"src/a.ts:1\"] }}]\n\n"
    );
    let second = beside.map_or_else(String::new, |id| {
        format!(
            r#"[[service]]
id          = "{id}"
name        = "Kiosk egress"
image       = "docker.io/example/kiosk"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.11.0"
criticality = "optional"
posture     = "confined"

"#
        )
    });
    let text = INSTALLABLE
        .replace("[[claim]]\n", &format!("{egress}{second}[[claim]]\n"))
        .replace("[[wiring]]\n", "[[wiring]]\nservice         = \"kiosk\"\n")
        .replace(
            "id      = \"kiosk.serves\"\n",
            "id      = \"kiosk.serves\"\nservice = \"kiosk\"\n",
        );
    said(&text)
}

#[test]
fn a_service_declaring_egress_read_its_hosts_at_the_version_it_pins() {
    let tag = pinned();
    let read = declaring(&tag, None);
    assert!(read.is_empty(), "{read:?}");

    let moved = declaring("0.0.1", None);
    assert!(
        names(
            &moved,
            &[
                "service kiosk.egress.read_at",
                &format!("is 0.0.1 and the service is pinned at {tag}")
            ]
        ),
        "{moved:?}"
    );
}

#[test]
fn no_service_takes_the_name_of_the_egress_written_beside_one_declaring_egress() {
    let tag = pinned();
    let said = declaring(&tag, Some("kiosk-egress"));
    assert!(
        names(
            &said,
            &[
                "service kiosk.egress",
                "service kiosk-egress is too, and kiosk-egress is the name of the egress lemonfiber writes beside kiosk"
            ]
        ),
        "{said:?}"
    );
}
