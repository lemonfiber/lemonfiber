//! The dashboards generated from the stack, their files, the proof, and a dashboard drawn.

use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_ports::service::{Dashboard, Panel};

use super::super::reading::Kept;
use super::super::targets::Targets;
use super::super::{dashboards, drawing, proving, store, woken, MetricsAction};
use super::{answered, exporting, shown, target, RADARR, SONARR};
use crate::app::Outcome;
use crate::automations::kept::Came;
use crate::error::codes::metrics::{NO_SUCH_DASHBOARD, NO_SUCH_RANGE};
use crate::model::{MetricsTarget, ProofState, TargetState};

fn scraped(services: &[&str]) -> Targets {
    Targets {
        scraped: services
            .iter()
            .map(|service| target(service, service))
            .collect(),
        unmonitored: Vec::new(),
    }
}

fn counted(service: &str, series: &str) -> BTreeMap<String, BTreeSet<String>> {
    BTreeMap::from([(service.to_owned(), BTreeSet::from([series.to_owned()]))])
}

fn queries(dashboard: &Dashboard) -> Vec<&str> {
    dashboard
        .panels
        .iter()
        .map(|panel| panel.query.as_str())
        .collect()
}

#[test]
fn the_stack_dashboard_comes_first_and_each_target_has_one_drawing_a_counter_as_its_rate() {
    assert!(dashboards::generated(&Targets::default(), &BTreeMap::new()).is_empty());

    let generated = dashboards::generated(
        &scraped(&[SONARR, dashboards::STACK]),
        &counted(SONARR, "sonarr_queue_total"),
    );
    let names: Vec<&str> = generated.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, vec![dashboards::STACK, SONARR]);
    let [stack, sonarr] = generated.as_slice() else {
        unreachable!("{names:?}")
    };
    assert_eq!(queries(stack), vec!["up", "scrape_duration_seconds"]);
    assert_eq!(queries(sonarr), vec!["rate(sonarr_queue_total[5m])"]);
    assert_eq!(
        sonarr.panels.first().map(|panel| panel.title.as_str()),
        Some("sonarr_queue_total")
    );

    let uncounted = dashboards::generated(&scraped(&[SONARR]), &BTreeMap::new());
    assert_eq!(
        uncounted.get(1).map(queries),
        Some(vec!["sonarr_queue_total"])
    );
}

#[test]
fn a_dashboard_is_named_and_titled_as_its_target_is_drawn_and_counted_as_it_is_scraped() {
    let mut targets = scraped(&[SONARR]);
    for target in &mut targets.scraped {
        "sonarr".clone_into(&mut target.drawn_as);
    }
    let generated = dashboards::generated(&targets, &counted(SONARR, "sonarr_queue_total"));
    let sonarr = generated.get(1).unwrap_or_else(|| unreachable!());
    assert_eq!(
        (sonarr.name.as_str(), sonarr.title.as_str()),
        ("sonarr", "sonarr")
    );
    assert_eq!(queries(sonarr), vec!["rate(sonarr_queue_total[5m])"]);
}

#[test]
fn a_dashboard_changed_by_hand_is_kept_and_reported_until_it_is_written_whole_again() {
    let kept = Scratch::new("metrics-dashboards-drift");
    let directory = kept.join("dashboards");
    let store = kept.join("store");
    let _ = std::fs::create_dir_all(&store);
    let generated = dashboards::generated(&scraped(&[SONARR, RADARR]), &BTreeMap::new());
    assert!(dashboards::write(&directory, &store, &generated, false).is_ok());
    assert!(dashboards::standing(&directory, &store, &generated)
        .drifted
        .is_empty());

    let notes = directory.join("notes.txt");
    let _ = std::fs::write(&notes, "the operator's own\n");
    let edited = directory.join(format!("{SONARR}.json"));
    let _ = std::fs::write(&edited, "{\"edited\":true}\n");
    let gone = directory.join(format!("{RADARR}.json"));
    let fewer = dashboards::generated(&scraped(&[SONARR]), &BTreeMap::new());
    assert!(dashboards::write(&directory, &store, &fewer, false).is_ok());
    assert_eq!(
        std::fs::read_to_string(&edited).unwrap_or_default(),
        "{\"edited\":true}\n"
    );
    assert!(!gone.exists());
    assert!(notes.exists());
    assert_eq!(
        dashboards::standing(&directory, &store, &fewer).drifted,
        vec![SONARR.to_owned()]
    );

    assert!(dashboards::write(&directory, &store, &fewer, true).is_ok());
    assert_ne!(
        std::fs::read_to_string(&edited).unwrap_or_default(),
        "{\"edited\":true}\n"
    );
    assert!(dashboards::standing(&directory, &store, &fewer)
        .drifted
        .is_empty());

    let unwritable = kept.join("a-file");
    let _ = std::fs::write(&unwritable, "not a directory\n");
    assert!(dashboards::write(&unwritable, &store, &fewer, true).is_err());
}

