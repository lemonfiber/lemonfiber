use crate::refusing::tests::{names, said, speaking};

/// The digest the fixture's upstream is pinned by.
const DIGEST: &str = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945";

/// Where the refusals about the fixture's rehearsal are said.
const AT: &str = "service kiosk.rehearsal";

/// What holds the fixture's sibling inside the stack.
const HELD: &str = "network     = { internal = true }\n";

/// The fixture's service as an adapter in front of its upstream, sharing its configuration
/// and configuring `named` as its rehearsal, beside a sibling `kiosk-rehearsal` pinned by
/// `digest` with `added` to its table.
fn rehearsing(named: &str, digest: &str, added: &str) -> Vec<String> {
    let sibling = format!(
        "[[service]]\nid          = \"kiosk-rehearsal\"\nname        = \"Kiosk rehearsal\"\n\
         image       = \"docker.io/example/kiosk\"\ndigest      = \"{digest}\"\n\
         tag         = \"1.11.0\"\ncriticality = \"optional\"\n{added}\n"
    );
    said(
        &speaking(
            "[\"media.serve@1\"]",
            &format!(
                "listens     = 8080\nshares_config = \"/upstream\"\n\
                 rehearsal   = {{ service = \"{named}\", at = \"/rehearsal\" }}\n"
            ),
        )
        .replace("[[claim]]\n", &format!("{sibling}[[claim]]\n")),
    )
}

#[test]
fn an_adapter_may_configure_a_sibling_on_its_upstreams_image_reached_by_nothing() {
    let said = rehearsing("kiosk-rehearsal", DIGEST, HELD);
    assert!(!said.iter().any(|one| one.contains(AT)), "{said:?}");
}

#[test]
fn a_rehearsal_naming_no_other_service_of_its_plugin_is_refused() {
    for named in ["seerr", "kiosk"] {
        let said = rehearsing(named, DIGEST, HELD);
        assert!(
            names(&said, &[AT, "which is no other service of this plugin"]),
            "{named}: {said:?}"
        );
    }
}

#[test]
fn a_rehearsal_on_another_image_than_the_upstreams_is_refused() {
    let other = "sha256:0000000000000000000000000000000000000000000000000000000000000000";
    let said = rehearsing("kiosk-rehearsal", other, HELD);
    assert!(
        names(
            &said,
            &[AT, "another image digest than the service it fronts"]
        ),
        "{said:?}"
    );
}

#[test]
fn a_rehearsal_anything_reaches_is_refused() {
    for (added, what) in [
        (
            "speaks      = [\"media.serve@1\"]\ncontract    = 8082\n",
            "speaks a contract",
        ),
        ("port        = 25690\n", "publishes a port"),
    ] {
        let said = rehearsing("kiosk-rehearsal", DIGEST, &format!("{HELD}{added}"));
        assert!(names(&said, &[AT, what]), "{what}: {said:?}");
    }
}

#[test]
fn a_rehearsal_not_held_inside_the_stack_is_refused_naming_the_field() {
    for added in ["", "network     = { fenced = true }\n"] {
        let said = rehearsing("kiosk-rehearsal", DIGEST, added);
        assert!(
            names(&said, &[AT, "does not declare network.internal = true"]),
            "{added}: {said:?}"
        );
    }
}
