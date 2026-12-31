//! A stopped container tied to a network that went is created again; one whose networks are
//! still there is started as it is.

use std::sync::Arc;

use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::support::Reporting;
use lemonfiber_ports::docker::{Health, Lifecycle};

use super::{digested, endpoint, machine, obeying, of, renewed, FENCED, FIRST};
use crate::model::CreatedAgain;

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

/// The network a container was created on is the one the engine starts it on, by its name,
/// also once it was disconnected from it.
#[tokio::test]
async fn a_stopped_container_starting_on_a_network_that_went_is_created_again() {
    let first = digested("severed-mode-first", FIRST).await;
    for (starts_on, again) in [
        ("lemonfiber_gone", true),
        ("lemonfiber_a", false),
        ("bridge", false),
    ] {
        let networks = Networked::holding(&[("lemonfiber", "a"), ("lemonfiber", "b")]);
        networks.starting_on("id-web", starts_on);
        let runner = obeying();
        let name = format!("severed-mode-{starts_on}");
        let mut ctx = machine(&name, FIRST, &[], (&networks, &runner));
        ctx.seams.engine = Arc::new(
            Reporting::holding(&["web"], Lifecycle::Exited, Health::None).labelled(
                "web",
                of(&first, "web"),
                &[],
            ),
        );

        let ran = renewed(&ctx, &["web"], &[], &runner).await;

        let expected: Vec<Vec<String>> = if again {
            vec![vec!["rm".to_owned(), "web".to_owned()]]
        } else {
            Vec::new()
        };
        assert_eq!(ran, expected, "{starts_on}");
    }
}

