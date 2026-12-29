//! What is running, as a status reports it.

use super::*;

#[tokio::test]
async fn a_non_status_outcome_has_no_services_to_report() {
    let ctx = ctx(Ok(spoke("v2.32.1")));
    assert_eq!(stated(dispatch(Command::Version, &ctx).await), None);
}

#[tokio::test]
async fn asking_what_is_running_names_every_service_a_form_declares() {
    let engine = Reporting::holding(&["jellyfin"], Lifecycle::Running, Health::Healthy);
    let ctx = watching(engine);
    let command = Command::Status {
        forms: vec!["library".to_owned()],
    };

    let seen = stated(dispatch(command, &ctx).await).unwrap_or_default();
    assert_eq!(seen.len(), LIBRARY.len());
    assert!(
        seen.iter()
            .any(|(id, state)| id == "jellyfin" && *state == ServiceState::Healthy),
        "{seen:?}"
    );
    assert!(
        seen.iter()
            .any(|(id, state)| id == "seerr" && *state == ServiceState::Absent),
        "a service that was never started is absent, not missing: {seen:?}"
    );
}

#[tokio::test]
async fn asking_what_is_running_without_naming_a_form_covers_the_whole_stack() {
    let ctx = watching(Reporting::holding(&[], Lifecycle::Running, Health::None));
    let seen = stated(dispatch(Command::Status { forms: Vec::new() }, &ctx).await);

    assert_eq!(
        seen.map(|services| services.len() > LIBRARY.len()),
        Some(true),
        "what is running is a question about the machine, not about a form"
    );
}

#[tokio::test]
async fn asking_what_is_running_reports_an_engine_it_cannot_see() {
    let ctx = watching(Reporting::absent());
    let refusal = dispatch(Command::Status { forms: Vec::new() }, &ctx)
        .await
        .err()
        .map(|problem| problem.code);
    assert_eq!(
        refusal,
        Some(crate::error::codes::docker::ENGINE_UNREACHABLE),
        "an unreachable engine is not a stack with nothing in it"
    );
}

#[tokio::test]
async fn asking_about_a_form_this_stack_does_not_have_is_refused() {
    let ctx = watching(Reporting::default());
    let command = Command::Status {
        forms: vec!["telly".to_owned()],
    };
    assert_eq!(
        dispatch(command, &ctx).await.err().map(|p| p.code),
        Some(crate::error::codes::form::NO_SUCH_FORM)
    );
}

#[tokio::test]
async fn asking_what_is_running_from_a_stack_that_cannot_be_read_is_refused() {
    let nowhere = Source::External(std::path::Path::new("/lemonfiber/no/such/stack"));
    let ctx = a_context()
        .engine(Arc::new(Reporting::default()))
        .over(nowhere)
        .build();
    assert_eq!(
        dispatch(Command::Status { forms: Vec::new() }, &ctx)
            .await
            .err()
            .map(|problem| problem.code),
        Some(crate::error::codes::stack::STACK_UNREADABLE),
        "an operator's own --stack-dir mistake reaches them here too"
    );
}

