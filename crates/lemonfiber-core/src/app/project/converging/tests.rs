//! A start creates again only the containers whose entry apart from its networks changed
//! or that were on a network created again, within what it reaches, and brings every other
//! container onto its service's networks where it runs.

use std::collections::BTreeMap;
use std::sync::Arc;

use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::{refused, spoke, Recording, Reporting};
use lemonfiber_ports::docker::{Endpoint, Health, Lifecycle, ENTRY_LABEL};
use lemonfiber_ports::process::Failure;

use crate::app::Ctx;
use crate::test_support::Holds as _;

/// The project with `tv` waiting for `db`, both on `a`, and `web` on `a` and `b`.
const FIRST: &str = "\
services:
  tv:
    image: tv:1
    depends_on:
      db:
        condition: service_started
    networks: [a]
  db:
    image: db:1
    networks: [a]
  web:
    image: web:1
    environment:
      PORT: '80'
    networks: [a, b]
networks:
  a:
    name: lemonfiber_a
    external: true
  b:
    name: lemonfiber_b
    external: true
  c:
    name: lemonfiber_c
    external: true
";

/// The project with `crawler` inside the network of `fence`, and `helper` inside `crawler`'s.
const FENCED: &str = "\
services:
  fence:
    image: fence:1
    networks: [a]
  crawler:
    image: crawler:1
    network_mode: service:fence
    depends_on: [fence]
  helper:
    image: helper:1
    network_mode: service:crawler
networks:
  a:
    name: lemonfiber_a
    external: true
";

