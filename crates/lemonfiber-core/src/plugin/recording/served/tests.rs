use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::serving::Serves;
use lemonfiber_plugin::{Health, HealthKind};

#[cfg(unix)]
use super::super::settled::settled;
#[cfg(unix)]
use super::super::tests::asking::SERVED;
use super::healthy;
#[cfg(unix)]
use crate::plugin::program::Throwaway;
#[cfg(unix)]
use crate::plugin::program::tests::placed;
use crate::ports::serving::{Served, Standing};

fn served(port: Option<u16>) -> Served {
    Served {
        container: "c0ffee0c0ffee".to_owned(),
        network: "n".to_owned(),
        hostname: "c0ffee0c0ffe".to_owned(),
        addresses: Vec::new(),
        machine: Vec::new(),
        port,
        contract: None,
    }
}

async fn health_of(
    health: Option<&Health>,
    standing: Standing,
    http: &Fake,
    port: Option<u16>,
) -> Result<(), String> {
    let serving = Serves::on(1).standing(standing);
    healthy(
        &serving,
        http,
        health,
        &served(port),
        std::time::Duration::from_secs(1),
    )
    .await
}

fn health(kind: HealthKind, path: Option<&str>) -> Health {
    Health {
        kind,
        path: path.map(str::to_owned),
        run: None,
        timeout_s: Some(1),
    }
}

#[tokio::test]
async fn an_http_health_passes_on_an_answer_that_is_not_an_error_at_its_path() {
    let http = Fake::by_path(vec![("/ping", Answer::reply(204, ""))]);
    let ping = health(HealthKind::Http, Some("/ping"));
    assert_eq!(
        health_of(Some(&ping), Standing::Running, &http, Some(9)).await,
        Ok(())
    );
    assert!(
        http.requests()
            .first()
            .is_some_and(|asked| asked.url == "http://127.0.0.1:9/ping")
    );
    let refusing = Fake::by_path(vec![("/ping", Answer::reply(403, ""))]);
    assert_eq!(
        health_of(Some(&ping), Standing::Running, &refusing, Some(9)).await,
        Ok(()),
        "the application refusing a caller is the application up"
    );
    for status in [404, 500, 502] {
        let failing = Fake::by_path(vec![("/ping", Answer::reply(status, ""))]);
        assert!(
            health_of(Some(&ping), Standing::Running, &failing, Some(9))
                .await
                .is_err(),
            "{status}"
        );
    }
}

#[tokio::test]
async fn a_health_path_that_is_not_a_route_is_asked_at_the_root() {
    let http = Fake::by_path(vec![("9/", Answer::reply(200, ""))]);
    let elsewhere = health(HealthKind::Http, Some("@elsewhere.example/x"));
    assert_eq!(
        health_of(Some(&elsewhere), Standing::Running, &http, Some(9)).await,
        Ok(())
    );
    assert!(
        http.requests()
            .iter()
            .all(|asked| asked.url == "http://127.0.0.1:9/")
    );
}

#[tokio::test]
async fn a_tcp_health_passes_on_any_answer_at_all() {
    let http = Fake::always(Answer::reply(404, ""));
    let tcp = health(HealthKind::Tcp, None);
    assert_eq!(
        health_of(Some(&tcp), Standing::Running, &http, Some(9)).await,
        Ok(())
    );
    let silent = Fake::always(Answer::Silent);
    let unanswered = health_of(Some(&tcp), Standing::Running, &silent, Some(9)).await;
    assert!(
        unanswered.as_ref().is_err_and(|why| why.starts_with(
            "its health did not pass within 1 seconds: it last did not answer on port 9"
        )),
        "{unanswered:?}"
    );
}

#[tokio::test]
async fn a_container_health_is_the_containers_own_word() {
    let silent = Fake::always(Answer::Silent);
    let own = health(HealthKind::Container, None);
    for (standing, passes) in [
        (Standing::Healthy, true),
        (Standing::Running, true),
        (Standing::Starting, false),
        (Standing::Unhealthy, false),
    ] {
        assert_eq!(
            health_of(Some(&own), standing, &silent, Some(9))
                .await
                .is_ok(),
            passes,
            "{standing:?}"
        );
    }
    assert_eq!(
        health_of(None, Standing::Running, &silent, None).await,
        Ok(())
    );
    let ping = health(HealthKind::Http, Some("/ping"));
    assert_eq!(
        health_of(Some(&ping), Standing::Running, &silent, None).await,
        Ok(()),
        "a service publishing no port is taken at the container's word"
    );
}

