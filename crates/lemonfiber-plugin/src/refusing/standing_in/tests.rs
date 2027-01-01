use crate::refusing::tests::{names, said, speaking, with};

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
        "*.org",
        "*.*.komga.org",
        "a.*.komga.org",
        "*komga.org",
    ] {
        let said = standing(host, "stand-in.json");
        assert!(
            names(
                &said,
                &[STANDS, host, "neither a DNS name nor *. followed by one"]
            ),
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
fn a_host_beneath_a_suffix_is_stood_in_for_and_never_told_to_a_variable() {
    assert_eq!(
        standing("*.hash.plex.direct", "stand-in.json"),
        Vec::<String>::new()
    );
    let said = said(&with(
        "stand_ins   = { \"*.hash.plex.direct\" = \"stand-in.json\" }\n\
         stand_in_env = { PLEX_DIRECT = \"*.hash.plex.direct\" }\n",
    ));
    assert!(
        names(
            &said,
            &[
                "service komga.stand_in_env.PLEX_DIRECT",
                "*.hash.plex.direct",
                "stands for many names"
            ]
        ),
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

const MIRROR: &str = "stand_ins   = { \"mirror.komga.org\" = \"stand-ins/mirror.json\" }\n";

/// What this build says of the fixture's service standing in for `mirror.komga.org` and
/// declaring `added`.
fn telling(added: &str) -> Vec<String> {
    said(&with(&format!("{MIRROR}{added}")))
}

/// The fixture's service as an adapter in front of `komga-server`, the upstream declaring
/// `upstream` and the adapter `adapter`.
fn fronting(upstream: &str, adapter: &str) -> Vec<String> {
    said(
        &speaking(
            r#"["media.serve@1"]"#,
            &format!("listens     = 8080\n{adapter}"),
        )
        .replace(
            "id          = \"komga-server\"\n",
            &format!("id          = \"komga-server\"\n{upstream}"),
        ),
    )
}

#[test]
fn a_service_is_told_the_address_of_its_own_stand_in_or_of_one_its_upstream_reaches() {
    assert_eq!(
        telling(
            "stand_in_env = { MIRROR_URL = \"mirror.komga.org\", _MIRROR = \"mirror.komga.org\" }\n"
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        fronting(
            MIRROR,
            "stand_in_env = { MIRROR_URL = \"mirror.komga.org\" }\n"
        ),
        Vec::<String>::new()
    );
}

#[test]
fn a_variable_told_a_stand_in_s_address_is_named_as_a_variable_is() {
    for name in ["mirror_url", "1MIRROR", "MIRROR-URL", ""] {
        let said = telling(&format!(
            "stand_in_env = {{ \"{name}\" = \"mirror.komga.org\" }}\n"
        ));
        assert!(
            names(
                &said,
                &[
                    &format!("service komga.stand_in_env.{name}"),
                    "upper-case letters"
                ]
            ),
            "{name}: {said:?}"
        );
    }
}

#[test]
fn a_variable_lemonfiber_writes_is_never_told_a_stand_in_s_address() {
    for name in ["TZ", "PUID", "PGID"] {
        let said = telling(&format!(
            "stand_in_env = {{ {name} = \"mirror.komga.org\" }}\n"
        ));
        assert!(
            names(
                &said,
                &[
                    &format!("service komga.stand_in_env.{name}"),
                    "lemonfiber's to write"
                ]
            ),
            "{name}: {said:?}"
        );
    }
    let said = telling(
        "user_mode   = { uid_env = \"APP_UID\", gid_env = \"APP_GID\" }\n\
         stand_in_env = { APP_GID = \"mirror.komga.org\" }\n",
    );
    assert!(
        names(
            &said,
            &[
                "service komga.stand_in_env.APP_GID",
                "lemonfiber's to write"
            ]
        ),
        "{said:?}"
    );
}

#[test]
fn a_variable_told_a_stand_in_s_address_is_declared_in_no_env_an_install_writes() {
    let said = telling(
        "env         = { MIRROR_URL = \"https://mirror.example.org\" }\n\
         stand_in_env = { MIRROR_URL = \"mirror.komga.org\" }\n",
    );
    assert!(
        names(
            &said,
            &[
                "service komga.stand_in_env.MIRROR_URL",
                "declared in env too"
            ]
        ),
        "{said:?}"
    );
}

#[test]
fn a_variable_is_told_only_the_address_of_a_stand_in_its_service_or_upstream_names() {
    let unstood = "neither the service's stand_ins nor those of the service it fronts";
    let said = telling("stand_in_env = { MIRROR_URL = \"elsewhere.example.org\" }\n");
    assert!(
        names(
            &said,
            &[
                "service komga.stand_in_env.MIRROR_URL",
                "elsewhere.example.org",
                unstood
            ]
        ),
        "{said:?}"
    );
    let said = fronting(
        "stand_in_env = { MIRROR_URL = \"mirror.komga.org\" }\n",
        MIRROR,
    );
    assert!(
        names(
            &said,
            &["service komga-server.stand_in_env.MIRROR_URL", unstood]
        ),
        "an upstream is not told what its adapter reaches: {said:?}"
    );
}
