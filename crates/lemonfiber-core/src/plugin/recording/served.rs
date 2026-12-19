//! One service served for its recordings: started fresh from its pin, waited on until
//! its health passes, first-run, asked each request, and removed whatever happened.

use std::path::{Path, PathBuf};
use std::time::Duration;

use lemonfiber_contract::capabilities::FOLDER;
use lemonfiber_contract::Contracted;
use lemonfiber_plugin::{Health, HealthKind};

use tokio::time::Instant;

use super::addressed::Addressed;
use super::asked::{answered, Item, Service};
use super::fenced::Fences;
use super::joined::{self, Copies, Sibling, JOINED};
use super::minted::{environment, known, Minting};
use super::scrubbed::Scrub;
use super::stood_in::{StandIns, STAND_INS};
use super::{Failed, Recorder};
use crate::plugin::container::LOOPBACK;
use crate::plugin::installed::Placed;
use crate::plugin::program::{certified, contained, Contained, Operator, Starting, Throwaway};
use crate::plugin::recorded::Answer;
use crate::ports::http::{Http, Method, Request};
use crate::ports::service::Failure;
use crate::ports::serving::{Bound, Serve, Served, Standing};

/// How often a service still coming up is looked at again.
pub(super) const POLL: Duration = crate::patience::STARTING.between;

/// How many of the last lines a failed service's container wrote are shown.
pub(super) const LOG_LINES: usize = 50;

/// What waiting on a service's health is called where a fence refused something meanwhile.
pub(super) const WAITING: &str = "waiting on its health";

/// What the step that gives a service each secret its environment names is called where
/// it fails.
const ENVIRONMENT: &str = "environment";

/// Where the library a service takes lands inside its container.
const LIBRARY: &str = "/data";

/// The library a service takes, beside its starting files.
const DATA: &str = "data";

/// What the step that makes a service's further mounts is called where it fails.
pub(super) const MOUNTS: &str = "mounts";