#[tokio::test]
async fn a_container_that_exits_fails_at_once_naming_its_status() {
    let silent = Fake::always(Answer::Silent);
    let started = std::time::Instant::now();
    assert_eq!(
        health_of(None, Standing::Exited(137), &silent, Some(9)).await,
        Err("it exited 137 before its health passed".to_owned())
    );
    assert!(started.elapsed() < std::time::Duration::from_secs(1));
}

#[cfg(unix)]
#[tokio::test]
async fn no_container_is_started_with_a_directory_reached_through_a_link() {
    let Ok(copy) = Throwaway::of(None, &lemonfiber_fixtures::ports::Chance::cycling()) else {
        return;
    };
    let Some(sonarr) = placed(SERVED) else {
        return;
    };
    let serve = settled(&sonarr, &copy, None);
    let aside = copy.path().with_file_name("aside");
    let _ = std::fs::rename(copy.path(), &aside);
    let _ = std::os::unix::fs::symlink(&aside, copy.path());
    let serving = Serves::on(49153);

    let refused = super::started(&serving, &serve).await;

    assert!(
        refused.as_ref().is_err_and(|why| why.contains("is a link")),
        "{refused:?}"
    );
    assert!(serving.asked().is_empty());
}

#[tokio::test]
async fn a_wait_that_runs_out_says_what_it_last_saw() {
    let ping = health(HealthKind::Http, Some("/ping"));
    let erring = Fake::by_path(vec![("/ping", Answer::reply(503, "starting"))]);
    assert_eq!(
        health_of(Some(&ping), Standing::Running, &erring, Some(9)).await,
        Err("its health did not pass within 1 seconds: it last answered /ping with 503".to_owned())
    );
    let own = health(HealthKind::Container, None);
    let silent = Fake::always(Answer::Silent);
    assert_eq!(
        health_of(Some(&own), Standing::Unhealthy, &silent, Some(9)).await,
        Err(
            "its health did not pass within 1 seconds: it last said its own health check fails"
                .to_owned()
        )
    );
    assert_eq!(
        health_of(Some(&own), Standing::Starting, &silent, Some(9)).await,
        Err(
            "its health did not pass within 1 seconds: it last said it is still starting"
                .to_owned()
        )
    );
}

#[test]
fn the_recorder_polls_at_the_start_patience_s_own_interval() {
    assert_eq!(super::POLL, crate::patience::STARTING.between);
    assert_eq!(crate::app::PATIENCE, crate::patience::STARTING.longest());
}

#[tokio::test]
async fn a_command_health_is_waited_on_as_the_engine_reports_its_own_check() {
    let silent = Fake::always(Answer::Silent);
    let http: &Fake = &silent;
    let commanded = Health {
        run: Some(vec!["pg_isready".to_owned()]),
        ..health(HealthKind::Command, None)
    };
    let waited = |standing: Standing, checked: &'static str| {
        let serving = Serves::on(1).standing(standing).checking(checked);
        let health = commanded.clone();
        async move {
            healthy(
                &serving,
                http,
                Some(&health),
                &served(Some(9)),
                std::time::Duration::from_secs(1),
            )
            .await
        }
    };

    assert_eq!(waited(Standing::Healthy, "").await, Ok(()));
    let unhealthy = waited(
        Standing::Unhealthy,
        "exited 2: /var/run/postgresql:5432 - no response",
    )
    .await;
    assert_eq!(
        unhealthy,
        Err(
            "its health command failed past its start period: it last ran its health \
             command, which exited 2: /var/run/postgresql:5432 - no response"
                .to_owned()
        )
    );
    let starting = waited(Standing::Starting, "exited 1: rejecting connections")
        .await
        .err()
        .unwrap_or_default();
    assert!(
        starting.starts_with("its health did not pass within 1 seconds")
            && starting.ends_with("which exited 1: rejecting connections"),
        "{starting}"
    );
    assert!(
        waited(Standing::Running, "").await.is_err(),
        "a command health with no check of the engine's own never passes"
    );
}