/// What a container runs before the start: its service, its label and its networks.
type Running<'a> = (&'a str, Option<&'a str>, &'a [&'a str]);

/// A machine whose project is `document`, whose containers run as `running`, whose engine
/// connects and disconnects as `networks` does and whose program running the project answers
/// as `runner` does.
fn machine(
    name: &str,
    document: &str,
    running: &[Running<'_>],
    (networks, runner): (&Arc<Networked>, &Arc<Recording>),
) -> Ctx {
    overlaid(
        name,
        document,
        running,
        (networks, runner),
        (Vec::new(), Pulled::unreachable("no engine")),
    )
}

/// The same machine, with the operator's `overlays` layered over its project and the images
/// its references name as `images` says.
fn overlaid(
    name: &str,
    document: &str,
    running: &[Running<'_>],
    (networks, runner): (&Arc<Networked>, &Arc<Recording>),
    (overlays, images): (Vec<std::path::PathBuf>, Arc<Pulled>),
) -> Ctx {
    let dir = Scratch::new(&format!("converging-{name}"));
    let _ = std::fs::write(dir.join(crate::project::FILE), document);
    let services: Vec<&str> = running.iter().map(|(service, ..)| *service).collect();
    let engine = running.iter().fold(
        Reporting::holding(&services, Lifecycle::Running, Health::Healthy),
        |engine, (service, entry, on)| engine.labelled(service, *entry, on),
    );
    crate::test_support::a_context()
        .runner(runner.clone())
        .engine(Arc::new(engine))
        .networks(networks.clone())
        .images(images)
        .settings(crate::config::Settings {
            overlays,
            ..crate::config::Settings::default()
        })
        .stack_in(dir)
        .build()
}

/// A program running the project that does what it is told.
fn obeying() -> Arc<Recording> {
    Arc::new(Recording::answering(Ok(spoke(""))))
}

/// Run what a start of `scope` takes away first over `ctx`; the services each command it ran
/// was aimed at.
async fn renewed(
    ctx: &Ctx,
    scope: &[&str],
    displaced: &[&str],
    runner: &Recording,
) -> Vec<Vec<String>> {
    let scope: Vec<String> = scope.iter().map(|one| (*one).to_owned()).collect();
    let displaced: Vec<String> = displaced.iter().map(|one| (*one).to_owned()).collect();
    let _ = super::renewed(ctx, &scope, &displaced, |gone| {
        std::iter::once("rm".to_owned()).chain(gone).collect()
    })
    .await;
    runner.seen()
}

/// Each service's digest, as the labels file the start wrote holds it.
fn digests(ctx: &Ctx) -> BTreeMap<String, String> {
    let text = crate::app::project::directory(ctx)
        .and_then(|directory| std::fs::read_to_string(directory.join(crate::project::LABELS)).ok())
        .unwrap_or_default();
    let labels: serde_norway::Value = serde_norway::from_str(&text).unwrap_or_default();
    labels
        .get("services")
        .and_then(serde_norway::Value::as_mapping)
        .into_iter()
        .flatten()
        .filter_map(|(service, entry)| {
            let digest = entry.get("labels")?.get(ENTRY_LABEL)?.as_str()?;
            Some((service.as_str()?.to_owned(), digest.to_owned()))
        })
        .collect()
}

/// The digests the project `document` gives its services, read on a machine of the name
/// `name` of its own.
async fn digested(name: &str, document: &str) -> BTreeMap<String, String> {
    let ctx = machine(name, document, &[], (&Networked::none(), &obeying()));
    let _ = super::renewed(&ctx, &[], &[], |_| Vec::new()).await;
    digests(&ctx)
}

/// The digest `digests` holds for `service`.
fn of<'a>(digests: &'a BTreeMap<String, String>, service: &str) -> Option<&'a str> {
    digests.get(service).map(String::as_str)
}

#[tokio::test]
async fn installs_adding_networks_to_running_services_restart_none_of_them() {
    let first = digested("installs_adding_networks-first", FIRST).await;
    let second_document = FIRST.replace(
        "    networks: [a]\n  db:",
        "    networks:\n      a:\n      b:\n        aliases: [shows]\n  db:",
    );
    let third_document = second_document.replace(
        "    networks: [a, b]\n",
        "    networks:\n      a:\n      b:\n      c:\n        ipv4_address: 10.80.0.4\n",
    );
    let networks = Networked::none();
    let runner = obeying();
    let running = [
        ("tv", of(&first, "tv"), &["lemonfiber_a"][..]),
        ("db", of(&first, "db"), &["lemonfiber_a"][..]),
        (
            "web",
            of(&first, "web"),
            &["lemonfiber_a", "lemonfiber_b"][..],
        ),
    ];
    let second = machine("second", &second_document, &running, (&networks, &runner));
    let ran_second = renewed(&second, &[], &[], &runner).await;
    let running = [
        (
            "tv",
            of(&first, "tv"),
            &["lemonfiber_a", "lemonfiber_b"][..],
        ),
        ("db", of(&first, "db"), &["lemonfiber_a"][..]),
        (
            "web",
            of(&first, "web"),
            &["lemonfiber_a", "lemonfiber_b"][..],
        ),
    ];
    let third = machine("third", &third_document, &running, (&networks, &runner));
    let ran_third = renewed(&third, &[], &[], &runner).await;

    assert!(ran_second.is_empty(), "{ran_second:?}");
    assert!(ran_third.is_empty(), "{ran_third:?}");
    assert_eq!(digests(&third), first);
    assert_eq!(
        networks.joined(),
        [
            "+lemonfiber_b id-tv tv,shows -",
            "+lemonfiber_c id-web web 10.80.0.4",
        ]
    );
}

#[tokio::test]
async fn a_changed_entry_creates_again_only_its_own_service() {
    let first = digested("a_changed_entry_creates_-first", FIRST).await;
    let runner = obeying();
    let running = [
        ("tv", of(&first, "tv"), &["lemonfiber_a"][..]),
        ("db", of(&first, "db"), &["lemonfiber_a"][..]),
        (
            "web",
            of(&first, "web"),
            &["lemonfiber_a", "lemonfiber_b"][..],
        ),
    ];
    let changed = FIRST.replace("PORT: '80'", "PORT: '81'");
    let ctx = machine("changed", &changed, &running, (&Networked::none(), &runner));

    let ran = renewed(&ctx, &[], &[], &runner).await;

    assert_eq!(ran, [["rm", "web"]]);
    assert_ne!(of(&digests(&ctx), "web"), of(&first, "web"));
}

#[tokio::test]
async fn a_service_that_was_on_a_network_created_again_is_created_again_alone() {
    let first = digested("a_service_that_was_on_a_-first", FIRST).await;
    let runner = obeying();
    let running = [
        ("tv", of(&first, "tv"), &[][..]),
        ("db", of(&first, "db"), &["lemonfiber_a"][..]),
        (
            "web",
            of(&first, "web"),
            &["lemonfiber_a", "lemonfiber_b"][..],
        ),
    ];
    let networks = Networked::none();
    let ctx = machine("displaced", FIRST, &running, (&networks, &runner));

    let ran = renewed(&ctx, &[], &["tv"], &runner).await;

    assert_eq!(ran, [["rm", "tv"]]);
    assert!(networks.joined().is_empty(), "{:?}", networks.joined());
}

#[tokio::test]
async fn a_container_leaves_each_network_of_the_project_its_service_no_longer_joins() {
    let first = digested("a_container_leaves_each_-first", FIRST).await;
    let runner = obeying();
    let running = [(
        "db",
        of(&first, "db"),
        &["bridge", "lemonfiber_a", "lemonfiber_c"][..],
    )];
    let networks = Networked::none();
    let ctx = machine("leaving", FIRST, &running, (&networks, &runner));

    let ran = renewed(&ctx, &[], &[], &runner).await;

    assert!(ran.is_empty(), "{ran:?}");
    assert_eq!(networks.joined(), ["-lemonfiber_c id-db"]);
}

/// A container on networks of its own whose service now runs inside a fence is left on them
/// by a start of something else, and created again by the start that reaches it.
#[tokio::test]
async fn a_container_whose_service_moved_inside_a_fence_keeps_its_networks_until_it_is_started() {
    let networks = Networked::holding(&[("lemonfiber", "a")]);
    let running: [Running<'_>; 2] = [
        ("crawler", Some("before"), &["lemonfiber_a"]),
        ("tv", None, &[]),
    ];
    let runner = obeying();
    let ctx = machine("moved-inside", FENCED, &running, (&networks, &runner));

    assert!(renewed(&ctx, &["tv"], &[], &runner).await.is_empty());
    assert!(networks.joined().is_empty(), "{:?}", networks.joined());

    assert_eq!(
        renewed(&ctx, &["crawler"], &[], &runner).await,
        [["rm", "crawler"]]
    );
}

/// A container whose service is held back on no network keeps the networks it runs on while
/// something else starts.
#[tokio::test]
async fn a_container_whose_service_is_held_back_keeps_its_networks_while_another_starts() {
    let document = FIRST.replace(
        "    image: web:1\n    environment:\n      PORT: '80'\n    networks: [a, b]\n",
        "    image: web:1\n    network_mode: none\n",
    );
    assert_ne!(document, FIRST);
    let networks = Networked::holding(&[("lemonfiber", "a"), ("lemonfiber", "b")]);
    let running: [Running<'_>; 1] = [("web", None, &["lemonfiber_a", "lemonfiber_b"])];
    let runner = obeying();
    let ctx = machine("held-back", &document, &running, (&networks, &runner));

    assert!(renewed(&ctx, &["db"], &[], &runner).await.is_empty());
    assert!(networks.joined().is_empty(), "{:?}", networks.joined());
}

#[tokio::test]
async fn a_start_creates_again_only_what_it_reaches_through_what_each_waits_for() {
    let runner = obeying();
    let running = [
        ("tv", Some("old"), &["lemonfiber_a"][..]),
        ("db", None, &["lemonfiber_a"][..]),
        ("web", Some("old"), &["lemonfiber_a", "lemonfiber_b"][..]),
    ];
    let ctx = machine("reached", FIRST, &running, (&Networked::none(), &runner));

    let ran = renewed(&ctx, &["tv"], &["web"], &runner).await;

    assert_eq!(ran, [["rm", "db", "tv"]]);
}

#[tokio::test]
async fn a_container_the_engine_will_not_connect_is_created_again_where_the_start_reaches_it() {
    let first = digested("a_container_the_engine_w-first", FIRST).await;
    let runner = obeying();
    let running = [
        ("tv", of(&first, "tv"), &[][..]),
        ("db", of(&first, "db"), &[][..]),
        ("web", of(&first, "web"), &[][..]),
    ];
    let ctx = machine(
        "unjoined",
        FIRST,
        &running,
        (&Networked::unjoining(&[]), &runner),
    );

    let ran = renewed(&ctx, &["web"], &[], &runner).await;

    assert_eq!(ran, [["rm", "web"]]);
}

#[tokio::test]
async fn a_fenced_container_that_will_not_go_refuses_the_start() {
    let runner = Arc::new(Recording::answering(Ok(refused("no such container"))));
    let running = [
        ("fence", None, &["lemonfiber_a"][..]),
        ("crawler", None, &[][..]),
    ];
    let ctx = machine("stuck", FENCED, &running, (&Networked::none(), &runner));

    let renewed = super::renewed(&ctx, &["crawler".to_owned()], &[], |gone| {
        std::iter::once("rm".to_owned()).chain(gone).collect()
    })
    .await;

    assert_eq!(runner.seen(), [["rm", "crawler", "fence"]]);
    assert_eq!(
        renewed.map_err(|problem| (problem.code, problem.detail)),
        Err((
            crate::error::codes::stack::CONTAINER_NOT_RENEWED,
            Some("no such container".to_owned())
        ))
    );
}

#[tokio::test]
async fn a_service_inside_a_fence_created_again_is_created_again_with_it_through_a_chain() {
    let fenced = digested("inside-fenced", FENCED).await;
    let changed = FENCED.replace("image: fence:1", "image: fence:2");
    let runner = obeying();
    let running = [
        ("fence", of(&fenced, "fence"), &["lemonfiber_a"][..]),
        ("crawler", of(&fenced, "crawler"), &[][..]),
        ("helper", of(&fenced, "helper"), &[][..]),
        ("tv", None, &["lemonfiber_a"][..]),
    ];
    let ctx = machine("inside", &changed, &running, (&Networked::none(), &runner));

    let ran = renewed(&ctx, &["fence"], &[], &runner).await;
    let after = digests(&ctx);

    assert_eq!(ran, [["rm", "crawler", "fence", "helper"]]);
    assert_ne!(of(&after, "helper"), of(&fenced, "helper"));
}

#[tokio::test]
async fn a_service_inside_a_fence_that_was_displaced_goes_with_it() {
    let fenced = digested("inside-moved-fenced", FENCED).await;
    let runner = obeying();
    let running = [
        ("fence", of(&fenced, "fence"), &["lemonfiber_a"][..]),
        ("crawler", of(&fenced, "crawler"), &[][..]),
        ("helper", of(&fenced, "helper"), &[][..]),
    ];
    let ctx = machine(
        "inside-moved",
        FENCED,
        &running,
        (&Networked::none(), &runner),
    );

    let ran = renewed(&ctx, &["fence"], &["fence"], &runner).await;

    assert_eq!(ran, [["rm", "crawler", "fence", "helper"]]);
}

#[tokio::test]
async fn an_overlay_and_a_secrets_file_are_part_of_what_a_container_is_created_from() {
    let with_secrets = FIRST.replace(
        "    image: db:1\n",
        "    image: db:1\n    env_file: [db.env, {path: more.env, required: false}]\n",
    );
    let before = digested("an_overlay_and_a_secrets-before", &with_secrets).await;
    let dir = Scratch::new("converging-overlay-file");
    let overlay = dir.join("overlay.yml");
    let _ = std::fs::write(
        &overlay,
        "services:\n  tv:\n    mem_limit: 1g\n    networks: [c]\n",
    );
    let ctx = overlaid(
        "overlaid",
        &with_secrets,
        &[],
        (&Networked::none(), &obeying()),
        (vec![overlay], Pulled::unreachable("no engine")),
    )
    .holding(dir);
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    let _ = std::fs::write(directory.join("db.env"), "KEY=secret\n");

    let renewed = super::renewed(&ctx, &[], &[], |_| Vec::new()).await;
    let after = digests(&ctx);

    assert!(renewed.is_ok());

    assert_ne!(of(&after, "tv"), of(&before, "tv"));
    assert_ne!(of(&after, "db"), of(&before, "db"));
    assert_eq!(of(&after, "web"), of(&before, "web"));
}

#[tokio::test]
async fn a_machine_with_no_project_written_creates_nothing_again() {
    let runner = obeying();
    let ctx = crate::test_support::a_context()
        .runner(runner.clone())
        .build();

    let ran = renewed(&ctx, &[], &["tv"], &runner).await;

    assert!(ran.is_empty());
}

#[tokio::test]
async fn an_image_its_reference_names_anew_creates_again_only_the_containers_running_another() {
    let first = digested("an_image_its_reference_n-first", FIRST).await;
    let runner = obeying();
    let running = [
        ("tv", of(&first, "tv"), &["lemonfiber_a"][..]),
        ("db", of(&first, "db"), &["lemonfiber_a"][..]),
        (
            "web",
            of(&first, "web"),
            &["lemonfiber_a", "lemonfiber_b"][..],
        ),
    ];
    let images = Pulled::identifying(&[("tv:1", "image-tv-pulled-again"), ("db:1", "image-db")]);
    let ctx = overlaid(
        "imaged",
        FIRST,
        &running,
        (&Networked::none(), &runner),
        (Vec::new(), images),
    );

    let ran = renewed(&ctx, &[], &[], &runner).await;

    assert_eq!(ran, [["rm", "tv"]]);
}

#[tokio::test]
async fn a_machine_with_nowhere_to_write_a_project_creates_nothing_again() {
    let runner = obeying();
    let ctx = crate::test_support::a_context()
        .over(crate::test_support::embedded())
        .runner(runner.clone())
        .build();

    let ran = renewed(&ctx, &[], &["tv"], &runner).await;

    assert!(ran.is_empty());
}

#[tokio::test]
async fn labels_that_cannot_be_written_are_said_and_the_start_goes_on() {
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let ctx = machine("unlabelled", FIRST, &[], (&Networked::none(), &obeying()))
        .with_narrator(heard.clone());
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    assert!(std::fs::create_dir_all(directory.join(crate::project::LABELS)).is_ok());

    let renewed = super::renewed(&ctx, &[], &[], |_| Vec::new()).await;

    assert!(renewed.is_ok());
    assert!(
        heard
            .said()
            .iter()
            .any(|said| said.starts_with("the labels of the project could not be written")),
        "{:?}",
        heard.said()
    );
}

#[tokio::test]
async fn a_service_naming_no_image_is_kept_while_its_entry_holds() {
    const BUILT: &str = "\
services:
  tool:
    build: .
    depends_on: db
  db:
networks:
  plain: {}
";
    let first = digested("a_service_naming_no_imag-first", BUILT).await;
    let runner = obeying();
    let running = [("tool", of(&first, "tool"), &[][..])];
    let images = Pulled::identifying(&[("tool", "image-tool")]);
    let ctx = overlaid(
        "built",
        BUILT,
        &running,
        (&Networked::none(), &runner),
        (Vec::new(), images),
    );

    let ran = renewed(&ctx, &["tool"], &[], &runner).await;

    assert!(of(&first, "db").is_some());
    assert!(ran.is_empty(), "{ran:?}");
}

#[tokio::test]
async fn a_secrets_file_named_alone_is_part_of_what_a_container_is_created_from() {
    let alone = FIRST.replace(
        "    image: db:1\n",
        "    image: db:1\n    env_file: db.env\n",
    );
    let ctx = machine("alone", &alone, &[], (&Networked::none(), &obeying()));
    let _ = super::renewed(&ctx, &[], &[], |_| Vec::new()).await;
    let before = digests(&ctx);
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    let _ = std::fs::write(directory.join("db.env"), "KEY=secret\n");

    let _ = super::renewed(&ctx, &[], &[], |_| Vec::new()).await;
    let after = digests(&ctx);

    assert_ne!(of(&after, "db"), of(&before, "db"));
    assert_eq!(of(&after, "web"), of(&before, "web"));
}

/// How a container stands on `network`: answering to `aliases`, holding `address`.
fn endpoint(network: &str, aliases: &[&str], address: Option<&str>) -> Endpoint {
    Endpoint {
        network: network.to_owned(),
        address: address.map(str::to_owned),
        aliases: aliases.iter().map(|alias| (*alias).to_owned()).collect(),
    }
}

#[tokio::test]
async fn a_joined_network_whose_names_or_address_changed_is_joined_again_and_no_other() {
    let document = FIRST.replace(
        "    networks: [a, b]\n",
        "    networks:\n      a:\n        aliases: [site]\n      b:\n        ipv4_address: 10.80.0.5\n",
    );
    let first = digested("a_joined_network_whose_n-first", &document).await;
    let runner = obeying();
    let running = [
        ("db", of(&first, "db"), &["lemonfiber_a"][..]),
        (
            "web",
            of(&first, "web"),
            &["lemonfiber_a", "lemonfiber_b"][..],
        ),
    ];
    let networks = Networked::none();
    networks.standing("id-db", endpoint("lemonfiber_a", &["db"], None));
    networks.standing("id-web", endpoint("lemonfiber_a", &["web", "www"], None));
    networks.standing(
        "id-web",
        endpoint("lemonfiber_b", &["web"], Some("10.80.0.4")),
    );
    let ctx = machine("rejoined", &document, &running, (&networks, &runner));

    let ran = renewed(&ctx, &[], &[], &runner).await;

    assert!(ran.is_empty(), "{ran:?}");
    assert_eq!(
        networks.joined(),
        [
            "-lemonfiber_a id-web",
            "+lemonfiber_a id-web web,site -",
            "-lemonfiber_b id-web",
            "+lemonfiber_b id-web web 10.80.0.5",
        ]
    );
}

#[tokio::test]
async fn a_container_whose_networks_cannot_be_read_is_created_again_where_the_start_reaches_it() {
    let first = digested("unread-networks-first", FIRST).await;
    let runner = obeying();
    let running = [(
        "web",
        of(&first, "web"),
        &["lemonfiber_a", "lemonfiber_b"][..],
    )];
    let ctx = machine(
        "unread",
        FIRST,
        &running,
        (&Networked::unlisting(), &runner),
    );

    let ran = renewed(&ctx, &[], &[], &runner).await;

    assert_eq!(ran, [["rm", "web"]]);
}

/// A running fence handed its networks is created again with what runs inside it where the
/// project puts it on another while something else starts, since its rules refuse a network
/// it only joins; one already on every network of its own is left alone, and so is one that
/// is not running.
#[tokio::test]
async fn a_fence_put_on_another_network_is_created_again_while_something_else_starts() {
    let document = format!(
        "{}  tv:\n    image: tv:1\n    networks: [b]\nnetworks:\n  a:\n    name: lemonfiber_a\n    \
         external: true\n  b:\n    name: lemonfiber_b\n    external: true\n",
        FENCED
            .split("networks:\n  a:\n    name")
            .next()
            .unwrap_or_default()
            .replace(
                "    networks: [a]\n",
                "    environment:\n      LEMONFIBER_FENCE_NETWORKS: 10.80.0.0/29=10.80.0.1\n    \
                 networks: [a, b]\n",
            )
    );
    let networks = Networked::holding(&[("lemonfiber", "a"), ("lemonfiber", "b")]);
    let again: [&[&str]; 2] = [&["lemonfiber_a"], &["lemonfiber_a", "lemonfiber_b"]];
    for (name, on, created) in [("short", again[0], true), ("whole", again[1], false)] {
        let running: [Running<'_>; 2] = [("fence", None, on), ("crawler", None, &[])];
        let runner = obeying();
        let ctx = machine(
            &format!("handed-{name}"),
            &document,
            &running,
            (&networks, &runner),
        );

        let ran = renewed(&ctx, &["tv"], &[], &runner).await;

        let aimed: Vec<bool> = ["rm", "up"]
            .iter()
            .map(|verb| {
                ran.iter().any(|argv| {
                    [verb, "fence", "crawler"]
                        .iter()
                        .all(|word| argv.iter().any(|said| said == word))
                })
            })
            .collect();
        assert_eq!(aimed, [created, created], "{name}: {ran:?}");
        assert_eq!(ran.len(), if created { 2 } else { 0 }, "{name}: {ran:?}");
        assert!(
            !networks
                .joined()
                .iter()
                .any(|one| one.starts_with("+lemonfiber_b")),
            "{name}: {:?}",
            networks.joined()
        );
    }
}

/// A start is refused, naming the fence and what runs inside it, where they could not be
/// created again.
#[tokio::test]
async fn a_fence_that_will_not_be_created_again_refuses_the_start_naming_it() {
    let document = FENCED.replace(
        "    networks: [a]\n",
        "    environment:\n      LEMONFIBER_FENCE_NETWORKS: 10.80.0.0/29=10.80.0.1\n    networks: [a]\n",
    );
    let networks = Networked::holding(&[("lemonfiber", "a")]);
    let running: [Running<'_>; 2] = [("fence", None, &["lemonfiber_a"]), ("crawler", None, &[])];
    let absent = Failure::NotFound {
        program: "docker".to_owned(),
    };
    let unrun = absent.to_string();
    for (name, answer, why) in [
        (
            "handed-refused",
            Ok(refused("the engine is busy")),
            "the engine is busy",
        ),
        ("handed-unrun", Err(absent), unrun.as_str()),
    ] {
        let runner = Arc::new(Recording::answering(answer));
        let ctx = machine(name, &document, &running, (&networks, &runner));

        let refusal = super::renewed(
            &ctx,
            &["elsewhere".to_owned()],
            &["fence".to_owned()],
            |gone| gone,
        )
        .await
        .err();

        assert!(
            refusal.is_some_and(|problem| problem.summary.contains("crawler, fence")
                && problem.detail.as_deref() == Some(why)),
            "{name}: the fence is named"
        );
    }
}

#[tokio::test]
async fn what_stops_with_a_service_is_every_running_one_inside_its_network_through_a_chain() {
    let runner = obeying();
    let running = [
        ("fence", None, &["lemonfiber_a"][..]),
        ("crawler", None, &[][..]),
        ("helper", None, &[][..]),
        ("tv", None, &["lemonfiber_a"][..]),
    ];
    let ctx = machine("insiders", FENCED, &running, (&Networked::none(), &runner));
    let stopping = |named: &'static str| {
        let ctx = &ctx;
        async move { super::running_with_insiders(ctx, &[named.to_owned()]).await }
    };

    assert_eq!(stopping("fence").await, ["crawler", "fence", "helper"]);
    assert_eq!(stopping("tv").await, ["tv"]);
    assert!(stopping("absent").await.is_empty());
}

/// Only a running container labelled with another digest than the project gives its service
/// is outdated: one that matches, one labelled with none and one that is stopped are not.
#[tokio::test]
async fn a_service_is_outdated_where_its_running_container_is_labelled_with_another_entry() {
    let digests = digested("outdated-digests", FIRST).await;
    let asked = |name: &'static str, entry: Option<String>, service: &'static str| async move {
        let running: [Running<'_>; 1] = [("web", entry.as_deref(), &[])];
        let ctx = machine(name, FIRST, &running, (&Networked::none(), &obeying()));
        super::outdated(&ctx, service).await
    };
    let own = of(&digests, "web").map(str::to_owned);

    assert!(own.is_some());
    assert!(asked("outdated-other", Some("another".to_owned()), "web").await);
    assert!(!asked("outdated-own", own, "web").await);
    assert!(!asked("outdated-unlabelled", None, "web").await);
    assert!(!asked("outdated-absent", Some("another".to_owned()), "db").await);
    assert!(!asked("outdated-undeclared", Some("another".to_owned()), "gone").await);
    let unwritten = crate::test_support::a_context().build();
    assert!(!super::outdated(&unwritten, "web").await);
}

#[tokio::test]
async fn a_service_named_brings_what_runs_inside_its_network_even_where_it_fell_over() {
    let runner = obeying();
    let running = [("crawler", None, &[][..]), ("helper", None, &[][..])];
    let ctx = machine("joined", FENCED, &running, (&Networked::none(), &runner));
    let named = ["fence".to_owned()];

    let all = super::with_running_insiders(&ctx, &named).await;

    assert_eq!(all, ["fence", "crawler", "helper"]);
}

#[tokio::test]
async fn a_service_holding_no_other_in_its_network_is_named_alone() {
    let runner = obeying();
    let running = [("fence", None, &[][..]), ("crawler", None, &[][..])];
    let ctx = machine("apart", FENCED, &running, (&Networked::none(), &runner));
    let named = ["helper".to_owned()];

    let all = super::with_running_insiders(&ctx, &named).await;

    assert_eq!(all, named);
}

/// The project with `client` inside the network of `guard`, which is on `a` and `b` and keeps
/// a firewall there where `granted` gives it the capability, beside `tv` on `b`.
fn guarded(granted: &str) -> String {
    format!(
        "\
services:
  guard:
    image: guard:1
{granted}    networks: [a, b]
  client:
    image: client:1
    network_mode: service:guard
    depends_on: [guard]
  tv:
    image: tv:1
    networks: [b]
networks:
  a:
    name: lemonfiber_a
    external: true
  b:
    name: lemonfiber_b
    external: true
"
    )
}

/// What a start of `start` ran in the project `document` whose guard is on the networks `on`
/// alone, during a start still installing where `installing`, and what it joined.
async fn walled(
    name: &str,
    document: &str,
    (on, start, installing): (&[&str], &str, bool),
) -> (Vec<Vec<String>>, Vec<String>) {
    let first = digested(&format!("walled-{name}-first"), document).await;
    let networks = Networked::holding(&[("lemonfiber", "a"), ("lemonfiber", "b")]);
    let running: [Running<'_>; 2] = [
        ("guard", of(&first, "guard"), on),
        ("client", of(&first, "client"), &[]),
    ];
    let runner = obeying();
    let mut ctx = machine(
        &format!("walled-{name}"),
        document,
        &running,
        (&networks, &runner),
    );
    if installing {
        ctx = ctx.expecting(vec![crate::test_support::an_installed("more", Vec::new())]);
    }
    let ran = renewed(&ctx, &[start], &[], &runner).await;
    (ran, networks.joined())
}

/// Whether `ran` takes the guard away with what runs inside it.
fn taken(ran: &[Vec<String>]) -> bool {
    ran.iter().any(|argv| {
        ["rm", "guard", "client"]
            .iter()
            .all(|word| argv.iter().any(|said| said == word))
    })
}

const GRANTED: &str = "    cap_add: [NET_ADMIN]\n";

/// A guard keeping a firewall for what runs inside it is created again with it where the
/// project puts it on another network, whether or not the start reaches it, and is never only
/// joined to one; one already on every network of its own is left.
#[tokio::test]
async fn a_guard_put_on_another_network_is_created_again_with_what_runs_inside_it() {
    let one: &[&str] = &["lemonfiber_a"];
    let both: &[&str] = &["lemonfiber_a", "lemonfiber_b"];
    for (name, on, start, created) in [
        ("beside", one, "tv", true),
        ("reached", one, "client", true),
        ("whole", both, "client", false),
    ] {
        let (ran, joined) = walled(name, &guarded(GRANTED), (on, start, false)).await;

        assert_eq!(taken(&ran), created, "{name}: {ran:?}");
        assert!(
            !joined.iter().any(|one| one.contains("id-guard")),
            "{name}: {joined:?}"
        );
    }
}

/// A host keeping no firewall joins a network where it runs, as any service does.
#[tokio::test]
async fn a_host_keeping_no_firewall_joins_another_network_where_it_runs() {
    let (ran, joined) = walled("plain", &guarded(""), (&["lemonfiber_a"], "client", false)).await;

    assert!(!taken(&ran), "{ran:?}");
    assert!(
        joined
            .iter()
            .any(|one| one.starts_with("+lemonfiber_b id-guard")),
        "{joined:?}"
    );
}

/// While a start installs one part after the other, a guard waits for the last of them, so its
/// tunnel is rebuilt once.
#[tokio::test]
async fn a_guard_is_left_as_it_is_while_a_start_still_installs() {
    let (ran, joined) = walled(
        "installing",
        &guarded(GRANTED),
        (&["lemonfiber_a"], "client", true),
    )
    .await;

    assert!(!taken(&ran), "{ran:?}");
    assert!(
        !joined.iter().any(|one| one.contains("id-guard")),
        "{joined:?}"
    );
}

/// The act of a start of `starting`, whose own service is `more`.
fn acting(starting: &[&str]) -> super::Act {
    super::Act {
        own: vec!["more".to_owned()],
        starting: starting.iter().map(|one| (*one).to_owned()).collect(),
        ..super::Act::default()
    }
}

/// Before it is agreed to, an act is told what the project it would write starts again: the
/// guard that joins a network and what runs inside it, and nothing where none does.
#[tokio::test]
async fn what_a_project_would_start_again_is_known_before_it_is_written() {
    let runner = obeying();
    let running: [Running<'_>; 2] = [("guard", None, &["lemonfiber_a"]), ("client", None, &[])];
    let networks = Networked::none();
    let ctx = machine("rebuilt", FIRST, &running, (&networks, &runner));
    let act = acting(&[]);

    assert_eq!(
        super::restarted_by(&ctx, &guarded(GRANTED), &act).await,
        ["client", "guard"]
    );
    for untouched in [guarded(""), FIRST.to_owned()] {
        assert!(super::restarted_by(&ctx, &untouched, &act).await.is_empty());
    }
}

/// What a start reaches and creates again is named, and so is a proxy brought up to date and
/// what runs inside a version that is replaced; the plugin's own services never are.
#[tokio::test]
async fn whatever_else_an_act_starts_again_is_named_and_never_its_own() {
    let runner = obeying();
    let running: [Running<'_>; 2] = [
        ("guard", Some("another"), &["lemonfiber_a", "lemonfiber_b"]),
        ("client", None, &[]),
    ];
    let networks = Networked::none();
    let ctx = machine("whatever", FIRST, &running, (&networks, &runner));
    let document = guarded(GRANTED);
    let named = |act: super::Act| {
        let (ctx, document) = (ctx.clone(), document.clone());
        async move { super::restarted_by(&ctx, &document, &act).await }
    };

    assert!(named(acting(&[])).await.is_empty(), "nothing reaches it");
    assert_eq!(named(acting(&["guard"])).await, ["client", "guard"]);
    let fronted = super::Act {
        proxy: Some("guard".to_owned()),
        ..acting(&[])
    };
    assert_eq!(named(fronted).await, ["client", "guard"]);
    let replaced = super::Act {
        stopping: vec!["guard".to_owned()],
        ..acting(&[])
    };
    assert_eq!(named(replaced).await, ["client"]);
}

/// What runs in the network of a service put on for the first time is named, and so is a guard
/// whose network is created again and a service moved onto its plugin.
#[tokio::test]
async fn what_a_new_host_a_new_network_or_a_move_starts_again_is_named() {
    let runner = obeying();
    let networks = Networked::none();
    let document = guarded(GRANTED);
    let both: &[&str] = &["lemonfiber_a", "lemonfiber_b"];

    let hostless: [Running<'_>; 1] = [("client", None, &[])];
    let ctx = machine("hostless", FIRST, &hostless, (&networks, &runner));
    let act = super::Act {
        own: vec!["guard".to_owned()],
        starting: vec!["guard".to_owned()],
        ..super::Act::default()
    };
    assert_eq!(super::restarted_by(&ctx, &document, &act).await, ["client"]);

    let up: [Running<'_>; 3] = [
        ("guard", None, both),
        ("client", None, &[]),
        ("tv", None, &["lemonfiber_b"]),
    ];
    let ctx = machine("recreated", FIRST, &up, (&networks, &runner));
    let recreating = super::Act {
        recreated: vec!["lemonfiber_b".to_owned()],
        ..acting(&[])
    };
    assert_eq!(
        super::restarted_by(&ctx, &document, &recreating).await,
        ["client", "guard"],
        "a service nothing reaches is only connected again"
    );
    let moving = super::Act {
        moving: vec!["tv".to_owned()],
        ..acting(&[])
    };
    assert_eq!(super::restarted_by(&ctx, &document, &moving).await, ["tv"]);
}
