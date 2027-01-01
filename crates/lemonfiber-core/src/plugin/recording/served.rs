//! One service served for its recordings: started fresh from its pin, waited on until
//! its health passes, first-run, asked each request, and removed whatever happened.

use std::path::Path;
use std::time::Duration;

use lemonfiber_contract::Contracted;
use lemonfiber_plugin::{Health, HealthKind};

use tokio::time::Instant;

use super::addressed::Addressed;
use super::asked::{Item, Service, answered};
use super::fenced::Fences;
use super::joined::{self, Copies, JOINED, Sibling};
use super::minted::{Minting, environment, known};
use super::scrubbed::Scrub;
use super::settled::{MOUNTS, inside, library, mountable, settled};
use super::stood_in::{STAND_INS, StandIns};
use super::{Failed, Recorder};
use crate::plugin::container::LOOPBACK;
use crate::plugin::installed::Placed;
use crate::plugin::program::{Operator, Starting, Throwaway, certified};
use crate::plugin::recorded::Answer;
use crate::ports::http::{Http, Method, Request};
use crate::ports::service::Failure;
use crate::ports::serving::{Serve, Served, Standing};

/// How often a service still coming up is looked at again.
pub(super) const POLL: Duration = crate::patience::STARTING.between;

/// How many of the last lines a failed service's container wrote are shown.
pub(super) const LOG_LINES: usize = 50;

/// What waiting on a service's health is called where a fence refused something meanwhile.
pub(super) const WAITING: &str = "waiting on its health";

/// What the step that lays the files a service is started over in its recordings alone
/// is called where it fails.
pub(super) const RECORDED: &str = "recorded files";

/// What the step that gives a service each secret its environment names is called where
/// it fails.
pub(super) const ENVIRONMENT: &str = "environment";

/// What one served service answered each of its requests, scrubbed.
pub(super) async fn answers(
    recorder: Recorder<'_>,
    root: &Path,
    service: Service<'_>,
    items: &[&Item<'_>],
) -> Result<Vec<Answer>, Failed> {
    let placed = service.placed;
    let failing = |step: &'static str| {
        move |why: String| Failed {
            service: placed.service.clone(),
            step: step.to_owned(),
            why: crate::text::plain(&why),
            log: Vec::new(),
            asked: Vec::new(),
        }
    };
    let copy = Throwaway::recording(
        Starting {
            root,
            service: &placed.service,
        },
        &service.declared.recorded_replacements,
        recorder.random,
    )
    .map_err(failing("starting files"))?;
    copy.recorded(root, &service.declared.recorded_files)
        .map_err(failing(RECORDED))?;
    super::left::scheduled(root, placed).map_err(failing(super::left::LEFT))?;
    let fingerprint =
        certified(placed, &copy, recorder.confined).map_err(failing("certificate"))?;
    let data = library(placed, &copy).map_err(failing("data"))?;
    mountable(placed, &copy).map_err(failing(MOUNTS))?;
    let copies = Copies::of(service.siblings, root, recorder.random).map_err(failing(JOINED))?;
    let mut stand_ins =
        StandIns::of(service.secrets, recorder.random).map_err(failing(STAND_INS))?;
    let stood = stand_ins
        .settings(placed, recorder.random)
        .map_err(failing(STAND_INS))?;
    let mut minted = Vec::new();
    let minting = Minting::at(root, recorder.random, service.secrets);
    let mut secrets = known(copies.written().chain(copy.written()), &stand_ins);
    let siblings = copies
        .serves(
            &minting,
            &mut secrets,
            &mut stand_ins,
            &Operator::recording(),
            &mut minted,
        )
        .map_err(failing(JOINED))?;
    let secreted =
        environment(&minting, &mut secrets, placed, &mut minted).map_err(failing(ENVIRONMENT))?;
    let settled = settled(placed, &copy, data.as_deref());
    let serve = Serve {
        image: service
            .built
            .map_or_else(|| settled.image.clone(), str::to_owned),
        env: settled
            .env
            .iter()
            .chain(&stood)
            .chain(&secreted)
            .cloned()
            .collect(),
        ..settled
    };
    let seeded: Vec<String> = copy
        .made()
        .chain(copies.made())
        .map(str::to_owned)
        .chain(stand_ins.made.iter().cloned())
        .chain(minted)
        .chain(fingerprint)
        .collect();
    fenced(recorder, service, (&siblings, &serve), &seeded, items).await
}