/// What each further mount a service is given is named beside its starting files, before
/// its place among them.
const MOUNTED: &str = "mount-";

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
        }
    };
    let copy = Throwaway::of(
        Some(Starting {
            root,
            service: &placed.service,
        }),
        recorder.random,
    )
    .map_err(failing("starting files"))?;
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
    let minting = Minting::at(root, recorder.random);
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
    let fences = Fences::readied(recorder, &names, &[], service.stood)
        .await
        .map_err(|(step, why)| Failed {
            service: placed.service.clone(),
            step: step.to_owned(),
            why: crate::text::plain(&why),
            log: Vec::new(),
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

/// A throwaway internal certificate made out to `upstream` and written into its `copy` as
/// the core writes it for the media server, where `adapter` speaks `media.serve`, the
/// contract that hands its upstream that certificate: where the upstream's container holds
/// it, and the fingerprint it is answered by, which the run made. Nothing otherwise.
pub(super) fn internal(
    upstream: &Placed,
    adapter: &Placed,
    copy: &Throwaway,
    confined: &dyn crate::ports::filesystem::Confined,
) -> Result<Option<(String, String)>, String> {
    if !adapter.answers(
        lemonfiber_contract::capabilities::media::serve::CAPABILITY,
        lemonfiber_contract::capabilities::media::serve::MAJOR,
    ) {
        return Ok(None);
    }
    let made = crate::certificate::internal::made_for(&upstream.service)
        .and_then(|made| {
            crate::certificate::internal::written(confined, copy.path(), &made).map(|()| made)
        })
        .map_err(|unkept| unkept.to_string())?;
    let inside = Path::new(crate::project::entry::configuration(&upstream.config_path))
        .join(crate::certificate::internal::INTERNAL);
    Ok(Some((inside.display().to_string(), made.fingerprint)))
}

/// An empty library beside `copy` holding the folder the conformance cases file into,
/// where `placed` takes one; nothing otherwise.
pub(super) fn library(placed: &Placed, copy: &Throwaway) -> Result<Option<PathBuf>, String> {
    if !placed.takes_data {
        return Ok(None);
    }
    let data = copy.emptied(Path::new(DATA))?;
    let folder = Path::new(FOLDER)
        .strip_prefix(LIBRARY)
        .unwrap_or(Path::new(""));
    copy.emptied(&Path::new(DATA).join(folder))?;
    Ok(Some(data))
}

/// Each further mount install gives `placed`, as the directory beside `copy` it is served
/// from and where it lands.
fn mounted(placed: &Placed, copy: &Throwaway) -> Vec<Bound> {
    crate::project::entry::mounts(&placed.fields.mount, placed.takes_data)
        .enumerate()
        .map(|(at, mount)| Bound {
            source: copy.beside(&mount_named(at)),
            target: mount.to.clone(),
            read_only: mount.ro,
        })
        .collect()
}

/// An empty directory beside `copy` for each further mount install gives `placed`, open to
/// whoever the service is.
pub(in crate::plugin) fn mountable(placed: &Placed, copy: &Throwaway) -> Result<(), String> {
    (0..crate::project::entry::mounts(&placed.fields.mount, placed.takes_data).count())
        .try_for_each(|at| copy.emptied(&mount_named(at)).map(drop))
}

/// What the directory the further mount at `at` is served from is named beside the copy.
fn mount_named(at: usize) -> PathBuf {
    PathBuf::from(format!("{MOUNTED}{at}"))
}

/// The container a service's recordings are taken from: as lemonfiber runs it, with
/// throwaway starting files and library and its one port on the loopback interface.
pub(super) fn settled(placed: &Placed, copy: &Throwaway, data: Option<&Path>) -> Serve {
    settled_as(placed, copy, data, &Operator::recording())
}

/// The same container, run as `operator` rather than as the entry writes it where nothing
/// is set.
pub(in crate::plugin) fn settled_as(
    placed: &Placed,
    copy: &Throwaway,
    data: Option<&Path>,
    operator: &Operator,
) -> Serve {
    let Contained {
        env,
        user,
        security_opt,
        cap_drop,
        cap_add,
        pids_limit,
        read_only,
        memory,
        devices,
    } = contained(placed, operator);
    let mut binds = vec![Bound {
        source: copy.path().to_path_buf(),
        target: crate::project::entry::configuration(&placed.config_path).to_owned(),
        read_only: placed.fields.config_ro,
    }];
    binds.extend(data.map(|data| Bound {
        source: data.to_path_buf(),
        target: LIBRARY.to_owned(),
        read_only: false,
    }));
    binds.extend(mounted(placed, copy));
    Serve {
        reaching: Vec::new(),
        holds: Vec::new(),
        dns_search: Vec::new(),
        inside: placed
            .fields
            .network
            .as_ref()
            .is_some_and(|network| network.fronted),
        image: crate::plugin::program::pinned(placed),
        env,
        command: placed.fields.args.clone(),
        user,
        security_opt,
        cap_drop,
        cap_add,
        pids_limit,
        read_only,
        memory,
        devices,
        binds,
        tmpfs: crate::plugin::container::tmpfs(placed).cloned().collect(),
        listens: inside(placed),
        contract: placed
            .contract_port()
            .filter(|port| Some(*port) != inside(placed)),
        alias: placed.service.clone(),
    }
}

/// What asking the served service reaches it through.
pub(super) struct Reaching<'a> {
    /// The service, as installing it places it.
    pub(super) placed: &'a Placed,
    /// The container serving it.
    pub(super) served: &'a Served,
}

/// The port the service answers on inside its network.
pub(super) fn inside(placed: &Placed) -> Option<u16> {
    placed.listens.or_else(|| {
        placed
            .reached
            .as_ref()
            .map(crate::plugin::installed::Reached::port)
    })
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
