//! A stopped container tied to a network that went is created again; one whose networks are
//! still there is started as it is.

use std::sync::Arc;

use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::support::Reporting;
use lemonfiber_ports::docker::{Health, Lifecycle};

use super::{digested, endpoint, machine, obeying, of, renewed, FIRST};

/// Each command taking containers away before a start of `scope`, over an engine holding the
/// networks `held`, where `web`, doing `lifecycle`, was put on `a` and on the `b` of the id
/// `tied`, and the project puts it on `a` alone or, where `both`, on `b` too.
async fn taken(
    name: &str,
    (held, both): (&[&str], bool),
    (lifecycle, tied): (Lifecycle, &str),
    scope: &[&str],
) -> Vec<Vec<String>> {
    let document = if both {
        FIRST.to_owned()
    } else {
        FIRST.replace("    networks: [a, b]\n", "    networks: [a]\n")
    };
    let first = digested(&format!("severed-{name}-first"), &document).await;
    let declared: Vec<(&str, &str)> = held.iter().map(|one| ("lemonfiber", *one)).collect();
    let networks = Networked::holding(&declared);
    networks.standing("id-web", endpoint("lemonfiber_a", &["web"], None));
    networks.standing(
        "id-web",
        lemonfiber_ports::docker::Endpoint {
            id: tied.to_owned(),
            ..endpoint("lemonfiber_b", &["web"], None)
        },
    );
    let runner = obeying();
    let name = format!("severed-{name}");
    let mut ctx = machine(&name, &document, &[], (&networks, &runner));
    let on = ["lemonfiber_a", "lemonfiber_b"];
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["web"], lifecycle, Health::None).labelled(
            "web",
            of(&first, "web"),
            &on,
        ),
    );
    renewed(&ctx, scope, &[], &runner).await
}

#[tokio::test]
async fn a_stopped_container_whose_network_went_is_created_again() {
    let stopped = (Lifecycle::Exited, "lemonfiber_b-0");

    let gone = taken("gone", (&["a"], false), stopped, &["web"]).await;

    assert_eq!(gone, [["rm", "web"]]);
}

#[tokio::test]
async fn a_stopped_container_whose_network_was_made_again_under_its_name_is_created_again() {
    let stopped = (Lifecycle::Exited, "an-earlier-one");

    let another = taken("another", (&["a", "b"], true), stopped, &["web"]).await;

    assert_eq!(another, [["rm", "web"]]);
}

#[tokio::test]
async fn a_container_the_engine_can_start_or_no_start_reaches_is_left_as_it_is() {
    let whole = (&["a", "b"][..], true);
    let web = &["web"][..];
    for (name, held, was, scope) in [
        ("whole", whole, (Lifecycle::Exited, "lemonfiber_b-0"), web),
        ("unsaid", whole, (Lifecycle::Created, ""), web),
        ("up", whole, (Lifecycle::Running, "an-earlier-one"), web),
        (
            "elsewhere",
            (&["a"][..], false),
            (Lifecycle::Exited, "lemonfiber_b-0"),
            &["tv"][..],
        ),
    ] {
        let ran = taken(name, held, was, scope).await;

        assert!(ran.is_empty(), "{name}: {ran:?}");
    }
}