#[test]
fn the_renderer_has_drifted_where_it_holds_one_changed_one_extra_or_lacks_one() {
    let generated = dashboards::generated(&scraped(&[SONARR]), &BTreeMap::new());
    assert!(proving::drifted(&generated, &generated).is_empty());
    let mut changed = generated.clone();
    if let Some(sonarr) = changed.get_mut(1) {
        sonarr.panels.push(Panel {
            title: "theirs".to_owned(),
            query: "theirs".to_owned(),
        });
    }
    changed.push(Dashboard {
        name: "extra".to_owned(),
        title: "extra".to_owned(),
        panels: Vec::new(),
    });
    changed.remove(0);
    assert_eq!(
        proving::drifted(&changed, &generated),
        vec![
            "extra".to_owned(),
            SONARR.to_owned(),
            dashboards::STACK.to_owned()
        ]
    );
}

#[test]
fn the_proof_works_only_where_every_target_answers_whole_every_panel_draws_and_the_renderer_holds_them(
) {
    let up = MetricsTarget {
        service: SONARR.to_owned(),
        state: TargetState::Up,
        last_scrape: None,
        why: None,
        missing: Vec::new(),
        dropped: 0,
    };
    let none = BTreeMap::new();
    assert_eq!(
        proving::came_to(
            std::slice::from_ref(&up),
            &none,
            &proving::Rendered::Unsettled
        ),
        Came::Working
    );
    let down = MetricsTarget {
        state: TargetState::Down,
        missing: vec!["sonarr_gone".to_owned()],
        ..up.clone()
    };
    let empty = BTreeMap::from([(SONARR.to_owned(), vec!["sonarr_gone".to_owned()])]);
    assert_eq!(
        proving::came_to(
            &[down],
            &empty,
            &proving::Rendered::Held(vec![dashboards::STACK.to_owned()])
        ),
        Came::Unproven {
            why: format!(
                "{SONARR} did not answer its last scrape; {SONARR} emits no sonarr_gone; \
                 the sonarr_gone panel of the {SONARR} dashboard draws nothing; \
                 the renderer's stack dashboard is not the one generated"
            )
        }
    );
    assert_eq!(
        proving::came_to(
            &[up],
            &none,
            &proving::Rendered::Unasked("it refused".to_owned())
        ),
        Came::Unproven {
            why: "the renderer could not be asked: it refused".to_owned()
        }
    );
}

#[tokio::test]
async fn a_wake_keeps_the_counters_writes_the_dashboards_and_the_read_names_what_draws_nothing() {
    let (_project, ctx) = exporting("metrics-dashboards-wake");
    let kept = store::at(&ctx).unwrap_or_else(|| unreachable!());
    let mut open = store::Open::default();
    woken(&ctx, Some(&kept), &mut open).await;
    assert_eq!(
        store::counters(&kept),
        counted(SONARR, "sonarr_queue_total")
    );

    let report = shown(&ctx, MetricsAction::Show)
        .await
        .unwrap_or_else(|| unreachable!());
    let names: Vec<&str> = report
        .dashboards
        .iter()
        .map(|one| one.name.as_str())
        .collect();
    assert_eq!(names, vec![dashboards::STACK, RADARR, SONARR]);
    assert!(report.dashboards.iter().all(|one| !one.drifted));
    let Some(sonarr) = report.dashboards.iter().find(|one| one.name == SONARR) else {
        unreachable!("{names:?}")
    };
    assert_eq!(
        sonarr.empty,
        vec!["sonarr_queue_total".to_owned(), "sonarr_gone".to_owned()]
    );
    assert_eq!(report.renderer, None);
    assert_eq!(report.proof.state, ProofState::Unproven);
    assert_eq!(report.proof.checked, None);

    let proved = shown(&ctx, MetricsAction::Prove)
        .await
        .unwrap_or_else(|| unreachable!());
    assert_eq!(proved.proof.state, ProofState::Unproven);
    assert!(proved.proof.checked.is_some());
    assert!(proved
        .proof
        .why
        .as_deref()
        .is_some_and(|why| why.contains(&format!("{RADARR} did not answer its last scrape"))));
}

