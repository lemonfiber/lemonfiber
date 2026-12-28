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

    assert_eq!(stopping("fence").await, ["crawler", "fence", "helper"]);
    assert_eq!(stopping("tv").await, ["tv"]);
    assert!(stopping("absent").await.is_empty());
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

/// Where a registry keeps back the image a guard is created again on, that is tried again as
/// a start's own fetch is, and refused in the end for the rate limit.
#[tokio::test(start_paused = true)]
async fn a_guard_whose_image_a_registry_keeps_back_is_refused_for_the_rate_limit() {
    let limited = "error from registry: retry-after: 29.087µs, allowed: 44000/minute";
    let runner = Keyed::answering(vec![("up", Ok(refused(limited)))], Ok(spoke("")));
    let running: [Running<'_>; 2] = [("guard", None, &["lemonfiber_a"]), ("client", None, &[])];
    let networks = Networked::none();
    let document = guarded(GRANTED);
    let mut ctx = machine("kept-back", &document, &running, (&networks, &obeying()));
    ctx.seams.runner = runner.clone();

    let came_to = super::super::renewed(&ctx, &["tv".to_owned()], &[], |_| Vec::new()).await;

    assert_eq!(
        came_to.map_err(|problem| (problem.code, problem.detail)),
        Err((
            crate::error::codes::life::PULL_THROTTLED,
            Some(limited.to_owned())
        ))
    );
    let ups = runner
        .seen()
        .iter()
        .filter(|argv| argv.iter().any(|word| word == "up"))
        .count();
    assert_eq!(ups, 4, "{:?}", runner.seen());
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
        assert!(super::super::restarted_by(&ctx, &untouched, &act)
            .await
            .is_empty());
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
