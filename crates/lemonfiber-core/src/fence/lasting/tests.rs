use super::{source, Family, Lifts};

#[test]
fn the_last_line_always_refuses_the_engines_resolver_and_the_opening_ones_come_first() {
    let refusing = "iptables -I OUTPUT 1 -d 127.0.0.11 -j DROP\n";
    let four = "iptables -t mangle -A POSTROUTING -j TTL --ttl-set 64\n";
    let six = "ip6tables -t mangle -A POSTROUTING -j HL --hl-set 64\n";
    let rules = |four, six| Lifts { four, six }.rules();

    assert_eq!(rules(false, false), refusing);
    assert_eq!(rules(true, false), format!("{four}{refusing}"));
    assert_eq!(rules(false, true), format!("{six}{refusing}"));
    assert_eq!(rules(true, true), format!("{four}{six}{refusing}"));
}

#[test]
fn a_family_is_closed_only_where_it_is_opened_again() {
    for lifts in Lifts::every() {
        let sysctls = lifts.sysctls();
        for family in Family::ALL {
            for (name, value) in family.closing() {
                let written = sysctls.get(name).copied();
                assert_eq!(written, lifts.over(family).then_some(*value), "{name}");
            }
        }
    }
}

#[test]
fn each_set_of_rules_is_kept_in_a_file_of_its_own() {
    let files: std::collections::BTreeSet<String> =
        Lifts::every().into_iter().map(Lifts::file).collect();
    assert_eq!(files.len(), 4);
    assert!(files.iter().all(|file| file.len() == 12));
    assert_eq!(source("ab"), "./last-rules/ab");
}

#[test]
fn the_engine_is_tried_with_the_very_rule_that_opens_it() {
    for (family, tool, other) in [
        (Family::Four, "iptables", "ip6tables"),
        (Family::Six, "ip6tables", "iptables"),
    ] {
        let script = family.trying();
        let lifts = Lifts {
            four: family == Family::Four,
            six: family == Family::Six,
        };
        let line = lifts.rules().lines().next().unwrap_or_default().to_owned();
        let rule = line.strip_prefix(&format!("{tool} ")).unwrap_or_default();
        assert!(!rule.is_empty() && script.contains(rule), "{script}");
        assert!(script.contains(&format!("in {tool} {tool}-nft {tool}-legacy;")));
        assert!(!script.contains(&format!(" {other}")), "{script}");
    }
    assert_eq!((Family::Four.name(), Family::Six.name()), ("IPv4", "IPv6"));
}
