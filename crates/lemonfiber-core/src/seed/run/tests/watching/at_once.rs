//! The outside watcher told every monitor in one call, and what each came to kept and said.

use super::*;

/// The bodies the watcher was told every monitor at once with.
fn told_at_once(http: &Fake) -> Vec<serde_json::Value> {
    http.requests()
        .iter()
        .filter(|one| one.url.ends_with(PROVISION_ALL))
        .filter_map(|one| one.body.as_deref())
        .filter_map(|body| serde_json::from_str(body).ok())
        .collect()
}

/// The tag of every monitor the carried stack is owed.
async fn owed(project: &std::path::Path) -> Vec<String> {
    let http = holding("[]");
    let ctx = watching(project, http.clone());
    assert_eq!(seeded(&ctx, project).await, Some(State::Wired));
    kept::keep(&ctx, &Kept::default());
    provisioned(&http)
}

/// A watcher holding nothing yet, answering `came` of what it is told at once.
fn at_once(came: &serde_json::Value) -> Arc<Fake> {
    Fake::by_path(vec![
        (MONITORS, Answer::reply(200, "[]")),
        (PROVISION_ALL, Answer::reply(200, came.to_string())),
    ])
}

/// Each of `tags` held, as the watcher answers it.
fn held(tags: &[String]) -> Vec<serde_json::Value> {
    tags.iter()
        .map(|tag| serde_json::json!({ "tag": tag, "came_to": { "held": { "id": "7", "instead": null } } }))
        .collect()
}

#[tokio::test]
async fn every_monitor_is_told_in_one_call_with_the_tags_to_retire() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-at-once");
    let tags = owed(&project).await;
    let gone = Covers::Service("gone".to_owned()).tag();
    let mut came = held(&tags);
    came.push(serde_json::json!({ "tag": gone, "came_to": "gone" }));
    let http = at_once(&came.into());
    let ctx = watching(&project, http.clone());
    let mut record = Kept::default();
    record.made.insert(gone.clone(), kept_as(&gone));
    kept::keep(&ctx, &record);

    assert_eq!(seeded(&ctx, &project).await, Some(State::Wired));

    let told = told_at_once(&http);
    let named: Vec<Option<&str>> = told
        .iter()
        .filter_map(|body| body.get("provisions")?.as_array())
        .flatten()
        .map(|provision| provision.get("tag").and_then(serde_json::Value::as_str))
        .collect();
    assert_eq!(
        named,
        tags.iter()
            .map(|tag| Some(tag.as_str()))
            .collect::<Vec<_>>()
    );
    assert_eq!(told.len(), 1);
    assert_eq!(
        told.first().and_then(|body| body.get("retire")),
        Some(&serde_json::json!([gone]))
    );
    assert!(provisioned(&http).is_empty());
    assert!(retired(&http).is_empty());
    let kept = kept::held(&ctx).made;
    assert_eq!(kept.len(), tags.len());
    assert!(kept.values().all(|made| made.id == "7"));
}

#[tokio::test]
async fn each_monitor_not_as_asked_is_named_with_why_and_keeps_what_the_record_held_of_it() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-partly");
    let tags = owed(&project).await;
    let guard = Covers::Job("guard".to_owned()).tag();
    let sonarr = Covers::Service("sonarr".to_owned()).tag();
    let gone = Covers::Service("gone".to_owned()).tag();
    let unsaid = Covers::Service("unsaid".to_owned()).tag();
    let foreign = "not a tag".to_owned();
    let untold: Vec<String> = tags
        .iter()
        .filter(|tag| ![&guard, &sonarr].contains(tag))
        .cloned()
        .collect();
    let mut came = held(&untold);
    came.push(
        serde_json::json!({ "tag": guard, "came_to": { "unread": { "why": "not read yet" } } }),
    );
    came.push(
        serde_json::json!({ "tag": sonarr, "came_to": { "refused": { "why": "taken already" } } }),
    );
    came.push(
        serde_json::json!({ "tag": gone, "came_to": { "unread": { "why": "still there" } } }),
    );
    let ctx = watching(&project, at_once(&came.into()));
    let mut record = Kept::default();
    for tag in [&guard, &gone, &unsaid, &foreign] {
        record.made.insert(tag.clone(), kept_as(tag));
    }
    kept::keep(&ctx, &record);

    let state = seeded(&ctx, &project).await;

    let detail = match &state {
        Some(State::Failed { detail }) => detail.as_str(),
        _ => "",
    };
    for said in [
        "the job guard: not read yet",
        "sonarr: taken already",
        "gone: still there",
        "unsaid: the watcher did not say what came of it",
        "not a tag: the watcher did not say what came of it",
    ] {
        assert!(detail.contains(said), "{state:?}");
    }
    let kept = kept::held(&ctx).made;
    assert_eq!(kept.len(), untold.len() + 4);
    assert!(!kept.contains_key(&sonarr));
    for tag in [&guard, &gone, &unsaid, &foreign] {
        assert_eq!(kept.get(tag), Some(&kept_as(tag)));
    }
}