#[tokio::test]
async fn a_container_the_engine_can_start_or_no_start_reaches_is_left_as_it_is() {
    let whole = (&["a", "b"][..], true);
    let web = &["web"][..];
    for (name, held, was, scope) in [
        ("whole", whole, (Lifecycle::Exited, "lemonfiber_b-0"), web),
        ("unsaid", whole, (Lifecycle::Created, ""), web),
        ("up", whole, (Lifecycle::Running, "an-earlier-one"), web),
        ("paused", whole, (Lifecycle::Paused, "an-earlier-one"), web),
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

/// The project with `crawler` running inside the network of `fence`, which is stopped, was
/// created on `starts_on` and is on nothing else, with what it says.
async fn behind(
    name: &str,
    starts_on: &str,
) -> (
    crate::app::Ctx,
    Arc<lemonfiber_fixtures::support::Recording>,
    Arc<lemonfiber_fixtures::heard::Heard>,
) {
    let first = digested(&format!("severed-{name}-first"), FENCED).await;
    let networks = Networked::holding(&[("lemonfiber", "a")]);
    networks.starting_on("id-fence", starts_on);
    let runner = obeying();
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let name = format!("severed-{name}");
    let mut ctx = machine(&name, FENCED, &[], (&networks, &runner))
        .with_narrator(Arc::clone(&heard) as Arc<dyn crate::ports::Narrator>);
    let guard = Reporting::holding(&["fence"], Lifecycle::Exited, Health::None).labelled(
        "fence",
        of(&first, "fence"),
        &["lemonfiber_a"],
    );
    let inside = Reporting::holding(&["crawler"], Lifecycle::Running, Health::None).labelled(
        "crawler",
        of(&first, "crawler"),
        &[],
    );
    ctx.seams.engine = Arc::new(guard.alongside(inside));
    (ctx, runner, heard)
}

/// What is said of the one still running inside.
const SAID: &str = "crawler runs in the network of fence, which is gone, so crawler is started \
                    again. Without that network it could not be asked what it is doing, so it \
                    cannot be told whether anything downloading there is interrupted";

/// The engine takes the network from what runs inside a container when that one stops, and
/// does not give it back when it starts again.
#[tokio::test]
async fn one_running_inside_the_network_of_one_created_again_goes_with_it_and_is_said() {
    let (ctx, runner, heard) = behind("inside", "lemonfiber_gone").await;
    let fence = ["fence".to_owned()];

    let named = super::super::loose(&ctx, &fence, &[]).await;
    let ran = renewed(&ctx, &["fence"], &[], &runner).await;

    let one = |service: &str, running| CreatedAgain {
        service: service.to_owned(),
        running,
    };
    assert_eq!(named, [one("crawler", true), one("fence", false)]);
    assert_eq!(ran, [["rm", "crawler", "fence"]]);
    assert_eq!(heard.said(), [SAID]);
}

/// The engine takes nothing away here, so what is said was said before it was asked to.
#[tokio::test]
async fn one_running_inside_is_said_before_anything_is_taken_away() {
    let (mut ctx, _, heard) = behind("before", "lemonfiber_gone").await;
    let refusing = Arc::new(lemonfiber_fixtures::support::Recording::answering(Ok(
        lemonfiber_fixtures::support::refused("in use"),
    )));
    ctx.seams.runner = refusing.clone();

    let came_to = super::super::renewed(&ctx, &["fence".to_owned()], &[], |gone| {
        std::iter::once("rm".to_owned()).chain(gone).collect()
    })
    .await;

    assert!(came_to.is_err(), "{came_to:?}");
    assert_eq!(refusing.seen(), [["rm", "crawler", "fence"]]);
    assert_eq!(heard.said(), [SAID]);
}

#[tokio::test]
async fn one_running_inside_the_network_of_one_started_as_it_is_is_left_and_not_named() {
    let (ctx, runner, heard) = behind("kept", "lemonfiber_a").await;

    let named = super::super::loose(&ctx, &["fence".to_owned()], &[]).await;
    let ran = renewed(&ctx, &["fence"], &[], &runner).await;

    assert!(named.is_empty(), "{named:?}");
    assert!(ran.is_empty(), "{ran:?}");
    assert!(heard.said().is_empty(), "{:?}", heard.said());
}

/// What starts a part alone takes away only what is stopped: one still running inside is
/// started again once the other is ready.
#[tokio::test]
async fn one_running_inside_is_not_taken_away_before_a_part_is_started_alone() {
    let (ctx, runner, _) = behind("alone", "lemonfiber_gone").await;

    let gone = super::super::let_go(&ctx, &["fence".to_owned()]).await;

    assert_eq!(gone.ok(), Some(vec!["fence".to_owned()]));
    let ran = runner.seen();
    assert!(
        !ran.iter().flatten().any(|word| word == "crawler"),
        "{ran:?}"
    );
}

/// An engine that does not say which networks it holds has none of them called gone.
#[tokio::test]
async fn nothing_is_named_where_the_engine_does_not_say_which_networks_it_holds() {
    let (mut ctx, _, _) = behind("unlisted", "lemonfiber_gone").await;
    ctx.seams.networks = Networked::unlisting();

    let named = super::super::loose(&ctx, &["fence".to_owned()], &[]).await;

    assert!(named.is_empty(), "{named:?}");
}

/// What `networks` and `engine` leave to say of the stopped `web`: whether anything is created
/// again, and why it cannot be said.
async fn unsaid(name: &str, networks: Arc<Networked>, engine: Reporting) -> (bool, String) {
    let runner = obeying();
    let name = format!("severed-unsaid-{name}");
    let mut ctx = machine(&name, FIRST, &[], (&networks, &runner));
    ctx.seams.engine = Arc::new(engine);
    let said = crate::app::project::loosened(&ctx, &["web".to_owned()], &[]).await;
    (said.created.is_empty(), said.unread.unwrap_or_default())
}

#[tokio::test]
async fn what_the_engine_does_not_answer_is_said_and_is_not_read_as_nothing() {
    let holding = || Reporting::holding(&["web"], Lifecycle::Exited, Health::None);
    let unlisted = holding().refusing(&[lemonfiber_fixtures::support::Question::List]);
    for (name, networks, engine, why) in [
        (
            "networks",
            Networked::unlisting(),
            holding(),
            "did not say what it holds",
        ),
        (
            "containers",
            Networked::none(),
            unlisted,
            "did not say what it holds",
        ),
        (
            "standing",
            Networked::unstanding(&[]),
            holding(),
            "did not say which networks they are on: web",
        ),
    ] {
        let (nothing, said) = unsaid(name, networks, engine).await;
        assert!(nothing && said.contains(why), "{name}: {said}");
    }
    let (nothing, said) = unsaid("answered", Networked::none(), holding()).await;
    assert!(nothing && said.is_empty(), "{said}");
}

/// What was said before the yes is kept after it, with each one found since.
#[test]
fn what_was_said_before_is_kept_beside_what_is_found_later() {
    let again = |services: &[&str], unread: Option<&str>| crate::app::project::Loosened {
        created: services
            .iter()
            .map(|service| CreatedAgain {
                service: (*service).to_owned(),
                running: false,
            })
            .collect(),
        unread: unread.map(str::to_owned),
    };

    let kept = again(&["web", "db"], Some("before")).beside(again(&["db", "mail"], None));
    let later = again(&[], Some("before")).beside(again(&[], Some("after")));

    assert_eq!(kept, again(&["web", "db", "mail"], Some("before")));
    assert_eq!(later, again(&[], Some("after")));
}