/// What `serve`, started after each of `siblings` inside the fences of the run, answered
/// each of `items`, scrubbed of `seeded`: every container, its fence and the run's network
/// removed after, and why the service failed where it did.
async fn fenced(
    recorder: Recorder<'_>,
    service: Service<'_>,
    (siblings, serve): (&[(Sibling<'_>, Serve)], &Serve),
    seeded: &[String],
    items: &[&Item<'_>],
) -> Result<Vec<Answer>, Failed> {
    let placed = service.placed;
    let names: Vec<&str> = siblings
        .iter()
        .map(|(_, sibling)| sibling)
        .chain([serve])
        .map(|one| one.alias.as_str())
        .collect();
    let fences = Fences::readied(recorder, &names, &[], (service.stood, service.discovered))
        .await
        .map_err(|(step, why)| Failed {
            service: placed.service.clone(),
            step: step.to_owned(),
            why: crate::text::plain(&why),
            log: Vec::new(),
            asked: Vec::new(),
        })?;
    let (served, up) = match joined::started_after(recorder, &fences, siblings, serve, seeded).await
    {
        Ok(started) => started,
        Err(unstarted) => {
            fences.ended().await;
            return Err(Failed {
                service: placed.service.clone(),
                step: unstarted.step.to_owned(),
                why: unstarted.why,
                log: unstarted.log,
                asked: Vec::new(),
            });
        }
    };
    let mut scrub = Scrub::of(seeded, Some(&served)).and_all(&up);
    let reaching = Reaching {
        placed,
        served: &served,
    };
    let outcome = asked(
        recorder,
        &fences,
        service.health,
        &reaching,
        items,
        &mut scrub,
    )
    .await;
    let finished = match outcome {
        Ok(answers) => Ok(answers),
        Err((step, why)) => {
            let log = recorder.serving.log(&served, LOG_LINES).await;
            Err(Failed {
                service: placed.service.clone(),
                step: scrub.text(&step),
                why: crate::text::plain(&scrub.text(&why)),
                log: scrub.text(&log).lines().map(crate::text::plain).collect(),
                asked: fences.asked(&scrub),
            })
        }
    };
    fences.all_removed(&[&served], &up).await;
    finished
}

/// The container for `serve` started on a network of its own, where nothing it is handed
/// is reached through a link; why not otherwise.
pub(in crate::plugin) async fn started(
    serving: &dyn crate::ports::serving::Serving,
    serve: &Serve,
) -> Result<Served, String> {
    crate::plugin::program::unlinked(serve.binds.iter().map(|bound| bound.source.as_path()))?;
    serving
        .serve(serve)
        .await
        .map_err(|unran| unran.to_string())
}

/// What asking the served service reaches it through.
pub(super) struct Reaching<'a> {
    /// The service, as installing it places it.
    pub(super) placed: &'a Placed,
    /// The container serving it.
    pub(super) served: &'a Served,
}

/// Every answer, once the service is healthy and its first run done; or the step that
/// failed and why.
async fn asked(
    recorder: Recorder<'_>,
    fences: &Fences<'_>,
    health: Option<&Health>,
    reaching: &Reaching<'_>,
    items: &[&Item<'_>],
    scrub: &mut Scrub,
) -> Result<Vec<Answer>, (String, String)> {
    let served = reaching.served;
    let plain = Addressed::to(
        recorder.transport.opened(),
        LOOPBACK,
        inside(reaching.placed),
    );
    let waited = healthy(
        recorder.serving,
        plain.as_ref(),
        health,
        served,
        recorder.patience,
    )
    .await;
    fences
        .after(WAITING, waited)
        .await
        .map_err(|why| ("health".to_owned(), why))?;
    if let Some(operators) = items.iter().find(|item| item.keyed) {
        return Err((
            "first run".to_owned(),
            format!(
                "{} is asked with the operator's credential, and no first run lemonfiber \
                 performs for this service leaves it holding one",
                operators.named
            ),
        ));
    }
    let port = served.port;
    let mut answers = Vec::new();
    for item in items {
        let step = format!("asking {}", item.named);
        let port = port.ok_or_else(|| {
            (
                step.clone(),
                "it publishes no port, so there is nowhere to ask it".to_owned(),
            )
        })?;
        let answer = fences
            .after(
                &item.named,
                answered(plain.as_ref(), port, item, scrub).await,
            )
            .await
            .map_err(|why| (step.clone(), why))?;
        let text = serde_json::to_string(&answer).unwrap_or_default();
        if scrub.holds(&text) {
            return Err((
                format!("scrubbing {}", item.named),
                "what it answered still holds a credential or the container's identity once \
                 scrubbed, so it is not written"
                    .to_owned(),
            ));
        }
        answers.push(answer);
    }
    Ok(answers)
}

/// Wait until the service's health passes, or say why it did not within its limit.
pub(in crate::plugin) async fn healthy(
    serving: &dyn crate::ports::serving::Serving,
    http: &dyn Http,
    health: Option<&Health>,
    served: &Served,
    within: Duration,
) -> Result<(), String> {
    if health.is_some_and(|health| health.kind == HealthKind::Command) {
        return until(
            serving,
            served,
            within,
            &HEALTH_PASSES,
            |standing| async move { commanded(serving, served, standing).await },
        )
        .await;
    }
    let port = served.port;
    until(
        serving,
        served,
        within,
        &HEALTH_PASSES,
        |standing| async move { Ok(unpassed(http, health, port, standing).await) },
    )
    .await
}

/// Nothing where the container's own health check, its command, passes; what its last
/// run wrote where it has not passed yet; and why the wait ends where the engine calls it
/// unhealthy, its command failing past its start period, or it runs with no check at all.
async fn commanded(
    serving: &dyn crate::ports::serving::Serving,
    served: &Served,
    standing: Standing,
) -> Result<Option<String>, String> {
    let last = || async {
        match serving.checked(served).await {
            ran if ran.is_empty() => "had not run its health command yet".to_owned(),
            ran => format!("ran its health command, which {ran}"),
        }
    };
    match standing {
        Standing::Healthy => Ok(None),
        Standing::Unhealthy => Err(format!(
            "its health command failed past its start period: it last {}",
            last().await
        )),
        Standing::Running => {
            Err("runs with no health check of its own, though its health is a command".to_owned())
        }
        Standing::Starting | Standing::Exited(_) => Ok(Some(last().await)),
    }
}

/// Wait until the adapter `served`, asked as `adapter`, says its upstream answers, or say
/// why it did not `within`.
pub(in crate::plugin) async fn answering(
    serving: &dyn crate::ports::serving::Serving,
    adapter: &Contracted,
    served: &Served,
    within: Duration,
) -> Result<(), String> {
    until(serving, served, within, &UPSTREAM_ANSWERS, |_| async {
        match adapter.ready().await {
            Ok(true) => Ok(None),
            Ok(false) => Ok(Some("said its upstream does not answer yet".to_owned())),
            Err(Failure::Unavailable { .. }) => Ok(Some("did not answer".to_owned())),
            Err(failure) => Err(failure.to_string()),
        }
    })
    .await
}

/// What a wait is for, as said where it ends without it.
pub(super) struct Awaited {
    /// The moment waited for, as said where the service exited before it.
    pub(super) passed: &'static str,
    /// The moment waited for, as said where it did not come in time.
    pub(super) unpassed: &'static str,
}

/// A service's health passing.
const HEALTH_PASSES: Awaited = Awaited {
    passed: "its health passed",
    unpassed: "its health did not pass",
};

/// An adapter saying its upstream answers.
const UPSTREAM_ANSWERS: Awaited = Awaited {
    passed: "it said its upstream answers",
    unpassed: "it did not say its upstream answers",
};

/// Wait until `now` holds of `served` as it stands, or say why it will not: it exited, it
/// did not hold `within`, saying what was last seen, or `now` refused. `now` answers what
/// it saw where it does not hold yet.
pub(super) async fn until<F, Holds>(
    serving: &dyn crate::ports::serving::Serving,
    served: &Served,
    within: Duration,
    awaited: &Awaited,
    now: F,
) -> Result<(), String>
where
    F: Fn(Standing) -> Holds,
    Holds: std::future::Future<Output = Result<Option<String>, String>>,
{
    let until = Instant::now() + within;
    loop {
        let standing = serving
            .standing(served)
            .await
            .map_err(|unran| unran.to_string())?;
        if let Standing::Exited(code) = standing {
            return Err(format!("it exited {code} before {}", awaited.passed));
        }
        let Some(seen) = now(standing).await? else {
            return Ok(());
        };
        if Instant::now() >= until {
            return Err(format!(
                "{} within {} seconds: it last {seen}",
                awaited.unpassed,
                within.as_secs()
            ));
        }
        tokio::time::sleep(POLL).await;
    }
}

/// What the service's health showed where it does not pass now, and nothing where it
/// does: its path answering over HTTP without an error or with the application's own
/// refusal, which no port proxy can give, anything answering over TCP, and the
/// container's own word otherwise.
async fn unpassed(
    http: &dyn Http,
    health: Option<&Health>,
    port: Option<u16>,
    standing: Standing,
) -> Option<String> {
    let kind = health.map_or(HealthKind::Container, |health| health.kind);
    let (HealthKind::Http | HealthKind::Tcp, Some(port)) = (kind, port) else {
        return match standing {
            Standing::Healthy | Standing::Running => None,
            Standing::Unhealthy => Some("said its own health check fails".to_owned()),
            Standing::Starting | Standing::Exited(_) => {
                Some("said it is still starting".to_owned())
            }
        };
    };
    let path = health
        .and_then(|health| health.path.as_deref())
        .filter(|path| lemonfiber_plugin::refusing::carried::is_route(path))
        .unwrap_or("/");
    let request = Request {
        method: Method::Get,
        url: format!("http://{LOOPBACK}:{port}{path}"),
        headers: Vec::new(),
        body: None,
        pinned: None,
        deadline: None,
    };
    match (kind, http.send(&request).await) {
        (HealthKind::Http, Ok(response)) if crate::plugin::health_passes(response.status) => None,
        (HealthKind::Http, Ok(response)) => {
            Some(format!("answered {path} with {}", response.status))
        }
        (_, Ok(_)) => None,
        (_, Err(unreached)) => Some(format!(
            "did not answer on port {port}: {}",
            unreached.reason
        )),
    }
}

#[cfg(test)]
mod tests;
