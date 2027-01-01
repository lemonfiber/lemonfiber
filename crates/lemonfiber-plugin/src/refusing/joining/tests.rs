use crate::refusing::tests::{said, with};

/// Where the refusals about the fixture's siblings are said.
const AT: &str = "service komga.joins";

/// What the fixture's sibling is declared with before `added`.
const SIBLING: &str = "[[service]]\nid          = \"komga-db\"\nname        = \"Komga database\"\n\
                       image       = \"docker.io/library/postgres\"\n\
                       digest      = \"sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945\"\n\
                       tag         = \"16.4\"\ncriticality = \"important\"\n";

/// What the fixture says about its service declaring `joins`, beside a sibling `komga-db`
/// with `added` to its table and `after` after it.
fn joining(joins: &str, added: &str, after: &str) -> Vec<String> {
    said(&with(&format!("joins       = {joins}\n")).replace(
        "[[claim]]\n",
        &format!("{SIBLING}{added}\n{after}[[claim]]\n"),
    ))
}

/// The refusals said where the fixture's siblings are named.
fn refused(said: &[String]) -> Vec<&String> {
    said.iter().filter(|one| one.contains(AT)).collect()
}

#[test]
fn a_service_may_join_a_sibling_reached_by_nothing_else() {
    let said = joining("[\"komga-db\"]", "", "");
    assert!(refused(&said).is_empty(), "{said:?}");
}

#[test]
fn a_name_that_is_no_other_service_of_the_plugin_is_refused() {
    for joins in ["[\"komga-cache\"]", "[\"komga\"]"] {
        let said = joining(joins, "", "");
        assert!(
            refused(&said)
                .iter()
                .any(|one| one.contains("is no other service of this plugin")),
            "{joins}: {said:?}"
        );
    }
}

#[test]
fn a_sibling_named_twice_is_refused() {
    let said = joining("[\"komga-db\", \"komga-db\"]", "", "");
    assert!(
        refused(&said)
            .iter()
            .any(|one| one.contains("it names more than once")),
        "{said:?}"
    );
}

#[test]
fn a_sibling_reached_by_anything_but_its_plugin_is_refused() {
    let ask = "[[ask]]\nservice    = \"komga-db\"\ncapability = \"dashboard.show\"\n\n";
    let wiring = "[[wiring]]\nservice         = \"komga-db\"\ndashboard_group = \"Library\"\n\n";
    let adapter = "[[service]]\nid          = \"komga-db-adapter\"\nname        = \"Adapter\"\n\
                   image       = \"ghcr.io/lemonfiber-plugins/komga\"\n\
                   digest      = \"sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945\"\n\
                   tag         = \"main-0123456789ab\"\ncriticality = \"important\"\n\
                   listens     = 8080\nspeaks      = [\"media.serve@1\"]\nfronts      = \"komga-db\"\n\n";
    for (added, after, what) in [
        (
            "speaks      = [\"media.serve@1\"]\nlistens     = 8080\n",
            "",
            "speaks a contract",
        ),
        (
            "provides    = [\"komga:kobo-sync\"]\n",
            "",
            "provides a capability",
        ),
        ("", ask, "asks a capability"),
        (
            "port        = 5432\nbind        = \"loopback\"\n",
            "",
            "publishes a port",
        ),
        (
            "network     = { internal = true }\n",
            "",
            "declares network",
        ),
        (
            "egress      = { read_at = \"v1\", hosts = [{ host = \"example.org\", read_from = [\"a.ts:1\"] }] }\n",
            "",
            "declares egress",
        ),
        ("", wiring, "a wiring names"),
        ("", adapter, "an adapter fronts"),
    ] {
        let said = joining("[\"komga-db\"]", added, after);
        assert!(
            refused(&said).iter().any(|one| one.contains(&format!(
                "names komga-db, which {what}, and a joined sibling is reached by its plugin's \
                 services alone"
            ))),
            "{what}: {said:?}"
        );
    }
}

#[test]
fn a_sibling_told_up_by_a_command_is_held_to_what_a_command_health_takes() {
    let health =
        |declared: &str| joining("[\"komga-db\"]", &format!("health      = {declared}\n"), "");
    let fit = health(r#"{ kind = "command", run = ["pg_isready", "-U", "komga"] }"#);
    assert!(
        !fit.iter()
            .any(|one| one.contains("service komga-db.health")),
        "{fit:?}"
    );
    for (declared, at) in [
        (r#"{ kind = "command" }"#, "service komga-db.health: "),
        (
            r#"{ kind = "command", run = ["pg_isready"], path = "/" }"#,
            "service komga-db.health.path: ",
        ),
        (
            r#"{ kind = "tcp", run = ["pg_isready"] }"#,
            "service komga-db.health.run: ",
        ),
        (
            r#"{ kind = "command", run = ["pg_isready", "$POSTGRES_USER"] }"#,
            "service komga-db.health.run[1]: ",
        ),
    ] {
        let said = health(declared);
        assert!(
            said.iter().any(|one| one.starts_with(at)),
            "{declared}: {said:?}"
        );
    }
}

/// The fixture with its service declaring `joins` of `komga-db` and `added`, beside that
/// sibling.
fn sharing(added: &str) -> String {
    with(&format!("joins       = [\"komga-db\"]\n{added}"))
        .replace("[[claim]]\n", &format!("{SIBLING}\n[[claim]]\n"))
}

/// The refusals said of the fixture's service sharing its network beyond its plugin.
fn shared(said: &[String]) -> Vec<&String> {
    refused(said)
        .into_iter()
        .filter(|one| one.contains("is declared on a service that"))
        .collect()
}

#[test]
fn joins_on_a_service_whose_network_others_share_is_refused() {
    let adapter = "[[service]]\nid          = \"komga-guard\"\nname        = \"Guard adapter\"\n\
                   image       = \"ghcr.io/lemonfiber-plugins/komga\"\n\
                   digest      = \"sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945\"\n\
                   tag         = \"main-0123456789ab\"\ncriticality = \"important\"\n\
                   listens     = 8080\nspeaks      = [\"network.egress-guard@1\"]\nfronts      = \"komga\"\n\n";
    let hosting =
        "holds the network every service taking network.via = network.egress-guard runs inside";
    for (text, what) in [
        (
            sharing("network     = { via = \"network.egress-guard\" }\n"),
            "runs inside the network of the service filling network.egress-guard",
        ),
        (
            sharing("network     = { fronted = true }\n"),
            "runs inside the network of the guard it fronts",
        ),
        (
            sharing("").replace(
                "provides    = [\"media.serve\", \"komga:kobo-sync\"]",
                "provides    = [\"media.serve\", \"komga:kobo-sync\", \"network.egress-guard\"]",
            ),
            hosting,
        ),
        (
            sharing("speaks      = [\"network.egress-guard@1\"]\nlistens     = 8080\n"),
            hosting,
        ),
        (
            sharing("").replace("[[claim]]\n", &format!("{adapter}[[claim]]\n")),
            hosting,
        ),
    ] {
        let said = said(&text);
        assert!(
            shared(&said).iter().any(|one| one.contains(&format!(
                "is declared on a service that {what}, a network services outside this plugin \
                 share, and a joined sibling is reached by its plugin's services alone"
            ))),
            "{what}: {said:?}"
        );
    }
}

#[test]
fn joins_on_a_service_keeping_a_network_namespace_of_its_own_is_not_refused_for_it() {
    for added in [
        "",
        "network     = { internal = true }\n",
        "network     = { fenced = true }\n",
    ] {
        let said = said(&sharing(added));
        assert!(shared(&said).is_empty(), "{added}: {said:?}");
    }
}