/// A watcher taking one monitor a call that never answers of the monitors `silent` is in,
/// refuses the guard's and holds the others.
fn one_a_call_silent_of(silent: &'static str) -> Arc<Fake> {
    let refused = Answer::served(
        500,
        crate::ports::http::PROBLEM,
        r#"{"type":"refused","detail":"taken already"}"#,
    );
    Fake::by_call(vec![
        (MONITORS, None, vec![Answer::reply(200, "[]")]),
        (PROVISION_ALL, None, vec![one_a_call()]),
        (
            PROVISION,
            Some(silent),
            vec![Answer::unreached("connection refused")],
        ),
        (PROVISION, Some("lemonfiber:job:guard"), vec![refused]),
        (PROVISION, None, vec![Answer::reply(200, PROVISIONED)]),
    ])
}

#[tokio::test]
async fn a_monitor_the_watcher_goes_silent_over_is_named_beside_one_it_refuses() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-mixed");
    let tags = owed(&project).await;
    let ctx = watching(&project, one_a_call_silent_of("lemonfiber:service:sonarr"));

    let state = seeded(&ctx, &project).await;

    let Some(State::Failed { detail }) = &state else {
        unreachable!("{state:?}");
    };
    let named: Vec<&str> = detail.split("; ").collect();
    assert_eq!(named.len(), 2, "{detail}");
    assert!(named.contains(&"the job guard: taken already"), "{detail}");
    assert!(
        named
            .iter()
            .any(|one| one.starts_with("sonarr: ") && one.ends_with(" is not answering")),
        "{detail}"
    );
    assert_eq!(kept::held(&ctx).made.len(), tags.len() - 2);
}

#[tokio::test]
async fn a_watcher_silent_over_every_monitor_is_said_so_once() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-all-silent");
    let ctx = watching(&project, one_a_call_silent_of("lemonfiber:"));

    assert_eq!(
        seeded(&ctx, &project).await,
        Some(State::Skipped {
            reason: crate::seed::NOT_ANSWERING.to_owned()
        })
    );
    assert_eq!(kept::held(&ctx), Kept::default());
}

/// The record holds what it held, and nothing is asked one by one, where the watcher answers
/// every monitor told at once with `answer`, `project` naming the run.
async fn kept_and_failed(project: &str, answer: Answer) {
    let project = lemonfiber_fixtures::scratch::Scratch::new(project);
    let http = Fake::by_path(vec![
        (MONITORS, Answer::reply(200, "[]")),
        (PROVISION_ALL, answer),
        (PROVISION, Answer::reply(200, PROVISIONED)),
        (RETIRE, Answer::reply(204, "")),
    ]);
    let ctx = watching(&project, http.clone());
    let guard = Covers::Job("guard".to_owned()).tag();
    let mut record = Kept::default();
    record.made.insert(guard.clone(), kept_as(&guard));
    kept::keep(&ctx, &record);

    let state = seeded(&ctx, &project).await;

    assert!(matches!(state, Some(State::Failed { .. })), "{state:?}");
    assert_eq!(told_at_once(&http).len(), 1);
    assert!(provisioned(&http).is_empty());
    assert!(retired(&http).is_empty());
    assert_eq!(kept::held(&ctx), record);
}

#[tokio::test]
async fn a_watcher_that_takes_none_told_at_once_keeps_the_record_and_is_not_asked_one_by_one() {
    kept_and_failed("watcher-at-once-silent", Answer::reply(503, "")).await;
}

#[tokio::test]
async fn a_watcher_that_does_not_speak_the_contract_is_a_failure_and_not_asked_one_by_one() {
    let refusal = Refusal::unknown_operation("provision_all");
    assert_eq!(refusal.kind.status(), 404);
    kept_and_failed("watcher-at-once-unspoken", refusing(&refusal)).await;
}

/// The monitor `id` named `name` as the watcher answers it, holding `tag`.
fn standing_as(id: &str, name: &str, tag: Option<&str>) -> serde_json::Value {
    serde_json::json!({
        "id": id, "tag": tag, "name": name, "kind": "port", "target": "sonarr:8989",
        "active": true, "heartbeat": null, "state": "up",
        "since": 1, "last_reading": null,
    })
}

#[tokio::test]
async fn a_monitor_that_looks_like_lemonfiber_s_without_its_tag_is_named_and_left_alone() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-stray");
    let tags = owed(&project).await;
    let sonarr = Covers::Service("sonarr".to_owned()).tag();
    let radarr = Covers::Service("radarr".to_owned()).tag();
    let monitors = serde_json::json!([
        standing_as("7", &radarr, None),
        standing_as("8", &sonarr, None),
        standing_as("9", &sonarr, Some(&sonarr)),
        standing_as("10", "mine", None),
    ]);
    let http = Fake::by_path(vec![
        (MONITORS, Answer::reply(200, monitors.to_string())),
        (
            PROVISION_ALL,
            Answer::reply(200, serde_json::Value::from(held(&tags)).to_string()),
        ),
    ]);
    let ctx = watching(&project, http.clone());
    let fillers = beside(&project);

    let wirings = seed_watcher(&ctx, &carried_over(fillers.clone()), &fillers).await;

    let said: Vec<(&str, &State)> = wirings
        .iter()
        .map(|wiring| (wiring.connection.as_str(), &wiring.state))
        .collect();
    let stray = format!("The monitor {sonarr} in the outside watcher");
    assert!(
        matches!(
            said.as_slice(),
            [(_, State::Wired), (named, State::Unmatched { reason })]
                if *named == stray && reason.contains("does not carry lemonfiber's tag")
        ),
        "{said:?}"
    );
    assert!(wirings
        .iter()
        .all(|wiring| wiring.severity == crate::seed::Severity::Informational));
    assert!(retired(&http).is_empty());
}
