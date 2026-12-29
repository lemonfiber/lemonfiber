use crate::refusing::tests::{names, said, with};

/// What this build says of the fixture's service declaring `discovery`.
fn discovering(discovery: &str) -> Vec<String> {
    said(&with(&format!("discovery   = {discovery}\n")))
}

#[test]
fn plex_s_discovery_is_refused_nothing() {
    assert_eq!(
        discovering(
            r#"{ udp = ["239.255.255.250:1900", "255.255.255.255:65001", "224.0.0.251:5353"], igmp = ["224.0.0.22", "239.255.255.250"] }"#
        ),
        Vec::<String>::new()
    );
}

#[test]
fn an_entry_that_does_not_read_as_its_kind_is_refused_naming_it() {
    for (kind, entry) in [
        ("udp", "239.255.255.250"),
        ("udp", "239.255.255.250:0"),
        ("udp", "239.255.255.250:01900"),
        ("udp", "239.255.255.250:65536"),
        ("udp", "239.255.255.250:+1900"),
        ("udp", "ff02::c:1900"),
        ("udp", "239.255.255.250:1900:1"),
        ("igmp", "224.0.0.22:0"),
        ("igmp", "224.0.0.022"),
        ("igmp", "all-routers"),
    ] {
        let said = discovering(&format!("{{ {kind} = [\"{entry}\"] }}"));
        assert!(
            names(
                &said,
                &[
                    &format!("service komga.discovery.{kind}"),
                    entry,
                    "does not read as"
                ]
            ),
            "{entry}: {said:?}"
        );
    }
}

#[test]
fn an_address_beyond_the_link_is_refused_naming_it() {
    for (kind, entry) in [
        ("udp", "1.1.1.1:53"),
        ("udp", "192.168.1.255:1900"),
        ("udp", "224.0.1.1:123"),
        ("udp", "239.255.255.251:1900"),
        ("igmp", "255.255.255.255"),
        ("igmp", "239.1.1.1"),
    ] {
        let said = discovering(&format!("{{ {kind} = [\"{entry}\"] }}"));
        assert!(
            names(
                &said,
                &[
                    &format!("service komga.discovery.{kind}"),
                    entry,
                    "beyond the link",
                    "224.0.0.0/24"
                ]
            ),
            "{entry}: {said:?}"
        );
    }
}

#[test]
fn another_kind_an_entry_named_twice_and_more_than_sixteen_are_refused() {
    let said = discovering(r#"{ tcp = ["239.255.255.250:1900"] }"#);
    assert!(
        names(
            &said,
            &["service komga.discovery.tcp", "is neither udp nor igmp"]
        ),
        "{said:?}"
    );
    let said = discovering(r#"{ igmp = ["224.0.0.22", "224.0.0.22"] }"#);
    assert!(
        names(&said, &["service komga.discovery.igmp", "224.0.0.22 twice"]),
        "{said:?}"
    );
    let udp: Vec<String> = (1..=9)
        .map(|port| format!("\"224.0.0.251:{port}\""))
        .collect();
    let igmp: Vec<String> = (1..=8).map(|last| format!("\"224.0.0.{last}\"")).collect();
    let said = discovering(&format!(
        "{{ udp = [{}], igmp = [{}] }}",
        udp.join(", "),
        igmp.join(", ")
    ));
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        names(
            &said,
            &["service komga.discovery.udp", "224.0.0.251:9", "16 entries"]
        ),
        "{said:?}"
    );
}