#[tokio::test]
async fn a_status_serialises_under_its_own_kind() {
    let engine = Reporting::holding(&["jellyfin"], Lifecycle::Running, Health::Healthy);
    let ctx = watching(engine);
    let command = Command::Status {
        forms: vec!["library".to_owned()],
    };

    let rendered = dispatch(command, &ctx)
        .await
        .ok()
        .map(Outcome::envelope)
        .and_then(|envelope| envelope.to_json().map(|json| (envelope.kind, json)));

    assert_eq!(
        rendered.map(|(kind, json)| (
            kind,
            json.starts_with(r#"{"api_version":1,"kind":"status","data":{"forms":["library"]"#),
            json.contains(r#""state":"healthy""#)
        )),
        Some((crate::model::kind::STATUS, true, true))
    );
}

#[tokio::test]
async fn a_stack_running_the_form_it_was_asked_for_is_active_however_little_of_it_that_is() {
    let engine = Reporting::holding(&LIBRARY, Lifecycle::Running, Health::Healthy);
    let ctx = watching(engine).with_http(let_in(Answer::reply(200, "")));
    let answered = dispatch(Command::Status { forms: Vec::new() }, &ctx).await;
    let Ok(Outcome::Status(report)) = answered else {
        unreachable!("a status answers with a status");
    };
    assert_eq!(report.active_forms, vec!["library".to_owned()]);
    assert_eq!(
        report.condition,
        crate::docker::Condition::Active,
        "the services no form asked for are not a shortfall"
    );
}

#[tokio::test]
async fn a_service_a_form_filtered_out_is_listed_as_filtered_and_not_as_absent() {
    let settings = Settings {
        protocols: crate::config::Protocols {
            usenet: true,
            torrent: false,
        },
        ..Settings::default()
    };
    let ctx = a_context()
        .engine(Arc::new(Reporting::holding(
            &["sabnzbd"],
            Lifecycle::Running,
            Health::Healthy,
        )))
        .settings(settings)
        .build();
    let answered = dispatch(Command::Status { forms: Vec::new() }, &ctx).await;
    let Ok(Outcome::Status(report)) = answered else {
        unreachable!("a status answers with a status");
    };
    let filtered: Vec<&str> = report.filtered.iter().map(|out| out.id.as_str()).collect();
    let listed: Vec<&str> = report
        .services
        .iter()
        .map(|service| service.id.as_str())
        .collect();
    assert_eq!(report.active_forms, vec!["dl".to_owned()]);
    assert_eq!(filtered, vec!["gluetun", "qbittorrent"]);
    assert!(
        !listed.contains(&"gluetun") && !listed.contains(&"qbittorrent"),
        "{listed:?}"
    );
    assert!(listed.contains(&"sabnzbd"), "{listed:?}");
    assert_eq!(report.condition, crate::docker::Condition::Active);
}

/// The media server moved into its plugin sits in the stack profile its bundle entry names:
/// its adapter is a service of the form bringing that profile, and not a
/// container the stack never declared.
#[tokio::test]
async fn a_moved_media_servers_adapter_is_a_service_of_its_form_and_not_a_stranger() {
    let engine = Reporting::holding(&LIBRARY, Lifecycle::Running, Health::Healthy)
        .alongside(media::running());
    let mut ctx = watching(engine);
    let env = crate::test_support::env_without_password("status-moved");
    ctx.settings.env_file = Some(env.to_path_buf());
    media::moved_in(&ctx);

    let answered = dispatch(
        Command::Status {
            forms: vec!["library".to_owned()],
        },
        &ctx,
    )
    .await;
    let Ok(Outcome::Status(report)) = answered else {
        unreachable!("a status answers with a status");
    };

    let adapter = report
        .services
        .iter()
        .find(|service| service.id == media::ADAPTER);
    assert!(
        adapter.is_some_and(|service| service.state == ServiceState::Healthy
            && service.forms.contains(&"library".to_owned())),
        "{:?}",
        report.services
    );
    assert!(report.undeclared.iter().all(|one| one.id != media::ADAPTER));
}

#[tokio::test]
async fn a_container_nothing_declares_is_named_a_stranger() {
    let engine = Reporting::holding(&LIBRARY, Lifecycle::Running, Health::Healthy).alongside(
        Reporting::holding(&["whoever"], Lifecycle::Running, Health::Healthy),
    );
    let ctx = watching(engine);

    let answered = dispatch(
        Command::Status {
            forms: vec!["library".to_owned()],
        },
        &ctx,
    )
    .await;
    let Ok(Outcome::Status(report)) = answered else {
        unreachable!("a status answers with a status");
    };

    assert!(
        report.undeclared.iter().any(|one| one.id == "whoever"),
        "{:?}",
        report.undeclared
    );
}

/// The guard coming to `answer` where the household asks, and nothing else answering.
fn let_in(answer: Answer) -> std::sync::Arc<Fake> {
    Fake::by_path(vec![("127.0.0.1:8096", answer)])
}

/// What `status` reads of the stack whose guard and media server both run, where the
/// household's asking comes to what `http` answers: how the guard stands, and the stack.
async fn entered(
    http: std::sync::Arc<Fake>,
) -> (Option<ServiceState>, Option<crate::docker::Condition>) {
    let up = Reporting::holding(&["door", "jellyfin"], Lifecycle::Running, Health::Healthy);
    let ctx = watching(up).with_http(http);
    let report = dispatch(Command::Status { forms: Vec::new() }, &ctx).await;
    let Ok(Outcome::Status(report)) = report else {
        unreachable!("{report:?}");
    };
    let guard = report.services.iter().find(|one| one.id == "door");
    (guard.map(|one| one.state), Some(report.condition))
}

#[tokio::test(start_paused = true)]
async fn a_guard_the_household_does_not_get_through_is_unhealthy_whatever_the_engine_says() {
    let (through, _) = entered(let_in(Answer::reply(200, ""))).await;
    assert_eq!(through, Some(ServiceState::Healthy));

    for (said, answer) in [
        ("502", Answer::reply(502, "")),
        ("503", Answer::reply(503, "")),
        ("504", Answer::reply(504, "")),
        ("refused", Answer::unreached("connection refused")),
        ("broken off", Answer::went_quiet("connection closed")),
    ] {
        let (guard, stack) = entered(let_in(answer)).await;
        assert_eq!(guard, Some(ServiceState::Unhealthy), "{said}");
        assert_ne!(stack, Some(crate::docker::Condition::Active), "{said}");
    }
}

/// The household's way in is asked beside the services with a wait of its own, so a guard
/// that has not answered by then neither holds up the reading nor is called unhealthy by it.
#[tokio::test(start_paused = true)]
async fn a_guard_slower_than_a_glance_stands_as_the_engine_says_and_holds_nothing_up() {
    let (_, answered) = entered(let_in(Answer::reply(200, ""))).await;
    let asked = tokio::time::Instant::now();

    let (guard, stack) = entered(Fake::late()).await;

    assert!(asked.elapsed() < std::time::Duration::from_secs(3));
    assert_eq!(guard, Some(ServiceState::Healthy));
    assert_eq!(stack, answered);
}

/// Without a media server there is nothing for the household to get in to, so nothing is
/// asked and the guard stands as the engine says, where a refusal would shut it.
#[tokio::test]
async fn a_stack_without_a_media_server_asks_no_way_in_and_its_guard_stands_as_the_engine_says() {
    let without = lemonfiber_fixtures::scratch::Scratch::named("no-way-in");
    lemonfiber_fixtures::stack::manifest_without(&without, "jellyfin");
    let http = Fake::always(Answer::reply(502, ""));
    let mut ctx = watching(Reporting::holding(
        &["door"],
        Lifecycle::Running,
        Health::Healthy,
    ))
    .with_http(http.clone());
    ctx.stack = Source::External(Box::leak(without.to_path_buf().into_boxed_path()));

    let report = dispatch(Command::Status { forms: Vec::new() }, &ctx).await;

    let Ok(Outcome::Status(report)) = report else {
        unreachable!("{report:?}");
    };
    let guard = report.services.iter().find(|one| one.id == "door");
    assert_eq!(guard.map(|one| one.state), Some(ServiceState::Healthy));
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

/// A form is up without what waits for the operator, and each service that waits is named
/// with what it waits for.
#[tokio::test]
async fn a_form_is_up_beside_what_waits_and_what_waits_is_still_named() {
    let settings = Settings {
        protocols: crate::config::Protocols::both(),
        ..Settings::default()
    };
    let ctx = a_context().settings(settings).build();
    let Ok(manifest) = ctx.stack.manifest() else {
        unreachable!("the stack reads");
    };
    let waiting: Vec<String> = crate::settings::run::waiting(&ctx, &manifest, &[])
        .into_iter()
        .map(|one| one.service)
        .collect();
    let held = crate::stack::closure::resolve(
        &manifest,
        &["full".to_owned()],
        crate::config::Protocols::both(),
    )
    .map(|plan| plan.services)
    .unwrap_or_default();
    assert!(held.iter().any(|id| waiting.contains(id)), "{waiting:?}");
    let running: Vec<&str> = held
        .iter()
        .filter(|id| !waiting.contains(*id))
        .map(String::as_str)
        .collect();
    let mut ctx = ctx.with_http(let_in(Answer::reply(200, "")));
    ctx.seams.engine = Arc::new(Reporting::holding(
        &running,
        Lifecycle::Running,
        Health::Healthy,
    ));

    let answered = dispatch(Command::Status { forms: Vec::new() }, &ctx).await;
    let Ok(Outcome::Status(report)) = answered else {
        unreachable!("a status answers with a status");
    };
    assert_eq!(report.active_forms, vec!["full".to_owned()]);
    assert_eq!(report.condition, crate::docker::Condition::Active);
    let named: Vec<&String> = report.waiting.iter().map(|one| &one.service).collect();
    assert_eq!(named, waiting.iter().collect::<Vec<_>>());
    assert!(report.waiting.iter().all(|one| !one.wants.is_empty()));
}