#[tokio::test]
async fn regenerating_puts_back_a_dashboard_changed_by_hand() {
    let (project, ctx) = exporting("metrics-dashboards-regenerate");
    let kept = store::at(&ctx).unwrap_or_else(|| unreachable!());
    let mut open = store::Open::default();
    woken(&ctx, Some(&kept), &mut open).await;
    let directory = crate::app::targets::layout(&ctx).map_or_else(
        || project.join("nowhere"),
        |paths| paths.metrics_dashboards(),
    );
    let _ = std::fs::write(directory.join(format!("{SONARR}.json")), "{}\n");
    let drifted = shown(&ctx, MetricsAction::Show)
        .await
        .unwrap_or_else(|| unreachable!());
    assert_eq!(
        drifted
            .dashboards
            .iter()
            .map(|one| (one.name.as_str(), one.drifted))
            .collect::<Vec<_>>(),
        vec![(dashboards::STACK, false), (RADARR, false), (SONARR, true)]
    );

    let regenerated = shown(&ctx, MetricsAction::Regenerate)
        .await
        .unwrap_or_else(|| unreachable!());
    assert!(regenerated.dashboards.iter().all(|one| !one.drifted));
    assert!(regenerated.proof.checked.is_some());
}

#[tokio::test]
async fn a_dashboard_is_drawn_by_its_name_over_a_range_within_the_days_kept() {
    let (_project, ctx) = exporting("metrics-dashboards-drawn");
    let kept = store::at(&ctx).unwrap_or_else(|| unreachable!());
    let mut open = store::Open::default();
    woken(&ctx, Some(&kept), &mut open).await;

    let Ok(Outcome::MetricsDashboard(drawn)) = answered(
        &ctx,
        MetricsAction::Dashboard {
            name: dashboards::STACK.to_owned(),
            range: None,
        },
    )
    .await
    else {
        unreachable!()
    };
    assert_eq!(drawn.range, 86_400);
    assert_eq!(drawn.step, 174);
    let Some(up) = drawn.panels.first() else {
        unreachable!("{drawn:?}")
    };
    assert_eq!(up.query, "up");
    assert_eq!(up.why, None);
    let values: BTreeMap<&str, f64> = up
        .series
        .iter()
        .filter_map(|series| {
            Some((
                series.labels.get("job")?.as_str(),
                series.points.last()?.value,
            ))
        })
        .collect();
    assert_eq!(values, BTreeMap::from([(SONARR, 1.0), (RADARR, 0.0)]));
    assert!(up.series.iter().all(|series| series.points.len() <= 500));

    for (name, range, code) in [
        ("nothing", None, NO_SUCH_DASHBOARD),
        (dashboards::STACK, Some("299"), NO_SUCH_RANGE),
        (dashboards::STACK, Some("2592001"), NO_SUCH_RANGE),
        (dashboards::STACK, Some("a day"), NO_SUCH_RANGE),
    ] {
        let refused = answered(
            &ctx,
            MetricsAction::Dashboard {
                name: name.to_owned(),
                range: range.map(str::to_owned),
            },
        )
        .await;
        assert!(matches!(refused, Err(problem) if problem.code == code));
    }
    let widest = answered(
        &ctx,
        MetricsAction::Dashboard {
            name: dashboards::STACK.to_owned(),
            range: Some("2592000".to_owned()),
        },
    )
    .await;
    assert!(matches!(widest, Ok(Outcome::MetricsDashboard(drawn)) if drawn.step == 5_195));
}

#[test]
fn a_panel_whose_query_is_refused_draws_nothing_and_says_why() {
    let read = Kept { store: None };
    let panel = Panel {
        title: "broken".to_owned(),
        query: "up[".to_owned(),
    };

    let drawn = drawing::panel_drawn(&read, &panel, 0, 600, 60);

    assert!(drawn.series.is_empty());
    assert!(drawn.why.is_some_and(|why| !why.is_empty()));
    let held = drawing::panel_drawn(
        &read,
        &Panel {
            title: "up".to_owned(),
            query: "up".to_owned(),
        },
        0,
        600,
        60,
    );
    assert_eq!((held.series.len(), held.why), (0, None));
}

#[tokio::test]
async fn a_panel_drawing_a_number_a_string_or_a_range_draws_where_the_store_holds_it() {
    let (_project, ctx) = exporting("metrics-dashboards-constant");
    let kept = store::at(&ctx).unwrap_or_else(|| unreachable!());
    let mut open = store::Open::default();
    woken(&ctx, Some(&kept), &mut open).await;
    let panel = |query: &str| Panel {
        title: query.to_owned(),
        query: query.to_owned(),
    };
    let constant = Dashboard {
        name: "constant".to_owned(),
        title: "Constant".to_owned(),
        panels: vec![
            panel("1"),
            panel("\"said\""),
            panel("sonarr_queue_total[5m]"),
            panel("sonarr_gone[5m]"),
        ],
    };

    let empty = proving::empty_panels(
        &Kept { store: Some(kept) },
        &[constant],
        super::super::milliseconds(ctx.seams.clock.now()),
    );

    assert_eq!(
        empty,
        BTreeMap::from([("constant".to_owned(), vec!["sonarr_gone[5m]".to_owned()])])
    );
}
