use super::super::tests::{names, said, with};

/// What a service that asks `data` of what is already there is refused for.
fn refused(data: &str) -> Vec<String> {
    said(&with(&format!("data = {data}\n")))
}

/// Data from a version up to the service's own, asked of its own port, is no fault.
#[test]
fn data_from_a_version_up_to_its_own_is_taken() {
    for data in [
        r#"{ from = "1" }"#,
        r#"{ from = "1.11.0" }"#,
        r#"{ from = "v1.11", asked = { path = "/api/v1/about", field = "version" } }"#,
    ] {
        let found = refused(data);
        assert!(found.is_empty(), "{data}: {found:?}");
    }
}

/// **A service that would refuse what it wrote itself is refused**, and so is a version
/// nothing can be ordered against.
#[test]
fn a_version_later_than_its_own_or_that_is_none_is_refused() {
    for (from, why) in [
        ("2", "later than the 1.11.0 it runs"),
        ("1.11.1", "later than the 1.11.0 it runs"),
        ("latest", "cannot be ordered"),
        ("", "cannot be ordered"),
    ] {
        let found = refused(&format!("{{ from = {from:?} }}"));
        assert!(
            names(&found, &["service komga.data.from", why]),
            "{from}: {found:?}"
        );
    }
}

/// **A version is asked of the service itself and of nobody else**: no other host, no blank
/// field, and no service without a port.
#[test]
fn a_version_is_asked_on_the_services_own_port_alone() {
    for path in [
        "//elsewhere.example/version",
        "https://elsewhere.example",
        "about",
        "/a b",
    ] {
        let found = refused(&format!(
            r#"{{ from = "1", asked = {{ path = {path:?}, field = "version" }} }}"#
        ));
        assert!(
            names(&found, &["service komga.data.asked.path", "own port"]),
            "{path}: {found:?}"
        );
    }
    let blank = refused(r#"{ from = "1", asked = { path = "/about", field = " " } }"#);
    assert!(
        names(&blank, &["service komga.data.asked.field", "is blank"]),
        "{blank:?}"
    );

    let unreached = said(
        &with("data = { from = \"1\", asked = { path = \"/about\", field = \"version\" } }\n")
            .replace("port        = 25600\nbind        = \"lan\"\n", ""),
    );
    assert!(
        names(
            &unreached,
            &["service komga.data.asked:", "no port it answers on"]
        ),
        "{unreached:?}"
    );
}
