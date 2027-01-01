//! What runs inside another's network, and a guard put on another one.

use super::*;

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
        async move { super::super::running_with_insiders(ctx, &[named.to_owned()]).await }
    };

    let every = ["crawler", "fence", "helper"].map(str::to_owned).to_vec();
    assert_eq!(stopping("fence").await, Ok(every));
    assert_eq!(stopping("tv").await, Ok(vec!["tv".to_owned()]));
    assert_eq!(stopping("absent").await, Ok(Vec::new()));
}

#[tokio::test]
async fn a_service_named_brings_what_runs_inside_its_network_even_where_it_fell_over() {
    let runner = obeying();
    let running = [("crawler", None, &[][..]), ("helper", None, &[][..])];
    let ctx = machine("joined", FENCED, &running, (&Networked::none(), &runner));
    let named = ["fence".to_owned()];

    let all = super::super::with_running_insiders(&ctx, &named).await;

    assert_eq!(all, ["fence", "crawler", "helper"]);
}

#[tokio::test]
async fn a_service_holding_no_other_in_its_network_is_named_alone() {
    let runner = obeying();
    let running = [("fence", None, &[][..]), ("crawler", None, &[][..])];
    let ctx = machine("apart", FENCED, &running, (&Networked::none(), &runner));
    let named = ["helper".to_owned()];

    let all = super::super::with_running_insiders(&ctx, &named).await;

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

/// A machine whose guard is on one of its two networks, holding the images `here` names, whose
/// program running the project answers a fetch as `fetching` does and anything else as done.
fn owing_a_guard(
    name: &str,
    here: &[(&str, &str)],
    fetching: Result<lemonfiber_ports::process::Output, Failure>,
) -> (Ctx, Arc<Keyed>) {
    let runner = Keyed::answering(vec![("pull", fetching)], Ok(spoke("")));
    let running: [Running<'_>; 2] = [("guard", None, &["lemonfiber_a"]), ("client", None, &[])];
    let networks = Networked::none();
    let document = guarded(GRANTED);
    let mut ctx = machine(name, &document, &running, (&networks, &obeying()));
    ctx.seams.runner = runner.clone();
    ctx.seams.images = Pulled::identifying(here);
    (ctx, runner)
}

/// What bringing the containers of `ctx` up to date for a start of `tv` is refused with.
async fn refusal_of(ctx: &Ctx) -> Option<Box<crate::error::Problem>> {
    super::super::renewed(ctx, &["tv".to_owned()], &[], |_| Vec::new())
        .await
        .err()
}

/// How many of `ran` carry `word`.
fn carrying(ran: &[Vec<String>], word: &str) -> usize {
    ran.iter()
        .filter(|argv| argv.iter().any(|said| said == word))
        .count()
}

/// Where a registry keeps back the image a guard is created again on, the fetch is tried again
/// and refused for the rate limit, and the guard and what runs inside it stay as they are.
#[tokio::test(start_paused = true)]
async fn a_guard_whose_image_a_registry_keeps_back_is_left_running() {
    let limited = "error from registry: retry-after: 29.087µs, allowed: 44000/minute";
    let here = [("client:1", "image-client"), ("tv:1", "image-tv")];
    let (ctx, runner) = owing_a_guard("kept-back", &here, Ok(refused(limited)));

    let problem = refusal_of(&ctx).await;

    let ran = runner.seen();
    assert_eq!(carrying(&ran, "pull"), 4, "{ran:?}");
    assert_eq!(ran.len(), 4, "nothing but the fetches ran: {ran:?}");
    assert!(
        problem.as_ref().is_some_and(|problem| {
            problem.code == crate::error::codes::life::PULL_THROTTLED
                && problem.detail.as_deref() == Some(limited)
                && problem.meaning.contains(
                    "client, guard are as they were, and each that was running still runs.",
                )
        }),
        "{problem:?}"
    );
}

/// Where fetching the image a guard is created again on fails for another reason, or is
/// switched off, nothing is taken away either, and the refusal says which it was.
#[tokio::test]
async fn a_guard_whose_image_cannot_be_fetched_is_left_running() {
    let here = [("client:1", "image-client"), ("tv:1", "image-tv")];
    let (ctx, runner) = owing_a_guard("unknown", &here, Ok(refused("manifest unknown")));

    let unknown = refusal_of(&ctx).await;

    assert_eq!(runner.seen().len(), 1, "{:?}", runner.seen());
    assert!(
        unknown.as_ref().is_some_and(|problem| {
            problem.code == crate::error::codes::stack::CONTAINER_NOT_RENEWED
                && problem
                    .summary
                    .starts_with("The images of guard could not be fetched")
                && problem.detail.as_deref() == Some("manifest unknown")
        }),
        "{unknown:?}"
    );

    let missing = Failure::NotFound {
        program: "docker".to_owned(),
    };
    let (ctx, _) = owing_a_guard("no-program", &here, Err(missing));

    let unrun = refusal_of(&ctx).await;

    assert_eq!(
        unrun.and_then(|problem| problem.detail).as_deref(),
        Some("docker was not found")
    );

    let (mut ctx, runner) = owing_a_guard("switched-off", &here, Ok(spoke("")));
    ctx.settings.reaching = crate::config::Reaching::without(crate::config::REACH_REGISTRY_KEY);

    let off = refusal_of(&ctx).await;

    assert!(runner.seen().is_empty(), "{:?}", runner.seen());
    assert_eq!(
        off.map(|problem| problem.code),
        Some(crate::app::REGISTRY_REFUSED)
    );
}

/// With every image on this machine no registry is asked, and one fetched is fetched before
/// the guard is taken away.
#[tokio::test]
async fn a_guards_image_is_fetched_first_and_only_where_it_is_not_here() {
    let all = [
        ("guard:1", "image-guard"),
        ("client:1", "image-client"),
        ("tv:1", "image-tv"),
    ];
    for (name, here, fetches) in [("all-here", &all[..], 0), ("guard-away", &all[1..], 1)] {
        let (ctx, runner) = owing_a_guard(name, here, Ok(spoke("")));

        let problem = refusal_of(&ctx).await;

        let ran = runner.seen();
        assert!(problem.is_none(), "{name}: {problem:?}");
        assert_eq!(carrying(&ran, "pull"), fetches, "{name}: {ran:?}");
        assert!(
            ran.get(fetches)
                .is_some_and(|argv| taken(std::slice::from_ref(argv))),
            "{name}: {ran:?}"
        );
    }
}

/// A container the start itself creates again is left as it is too where its new image, or that
/// of another service of the start, cannot be fetched.
#[tokio::test]
async fn a_container_the_start_reaches_is_left_running_where_an_image_cannot_be_fetched() {
    let runner = Keyed::answering(
        vec![("pull", Ok(refused("manifest unknown")))],
        Ok(spoke("")),
    );
    for (name, here) in [
        ("own", vec![("web:1", "image-web")]),
        ("beside", vec![("tv:1", "image-tv")]),
    ] {
        let running: [Running<'_>; 1] = [("tv", Some("another"), &["lemonfiber_a"])];
        let networks = Networked::none();
        let mut ctx = machine(name, FIRST, &running, (&networks, &obeying()));
        ctx.seams.runner = runner.clone();
        ctx.seams.images = Pulled::identifying(&here);

        let scope = ["tv".to_owned(), "web".to_owned()];
        let came_to = super::super::renewed(&ctx, &scope, &[], |gone| {
            std::iter::once("rm".to_owned()).chain(gone).collect()
        })
        .await;

        assert!(came_to.is_err(), "{name}");
        assert_eq!(carrying(&runner.seen(), "rm"), 0, "{name}");
    }
}

/// The act of a start of `starting`, whose own service is `more`.
fn acting(starting: &[&str]) -> super::super::Act {
    super::super::Act {
        own: vec!["more".to_owned()],
        starting: starting.iter().map(|one| (*one).to_owned()).collect(),
        ..super::super::Act::default()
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
        super::super::restarted_by(&ctx, &guarded(GRANTED), &act).await,
        ["client", "guard"]
    );
    for untouched in [guarded(""), FIRST.to_owned()] {
        assert!(
            super::super::restarted_by(&ctx, &untouched, &act)
                .await
                .is_empty()
        );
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
    let named = |act: super::super::Act| {
        let (ctx, document) = (ctx.clone(), document.clone());
        async move { super::super::restarted_by(&ctx, &document, &act).await }
    };

    assert!(named(acting(&[])).await.is_empty(), "nothing reaches it");
    assert_eq!(named(acting(&["guard"])).await, ["client", "guard"]);
    let fronted = super::super::Act {
        proxy: Some("guard".to_owned()),
        ..acting(&[])
    };
    assert_eq!(named(fronted).await, ["client", "guard"]);
    let replaced = super::super::Act {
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
    let act = super::super::Act {
        own: vec!["guard".to_owned()],
        starting: vec!["guard".to_owned()],
        ..super::super::Act::default()
    };
    assert_eq!(
        super::super::restarted_by(&ctx, &document, &act).await,
        ["client"]
    );

    let up: [Running<'_>; 3] = [
        ("guard", None, both),
        ("client", None, &[]),
        ("tv", None, &["lemonfiber_b"]),
    ];
    let ctx = machine("recreated", FIRST, &up, (&networks, &runner));
    let recreating = super::super::Act {
        recreated: vec!["lemonfiber_b".to_owned()],
        ..acting(&[])
    };
    assert_eq!(
        super::super::restarted_by(&ctx, &document, &recreating).await,
        ["client", "guard"],
        "a service nothing reaches is only connected again"
    );
    let moving = super::super::Act {
        moving: vec!["tv".to_owned()],
        ..acting(&[])
    };
    assert_eq!(
        super::super::restarted_by(&ctx, &document, &moving).await,
        ["tv"]
    );
}

/// Where lemonfiber keeps no project, nothing an act starts again is known.
#[tokio::test]
async fn with_no_project_kept_nothing_is_named_as_started_again() {
    let ctx = crate::test_support::a_context()
        .over(crate::test_support::embedded())
        .build();

    let again = super::super::restarted_by(&ctx, &guarded(GRANTED), &acting(&["guard"])).await;

    assert!(again.is_empty(), "{again:?}");
}

/// A service a start reaches whose entry is unchanged is named where its reference now names
/// another image than its container runs, and not where it names the same.
#[tokio::test]
async fn a_service_whose_reference_names_another_image_is_named_as_started_again() {
    let entries = digested("moved-image-entries", FIRST).await;
    let running: [Running<'_>; 1] = [("db", of(&entries, "db"), &["lemonfiber_a"])];
    for (name, image, named) in [
        ("moved-image", "image-db-pulled-again", vec!["db"]),
        ("same-image", "image-db", Vec::new()),
    ] {
        let networks = Networked::none();
        let ctx = overlaid(
            name,
            FIRST,
            &running,
            (&networks, &obeying()),
            (Vec::new(), Pulled::identifying(&[("db:1", image)])),
        );

        let again = super::super::restarted_by(&ctx, FIRST, &acting(&["db"])).await;

        assert_eq!(again, named, "{name}");
    }
}

/// Two services each written inside the other's network hold none, so neither is placed.
#[tokio::test]
async fn services_written_inside_each_other_are_placed_in_no_network() {
    let circling = "\
services:
  one:
    image: one:1
    network_mode: service:other
  other:
    image: other:1
    network_mode: service:one
";
    let networks = Networked::none();
    let ctx = machine("circling", circling, &[], (&networks, &obeying()));

    assert!(super::super::placed_inside(&ctx).is_empty());
}
