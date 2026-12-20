use crate::refusing::tests::{names, said, with};

const STANDS: &str = "service komga.stand_ins";

/// What this build says of the fixture's service standing `host` in with `file`.
fn standing(host: &str, file: &str) -> Vec<String> {
    said(&with(&format!(
        "stand_ins   = {{ \"{host}\" = \"{file}\" }}\n"
    )))
}

#[test]
fn a_host_stood_in_for_with_a_file_beneath_the_source_is_refused_nothing() {
    assert_eq!(
        said(&with(
            "stand_ins   = { \"api.komga.org\" = \"stand-ins/api.komga.org.json\", \
             \"cdn.komga.org\" = \"./cdn.json\" }\ntrusts      = \"/etc/ssl/certs/ca-certificates.crt\"\n"
        )),
        Vec::<String>::new()
    );
}

#[test]
fn a_host_stood_in_for_is_a_dns_name_no_party_and_no_service_answers_to() {
    for host in [
        "localhost",
        "Api.Komga.org",
        "10.0.0.1",
        "komga org",
        "-a.org",
    ] {
        let said = standing(host, "stand-in.json");
        assert!(
            names(&said, &[STANDS, host, "not a DNS name"]),
            "{host}: {said:?}"
        );
    }
    let said = standing("conformance-download", "stand-in.json");
    assert!(
        names(
            &said,
            &[
                STANDS,
                "conformance-download",
                "the download client answers to"
            ]
        ),
        "{said:?}"
    );
    let said = standing("komga", "stand-in.json");
    assert!(
        names(&said, &[STANDS, "the plugin's service komga answers to"]),
        "{said:?}"
    );
}

#[test]
fn a_stand_in_s_file_lies_beneath_the_plugin_s_source() {
    for file in [
        "",
        "/etc/passwd",
        "../elsewhere.json",
        "stand-ins/../../up.json",
    ] {
        let said = standing("api.komga.org", file);
        assert!(
            names(&said, &[STANDS, "not a path beneath the plugin's source"]),
            "{file}: {said:?}"
        );
    }
}

#[test]
fn the_bundle_a_service_trusts_is_an_absolute_path_inside_its_container() {
    for trusts in ["etc/ssl/cert.pem", "/", "/etc/../root/cert.pem", ""] {
        let said = said(&with(&format!("trusts      = \"{trusts}\"\n")));
        assert!(
            names(&said, &["service komga.trusts", "not an absolute path"]),
            "{trusts}: {said:?}"
        );
    }
}
